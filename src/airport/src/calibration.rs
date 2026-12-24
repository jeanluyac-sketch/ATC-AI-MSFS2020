//! Finds which way `BIAS_X`/`BIAS_Z` point (doc 07 §3.2).

use atc_contracts::geo::Xy;
use atc_contracts::raw::RawAirport;

use crate::geom::{dist, dist_to_segment, xy};
use crate::graph::{PathKind, match_runway};
use crate::model::Runway;

const MAX_RESIDUAL_M: f64 = 5.0;
const SEPARATION_RATIO: f64 = 3.0;
/// Below this residual the ratio test would compare rounding noise.
const RESIDUAL_FLOOR_M: f64 = 1.0;

/// (axes swapped, sign of east, sign of north) for H1 to H8.
const HYPOTHESES: [(bool, f64, f64); 8] = [
    (false, 1.0, 1.0),
    (false, 1.0, -1.0),
    (false, -1.0, 1.0),
    (false, -1.0, -1.0),
    (true, 1.0, 1.0),
    (true, 1.0, -1.0),
    (true, -1.0, 1.0),
    (true, -1.0, -1.0),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalibrationStatus {
    Approved,
    Ambiguous,
    Failed,
    /// The simulator gave no taxi data.
    NotRun,
}

/// How the simulator's `RUNWAY.HEADING` reads at this airport; the model always holds true headings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadingRef {
    True,
    Magnetic,
    /// No approved calibration to tell; taken as true.
    Unverified,
}

/// `hypothesis` is 1 to 8 and only present when approved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Calibration {
    pub status: CalibrationStatus,
    pub hypothesis: Option<u8>,
    pub residual_m: Option<f64>,
    pub heading_ref: HeadingRef,
}

pub(crate) fn apply(hypothesis: u8, bias_x: f64, bias_z: f64) -> Xy {
    let (swap, east, north) = HYPOTHESES[hypothesis as usize - 1];
    let (e, n) = if swap {
        (bias_z, bias_x)
    } else {
        (bias_x, bias_z)
    };
    xy(e * east, n * north)
}

/// Inverse of `apply`: (bias_x, bias_z).
pub(crate) fn invert(hypothesis: u8, p: Xy) -> (f64, f64) {
    let (swap, east, north) = HYPOTHESES[hypothesis as usize - 1];
    let (e, n) = (p.x * east, p.y * north);
    if swap { (n, e) } else { (e, n) }
}

pub(crate) fn calibrate(raw: &RawAirport, runways: &[Runway], parked: Option<Xy>) -> Calibration {
    let outcome = |status, hypothesis, residual_m| Calibration {
        status,
        hypothesis,
        residual_m,
        heading_ref: if status == CalibrationStatus::Approved {
            HeadingRef::True
        } else {
            HeadingRef::Unverified
        },
    };
    if raw.points.is_empty() || raw.paths.is_empty() {
        return outcome(CalibrationStatus::NotRun, None, None);
    }
    let mut ends = Vec::new();
    for path in &raw.paths {
        if PathKind::from_raw(path.kind) != PathKind::Runway {
            continue;
        }
        if let Some(r) = match_runway(path.runway_number, path.runway_designator, runways) {
            for i in [path.start, path.end] {
                ends.extend(raw.points.get(i as usize).map(|p| (p, r)));
            }
        }
    }
    let mut errors: Vec<(u8, Option<f64>)> = (1..=8).map(|h| (h, None)).collect();
    if !ends.is_empty() {
        for (h, error) in &mut errors {
            // Median per runway, then the worst one: a long symmetric runway must not outvote the rest.
            let medians = (0..runways.len()).filter_map(|r| {
                let [a, b] = &runways[r].ends;
                let mut d: Vec<f64> = ends
                    .iter()
                    .filter(|e| e.1 == r)
                    .map(|(p, _)| {
                        let q = apply(*h, p.bias_x, p.bias_z);
                        dist_to_segment(q, a.threshold, b.threshold)
                    })
                    .collect();
                d.sort_by(f64::total_cmp);
                (!d.is_empty()).then(|| (d[(d.len() - 1) / 2] + d[d.len() / 2]) / 2.0)
            });
            *error = medians.reduce(f64::max);
        }
        let best = errors
            .iter()
            .filter_map(|e| e.1)
            .fold(f64::INFINITY, f64::min);
        // Written so that NaN also fails.
        if !matches!(
            best.partial_cmp(&MAX_RESIDUAL_M),
            Some(std::cmp::Ordering::Less)
        ) {
            return outcome(CalibrationStatus::Failed, None, Some(best));
        }
        let limit = SEPARATION_RATIO * best.max(RESIDUAL_FLOOR_M);
        errors.retain(|e| e.1.is_some_and(|x| x < limit));
    }
    // The stand only breaks a tie: an aircraft may legitimately be parked away from any stand.
    if let (true, Some(p)) = (errors.len() > 1, parked) {
        errors.retain(|&(h, _)| {
            raw.parkings
                .iter()
                .any(|k| dist(apply(h, k.bias_x, k.bias_z), p) <= k.radius_m)
        });
    }
    match errors[..] {
        [(h, e)] => outcome(CalibrationStatus::Approved, Some(h), e),
        _ if ends.is_empty() => outcome(CalibrationStatus::Failed, None, None),
        _ => outcome(CalibrationStatus::Ambiguous, None, None),
    }
}
