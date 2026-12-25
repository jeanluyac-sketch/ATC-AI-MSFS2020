//! Airport map as SVG path commands, in window pixels.

use std::fmt::Write;

use atc_contracts::geo::Xy;
use atc_contracts::ui::{MapModel, MapOverlay};

type P = (f64, f64);

pub struct Label {
    pub at: P,
    pub text: String,
}

#[derive(Default)]
pub struct Drawing {
    pub runways: String,
    pub taxiways: String,
    pub holds: String,
    pub route: String,
    pub stop: String,
    pub runway_names: Vec<Label>,
    pub taxiway_names: Vec<Label>,
    pub stand_names: Vec<Label>,
}

/// Where the map is and how large; equal views draw the same static map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    size: P,
    centre: P,
    px_per_m: f64,
}

impl View {
    /// Frames the route, or the whole airport without one; follows the aircraft when zoomed in.
    pub fn new(map: &MapModel, overlay: &MapOverlay, size: P, zoom: f64) -> Self {
        // Steps, so that a moving aircraft does not redraw the whole map every time.
        const STEP_M: f64 = 100.0;
        let airport = bounds(
            map.runways
                .iter()
                .flat_map(|r| [r.a, r.b])
                .chain(map.taxiways.iter().flat_map(|e| [e.a, e.b])),
        );
        let near = |p: &Xy| {
            airport.is_none_or(|(lo, hi)| {
                (lo.0 - 1000.0..=hi.0 + 1000.0).contains(&p.x)
                    && (lo.1 - 1000.0..=hi.1 + 1000.0).contains(&p.y)
            })
        };
        let aircraft = overlay.aircraft.map(|(p, _)| p).filter(near);
        let framed = if overlay.route.is_empty() {
            airport
        } else {
            bounds(overlay.route.iter().copied().chain(aircraft))
        };
        let (lo, hi) = framed.unwrap_or(((-500.0, -500.0), (500.0, 500.0)));
        let down = |v: f64| (v / STEP_M).floor() * STEP_M;
        let up = |v: f64| (v / STEP_M).ceil() * STEP_M;
        let (lo, hi) = ((down(lo.0), down(lo.1)), (up(hi.0), up(hi.1)));
        let fit = |span: f64, px: f64| (px * 0.8).max(1.0) / span.max(300.0);
        let px_per_m = fit(hi.0 - lo.0, size.0).min(fit(hi.1 - lo.1, size.1)) * zoom;
        let mut centre = ((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0);
        if let Some(p) = aircraft.filter(|_| zoom > 1.0) {
            let cell = size.0.min(size.1).max(1.0) / px_per_m / 4.0;
            centre = ((p.x / cell).round() * cell, (p.y / cell).round() * cell);
        }
        Self {
            size,
            centre,
            px_per_m,
        }
    }

    pub fn shows(&self, p: Xy) -> bool {
        let (x, y) = self.px(p);
        (0.0..=self.size.0).contains(&x) && (0.0..=self.size.1).contains(&y)
    }

    pub fn px(&self, p: Xy) -> P {
        (
            self.size.0 / 2.0 + (p.x - self.centre.0) * self.px_per_m,
            self.size.1 / 2.0 - (p.y - self.centre.1) * self.px_per_m,
        )
    }

    /// Part of the segment at least `inset` pixels inside the map.
    fn clip(&self, a: P, b: P, inset: f64) -> Option<(P, P)> {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        for (d, start, end) in [(dx, a.0, self.size.0), (dy, a.1, self.size.1)] {
            let (lo, hi) = (inset - start, end - inset - start);
            if d == 0.0 {
                if lo > 0.0 || hi < 0.0 {
                    return None;
                }
            } else {
                t0 = t0.max((lo / d).min(hi / d));
                t1 = t1.min((lo / d).max(hi / d));
            }
        }
        let at = |t: f64| (a.0 + t * dx, a.1 + t * dy);
        (t0 <= t1).then(|| (at(t0), at(t1)))
    }
}

pub fn draw(map: &MapModel, overlay: &MapOverlay, view: &View) -> Drawing {
    let mut d = Drawing::default();
    // Clipped a little outside the map, to keep the coordinates small at high zoom.
    let line = |out: &mut String, a: P, b: P| {
        if let Some((a, b)) = view.clip(a, b, -20.0) {
            let _ = write!(out, "M {:.1} {:.1} L {:.1} {:.1} ", a.0, a.1, b.0, b.1);
        }
    };
    let mut longest: Vec<(&str, f64, P)> = vec![];
    for e in &map.taxiways {
        let (a, b) = (view.px(e.a), view.px(e.b));
        line(&mut d.taxiways, a, b);
        if let (Some(name), Some((a, b))) = (&e.name, view.clip(a, b, 14.0)) {
            let len = (b.0 - a.0).hypot(b.1 - a.1);
            let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            match longest.iter_mut().find(|l| l.0 == name) {
                Some(l) if l.1 >= len => {}
                Some(l) => (l.1, l.2) = (len, mid),
                None => longest.push((name, len, mid)),
            }
        }
    }
    let stop = overlay.hold.map(|h| view.px(h));
    d.taxiway_names = longest
        .into_iter()
        .map(|(name, _, mut at)| {
            // Beside the holding bar, not over it.
            if stop.is_some_and(|s| (s.0 - at.0).hypot(s.1 - at.1) < 30.0) {
                at.0 += if at.0 > view.size.0 / 2.0 {
                    -30.0
                } else {
                    30.0
                };
            }
            Label {
                at,
                text: name.into(),
            }
        })
        .collect();
    for r in &map.runways {
        let (a, b) = (view.px(r.a), view.px(r.b));
        let Some((a, b)) = view.clip(a, b, -100.0) else {
            continue;
        };
        let len = (b.0 - a.0).hypot(b.1 - a.1).max(1e-6);
        let (ux, uy) = ((b.0 - a.0) / len, (b.1 - a.1) / len);
        let half = (r.width_m * view.px_per_m).max(6.0) / 2.0;
        let (nx, ny) = (-uy * half, ux * half);
        let _ = write!(
            d.runways,
            "M {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} Z ",
            a.0 + nx,
            a.1 + ny,
            b.0 + nx,
            b.1 + ny,
            b.0 - nx,
            b.1 - ny,
            a.0 - nx,
            a.1 - ny
        );
        let out = 18.0;
        let a = (a.0 - ux * out, a.1 - uy * out);
        let b = (b.0 + ux * out, b.1 + uy * out);
        if let Some((a, b)) = view.clip(a, b, 16.0) {
            for (at, name) in [(a, &r.name_a), (b, &r.name_b)] {
                d.runway_names.push(Label {
                    at,
                    text: name.clone(),
                });
            }
        }
    }
    if view.px_per_m > 0.35 {
        for s in &map.stands {
            let at = view.px(s.pos);
            if view.clip(at, at, 8.0).is_some() {
                d.stand_names.push(Label {
                    at,
                    text: s.name.clone(),
                });
            }
        }
    }
    for w in overlay.route.windows(2) {
        line(&mut d.route, view.px(w[0]), view.px(w[1]));
    }
    let bar = |out: &mut String, p: Xy, half: f64| {
        let nearest = map
            .taxiways
            .iter()
            .min_by(|a, b| off_segment(p, a.a, a.b).total_cmp(&off_segment(p, b.a, b.b)));
        let (dx, dy) = nearest.map_or((1.0, 0.0), |e| (e.b.x - e.a.x, e.b.y - e.a.y));
        let len = dx.hypot(dy).max(1e-6);
        // Perpendicular to the taxiway; the vertical axis of the window points down.
        let (nx, ny) = (dy / len * half, dx / len * half);
        let c = view.px(p);
        line(out, (c.0 - nx, c.1 - ny), (c.0 + nx, c.1 + ny));
    };
    for h in &map.holds {
        bar(&mut d.holds, *h, 7.0);
    }
    if let Some(h) = overlay.hold {
        bar(&mut d.stop, h, 13.0);
    }
    d
}

/// Triangle turned to `hdg_true`, inside a square of side `size`.
pub fn arrow(size: f64, hdg_true: f64) -> String {
    let (sin, cos) = hdg_true.to_radians().sin_cos();
    let mut out = String::new();
    for (i, (x, y)) in [(0.0, -0.46), (0.32, 0.36), (0.0, 0.2), (-0.32, 0.36)]
        .into_iter()
        .enumerate()
    {
        let _ = write!(
            out,
            "{} {:.1} {:.1} ",
            if i == 0 { 'M' } else { 'L' },
            size * (0.5 + x * cos - y * sin),
            size * (0.5 + x * sin + y * cos)
        );
    }
    out.push('Z');
    out
}

fn bounds(points: impl Iterator<Item = Xy>) -> Option<(P, P)> {
    points.fold(None, |acc: Option<(P, P)>, p| {
        let (lo, hi) = acc.unwrap_or(((p.x, p.y), (p.x, p.y)));
        Some((
            (lo.0.min(p.x), lo.1.min(p.y)),
            (hi.0.max(p.x), hi.1.max(p.y)),
        ))
    })
}

fn off_segment(p: Xy, a: Xy, b: Xy) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_frames_the_route_with_north_up() {
        let map = MapModel {
            icao: "ZZAA".into(),
            runways: vec![],
            taxiways: vec![],
            stands: vec![],
            holds: vec![],
            frame_ref: atc_contracts::geo::LatLon { lat: 0.0, lon: 0.0 },
        };
        let overlay = MapOverlay {
            route: vec![
                Xy { x: 0.0, y: 0.0 },
                Xy {
                    x: 1000.0,
                    y: 500.0,
                },
            ],
            ..MapOverlay::default()
        };
        let view = View::new(&map, &overlay, (500.0, 400.0), 1.0);
        let (a, b) = (view.px(overlay.route[0]), view.px(overlay.route[1]));
        assert_eq!(a, (50.0, 300.0));
        assert_eq!(b, (450.0, 100.0));
        assert_eq!(
            view.clip((-100.0, 200.0), (600.0, 200.0), 10.0),
            Some(((10.0, 200.0), (490.0, 200.0)))
        );
        assert_eq!(view.clip((-100.0, 0.0), (-50.0, 400.0), 0.0), None);
    }
}
