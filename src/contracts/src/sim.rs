//! What comes from the simulator. An absent field is `None`, never a silent default.

use serde::{Deserialize, Serialize};

use crate::atc::Origin;
use crate::geo::LatLon;
use crate::guard::ApprovedCommand;
use crate::raw::RawAirport;

pub type Hz = u32;

/// One sample of the user aircraft; `t` in seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AircraftState {
    pub t: f64,
    pub paused: bool,
    pub on_ground: bool,
    pub pos: LatLon,
    pub alt_msl_ft: f64,
    pub alt_ind_ft: f64,
    pub alt_agl_ft: f64,
    pub gs_kt: f64,
    pub ias_kt: f64,
    pub vs_fpm: f64,
    pub hdg_true: f64,
    pub hdg_mag: f64,
    pub track_true: f64,
    pub parking_brake: Option<bool>,
    pub engines_running: Option<bool>,
    pub weight_lb: Option<f64>,
    pub ident: AircraftIdent,
    pub env: Environment,
}

/// Identification strings as the simulator gives them; empty when not filled in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AircraftIdent {
    pub title: String,
    pub atc_id: String,
    pub airline: String,
    pub flight_number: String,
    pub model: String,
}

/// Weather at the aircraft.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Environment {
    pub wind_kt: Option<f64>,
    pub wind_dir_true: Option<f64>,
    pub qnh_hpa: Option<f64>,
    pub temp_c: Option<f64>,
    pub visibility_m: Option<f64>,
    pub precipitation: Option<bool>,
}

/// One COM radio; `index` is 1 to 3.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadioState {
    pub index: u8,
    pub available: bool,
    pub status_ok: bool,
    pub active: Hz,
    pub standby: Hz,
    pub receiving: bool,
    pub spacing_833: bool,
    pub sim_ident: Option<String>,
    pub sim_type: Option<String>,
    pub volume: Option<f32>,
}

/// All radios; `transmitter` is a COM index and `squawk` reads as decimal digits (4271 == "4271").
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Radios {
    pub com: Vec<RadioState>,
    pub transmitter: Option<u8>,
    pub squawk: Option<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FlightRules {
    Ifr,
    Vfr,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlightPlan {
    pub rules: Option<FlightRules>,
    pub origin: Option<String>,
    pub destination: Option<String>,
    pub cruise_ft: Option<i32>,
    pub waypoints: Vec<Waypoint>,
    pub source: Origin,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waypoint {
    pub id: String,
    pub pos: Option<LatLon>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrafficTarget {
    pub id: u32,
    pub pos: LatLon,
    pub alt_ft: f64,
    pub hdg_true: f64,
    pub gs_kt: f64,
    pub on_ground: bool,
    pub kind: String,
}

/// Entry of the simulator's airport list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AirportRef {
    pub icao: String,
    pub pos: LatLon,
    pub elev_ft: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SimEvent {
    Connected { sim: String },
    Disconnected { reason: String },
    Aircraft(Box<AircraftState>),
    Radios(Radios),
    Plan(FlightPlan),
    Traffic(Vec<TrafficTarget>),
    AirportList(Vec<AirportRef>),
    Airport(Box<RawAirport>),
    AirportMissing(String),
    FlightLoaded,
    AircraftSwitched,
    Crashed,
}

/// One implementation per simulator.
pub trait SimLink {
    fn poll(&mut self, now: f64, out: &mut Vec<SimEvent>);
    fn request_airport(&mut self, icao: &str);
    fn execute(&mut self, cmd: &ApprovedCommand) -> Result<(), String>;
    /// Problems found since the last call, in plain Portuguese; each one is given only once.
    fn warnings(&mut self) -> Vec<String> {
        Vec::new()
    }
}
