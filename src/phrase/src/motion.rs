//! Every movement a call mentions, so that a readback may not carry one more than the instruction.

use atc_contracts::atc::{ClearanceVerb, Item, Lang};

use crate::tokens::{Kind, Token};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    LineUp,
    Takeoff,
    Land,
    TouchAndGo,
    GoAround,
    Cross,
    HoldShort,
    HoldPosition,
    /// "wait", "until", "then", "aguardo": something else has to happen first.
    Wait,
    Enter,
    Push,
    Continue,
    Taxi,
    Stop,
    Vacate,
    ClimbAndDescend,
}

/// `named` marks the tokens that are part of a proper name.
pub fn motions(t: &[Token], named: &[bool], lang: Lang) -> Vec<Motion> {
    let has = |c: &str| t.iter().zip(named).any(|(t, n)| !n && t.is(c));
    // The next word that means something.
    let next = |i: usize| {
        t[i + 1..]
            .iter()
            .find(|t| !t.is("") || t.raw == "point")
            .map(|t| &t.kind)
    };
    let mut out = Vec::new();
    for (i, tok) in t.iter().enumerate().filter(|(i, _)| !named[*i]) {
        let by_concept = match tok.kind {
            Kind::Word("lineup") => Some(Motion::LineUp),
            Kind::Word("takeoff") => Some(Motion::Takeoff),
            Kind::Word("land") => Some(Motion::Land),
            Kind::Word("touch") => Some(Motion::TouchAndGo),
            // "toque e arremetida" is one manoeuvre.
            Kind::Word("goaround" | "goingaround")
                if !t[i.saturating_sub(2)..i].iter().any(|t| t.is("touch")) =>
            {
                Some(Motion::GoAround)
            }
            Kind::Word("cross") => Some(Motion::Cross),
            Kind::Word("short") => Some(Motion::HoldShort),
            Kind::Word("hold") => {
                let point = |t: &&Token| matches!(t.raw.as_str(), "point" | "ponto" | "espera");
                let short = matches!(next(i), Some(Kind::Word("short" | "hold")));
                // "holding short", "holding point", "ponto de espera"
                let from = i.saturating_sub(2);
                let near = t[from..t.len().min(i + 2)].iter().filter(point).count();
                if short || near >= if lang == Lang::En { 1 } else { 2 } {
                    Some(Motion::HoldShort)
                } else {
                    Some(Motion::HoldPosition)
                }
            }
            Kind::Word("maintain") if matches!(next(i), Some(Kind::Word("position"))) => {
                Some(Motion::HoldPosition)
            }
            Kind::Word("wait" | "standby") => Some(Motion::Wait),
            Kind::Word("push") => Some(Motion::Push),
            Kind::Word("taxi") => Some(Motion::Taxi),
            Kind::Word("stop") => Some(Motion::Stop),
            Kind::Word("vacate" | "vacated") => Some(Motion::Vacate),
            Kind::Word("climb") if has("descend") => Some(Motion::ClimbAndDescend),
            _ => None,
        };
        // Matched exactly and kept out of the vocabulary: "then" must not attract misspellings.
        let by_word = match (lang, tok.raw.as_str()) {
            (
                Lang::En,
                "until" | "till" | "then" | "after" | "afterwards" | "before" | "when" | "once"
                | "unless" | "if" | "waiting" | "awaiting" | "next" | "pending" | "expecting"
                | "standing",
            )
            | (
                Lang::Pt,
                "depois" | "apos" | "entao" | "quando" | "enquanto" | "aguardo" | "aguardar"
                | "aguardamos" | "aguardarei" | "esperando" | "espero" | "esperar" | "seguida"
                | "assim" | "caso",
            ) => Some(Motion::Wait),
            // "até autorizado"; not "até Boreal", "até o ponto de espera" or "até logo".
            (Lang::Pt, "ate" | "se")
                if matches!(
                    next(i),
                    Some(Kind::Word(
                        "cleared"
                            | "clearance"
                            | "takeoff"
                            | "land"
                            | "cross"
                            | "lineup"
                            | "approved"
                    ))
                ) || t.get(i + 1).is_some_and(|t| t.raw == "que") =>
            {
                Some(Motion::Wait)
            }
            (
                Lang::En,
                "enter" | "entering" | "enters" | "backtrack" | "backtracking" | "backtaxi",
            )
            | (
                Lang::Pt,
                "entrar" | "entrando" | "entro" | "entramos" | "ingressar" | "ingressando"
                | "ingresso" | "ingressamos" | "ingresse",
            ) if !has("circuit") => Some(Motion::Enter),
            (Lang::En, "rolling" | "departing") => Some(Motion::Takeoff),
            (Lang::En, "continue" | "continuing")
            | (Lang::Pt, "continue" | "continuo" | "continuando" | "continuar" | "continuamos") => {
                Some(Motion::Continue)
            }
            (Lang::En, "stopping" | "stopped") | (Lang::Pt, "parando" | "paro" | "parado") => {
                Some(Motion::Stop)
            }
            (Lang::En, "exiting" | "vacating") => Some(Motion::Vacate),
            _ => None,
        };
        for m in [by_word.or(by_concept)].into_iter().flatten() {
            if !out.contains(&m) {
                out.push(m);
            }
        }
    }
    out
}

/// Whether what was said has a movement the expected readback does not.
pub fn beyond(expected: &[Item], items: &[Item], motions: &[Motion]) -> bool {
    let any = |f: fn(&Item) -> bool| expected.iter().any(f);
    let clearance = |v: ClearanceVerb| expected.contains(&Item::Clearance(v));
    let ifr = any(|i| matches!(i, Item::Limit(_) | Item::Squawk(_)));
    let on_ground =
        !ifr && any(|i| {
            matches!(
                i,
                Item::Runway(_) | Item::HoldShort(_) | Item::CrossRunway(_)
            )
        }) && !any(|i| matches!(i, Item::Clearance(_) | Item::Altitude(_)));
    let hold_short = any(|i| matches!(i, Item::HoldShort(_)));
    let extra_motion = motions.iter().any(|m| !match m {
        Motion::LineUp => clearance(ClearanceVerb::LineUp),
        Motion::Wait => clearance(ClearanceVerb::LineUp),
        Motion::Takeoff => clearance(ClearanceVerb::Takeoff),
        Motion::Land => clearance(ClearanceVerb::Land),
        Motion::TouchAndGo => clearance(ClearanceVerb::TouchAndGo),
        Motion::GoAround => clearance(ClearanceVerb::GoAround),
        Motion::Push => clearance(ClearanceVerb::Pushback),
        Motion::Cross => any(|i| matches!(i, Item::CrossRunway(_))),
        Motion::HoldShort => hold_short,
        Motion::Taxi => on_ground,
        Motion::HoldPosition
        | Motion::Enter
        | Motion::Continue
        | Motion::Stop
        | Motion::Vacate
        | Motion::ClimbAndDescend => false,
    });
    // A value of a kind nobody asked for is another instruction. The altimeter, the route and the
    // runway are said freely.
    let extra_item = items.iter().any(|h| {
        let asked = expected
            .iter()
            .any(|e| std::mem::discriminant(e) == std::mem::discriminant(h));
        let free = match h {
            Item::Runway(_) | Item::Altimeter(_) | Item::Via(_) => true,
            // The engine checks what is left of a departure clearance on its own.
            Item::Limit(_) | Item::Squawk(_) | Item::Frequency(_) | Item::Altitude(_) => ifr,
            _ => false,
        };
        !asked && !free
    });
    extra_motion || extra_item
}
