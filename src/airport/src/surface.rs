//! Where the aircraft is and which runway is in use (doc 07 §§3.9.1, 3.10).

use atc_contracts::geo::{Xy, diff180};
use atc_contracts::sim::{AircraftState, Environment};

use crate::geom::{dist, dist_to_segment, heading};
use crate::graph::PathKind;
use crate::model::{Airport, End, Runway};

const ALIGNED_DEG: f64 = 20.0;
const THRESHOLD_M: f64 = 150.0;
const CALM_KT: f64 = 5.0;
const RUNWAY_CHANGE_S: f64 = 600.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    Runway,
    /// On a named taxiway.
    Taxiway,
    /// On a taxi path without a name.
    Unnamed,
    Stand,
    OffGraph,
    Airborne,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceLocation {
    pub element: Element,
    /// Runway id, "09/27".
    pub runway: Option<String>,
    pub via: Option<String>,
    /// Only when the name identifies one stand.
    pub stand: Option<String>,
    pub nearest_hold: Option<NearHold>,
    /// Lined up inside the runway close to this end, "27".
    pub at_threshold: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NearHold {
    pub node: usize,
    pub runway: String,
    pub distance_m: f64,
}

/// Runway in use so far; one per airport, reset when used for another.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunwayMemory {
    airport: String,
    current: Option<String>,
    /// Better candidate and since when.
    candidate: Option<(String, f64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunwayReason {
    Headwind,
    Longest,
    Ils,
    LowestNumber,
    /// Another end is better now, but not yet for 10 minutes.
    Held,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunwayDecision {
    pub end: String,
    pub reason: RunwayReason,
    /// Negative is tailwind; `None` without wind data.
    pub headwind_kt: Option<f64>,
    /// Positive comes from the right.
    pub crosswind_kt: Option<f64>,
}

/// (headwind, crosswind from the right).
fn components(end: &End, wind: (f64, f64)) -> (f64, f64) {
    let (sin, cos) = diff180(end.heading_true, wind.1).to_radians().sin_cos();
    (wind.0 * cos, wind.0 * sin)
}

impl Airport {
    pub fn locate(&self, ac: &AircraftState) -> SurfaceLocation {
        let mut at = SurfaceLocation {
            element: Element::Airborne,
            runway: None,
            via: None,
            stand: None,
            nearest_hold: None,
            at_threshold: None,
        };
        if !ac.on_ground {
            return at;
        }
        let p = self.frame.to_local(ac.pos);
        at.nearest_hold = self
            .graph
            .holds
            .iter()
            .map(|h| NearHold {
                node: h.node,
                runway: self.runways[h.runway].id.clone(),
                distance_m: dist(p, self.graph.nodes[h.node].pos),
            })
            .min_by(|a, b| a.distance_m.total_cmp(&b.distance_m));
        let aligned = |heading_true: f64| diff180(heading_true, ac.hdg_true).abs() <= ALIGNED_DEG;
        if let Some(r) = self.on_runway(p, 0.0) {
            at.element = Element::Runway;
            at.runway = Some(r.id.clone());
            at.at_threshold = r
                .ends
                .iter()
                .find(|e| aligned(e.heading_true) && dist(p, e.threshold) <= THRESHOLD_M)
                .and_then(|e| e.name.clone());
            return at;
        }
        if let Some(s) = self.stand_at(p).filter(|s| aligned(s.heading_true)) {
            at.element = Element::Stand;
            at.stand = s.unique.then(|| s.name.clone());
            return at;
        }
        at.element = match self.path_under(p, ac.hdg_true) {
            None => Element::OffGraph,
            Some(name) => {
                at.via = name;
                if at.via.is_some() {
                    Element::Taxiway
                } else {
                    Element::Unnamed
                }
            }
        };
        at
    }

    /// Name of the best path whose corridor holds `p`; the heading settles crossings.
    fn path_under(&self, p: Xy, hdg: f64) -> Option<Option<String>> {
        self.graph
            .edges
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    PathKind::Taxi | PathKind::Parking | PathKind::Closed
                )
            })
            .filter_map(|e| {
                let (a, b) = self.graph.ends(e);
                let d = dist_to_segment(p, a, b) / e.corridor_m();
                let turn = diff180(heading(a, b), hdg).abs();
                (d <= 1.0).then(|| (d + turn.min(180.0 - turn) / 90.0, e))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, e)| e.name.clone())
    }

    /// `env` is the weather at this airport, `None` when the aircraft is elsewhere.
    pub fn runway_in_use(
        &self,
        env: Option<&Environment>,
        memory: &mut RunwayMemory,
        now: f64,
    ) -> Option<RunwayDecision> {
        let wind = env.and_then(|e| e.wind_kt.zip(e.wind_dir_true));
        let mut ends: Vec<(&Runway, &End, &String)> = self
            .runways
            .iter()
            .flat_map(|r| r.ends.iter().map(move |e| (r, e)))
            .filter_map(|(r, e)| Some((r, e, e.name.as_ref()?)))
            .collect();
        let blowing = wind.filter(|w| w.0 >= CALM_KT);
        // Tenths of a knot, so parallel runways tie.
        let head = |e: &End| blowing.map_or(0, |w| (components(e, w).0 * 10.0).round() as i64);
        ends.sort_by(|a, b| {
            head(b.1)
                .cmp(&head(a.1))
                .then(b.0.length_m.total_cmp(&a.0.length_m))
                .then(b.1.ils.cmp(&a.1.ils))
                .then(a.2.cmp(b.2))
        });
        let best = *ends.first()?;
        let mut reason = match ends.get(1) {
            Some(n) if head(n.1) == head(best.1) => {
                if n.0.length_m != best.0.length_m {
                    RunwayReason::Longest
                } else if n.1.ils != best.1.ils {
                    RunwayReason::Ils
                } else {
                    RunwayReason::LowestNumber
                }
            }
            _ => RunwayReason::Headwind,
        };

        if memory.airport != self.icao {
            *memory = RunwayMemory {
                airport: self.icao.clone(),
                ..RunwayMemory::default()
            };
        }
        let current = memory
            .current
            .as_ref()
            .and_then(|c| ends.iter().find(|e| e.2 == c).copied());
        let chosen = match current {
            Some(c) if c.2 != best.2 => {
                let since = match &memory.candidate {
                    Some((name, since)) if name == best.2 => *since,
                    _ => now,
                };
                memory.candidate = Some((best.2.clone(), since));
                if now - since >= RUNWAY_CHANGE_S {
                    best
                } else {
                    reason = RunwayReason::Held;
                    c
                }
            }
            _ => best,
        };
        if chosen.2 == best.2 {
            memory.candidate = None;
        }
        memory.current = Some(chosen.2.clone());
        let parts = wind.map(|w| components(chosen.1, w));
        Some(RunwayDecision {
            end: chosen.2.clone(),
            reason,
            headwind_kt: parts.map(|p| p.0),
            crosswind_kt: parts.map(|p| p.1),
        })
    }
}
