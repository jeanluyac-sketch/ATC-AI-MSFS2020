//! Airport in memory (doc 07 §3.1).

use atc_contracts::atc::Station;
use atc_contracts::geo::{LatLon, LocalFrame, Xy, diff180, norm360};
use atc_contracts::raw::{RawAirport, RawProcedure, RawRunway};
use atc_contracts::ui::{MapEdge, MapModel, MapRunway, MapStand};

use crate::calibration::{Calibration, HeadingRef, calibrate};
use crate::directory::stations;
use crate::geom::{along, dist, dist_to_segment, dot, right, sub, unit};
use crate::graph::{Graph, GraphLevel, PathKind, QualityReport};

const START_RUNWAY: i32 = 1;
/// A path through the very end of the runway is on it; 1 cm covers rounding.
const TOUCH_MARGIN_M: f64 = 1.01;
/// Farther than this from the reference point the data is wrong.
const MAX_OFFSET_M: f64 = 20_000.0;

/// False also for coordinates that are not finite.
pub(crate) fn near_reference(p: Xy) -> bool {
    p.x.hypot(p.y) <= MAX_OFFSET_M
}

#[derive(Clone, Debug)]
pub struct Airport {
    pub icao: String,
    pub name: String,
    pub pos: LatLon,
    pub elev_ft: f64,
    /// Degrees, east positive; see `to_true`.
    pub magvar: f64,
    pub frame: LocalFrame,
    pub calibration: Calibration,
    pub runways: Vec<Runway>,
    /// Empty when the calibration is not approved: their position would be a guess.
    pub stands: Vec<Stand>,
    pub graph: Graph,
    pub stations: Vec<Station>,
    pub procedures: Vec<RawProcedure>,
    pub report: QualityReport,
}

/// `id` is "09/27", or "R0" when an end has no speakable name.
#[derive(Clone, Debug, PartialEq)]
pub struct Runway {
    pub id: String,
    pub center: Xy,
    /// True, of `ends[0]`.
    pub heading_true: f64,
    pub length_m: f64,
    pub width_m: f64,
    pub surface: i32,
    /// Primary and secondary.
    pub ends: [End; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct End {
    /// "09", "27L"; `None` when the simulator's number has no known meaning.
    pub name: Option<String>,
    pub number: i32,
    pub designator: i32,
    pub threshold: Xy,
    pub heading_true: f64,
    pub ils: bool,
}

/// One end seen by whoever uses it for take-off or landing.
#[derive(Clone, Copy, Debug)]
pub struct RunwayEnd<'a> {
    pub runway: &'a Runway,
    pub end: &'a End,
    pub opposite: &'a End,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stand {
    pub name: String,
    /// False when another stand has the same name: never assigned nor spoken.
    pub unique: bool,
    pub pos: Xy,
    pub heading_true: f64,
    pub radius_m: f64,
    pub kind: i32,
    pub node: usize,
    /// Has a routable path.
    pub linked: bool,
}

impl Runway {
    fn new(
        index: usize,
        raw: &RawRunway,
        correction_deg: f64,
        frame: &LocalFrame,
        airport: &RawAirport,
    ) -> Self {
        let mut heading_true = norm360(raw.heading + correction_deg);
        // HEADING is assumed to belong to the primary end; a START row of the same end settles it.
        let reversed = airport.starts.iter().any(|s| {
            s.kind == START_RUNWAY
                && (s.number, s.designator) == (raw.primary_number, raw.primary_designator)
                && diff180(heading_true, s.heading).abs() > 90.0
        });
        if reversed {
            heading_true = norm360(heading_true + 180.0);
        }
        let center = frame.to_local(raw.pos);
        let end = |number, designator, heading_true, ils| End {
            name: runway_name(number, designator),
            number,
            designator,
            threshold: along(center, unit(heading_true), -raw.length_m / 2.0),
            heading_true,
            ils,
        };
        let ends = [
            end(
                raw.primary_number,
                raw.primary_designator,
                heading_true,
                raw.primary_ils,
            ),
            end(
                raw.secondary_number,
                raw.secondary_designator,
                norm360(heading_true + 180.0),
                raw.secondary_ils,
            ),
        ];
        let id = match (&ends[0].name, &ends[1].name) {
            (Some(a), Some(b)) => format!("{a}/{b}"),
            _ => format!("R{index}"),
        };
        Self {
            id,
            center,
            heading_true,
            length_m: raw.length_m,
            width_m: raw.width_m,
            surface: raw.surface,
            ends,
        }
    }

    /// Accepts the runway id or the name of either end.
    pub fn is(&self, name: &str) -> bool {
        self.id == name || self.ends.iter().any(|e| e.name.as_deref() == Some(name))
    }

    /// (distance from the centre along `heading_true`, distance to the right of the axis).
    pub fn axis(&self, p: Xy) -> (f64, f64) {
        let (d, u) = (sub(p, self.center), unit(self.heading_true));
        (dot(d, u), dot(d, right(u)))
    }

    /// `margin_m` widens the sides only (doc 07 §3.7.6).
    pub fn contains(&self, p: Xy, margin_m: f64) -> bool {
        let (a, side) = self.axis(p);
        a.abs() <= self.length_m / 2.0 && side.abs() <= self.width_m / 2.0 + margin_m
    }

    /// Part of the segment, as fractions of its length, inside the rectangle grown by the margins.
    pub(crate) fn clip(&self, a: Xy, b: Xy, along_m: f64, side_m: f64) -> Option<(f64, f64)> {
        let ((a0, a1), (b0, b1)) = (self.axis(a), self.axis(b));
        let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
        for (from, to, half) in [
            (a0, b0, self.length_m / 2.0 + along_m),
            (a1, b1, self.width_m / 2.0 + side_m),
        ] {
            let d = to - from;
            if d == 0.0 {
                if from.abs() > half {
                    return None;
                }
                continue;
            }
            let (t0, t1) = ((-half - from) / d, (half - from) / d);
            lo = lo.max(t0.min(t1));
            hi = hi.min(t0.max(t1));
        }
        (lo <= hi).then_some((lo, hi))
    }

    /// Does a path between these points need a clearance for the runway?
    pub(crate) fn touches(&self, a: Xy, b: Xy) -> bool {
        self.clip(a, b, TOUCH_MARGIN_M, TOUCH_MARGIN_M).is_some()
    }

    /// Position and size are numbers an airport can have.
    fn usable(&self) -> bool {
        near_reference(self.center)
            && self.heading_true.is_finite()
            && (0.0..=MAX_OFFSET_M).contains(&self.length_m)
            && (0.0..=MAX_OFFSET_M).contains(&self.width_m)
    }
}

fn runway_name(number: i32, designator: i32) -> Option<String> {
    let side = match designator {
        0 => "",
        1 => "L",
        2 => "R",
        3 => "C",
        _ => return None,
    };
    (1..=36)
        .contains(&number)
        .then(|| format!("{number:02}{side}"))
}

/// Parking name from the raw enums (doc 07 §3.1 item 6).
pub(crate) fn stand_name(name: i32, suffix: i32, number: u32) -> String {
    const SIDES: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let letter = |n: i32| (b'A' + (n - 12) as u8) as char;
    let prefix = match name {
        2..=9 => SIDES[name as usize - 2].to_string(),
        10 => "Gate ".into(),
        11 => "Dock ".into(),
        12..=37 => letter(name).to_string(),
        _ => String::new(),
    };
    let suffix = match suffix {
        12..=37 => letter(suffix).to_string(),
        _ => String::new(),
    };
    format!("{prefix}{number}{suffix}")
}

/// The only place that knows the sign: true = magnetic + variation, east positive.
/// Not verified: the simulator documentation read so far does not state the sign of `MAGVAR`.
fn mag_to_true(mag: f64, magvar: f64) -> f64 {
    norm360(mag + magvar)
}

impl Airport {
    /// `prior` is the BIAS convention already proved at another airport (`Airports::convention`);
    /// it only settles an ambiguous calibration.
    pub fn build(raw: &RawAirport, prior: Option<u8>) -> Airport {
        let frame = LocalFrame::new(raw.pos);
        let read = |correction_deg: f64| -> Vec<Runway> {
            raw.runways
                .iter()
                .enumerate()
                .map(|(i, r)| Runway::new(i, r, correction_deg, &frame, raw))
                .filter(Runway::usable)
                .collect()
        };
        // RUNWAY.HEADING is not documented as true or magnetic, so both readings are tried.
        let as_true = read(0.0);
        let corrected = (raw.magvar.is_finite() && raw.magvar != 0.0)
            .then(|| read(mag_to_true(0.0, raw.magvar)));
        let calibration = calibrate(raw, &as_true, corrected.as_deref(), prior);
        let runways = match (calibration.heading_ref, corrected) {
            (HeadingRef::Magnetic, Some(corrected)) => corrected,
            _ => as_true,
        };
        let (graph, stands, mut report) = Graph::build(raw, &runways, &calibration);
        report.discarded_runways = raw.runways.len() - runways.len();
        Airport {
            icao: raw.icao.clone(),
            name: raw.name.clone(),
            pos: raw.pos,
            elev_ft: raw.elev_m / 0.3048,
            magvar: raw.magvar,
            frame,
            calibration,
            runways,
            stands,
            graph,
            stations: stations(raw),
            procedures: raw.procedures.clone(),
            report,
        }
    }

    pub fn to_true(&self, heading_mag: f64) -> f64 {
        mag_to_true(heading_mag, self.magvar)
    }

    pub fn to_mag(&self, heading_true: f64) -> f64 {
        mag_to_true(heading_true, -self.magvar)
    }

    /// By end name ("27").
    pub fn end(&self, runway: &str) -> Option<RunwayEnd<'_>> {
        self.runways.iter().find_map(|r| {
            let i = r
                .ends
                .iter()
                .position(|e| e.name.as_deref() == Some(runway))?;
            Some(RunwayEnd {
                runway: r,
                end: &r.ends[i],
                opposite: &r.ends[1 - i],
            })
        })
    }

    /// Of overlapping candidates, the one whose axis is closest.
    pub fn on_runway(&self, p: Xy, margin_m: f64) -> Option<&Runway> {
        self.runways
            .iter()
            .filter(|r| r.contains(p, margin_m))
            .min_by(|a, b| a.axis(p).1.abs().total_cmp(&b.axis(p).1.abs()))
    }

    /// Stand under `p`, whatever the heading.
    pub fn stand_at(&self, p: Xy) -> Option<&Stand> {
        self.stands
            .iter()
            .filter(|s| dist(s.pos, p) <= s.radius_m)
            .min_by(|a, b| dist(a.pos, p).total_cmp(&dist(b.pos, p)))
    }

    /// Inside the airport surface: runways, taxiway corridors and stands.
    pub fn contains(&self, pos: LatLon) -> bool {
        let p = self.frame.to_local(pos);
        if self.on_runway(p, 0.0).is_some() || self.stand_at(p).is_some() {
            return true;
        }
        if self.graph.level != GraphLevel::Ok {
            // shortcut: without a graph the apron is unknown, so 1 km around the runway counts;
            // replace when the simulator offers a real boundary.
            return self
                .runways
                .iter()
                .any(|r| dist_to_segment(p, r.ends[0].threshold, r.ends[1].threshold) <= 1000.0);
        }
        self.graph.edges.iter().any(|e| {
            let (a, b) = self.graph.ends(e);
            dist_to_segment(p, a, b) <= e.corridor_m()
        })
    }

    pub fn map(&self) -> MapModel {
        let name = |e: &End| e.name.clone().unwrap_or_default();
        MapModel {
            icao: self.icao.clone(),
            runways: self
                .runways
                .iter()
                .map(|r| MapRunway {
                    a: r.ends[0].threshold,
                    b: r.ends[1].threshold,
                    width_m: r.width_m,
                    name_a: name(&r.ends[0]),
                    name_b: name(&r.ends[1]),
                })
                .collect(),
            taxiways: self
                .graph
                .edges
                .iter()
                .filter(|e| e.routable && e.kind != PathKind::Runway)
                .map(|e| {
                    let (a, b) = self.graph.ends(e);
                    MapEdge {
                        a,
                        b,
                        width_m: e.width_m.unwrap_or(15.0),
                        name: e.name.clone(),
                    }
                })
                .collect(),
            stands: self
                .stands
                .iter()
                .map(|s| MapStand {
                    pos: s.pos,
                    radius_m: s.radius_m,
                    name: s.name.clone(),
                })
                .collect(),
            holds: self
                .graph
                .holds
                .iter()
                .map(|h| self.graph.nodes[h.node].pos)
                .collect(),
            frame_ref: self.pos,
        }
    }
}
