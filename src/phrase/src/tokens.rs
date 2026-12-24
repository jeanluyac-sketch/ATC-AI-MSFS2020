//! Recogniser text → tokens: words by concept, letters, whole numbers, own call sign taken out.

use atc_contracts::atc::{Callsign, Lang};

use crate::numbers::{Elem, Number, evaluate, number_like, number_word};
use crate::parse::{CallsignMatch, ParseCtx};
use crate::words::{PAIRS, concept, fold, fuzzy_concept, letter_of, similar};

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
    brk: bool,
}

impl Token {
    pub fn is(&self, concept: &str) -> bool {
        matches!(self.kind, Kind::Word(c) if c == concept)
    }
}

pub struct Lexed {
    pub tokens: Vec<Token>,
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
    let mut tokens = join_pairs(split(text));
    for t in &mut tokens {
        classify(t, lang, &names, tolerant);
    }
    let (callsign, range) = match &ctx.callsign {
        Some(cs) => find_callsign(&tokens, cs, lang),
        None => (CallsignMatch::None, None),
    };
    let mut after_station = false;
    if let Some((from, to)) = range {
        after_station = hide_station(&mut tokens[..from]);
        if !matches!(callsign, CallsignMatch::Other(_)) {
            for t in &mut tokens[from..to] {
                t.kind = Kind::Gap;
            }
        }
    } else if let Some(n) = station_prefix(&tokens, ctx) {
        after_station = true;
        for t in &mut tokens[..n] {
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
    // An unknown word between two numbers may be a lost digit.
    for i in 2..tokens.len() {
        if matches!(tokens[i].kind, Kind::Num(_))
            && tokens[i - 1].kind == Kind::Unknown
            && let Kind::Num(n) = &mut tokens[i - 2].kind
            && !n.quantity
        {
            n.int.insert(0, '?');
        }
    }
    Lexed {
        tokens,
        callsign,
        callsign_at: range.map(|r| r.0),
        after_station,
    }
}

fn split(text: &str) -> Vec<Token> {
    let chars: Vec<char> = text.chars().filter(|c| !matches!(c, '\'' | '’')).collect();
    let mut out: Vec<Token> = Vec::new();
    let mut brk = false;
    let mut i = 0;
    let digits_at = |mut i: usize| {
        let from = i;
        while chars.get(i).is_some_and(char::is_ascii_digit) {
            i += 1;
        }
        i - from
    };
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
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
            });
            brk = false;
        } else if c.is_alphabetic() {
            let from = i;
            while chars.get(i).is_some_and(|c| c.is_alphabetic()) {
                i += 1;
            }
            let word: String = chars[from..i].iter().collect();
            let raw = fold(&word);
            let mixed = (from > 0 && chars[from - 1].is_ascii_digit())
                || chars.get(i).is_some_and(char::is_ascii_digit);
            let unit = matches!(raw.as_str(), "fl" | "ft" | "kt" | "nm");
            if mixed && raw.chars().count() <= 2 && !unit {
                for l in raw.chars() {
                    out.push(Token {
                        raw: l.to_string(),
                        kind: letter(l),
                        brk,
                    });
                    brk = false;
                }
            } else {
                let mut cs = raw.chars();
                let kind = match (cs.next(), cs.next()) {
                    (Some(l), None) if word != raw || !matches!(l, 'a' | 'e' | 'i' | 'o') => {
                        letter(l)
                    }
                    _ => Kind::Unknown,
                };
                out.push(Token { raw, kind, brk });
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

/// Characters a token adds to a call sign.
fn callsign_chars(tokens: &[Token], i: usize, lang: Lang) -> String {
    match &tokens[i].kind {
        Kind::Piece(Elem::Digit(d)) => d.to_string(),
        Kind::Piece(Elem::Teen(n)) => n.to_string(),
        Kind::Piece(Elem::Tens(n)) => match tokens.get(i + 1).map(|t| &t.kind) {
            Some(Kind::Piece(Elem::Digit(1..=9))) => n.to_string(),
            _ => format!("{n}0"),
        },
        Kind::Letter(c) => c.to_string(),
        _ => match homophone(&tokens[i].raw).filter(|_| lang == Lang::En) {
            Some(d) => d.to_string(),
            None => tokens[i].raw.clone(),
        },
    }
}

type Range = Option<(usize, usize)>;

fn find_callsign(tokens: &[Token], cs: &Callsign, lang: Lang) -> (CallsignMatch, Range) {
    let units: Vec<String> = (0..tokens.len())
        .map(|i| callsign_chars(tokens, i, lang))
        .collect();
    let spelled = |from: usize, target: &str| -> Option<usize> {
        let mut got = String::new();
        for (i, u) in units.iter().enumerate().skip(from) {
            got.push_str(u);
            if got == target {
                return Some(i + 1);
            }
            if !target.starts_with(&got) {
                return None;
            }
        }
        None
    };
    if let Some((telephony, number)) = &cs.airline {
        let words: Vec<String> = split(telephony).into_iter().map(|t| t.raw).collect();
        for from in 0..tokens.len() {
            let after = from + words.len();
            if words.is_empty()
                || after >= tokens.len()
                || !words
                    .iter()
                    .zip(&tokens[from..])
                    .all(|(w, t)| similar(&t.raw, w))
            {
                continue;
            }
            if let Some(to) = spelled(after, &fold(number)) {
                return (CallsignMatch::Full, Some((from, to)));
            }
            let to = (after..tokens.len())
                .find(|i| !matches!(tokens[*i].kind, Kind::Piece(_) | Kind::Letter(_)))
                .unwrap_or(tokens.len());
            if to > after {
                let heard = units[after..to].concat();
                let other = format!("{telephony} {}", heard.to_uppercase());
                return (CallsignMatch::Other(other), Some((from, to)));
            }
        }
    }
    let full: String = fold(&cs.written)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let has_letter = |s: &str| s.bytes().any(|b| b.is_ascii_alphabetic());
    if !has_letter(&full) {
        return (CallsignMatch::None, None);
    }
    for from in 0..tokens.len() {
        if let Some(to) = spelled(from, &full) {
            return (CallsignMatch::Full, Some((from, to)));
        }
    }
    let len = full.len();
    let mut short: Vec<String> = (1..len.saturating_sub(2))
        .map(|i| full[i..].to_string())
        .collect();
    if len > 4 {
        short.push(format!("{}{}", &full[..1], &full[len - 3..]));
        short.push(format!("{}{}", &full[..1], &full[len - 2..]));
    }
    // A short form counts only where a call sign is said, and never as the value of another slot.
    let place = |from: usize, to: usize| {
        let slot = from > 0
            && [
                "via", "runway", "short", "info", "squawk", "heading", "level", "qnh", "parking",
            ]
            .iter()
            .any(|c| tokens[from - 1].is(c));
        !slot && (from <= 5 || to == tokens.len())
    };
    for target in short.iter().filter(|s| has_letter(s)) {
        for from in (0..tokens.len()).rev() {
            if let Some(to) = spelled(from, target).filter(|to| place(from, *to)) {
                return (CallsignMatch::Suffix, Some((from, to)));
            }
        }
    }
    // Somebody else's registration: same first letter, similar length, first or last words.
    let is_unit = |t: &Token| {
        matches!(t.kind, Kind::Letter(_))
            || matches!(&t.kind, Kind::Piece(e) if !matches!(e, Elem::Garbled | Elem::Hundred | Elem::Hundreds(_) | Elem::Thousand))
    };
    for from in 0..tokens.len() {
        if from > 0 && is_unit(&tokens[from - 1]) || !matches!(tokens[from].kind, Kind::Letter(_)) {
            continue;
        }
        let to = (from..tokens.len())
            .find(|i| !is_unit(&tokens[*i]))
            .unwrap_or(tokens.len());
        let heard = units[from..to].concat();
        if place(from, to) && heard.len() + 1 >= len && heard.len() >= 4 && heard[..1] == full[..1]
        {
            return (CallsignMatch::Other(heard.to_uppercase()), Some((from, to)));
        }
    }
    (CallsignMatch::None, None)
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

fn station_prefix(tokens: &[Token], ctx: &ParseCtx) -> Option<usize> {
    ctx.stations.iter().find_map(|name| {
        let words = split(name);
        let same = !words.is_empty()
            && words.len() <= tokens.len()
            && words.iter().zip(tokens).all(|(w, t)| w.raw == t.raw);
        same.then_some(words.len())
    })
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
