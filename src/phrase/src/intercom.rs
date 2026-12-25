//! Orders to the PM on the intercom, and the recogniser's vocabulary for the turn.

use atc_contracts::atc::{Lang, Profile};

use crate::numbers::{digits, runway_parts};
use crate::parse::{Intent, ParseCtx, parse, too_long};
use crate::words::{concept, fold, phonetic, vocab};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PmOrder {
    /// Make this call on the radio.
    Transmit(Intent),
    ReadBack,
    Tune,
    Squawk,
    Stop,
    Repeat,
    Yes,
    No,
    Unknown,
}

/// "PM, peça táxi", "PM, pare", "PM, sintonize", "repete".
///
/// Stopping always wins; an order needs an order verb or a short sentence that is the call itself.
/// Anything else, and any negated order, is `Unknown`.
pub fn parse_intercom(text: &str, lang: Lang) -> PmOrder {
    if too_long(text) {
        return PmOrder::Unknown;
    }
    let folded = fold(text).replace(['\'', '’'], "");
    // Address, hesitation, politeness and "can you" come before the order and mean nothing.
    let words: Vec<&str> = folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .filter(|w| {
            !matches!(
                *w,
                "pm" | "copiloto"
                    | "copilot"
                    | "uh"
                    | "ah"
                    | "eh"
                    | "hm"
                    | "um"
                    | "e"
                    | "por"
                    | "favor"
                    | "please"
                    | "agora"
                    | "now"
            )
        })
        .collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let pair = |a: &str, b: &str| words.windows(2).any(|w| w == [a, b]);
    let negated = has(&[
        "nao", "nunca", "nem", "jamais", "not", "dont", "never", "wont", "cannot", "cant",
        "shouldnt",
    ]);
    let emergency = has(&["mayday", "pan", "emergencia", "emergency"]);
    let first = words.first().copied().unwrap_or("");
    let after_no = words
        .iter()
        .copied()
        .find(|w| !matches!(*w, "nao" | "no"))
        .unwrap_or("");
    // "para" is also a preposition: it means stop first in the sentence or in "para com isso".
    if has(&[
        "pare", "parar", "stop", "silencio", "silence", "quiet", "quieto", "quieta", "calado",
        "cala", "chega", "abort", "aborta", "aborte", "abortar",
    ]) || after_no == "para"
        || pair("para", "com")
        || pair("shut", "up")
        || has(&["cancela", "cancele", "cancel"]) && !emergency
        || negated
            && has(&[
                "transmita",
                "transmite",
                "transmitir",
                "transmit",
                "fala",
                "fale",
                "falar",
                "talk",
                "speak",
            ])
    {
        return PmOrder::Stop;
    }
    if words.len() <= 3 {
        if matches!(first, "nao" | "no" | "negativo" | "negative" | "nope")
            && words[1..]
                .iter()
                .all(|w| matches!(*w, "nao" | "no" | "obrigado" | "thanks"))
        {
            return PmOrder::No;
        }
        if matches!(
            first,
            "sim"
                | "afirmativo"
                | "positivo"
                | "confirmo"
                | "confirma"
                | "confirmado"
                | "ok"
                | "yes"
                | "affirm"
                | "affirmative"
                | "confirm"
                | "confirmed"
        ) && !negated
        {
            return PmOrder::Yes;
        }
    }
    if negated || text.contains('?') {
        return PmOrder::Unknown;
    }
    let start = words
        .iter()
        .position(|w| {
            !matches!(
                *w,
                "pode" | "poderia" | "can" | "could" | "you" | "voce" | "go" | "ahead" | "and"
            )
        })
        .unwrap_or(words.len());
    let words = &words[start..];
    let Some((verb, rest)) = words.split_first() else {
        return PmOrder::Unknown;
    };
    let rest_has = |list: &[&str]| rest.iter().any(|w| list.contains(w));
    match *verb {
        "coteje" | "coteja" | "cotejar" | "readback" => return PmOrder::ReadBack,
        "read" if rest.first() == Some(&"back") => return PmOrder::ReadBack,
        "sintonize" | "sintoniza" | "sintonizar" | "tune" | "swap" => return PmOrder::Tune,
        "troque" | "troca" | "trocar" | "mude" | "muda" | "mudar" | "change" | "switch"
            if rest_has(&["frequencia", "frequency", "radio"]) =>
        {
            return PmOrder::Tune;
        }
        "squawk" | "acione" | "aciona" => return PmOrder::Squawk,
        "set" | "ajuste" | "coloque" | "coloca" if rest_has(&["squawk", "transponder"]) => {
            return PmOrder::Squawk;
        }
        "repita" | "repete" | "repetir" | "repeat" => return PmOrder::Repeat,
        "say" if rest.first() == Some(&"again") => return PmOrder::Repeat,
        _ => {}
    }
    let ordered = matches!(
        *verb,
        "peca"
            | "pede"
            | "pedir"
            | "solicite"
            | "solicita"
            | "solicitar"
            | "informe"
            | "informa"
            | "diga"
            | "avise"
            | "avisa"
            | "chame"
            | "chama"
            | "reporte"
            | "reporta"
            | "transmita"
            | "transmite"
            | "declare"
            | "declara"
            | "ask"
            | "request"
            | "tell"
            | "report"
            | "call"
            | "transmit"
            | "say"
    );
    let call = if ordered { rest } else { words }.join(" ");
    let ctx = ParseCtx::default();
    // Without an order verb every word must belong to the call: "nice landing" is a remark.
    let bare = |w: &&str| {
        concept(w, lang).is_some_and(|c| c != "greet" && c != "negative")
            || crate::numbers::number_word(w, lang).is_some()
    };
    if !ordered && !(words.len() <= 6 && words.iter().all(bare)) {
        return PmOrder::Unknown;
    }
    let as_request = match lang {
        Lang::En => format!("request {call}"),
        Lang::Pt => format!("solicito {call}"),
    };
    // As said first: "diga que livramos a pista" is a report, not a request.
    let noun = ordered || words.len() <= 2 && concept(verb, lang) != Some("");
    for text in [Some(&call), noun.then_some(&as_request)]
        .into_iter()
        .flatten()
    {
        match parse(text, lang, &ctx).intent {
            Intent::Unknown
            | Intent::Readback
            | Intent::Acknowledge
            | Intent::Affirm
            | Intent::Negative
            | Intent::Correction
            | Intent::Unable
            | Intent::Standby
            | Intent::InitialCall => {}
            intent => return PmOrder::Transmit(intent),
        }
    }
    PmOrder::Unknown
}

/// Closed vocabulary of this turn for the recogniser: this turn's names first, then the grammar's words.
pub fn hints(ctx: &ParseCtx, lang: Lang) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let spell = |text: &str| {
        text.chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| {
                if c.is_ascii_digit() {
                    digits(&c.to_string(), lang)
                } else {
                    phonetic(c, lang).to_string()
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    if let Some(cs) = &ctx.callsign {
        out.push(match &cs.airline {
            Some((telephony, number)) => format!("{telephony} {}", spell(number)),
            None => spell(&cs.written),
        });
    }
    out.extend(ctx.stations.iter().cloned());
    for r in ctx.runways.iter().filter(|r| runway_parts(r).is_some()) {
        out.push(crate::render::spoken_runway(r, profile_of(lang)));
    }
    out.extend(ctx.vias.iter().map(|v| spell(v)));
    out.extend(ctx.names.iter().cloned());
    for (concept, words) in vocab(lang) {
        if !matches!(*concept, "" | "greet" | "skip") {
            out.extend(words.split(' ').map(str::to_string));
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|w| !w.is_empty() && seen.insert(w.clone()));
    out
}

fn profile_of(lang: Lang) -> Profile {
    match lang {
        Lang::En => Profile::IcaoEn,
        Lang::Pt => Profile::DeceaPt,
    }
}
