//! Airport exactly as the Facilities API delivers it (doc 03 §3.11.3); enums stay as raw integers.

use serde::{Deserialize, Serialize};

use crate::geo::LatLon;
use crate::sim::Hz;

/// Contents of `airports/<ICAO>.json` (ADR-0022).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RawAirport {
    pub icao: String,
    pub region: String,
    pub name: String,
    pub pos: LatLon,
    pub elev_m: f64,
    pub magvar: f64,
    pub tower: Option<LatLon>,
    pub runways: Vec<RawRunway>,
    pub starts: Vec<RawStart>,
    pub freqs: Vec<RawFreq>,
    pub points: Vec<RawPoint>,
    pub parkings: Vec<RawParking>,
    pub paths: Vec<RawPath>,
    pub names: Vec<String>,
    pub procedures: Vec<RawProcedure>,
    pub expected: Counts,
    pub sim_build: String,
    /// ISO 8601, UTC.
    pub read_at: String,
}

impl RawAirport {
    /// Sections with fewer rows than the simulator announced.
    pub fn incomplete(&self) -> Vec<&'static str> {
        let procs = |kind| self.procedures.iter().filter(|p| p.kind == kind).count();
        let e = &self.expected;
        [
            ("runways", self.runways.len(), e.runways),
            ("starts", self.starts.len(), e.starts),
            ("freqs", self.freqs.len(), e.freqs),
            ("points", self.points.len(), e.points),
            ("parkings", self.parkings.len(), e.parkings),
            ("paths", self.paths.len(), e.paths),
            ("names", self.names.len(), e.names),
            ("sids", procs(ProcKind::Sid), e.sids),
            ("stars", procs(ProcKind::Star), e.stars),
            ("approaches", procs(ProcKind::Approach), e.approaches),
        ]
        .into_iter()
        .filter(|&(_, got, expected)| got < expected as usize)
        .map(|(section, ..)| section)
        .collect()
    }
}

/// Row counts announced by the simulator (`N_*`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub runways: u32,
    pub starts: u32,
    pub freqs: u32,
    pub points: u32,
    pub parkings: u32,
    pub paths: u32,
    pub names: u32,
    pub sids: u32,
    pub stars: u32,
    pub approaches: u32,
}

/// `pos` is the runway centre; `heading` is true.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RawRunway {
    pub pos: LatLon,
    pub heading: f64,
    pub length_m: f64,
    pub width_m: f64,
    pub pattern_alt_m: Option<f64>,
    pub surface: i32,
    pub primary_number: i32,
    pub secondary_number: i32,
    pub primary_designator: i32,
    pub secondary_designator: i32,
    pub primary_ils: bool,
    pub secondary_ils: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RawStart {
    pub pos: LatLon,
    pub heading: f64,
    pub number: i32,
    pub designator: i32,
    pub kind: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawFreq {
    pub kind: i32,
    pub hz: Hz,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RawPoint {
    pub kind: i32,
    pub orientation: i32,
    pub bias_x: f64,
    pub bias_z: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RawParking {
    pub kind: i32,
    pub name: i32,
    pub suffix: i32,
    pub number: u32,
    pub heading: f64,
    pub radius_m: f64,
    pub bias_x: f64,
    pub bias_z: f64,
}

/// `start` and `end` index `points`, or `parkings` for the end of a parking path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RawPath {
    pub kind: i32,
    pub start: u32,
    pub end: u32,
    pub name_index: u32,
    pub width_m: f64,
    pub weight_lb: u32,
    pub runway_number: i32,
    pub runway_designator: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ProcKind {
    Sid,
    Star,
    Approach,
}

/// `runways` holds (number, designator) pairs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RawProcedure {
    pub kind: ProcKind,
    pub name: String,
    pub runways: Vec<(i32, i32)>,
    pub first_fix: Option<String>,
    pub last_fix: Option<String>,
    pub approach_type: Option<i32>,
    pub faf_alt_ft: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_sections_are_incomplete_and_json_round_trips() {
        let a = RawAirport {
            icao: "ZZAA".into(),
            region: String::new(),
            name: "Ficticio".into(),
            pos: LatLon {
                lat: -30.0,
                lon: -20.0,
            },
            elev_m: 91.44,
            magvar: 0.0,
            tower: None,
            runways: vec![],
            starts: vec![],
            freqs: vec![],
            points: vec![],
            parkings: vec![],
            paths: vec![],
            names: vec!["A".into()],
            procedures: vec![],
            expected: Counts {
                names: 1,
                runways: 2,
                stars: 1,
                ..Counts::default()
            },
            sim_build: String::new(),
            read_at: String::new(),
        };
        assert_eq!(a.incomplete(), ["runways", "stars"]);
        let json = serde_json::to_string(&a).unwrap();
        assert_eq!(serde_json::from_str::<RawAirport>(&json).unwrap(), a);
    }
}
