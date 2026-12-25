//! Transmission validator: deny by default (doc 08 §3.5, steps 3 and 4).

use std::collections::{BTreeMap, BTreeSet};

use atc_contracts::atc::{Action, Item, Rendered};

use crate::parse::{CallsignMatch, is_question, too_long};
use crate::render::RenderCtx;
use crate::scan::Slot;
use crate::tokens::{Kind, Lexed, lex};
use crate::words::{fold, phonetic};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reject {
    Empty,
    TooLong,
    /// Markdown, emoji, quotes, line breaks or any other symbol.
    Markup,
    /// "Claro, ...", "As a controller, ...".
    MetaText,
    /// Does not start with the recipient's call sign.
    Format,
    UngroundedNumber(String),
    UngroundedWord(String),
    UnauthorizedClearance,
    /// Something the reference says is not in the text.
    MissingValue(String),
    /// All values are known, but one is attached to the wrong thing.
    Mismatch,
}

/// Characters allowed beyond the length of the reference, for courtesy words.
const EXTRA_CHARS: usize = 60;

const META: [&str; 10] = [
    "claro",
    "certo",
    "certamente",
    "resposta",
    "sure",
    "certainly",
    "course",
    "okay",
    "assistant",
    "controlador",
];

/// Accepts `text` only when it says exactly what `reference` says, give or take courtesy words.
pub fn validate(
    text: &str,
    reference: &Rendered,
    action: &Action,
    ctx: &RenderCtx,
) -> Result<(), Reject> {
    if text.trim().is_empty() {
        return Err(Reject::Empty);
    }
    if too_long(text)
        || too_long(&reference.spoken)
        || too_long(&reference.written)
        || text.chars().count() > reference.spoken.chars().count() + EXTRA_CHARS
    {
        return Err(Reject::TooLong);
    }
    if !text
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, ' ' | ',' | '.' | '\'' | '-' | '?' | ';'))
    {
        return Err(Reject::Markup);
    }
    // The written form is the same content; an airport code there is one word.
    let spoken = compare(text, &reference.spoken, reference, action, ctx);
    match spoken {
        Err(_) if compare(text, &reference.written, reference, action, ctx).is_ok() => Ok(()),
        result => result,
    }
}

fn compare(
    text: &str,
    said: &str,
    reference: &Rendered,
    action: &Action,
    ctx: &RenderCtx,
) -> Result<(), Reject> {
    let lang = ctx.profile.lang();
    let parse_ctx = ctx.parse_ctx();
    let got = lex(text, lang, &parse_ctx, false);
    let want = lex(said, lang, &parse_ctx, false);
    let raws = |l: &Lexed| -> BTreeSet<String> { l.tokens.iter().map(|t| t.raw.clone()).collect() };
    let (got_raws, mut known) = (raws(&got), raws(&want));
    if META
        .iter()
        .any(|m| got_raws.contains(*m) && !known.contains(*m))
    {
        return Err(Reject::MetaText);
    }
    known.extend(raws(&lex(&reference.written, lang, &parse_ctx, false)));
    for name in &reference.grounding.names {
        known.extend(
            fold(name)
                .split(|c: char| !c.is_alphanumeric())
                .map(str::to_string),
        );
    }
    let is_broadcast = matches!(action, Action::Atis(_));
    if !is_broadcast
        && (got.callsign_at != Some(0) || matches!(got.callsign, CallsignMatch::Other(_)))
    {
        return Err(Reject::Format);
    }

    for t in &got.tokens {
        match &t.kind {
            Kind::Num(n) if !reference.grounding.numbers.contains(&n.text()) => {
                return Err(Reject::UngroundedNumber(n.text()));
            }
            Kind::Letter(c) if !reference.grounding.words.contains(phonetic(*c, lang)) => {
                return Err(Reject::UngroundedWord(t.raw.clone()));
            }
            Kind::Word("cleared" | "approved") if !known.contains(&t.raw) => {
                return Err(Reject::UnauthorizedClearance);
            }
            Kind::Word("" | "greet") => {}
            Kind::Word(_) | Kind::Unknown | Kind::Piece(_) if !known.contains(&t.raw) => {
                return Err(Reject::UngroundedWord(t.raw.clone()));
            }
            _ => {}
        }
    }

    if is_question(text, &got.tokens, lang) && !is_question(said, &want.tokens, lang) {
        return Err(Reject::Mismatch);
    }
    // "cleared for takeoff, left": nothing is said more often than in the reference.
    let count = |l: &Lexed| {
        let mut words: BTreeMap<String, usize> = BTreeMap::new();
        for t in &l.tokens {
            let key = match &t.kind {
                Kind::Word("" | "greet") => continue,
                Kind::Word(c) => *c,
                Kind::Unknown => t.raw.as_str(),
                _ => continue,
            };
            *words.entry(key.to_string()).or_default() += 1;
        }
        words
    };
    let written = count(&lex(&reference.written, lang, &parse_ctx, false));
    let wanted = count(&want);
    let most = |w: &str| {
        let times = |m: &BTreeMap<String, usize>| m.get(w).copied().unwrap_or(0);
        times(&wanted).max(times(&written))
    };
    if let Some((word, _)) = count(&got).iter().find(|(w, n)| **n > most(w)) {
        return Err(Reject::UngroundedWord(word.clone()));
    }

    // Every word that carries meaning in the reference must be said.
    let concepts: BTreeSet<&str> = got
        .tokens
        .iter()
        .filter_map(|t| match t.kind {
            Kind::Word(c) => Some(c),
            _ => None,
        })
        .collect();
    for t in &want.tokens {
        let said = match &t.kind {
            Kind::Word("" | "greet") => true,
            // "climb to 5000 feet" is as good as "climb to altitude 5000 feet".
            Kind::Word("altitude")
                if concepts.contains("climb") || concepts.contains("descend") =>
            {
                true
            }
            Kind::Word(c) => concepts.contains(c),
            Kind::Unknown => got_raws.contains(&t.raw),
            _ => true,
        };
        if !said {
            return Err(Reject::MissingValue(t.raw.clone()));
        }
    }

    let (got, want) = (got.scan, want.scan);
    let sorted = |mut slots: Vec<(Slot, String)>| {
        // Stable: "wind 270 at 8" keeps its order inside the slot.
        slots.sort_by_key(|(s, _)| *s);
        slots
    };
    let (got_slots, want_slots) = (sorted(got.slots), sorted(want.slots));
    if let Some((_, n)) = want_slots
        .iter()
        .find(|(_, n)| !got_slots.iter().any(|(_, g)| g == n))
    {
        return Err(Reject::MissingValue(n.clone()));
    }
    let covers = |a: &[Item], b: &[Item]| a.iter().all(|i| b.contains(i));
    if got.doubts > want.doubts
        || got_slots != want_slots
        || got.letters != want.letters
        || !covers(&got.items, &want.items)
        || !covers(&want.items, &got.items)
    {
        return Err(Reject::Mismatch);
    }
    Ok(())
}
