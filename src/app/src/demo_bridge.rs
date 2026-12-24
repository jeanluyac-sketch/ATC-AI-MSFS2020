//! Turns what the engine put in force into orders for the demo crew.
//!
//! The demo pilot flies only what was read back, so an order comes from `Output::Acknowledged`
//! (or from the taxi route that goes with it), never from what was merely said.

use atc_airport::Airport;
use atc_contracts::atc::{Action, Phase};
use atc_contracts::geo::distance_nm;
use atc_engine::{Alert, Output, World};
use atc_sim::demo::DemoOrder;

/// Stopped this long at the end of the taxi in, the crew shuts the engines down.
const SHUTDOWN_S: f64 = 8.0;
/// Turning towards the next waypoint starts here.
const PASSED_NM: f64 = 2.5;

#[derive(Clone, Debug, Default)]
pub struct DemoBridge {
    stopped_since: Option<f64>,
    down: bool,
    /// Index in the plan of the waypoint being flown to.
    leg: Option<usize>,
}

/// Airport the aircraft is at, or the closest one.
fn here<'a>(w: &World<'a>) -> Option<&'a Airport> {
    w.airports.containing(w.ac.pos).or_else(|| {
        let nm = |a: &&Airport| distance_nm(a.pos, w.ac.pos);
        let fields = w.airports.loaded().iter().filter(|a| !a.runways.is_empty());
        fields.min_by(|a, b| nm(a).total_cmp(&nm(b)))
    })
}

impl DemoBridge {
    /// Call it every step with the outputs of the step, even when there are none.
    pub fn orders(&mut self, outs: &[Output], phase: Phase, w: &World) -> Vec<DemoOrder> {
        let mut orders: Vec<DemoOrder> = outs.iter().filter_map(|o| order(o, w)).collect();
        self.navigate(outs, w, &mut orders);
        if phase != Phase::TaxiIn {
            self.down = false;
        }
        let at_stand = phase == Phase::TaxiIn
            && w.ac.gs_kt < 0.1
            && here(w).is_some_and(|a| a.stand_at(a.frame.to_local(w.ac.pos)).is_some());
        if !at_stand {
            self.stopped_since = None;
        } else if w.now - *self.stopped_since.get_or_insert(w.now) >= SHUTDOWN_S && !self.down {
            self.down = true;
            orders.push(DemoOrder::Shutdown);
        }
        orders
    }

    /// After a "direct" the crew goes on along the plan, as the FMS would.
    fn navigate(&mut self, outs: &[Output], w: &World, orders: &mut Vec<DemoOrder>) {
        for o in outs {
            match o {
                Output::Acknowledged(Action::Direct { fix }) => {
                    self.leg = w.plan.waypoints.iter().position(|p| p.id == *fix);
                }
                Output::Acknowledged(
                    Action::Heading { .. } | Action::ClearApproach { .. } | Action::GoAround { .. },
                )
                | Output::Alert(Alert::SessionReset) => self.leg = None,
                _ => {}
            }
        }
        let pos = |i: usize| w.plan.waypoints.get(i)?.pos;
        if let Some(i) = self.leg
            && pos(i).is_some_and(|p| distance_nm(p, w.ac.pos) < PASSED_NM)
        {
            self.leg = pos(i + 1).map(|_| i + 1);
            orders.extend(pos(i + 1).map(DemoOrder::Direct));
        }
    }
}

fn order(o: &Output, w: &World) -> Option<DemoOrder> {
    let field = here(w)?;
    let icao = field.icao.clone();
    let action = match o {
        Output::Route(Some(r)) => {
            let points = r.points.iter().map(|p| field.frame.to_latlon(*p));
            return Some(DemoOrder::Taxi(points.collect()));
        }
        Output::Acknowledged(a) => a,
        _ => return None,
    };
    Some(match action {
        Action::IfrClearance { initial_alt_ft, .. } => DemoOrder::Climb(f64::from(*initial_alt_ft)),
        Action::Pushback { .. } => {
            let plan = field.pushback(&field.locate(w.ac).stand?)?;
            DemoOrder::Pushback {
                facing_true: plan.facing_true,
                points: plan
                    .points
                    .iter()
                    .map(|p| field.frame.to_latlon(*p))
                    .collect(),
            }
        }
        Action::HoldPosition => DemoOrder::Hold,
        Action::LineUp { runway } => DemoOrder::LineUp {
            icao,
            runway: runway.clone(),
        },
        Action::Takeoff { runway, .. } | Action::VfrTakeoff { runway, .. } => DemoOrder::Takeoff {
            icao,
            runway: runway.clone(),
        },
        Action::Climb { alt_ft } => DemoOrder::Climb(f64::from(*alt_ft)),
        Action::Descend { alt_ft, .. } => DemoOrder::Descend(f64::from(*alt_ft)),
        Action::Heading { mag, .. } => DemoOrder::Heading(f64::from(*mag)),
        Action::Direct { fix } => {
            let known = w.plan.waypoints.iter().find(|p| p.id == *fix)?;
            DemoOrder::Direct(known.pos?)
        }
        Action::ClearApproach { runway, .. } => DemoOrder::Approach {
            icao,
            runway: runway.clone(),
        },
        Action::Land { .. } | Action::TouchAndGo { .. } => DemoOrder::Land,
        Action::GoAround { alt_ft, .. } => DemoOrder::GoAround {
            alt_ft: f64::from(*alt_ft),
        },
        _ => return None,
    })
}
