//! Geographic helpers and the local airport plane.

use serde::{Deserialize, Serialize};

const EARTH_RADIUS_NM: f64 = 6_371_008.8 / 1852.0;
const WGS84_A: f64 = 6_378_137.0;
const WGS84_E2: f64 = 6.694_379_990_14e-3;

/// Degrees, north and east positive.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LatLon {
    pub lat: f64,
    pub lon: f64,
}

/// Metres in a `LocalFrame`: x = east, y = north.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Xy {
    pub x: f64,
    pub y: f64,
}

/// Flat plane around a reference point; negligible error up to about 10 km (doc 07 §3.2.1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocalFrame {
    origin: LatLon,
    m_per_deg_lat: f64,
    m_per_deg_lon: f64,
}

impl LocalFrame {
    pub fn new(origin: LatLon) -> Self {
        let (sin, cos) = origin.lat.to_radians().sin_cos();
        let w2 = 1.0 - WGS84_E2 * sin * sin;
        let prime_vertical = WGS84_A / w2.sqrt();
        let meridional = prime_vertical * (1.0 - WGS84_E2) / w2;
        Self {
            origin,
            m_per_deg_lat: meridional.to_radians(),
            m_per_deg_lon: (prime_vertical * cos).to_radians(),
        }
    }

    pub fn to_local(&self, p: LatLon) -> Xy {
        Xy {
            x: diff180(self.origin.lon, p.lon) * self.m_per_deg_lon,
            y: (p.lat - self.origin.lat) * self.m_per_deg_lat,
        }
    }

    pub fn to_latlon(&self, p: Xy) -> LatLon {
        LatLon {
            lat: self.origin.lat + p.y / self.m_per_deg_lat,
            lon: diff180(0.0, self.origin.lon + p.x / self.m_per_deg_lon),
        }
    }
}

/// Great-circle distance.
pub fn distance_nm(a: LatLon, b: LatLon) -> f64 {
    let (la, lb) = (a.lat.to_radians(), b.lat.to_radians());
    let dlon = (b.lon - a.lon).to_radians();
    let h = ((lb - la) / 2.0).sin().powi(2) + la.cos() * lb.cos() * (dlon / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_NM * h.min(1.0).sqrt().asin()
}

/// Initial great-circle bearing, [0, 360).
pub fn bearing_true(a: LatLon, b: LatLon) -> f64 {
    let (la, lb) = (a.lat.to_radians(), b.lat.to_radians());
    let dlon = (b.lon - a.lon).to_radians();
    let y = dlon.sin() * lb.cos();
    let x = la.cos() * lb.sin() - la.sin() * lb.cos() * dlon.cos();
    norm360(y.atan2(x).to_degrees())
}

/// Point at `nm` from `a` along the great circle that leaves on `bearing_true`.
pub fn offset(a: LatLon, bearing_true: f64, nm: f64) -> LatLon {
    let (lat, brg, d) = (
        a.lat.to_radians(),
        bearing_true.to_radians(),
        nm / EARTH_RADIUS_NM,
    );
    let sin_lat2 = (lat.sin() * d.cos() + lat.cos() * d.sin() * brg.cos()).clamp(-1.0, 1.0);
    let dlon = (brg.sin() * d.sin() * lat.cos()).atan2(d.cos() - lat.sin() * sin_lat2);
    LatLon {
        lat: sin_lat2.asin().to_degrees(),
        lon: diff180(0.0, a.lon + dlon.to_degrees()),
    }
}

/// Wraps to [0, 360).
pub fn norm360(d: f64) -> f64 {
    let r = d.rem_euclid(360.0);
    // rem_euclid rounds up to 360.0 for tiny negative inputs.
    if r >= 360.0 { 0.0 } else { r }
}

/// Signed shortest turn, (-180, 180]; right is positive.
pub fn diff180(from: f64, to: f64) -> f64 {
    let d = norm360(to - from);
    if d > 180.0 { d - 360.0 } else { d }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() < tol, "{a} != {b}");
    }

    #[test]
    fn local_frame_round_trip() {
        for origin in [
            LatLon {
                lat: -30.0,
                lon: -20.0,
            },
            LatLon {
                lat: 10.0,
                lon: 179.99,
            },
        ] {
            let f = LocalFrame::new(origin);
            for p in [
                Xy { x: 0.0, y: 0.0 },
                Xy {
                    x: 4000.0,
                    y: -2500.0,
                },
            ] {
                let ll = f.to_latlon(p);
                assert!((-180.0..=180.0).contains(&ll.lon));
                let q = f.to_local(ll);
                close(q.x, p.x, 1e-3);
                close(q.y, p.y, 1e-3);
            }
        }
        // One degree of longitude at the equator on WGS84.
        let eq = LocalFrame::new(LatLon { lat: 0.0, lon: 0.0 });
        close(
            eq.to_local(LatLon { lat: 0.0, lon: 1.0 }).x,
            111_319.49,
            0.01,
        );
        close(
            eq.to_local(LatLon { lat: 1.0, lon: 0.0 }).y,
            110_574.28,
            0.01,
        );
    }

    #[test]
    fn angles_at_the_limits() {
        assert_eq!(norm360(360.0), 0.0);
        assert_eq!(norm360(-1e-20), 0.0);
        assert_eq!(norm360(-90.0), 270.0);
        assert_eq!(diff180(0.0, 180.0), 180.0);
        assert_eq!(diff180(180.0, 0.0), 180.0);
        assert_eq!(diff180(0.0, 181.0), -179.0);
        assert_eq!(diff180(350.0, 10.0), 20.0);
        assert_eq!(diff180(10.0, 350.0), -20.0);
        assert_eq!(diff180(90.0, 90.0), 0.0);
    }

    #[test]
    fn great_circle() {
        let a = LatLon {
            lat: -30.0,
            lon: 179.5,
        };
        for brg in [0.0, 77.0, 180.0, 300.0] {
            let b = offset(a, brg, 110.0);
            close(distance_nm(a, b), 110.0, 1e-6);
            close(diff180(brg, bearing_true(a, b)), 0.0, 1e-6);
        }
        close(
            distance_nm(LatLon { lat: 0.0, lon: 0.0 }, LatLon { lat: 1.0, lon: 0.0 }),
            60.04,
            0.01,
        );
    }
}
