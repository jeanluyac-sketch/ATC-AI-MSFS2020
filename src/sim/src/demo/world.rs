//! Terrain, weather, magnetic variation, runways and traffic.

use atc_airport::{Airport, Airports};
use atc_contracts::geo::{LatLon, Xy, distance_nm};
use atc_contracts::raw::RawAirport;
use atc_contracts::sim::TrafficTarget;

use super::path::{MPS, add, dot, heading, sub, unit};

/// Terrain is level this far around both airports, as a fraction of the way between them.
const LEVEL: f64 = 0.08;

#[derive(Clone, Copy, Debug)]
pub(super) struct Weather {
    /// Where the air goes, in knots.
    pub wind: Xy,
    pub qnh_hpa: f64,
    pub temp_c: f64,
}

impl Weather {
    pub fn wind_kt(&self) -> f64 {
        self.wind.x.hypot(self.wind.y)
    }

    pub fn wind_from(&self) -> f64 {
        heading(self.wind, Xy { x: 0.0, y: 0.0 })
    }
}

/// A runway end of one of the two airports the demo flies between.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct End {
    /// Index in `World::airport`.
    pub field: usize,
    pub name: String,
    pub threshold: Xy,
    pub hdg: f64,
    pub length_m: f64,
    pub elev_ft: f64,
}

impl End {
    /// (metres past the threshold, metres to the right of the axis).
    pub fn axis(&self, p: Xy) -> (f64, f64) {
        let d = sub(p, self.threshold);
        (dot(d, unit(self.hdg)), dot(d, unit(self.hdg + 90.0)))
    }

    pub fn at(&self, along_m: f64) -> Xy {
        add(self.threshold, unit(self.hdg), along_m)
    }
}

pub(super) struct World {
    pub airports: Airports,
    weather: [Weather; 2],
    /// Ends of the taxiway the other aircraft goes up and down, and its phase.
    lane: (Xy, Xy),
    phase: f64,
}

impl World {
    /// `raws[0]` and `raws[1]` are the origin and the destination.
    pub fn new(raws: &[RawAirport], seed: u64) -> Self {
        let mut airports = Airports::default();
        for raw in raws {
            airports.insert(Airport::build(raw, None), raw.pos);
        }
        let mut state = seed;
        let mut random = || {
            // SplitMix64.
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            (z ^ (z >> 31)) as f64 / u64::MAX as f64
        };
        // The two lowest bits of the seed choose the runway direction the wind favours.
        let mut weather = |from: f64, bit: u64, qnh: f64, temp_c: f64| {
            let flip = if seed & bit != 0 { 180.0 } else { 0.0 };
            let from = from + flip + 40.0 * (random() - 0.5);
            let kt = 6.0 + 6.0 * random();
            Weather {
                wind: add(Xy { x: 0.0, y: 0.0 }, unit(from), -kt),
                qnh_hpa: qnh + (8.0 * random()).round(),
                temp_c,
            }
        };
        let weather = [
            weather(270.0, 1, 1012.0, 22.0),
            weather(150.0, 2, 1006.0, 17.0),
        ];
        let node = |stand: &str| {
            let plan = airports.loaded()[0].pushback(stand);
            plan.and_then(|p| p.points.last().copied())
        };
        let nowhere = Xy { x: 0.0, y: 0.0 };
        Self {
            // The east apron of ZZAA, which no route from the main apron uses.
            lane: node("5").zip(node("6")).unwrap_or((nowhere, nowhere)),
            phase: random() * std::f64::consts::TAU,
            airports,
            weather,
        }
    }

    pub fn airport(&self, field: usize) -> &Airport {
        &self.airports.loaded()[field]
    }

    /// The closer of the two airports.
    pub fn field(&self, pos: LatLon) -> usize {
        usize::from(self.mix(pos) > 0.5)
    }

    pub fn end(&self, icao: &str, runway: &str) -> Option<End> {
        let field = (0..2).find(|&i| self.airport(i).icao == icao)?;
        let a = self.airport(field);
        let re = a.end(runway)?;
        Some(End {
            field,
            name: runway.into(),
            threshold: re.end.threshold,
            hdg: re.end.heading_true,
            length_m: re.runway.length_m,
            elev_ft: a.elev_ft,
        })
    }

    /// 0 at the origin, 1 at the destination.
    fn mix(&self, pos: LatLon) -> f64 {
        let a = distance_nm(self.airport(0).pos, pos);
        let b = distance_nm(self.airport(1).pos, pos);
        ((a / (a + b) - LEVEL) / (1.0 - 2.0 * LEVEL)).clamp(0.0, 1.0)
    }

    pub fn terrain_ft(&self, pos: LatLon) -> f64 {
        let (a, b) = (self.airport(0).elev_ft, self.airport(1).elev_ft);
        a + (b - a) * self.mix(pos)
    }

    pub fn weather(&self, pos: LatLon) -> Weather {
        let [a, b] = &self.weather;
        let k = self.mix(pos);
        let mid = |a: f64, b: f64| a + (b - a) * k;
        Weather {
            wind: add(a.wind, sub(b.wind, a.wind), k),
            qnh_hpa: mid(a.qnh_hpa, b.qnh_hpa),
            temp_c: mid(a.temp_c, b.temp_c),
        }
    }

    /// The airport whose magnetic variation applies.
    fn nearest(&self, pos: LatLon) -> &Airport {
        let near = self
            .airports
            .loaded()
            .iter()
            .min_by(|a, b| distance_nm(a.pos, pos).total_cmp(&distance_nm(b.pos, pos)));
        near.unwrap_or(self.airport(0))
    }

    pub fn to_mag(&self, pos: LatLon, hdg_true: f64) -> f64 {
        self.nearest(pos).to_mag(hdg_true)
    }

    pub fn to_true(&self, pos: LatLon, hdg_mag: f64) -> f64 {
        self.nearest(pos).to_true(hdg_mag)
    }

    /// The other aircraft: up and down its lane, slowing to a stop at both ends.
    pub fn taxiing(&self, t: f64) -> TrafficTarget {
        let (a, b) = self.lane;
        let lane = sub(b, a);
        let half = lane.x.hypot(lane.y) / 2.0;
        // 10 kt in the middle of the lane.
        let rate = 10.0 * MPS / half.max(1.0);
        let (sin, cos) = (self.phase + rate * t).sin_cos();
        let (from, to) = if sin >= 0.0 { (a, b) } else { (b, a) };
        TrafficTarget {
            id: 1,
            pos: self
                .airport(0)
                .frame
                .to_latlon(add(a, lane, 0.5 - 0.5 * cos)),
            alt_ft: self.airport(0).elev_ft,
            hdg_true: heading(from, to),
            gs_kt: 10.0 * sin.abs(),
            on_ground: true,
            kind: "C172".into(),
        }
    }

    /// An aircraft standing in the middle of the runway.
    pub fn parked_on(&self, icao: &str, runway: &str) -> Option<TrafficTarget> {
        let a = self.airports.get(icao)?;
        let r = a.runways.iter().find(|r| r.is(runway))?;
        Some(TrafficTarget {
            id: 2,
            pos: a.frame.to_latlon(r.center),
            alt_ft: a.elev_ft,
            hdg_true: r.heading_true,
            gs_kt: 0.0,
            on_ground: true,
            kind: "C172".into(),
        })
    }
}
