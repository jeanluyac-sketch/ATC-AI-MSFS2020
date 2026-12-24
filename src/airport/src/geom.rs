//! Plane geometry on `Xy`.

use atc_contracts::geo::{Xy, norm360};

pub fn xy(x: f64, y: f64) -> Xy {
    Xy { x, y }
}

/// `p + k * v`.
pub fn along(p: Xy, v: Xy, k: f64) -> Xy {
    xy(p.x + v.x * k, p.y + v.y * k)
}

pub fn sub(a: Xy, b: Xy) -> Xy {
    xy(a.x - b.x, a.y - b.y)
}

pub fn dot(a: Xy, b: Xy) -> f64 {
    a.x * b.x + a.y * b.y
}

pub fn dist(a: Xy, b: Xy) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Unit vector of a true heading.
pub fn unit(heading: f64) -> Xy {
    let (s, c) = heading.to_radians().sin_cos();
    xy(s, c)
}

/// To the right of `v`.
pub fn right(v: Xy) -> Xy {
    xy(v.y, -v.x)
}

pub fn heading(from: Xy, to: Xy) -> f64 {
    norm360((to.x - from.x).atan2(to.y - from.y).to_degrees())
}

/// Closest point of segment `ab` to `p` and its fraction from `a`.
pub fn closest(p: Xy, a: Xy, b: Xy) -> (Xy, f64) {
    let v = sub(b, a);
    let len2 = dot(v, v);
    let t = if len2 > 0.0 {
        (dot(sub(p, a), v) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (along(a, v, t), t)
}

pub fn dist_to_segment(p: Xy, a: Xy, b: Xy) -> f64 {
    dist(p, closest(p, a, b).0)
}
