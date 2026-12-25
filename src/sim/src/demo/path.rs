//! Ground path: a polyline and how fast it may be followed.

use atc_contracts::geo::{Xy, diff180, norm360};

/// Metres per second in a knot.
pub(super) const MPS: f64 = 1852.0 / 3600.0;
const TAXI_KT: f64 = 15.0;
const PUSH_KT: f64 = 3.0;
const ROLLOUT_KT: f64 = 40.0;
/// Half the distance over which the nose follows a corner.
const CORNER_M: f64 = 8.0;
/// Nose this far from the line when stopped at a holding point.
pub(super) const SHORT_OF_HOLD_M: f64 = 5.0;

pub(super) fn add(p: Xy, v: Xy, k: f64) -> Xy {
    Xy {
        x: p.x + v.x * k,
        y: p.y + v.y * k,
    }
}

pub(super) fn sub(a: Xy, b: Xy) -> Xy {
    add(a, b, -1.0)
}

pub(super) fn dot(a: Xy, b: Xy) -> f64 {
    a.x * b.x + a.y * b.y
}

pub(super) fn dist(a: Xy, b: Xy) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

pub(super) fn unit(hdg: f64) -> Xy {
    let (x, y) = hdg.to_radians().sin_cos();
    Xy { x, y }
}

pub(super) fn heading(from: Xy, to: Xy) -> f64 {
    norm360((to.x - from.x).atan2(to.y - from.y).to_degrees())
}

/// Fraction of `ab` closest to `p`.
fn closest(p: Xy, a: Xy, b: Xy) -> f64 {
    let v = sub(b, a);
    (dot(sub(p, a), v) / dot(v, v)).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Taxi,
    LineUp,
    /// Backwards, ending with the nose on this true heading.
    Push(f64),
    /// From the touchdown to clear of the runway.
    Exit,
}

#[derive(Clone, Debug)]
pub(super) struct Path {
    pub kind: Kind,
    pts: Vec<Xy>,
    /// Distance from the start to each point.
    cum: Vec<f64>,
    pub s: f64,
    /// Where to stop; may be short of the last point.
    pub stop: f64,
}

impl Path {
    /// `None` when there is nowhere to go.
    pub fn new(kind: Kind, points: impl IntoIterator<Item = Xy>) -> Option<Self> {
        let mut pts: Vec<Xy> = vec![];
        let mut cum = vec![];
        let mut len = 0.0;
        for p in points {
            if let Some(&q) = pts.last() {
                // Closer points would only add noise to the headings.
                if dist(p, q) < 0.5 {
                    continue;
                }
                len += dist(p, q);
            }
            pts.push(p);
            cum.push(len);
        }
        (pts.len() > 1).then_some(Self {
            kind,
            pts,
            cum,
            s: 0.0,
            stop: len,
        })
    }

    /// Joins `route` from `from`, without going back to what is already behind.
    pub fn join(from: Xy, route: &[Xy]) -> Option<Self> {
        let near = route
            .windows(2)
            .enumerate()
            .filter(|(_, w)| dist(w[0], w[1]) > 0.0)
            .map(|(i, w)| {
                let q = add(w[0], sub(w[1], w[0]), closest(from, w[0], w[1]));
                (i, q, dist(from, q))
            })
            // The first of equals, for a route that passes twice at the same place.
            .fold(None, |best: Option<(usize, Xy, f64)>, c| match best {
                Some(b) if b.2 <= c.2 + 1.0 => Some(b),
                _ => Some(c),
            });
        let (next, via) = match near {
            Some((i, q, d)) => (i + 1, (d > 30.0).then_some(q)),
            None => (0, None),
        };
        let rest = route[next..].iter().copied();
        Self::new(Kind::Taxi, [from].into_iter().chain(via).chain(rest))
    }

    pub fn at(&self, s: f64) -> Xy {
        let i = self.cum[1..self.cum.len() - 1]
            .iter()
            .take_while(|&&c| c < s)
            .count();
        let len = self.cum[i + 1] - self.cum[i];
        let k = ((s - self.cum[i]) / len).clamp(0.0, 1.0);
        add(self.pts[i], sub(self.pts[i + 1], self.pts[i]), k)
    }

    pub fn last(&self) -> Xy {
        self.pts[self.pts.len() - 1]
    }

    pub fn last_heading(&self) -> f64 {
        heading(self.pts[self.pts.len() - 2], self.last())
    }

    /// What is still ahead, including a last stretch it would not cover.
    pub fn rest(&self) -> Vec<Xy> {
        let ahead = self.pts.iter().zip(&self.cum).filter(|(_, c)| **c > self.s);
        ahead.map(|(p, _)| *p).collect()
    }

    /// Of the nose, rounding the corners.
    pub fn heading(&self) -> f64 {
        match self.kind {
            Kind::Push(facing) if self.stop - self.s < 30.0 => facing,
            Kind::Push(_) => norm360(self.course() + 180.0),
            _ => self.course(),
        }
    }

    fn course(&self) -> f64 {
        heading(self.at(self.s - CORNER_M), self.at(self.s + CORNER_M))
    }

    /// Planned deceleration, m/s².
    fn braking(&self) -> f64 {
        if self.kind == Kind::Exit { 1.5 } else { 0.5 }
    }

    /// Highest speed now that still allows every corner and the stop ahead.
    pub fn limit_kt(&self) -> f64 {
        let cruise = match self.kind {
            Kind::Push(_) => PUSH_KT,
            Kind::Exit if self.s < self.cum[1] => ROLLOUT_KT,
            _ => TAXI_KT,
        };
        let mut limit = self.reach(0.0, self.stop).min(cruise);
        for i in 1..self.pts.len() - 1 {
            if self.s < self.cum[i] + CORNER_M {
                let (a, b) = (self.pts[i - 1], self.pts[i + 1]);
                let turn = diff180(heading(a, self.pts[i]), heading(self.pts[i], b)).abs();
                let corner = (TAXI_KT - turn / 9.0).max(4.0);
                limit = limit.min(self.reach(corner, self.cum[i] - CORNER_M));
            }
        }
        limit
    }

    /// Speed here to have `kt` at `s`.
    fn reach(&self, kt: f64, s: f64) -> f64 {
        let v = kt * MPS;
        (v * v + 2.0 * self.braking() * (s - self.s).max(0.0)).sqrt() / MPS
    }
}
