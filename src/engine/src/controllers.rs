//! Who is responsible, delegation, handoffs, readbacks in force and timers (doc 05 §§4, 5, 9).

use atc_airport::{Airport, Resolution, ResolveCtx};
use atc_contracts::atc::{Action, Phase, Role, Station, Zone};
use atc_contracts::geo::distance_nm;
use atc_contracts::sim::{FlightRules, RadioState};
use atc_contracts::ui::StripState;

use crate::World;
use crate::permit::runway_of;
use crate::readback::{informs_only, owes_answer, same_kind};
use crate::state::{Alert, Emergency, Engine, Handoff, Output, Pending};

/// What the active controller does next without being asked.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Next {
    Say(Action),
    /// The work goes to a role nobody performs here: the service ends with a warning.
    NoService(Role),
}

pub(crate) fn on_surface(phase: Phase) -> bool {
    use Phase as P;
    matches!(
        phase,
        P::Parked
            | P::ClearanceDelivered
            | P::Pushback
            | P::TaxiOut
            | P::HoldingShort
            | P::LinedUp
            | P::TakeoffRoll
            | P::RejectedTakeoff
            | P::Landing
            | P::RunwayExit
            | P::TaxiIn
    )
}

pub(crate) fn is_radar(role: Role) -> bool {
    matches!(role, Role::Departure | Role::Approach | Role::Center)
}

/// Accepted instructions a pilot may still be reading back.
const ACCEPTED: usize = 3;
/// An order to stop is said again this soon, in seconds.
const STOP_S: f64 = 5.0;

impl Engine {
    pub(crate) fn rules(&self, w: &World) -> FlightRules {
        self.st.rules.or(w.plan.rules).unwrap_or(FlightRules::Vfr)
    }

    /// Closest loaded airport with a runway.
    pub(crate) fn near<'a>(&self, w: &World<'a>) -> Option<&'a Airport> {
        w.airports
            .loaded()
            .iter()
            .filter(|a| !a.runways.is_empty())
            .min_by(|a, b| distance_nm(a.pos, w.ac.pos).total_cmp(&distance_nm(b.pos, w.ac.pos)))
    }

    pub(crate) fn dep<'a>(&self, w: &World<'a>) -> Option<&'a Airport> {
        let icao = self.st.dep.as_ref().or(w.plan.origin.as_ref());
        icao.and_then(|i| w.airports.get(i))
            .or_else(|| self.near(w))
    }

    /// Where the aircraft is going to land.
    pub(crate) fn arr<'a>(&self, w: &World<'a>) -> Option<&'a Airport> {
        let near = self.near(w);
        let vfr_here = self.rules(w) == FlightRules::Vfr
            && near.is_some_and(|a| distance_nm(a.pos, w.ac.pos) <= 10.0);
        if self.st.phase == Phase::Pattern || vfr_here || (w.ac.on_ground && self.st.landed) {
            return near;
        }
        match &w.plan.destination {
            // Known but not loaded yet: no other airport may take its place.
            Some(d) => w.airports.get(d),
            None => near,
        }
    }

    pub(crate) fn arriving(&self, w: &World) -> bool {
        use Phase as P;
        match self.st.phase {
            P::Descent | P::Approach | P::Final | P::GoAround | P::Pattern => true,
            P::Enroute | P::Departure => self.arr(w).is_some_and(|a| {
                let d = distance_nm(a.pos, w.ac.pos);
                let from = self.dep(w).filter(|o| o.icao != a.icao);
                d < 40.0 && from.is_some_and(|o| distance_nm(o.pos, w.ac.pos) > d)
            }),
            _ => false,
        }
    }

    /// The airport a role is looked for at.
    fn field<'a>(&self, w: &World<'a>, role: Role) -> Option<&'a Airport> {
        let airborne = !on_surface(self.st.phase) && !w.ac.on_ground;
        match role {
            Role::Departure => self.dep(w),
            Role::Approach => self.arr(w),
            _ if airborne && self.arriving(w) => self.arr(w),
            _ => self.near(w),
        }
    }

    /// Station that performs `role`, by the delegation table of doc 05 §5.4.
    pub(crate) fn station_for<'a>(&self, w: &World<'a>, role: Role) -> Option<&'a Station> {
        let center = || {
            let current = self.st.active.as_ref().map(|s| s.id.as_str());
            w.airports.center(w.ac.pos, w.ac.alt_msl_ft, current)
        };
        if role == Role::Center {
            return center();
        }
        let icao = &self.field(w, role)?.icao;
        let order: &[Role] = match role {
            Role::Clearance if w.ac.on_ground => &[Role::Clearance, Role::Ground, Role::Tower],
            Role::Clearance => return self.station_for(w, Role::Departure),
            Role::Ground => &[Role::Ground, Role::Tower],
            Role::Departure => &[Role::Departure, Role::Approach],
            Role::Approach => &[Role::Approach, Role::Departure],
            _ => &[role],
        };
        // The one already talking to the aircraft wins among several of the same role.
        let pick = |r: &Role| {
            let active = self.st.active.as_ref();
            active
                .filter(|s| s.role == *r && s.airport == *icao)
                .and_then(|s| w.airports.station(&s.id))
                .or_else(|| w.airports.by_role(icao, *r))
        };
        order
            .iter()
            .find_map(pick)
            .or_else(|| center().filter(|_| is_radar(role)))
    }

    /// Does this station perform `role` for the aircraft now?
    pub(crate) fn serves(&self, w: &World, s: &Station, role: Role) -> bool {
        let own = s.role == role
            && (role == Role::Center || self.field(w, role).is_some_and(|a| a.icao == s.airport));
        own || self.station_for(w, role).is_some_and(|x| x.id == s.id)
    }

    /// Doc 05 §5.1.
    pub(crate) fn role_needed(&self, w: &World) -> Option<Role> {
        use Phase as P;
        let ifr = self.rules(w) == FlightRules::Ifr;
        Some(match self.st.phase {
            P::Initializing => return None,
            P::Parked if ifr && !self.st.ifr_cleared && !self.st.landed => Role::Clearance,
            P::Parked | P::ClearanceDelivered | P::Pushback | P::TaxiOut | P::TaxiIn => {
                Role::Ground
            }
            P::RejectedTakeoff | P::HoldingShort | P::LinedUp | P::TakeoffRoll => Role::Tower,
            P::InitialClimb | P::Pattern | P::Final | P::GoAround | P::Landing | P::RunwayExit => {
                Role::Tower
            }
            _ if !ifr => {
                let near = self.zone(w) == Zone::Aerodrome;
                return near.then_some(Role::Tower);
            }
            P::Departure => Role::Departure,
            P::Approach => Role::Approach,
            P::Enroute | P::Descent => Role::Center,
        })
    }

    pub(crate) fn expected_station(&self, w: &World) -> Option<Station> {
        if let Some(h) = &self.st.handoff {
            return Some(h.to.clone());
        }
        if self.st.ended {
            return None;
        }
        let role = self.role_needed(w)?;
        // Until told otherwise the pilot stays with whoever is talking to them.
        let active = self.st.active.as_ref();
        if let Some(a) = active.filter(|a| is_radar(a.role) && is_radar(role)) {
            return Some(a.clone());
        }
        self.station_for(w, role).cloned()
    }

    pub(crate) fn zone(&self, w: &World) -> Zone {
        w.airports
            .zone(w.ac.pos, w.ac.alt_msl_ft, w.ac.on_ground)
            .zone
    }

    pub(crate) fn resolve(&self, w: &World, radio: &RadioState) -> Resolution {
        let handoff = self.st.handoff.as_ref().map(|h| &h.to);
        let expected = handoff.or(self.st.active.as_ref()).map(|s| s.id.as_str());
        let choice = self
            .choices
            .get(&radio.index)
            .filter(|(_, on)| on.is_none_or(|hz| hz == radio.active))
            .map(|(id, _)| id.as_str());
        let ctx = |expected, choice| ResolveCtx {
            pos: w.ac.pos,
            alt_msl_ft: w.ac.alt_msl_ft,
            on_ground: w.ac.on_ground,
            phase: self.st.phase,
            expected,
            choice,
        };
        let first = w.airports.resolve(radio, &ctx(expected, choice));
        if matches!(first, Resolution::Resolved { .. }) {
            return first;
        }
        // While a handoff points elsewhere, the controller in contact stays on its own frequency.
        let near = |s: &&Station| s.freq.abs_diff(radio.active) < 12_500;
        if let Some(a) = self.st.active.as_ref().filter(near) {
            let id = Some(a.id.as_str());
            let again = w.airports.resolve(radio, &ctx(id, id));
            if matches!(again, Resolution::Resolved { .. }) {
                return again;
            }
        }
        first
    }

    pub(crate) fn transmitter<'a>(&self, w: &World<'a>) -> Option<&'a RadioState> {
        let com = &w.radios.com;
        match w.radios.transmitter {
            Some(i) => com.iter().find(|r| r.index == i),
            None => com.iter().find(|r| r.available && r.status_ok),
        }
    }

    /// Station on the transmitting radio.
    pub(crate) fn tuned(&self, w: &World) -> Option<Station> {
        match self.resolve(w, self.transmitter(w)?) {
            Resolution::Resolved { station, .. } => Some(station),
            _ => None,
        }
    }

    /// Can the pilot hear the active controller?
    pub(crate) fn hears(&self, w: &World, s: &Station) -> bool {
        let same = |r: &&RadioState| s.freq.abs_diff(r.active) < 12_500;
        w.radios.com.iter().filter(same).any(|r| {
            matches!(self.resolve(w, r), Resolution::Resolved { station, .. } if station.id == s.id)
        })
    }

    /// `HandoffTo` when somebody performs the role and it is not `from` itself.
    pub(crate) fn hand(&self, w: &World, from: &Station, role: Role) -> Option<Next> {
        match self.station_for(w, role) {
            Some(to) if to.id == from.id => None,
            Some(to) => Some(Next::Say(Action::Handoff {
                name: to.name.clone(),
                role: to.role,
                freq: to.freq,
            })),
            None => Some(Next::NoService(role)),
        }
    }

    fn station_named(&self, w: &World, name: &str, role: Role, freq: u32) -> Option<Station> {
        w.airports
            .loaded()
            .iter()
            .flat_map(|a| &a.stations)
            .filter(|s| s.freq == freq && s.role == role && s.name == name)
            .min_by(|a, b| distance_nm(a.pos, w.ac.pos).total_cmp(&distance_nm(b.pos, w.ac.pos)))
            .cloned()
    }

    /// The station answers the pilot, so it takes the aircraft over.
    pub(crate) fn take_over(&mut self, w: &World, s: &Station, out: &mut Vec<Output>) {
        self.st.lost = false;
        self.st.away_since = None;
        if self.st.active.as_ref().is_some_and(|a| a.id == s.id) {
            return;
        }
        self.drop_pending();
        let before = self.st.active.replace(s.clone());
        let from = match self.st.handoff.take() {
            Some(h) if h.to.id == s.id => h.from,
            _ => before,
        };
        out.push(Output::HandoffDone {
            from,
            to: s.clone(),
        });
        for role in [
            Role::Clearance,
            Role::Ground,
            Role::Departure,
            Role::Approach,
        ] {
            let own =
                s.role == role || !self.serves(w, s, role) || self.role_needed(w) != Some(role);
            if !own && self.st.alerted.insert(role) {
                out.push(Output::Alert(Alert::Delegated {
                    role,
                    by: s.clone(),
                }));
            }
        }
    }

    /// Bookkeeping of what was just said.
    pub(crate) fn record_issue(
        &mut self,
        w: &World,
        station: &Station,
        action: Action,
        out: &mut Vec<Output>,
    ) {
        match &action {
            Action::Handoff { name, role, freq } => {
                let same = self
                    .st
                    .handoff
                    .as_ref()
                    .filter(|h| h.to.freq == *freq && h.to.name == *name);
                // Read back already: this is only a reminder to change.
                if same.is_some_and(|h| h.acked.is_some()) {
                    return;
                }
                let same = same.is_some();
                if !same && let Some(to) = self.station_named(w, name, *role, *freq) {
                    self.st.handoff = Some(Handoff {
                        from: Some(station.clone()),
                        to,
                        acked: None,
                        reminders: 0,
                    });
                }
            }
            Action::RadarContact { .. } => {
                self.st.radar_contact = Some(station.id.clone());
                self.st.radar_role = Some(station.role);
            }
            Action::ContinueApproach { .. } => self.st.told_continue = true,
            Action::WindAndRunway { .. } => self.st.arrival_told = true,
            Action::ExpectApproach { runway, .. } => {
                self.st.arrival_told = true;
                self.st.arr_runway = Some(runway.clone());
            }
            Action::ExitRunway { .. } => self.st.exit_told = true,
            Action::Traffic { .. } => {
                let now = self.time(w);
                for t in w.traffic.iter().filter(|t| !t.on_ground) {
                    if distance_nm(t.pos, w.ac.pos) < 5.0 {
                        self.st.traffic_told.insert(t.id, now);
                    }
                }
            }
            _ => {}
        }
        let left = action.readback();
        let hard = owes_answer(&action);
        if !(hard || action.is_clearance() || matches!(action, Action::RedirectTo { .. })) {
            return;
        }
        // Somebody else was called meanwhile: what the first controller is owed still stands.
        if matches!(action, Action::RedirectTo { .. })
            && self.st.pending.as_ref().is_some_and(|p| p.hard)
        {
            return;
        }
        // The same words again: the pilot still owes the same readback.
        if let Some(p) = &mut self.st.pending
            && p.action == action
        {
            return;
        }
        if let Some(old) = self.st.pending.take_if(|p| same_kind(&p.action, &action)) {
            self.close_strip(old.strip, StripState::Superseded);
        }
        self.drop_pending();
        let route = self.route_of(w, &action);
        let strip = (action.is_clearance() || informs_only(&action))
            .then(|| self.open_strip(station, &action));
        let pending = Pending {
            action: action.clone(),
            station: station.clone(),
            left,
            hard,
            failures: 0,
            repeats: 0,
            corrected: false,
            words: None,
            route,
            strip,
        };
        out.push(Output::Issued(action));
        self.st.pending = Some(pending.clone());
        if !hard {
            // Nothing to read back, so it is in force at once; its strip still waits for a reply.
            let strip = None;
            self.in_force(w, Pending { strip, ..pending }, out);
        }
    }

    /// The readback is complete: the instruction takes effect.
    pub(crate) fn acknowledge(&mut self, w: &World, out: &mut Vec<Output>) {
        let Some(p) = self.st.pending.as_ref() else {
            return;
        };
        let action = p.action.clone();
        if let Err(why) = self.runway_permit(w, &action) {
            // Correct, and too late.
            return self.cancel(w, &action, why, out);
        }
        if let Some(p) = self.st.pending.take() {
            self.in_force(w, p, out);
        }
    }

    fn in_force(&mut self, w: &World, p: Pending, out: &mut Vec<Output>) {
        self.close_strip(p.strip, StripState::Done);
        let now = self.time(w);
        out.push(Output::Acknowledged(p.action.clone()));
        if p.hard {
            let accepted = &mut self.st.accepted;
            accepted.push((p.station.id.clone(), p.action.clone()));
            if accepted.len() > ACCEPTED {
                accepted.remove(0);
            }
        }
        if matches!(p.action, Action::HoldPosition) {
            self.void_grant(w);
        } else if runway_of(&p.action).is_some() {
            self.st.grant = Some(p.action.clone());
        }
        let st = &mut self.st;
        match p.action {
            Action::IfrClearance {
                initial_alt_ft,
                squawk,
                runway,
                ..
            } => {
                st.ifr_cleared = true;
                st.rules = Some(FlightRules::Ifr);
                st.assigned.alt_ft = Some(initial_alt_ft);
                st.assigned.squawk = Some(squawk);
                st.assigned.runway.clone_from(&runway);
                st.dep_runway = runway;
                if st.phase == Phase::Parked {
                    self.set_phase(w, Phase::ClearanceDelivered, out);
                }
            }
            Action::Pushback { .. } => {
                st.pushed = false;
                self.set_phase(w, Phase::Pushback, out);
            }
            Action::Taxi { runway, .. } => self.start_taxi(w, runway, p.route, out),
            Action::TaxiCorrection { .. } => {
                st.off_route = false;
                self.follow(p.route, out);
            }
            Action::CrossRunway { runway } => {
                st.monitor.clear_runway(&runway);
                if let Some(id) = st.crossing.take() {
                    st.crossed.push(id);
                }
                st.resume_taxi = true;
            }
            Action::LineUp { runway } => {
                st.monitor.clear_runway(&runway);
            }
            Action::Takeoff { runway, .. } | Action::VfrTakeoff { runway, .. } => {
                st.monitor.clear_runway(&runway);
                st.dep_runway = Some(runway);
            }
            Action::Land { runway, .. } | Action::TouchAndGo { runway, .. } => {
                st.monitor.clear_runway(&runway);
                st.arr_runway = Some(runway);
            }
            Action::GoAround { runway, alt_ft } => {
                st.monitor.revoke_runway(&runway);
                self.missed_approach();
                self.assign_altitude(alt_ft);
                self.set_phase(w, Phase::GoAround, out);
            }
            Action::Climb { alt_ft } => self.assign_altitude(alt_ft),
            Action::Descend { alt_ft, .. } => {
                self.assign_altitude(alt_ft);
                if self.st.phase == Phase::Enroute {
                    self.set_phase(w, Phase::Descent, out);
                }
            }
            Action::Heading { mag, .. } => {
                st.assigned.heading_mag = Some(mag);
                st.leg = None;
                st.vector_at = now;
            }
            Action::Direct { fix } => {
                st.assigned.heading_mag = None;
                st.direct_given = true;
                let to = self.fixes(w).find(|f| f.0 == fix).and_then(|f| f.1);
                self.st.leg = to.map(|to| (w.ac.pos, to, now));
            }
            Action::ResumeNav => st.assigned.heading_mag = None,
            Action::Speed { kt } => st.assigned.speed_kt = Some(kt),
            Action::ClearApproach { runway, .. } => {
                st.approach_cleared = true;
                st.arr_runway = Some(runway.clone());
                st.assigned.runway = Some(runway);
                st.assigned.heading_mag = None;
                st.leg = None;
            }
            Action::Handoff { .. } => {
                if let Some(h) = &mut st.handoff {
                    h.acked = Some(now);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn missed_approach(&mut self) {
        let st = &mut self.st;
        st.approach_cleared = false;
        st.grant = None;
        st.told_continue = false;
        st.assigned.heading_mag = None;
        st.vector_at = f64::NEG_INFINITY;
        if let Some(r) = st.arr_runway.clone() {
            st.monitor.revoke_runway(&r);
        }
    }

    fn assign_altitude(&mut self, ft: i32) {
        self.st.assigned.alt_ft = Some(ft);
        self.st.alt_captured = false;
        self.st.alt_off_since = None;
    }

    /// Release after the change of frequency and the timers T1 to T3 (doc 05 §5.3).
    pub(crate) fn watch_radio(&mut self, w: &World, out: &mut Vec<Output>) {
        let now = self.clock;
        let p = self.cfg.params.clone();
        let Some(active) = self.st.active.clone() else {
            // The called station never heard from the aircraft: the handoff lapses.
            let lapsed = self
                .st
                .handoff
                .as_ref()
                .and_then(|h| h.acked)
                .is_some_and(|t| now - t.max(self.st.quiet_at) > p.lost_s);
            if lapsed {
                self.st.handoff = None;
                self.st.lost = true;
                out.push(Output::Alert(Alert::LostComm));
            }
            return;
        };
        let tuned = self.tuned(w);
        if let Some(h) = &mut self.st.handoff
            && tuned.as_ref().is_some_and(|t| t.id == h.to.id)
        {
            // Changing without a readback is still leaving.
            h.acked.get_or_insert(now);
            self.st.active = None;
            self.st.away_since = None;
            self.drop_pending();
            return;
        }
        if !self.hears(w, &active) {
            let since = *self.st.away_since.get_or_insert(now);
            if now - since > p.lost_s {
                self.drop_pending();
                self.st.active = None;
                self.st.handoff = None;
                self.st.radar_contact = None;
                self.st.lost = true;
                self.st.away_since = None;
                out.push(Output::Alert(Alert::LostComm));
            }
            return;
        }
        self.st.away_since = None;
        if self.st.lost {
            return;
        }
        let silent = now - self.st.quiet_at;
        if let Some(pending) = &mut self.st.pending {
            // Farther and farther apart: whoever reads the answer out needs time.
            let step = pending.repeats.max(pending.failures.saturating_sub(2));
            let patience = match (&pending.words, step) {
                // An order to stop is not left unanswered for long.
                (Some(_), _) => STOP_S,
                (None, 0) if matches!(pending.action, Action::GoAround { .. }) => 2.0 * STOP_S,
                (None, 0) => p.readback_s,
                (None, 1) => 30.0,
                _ => 60.0,
            };
            if silent < patience {
                return;
            }
            if !pending.hard && (pending.words.is_none() || pending.repeats > 0) {
                self.drop_pending();
            } else if pending.repeats < 2 || (pending.hard && pending.failures > 3) {
                pending.repeats += 1;
                let (action, words) = if pending.hard && pending.failures > 1 {
                    let items = pending.left.clone();
                    (Action::RequestReadback { items }, None)
                } else {
                    (pending.action.clone(), pending.words.clone())
                };
                self.say(w, &active, action, words, out);
            } else if informs_only(&pending.action) {
                self.drop_pending();
            } else if silent >= p.lost_s {
                self.st.lost = true;
                out.push(Output::Alert(Alert::LostComm));
            }
            return;
        }
        if let Some(h) = &mut self.st.handoff
            && let Some(t) = h.acked
            && now - t >= p.change_s * f64::from(h.reminders + 1)
            && silent >= p.readback_s
        {
            h.reminders += 1;
            if h.reminders > 2 {
                self.st.lost = true;
                out.push(Output::Alert(Alert::LostComm));
                return;
            }
            let action = Action::Handoff {
                name: h.to.name.clone(),
                role: h.to.role,
                freq: h.to.freq,
            };
            self.say(w, &active, action, None, out);
        }
    }

    /// One transmission at most, when the frequency is free.
    pub(crate) fn speak_unasked(&mut self, w: &World, out: &mut Vec<Output>) {
        let now = self.clock;
        if now < self.st.quiet_at + self.cfg.params.pause_s || now < self.st.hold_off {
            return;
        }
        self.follow_up(w, out);
    }

    /// What the active controller has to say now, if anything.
    pub(crate) fn follow_up(&mut self, w: &World, out: &mut Vec<Output>) {
        let st = &self.st;
        let Some(active) = st.active.clone() else {
            return;
        };
        if st.pending.is_some() || st.handoff.is_some() || st.lost || !self.hears(w, &active) {
            return;
        }
        match self.next_for(w, &active) {
            Some(Next::Say(action)) => self.say(w, &active, action, None, out),
            Some(Next::NoService(role)) => {
                if self.st.alerted.insert(role) {
                    out.push(Output::Alert(Alert::NoService(role)));
                }
                if is_radar(role) || role == Role::Tower {
                    self.st.active = None;
                }
            }
            None => {}
        }
    }

    pub(crate) fn next_for(&self, w: &World, s: &Station) -> Option<Next> {
        let next = if is_radar(s.role) {
            self.next_radar(w, s)
        } else {
            self.next_surface(w, s)
        };
        // In an emergency the aircraft stays with whoever is helping it, but for the runway.
        next.filter(|n| {
            self.st.emergency == Emergency::None
                || !matches!(n, Next::Say(Action::Handoff { role, .. }) if is_radar(*role))
        })
    }
}
