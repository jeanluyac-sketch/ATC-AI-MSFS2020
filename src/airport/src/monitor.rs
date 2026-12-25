//! Follows the user aircraft on the ground (doc 07 §3.7). Reports facts; the engine decides.

use atc_contracts::geo::{Xy, diff180};
use atc_contracts::sim::AircraftState;

use crate::geom::{along, closest, dist, dot, right, sub};
use crate::model::Airport;
use crate::route::{HoldPoint, TaxiRoute};

const JUMP_M: f64 = 200.0;
const GAP_S: f64 = 5.0;
const APPROACH_M: f64 = 60.0;
const APPROACH_KT: f64 = 8.0;
const HELD_M: f64 = 30.0;
/// Stopping exactly on the line is not crossing it.
const LINE_TOLERANCE_M: f64 = 1.0;
const STILL_KT: f64 = 1.0;
const SLOW_KT: f64 = 3.0;
const OFF_ROUTE_S: f64 = 3.0;
const REPEAT_S: f64 = 10.0;
const STOPPED_S: f64 = 20.0;
const ARRIVED_M: f64 = 15.0;
const STAND_ALIGNED_DEG: f64 = 20.0;
const RUNWAY_MARGIN_M: f64 = 5.0;
const ON_RUNWAY_S: f64 = 2.0;
/// Above this height the aircraft has left the runway for good, not bounced.
const AIRBORNE_FT: f64 = 200.0;

/// `runway` is always the runway id ("09/27").
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaxiEvent {
    HoldShortApproached,
    HoldShortReached {
        runway: String,
    },
    HoldShortCrossed {
        runway: String,
        cleared: bool,
    },
    RunwayEntered {
        runway: String,
    },
    RunwayExited {
        runway: String,
    },
    Incursion {
        runway: String,
    },
    OffRoute,
    Stopped,
    DestinationReached,
    /// Jump, gap or pause: position taken afresh, no alarm raised.
    Relocalized,
}

/// Runway events work without a route; the others need `activate`.
#[derive(Clone, Debug, Default)]
pub struct TaxiMonitor {
    route: Option<Tracked>,
    cleared: Vec<String>,
    last: Option<(f64, Xy)>,
    paused: bool,
    inside: Vec<Inside>,
    still_since: Option<f64>,
    stop_reported: bool,
}

#[derive(Clone, Debug)]
struct Tracked {
    route: TaxiRoute,
    holds: Vec<TrackedHold>,
    progress_m: f64,
    /// Off-route only counts after the aircraft has been on the route.
    joined: bool,
    off_since: Option<f64>,
    off_reported: bool,
    last_off: Option<f64>,
    done: bool,
}

#[derive(Clone, Debug)]
struct TrackedHold {
    point: HoldPoint,
    approached: bool,
    reached: bool,
    crossed: bool,
}

#[derive(Clone, Debug)]
struct Inside {
    runway: String,
    inside_s: f64,
    entered: bool,
    incursion: bool,
}

impl TrackedHold {
    fn rearm(&mut self) {
        (self.approached, self.reached, self.crossed) = (false, false, false);
    }
}

impl TaxiMonitor {
    pub fn activate(&mut self, route: TaxiRoute) {
        let holds = route
            .crossings
            .iter()
            .filter_map(|c| c.hold.as_ref())
            .chain(&route.hold_short)
            .map(|h| TrackedHold {
                point: h.clone(),
                approached: false,
                reached: false,
                crossed: false,
            })
            .collect();
        self.route = Some(Tracked {
            route,
            holds,
            progress_m: 0.0,
            joined: false,
            off_since: None,
            off_reported: false,
            last_off: None,
            done: false,
        });
        self.still_since = None;
        self.stop_reported = false;
    }

    /// Drops the route; runway clearances stay.
    pub fn deactivate(&mut self) {
        self.route = None;
    }

    pub fn active(&self) -> bool {
        self.route.is_some()
    }

    /// Clearance to enter, cross, take off from or land on it; by id or end name.
    /// It is used up when the aircraft leaves the runway.
    pub fn clear_runway(&mut self, runway: &str) {
        if !self.is_cleared(runway) {
            self.cleared.push(runway.to_string());
        }
    }

    pub fn revoke_runway(&mut self, runway: &str) {
        self.cleared.retain(|c| !same_runway(c, runway));
    }

    fn is_cleared(&self, runway: &str) -> bool {
        self.cleared.iter().any(|c| same_runway(c, runway))
    }

    /// Distance covered along the route.
    pub fn progress_m(&self) -> f64 {
        self.route.as_ref().map_or(0.0, |r| r.progress_m)
    }

    pub fn update(&mut self, airport: &Airport, ac: &AircraftState) -> Vec<TaxiEvent> {
        let p = airport.frame.to_local(ac.pos);
        if !(p.x.is_finite() && p.y.is_finite() && ac.t.is_finite()) {
            return vec![];
        }
        if ac.paused {
            self.paused = true;
            return vec![];
        }
        if !ac.on_ground {
            if ac.alt_agl_ft > AIRBORNE_FT {
                for i in std::mem::take(&mut self.inside) {
                    self.revoke_runway(&i.runway);
                }
            }
            self.last = Some((ac.t, p));
            self.paused = false;
            self.still_since = None;
            return vec![];
        }
        let mut events = Vec::new();
        // Where the segment that ends here starts, and how long it took.
        let (last, dt) = match self.last {
            Some((t, _)) if ac.t == t && !self.paused => return vec![],
            Some((t, q))
                if !self.paused && (0.0..=GAP_S).contains(&(ac.t - t)) && dist(p, q) <= JUMP_M =>
            {
                (q, ac.t - t)
            }
            None => (p, 0.0),
            Some((_, q)) => {
                self.relocalize(airport, p, dist(p, q) > JUMP_M);
                events.push(TaxiEvent::Relocalized);
                (p, 0.0)
            }
        };
        self.last = Some((ac.t, p));
        self.paused = false;
        self.check_holds(last, p, ac, &mut events);
        self.check_runways(airport, last, p, dt, &mut events);
        self.check_route(airport, p, ac, &mut events);
        events
    }

    /// A pause or a gap in the samples only stops the timers; a jump also forgets what was
    /// reported and uses up the clearance of a runway left behind.
    fn relocalize(&mut self, airport: &Airport, p: Xy, jumped: bool) {
        self.still_since = None;
        if let Some(r) = &mut self.route {
            r.off_since = None;
            r.last_off = None;
        }
        if !jumped {
            return;
        }
        let (stay, left): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.inside).into_iter().partition(|i| {
                airport
                    .runways
                    .iter()
                    .any(|r| r.id == i.runway && r.contains(p, RUNWAY_MARGIN_M))
            });
        self.inside = stay;
        for i in left {
            self.revoke_runway(&i.runway);
        }
        self.stop_reported = false;
        if let Some(r) = &mut self.route {
            for h in &mut r.holds {
                h.rearm();
            }
            r.joined = false;
            r.off_reported = false;
            let (progress, offset, _) = project(&r.route, p, 0.0, f64::INFINITY);
            if offset <= JUMP_M {
                r.progress_m = progress;
            }
        }
    }

    fn check_holds(&mut self, last: Xy, p: Xy, ac: &AircraftState, events: &mut Vec<TaxiEvent>) {
        let Some(route) = &mut self.route else {
            return;
        };
        for h in &mut route.holds {
            let runway = h.point.runway.clone();
            let cleared = self.cleared.iter().any(|c| same_runway(c, &runway));
            // Distance still to go to the line; negative past it.
            let to_go = |q: Xy| dot(sub(h.point.pos, q), h.point.dir);
            let aside = |q: Xy| dot(sub(q, h.point.pos), right(h.point.dir)).abs();
            let (before, now) = (to_go(last), to_go(p));
            if h.crossed {
                // Backed up behind the line: the next crossing counts again.
                if now > LINE_TOLERANCE_M && aside(p) <= h.point.half_width_m {
                    h.rearm();
                }
                continue;
            }
            if before > -LINE_TOLERANCE_M && now <= -LINE_TOLERANCE_M {
                // By segment, so a low sample rate cannot jump over the line.
                let k = (before + LINE_TOLERANCE_M) / (before - now);
                if aside(along(last, sub(p, last), k)) <= h.point.half_width_m {
                    h.crossed = true;
                    events.push(TaxiEvent::HoldShortCrossed { runway, cleared });
                    continue;
                }
            }
            if cleared || now < -LINE_TOLERANCE_M || aside(p) > h.point.half_width_m {
                continue;
            }
            if !h.approached && now < APPROACH_M && ac.gs_kt > APPROACH_KT {
                h.approached = true;
                events.push(TaxiEvent::HoldShortApproached);
            } else if !h.reached && now < HELD_M && ac.gs_kt < STILL_KT {
                h.reached = true;
                events.push(TaxiEvent::HoldShortReached { runway });
            }
        }
    }

    /// Adds up the time inside each runway by segment, so the result does not depend on where
    /// the samples fall.
    fn check_runways(
        &mut self,
        airport: &Airport,
        last: Xy,
        p: Xy,
        dt: f64,
        events: &mut Vec<TaxiEvent>,
    ) {
        // Runways under the segment and whether the aircraft is still there at its end. Where two
        // intersect it is on both.
        let mut on: Vec<(&str, bool)> = Vec::new();
        for r in &airport.runways {
            let Some((from, to)) = r.clip(last, p, 0.0, RUNWAY_MARGIN_M) else {
                continue;
            };
            on.push((&r.id, to >= 1.0));
            let inside_s = (to - from) * dt;
            match self.inside.iter_mut().find(|i| i.runway == r.id) {
                Some(i) => i.inside_s += inside_s,
                None => self.inside.push(Inside {
                    runway: r.id.clone(),
                    inside_s,
                    entered: false,
                    incursion: false,
                }),
            }
        }
        // Rolling on a cleared runway through an intersection is not an incursion on the other.
        let cleared = on.iter().any(|(id, _)| self.is_cleared(id));
        for i in &mut self.inside {
            if i.inside_s < ON_RUNWAY_S {
                continue;
            }
            if !i.entered {
                i.entered = true;
                events.push(TaxiEvent::RunwayEntered {
                    runway: i.runway.clone(),
                });
            }
            if !cleared && !i.incursion && on.iter().any(|(id, _)| *id == i.runway) {
                i.incursion = true;
                events.push(TaxiEvent::Incursion {
                    runway: i.runway.clone(),
                });
            }
        }
        let (stay, left): (Vec<_>, Vec<_>) = std::mem::take(&mut self.inside)
            .into_iter()
            .partition(|i| on.contains(&(i.runway.as_str(), true)));
        self.inside = stay;
        for i in left {
            self.revoke_runway(&i.runway);
            if i.entered {
                events.push(TaxiEvent::RunwayExited { runway: i.runway });
            }
        }
    }

    fn check_route(
        &mut self,
        airport: &Airport,
        p: Xy,
        ac: &AircraftState,
        events: &mut Vec<TaxiEvent>,
    ) {
        let Some(r) = self.route.as_mut().filter(|r| !r.done) else {
            return;
        };
        // Past the last holding point the aircraft is lining up, no longer taxiing.
        if r.route.hold_short.is_some() && r.holds.last().is_some_and(|h| h.crossed) {
            r.done = true;
            return;
        }
        // Near the last position, so a route that passes twice nearby is not cut short.
        let window = if r.joined {
            (r.progress_m - 50.0, r.progress_m + 300.0)
        } else {
            (0.0, f64::INFINITY)
        };
        let (progress, offset, corridor) = project(&r.route, p, window.0, window.1);
        if offset <= corridor {
            r.joined = true;
            r.progress_m = progress;
            r.off_since = None;
            r.off_reported = false;
        } else if r.joined && offset > 1.5 * corridor && ac.gs_kt > SLOW_KT {
            let since = *r.off_since.get_or_insert(ac.t);
            let quiet = r.last_off.is_none_or(|t| ac.t - t >= REPEAT_S);
            if ac.t - since >= OFF_ROUTE_S && !r.off_reported && quiet {
                r.off_reported = true;
                r.last_off = Some(ac.t);
                events.push(TaxiEvent::OffRoute);
            }
        } else {
            r.off_since = None;
        }

        let arrived = match &r.route.stand {
            Some(name) => airport
                .stands
                .iter()
                .find(|s| s.unique && s.name == *name)
                .is_some_and(|s| {
                    // Only gates fix the nose direction.
                    let gate = matches!(s.kind, 8 | 9 | 10 | 15);
                    dist(p, s.pos) <= s.radius_m
                        && (!gate
                            || diff180(s.heading_true, ac.hdg_true).abs() <= STAND_ALIGNED_DEG)
                }),
            None => r
                .route
                .points
                .last()
                .is_some_and(|&end| dist(p, end) < ARRIVED_M),
        };
        if arrived && ac.gs_kt < SLOW_KT {
            r.done = true;
            events.push(TaxiEvent::DestinationReached);
            return;
        }

        // Waiting for a clearance at a holding point is not a stop, and does not count towards one.
        let waiting = r.holds.iter().any(|h| {
            !h.crossed && h.reached && !self.cleared.iter().any(|c| same_runway(c, &h.point.runway))
        });
        if ac.gs_kt > SLOW_KT {
            self.still_since = None;
            self.stop_reported = false;
        } else if waiting || airport.stand_at(p).is_some() {
            self.still_since = None;
        } else if ac.gs_kt < STILL_KT {
            let since = *self.still_since.get_or_insert(ac.t);
            if ac.t - since >= STOPPED_S && !self.stop_reported {
                self.stop_reported = true;
                events.push(TaxiEvent::Stopped);
            }
        }
    }
}

/// "27" and "09/27" name the same runway.
fn same_runway(a: &str, b: &str) -> bool {
    a == b || a.split('/').any(|n| n == b) || b.split('/').any(|n| n == a)
}

/// (distance along the route, distance from it, corridor there), looking only between `from` and `to`.
fn project(route: &TaxiRoute, p: Xy, from: f64, to: f64) -> (f64, f64, f64) {
    let mut start = 0.0;
    let mut best = (0.0, f64::INFINITY, crate::graph::DEFAULT_CORRIDOR_M);
    for (w, &corridor) in route.points.windows(2).zip(&route.corridor_m) {
        let len = dist(w[0], w[1]);
        if start + len >= from && start <= to {
            let (q, t) = closest(p, w[0], w[1]);
            if dist(p, q) < best.1 {
                best = (start + t * len, dist(p, q), corridor);
            }
        }
        start += len;
    }
    best
}
