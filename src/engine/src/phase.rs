//! Flight phases from telemetry and clearances in force (doc 05 §3).

use atc_airport::{Airport, Element, End, TaxiEvent};
use atc_contracts::atc::{Action, Phase, Role, Zone};
use atc_contracts::geo::{Xy, bearing_true, diff180, distance_nm};
use atc_contracts::sim::FlightRules;

use crate::World;
use crate::controllers::on_surface;
use crate::permit::runway_of;
use crate::state::{Alert, Emergency, Engine, Output};

const NM: f64 = 1852.0;
/// Ground contact must last this long to be believed.
const CONTACT_S: f64 = 2.0;
const ROLL_KT: f64 = 40.0;
/// Faster than this along a runway is a take-off or a landing, not a line-up.
const MOVING_KT: f64 = 15.0;
const TAXI_KT: f64 = 30.0;

/// Where the aircraft is relative to a landing runway.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FinalView {
    /// To the threshold; negative past it.
    pub to_go_nm: f64,
    pub aside_nm: f64,
    /// Track minus final course.
    pub off_deg: f64,
}

pub(crate) fn final_view(w: &World, a: &Airport, end: &str) -> Option<FinalView> {
    let e = a.end(end)?.end;
    let p = a.frame.to_local(w.ac.pos);
    let (sin, cos) = e.heading_true.to_radians().sin_cos();
    let d = Xy {
        x: p.x - e.threshold.x,
        y: p.y - e.threshold.y,
    };
    Some(FinalView {
        to_go_nm: -(d.x * sin + d.y * cos) / NM,
        aside_nm: (d.x * cos - d.y * sin) / NM,
        off_deg: diff180(e.heading_true, w.ac.track_true),
    })
}

impl Engine {
    pub(crate) fn set_phase(&mut self, w: &World, to: Phase, out: &mut Vec<Output>) {
        let from = self.st.phase;
        if from == to {
            return;
        }
        self.st.phase = to;
        self.st.phase_since = self.time(w);
        self.st.climbing_since = None;
        out.push(Output::PhaseChanged { from, to });
    }

    /// Runway end the aircraft is established on, the expected one first.
    pub(crate) fn final_end(&self, w: &World, a: &Airport) -> Option<String> {
        let expected = self.landing_runway(w, a);
        let others = a.runways.iter().flat_map(|r| &r.ends);
        expected
            .into_iter()
            .chain(others.filter_map(|e| e.name.clone()))
            .find(|end| {
                final_view(w, a, end).is_some_and(|v| {
                    let height = w.ac.alt_msl_ft - a.elev_ft;
                    // At or below the glide path counts: the descent is about to begin.
                    let low = height < v.to_go_nm * 318.0 + 500.0;
                    (0.0..10.0).contains(&v.to_go_nm)
                        && v.aside_nm.abs() < 0.15 + 0.06 * v.to_go_nm
                        && v.off_deg.abs() <= 15.0
                        && w.ac.vs_fpm < 500.0
                        && (low || w.ac.vs_fpm < -200.0)
                })
            })
    }

    fn infer(&self, w: &World) -> Phase {
        let ac = w.ac;
        if ac.on_ground {
            let Some(a) = self.near(w) else {
                return Phase::Parked;
            };
            let at = a.locate(ac);
            return match at.element {
                Element::Runway if ac.gs_kt > ROLL_KT => Phase::TakeoffRoll,
                Element::Runway => Phase::LinedUp,
                _ if ac.gs_kt > 5.0 => Phase::TaxiOut,
                _ => Phase::Parked,
            };
        }
        let vfr = self.rules(w) == FlightRules::Vfr;
        let zone = w.airports.zone(ac.pos, ac.alt_msl_ft, false);
        match zone.zone {
            Zone::Enroute => Phase::Enroute,
            Zone::Aerodrome if vfr => Phase::Pattern,
            _ if zone.airport == w.plan.destination || ac.vs_fpm < -300.0 => Phase::Approach,
            _ => Phase::Departure,
        }
    }

    pub(crate) fn update_phase(&mut self, w: &World, out: &mut Vec<Output>) {
        use Phase as P;
        let (ac, now) = (w.ac, self.clock);
        if self.st.phase == P::Initializing {
            self.st.grounded = ac.on_ground;
            if ac.on_ground {
                self.st.dep = self.near(w).map(|a| a.icao.clone());
            }
            let to = self.infer(w);
            let along = self.aligned(w);
            self.st.unsure = along.is_some() && ac.gs_kt > MOVING_KT;
            self.st.roll_peak_kt = ac.gs_kt;
            if self.st.dep_runway.is_none() {
                self.st.dep_runway = along;
            }
            return self.set_phase(w, to, out);
        }
        // A session that ended starts again when the engines do.
        if self.st.ended {
            if ac.engines_running == Some(true) && ac.gs_kt > 1.0 {
                self.reset(w);
            }
            return;
        }
        if ac.on_ground == self.st.grounded {
            self.st.ground_change = None;
        } else {
            let since = *self.st.ground_change.get_or_insert(now);
            if now - since >= CONTACT_S || (!ac.on_ground && ac.alt_agl_ft > 50.0) {
                self.st.grounded = ac.on_ground;
                self.st.ground_change = None;
            }
        }
        let grounded = self.st.grounded;
        let phase = self.st.phase;
        if on_surface(phase) && !grounded {
            if ac.alt_agl_ft > 1500.0 {
                let to = self.infer(w);
                self.drop_pending();
                self.set_phase(w, to, out);
                out.push(Output::Alert(Alert::Desync { from: phase, to }));
                return;
            }
            self.lift_off(w, out);
            return;
        }
        if !on_surface(phase) && grounded {
            self.touch_down(w, out);
            return;
        }
        if grounded {
            self.surface_phase(w, out);
        } else {
            self.air_phase(w, out);
        }
    }

    /// End of the runway under the aircraft that it is pointing along, which tells a line-up from
    /// a crossing.
    fn aligned(&self, w: &World) -> Option<String> {
        let id = self.on_runway(w)?;
        let r = self.near(w)?.runways.iter().find(|r| r.id == id)?;
        let along = |e: &&End| diff180(e.heading_true, w.ac.hdg_true).abs() <= 20.0;
        r.ends.iter().find(along)?.name.clone()
    }

    /// On another runway than the assigned one; the other way along the same one may be a
    /// backtrack.
    fn line_up_on(&mut self, a: &Airport, aligned: Option<String>) {
        let st = &mut self.st;
        let assigned = st.dep_runway.as_ref().and_then(|r| a.end(r));
        let told = st.taxi_done || st.ifr_cleared || st.grant.is_some();
        let same = |e: atc_airport::RunwayEnd| aligned.as_ref().is_some_and(|x| e.runway.is(x));
        match assigned.map(same) {
            Some(false) if told => (st.wrong_runway, st.wrong_told) = (aligned, false),
            Some(true) if told => {}
            _ => st.dep_runway = aligned,
        }
    }

    fn lift_off(&mut self, w: &World, out: &mut Vec<Output>) {
        let dep = self.near(w).map(|a| a.icao.clone());
        let st = &mut self.st;
        st.grant = None;
        st.held = false;
        st.wrong_runway = None;
        st.unsure = false;
        st.landed = false;
        st.told_continue = false;
        st.ready = false;
        st.route = None;
        st.crossing = None;
        st.crossed.clear();
        st.monitor.deactivate();
        st.taxi_done = false;
        st.exit_told = false;
        st.dep = dep;
        if st.active.is_none() {
            // Whoever was to be called on the ground no longer matters.
            st.handoff = None;
        }
        out.push(Output::Route(None));
        self.set_phase(w, Phase::InitialClimb, out);
    }

    fn touch_down(&mut self, w: &World, out: &mut Vec<Output>) {
        self.st.landed = true;
        self.st.assigned.alt_ft = None;
        self.st.leg = None;
        self.st.approach_cleared = false;
        self.st.route = None;
        self.set_phase(w, Phase::Landing, out);
    }

    fn surface_phase(&mut self, w: &World, out: &mut Vec<Output>) {
        use Phase as P;
        let ac = w.ac;
        let Some(a) = self.near(w) else { return };
        let at = a.locate(ac);
        let on_runway = at.element == Element::Runway;
        self.st.roll_peak_kt = if on_runway {
            self.st.roll_peak_kt.max(ac.gs_kt)
        } else {
            0.0
        };
        let aligned = self.aligned(w);
        let crossing = at
            .runway
            .as_ref()
            .is_some_and(|id| self.st.crossed.contains(id));
        let stopped = ac.gs_kt < 1.0;
        let to = match self.st.phase {
            P::Parked | P::ClearanceDelivered if ac.gs_kt > 5.0 => Some(P::TaxiOut),
            P::Pushback => {
                self.st.pushed |= ac.gs_kt > 0.5;
                (ac.gs_kt > 5.0).then_some(P::TaxiOut)
            }
            P::TaxiOut | P::HoldingShort if on_runway && aligned.is_some() && !crossing => {
                self.line_up_on(a, aligned);
                Some(if ac.gs_kt > ROLL_KT {
                    P::TakeoffRoll
                } else {
                    P::LinedUp
                })
            }
            P::TaxiOut => {
                // Without a route the monitor cannot tell, so standing at the line is enough.
                let runway = self.departure_runway(w, a);
                let held = stopped
                    && self.st.route.is_none()
                    && at.nearest_hold.as_ref().is_some_and(|h| {
                        let ours = runway.as_ref().and_then(|r| a.end(r));
                        // Most of the runway ahead, or it is the hold of the other end.
                        let ahead = |e: &atc_airport::RunwayEnd| {
                            let p = a.frame.to_local(ac.pos);
                            let (x, y) = (p.x - e.end.threshold.x, p.y - e.end.threshold.y);
                            let (sin, cos) = e.end.heading_true.to_radians().sin_cos();
                            e.runway.length_m - (x * sin + y * cos)
                        };
                        h.distance_m < 40.0
                            && ours.is_some_and(|e| {
                                e.runway.id == h.runway && ahead(&e) > 0.4 * e.runway.length_m
                            })
                    });
                held.then_some(P::HoldingShort)
            }
            P::LinedUp | P::TakeoffRoll
                if self.st.unsure && ac.gs_kt < self.st.roll_peak_kt - 10.0 =>
            {
                // Slowing down with no clearance to take off: it has just landed.
                self.st.unsure = false;
                self.st.landed = true;
                self.st.arr_runway = aligned.or(self.st.dep_runway.take());
                Some(P::Landing)
            }
            P::LinedUp if ac.gs_kt > ROLL_KT => {
                let other = |r: &String| aligned.as_ref().is_some_and(|x| x != r);
                if self.st.dep_runway.as_ref().is_some_and(other) {
                    // Along the right runway, but the wrong way.
                    self.st.wrong_told = false;
                    self.st.wrong_runway = aligned;
                }
                Some(P::TakeoffRoll)
            }
            // Stopped again, still lined up: the pilot may ask once more.
            P::RejectedTakeoff if on_runway && stopped => {
                self.st.roll_peak_kt = 0.0;
                Some(P::LinedUp)
            }
            P::LinedUp | P::RejectedTakeoff if !on_runway => {
                self.st.grant = None;
                self.st.wrong_runway = None;
                self.st.ready = false;
                self.st.taxi_done = false;
                Some(P::TaxiOut)
            }
            P::TakeoffRoll if ac.gs_kt < self.st.roll_peak_kt - 15.0 => {
                // What was cleared was used up by the attempt.
                self.st.grant = None;
                self.st.ready = false;
                Some(P::RejectedTakeoff)
            }
            P::Landing if ac.gs_kt < TAXI_KT => Some(P::RunwayExit),
            P::RunwayExit if !on_runway => Some(P::TaxiIn),
            P::TaxiIn => {
                let still = self.time(w) - self.st.phase_since > 5.0 && stopped;
                let off = match (ac.engines_running, ac.parking_brake) {
                    (Some(on), _) => !on,
                    (None, brake) => brake == Some(true),
                };
                (still && off && a.stand_at(a.frame.to_local(ac.pos)).is_some())
                    .then_some(P::Parked)
            }
            _ => None,
        };
        if let Some(to) = to {
            self.set_phase(w, to, out);
            if to == P::TakeoffRoll
                && !self.cleared_takeoff()
                && !self.st.unsure
                && self.station_for(w, Role::Tower).is_some()
                && let Some(runway) = self.aligned(w)
            {
                out.push(Output::Alert(Alert::Incursion { runway }));
            }
            if to == P::Parked {
                self.end_session(out);
            }
        }
    }

    fn end_session(&mut self, out: &mut Vec<Output>) {
        self.drop_pending();
        self.st.active = None;
        self.st.handoff = None;
        self.st.expected = None;
        self.st.route = None;
        self.st.monitor.deactivate();
        self.st.ended = true;
        out.push(Output::Route(None));
        out.push(Output::Alert(Alert::SessionEnded));
    }

    fn air_phase(&mut self, w: &World, out: &mut Vec<Output>) {
        use Phase as P;
        let (ac, now) = (w.ac, self.clock);
        if ac.vs_fpm > 500.0 {
            self.st.climbing_since.get_or_insert(now);
        } else {
            self.st.climbing_since = None;
        }
        let climbing = self.st.climbing_since.is_some_and(|t| now - t >= 3.0);
        let ifr = self.rules(w) == FlightRules::Ifr;
        let zone = w.airports.zone(ac.pos, ac.alt_msl_ft, false);
        let at_arrival = |e: &Self| {
            let arr = e.arr(w).map(|a| a.icao.clone());
            zone.zone != Zone::Enroute && arr.is_some() && zone.airport == arr
        };
        let settled = self.st.phase_since + 10.0 < now;
        let to = match self.st.phase {
            P::InitialClimb if zone.zone != Zone::Aerodrome => Some(P::Departure),
            P::InitialClimb if !ifr && ac.alt_agl_ft > 500.0 => Some(P::Pattern),
            P::Departure | P::Enroute | P::Descent if !ifr && zone.zone == Zone::Aerodrome => {
                Some(P::Pattern)
            }
            P::Departure if zone.zone == Zone::Enroute => Some(P::Enroute),
            P::Departure if ifr && self.arriving(w) && at_arrival(self) => Some(P::Approach),
            P::Enroute | P::Descent if ifr && at_arrival(self) => Some(P::Approach),
            P::Enroute
                if ac.vs_fpm < -500.0
                    && settled
                    && w.plan
                        .cruise_ft
                        .is_some_and(|c| ac.alt_msl_ft < f64::from(c) - 300.0) =>
            {
                Some(P::Descent)
            }
            P::Approach | P::Pattern => {
                let near = self.arr(w);
                let limit = if ifr { 10.0 } else { 4.0 };
                let end = near.and_then(|a| {
                    let end = self.final_end(w, a)?;
                    (final_view(w, a, &end)?.to_go_nm < limit).then_some(end)
                });
                if let Some(end) = end {
                    self.st.arr_runway = Some(end);
                    Some(P::Final)
                } else if !ifr && zone.zone != Zone::Aerodrome {
                    Some(P::Departure)
                } else {
                    None
                }
            }
            P::Final => {
                let off = self.arr(w).and_then(|a| {
                    let end = self.st.arr_runway.as_deref()?;
                    final_view(w, a, end).map(|v| v.off_deg.abs() > 45.0)
                });
                if climbing && ac.alt_agl_ft < 1500.0 {
                    self.missed_approach();
                    Some(P::GoAround)
                } else if off == Some(true) {
                    self.missed_approach();
                    Some(if ifr { P::Approach } else { P::Pattern })
                } else {
                    None
                }
            }
            P::GoAround if ac.alt_agl_ft > 1000.0 && settled => {
                Some(if ifr { P::Approach } else { P::Pattern })
            }
            _ => None,
        };
        if let Some(to) = to {
            self.set_phase(w, to, out);
        }
    }

    pub(crate) fn watch_surface(&mut self, w: &World, out: &mut Vec<Output>) {
        for e in self.taxi_events(w) {
            match e {
                TaxiEvent::HoldShortApproached => {
                    out.push(Output::Alert(Alert::HoldShortAhead));
                }
                TaxiEvent::HoldShortReached { runway } => {
                    let last = self.st.route.as_ref().and_then(|r| r.hold_short.as_ref());
                    let departure = last.is_some_and(|h| h.runway == runway && h.end.is_some());
                    if !departure {
                        self.st.crossing = Some(runway);
                    } else if self.st.phase == Phase::TaxiOut {
                        self.set_phase(w, Phase::HoldingShort, out);
                    }
                }
                TaxiEvent::RunwayExited { runway } => {
                    self.st.crossed.retain(|r| *r != runway);
                    let used = |g: &mut Action| {
                        let strip = self.near(w).and_then(|a| a.end(runway_of(g)?));
                        strip.is_some_and(|e| e.runway.id == runway)
                    };
                    if self.st.grant.clone().as_mut().is_some_and(used) {
                        self.st.grant = None;
                    }
                }
                TaxiEvent::Incursion { runway }
                | TaxiEvent::HoldShortCrossed {
                    runway,
                    cleared: false,
                } => out.push(Output::Alert(Alert::Incursion { runway })),
                TaxiEvent::OffRoute => {
                    self.st.off_route = true;
                    out.push(Output::Alert(Alert::OffTaxiRoute));
                }
                _ => {}
            }
        }
    }

    /// An emergency ends what was pending and, on the ground, whatever was cleared.
    pub(crate) fn declare(&mut self, w: &World, level: Emergency, out: &mut Vec<Output>) {
        self.st.emergency = level;
        self.drop_pending();
        if self.st.grounded {
            self.void_grant(w);
            self.st.held = true;
            self.st.ready = false;
        }
        out.push(Output::Alert(Alert::Emergency(level)));
    }

    pub(crate) fn watch_squawk(&mut self, w: &World, out: &mut Vec<Output>) {
        let code = w.radios.squawk;
        if code == self.st.squawk_seen {
            return;
        }
        self.st.squawk_seen = code;
        match code {
            Some(7700) if self.st.emergency == Emergency::None => {
                self.declare(w, Emergency::Mayday, out);
                if let Some(s) = self.st.active.clone() {
                    let action = self.emergency_reply(w, false);
                    self.say(w, &s, action, None, out);
                }
            }
            Some(7600) => {
                self.st.lost = true;
                out.push(Output::Alert(Alert::LostComm));
            }
            Some(7500) => out.push(Output::Alert(Alert::UnlawfulInterference)),
            _ => {}
        }
    }

    /// Altitude and route deviations (doc 05 §14 item 10).
    pub(crate) fn watch_deviations(&mut self, w: &World, out: &mut Vec<Output>) {
        let now = self.clock;
        if self.st.grounded {
            return;
        }
        let assigned = self
            .st
            .assigned
            .alt_ft
            .filter(|_| !self.st.approach_cleared && self.st.emergency == Emergency::None);
        let mut say = None;
        if let Some(ft) = assigned {
            let off = w.ac.alt_ind_ft - f64::from(ft);
            self.st.alt_captured |= off.abs() < 150.0;
            if self.st.alt_captured && off.abs() > 300.0 {
                let since = *self.st.alt_off_since.get_or_insert(now);
                let quiet = self.st.alt_warned.is_none_or(|t| now - t >= 60.0);
                if now - since >= 5.0 && quiet {
                    self.st.alt_warned = Some(now);
                    out.push(Output::Alert(Alert::AltitudeDeviation {
                        assigned_ft: ft,
                        actual_ft: (w.ac.alt_ind_ft / 100.0).round() as i32 * 100,
                    }));
                    say = Some(Action::CheckAltitude { alt_ft: ft });
                }
            } else {
                self.st.alt_off_since = None;
            }
        }
        if let Some((from, to, since)) = self.st.leg {
            if distance_nm(w.ac.pos, to) < 2.0
                || distance_nm(from, w.ac.pos) > distance_nm(from, to)
            {
                let next = self.next_fix(w).map(|f| f.1);
                self.st.leg = next.map(|n| (to, n, now));
            } else {
                let limit = if self.zone(w) == Zone::Enroute {
                    5.0
                } else {
                    2.0
                };
                let turn = diff180(bearing_true(from, to), bearing_true(from, w.ac.pos));
                let aside = distance_nm(from, w.ac.pos) * turn.to_radians().sin().abs();
                let settled = now - since > 90.0;
                if settled && aside > limit {
                    let since = *self.st.off_leg_since.get_or_insert(now);
                    let quiet = self.st.off_leg_warned.is_none_or(|t| now - t >= 180.0);
                    if now - since >= 10.0 && quiet {
                        self.st.off_leg_warned = Some(now);
                        out.push(Output::Alert(Alert::OffRoute));
                        say = say.or(Some(Action::OffRoute));
                    }
                } else {
                    self.st.off_leg_since = None;
                }
            }
        }
        let radar = self
            .st
            .active
            .clone()
            .filter(|s| crate::controllers::is_radar(s.role));
        if let (Some(action), Some(s)) = (say, radar)
            && self.st.pending.is_none()
            && !self.st.lost
            && self.tuned(w).is_some_and(|t| t.id == s.id)
        {
            self.say(w, &s, action, None, out);
        }
    }
}
