//! Life cycle of a runway clearance: one judge of whether the runway is free, and what is said
//! when a clearance stops being valid (doc 05 §13).

use atc_airport::{Airport, Element, Runway};
use atc_contracts::atc::{Action, Phase, Rendered, Role, Station};
use atc_contracts::geo::{Xy, diff180};
use atc_phrase::{Notice, render_notice};

use crate::World;
use crate::controllers::on_surface;
use crate::phase::final_view;
use crate::state::{Engine, Output};
use crate::surface::on_final;

/// Nobody enters a runway with traffic this close on the same final, in NM.
const FINAL_NM: f64 = 3.0;
/// A clearance already given survives until the traffic is this close: leaving takes a minute.
const FINAL_GIVEN_NM: f64 = 1.5;
/// Traffic on the opposite final is head-on.
const OPPOSITE_NM: f64 = 5.5;
const OPPOSITE_GIVEN_NM: f64 = 5.0;
/// Final of a runway that crosses this one.
const CROSSING_NM: f64 = 2.0;
/// Above this a taxiing aircraft is taking off or landing.
const FAST_KT: f64 = 40.0;
/// More than this from behind, and the runway is no longer the one to use.
const TAILWIND_KT: f64 = 10.0;
/// This close to a blocked runway there is nothing left to wait for.
pub(crate) const DECISION_NM: f64 = 1.0;

/// Why a runway clearance cannot be given, repeated, accepted or kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Blocked {
    Disconnected,
    /// Used up, or for another part of the flight.
    Past,
    Emergency,
    WrongRunway,
    /// The wind now favours another runway.
    NotInUse,
    Occupied,
    Departing,
    OnFinal,
    /// Traffic on a runway that crosses this one.
    Crossing,
}

impl Blocked {
    /// In the words `atc_phrase` knows in both languages.
    pub(crate) fn reason(self) -> Option<&'static str> {
        Some(match self {
            Self::Occupied => "traffic on the runway",
            Self::OnFinal => "traffic on final",
            Self::Departing => "traffic departing",
            Self::Crossing => "traffic on the crossing runway",
            Self::NotInUse => "runway change",
            Self::WrongRunway => "wrong runway",
            Self::Disconnected | Self::Past | Self::Emergency => return None,
        })
    }
}

/// Runway of a clearance to use it.
pub(crate) fn runway_of(action: &Action) -> Option<&String> {
    match action {
        Action::CrossRunway { runway }
        | Action::LineUp { runway }
        | Action::Takeoff { runway, .. }
        | Action::VfrTakeoff { runway, .. }
        | Action::Land { runway, .. }
        | Action::TouchAndGo { runway, .. } => Some(runway),
        _ => None,
    }
}

fn lands(action: &Action) -> bool {
    matches!(action, Action::Land { .. } | Action::TouchAndGo { .. })
}

fn takes_off(action: &Action) -> bool {
    matches!(action, Action::Takeoff { .. } | Action::VfrTakeoff { .. })
}

fn cross(a: &Runway, b: &Runway) -> bool {
    let line = |r: &Runway| {
        let (sin, cos) = r.heading_true.to_radians().sin_cos();
        let h = r.length_m / 2.0;
        let at = |k: f64| Xy {
            x: r.center.x + k * sin,
            y: r.center.y + k * cos,
        };
        (at(-h), at(h))
    };
    let side = |r: &Runway, p: Xy| r.axis(p).1;
    let ((a0, a1), (b0, b1)) = (line(a), line(b));
    side(a, b0) * side(a, b1) <= 0.0 && side(b, a0) * side(b, a1) <= 0.0
}

impl Engine {
    pub(crate) fn cleared_takeoff(&self) -> bool {
        self.st.grant.as_ref().is_some_and(takes_off)
    }

    pub(crate) fn cleared_to_land(&self) -> bool {
        self.st.grant.as_ref().is_some_and(lands)
    }

    /// Said already, read back or not.
    pub(crate) fn given(&self, action: &Action) -> bool {
        let pending = self.st.pending.as_ref().map(|p| &p.action);
        [pending, self.st.grant.as_ref()]
            .into_iter()
            .flatten()
            .any(|g| g.name() == action.name() && runway_of(g) == runway_of(action))
    }

    /// May `action` be given, said again, read back or stay in force now? Everything that is not
    /// a runway clearance may, but for a go-around of an aircraft that is on the ground.
    pub(crate) fn runway_permit(&self, w: &World, action: &Action) -> Result<(), Blocked> {
        use Phase as P;
        let phase = self.st.phase;
        if !w.connected {
            return Err(Blocked::Disconnected);
        }
        let Some(runway) = runway_of(action) else {
            let done = matches!(action, Action::GoAround { .. }) && on_surface(phase);
            return if done { Err(Blocked::Past) } else { Ok(()) };
        };
        let given = self.given(action);
        let due = match action {
            Action::CrossRunway { .. } => {
                matches!(phase, P::TaxiOut | P::TaxiIn | P::HoldingShort)
            }
            Action::LineUp { .. } => matches!(phase, P::HoldingShort | P::LinedUp),
            _ if lands(action) => phase == P::Final,
            _ => matches!(phase, P::HoldingShort | P::LinedUp) || given && phase == P::TakeoffRoll,
        };
        if !due {
            return Err(Blocked::Past);
        }
        let a = if lands(action) {
            self.arr(w)
        } else {
            self.near(w)
        };
        self.runway_free(w, a.ok_or(Blocked::Past)?, action, runway, given)
    }

    /// The part of the permit that does not depend on the phase of the flight.
    pub(crate) fn runway_free(
        &self,
        w: &World,
        a: &Airport,
        action: &Action,
        runway: &str,
        given: bool,
    ) -> Result<(), Blocked> {
        let phase = self.st.phase;
        let ours = a.runways.iter().find(|r| r.is(runway));
        let ours = ours.ok_or(Blocked::Past)?;
        let crossing = matches!(action, Action::CrossRunway { .. });
        let landing = lands(action);
        // Already there: waiting behind the traffic is what it was told to do.
        if given && matches!(action, Action::LineUp { .. }) && phase == Phase::LinedUp {
            return Ok(());
        }
        // Half way over it there is no better place than the other side.
        if given && crossing && self.on_runway(w).is_some_and(|id| ours.is(&id)) {
            return Ok(());
        }
        if self.st.held && !landing {
            return Err(Blocked::Emergency);
        }
        if !crossing && !landing && self.st.wrong_runway.is_some() {
            return Err(Blocked::WrongRunway);
        }
        if self.occupied(w, a, runway) {
            return Err(Blocked::Occupied);
        }
        let others = || a.runways.iter().filter(|r| r.id != ours.id);
        if !crossing {
            let rolling = |r: &Runway| {
                let on = |t: &&atc_contracts::sim::TrafficTarget| {
                    t.on_ground && t.gs_kt > FAST_KT && r.contains(a.frame.to_local(t.pos), 0.0)
                };
                w.traffic.iter().any(|t| on(&t))
            };
            if others().any(|r| cross(ours, r) && rolling(r)) {
                return Err(Blocked::Crossing);
            }
        }
        // Rolling, only something on the runway is worse than going on.
        if phase == Phase::TakeoffRoll {
            return Ok(());
        }
        // A crossing has no direction, so the runway in use tells which final is the busy one.
        let end = if crossing {
            let used = self.runway_in_use(w, a).filter(|e| ours.is(e));
            used.or_else(|| ours.ends[0].name.clone())
        } else {
            Some(runway.to_string())
        };
        for e in &ours.ends {
            let Some(nm) = on_final(w, a, e) else {
                continue;
            };
            let same = e.name == end;
            let limit = match (same, given) {
                (true, _) if landing => {
                    // Only who lands first is in the way.
                    let own = end.as_ref().and_then(|e| final_view(w, a, e));
                    own.map_or(0.0, |v| v.to_go_nm - 0.3)
                }
                (true, false) => FINAL_NM,
                (true, true) => FINAL_GIVEN_NM,
                (false, false) => OPPOSITE_NM,
                (false, true) => OPPOSITE_GIVEN_NM,
            };
            if nm < limit {
                return Err(Blocked::OnFinal);
            }
        }
        if crossing {
            return Ok(());
        }
        let short = |r: &Runway| {
            let near = |e| on_final(w, a, e).is_some_and(|nm| nm < CROSSING_NM);
            r.ends.iter().any(near)
        };
        if others().any(|r| cross(ours, r) && short(r)) {
            return Err(Blocked::Crossing);
        }
        if takes_off(action) && self.departing_ahead(w, a, runway) {
            return Err(Blocked::Departing);
        }
        if self
            .tailwind(w, a, runway)
            .is_some_and(|kt| kt > TAILWIND_KT)
            && self.runway_in_use(w, a).is_some_and(|r| r != runway)
        {
            return Err(Blocked::NotInUse);
        }
        Ok(())
    }

    fn tailwind(&self, w: &World, a: &Airport, end: &str) -> Option<f64> {
        let env = self.weather_valid(w, a).then_some(&w.ac.env)?;
        let (kt, from) = env.wind_kt.zip(env.wind_dir_true)?;
        let off = diff180(a.end(end)?.end.heading_true, from);
        Some(-kt * off.to_radians().cos())
    }

    /// Id of the runway under the aircraft.
    pub(crate) fn on_runway(&self, w: &World) -> Option<String> {
        let at = self.near(w).filter(|_| w.ac.on_ground)?.locate(w.ac);
        at.runway.filter(|_| at.element == Element::Runway)
    }

    /// Ends whatever runway clearance there is, without a word.
    pub(crate) fn void_grant(&mut self, w: &World) {
        let pending = self.st.pending.as_ref().map(|p| p.action.clone());
        let pending = pending.filter(|a| runway_of(a).is_some());
        if pending.is_some() {
            self.drop_pending();
        }
        for action in [self.st.grant.take(), pending].into_iter().flatten() {
            let Some(runway) = runway_of(&action) else {
                continue;
            };
            let strip = self.near(w).and_then(|a| a.end(runway));
            let id = strip.map(|e| e.runway.id.clone());
            if matches!(action, Action::CrossRunway { .. })
                && let Some(i) = self.st.crossed.iter().position(|c| Some(c) == id.as_ref())
            {
                self.st.crossing = Some(self.st.crossed.remove(i));
                self.st.resume_taxi = false;
            }
            // Standing where it was allowed to be is no incursion; starting to roll is.
            if id.is_none() || self.on_runway(w) != id {
                self.st.monitor.revoke_runway(runway);
            }
        }
    }

    /// Ends a clearance that is no longer valid and says so at once, whatever is pending.
    pub(crate) fn cancel(
        &mut self,
        w: &World,
        action: &Action,
        why: Blocked,
        out: &mut Vec<Output>,
    ) {
        self.void_grant(w);
        let speaker = self.st.active.clone().filter(|s| self.hears(w, s));
        match why {
            Blocked::Past | Blocked::Disconnected | Blocked::Emergency => return,
            Blocked::NotInUse => self.change_runway(w, lands(action), out),
            _ => {}
        }
        let Some(s) = speaker else { return };
        if lands(action) {
            if let (Some(a), Some(runway)) = (self.arr(w), runway_of(action)) {
                let action = self.go_around(a, runway.clone());
                self.interrupt();
                self.say(w, &s, action, None, out);
            }
            return;
        }
        let notice = if self.st.phase == Phase::TakeoffRoll {
            Notice::StopImmediately
        } else if takes_off(action) {
            Notice::CancelTakeoff
        } else {
            Notice::Hold
        };
        self.order_stop(w, &s, notice, why.reason(), out);
    }

    /// Safety does not wait for the frequency to be free.
    fn interrupt(&mut self) {
        self.st.quiet_at = self.clock;
    }

    fn order_stop(
        &mut self,
        w: &World,
        s: &Station,
        notice: Notice,
        reason: Option<&str>,
        out: &mut Vec<Output>,
    ) {
        let words = render_notice(notice, reason, &self.render_ctx(s));
        self.interrupt();
        self.say(w, s, Action::HoldPosition, Some(words.clone()), out);
        if let Some(p) = &mut self.st.pending {
            p.words = Some(words);
        }
    }

    /// The runway assigned before is no longer the one: the next clearance starts over.
    fn change_runway(&mut self, w: &World, landing: bool, out: &mut Vec<Output>) {
        if landing {
            self.st.arr_runway = None;
            return;
        }
        self.st.dep_runway = None;
        self.st.ready = false;
        self.st.taxi_done = false;
        if self.st.phase == Phase::HoldingShort {
            self.set_phase(w, Phase::TaxiOut, out);
        }
    }

    /// Judges again, every step, what was cleared and what is waiting for its readback.
    pub(crate) fn revalidate(&mut self, w: &World, out: &mut Vec<Output>) {
        let pending = self.st.pending.as_ref().map(|p| p.action.clone());
        if let Some(action) = pending
            && let Err(why) = self.runway_permit(w, &action)
        {
            if why == Blocked::Past {
                self.drop_pending();
            } else {
                self.cancel(w, &action, why, out);
            }
        }
        if let Some(action) = self.st.grant.clone()
            && let Err(why) = self.runway_permit(w, &action)
            // Used up is not cancelled: the aircraft may be rolling out on it.
            && why != Blocked::Past
        {
            self.cancel(w, &action, why, out);
        }
        self.watch_wrong_runway(w, out);
        self.watch_final(w, out);
        // The approach starts over for the runway the wind now favours.
        if matches!(self.st.phase, Phase::Approach | Phase::Pattern)
            && let Some(runway) = self.st.arr_runway.clone()
            && let Some(a) = self.arr(w)
            && a.end(&runway).is_some()
            && self.runway_free(
                w,
                a,
                &Action::Land {
                    runway: runway.clone(),
                    wind: None,
                },
                &runway,
                false,
            ) == Err(Blocked::NotInUse)
        {
            self.st.arr_runway = None;
            self.st.arrival_told = false;
            self.st.approach_cleared = false;
        }
        // Waiting at the hold for a runway the wind has left behind leads nowhere.
        if self.st.phase == Phase::HoldingShort
            && let Some(runway) = self.st.dep_runway.clone()
            && self.runway_permit(w, &Action::LineUp { runway }) == Err(Blocked::NotInUse)
        {
            self.change_runway(w, false, out);
        }
    }

    fn watch_wrong_runway(&mut self, w: &World, out: &mut Vec<Output>) {
        if self.st.wrong_runway.is_none() || self.st.wrong_told {
            return;
        }
        self.st.wrong_told = true;
        self.void_grant(w);
        self.st.ready = false;
        let tower = self
            .st
            .active
            .clone()
            .filter(|s| self.serves(w, s, Role::Tower));
        if let Some(s) = tower.filter(|s| self.hears(w, s)) {
            let notice = if self.st.phase == Phase::TakeoffRoll {
                Notice::StopImmediately
            } else {
                Notice::Hold
            };
            self.order_stop(w, &s, notice, Blocked::WrongRunway.reason(), out);
        }
    }

    /// Over the threshold with the runway blocked: nothing owed may delay the go-around.
    fn watch_final(&mut self, w: &World, out: &mut Vec<Output>) {
        let told = |a: &Action| matches!(a, Action::GoAround { .. });
        if self.st.phase != Phase::Final
            || self.st.pending.as_ref().is_some_and(|p| told(&p.action))
        {
            return;
        }
        let tower = self
            .st
            .active
            .clone()
            .filter(|s| self.serves(w, s, Role::Tower));
        if let Some(s) = tower.filter(|s| self.hears(w, s))
            && let Some(action) = self.landing(w).filter(told)
        {
            self.interrupt();
            self.say(w, &s, action, None, out);
        }
    }

    /// What to say to "say again": the last instruction while it is valid, else how things stand.
    pub(crate) fn say_again(&self, w: &World, s: &Station) -> Option<(Action, Option<Rendered>)> {
        if let Some(p) = self.st.pending.as_ref().filter(|p| p.station.id == s.id)
            && self.runway_permit(w, &p.action).is_ok()
        {
            return Some((p.action.clone(), p.words.clone()));
        }
        let (_, last) = self.st.last_said.as_ref().filter(|l| l.0.id == s.id)?;
        let valid =
            self.runway_permit(w, last).is_ok() && (runway_of(last).is_none() || self.given(last));
        // Told to wait, and cleared since: the wait is over.
        let over = *last == Action::HoldPosition && !on_surface(self.st.phase);
        if valid && !over {
            return Some((last.clone(), None));
        }
        let waiting = matches!(
            self.st.phase,
            Phase::HoldingShort
                | Phase::LinedUp
                | Phase::RejectedTakeoff
                | Phase::TaxiOut
                | Phase::TaxiIn
        );
        if waiting {
            return Some((Action::HoldPosition, None));
        }
        if self.st.phase == Phase::GoAround
            && let Some(a) = self.arr(w)
            && let Some(runway) = self.landing_runway(w, a)
        {
            return Some((self.go_around(a, runway), None));
        }
        let words = render_notice(Notice::Disregard, None, &self.render_ctx(s));
        Some((Action::Roger, Some(words)))
    }

    /// What is said instead of a runway clearance that is not possible.
    pub(crate) fn refusal(&self, w: &World, action: &Action) -> Action {
        if lands(action) {
            return self
                .landing(w)
                .filter(|a| !lands(a))
                .unwrap_or(Action::Standby);
        }
        Action::HoldPosition
    }
}
