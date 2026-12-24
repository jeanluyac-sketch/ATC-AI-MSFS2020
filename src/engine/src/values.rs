//! Critical values: simulator data and application rules only (doc 05 §7).

use atc_airport::{Airport, RunwayMemory};
use atc_contracts::atc::{Altimeter, Lang, Wind};
use atc_contracts::geo::{LatLon, bearing_true, diff180, distance_nm, norm360};
use atc_contracts::raw::{ProcKind, RawProcedure};

use crate::World;
use crate::state::Engine;

/// How long a sentence takes on the air.
pub fn speech_s(spoken: &str) -> f64 {
    0.5 + spoken.chars().count() as f64 / 15.0
}

pub(crate) fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

pub(crate) fn round_to(v: f64, step: f64) -> i32 {
    ((v / step).round() * step) as i32
}

impl Engine {
    /// Uses the variation read from the aircraft: the sign of MAGVAR in the data is unconfirmed.
    pub(crate) fn to_mag(&self, w: &World, heading_true: f64) -> f64 {
        if w.ac.hdg_mag.is_finite() {
            return norm360(heading_true - diff180(w.ac.hdg_mag, w.ac.hdg_true));
        }
        self.near(w)
            .map_or(heading_true, |a| a.to_mag(heading_true))
    }

    /// Rounded to 5 degrees, 1 to 360.
    pub(crate) fn spoken_heading(&self, w: &World, heading_true: f64) -> u16 {
        match round_to(self.to_mag(w, heading_true), 5.0) {
            0 => 360,
            h => h as u16,
        }
    }

    /// The weather at the aircraft stands for the airport only close to it (doc 05 §12.2, §12.3).
    pub(crate) fn weather_valid(&self, w: &World, a: &Airport) -> bool {
        let d = distance_nm(a.pos, w.ac.pos);
        if w.ac.on_ground || (d <= 5.0 && w.ac.alt_agl_ft < 3000.0) {
            return d <= 5.0;
        }
        d <= 30.0 && w.ac.alt_msl_ft < 10_000.0
    }

    /// The assigned runway, else the one the wind favours now.
    pub(crate) fn runway_in_use(&self, w: &World, a: &Airport) -> Option<String> {
        let mut memory = self
            .st
            .runways
            .get(&a.icao)
            .cloned()
            .unwrap_or(RunwayMemory::default());
        let env = self.weather_valid(w, a).then_some(&w.ac.env);
        Some(a.runway_in_use(env, &mut memory, self.time(w))?.end)
    }

    pub(crate) fn wind(&self, w: &World) -> Option<Wind> {
        let (kt, dir) = w.ac.env.wind_kt.zip(w.ac.env.wind_dir_true)?;
        self.wind_of(w, kt, dir)
    }

    pub(crate) fn wind_of(&self, w: &World, kt: f64, dir_true: f64) -> Option<Wind> {
        if !(kt.is_finite() && dir_true.is_finite()) {
            return None;
        }
        let kt = kt.round().max(0.0) as u16;
        let dir = match round_to(self.to_mag(w, dir_true), 10.0) {
            0 => 360,
            d => d as u16,
        };
        Some(Wind {
            dir_mag: if kt == 0 { 360 } else { dir },
            kt,
        })
    }

    pub(crate) fn altimeter(&self, w: &World) -> Option<Altimeter> {
        let hpa = w.ac.env.qnh_hpa.filter(|q| (850.0..1100.0).contains(q))?;
        Some(Altimeter {
            hpa: hpa.floor() as u16,
            // The small term keeps 29.92 from becoming 29.91 through rounding of the input.
            inhg_x100: (hpa * 2.952_998_3 + 1e-6).floor() as u16,
        })
    }

    pub(crate) fn initial_altitude(&self, w: &World, a: &Airport) -> i32 {
        let rule = round_to(a.elev_ft + self.cfg.params.initial_climb_ft, 1000.0);
        w.plan.cruise_ft.map_or(rule, |c| c.min(rule))
    }

    /// Same flight, same code; never 7xxx nor the usual conspicuity codes.
    pub(crate) fn squawk(&self, w: &World) -> u16 {
        let text = format!(
            "{}|{:?}|{:?}|{}",
            self.callsign.written, w.plan.origin, w.plan.destination, self.cfg.seed
        );
        let mut h = fnv1a(&text);
        loop {
            let d = |shift: u32, n: u64| ((h >> shift) % n) as u16;
            let code = 1000 * (1 + d(40, 6)) + 100 * d(30, 8) + 10 * d(20, 8) + d(10, 8);
            if !code.is_multiple_of(100) {
                return code;
            }
            h = fnv1a(&h.to_string());
        }
    }

    /// Data for `end`, by the priority of doc 05 §7.2.
    pub(crate) fn approach_for<'a>(&self, a: &'a Airport, end: &str) -> Option<&'a RawProcedure> {
        let rank = |p: &RawProcedure| match p.approach_type {
            Some(4) => 0,         // ILS
            Some(10 | 1) => 1,    // RNAV, GPS
            Some(5..=7) => 2, // localizer kinds
            Some(2 | 8) => 3,     // VOR
            Some(3 | 9) => 4,     // NDB
            _ => 5,
        };
        self.procedures(a, ProcKind::Approach, end)
            .min_by_key(|p| rank(p))
    }

    /// Only when it leads to the first fix of the plan.
    pub(crate) fn sid_for(&self, w: &World, a: &Airport, end: &str) -> Option<String> {
        let first = self.fixes(w).next()?.0;
        self.procedures(a, ProcKind::Sid, end)
            .find(|p| p.last_fix.as_deref() == Some(first))
            .map(|p| p.name.clone())
    }

    fn procedures<'a>(
        &self,
        a: &'a Airport,
        kind: ProcKind,
        end: &str,
    ) -> impl Iterator<Item = &'a RawProcedure> {
        let id = a.end(end).map(|e| (e.end.number, e.end.designator));
        a.procedures
            .iter()
            .filter(move |p| p.kind == kind && id.is_some_and(|id| p.runways.contains(&id)))
    }

    /// Airport name when it is loaded, else the code in the plan.
    pub(crate) fn destination_name(&self, w: &World) -> Option<String> {
        let d = w.plan.destination.as_ref()?;
        let name = w.airports.get(d).map(|a| a.name.trim());
        Some(name.filter(|n| !n.is_empty()).unwrap_or(d).to_string())
    }

    /// Fixes of the plan between origin and destination.
    pub(crate) fn fixes<'a>(
        &self,
        w: &World<'a>,
    ) -> impl Iterator<Item = (&'a str, Option<LatLon>)> + use<'a> {
        let plan = w.plan;
        plan.waypoints
            .iter()
            .filter(|p| {
                let id = Some(&p.id);
                !p.id.is_empty() && id != plan.origin.as_ref() && id != plan.destination.as_ref()
            })
            .map(|p| (p.id.as_str(), p.pos))
    }

    /// First fix still ahead: closer to the destination than the aircraft is.
    pub(crate) fn next_fix<'a>(&self, w: &World<'a>) -> Option<(&'a str, LatLon)> {
        let dest = self.arr(w)?.pos;
        let left = distance_nm(w.ac.pos, dest);
        self.fixes(w)
            .filter_map(|(id, pos)| Some((id, pos?)))
            .find(|(_, p)| distance_nm(*p, dest) < left && distance_nm(*p, w.ac.pos) > 2.0)
    }

    /// Procedure altitude at the final fix, else 3,000 ft above the airport.
    pub(crate) fn approach_altitude(&self, w: &World, a: &Airport) -> i32 {
        self.landing_runway(w, a)
            .and_then(|r| self.approach_for(a, &r)?.faf_alt_ft)
            .map_or_else(|| over(a, 3000.0), |ft| round_to(ft, 100.0))
    }

    /// "12 miles northeast of Aurora".
    pub(crate) fn position_text(&self, w: &World) -> String {
        let a = self
            .arr(w)
            .filter(|_| self.arriving(w))
            .or_else(|| self.near(w));
        let Some(a) = a else {
            return String::new();
        };
        let nm = distance_nm(a.pos, w.ac.pos).round() as u32;
        let dir = compass(
            self.to_mag(w, bearing_true(a.pos, w.ac.pos)),
            self.cfg.profile.lang(),
        );
        match (self.cfg.profile.lang(), nm) {
            (Lang::En, 0) => format!("over {}", a.name),
            (Lang::Pt, 0) => format!("sobre {}", a.name),
            (Lang::En, 1) => format!("1 mile {dir} of {}", a.name),
            (Lang::Pt, 1) => format!("1 milha a {dir} de {}", a.name),
            (Lang::En, _) => format!("{nm} miles {dir} of {}", a.name),
            (Lang::Pt, _) => format!("{nm} milhas a {dir} de {}", a.name),
        }
    }
}

/// `agl` feet over the airport, to the next hundred.
pub(crate) fn over(a: &Airport, agl: f64) -> i32 {
    ((a.elev_ft + agl) / 100.0).ceil() as i32 * 100
}

fn compass(mag: f64, lang: Lang) -> &'static str {
    const EN: [&str; 8] = [
        "north",
        "northeast",
        "east",
        "southeast",
        "south",
        "southwest",
        "west",
        "northwest",
    ];
    const PT: [&str; 8] = [
        "norte", "nordeste", "leste", "sudeste", "sul", "sudoeste", "oeste", "noroeste",
    ];
    let i = (norm360(mag + 22.5) / 45.0) as usize % 8;
    match lang {
        Lang::En => EN[i],
        Lang::Pt => PT[i],
    }
}
