//! Deterministic readback check (doc 05 §9.2).

use std::mem::discriminant;

use atc_contracts::atc::Item;

use crate::motion::beyond;
use crate::numbers::runway_parts;
use crate::parse::{Intent, Parsed};
use crate::tokens::name_key;

/// Both lists carry the expected items, ready for `RequestReadback` and `CorrectReadback`.
///
/// `Complete` needs positive proof: every item matches and nothing suspicious is left over.
/// `Wrong` wins over `Missing`. The call sign is judged by the caller through `Parsed::callsign`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Readback {
    Complete,
    Missing(Vec<Item>),
    Wrong(Vec<Item>),
}

pub fn check_readback(expected: &[Item], heard: &Parsed) -> Readback {
    if expected.is_empty() {
        return Readback::Complete;
    }
    // A refusal, a question or a request may repeat the values without accepting them.
    if heard.negated || matches!(heard.intent, Intent::SayAgain | Intent::Unable) {
        return Readback::Missing(expected.to_vec());
    }
    let (mut missing, mut wrong) = (Vec::new(), Vec::new());
    for want in expected {
        let said: Vec<&Item> = heard
            .items
            .iter()
            .filter(|h| discriminant(*h) == discriminant(want))
            .collect();
        let extra = said.iter().any(|h| !expected.iter().any(|e| same(e, h)));
        if said.iter().any(|h| same(want, h)) {
            // The right value next to another one of the same kind is not a clear readback.
            if extra {
                wrong.push(want.clone());
            }
        } else if extra {
            wrong.push(want.clone());
        } else {
            missing.push(want.clone());
        }
    }
    if !wrong.is_empty() {
        Readback::Wrong(wrong)
    } else if heard.doubt || beyond(expected, &heard.items, &heard.motions) {
        // One more action, or one that has to come first, is not what was instructed.
        Readback::Missing(expected.to_vec())
    } else if !missing.is_empty() {
        Readback::Missing(missing)
    } else {
        Readback::Complete
    }
}

pub fn same(want: &Item, heard: &Item) -> bool {
    match (want, heard) {
        (Item::Runway(a), Item::Runway(b))
        | (Item::HoldShort(a), Item::HoldShort(b))
        | (Item::CrossRunway(a), Item::CrossRunway(b)) => {
            match (runway_parts(a), runway_parts(b)) {
                (Some(a), Some(b)) => a == b,
                (None, None) => name_key(a) == name_key(b),
                _ => false,
            }
        }
        (Item::Heading(a), Item::Heading(b)) => a % 360 == b % 360,
        (Item::Limit(a), Item::Limit(b)) => name_key(a) == name_key(b),
        // Only the unit that was said is compared.
        (Item::Altimeter(a), Item::Altimeter(b)) => {
            (b.hpa != 0 || b.inhg_x100 != 0)
                && (b.hpa == 0 || a.hpa == b.hpa)
                && (b.inhg_x100 == 0 || a.inhg_x100 == b.inhg_x100)
        }
        _ => want == heard,
    }
}
