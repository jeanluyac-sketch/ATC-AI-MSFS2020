//! Ground and Tower: taxi, crossings, take-off and landing (doc 05 §§6.2, 6.3, 13).

use atc_airport::{
    Airport, End, HoldPoint, TaxiError, TaxiOrigin, TaxiRequest, TaxiRoute, TaxiTarget,
};
use atc_contracts::atc::{Action, Phase, Role, Side, Station};
use atc_contracts::geo::{Xy, diff180, distance_nm};
use atc_contracts::sim::{FlightRules, TrafficTarget};

use crate::World;
use crate::controllers::Next;
use crate::permit::{Blocked, DECISION_NM};
use crate::phase::final_view;
use crate::state::{Alert, Engine, Output};
use crate::values::over;

const NM: f64 = 1852.0;
/// Traffic on final here leaves time to enter the runway now and take off after.
const LINE_UP_NM: std::ops::Range<f64> = 4.5..6.0;

fn dist(a: Xy, b: Xy) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Distance of the closest traffic on final to `e`.
pub(crate) fn on_final(w: &World, a: &Airport, e: &End) -> Option<f64> {
    let (sin, cos) = e.heading_true.to_radians().sin_cos();
    let to_go = |t: &TrafficTarget| {
        let p = a.frame.to_local(t.pos);
        let (x, y) = (p.x - e.threshold.x, p.y - e.threshold.y);
        let (ahead, aside) = (-(x * sin + y * cos) / NM, (x * cos - y * sin) / NM);
        let here = !t.on_ground
            && t.alt_ft < a.elev_ft + 4000.0
            && diff180(e.heading_true, t.hdg_true).abs() < 30.0
            && ahead > 0.0
            && aside.abs() < 0.3 + 0.1 * ahead;
        here.then_some(ahead)
    };
    w.traffic.iter().filter_map(to_go).min_by(f64::total_cmp)
}

impl Engine {
    /// Any observed aircraft inside the runway rectangle, on it or just above it.
    pub(crate) fn occupied(&self, w: &World, a: &Airport, runway: &str) -> bool {
        let Some(r) = a.runways.iter().find(|r| r.is(runway)) else {
            return false;
        };
        w.traffic.iter().any(|t| {
            (t.on_ground || t.alt_ft < a.elev_ft + 100.0)
                && distance_nm(t.pos, a.pos) < 10.0
                && r.contains(a.frame.to_local(t.pos), 0.0)
        })
    }

    /// Traffic that has just taken off and is still low, straight ahead.
    pub(crate) fn departing_ahead(&self, w: &World, a: &Airport, end: &str) -> bool {
        let Some(e) = a.end(end) else { return false };
        let (sin, cos) = e.end.heading_true.to_radians().sin_cos();
        w.traffic.iter().any(|t| {
            let p = a.frame.to_local(t.pos);
            let (x, y) = (p.x - e.end.threshold.x, p.y - e.end.threshold.y);
            let past = x * sin + y * cos;
            !t.on_ground
                && t.alt_ft < a.elev_ft + 2000.0
                && diff180(e.end.heading_true, t.hdg_true).abs() < 30.0
                && (0.0..e.runway.length_m + 2.0 * NM).contains(&past)
                && (x * cos - y * sin).abs() < 0.5 * NM
        })
    }

    pub(crate) fn departure_runway(&self, w: &World, a: &Airport) -> Option<String> {
        let kept = self.st.dep_runway.clone();
        kept.filter(|r| a.end(r).is_some())
            .or_else(|| self.runway_in_use(w, a))
    }

    pub(crate) fn landing_runway(&self, w: &World, a: &Airport) -> Option<String> {
        let kept = self.st.arr_runway.clone();
        kept.filter(|r| a.end(r).is_some()).or_else(|| {
            if self.weather_valid(w, a) {
                return self.runway_in_use(w, a);
            }
            // Still far: the wind here is the best guess, judged again closer in.
            let mut memory = atc_airport::RunwayMemory::default();
            let decision = a.runway_in_use(Some(&w.ac.env), &mut memory, self.time(w));
            Some(decision?.end)
        })
    }

    /// Route to `to`, cut at the first runway to cross that is not cleared yet.
    fn plan_route(&self, w: &World, a: &Airport, to: TaxiTarget) -> Result<TaxiRoute, TaxiError> {
        if a.report.discarded_runways > 0 {
            return Err(TaxiError::Uncertain);
        }
        let mut req = TaxiRequest {
            from: TaxiOrigin::Position(a.frame.to_local(w.ac.pos)),
            to,
            allow_crossings: self.st.crossed.clone(),
            weight_lb: w.ac.weight_lb,
        };
        let route = match a.plan_taxi(&req) {
            Err(TaxiError::CrossingRequired(ids)) => {
                req.allow_crossings.extend(ids);
                a.plan_taxi(&req)?
            }
            r => r?,
        };
        let first = route
            .crossings
            .iter()
            .find(|c| !self.st.crossed.contains(&c.runway));
        match first {
            None => Ok(route),
            // Without a holding point there is nowhere to stop before the runway.
            Some(c) => {
                let hold = c.hold.clone().ok_or(TaxiError::NoRoute)?;
                cut(&route, hold).ok_or(TaxiError::NoRoute)
            }
        }
    }

    /// Taxi out or in, according to what the aircraft has already done.
    pub(crate) fn taxi(&self, w: &World) -> Option<(Action, Option<TaxiRoute>)> {
        if self.st.landed {
            self.taxi_in(w)
        } else {
            self.taxi_out(w)
        }
    }

    pub(crate) fn taxi_out(&self, w: &World) -> Option<(Action, Option<TaxiRoute>)> {
        let a = self.near(w)?;
        let runway = self.departure_runway(w, a)?;
        let altimeter = self
            .altimeter(w)
            .filter(|_| !self.st.info_reported && !self.st.resume_taxi && self.weather_valid(w, a));
        let taxi = |vias, hold_short, degraded| Action::Taxi {
            runway: Some(runway.clone()),
            parking: None,
            vias,
            crossings: vec![],
            hold_short: Some(hold_short),
            altimeter,
            degraded,
        };
        match self.plan_route(w, a, TaxiTarget::Runway(runway.clone())) {
            Ok(route) => {
                let hold = self.spoken_hold(a, &route).unwrap_or(runway.clone());
                Some((taxi(route.vias.clone(), hold, route.degraded), Some(route)))
            }
            // No usable map: the pilot finds the way, the limit stays.
            Err(TaxiError::NoGraph | TaxiError::Uncertain | TaxiError::OriginNotOnGraph) => {
                Some((taxi(vec![], runway.clone(), true), None))
            }
            Err(_) => None,
        }
    }

    fn taxi_in(&self, w: &World) -> Option<(Action, Option<TaxiRoute>)> {
        let a = self.near(w)?;
        let taxi = |parking, vias, hold_short, degraded| Action::Taxi {
            runway: None,
            parking,
            vias,
            crossings: vec![],
            hold_short,
            altimeter: None,
            degraded,
        };
        let others: Vec<Xy> = w
            .traffic
            .iter()
            .filter(|t| t.on_ground)
            .map(|t| a.frame.to_local(t.pos))
            .collect();
        let stand = a.suggest_stand(a.frame.to_local(w.ac.pos), &others);
        let route = stand.map(|s| self.plan_route(w, a, TaxiTarget::Stand(s.name.clone())));
        match (stand, route) {
            (Some(s), Some(Ok(route))) => {
                let hold = self.spoken_hold(a, &route);
                let action = taxi(
                    Some(s.name.clone()),
                    route.vias.clone(),
                    hold,
                    route.degraded,
                );
                Some((action, Some(route)))
            }
            _ => Some((taxi(None, vec![], None, true), None)),
        }
    }

    /// Runway end to say for the end of the route; one of them for a crossing.
    fn spoken_hold(&self, a: &Airport, route: &TaxiRoute) -> Option<String> {
        let h = route.hold_short.as_ref()?;
        h.end.clone().or_else(|| spoken_end(a, &h.runway))
    }

    /// Route that belongs to an instruction being issued.
    pub(crate) fn route_of(&self, w: &World, action: &Action) -> Option<TaxiRoute> {
        match action {
            Action::Taxi {
                runway: Some(_), ..
            } => self.taxi_out(w)?.1,
            Action::Taxi { .. } => self.taxi_in(w)?.1,
            Action::TaxiCorrection { .. } => self.taxi(w)?.1,
            _ => None,
        }
    }

    pub(crate) fn start_taxi(
        &mut self,
        w: &World,
        runway: Option<String>,
        route: Option<TaxiRoute>,
        out: &mut Vec<Output>,
    ) {
        self.st.resume_taxi = false;
        self.st.crossing = None;
        self.st.off_route = false;
        self.st.taxi_done = true;
        self.st.ready = false;
        let out_bound = runway.is_some();
        if out_bound {
            self.st.dep_runway = runway;
        }
        if route.is_none() {
            out.push(Output::Alert(Alert::NoTaxiGuidance));
        }
        self.follow(route, out);
        let phase = if out_bound {
            Phase::TaxiOut
        } else {
            Phase::TaxiIn
        };
        // Cleared while still on the runway: the phase follows when it is vacated.
        if out_bound || self.st.phase != Phase::RunwayExit {
            self.set_phase(w, phase, out);
        }
    }

    pub(crate) fn follow(&mut self, route: Option<TaxiRoute>, out: &mut Vec<Output>) {
        match &route {
            Some(r) => self.st.monitor.activate(r.clone()),
            None => self.st.monitor.deactivate(),
        }
        self.st.route.clone_from(&route);
        out.push(Output::Route(route));
    }

    pub(crate) fn pushback(&self, w: &World) -> Option<Action> {
        let a = self.near(w)?;
        let stand = a.locate(w.ac).stand?;
        let plan = a.pushback(&stand)?;
        Some(Action::Pushback {
            facing_mag: Some(self.spoken_heading(w, plan.facing_true)),
        })
    }

    /// Departure decision of the Tower; `None` while the pilot has to wait.
    pub(crate) fn departure(&self, w: &World) -> Option<Action> {
        let a = self.near(w)?;
        let runway = self.departure_runway(w, a)?;
        let lined = self.st.phase == Phase::LinedUp;
        let wind = self.wind(w);
        let line_up = Action::LineUp {
            runway: runway.clone(),
        };
        let line_up = Some(line_up).filter(|a| !lined && self.runway_permit(w, a).is_ok());
        let takeoff = Action::Takeoff {
            runway: runway.clone(),
            wind,
        };
        match self.runway_permit(w, &takeoff) {
            Err(Blocked::Departing) => return line_up,
            Err(_) => return None,
            Ok(()) => {}
        }
        let coming = a.end(&runway).and_then(|e| on_final(w, a, e.end));
        if line_up.is_some() && coming.is_some_and(|nm| LINE_UP_NM.contains(&nm)) {
            return line_up;
        }
        Some(if self.rules(w) == FlightRules::Vfr {
            Action::VfrTakeoff { runway, wind }
        } else {
            takeoff
        })
    }

    /// Landing decision of the Tower for an aircraft inbound.
    pub(crate) fn landing(&self, w: &World) -> Option<Action> {
        let a = self.arr(w)?;
        let runway = self.landing_runway(w, a)?;
        let to_go = final_view(w, a, &runway).map_or(f64::INFINITY, |v| v.to_go_nm);
        let on_final = self.st.phase == Phase::Final;
        let wind = self.wind(w);
        let action = if self.st.touch_and_go {
            Action::TouchAndGo {
                runway: runway.clone(),
                wind,
            }
        } else {
            Action::Land {
                runway: runway.clone(),
                wind,
            }
        };
        let free = self.runway_free(w, a, &action, &runway, self.given(&action));
        if let Err(why) = free
            && (on_final || why == Blocked::Occupied)
        {
            if on_final && to_go < DECISION_NM {
                return Some(self.go_around(a, runway));
            }
            return Some(Action::ContinueApproach {
                runway,
                reason: why.reason().map(Into::into),
            });
        }
        if on_final {
            return Some(action);
        }
        if self.rules(w) == FlightRules::Vfr {
            // Left is the standard circuit; the data read so far has neither side nor altitude.
            return Some(Action::Circuit {
                runway,
                side: Side::Left,
                alt_ft: None,
            });
        }
        Some(Action::ContinueApproach {
            runway,
            reason: None,
        })
    }

    pub(crate) fn go_around(&self, a: &Airport, runway: String) -> Action {
        Action::GoAround {
            runway,
            alt_ft: over(a, 3000.0),
        }
    }

    pub(crate) fn emergency_reply(&self, w: &World, pan: bool) -> Action {
        let near = self
            .near(w)
            .filter(|a| distance_nm(a.pos, w.ac.pos) <= 40.0);
        Action::AckEmergency {
            pan,
            runway: near.and_then(|a| {
                if w.ac.on_ground {
                    None
                } else {
                    self.landing_runway(w, a)
                }
            }),
        }
    }

    /// Clearance, Ground and Tower.
    pub(crate) fn next_surface(&self, w: &World, s: &Station) -> Option<Next> {
        use Phase as P;
        let st = &self.st;
        let say = |a: Action| Some(Next::Say(a));
        let ground = self.serves(w, s, Role::Ground);
        let tower = self.serves(w, s, Role::Tower);
        let a = self.near(w)?;
        // After an emergency on the ground the next move is the pilot's.
        if st.held {
            return None;
        }
        match st.phase {
            P::ClearanceDelivered if !ground => self.hand(w, s, Role::Ground),
            P::TaxiOut | P::TaxiIn if ground => {
                if let Some(id) = &st.crossing {
                    let action = Action::CrossRunway {
                        runway: spoken_end(a, id)?,
                    };
                    return self
                        .runway_permit(w, &action)
                        .is_ok()
                        .then_some(Next::Say(action));
                }
                if st.resume_taxi {
                    return say(self.taxi(w)?.0);
                }
                if st.off_route {
                    return say(match self.taxi(w)? {
                        (
                            Action::Taxi {
                                vias,
                                hold_short,
                                parking,
                                ..
                            },
                            Some(_),
                        ) => Action::TaxiCorrection {
                            vias,
                            hold_short,
                            parking,
                        },
                        _ => return None,
                    });
                }
                if st.phase == P::TaxiIn && !st.taxi_done {
                    return say(self.taxi(w)?.0);
                }
                None
            }
            P::HoldingShort | P::LinedUp if !tower => self.hand(w, s, Role::Tower),
            P::HoldingShort | P::LinedUp if st.ready && !self.cleared_takeoff() => {
                match self.departure(w)? {
                    // Already on its way onto the runway.
                    action if self.given(&action) => None,
                    action => say(action),
                }
            }
            P::RunwayExit if tower => {
                let stuck = w.ac.gs_kt < 2.0 && self.time(w) - st.phase_since > 20.0;
                (stuck && !st.exit_told).then_some(Next::Say(Action::ExitRunway { via: None }))
            }
            P::TaxiIn | P::TaxiOut if tower => self.hand(w, s, Role::Ground),
            P::InitialClimb | P::Departure if tower && self.rules(w) == FlightRules::Ifr => {
                let high = w.ac.alt_msl_ft - self.dep(w)?.elev_ft >= self.cfg.params.handoff_agl_ft;
                if high || st.phase == P::Departure {
                    self.hand(w, s, Role::Departure)
                } else {
                    None
                }
            }
            P::Approach if tower && self.rules(w) == FlightRules::Ifr && !st.approach_cleared => {
                // After a missed approach, not on the way in. Without radar the Tower keeps the
                // aircraft.
                let arr = self.arr(w)?;
                let view = final_view(w, arr, &self.landing_runway(w, arr)?)?;
                if view.off_deg.abs() < 60.0 && view.to_go_nm > 0.0 {
                    return None;
                }
                self.hand(w, s, Role::Approach)
                    .filter(|n| matches!(n, Next::Say(_)))
            }
            P::Final if tower => {
                match self.landing(w)? {
                    // Already said, and nothing changed yet.
                    Action::ContinueApproach { .. } if st.told_continue => None,
                    Action::Land { .. } | Action::TouchAndGo { .. } if self.cleared_to_land() => {
                        None
                    }
                    action => say(action),
                }
            }
            _ => None,
        }
        .or_else(|| self.traffic_info(w).filter(|_| tower).map(Next::Say))
    }

    /// Airborne traffic within 5 NM and 1,000 ft, once per aircraft every three minutes.
    pub(crate) fn traffic_info(&self, w: &World) -> Option<Action> {
        if w.ac.on_ground || w.ac.alt_agl_ft < 500.0 {
            return None;
        }
        let now = self.time(w);
        let told = |id: u32| {
            let t = self.st.traffic_told.get(&id);
            t.is_some_and(|t| now - t < 180.0)
        };
        let t = w
            .traffic
            .iter()
            .filter(|t| !t.on_ground && !told(t.id))
            .filter(|t| (t.alt_ft - w.ac.alt_msl_ft).abs() < 1000.0)
            .filter(|t| distance_nm(t.pos, w.ac.pos) < 5.0)
            .min_by(|a, b| distance_nm(a.pos, w.ac.pos).total_cmp(&distance_nm(b.pos, w.ac.pos)))?;
        let bearing = atc_contracts::geo::bearing_true(w.ac.pos, t.pos);
        let off = atc_contracts::geo::norm360(bearing - w.ac.track_true);
        let clock = match (off / 30.0).round() as u8 % 12 {
            0 => 12,
            c => c,
        };
        Some(Action::Traffic {
            clock,
            nm: distance_nm(t.pos, w.ac.pos).round().max(1.0) as u8,
            alt_ft: Some((t.alt_ft / 100.0).round() as i32 * 100),
            kind: t.kind.clone(),
        })
    }
}

/// One end of the runway, for saying it.
pub(crate) fn spoken_end(a: &Airport, id: &str) -> Option<String> {
    let r = a.runways.iter().find(|r| r.is(id))?;
    r.ends.iter().find_map(|e| e.name.clone())
}

/// The part of `route` up to the holding point.
fn cut(route: &TaxiRoute, hold: HoldPoint) -> Option<TaxiRoute> {
    let i = route.points.iter().position(|p| dist(*p, hold.pos) < 0.5)?;
    let mut out = route.clone();
    out.points.truncate(i + 1);
    out.corridor_m.truncate(i);
    if let Some(n) = out.nodes.iter().position(|n| *n == hold.node) {
        out.nodes.truncate(n + 1);
    }
    out.length_m = out.points.windows(2).map(|p| dist(p[0], p[1])).sum();
    // Legs start where the route meets the graph, a little after the first point.
    let legs: f64 = route.legs.iter().map(|l| l.length_m).sum();
    let mut left = out.length_m - (route.length_m - legs);
    out.legs.retain_mut(|l| {
        let keep = left > 0.5;
        l.length_m = l.length_m.min(left.max(0.0));
        left -= l.length_m;
        keep
    });
    out.vias = out
        .legs
        .iter()
        .filter(|l| l.kind == atc_airport::LegKind::Taxi)
        .filter_map(|l| l.name.clone())
        .collect();
    out.vias.dedup();
    out.crossings.clear();
    out.stand = None;
    out.hold_short = Some(hold);
    Some(out)
}
