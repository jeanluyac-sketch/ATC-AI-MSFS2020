//! Flight phases, controllers, handoffs, turns, ATIS and the PM. Pure: no clock, I/O or randomness.

mod atis;
mod controllers;
mod cues;
mod permit;
mod phase;
mod pm;
mod radar;
mod readback;
mod state;
mod surface;
mod turn;
mod values;
mod view;

pub use pm::{Pm, PmAct, PmConfig};
pub use state::{Alert, Assigned, Emergency, Engine, EngineConfig, Output, Params, SilentReason};
pub use turn::{PilotTx, PlannedAction, TurnPlan, TxFrom};
pub use values::speech_s;
pub use view::EngineView;

use atc_airport::Airports;
use atc_contracts::sim::{AircraftState, FlightPlan, Radios, TrafficTarget};

/// Everything the engine may look at in one step; `now` in seconds of simulated time.
#[derive(Clone, Copy)]
pub struct World<'a> {
    pub now: f64,
    pub ac: &'a AircraftState,
    pub radios: &'a Radios,
    pub plan: &'a FlightPlan,
    pub traffic: &'a [TrafficTarget],
    pub airports: &'a Airports,
    pub connected: bool,
}
