//! Orders to the PM on the intercom, and the recogniser's vocabulary for the turn.

use atc_contracts::atc::{Lang, Profile};

use crate::numbers::{digits, runway_parts};
use crate::parse::{Intent, ParseCtx, parse};
use crate::words::{fold, phonetic, vocab};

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
pub fn parse_intercom(text: &str, lang: Lang) -> PmOrder {
    let folded = fold(text);
    let words: Vec<&str> = folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !matches!(*w, "pm" | "copiloto" | "copilot" | "pilot"))
        .collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    let asks = has(&[
        "peca", "pede", "pedir", "solicite", "solicita", "informe", "informa", "diga", "avise",
        "avisa", "chame", "chama", "reporte", "reporta", "ask", "request", "tell", "report",
        "call", "declare", "declara",
    ]);
    // "para" is also a preposition, so alone or first it means stop.
    if has(&["pare", "parar", "stop", "silencio", "quiet"])
        || words.first().is_some_and(|w| *w == "para")
        || has(&["cancela", "cancele", "cancel"]) && !has(&["mayday", "emergencia", "emergency"])
    {
        return PmOrder::Stop;
    }
    if has(&["coteje", "coteja", "cotejar", "readback"]) || folded.contains("read back") {
        return PmOrder::ReadBack;
    }
    if has(&["sintonize", "sintoniza", "sintonizar", "tune", "swap"])
        || has(&["troque", "troca", "mude", "muda", "change", "switch"])
            && has(&["frequencia", "frequency", "radio"])
    {
        return PmOrder::Tune;
    }
    if has(&["squawk", "transponder", "acione"]) {
        return PmOrder::Squawk;
    }
    let repeat = has(&["repita", "repete", "repetir", "repeat"]) || folded.contains("say again");
    if repeat && !asks {
        return PmOrder::Repeat;
    }
    let vocabulary = |w: &&str| !matches!(*w, "peca" | "pede" | "pedir" | "ask" | "tell");
    let call = words
        .iter()
        .copied()
        .filter(vocabulary)
        .collect::<Vec<_>>()
        .join(" ");
    let as_request = match lang {
        Lang::En => format!("request {call}"),
        Lang::Pt => format!("solicito {call}"),
    };
    // As said first: "diga que livramos a pista" is a report, not a request.
    for text in [&call, &as_request] {
        let intent = parse(text, lang, &ParseCtx::default()).intent;
        match intent {
            Intent::Unknown
            | Intent::Readback
            | Intent::Acknowledge
            | Intent::Affirm
            | Intent::Negative
            | Intent::Correction
            | Intent::Unable
            | Intent::Standby
            | Intent::InitialCall => {}
            _ => return PmOrder::Transmit(intent),
        }
    }
    if has(&[
        "sim",
        "afirmativo",
        "positivo",
        "confirmo",
        "ok",
        "yes",
        "affirm",
        "affirmative",
    ]) {
        return PmOrder::Yes;
    }
    if has(&["nao", "negativo", "no", "negative"]) {
        return PmOrder::No;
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
        if !matches!(*concept, "" | "greet") {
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
