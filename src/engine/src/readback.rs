//! What the pilot still owes the controller, and what happens while it is owed (doc 05 §9).

use std::mem::discriminant;

use atc_contracts::atc::{Action, Item, Lang, Rendered, Station};
use atc_phrase::{Intent, Parsed, Readback, RenderCtx, check_readback, render};

use crate::World;
use crate::state::{Alert, Engine, Output, Pending};

/// Bad readbacks after which an instruction that only informs stops holding the flight.
const GIVE_UP: u32 = 4;

/// Result of a readback and what is still owed after it.
pub(crate) struct Verdict {
    pub result: Readback,
    pub left: Vec<Item>,
}

/// Not in force before an answer. Nothing in a "direct" or in a taxi to the stand has to be read
/// back, but the pilot has to say something.
pub(crate) fn owes_answer(action: &Action) -> bool {
    match action {
        Action::RedirectTo { .. } => false,
        Action::Direct { .. } | Action::Taxi { .. } => true,
        _ => !action.readback().is_empty(),
    }
}

/// Gives a value and allows nothing.
pub(crate) fn informs_only(action: &Action) -> bool {
    matches!(action, Action::ExpectApproach { .. })
}

/// A new one of these replaces the old one.
pub(crate) fn same_kind(a: &Action, b: &Action) -> bool {
    use Action as A;
    let group = |x: &Action| match x {
        A::Taxi { .. } | A::TaxiCorrection { .. } => 1,
        A::Takeoff { .. } | A::VfrTakeoff { .. } => 2,
        A::Land { .. } | A::TouchAndGo { .. } | A::ContinueApproach { .. } | A::GoAround { .. } => {
            3
        }
        A::Climb { .. } | A::Descend { .. } | A::CheckAltitude { .. } => 4,
        A::Heading { .. } | A::Direct { .. } | A::ResumeNav => 5,
        _ => 0,
    };
    a.name() == b.name() || (group(a) != 0 && group(a) == group(b))
}

/// Asks for something or reports, rather than answers.
pub(crate) fn asks(intent: Intent) -> bool {
    use Intent as I;
    matches!(
        intent,
        I::RequestIfrClearance
            | I::RequestVfrDeparture
            | I::RequestPushback
            | I::RequestTaxi
            | I::RequestProgressiveTaxi
            | I::RequestTakeoff
            | I::RequestLineUp
            | I::RequestRunwayCrossing
            | I::RequestClimb
            | I::RequestDescent
            | I::RequestDirect
            | I::RequestVectors
            | I::RequestApproach
            | I::RequestLanding
            | I::RequestTouchAndGo
            | I::RequestFrequencyChange
            | I::RequestWeather
            | I::RequestParking
            | I::InitialCall
            | I::PositionReport
            | I::ReportAltitude
    )
}

/// Never judged as a readback, whatever values come with it.
fn escapes(intent: Intent) -> bool {
    use Intent as I;
    matches!(
        intent,
        I::Mayday
            | I::PanPan
            | I::CancelEmergency
            | I::MinimumFuel
            | I::SayAgain
            | I::Standby
            | I::Unable
            | I::RadioCheck
            | I::ReportGoAround
    )
}

/// Answers rather than asks.
pub(crate) fn is_reply(p: &Parsed) -> bool {
    matches!(
        p.intent,
        Intent::Readback
            | Intent::Acknowledge
            | Intent::Affirm
            | Intent::Negative
            | Intent::Correction
    ) || (p.intent == Intent::Unknown && !p.items.is_empty())
}

fn same(want: &Item, heard: &Item) -> bool {
    let mut one = atc_phrase::parse("", Lang::En, &Default::default());
    one.items = vec![heard.clone()];
    check_readback(std::slice::from_ref(want), &one) == Readback::Complete
}

impl Engine {
    /// Was the fix or the stand of `action` said? `Some(false)`: another one was.
    fn named(&self, w: &World, action: &Action, p: &Parsed) -> Option<bool> {
        let said = p.normalized.to_lowercase();
        let words: Vec<&str> = said.split_whitespace().collect();
        match action {
            Action::Direct { fix } => {
                let has = |id: &str| words.contains(&id.to_lowercase().as_str());
                if has(fix) {
                    return Some(true);
                }
                self.fixes(w).any(|(id, _)| has(id)).then_some(false)
            }
            Action::Taxi {
                parking: Some(name),
                ..
            } => {
                const PLACES: [&str; 5] = ["stand", "gate", "box", "parking", "posição"];
                let at = words.iter().position(|x| PLACES.contains(x))?;
                let heard = words[at + 1..].first()?;
                let name = name.to_lowercase();
                let want = name.split_whitespace().last()?;
                let number = |s: &str| s.trim_start_matches('0').to_string();
                let plain = heard.chars().all(|c| c.is_ascii_alphanumeric());
                plain.then(|| number(heard) == number(want))
            }
            _ => None,
        }
    }

    /// `None` when the transmission is not about what is pending with this station.
    pub(crate) fn verdict(&self, w: &World, s: &Station, p: &Parsed) -> Option<Verdict> {
        let pending: &Pending = self.st.pending.as_ref().filter(|x| x.station.id == s.id)?;
        if !pending.hard || escapes(p.intent) {
            return None;
        }
        let mut all = pending.action.readback();
        // Only the altimeter setting is owed, but a runway said with it has to be the right one.
        if let Action::ExpectApproach { runway, .. } = &pending.action
            && p.items.iter().any(|i| matches!(i, Item::Runway(_)))
        {
            all.push(Item::Runway(runway.clone()));
        }
        let first = check_readback(&all, p);
        let named = self.named(w, &pending.action, p);
        let carries = |by: &dyn Fn(&Item, &Item) -> bool| {
            all.iter().any(|i| p.items.iter().any(|h| by(i, h)))
        };
        let about = if asks(p.intent) {
            // Another altitude is another request; the same one is this instruction misread.
            named == Some(true) || carries(&same)
        } else {
            named.is_some() || carries(&|i, h| discriminant(i) == discriminant(h))
        };
        let complete = first == Readback::Complete && !all.is_empty();
        if !(is_reply(p) || about || complete) {
            return None;
        }
        if named == Some(false) {
            let left = pending.left.clone();
            let result = Readback::Wrong(vec![]);
            return Some(Verdict { result, left });
        }
        if all.is_empty() {
            // Nothing to compare: any plain answer will do.
            let asked = p.normalized.to_lowercase();
            let asked = asked
                .split_whitespace()
                .any(|x| matches!(x, "request" | "requesting" | "solicita" | "solicito"));
            let left = vec![];
            let result = if p.negated || asked {
                Readback::Missing(vec![])
            } else {
                Readback::Complete
            };
            return Some(Verdict { result, left });
        }
        // An older readback said once more, perhaps because nobody confirmed it: unless it has
        // something that only the pending instruction has.
        let known = |(by, a): &(String, Action)| {
            let old = a.readback();
            let only_new = |h: &Item| all.iter().any(|i| same(i, h)) && !old.contains(h);
            *by == s.id
                && !old.is_empty()
                && !same_kind(a, &pending.action)
                && check_readback(&old, p) == Readback::Complete
                && !p.items.iter().any(only_new)
        };
        if !complete && self.st.accepted.iter().any(known) {
            return None;
        }
        let owed = |items: &[Item]| -> Vec<Item> {
            let left = pending.left.iter().filter(|i| items.contains(i));
            left.cloned().collect()
        };
        let (result, left) = match first {
            Readback::Complete => (Readback::Complete, vec![]),
            Readback::Missing(m) => {
                let left = owed(&m);
                if left.is_empty() {
                    (Readback::Complete, left)
                } else {
                    (Readback::Missing(left.clone()), left)
                }
            }
            Readback::Wrong(wrong) => {
                let rest: Vec<Item> = all.iter().filter(|i| !wrong.contains(i)).cloned().collect();
                let mut left = wrong.clone();
                if let Readback::Missing(m) = check_readback(&rest, p) {
                    left.extend(owed(&m));
                }
                (Readback::Wrong(wrong), left)
            }
        };
        Some(Verdict { result, left })
    }

    /// Answer to an incomplete readback. From the third on, the timer speaks (`watch_radio`).
    pub(crate) fn insist(&self, pending: &Pending, v: Verdict) -> Vec<Action> {
        let failures = pending.failures + 1;
        let last = informs_only(&pending.action) && failures >= GIVE_UP;
        match v.result {
            _ if failures == 2 || last => vec![Action::RequestReadback { items: v.left }],
            _ if failures > 2 => vec![],
            Readback::Wrong(items) => vec![Action::CorrectReadback { items }],
            _ => vec![Action::RequestReadback { items: v.left }],
        }
    }

    pub(crate) fn settle(&mut self, w: &World, v: Verdict, out: &mut Vec<Output>) {
        if let Some(id) = self.st.pending.as_ref().and_then(|p| p.strip) {
            let wrong: &[Item] = match &v.result {
                Readback::Wrong(items) => items,
                _ => &[],
            };
            self.mark_strip(id, &v.left, wrong);
        }
        if v.result == Readback::Complete {
            self.acknowledge(w, out);
            return;
        }
        let Some(p) = &mut self.st.pending else {
            return;
        };
        p.failures += 1;
        p.repeats = 0;
        p.left = v.left;
        p.corrected |= matches!(v.result, Readback::Wrong(_));
        out.push(Output::ReadbackBad(v.result));
        if p.failures > 1 {
            out.push(Output::Alert(Alert::ReadbackFailed));
        }
        if p.failures >= GIVE_UP && informs_only(&p.action) {
            self.drop_pending();
        }
    }

    /// While an answer is owed there is no next step and no handoff: only what replaces the
    /// instruction, or a go-around, may be said.
    pub(crate) fn one_step(&self, s: &Station, mut options: Vec<Action>) -> Vec<Action> {
        let Some(p) = self
            .st
            .pending
            .as_ref()
            .filter(|p| p.hard && p.station.id == s.id)
        else {
            return options;
        };
        let any = !options.is_empty();
        options.retain(|a| {
            let step = a.is_clearance() || !a.readback().is_empty();
            !step || same_kind(&p.action, a) || matches!(a, Action::GoAround { .. })
        });
        if any && !options.iter().any(|a| *a != Action::SayAgain) {
            let items = p.left.clone();
            options.insert(0, Action::RequestReadback { items });
        }
        options
    }

    /// "Confirm QNH 1011", or "negative, proceed direct AUREX".
    pub(crate) fn ask_again(
        &self,
        p: &Pending,
        negative: bool,
        items: &[Item],
        ctx: &RenderCtx,
    ) -> Rendered {
        let ctx = RenderCtx {
            first_contact: false,
            ..*ctx
        };
        let en = ctx.profile.lang() == Lang::En;
        let lead = match (negative, en) {
            // The last time is not a question.
            _ if informs_only(&p.action) && p.failures + 1 >= GIVE_UP => "",
            (true, true) => "negative, ",
            (true, false) => "negativo, ",
            (false, true) => "confirm ",
            (false, false) => "confirme ",
        };
        // Call sign first; a correction has its "negative" next.
        let (said, before) = if items.is_empty() {
            (render(&p.action, &ctx), 1)
        } else {
            let items = items.to_vec();
            (render(&Action::CorrectReadback { items }, &ctx), 2)
        };
        let again = |text: &str| {
            let parts: Vec<&str> = text.splitn(before + 1, ", ").collect();
            match (parts.first(), parts.get(before)) {
                (Some(who), Some(rest)) => format!("{who}, {lead}{rest}"),
                _ => text.to_string(),
            }
        };
        Rendered {
            spoken: again(&said.spoken),
            written: again(&said.written),
            grounding: said.grounding,
        }
    }
}
