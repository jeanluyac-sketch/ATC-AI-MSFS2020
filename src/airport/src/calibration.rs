//! Finds which way `BIAS_X`/`BIAS_Z` point (doc 07 §3.2).

use atc_contracts::geo::Xy;
use atc_contracts::raw::RawAirport;

use crate::geom::{dist_to_segment, xy};
use crate::graph::{PathKind, match_runway};
use crate::model::{Runway, near_reference};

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
    /// Settled by another airport instead of by this one.
    pub from_prior: bool,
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

/// `corrected` holds the runways with their headings read as magnetic, when that differs.
pub(crate) fn calibrate(
    raw: &RawAirport,
    as_true: &[Runway],
    corrected: Option<&[Runway]>,
    prior: Option<u8>,
) -> Calibration {
    let without = |status, residual_m| Calibration {
        status,
        hypothesis: None,
        residual_m,
        heading_ref: HeadingRef::Unverified,
        from_prior: false,
    };
    if raw.points.is_empty() || raw.paths.is_empty() {
        return without(CalibrationStatus::NotRun, None);
    }
    let (t, best) = candidates(raw, as_true);
    let m = corrected.map_or(vec![], |r| candidates(raw, r).0);
    let approve = |(h, residual): (u8, f64), heading_ref, from_prior| Calibration {
        status: CalibrationStatus::Approved,
        hypothesis: Some(h),
        residual_m: Some(residual),
        heading_ref,
        from_prior,
    };
    let clear = match (&t[..], &m[..]) {
        ([], []) => return without(CalibrationStatus::Failed, best),
        ([a], [b]) if a.0 != b.0 => None,
        ([a], _) => Some((*a, HeadingRef::True)),
        (_, [b]) => Some((*b, HeadingRef::Magnetic)),
        _ => None,
    };
    if let Some((fit, heading_ref)) = clear {
        return approve(fit, heading_ref, false);
    }
    let known = |fits: &[(u8, f64)]| fits.iter().copied().find(|f| Some(f.0) == prior);
    if let Some(fit) = known(&t) {
        approve(fit, HeadingRef::True, true)
    } else if let Some(fit) = known(&m) {
        approve(fit, HeadingRef::Magnetic, true)
    } else {
        without(CalibrationStatus::Ambiguous, None)
    }
}

/// Hypotheses that fit these runways, with their residuals, and the best residual of all.
fn candidates(raw: &RawAirport, runways: &[Runway]) -> (Vec<(u8, f64)>, Option<f64>) {
    let mut ends = Vec::new();
    for path in &raw.paths {
        if PathKind::from_raw(path.kind) != PathKind::Runway {
            continue;
        }
        if let Some(r) = match_runway(path.runway_number, path.runway_designator, runways) {
            for i in [path.start, path.end] {
                let point = raw.points.get(i as usize);
                // Every hypothesis keeps the distance to the reference, so any one tells.
                let usable = point.filter(|p| near_reference(xy(p.bias_x, p.bias_z)));
                ends.extend(usable.map(|p| (p, r)));
            }
        }
    }
    let residual = |h: u8| {
        // Median per runway, then the worst one: a long symmetric runway must not outvote the rest.
        let medians = (0..runways.len()).filter_map(|r| {
            let [a, b] = &runways[r].ends;
            let mut d: Vec<f64> = ends
                .iter()
                .filter(|e| e.1 == r)
                .map(|(p, _)| {
                    let q = apply(h, p.bias_x, p.bias_z);
                    dist_to_segment(q, a.threshold, b.threshold)
                })
                .collect();
            d.sort_by(f64::total_cmp);
            (!d.is_empty()).then(|| (d[(d.len() - 1) / 2] + d[d.len() / 2]) / 2.0)
        });
        medians.reduce(f64::max)
    };
    let mut fits: Vec<(u8, f64)> = (1..=8).filter_map(|h| Some((h, residual(h)?))).collect();
    let best = fits.iter().map(|f| f.1).reduce(f64::min);
    let limit = SEPARATION_RATIO * best.unwrap_or(0.0).max(RESIDUAL_FLOOR_M);
    if best.is_some_and(|b| b < MAX_RESIDUAL_M) {
        fits.retain(|f| f.1 < limit);
    } else {
        fits.clear();
    }
    (fits, best)
}
