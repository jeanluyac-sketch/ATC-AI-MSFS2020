//! Recogniser text → tokens: words by concept, letters, whole numbers, own call sign taken out.

use atc_contracts::atc::{Callsign, Item, Lang};

use crate::numbers::{Elem, Number, evaluate, number_like, number_word};
use crate::parse::{CallsignMatch, ParseCtx};
use crate::scan::{Scan, scan};
use crate::station::name_for;
use crate::words::{
    PAIRS, concept, fold, fuzzy_concept, letter_like, letter_of, sounds_like_letter,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Piece(Elem),
    Num(Number),
    Letter(char),
    /// Concept from the vocabulary; "" is filler.
    Word(&'static str),
    Unknown,
    /// Where the call sign or the station name was.
    Gap,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub raw: String,
    pub kind: Kind,
    /// Punctuation came before it.
    pub brk: bool,
    /// Written together with the token before it, hyphens included.
    glued: bool,
}

impl Token {
    pub fn is(&self, concept: &str) -> bool {
        matches!(self.kind, Kind::Word(c) if c == concept)
    }
}

pub struct Lexed {
    pub tokens: Vec<Token>,
    pub scan: Scan,
    pub callsign: CallsignMatch,
    /// Token index where the call sign started.
    pub callsign_at: Option<usize>,
    pub after_station: bool,
}

/// `tolerant` turns on the spelling tolerance; the validator reads without it.
pub fn lex(text: &str, lang: Lang, ctx: &ParseCtx, tolerant: bool) -> Lexed {
    let names: Vec<String> = ctx
        .names
        .iter()
        .chain(&ctx.stations)
        .flat_map(|n| split(n))
        .map(|t| t.raw)
        .collect();
    let mut tokens = split(text);
    if tolerant {
        tokens.retain(|t| !hesitation(&t.raw, lang));
        tokens = misheard(tokens, lang);
    }
    let mut tokens = join_pairs(tokens);
    for t in &mut tokens {
        classify(t, lang, &names, tolerant);
    }
    let station_at = hide_known_stations(&mut tokens, ctx);
    if tolerant {
        tokens = misspelt_letters(tokens, lang, &names);
    }
    let reading = choose_reading(&tokens, ctx, lang, tolerant);
    let after_station = reading.after_station
        || station_at.is_some_and(|s| reading.callsign_at.is_none_or(|c| s < c));
    Lexed {
        after_station,
        ..reading
    }
}

/// One way of telling the call sign from the numbers around it.
fn read(
    mut tokens: Vec<Token>,
    said: &[(usize, usize)],
    ctx: &ParseCtx,
    lang: Lang,
    tolerant: bool,
) -> Lexed {
    let mut after_station = false;
    if let Some((from, _)) = said.first() {
        after_station = hide_station(&mut tokens[..*from]);
    }
    for (from, to) in said {
        for t in &mut tokens[*from..*to] {
            t.kind = Kind::Gap;
        }
    }
    if lang == Lang::En {
        homophones(&mut tokens);
    }
    let mut tokens = merge(tokens, lang, tolerant);
    for i in 1..tokens.len() {
        if matches!(&tokens[i - 1].kind, Kind::Num(n) if n.int.len() <= 2) {
            tokens[i].kind = match tokens[i].raw.as_str() {
                "l" => Kind::Word("left"),
                "r" => Kind::Word("right"),
                "c" => Kind::Word("center"),
                _ => continue,
            };
        }
    }
    if tolerant {
        spoil_broken_numbers(&mut tokens);
    }
    Lexed {
        scan: scan(&tokens, ctx),
        tokens,
        callsign: CallsignMatch::None,
        callsign_at: said.first().map(|r| r.0),
        after_station,
    }
}

/// A number with a stranger inside ("four mê five", "124 decimal") lost a digit: no part counts.
fn spoil_broken_numbers(tokens: &mut [Token]) {
    let point = |t: &Token| matches!(t.raw.as_str(), "decimal" | "point" | "ponto" | "virgula");
    for i in 0..tokens.len() {
        if !matches!(&tokens[i].kind, Kind::Num(n) if !n.quantity) {
            continue;
        }
        let strangers = tokens[i + 1..]
            .iter()
            .take_while(|t| t.kind == Kind::Unknown || point(t))
            .count();
        let end = i + 1 + strangers;
        let more = matches!(tokens.get(end).map(|t| &t.kind),
            Some(Kind::Num(n)) if n.frac.is_none() && !n.quantity && n.int.len() <= 3);
        // "27, AUR1A departure": the digit belongs to a name.
        let name = matches!(tokens.get(end + 1).map(|t| &t.kind), Some(Kind::Letter(_)));
        let broken = strangers > 0 && strangers <= 3 && more && !name;
        if broken || strangers > 0 && point(&tokens[i + 1]) {
            for j in [i, end] {
                if let Some(Kind::Num(n)) = tokens.get_mut(j).map(|t| &mut t.kind)
                    && (j == i || more)
                {
                    n.int.insert(0, '?');
                }
            }
        }
    }
}

fn hesitation(raw: &str, lang: Lang) -> bool {
    match lang {
        Lang::En => matches!(
            raw,
            "uh" | "um" | "uhm" | "er" | "erm" | "ah" | "eh" | "hmm" | "mm"
        ),
        Lang::Pt => matches!(raw, "uh" | "eh" | "ah" | "ahn" | "ha" | "hm" | "hmm" | "é"),
    }
}

/// Mistakes the recognisers really make, undone only next to a number or a value word.
fn misheard(tokens: Vec<Token>, lang: Lang) -> Vec<Token> {
    let digit = |t: Option<&Token>| {
        t.is_some_and(|t| {
            matches!(t.kind, Kind::Piece(_))
                || matches!(t.raw.as_str(), "decimal" | "point" | "ponto" | "umo")
                || matches!(
                    number_word(&t.raw, lang),
                    Some(Elem::Digit(_) | Elem::Tens(_) | Elem::Teen(_))
                )
        })
    };
    let value_word = |t: Option<&Token>| {
        t.and_then(|t| concept(&t.raw, lang)).is_some_and(|c| {
            matches!(
                c,
                "runway" | "heading" | "squawk" | "level" | "qnh" | "speed" | "freq"
            )
        })
    };
    // Colloquial "pro" is "para o": "suba pro dois sete zero" must not become a heading.
    let not_a_heading = tokens.iter().any(|t| {
        matches!(
            concept(&t.raw, lang),
            Some("climb" | "descend" | "maintain" | "speed" | "level" | "feet" | "knots")
        ) || ["aceler", "mant", "reduz", "sub", "desc"]
            .iter()
            .any(|v| t.raw.starts_with(v))
    });
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len() + 1);
    let mut i = 0;
    while i < tokens.len() {
        let mut t = tokens[i].clone();
        // A heading is said first, after the turn or after the call sign.
        let opens = t.brk
            || out.last().is_none_or(|p: &Token| {
                letter_of(&p.raw).is_some()
                    || matches!(concept(&p.raw, lang), Some("left" | "right" | "turn"))
            });
        let pro = if opens && !not_a_heading {
            "proa"
        } else {
            "para"
        };
        let next = tokens.get(i + 1);
        let mut skip = 1;
        let mut rename = |to: &str| {
            t.raw = to.into();
            t.kind = Kind::Unknown;
        };
        match (lang, tokens[i].raw.as_str()) {
            (Lang::En, "clear") if next.is_some_and(|t| matches!(t.raw.as_str(), "to" | "for")) => {
                rename("cleared");
            }
            (Lang::Pt, "tacivia" | "tacivi" | "taxivia") => {
                rename("taxi");
                out.push(t.clone());
                t.raw = "via".into();
            }
            // "pista um cinco" comes back as "pistam cinco" and "proa um" as "prom" or "pro um".
            // Measured with ten voices: never when no "um" was said.
            (Lang::Pt, "pistam" | "pistom" | "pistum") if digit(next) => {
                rename("pista");
                out.push(t.clone());
                t.raw = "um".into();
            }
            (Lang::Pt, "prom" | "proum") if digit(next) => {
                rename(pro);
                out.push(t.clone());
                t.raw = "um".into();
            }
            (Lang::Pt, "pro") if digit(next) => rename(pro),
            (Lang::Pt, "sione") if digit(next) => rename("acione"),
            (Lang::Pt, "vista")
                if digit(next)
                    && !out
                        .last()
                        .is_some_and(|p| matches!(p.raw.as_str(), "a" | "em" | "com")) =>
            {
                rename("pista");
            }
            (Lang::Pt, "umo") if digit(next) || digit(out.last()) || value_word(out.last()) => {
                rename("um");
            }
            (Lang::Pt, "o" | "ou")
                if next.is_some_and(|t| matches!(t.raw.as_str(), "no" | "uno"))
                    // "dois ou uno" may be two answers.
                    && (value_word(out.last())
                        || digit(out.last())
                            && (tokens[i].raw == "o" || next.is_some_and(|t| t.raw == "no"))) =>
            {
                rename("um");
                skip = 2;
            }
            (Lang::En, "write" | "rights" | "wright" | "rite") if digit(out.last()) => {
                rename("right");
            }
            (Lang::En, "or")
                if digit(out.last())
                    && next.is_some_and(|t| {
                        matches!(
                            t.raw.as_str(),
                            "left" | "right" | "lefts" | "rights" | "write"
                        )
                    }) =>
            {
                // "zero nine or left" is "zero niner left". In "two or left" a digit may be lost.
                let nine = out
                    .last()
                    .is_some_and(|t| t.raw.ends_with('9') || t.raw.starts_with("nine"));
                if nine {
                    i += 1;
                    continue;
                }
                rename("or");
                t.kind = Kind::Piece(Elem::Garbled);
            }
            _ => {}
        }
        out.push(t);
        i += skip;
    }
    out
}

fn split(text: &str) -> Vec<Token> {
    let chars: Vec<char> = text.chars().filter(|c| !matches!(c, '\'' | '’')).collect();
    let mut out: Vec<Token> = Vec::new();
    // In a text all in capitals a capital "A" says nothing.
    let mixed_case = chars.iter().any(|c| c.is_lowercase());
    let mut brk = false;
    let mut i = 0;
    let digits_at = |mut i: usize| {
        let from = i;
        while chars.get(i).is_some_and(char::is_ascii_digit) {
            i += 1;
        }
        i - from
    };
    let joined_at = |i: usize| match i.checked_sub(1).map(|p| chars[p]) {
        Some('-') => i >= 2 && chars[i - 2].is_alphanumeric(),
        Some(c) => c.is_alphanumeric(),
        None => false,
    };
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let from_digit = i;
            let glued = i > 0 && chars[i - 1].is_alphabetic();
            let n = digits_at(i);
            let mut int: String = chars[i..i + n].iter().collect();
            i += n;
            let (mut frac, mut grouped) = (None, false);
            if let Some(sep @ ('.' | ',')) = chars.get(i).copied() {
                let m = digits_at(i + 1);
                let next: String = chars[i + 1..i + 1 + m].iter().collect();
                if m == 3 && n <= 2 {
                    int.push_str(&next);
                    grouped = true;
                    i += 1 + m;
                } else if m > 0 && (sep == '.' || (n == 3 && m <= 3) || (n == 2 && m == 2)) {
                    frac = Some(next);
                    i += 1 + m;
                }
            }
            let raw = match &frac {
                Some(f) => format!("{int}.{f}"),
                None => int.clone(),
            };
            out.push(Token {
                raw,
                kind: Kind::Piece(Elem::Lit { int, frac, grouped }),
                brk: brk && !glued,
                glued: joined_at(from_digit),
            });
            brk = false;
        } else if c.is_alphabetic() {
            let from = i;
            while chars.get(i).is_some_and(|c| c.is_alphabetic()) {
                i += 1;
            }
            let word: String = chars[from..i].iter().collect();
            // The hesitation "é", not the conjunction "e".
            let raw = match word.as_str() {
                "é" | "É" => "eh".into(),
                _ => fold(&word),
            };
            let mixed = (from > 0 && chars[from - 1].is_ascii_digit())
                || chars.get(i).is_some_and(char::is_ascii_digit);
            let unit = matches!(raw.as_str(), "fl" | "ft" | "kt" | "nm");
            if mixed && raw.chars().count() <= 2 && !unit {
                for (k, l) in raw.chars().enumerate() {
                    out.push(Token {
                        raw: l.to_string(),
                        kind: letter(l),
                        glued: k > 0 || joined_at(from),
                        brk,
                    });
                    brk = false;
                }
            } else {
                let mut cs = raw.chars();
                let kind = match (cs.next(), cs.next()) {
                    (Some(l), None)
                        if word != raw && mixed_case || !matches!(l, 'a' | 'e' | 'i' | 'o') =>
                    {
                        letter(l)
                    }
                    _ => Kind::Unknown,
                };
                out.push(Token {
                    raw,
                    kind,
                    brk,
                    glued: joined_at(from),
                });
                brk = false;
            }
        } else {
            brk |= !c.is_whitespace() && c != '-';
            i += 1;
        }
    }
    out
}

fn letter(l: char) -> Kind {
    if l.is_ascii_lowercase() {
        Kind::Letter(l)
    } else {
        Kind::Unknown
    }
}

fn join_pairs(tokens: Vec<Token>) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::with_capacity(tokens.len());
    for t in tokens {
        if let Some(last) = out.last_mut()
            && let Some((_, _, joined)) =
                PAIRS.iter().find(|(a, b, _)| *a == last.raw && *b == t.raw)
        {
            last.raw = (*joined).into();
            last.kind = Kind::Unknown;
            continue;
        }
        out.push(t);
        // "v f r"
        if let [.., a, b, c] = out.as_slice()
            && [a, b, c].iter().all(|t| t.raw.len() == 1)
        {
            let joined = format!("{}{}{}", a.raw, b.raw, c.raw);
            if matches!(joined.as_str(), "ifr" | "vfr" | "ils" | "qnh") {
                out.truncate(out.len() - 2);
                let last = out.len() - 1;
                out[last].raw = joined;
                out[last].kind = Kind::Unknown;
            }
        }
    }
    out
}

fn classify(t: &mut Token, lang: Lang, names: &[String], tolerant: bool) {
    if t.kind != Kind::Unknown {
        return;
    }
    let raw = t.raw.as_str();
    t.kind = if let Some(e) = number_word(raw, lang) {
        Kind::Piece(e)
    } else if let Some(c) = letter_of(raw) {
        Kind::Letter(c)
    } else if let Some(c) = concept(raw, lang) {
        Kind::Word(c)
    } else if !tolerant || names.contains(&t.raw) {
        Kind::Unknown
    } else if number_like(raw, lang) {
        Kind::Piece(Elem::Garbled)
    } else {
        fuzzy_concept(raw, lang).map_or(Kind::Unknown, Kind::Word)
    };
}

fn homophone(raw: &str) -> Option<u8> {
    match raw {
        "won" => Some(1),
        "to" | "too" => Some(2),
        "for" => Some(4),
        "ate" => Some(8),
        _ => None,
    }
}

/// Letters whose names the recogniser misspelt ("mak", "makoscar"), only where letters are expected:
/// inside a spelled call sign, or after "via", "taxi", "information" and "stand".
fn misspelt_letters(tokens: Vec<Token>, lang: Lang, names: &[String]) -> Vec<Token> {
    let letters: Vec<Option<Vec<Kind>>> = tokens
        .iter()
        .map(|t| {
            let known = matches!(t.kind, Kind::Letter(_) | Kind::Num(_) | Kind::Gap)
                || concept(&t.raw, lang).is_some()
                || number_word(&t.raw, lang).is_some()
                || matches!(t.kind, Kind::Piece(Elem::Lit { .. }))
                || names.contains(&t.raw);
            (!known).then(|| unglue(&t.raw, lang)).flatten()
        })
        .collect();
    let digit = |t: &Token| {
        matches!(
            t.kind,
            Kind::Piece(
                Elem::Digit(_) | Elem::Teen(_) | Elem::Tens(_) | Elem::Lit { frac: None, .. }
            )
        )
    };
    let unit = |i: usize| {
        matches!(tokens[i].kind, Kind::Letter(_)) || digit(&tokens[i]) || letters[i].is_some()
    };
    let last = tokens
        .iter()
        .rposition(|t| !matches!(t.kind, Kind::Word("" | "greet") | Kind::Gap))
        .map_or(0, |i| i + 1);
    let mut accept = vec![false; tokens.len()];
    let mut from = 0;
    while from < tokens.len() {
        if !unit(from) {
            from += 1;
            continue;
        }
        // One word not understood may stand inside: "zulu zulu deu micke oscar".
        let bridge = |i: usize| {
            matches!(
                tokens[i].kind,
                Kind::Unknown | Kind::Word("") | Kind::Piece(Elem::Garbled)
            ) && i + 1 < tokens.len()
                && !digit(&tokens[i - 1])
                && unit(i + 1)
        };
        let mut bridged = false;
        let mut to = from + 1;
        while to < tokens.len() && (unit(to) || !bridged && bridge(to)) {
            bridged |= !unit(to);
            to += 1;
        }
        let slot = from > 0
            && ["via", "taxi", "info", "parking"]
                .iter()
                .any(|c| tokens[from - 1].is(c));
        // At least two letters must have been written well.
        let sure = (from..to)
            .filter(|i| {
                matches!(tokens[*i].kind, Kind::Letter(_))
                    || letters[*i].is_some() && sounds_like_letter(&tokens[*i].raw).is_some()
            })
            .count();
        let glued = (from..to)
            .filter(|i| letters[*i].as_ref().is_some_and(|l| l.len() > 1))
            .count();
        let callsign = sure + glued >= 2 && (from <= 5 || to >= last);
        for i in from..to {
            let whole = letters[i]
                .as_ref()
                .is_none_or(|l| !l.contains(&Kind::Unknown));
            // What comes after the bridge is no longer "via alfa".
            accept[i] = callsign || slot && whole && !bridged;
        }
        from = to;
    }
    let mut out = Vec::with_capacity(tokens.len() + 2);
    for ((t, kinds), accept) in tokens.into_iter().zip(letters).zip(accept) {
        match kinds {
            Some(kinds) if accept => {
                for (k, kind) in kinds.into_iter().enumerate() {
                    out.push(Token {
                        raw: match &kind {
                            Kind::Letter(c) => c.to_string(),
                            _ => t.raw.clone(),
                        },
                        kind,
                        brk: t.brk && k == 0,
                        glued: false,
                    });
                }
            }
            _ => out.push(t),
        }
    }
    out
}

/// One misspelt letter, or several letters and digits written together, all of them recognised.
fn unglue(raw: &str, lang: Lang) -> Option<Vec<Kind>> {
    if let Some((c, _)) = letter_like(raw) {
        return Some(vec![Kind::Letter(c)]);
    }
    if !raw.is_ascii() || !(6..=40).contains(&raw.len()) {
        return None;
    }
    // Trying every cut is slow: only for words that begin or end with a letter's name.
    let edge = (3..=raw.len().min(9)).any(|n| {
        sounds_like_letter(&raw[..n]).is_some()
            || sounds_like_letter(&raw[raw.len() - n..]).is_some()
    });
    if !edge {
        return None;
    }
    let part = |p: &str| -> Option<(Kind, usize)> {
        if let Some(e @ Elem::Digit(_)) = number_word(p, lang) {
            return Some((Kind::Piece(e), 0));
        }
        if let Some(c) = letter_of(p) {
            return Some((Kind::Letter(c), 0));
        }
        letter_like(p).map(|(c, d)| (Kind::Letter(c), d + 1))
    };
    // Cheapest way to write each beginning of the word.
    let mut best: Vec<Option<(usize, Vec<Kind>)>> = vec![None; raw.len() + 1];
    best[0] = Some((0, vec![]));
    for to in 2..=raw.len() {
        for from in to.saturating_sub(9)..=to - 2 {
            let Some((cost, before)) = best[from].clone() else {
                continue;
            };
            let Some((kind, more)) = part(&raw[from..to]) else {
                continue;
            };
            if best[to].as_ref().is_none_or(|(c, _)| cost + more < *c) {
                let mut kinds = before;
                kinds.push(kind);
                best[to] = Some((cost + more, kinds));
            }
        }
    }
    // One wrong part at most, and never only one part.
    best.pop()?
        .filter(|(cost, kinds)| *cost <= 2 && kinds.len() >= 2)
        .map(|(_, kinds)| kinds)
        .or_else(|| {
            // "alphabo", "mickacar", "zuzulo": a whole letter and the stump of another.
            let whole = |p: &str| letter_of(p).or_else(|| sounds_like_letter(p));
            let first = (raw.len() - 4..=raw.len() - 2)
                .rev()
                .find_map(|at| whole(&raw[..at]));
            if let Some(c) = first {
                return Some(vec![Kind::Letter(c), Kind::Unknown]);
            }
            let last = (2..=3).find_map(|at| whole(&raw[at..]))?;
            Some(vec![Kind::Unknown, Kind::Letter(last)])
        })
}

/// The whole call sign with one position not understood ("zulu zulu delta mê oscar"). A position
/// clearly heard as something else is another aircraft. Letters may also be missing, one at most,
/// when the registration has only letters: "N12AB" is a registration, "ZZDM" is not.
fn nearly_own(tokens: &[Token], units: &[String], cs: &Callsign, lang: Lang) -> Option<Said> {
    let full = alphanumeric(&cs.written);
    if cs.airline.is_some() || full.len() < 5 {
        return None;
    }
    let unclear = |t: &Token| match t.kind {
        Kind::Unknown | Kind::Piece(Elem::Garbled) => t.raw.len() > 1,
        // "zulu zulu da mike oscar"
        Kind::Word("") => full.bytes().all(|b| b.is_ascii_alphabetic()),
        Kind::Word(_) => concept(&t.raw, lang).is_none(),
        _ => false,
    };
    let last = tokens
        .iter()
        .rposition(|t| !matches!(t.kind, Kind::Word("" | "greet") | Kind::Gap))
        .map_or(0, |i| i + 1);
    let spelt = |t: &Token| matches!(t.kind, Kind::Letter(_) | Kind::Piece(_));
    let only_letters = full.bytes().all(|b| b.is_ascii_alphabetic());
    for from in 0..tokens.len() {
        for at in 0..full.len() {
            let (head, tail) = (&full[..at], &full[at + 1..]);
            let Some(gap) = (if head.is_empty() {
                Some(from)
            } else {
                spelled(units, from, head)
            }) else {
                continue;
            };
            let end = |i: usize| {
                if tail.is_empty() {
                    Some(i)
                } else {
                    spelled(units, i, tail)
                }
            };
            let to = if tokens.get(gap).is_some_and(unclear) {
                // "zulo, zuluzo, delta": the stump may also be one letter too many.
                end(gap + 1).or_else(|| spelled(units, gap + 1, &full[at..]))
            } else if only_letters {
                end(gap)
            } else {
                None
            };
            let Some(to) = to else { continue };
            // More letters around it make it somebody else's.
            let alone = (from == 0 || !matches!(tokens[from - 1].kind, Kind::Letter(_)))
                && tokens.get(to).is_none_or(|t| !spelt(t));
            if alone && (from <= 5 || to >= last) {
                return Some(Said {
                    from,
                    to,
                    full: true,
                });
            }
        }
    }
    None
}

/// Characters a token adds to a call sign.
fn callsign_chars(tokens: &[Token], i: usize, lang: Lang) -> String {
    match &tokens[i].kind {
        Kind::Gap => "\0".into(),
        Kind::Piece(Elem::Digit(d)) => d.to_string(),
        Kind::Piece(Elem::Teen(n)) => n.to_string(),
        Kind::Piece(Elem::Tens(n)) => match tokens.get(i + 1).map(|t| &t.kind) {
            Some(Kind::Piece(Elem::Digit(1..=9))) => n.to_string(),
            _ => format!("{n}0"),
        },
        Kind::Letter(c) => c.to_string(),
        // "gol no quatro cinco meia"
        _ if lang == Lang::Pt && matches!(tokens[i].raw.as_str(), "no" | "umo") => "1".into(),
        _ => match homophone(&tokens[i].raw).filter(|_| lang == Lang::En) {
            Some(d) => d.to_string(),
            None => tokens[i].raw.clone(),
        },
    }
}

/// End of `target` when the units from `from` spell exactly it.
fn spelled(units: &[String], from: usize, target: &str) -> Option<usize> {
    let mut left = target;
    for (i, u) in units.iter().enumerate().skip(from) {
        left = left.strip_prefix(u.as_str())?;
        if left.is_empty() {
            return Some(i + 1);
        }
    }
    None
}

struct Said {
    from: usize,
    to: usize,
    full: bool,
}

fn alphanumeric(text: &str) -> String {
    fold(text)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

/// The registration's country prefix; without a hyphen it can only be guessed.
fn prefixes(written: &str) -> Vec<usize> {
    let bare = alphanumeric(written);
    if let Some((prefix, _)) = written.split_once('-') {
        return vec![alphanumeric(prefix).len()];
    }
    match bare.find(|c: char| c.is_ascii_digit()) {
        Some(n @ 1..=2) => vec![n],
        Some(_) => vec![],
        None => vec![1, 2],
    }
}

/// Every place where a valid form is said: complete or the last three, each with or without prefix.
fn own_callsign(units: &[String], cs: &Callsign) -> Vec<Said> {
    let full = alphanumeric(&cs.written);
    let mut forms = vec![(full.clone(), true)];
    if cs.airline.is_none() && full.len() > 4 {
        let tail = &full[full.len() - 3..];
        forms.push((tail.into(), false));
        for n in prefixes(&cs.written) {
            forms.push((full[n..].into(), false));
            forms.push((format!("{}{tail}", &full[..n]), false));
        }
    }
    // Without a letter it could be any number.
    forms.retain(|(f, _)| f.len() >= 3 && f.bytes().any(|b| b.is_ascii_alphabetic()));
    let mut out: Vec<Said> = Vec::new();
    for from in 0..units.len() {
        for (form, full) in &forms {
            if let Some(to) = spelled(units, from, form)
                && !out.iter().any(|s| (s.from, s.to) == (from, to))
            {
                out.push(Said {
                    from,
                    to,
                    full: *full,
                });
            }
        }
        if let Some((name, number)) = &cs.airline
            && let Some(after) = spelled(units, from, &alphanumeric(name))
            && let Some(to) = spelled(units, after, &alphanumeric(number))
        {
            out.push(Said {
                from,
                to,
                full: true,
            });
        }
    }
    out
}

/// "runway two two three alpha bravo": the split where everything makes sense wins; when two do
/// and the values differ, nothing is certain.
fn choose_reading(tokens: &[Token], ctx: &ParseCtx, lang: Lang, tolerant: bool) -> Lexed {
    let units: Vec<String> = (0..tokens.len())
        .map(|i| callsign_chars(tokens, i, lang))
        .collect();
    let said = ctx
        .callsign
        .as_ref()
        .map_or(vec![], |cs| own_callsign(&units, cs));
    // The end of "ZZ-ABC" or of "zulu zulu alfa bravo charlie" is not PT-ABC.
    let said: Vec<Said> = said
        .into_iter()
        .filter(|s| {
            let prefixed = (1..=2).contains(&s.from)
                && tokens[..s.from]
                    .iter()
                    .all(|t| matches!(t.kind, Kind::Letter(_)));
            !tokens[s.from].glued && !prefixed
        })
        .collect();
    let said = match &ctx.callsign {
        Some(cs) if tolerant && !said.iter().any(|s| s.full) => {
            match nearly_own(tokens, &units, cs, lang) {
                Some(near) => vec![near],
                None => said,
            }
        }
        _ => said,
    };
    // Forms that end at the same token are readings of the same words, the longest first.
    let mut ends: Vec<usize> = said.iter().map(|s| s.to).collect();
    ends.sort_unstable();
    ends.dedup();
    ends.truncate(4);
    let groups: Vec<Vec<&Said>> = ends
        .iter()
        .map(|end| said.iter().filter(|s| s.to == *end).collect())
        .collect();
    let mut chosen: Vec<Option<&Said>> = groups.iter().map(|g| g.first().copied()).collect();
    let mut ambiguous = false;
    let ranges = |chosen: &[Option<&Said>]| -> Vec<(usize, usize)> {
        chosen.iter().flatten().map(|s| (s.from, s.to)).collect()
    };
    let try_out =
        |chosen: &[Option<&Said>]| read(tokens.to_vec(), &ranges(chosen), ctx, lang, tolerant);
    // Nobody is sent to 1,312 ft: "one thousand three hundred, one two three alpha bravo".
    let strange = |s: &Scan| {
        let odd = |i: &&Item| matches!(i, Item::Altitude(ft) if ft % 100 != 0);
        s.doubts + s.rivals + s.items.iter().filter(odd).count()
    };
    for (g, group) in groups.iter().enumerate() {
        let mut readings: Vec<(Option<&Said>, Scan)> = Vec::new();
        // The complete call sign is never anything else.
        let or_none = group.iter().all(|s| !s.full).then_some(None);
        for option in group.iter().copied().map(Some).chain(or_none) {
            chosen[g] = option;
            readings.push((option, try_out(&chosen).scan));
        }
        let doubts = readings.iter().map(|r| strange(&r.1)).min().unwrap_or(0);
        readings.retain(|r| strange(&r.1) == doubts);
        let most = readings.iter().map(|r| r.1.items.len()).max().unwrap_or(0);
        readings.retain(|r| r.1.items.len() == most);
        let values = |s: &Scan| -> Vec<Item> {
            let items = s.items.iter();
            items
                .filter(|i| !matches!(i, Item::Via(_)))
                .cloned()
                .collect()
        };
        let first = values(&readings[0].1);
        ambiguous |= readings.iter().any(|r| values(&r.1) != first);
        chosen[g] = readings[0].0;
    }
    let mut out = try_out(&chosen);
    out.scan.doubts += usize::from(ambiguous);
    let own = chosen.iter().flatten().any(|s| s.full);
    out.callsign = if own {
        CallsignMatch::Full
    } else if chosen.iter().any(Option::is_some) {
        CallsignMatch::Suffix
    } else {
        CallsignMatch::None
    };
    let taken = ranges(&chosen);
    let mut free = tokens.to_vec();
    for (from, to) in &taken {
        for t in &mut free[*from..*to] {
            t.kind = Kind::Gap;
        }
    }
    let other = ctx
        .callsign
        .as_ref()
        .and_then(|cs| other_callsign(&free, &units, cs, ctx, lang));
    if let Some((name, from, to)) = other {
        if out.callsign == CallsignMatch::None {
            out = read(tokens.to_vec(), &[(from, to)], ctx, lang, tolerant);
            out.callsign = CallsignMatch::Other(name);
        }
        out.scan.doubts += 1;
    }
    out
}

/// Somebody else's call sign, at the start or the end of the call.
fn other_callsign(
    tokens: &[Token],
    units: &[String],
    cs: &Callsign,
    ctx: &ParseCtx,
    lang: Lang,
) -> Option<(String, usize, usize)> {
    let own = alphanumeric(&cs.written);
    if let Some((name, _)) = &cs.airline {
        for from in 0..tokens.len() {
            let Some(after) = spelled(units, from, &alphanumeric(name)) else {
                continue;
            };
            let to = (after..tokens.len())
                .find(|i| !matches!(tokens[*i].kind, Kind::Piece(_) | Kind::Letter(_)))
                .unwrap_or(tokens.len());
            if to > after && tokens[from].kind != Kind::Gap {
                let number = units[after..to].concat().to_uppercase();
                return Some((format!("{name} {number}"), from, to));
            }
        }
    }
    let place = |from: usize, to: usize| {
        let slot = from > 0
            && ["via", "runway", "short", "info", "parking", "direct"]
                .iter()
                .any(|c| tokens[from - 1].is(c));
        let procedure = ["departure", "arrival"]
            .iter()
            .any(|c| from > 0 && tokens[from - 1].is(c) || tokens.get(to).is_some_and(|t| t.is(c)));
        !slot && !procedure && (from <= 5 || to == tokens.len())
    };
    // Spelled out: "november four five six charlie delta".
    let is_unit = |t: &Token| {
        matches!(t.kind, Kind::Letter(_))
            || matches!(
                &t.kind,
                Kind::Piece(Elem::Digit(_) | Elem::Teen(_) | Elem::Tens(_))
            )
            || matches!(&t.kind, Kind::Piece(Elem::Lit { frac: None, .. }))
    };
    let known = |raw: &str| {
        ctx.names
            .iter()
            .chain(&ctx.stations)
            .any(|n| fold(n).split_whitespace().any(|w| alphanumeric(w) == raw))
    };
    for from in 0..tokens.len() {
        let starts = matches!(tokens[from].kind, Kind::Letter(_))
            && (from == 0 || !matches!(tokens[from - 1].kind, Kind::Letter(_)));
        if !starts {
            continue;
        }
        let to = (from..tokens.len())
            .find(|i| !is_unit(&tokens[*i]))
            .unwrap_or(tokens.len());
        let heard = units[from..to].concat();
        let enough = heard.len() >= 5 || heard.len() == 4 && own.starts_with(&heard[..1]);
        if enough && place(from, to) && !known(&heard) {
            return Some((heard.to_uppercase(), from, to));
        }
    }
    // Written: "ZZ-ABC", "ptxyz", "pt xyz".
    let word = |t: &Token| match &t.kind {
        Kind::Unknown | Kind::Piece(Elem::Lit { frac: None, .. }) => true,
        Kind::Letter(_) => t.raw.len() == 1,
        // A misspelling the tolerance took for a word: "xyz" is not one.
        Kind::Word(_) => concept(&t.raw, lang).is_none(),
        _ => false,
    };
    let mut from = 0;
    while from < tokens.len() {
        let mut to = from + 1;
        while tokens.get(to).is_some_and(|t| t.glued) {
            to += 1;
        }
        let mut end = to;
        let hyphen = to > from + 1;
        if !hyphen
            && tokens[from].raw.len() <= 2
            && tokens.get(to).is_some_and(|t| t.raw.len() == 3)
        {
            end += 1;
        }
        let raws: Vec<&str> = tokens[from..end].iter().map(|t| t.raw.as_str()).collect();
        let whole = raws.concat();
        let letters = whole.bytes().all(|b| b.is_ascii_lowercase());
        let shaped = whole.bytes().all(|b| b.is_ascii_alphanumeric())
            && (5..=7).contains(&whole.len())
            && whole.bytes().any(|b| b.is_ascii_lowercase());
        let foreign = if letters && whole.len() == 5 {
            hyphen && raws[0].len() <= 3 || own.starts_with(&whole[..2]) || unpronounceable(&whole)
        } else {
            // Mixed with digits: "N456CD", "9H-ABC", "GLO1456".
            hyphen && whole.len() >= 5 && raws[raws.len() - 1].len() <= 4
        };
        if shaped
            && foreign
            && tokens[from..end].iter().all(word)
            && place(from, end)
            && !known(&whole)
        {
            return Some((whole.to_uppercase(), from, end));
        }
        from = to;
    }
    None
}

/// Five letters no word is made of, such as a registration written together.
fn unpronounceable(word: &str) -> bool {
    const STARTS: &str = "bl br ch cl cr dr dw fl fr gh gl gn gr kn kr ph pl pn pr ps qu rh sc sh sk sl sm sn sp sq st \
        sw th tr tw wh wr";
    const ENDS: &str =
        "rst rth fth ght nds nts rds rks rms rps lls cks ngs nth tch tst xth lth mps cts pts sts";
    let vowel = |c: char| "aeiouy".contains(c);
    let start = !word[..2].contains(vowel) && !STARTS.split_whitespace().any(|s| s == &word[..2]);
    let end = &word[word.len() - 3..];
    start || !end.contains(vowel) && !ENDS.split_whitespace().any(|s| s == end)
}

/// Stations of this turn, in either language's form, anywhere in the call.
fn hide_known_stations(tokens: &mut [Token], ctx: &ParseCtx) -> Option<usize> {
    let mut first: Option<usize> = None;
    for name in &ctx.stations {
        let forms = [
            name.clone(),
            name_for(name, None, Lang::En),
            name_for(name, None, Lang::Pt),
        ];
        for form in forms {
            let words = split(&form);
            // A bare place name may be the clearance limit.
            if words.len() < 2 {
                continue;
            }
            for from in 0..(tokens.len() + 1).saturating_sub(words.len()) {
                let here = &mut tokens[from..from + words.len()];
                if words.iter().zip(here.iter()).all(|(w, t)| w.raw == t.raw) {
                    for t in here {
                        t.kind = Kind::Gap;
                    }
                    first = Some(first.map_or(from, |f| f.min(from)));
                }
            }
        }
    }
    first
}

/// "Boreal Approach, N123AB": the station's name must not look like a request.
fn hide_station(before: &mut [Token]) -> bool {
    const NAME: [&str; 6] = [
        "station",
        "approach",
        "departure",
        "clearance",
        "center",
        "radio",
    ];
    let only_call = before.iter().all(|t| match t.kind {
        Kind::Word(c) => {
            NAME.contains(&c) || matches!(c, "" | "greet" | "mayday" | "panpan" | "circuit")
        }
        Kind::Unknown | Kind::Letter(_) => true,
        _ => false,
    });
    let mut hidden = false;
    if only_call {
        for t in before {
            if !t.is("mayday") && !t.is("panpan") {
                hidden |= !t.is("") && !t.is("greet");
                t.kind = Kind::Gap;
            }
        }
    }
    hidden
}

/// "to", "for", "ate" and "won" become digits only where a digit is expected.
fn homophones(tokens: &mut [Token]) {
    for i in 0..tokens.len() {
        let Some(d) = homophone(&tokens[i].raw) else {
            continue;
        };
        if matches!(tokens[i].kind, Kind::Gap) {
            continue;
        }
        let slot = i.checked_sub(1).and_then(|p| match tokens[p].kind {
            Kind::Word("runway") => Some(1),
            Kind::Word("heading" | "level") => Some(2),
            Kind::Word("squawk" | "qnh") => Some(3),
            _ => None,
        });
        let after_number = i > 0
            && (matches!(tokens[i - 1].kind, Kind::Piece(_))
                || matches!(tokens[i - 1].raw.as_str(), "point" | "decimal"));
        let scale = |t: &Token| matches!(t.kind, Kind::Piece(Elem::Hundred | Elem::Thousand));
        let is_digit = if tokens.get(i + 1).is_some_and(scale) {
            true
        } else if slot.is_none() && !after_number {
            false
        } else if matches!(d, 1 | 8) {
            true
        } else {
            let mut following = 0;
            let mut j = i + 1;
            while let Some(t) = tokens.get(j) {
                following += match &t.kind {
                    Kind::Piece(Elem::Lit { int, .. }) => int.len(),
                    Kind::Piece(_) => 1,
                    _ if homophone(&t.raw).is_some() => 1,
                    _ => break,
                };
                j += 1;
            }
            // "runway two for departure" is runway two: a plain word after it keeps it a word.
            let closed = match tokens.get(j) {
                None => true,
                Some(t) => {
                    matches!(t.kind, Kind::Gap | Kind::Piece(_))
                        || matches!(t.raw.as_str(), "l" | "r" | "c")
                        || ["left", "right", "center"].iter().any(|s| t.is(s))
                }
            };
            match slot {
                Some(max) => (1..=max).contains(&following),
                None => {
                    matches!(tokens.get(i + 1).map(|t| &t.kind), Some(Kind::Piece(_))) || closed
                }
            }
        };
        // "climb to thousand" may be "climb two thousand" or a lost digit: ask again.
        let doubtful = d == 2
            && i > 0
            && slot.is_none()
            && (tokens[i - 1].is("climb") || tokens[i - 1].is("descend"));
        if is_digit {
            tokens[i].kind = Kind::Piece(if doubtful {
                Elem::Garbled
            } else {
                Elem::Digit(d)
            });
        }
    }
}

fn merge(tokens: Vec<Token>, lang: Lang, tolerant: bool) -> Vec<Token> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let Kind::Piece(first) = &tokens[i].kind else {
            out.push(tokens[i].clone());
            i += 1;
            continue;
        };
        let mut run = vec![first.clone()];
        let mut raw = tokens[i].raw.clone();
        let mut j = i + 1;
        while let Some(t) = tokens.get(j) {
            let (joiner, next) = match &t.kind {
                Kind::Piece(e) => (None, e),
                _ => {
                    let Some(Kind::Piece(e)) = tokens.get(j + 1).map(|t| &t.kind) else {
                        break;
                    };
                    let last = &run[run.len() - 1];
                    let joiner = match t.raw.as_str() {
                        "decimal" | "point" | "ponto" | "virgula"
                            if !run.contains(&Elem::Point) =>
                        {
                            Elem::Point
                        }
                        "and" | "e" if joins(last, e) => Elem::And,
                        // "um sete e meia zero" is 1760; "sete e meia" alone is a time.
                        "e" if matches!(last, Elem::Digit(_))
                            && tokens[j + 1].raw == "meia"
                            && (run.len() >= 2
                                || matches!(
                                    tokens.get(j + 2).map(|t| &t.kind),
                                    Some(Kind::Piece(Elem::Digit(_)))
                                )) =>
                        {
                            j += 1;
                            continue;
                        }
                        _ => break,
                    };
                    (Some(joiner), e)
                }
            };
            let long = |e: &Elem| matches!(e, Elem::Lit { int, .. } if int.len() >= 2);
            if joiner.is_none() && t.brk && long(&run[run.len() - 1]) && long(next) {
                break;
            }
            if let Some(joiner) = joiner {
                raw = format!("{raw} {}", t.raw);
                run.push(joiner);
                j += 1;
            }
            raw = format!("{raw} {}", tokens[j].raw);
            run.push(next.clone());
            j += 1;
        }
        let kind = if run.iter().all(|e| *e == Elem::Garbled) {
            // Not next to any number, so it is just a misspelt word.
            fuzzy_concept(&raw, lang)
                .filter(|_| tolerant)
                .map_or(Kind::Unknown, Kind::Word)
        } else if lang == Lang::En && run[0] == Elem::Thousand {
            // English always says how many; in Portuguese "mil" alone is 1000.
            Kind::Num(Number::garbled())
        } else {
            Kind::Num(evaluate(&run))
        };
        out.push(Token {
            raw,
            kind,
            brk: tokens[i].brk,
            glued: tokens[i].glued,
        });
        i = j;
    }
    out
}

/// "vinte e sete", "dois mil e quinhentos", "two hundred and ten".
fn joins(last: &Elem, next: &Elem) -> bool {
    match last {
        Elem::Tens(_) => matches!(next, Elem::Digit(1..=9)),
        Elem::Hundred | Elem::Hundreds(_) => {
            matches!(next, Elem::Digit(1..=9) | Elem::Teen(_) | Elem::Tens(_))
        }
        Elem::Thousand => matches!(
            next,
            Elem::Digit(1..=9) | Elem::Teen(_) | Elem::Tens(_) | Elem::Hundreds(_)
        ),
        _ => false,
    }
}

/// Spelling-independent key of a proper name: "Zulu Zulu Bravo Bravo" and "ZZBB" agree.
pub fn name_key(name: &str) -> String {
    split(name)
        .iter()
        .filter(|t| !matches!(t.raw.as_str(), "airport" | "aeroporto"))
        .map(|t| match (&t.kind, letter_of(&t.raw)) {
            (Kind::Unknown, Some(c)) => c.to_string(),
            _ => match [Lang::En, Lang::Pt].map(|l| number_word(&t.raw, l)) {
                [Some(Elem::Digit(d)), _] | [_, Some(Elem::Digit(d))] => d.to_string(),
                _ => t.raw.clone(),
            },
        })
        .collect()
}
