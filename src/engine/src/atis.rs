//! ATIS from the weather at the aircraft (doc 05 §12).

use atc_airport::{Airport, Resolution};
use atc_contracts::atc::{Action, AtisInfo, Role, Station};

use crate::World;
use crate::state::{AtisState, Engine, Output};

const AVERAGE_S: f64 = 120.0;
const SAMPLE_S: f64 = 5.0;
const CALM_KT: u16 = 1;

impl Engine {
    pub(crate) fn watch_weather(&mut self, w: &World, out: &mut Vec<Output>) {
        let now = self.clock;
        self.st.qnh = self.altimeter(w);
        if let Some((kt, dir)) = w.ac.env.wind_kt.zip(w.ac.env.wind_dir_true)
            && kt.is_finite()
            && dir.is_finite()
        {
            let due = self.st.winds.last().is_none_or(|s| now - s.0 >= SAMPLE_S);
            if due {
                let (sin, cos) = dir.to_radians().sin_cos();
                self.st.winds.push((now, kt * sin, kt * cos));
                self.st.winds.retain(|s| now - s.0 <= AVERAGE_S);
            }
        }
        for a in w.airports.loaded() {
            if a.runways.is_empty() || !self.weather_valid(w, a) {
                continue;
            }
            let mut memory = self.st.runways.remove(&a.icao).unwrap_or_default();
            if !w.ac.on_ground && !self.st.arrival_told {
                // Nobody was told a runway yet, so there is nothing to hold on to.
                memory = Default::default();
            }
            a.runway_in_use(Some(&w.ac.env), &mut memory, now);
            self.st.runways.insert(a.icao.clone(), memory);
            let station = a
                .stations
                .iter()
                .find(|s| matches!(s.role, Role::Atis | Role::Awos));
            if let Some(s) = station {
                self.update_atis(w, a);
                self.broadcast(w, a, s, out);
            }
        }
    }

    fn update_atis(&mut self, w: &World, a: &Airport) {
        let n = self.st.winds.len().max(1) as f64;
        let sum = self
            .st
            .winds
            .iter()
            .fold((0.0, 0.0), |s, v| (s.0 + v.1, s.1 + v.2));
        let (x, y) = (sum.0 / n, sum.1 / n);
        let wind = (!self.st.winds.is_empty())
            .then(|| self.wind_of(w, f64::hypot(x, y), x.atan2(y).to_degrees()))
            .flatten();
        let env = &w.ac.env;
        let info = AtisInfo {
            airport: a.name.clone(),
            letter: 'A',
            runway: self.runway_in_use(w, a),
            calm: wind.is_some_and(|w| w.kt < CALM_KT),
            wind,
            altimeter: self.altimeter(w),
            // On the ground only: aloft the sample is not the airport's.
            temp_c: env
                .temp_c
                .filter(|t| w.ac.on_ground && t.is_finite())
                .map(|t| t.round() as i16),
            visibility_m: env
                .visibility_m
                .filter(|v| v.is_finite() && *v >= 0.0)
                .map(|v| v as u32),
            precipitation: env.precipitation,
        };
        let Some(old) = self.st.atis.get_mut(&a.icao) else {
            self.st
                .atis
                .insert(a.icao.clone(), AtisState { info, said: None });
            return;
        };
        let wind_changed = match (old.info.wind, info.wind) {
            (Some(o), Some(n)) => {
                let turn = atc_contracts::geo::diff180(o.dir_mag.into(), n.dir_mag.into()).abs();
                o.kt.abs_diff(n.kt) > 5 || (turn > 30.0 && o.kt.max(n.kt) >= 3)
            }
            (o, n) => o.is_some() != n.is_some(),
        };
        let qnh_changed = match (old.info.altimeter, info.altimeter) {
            (Some(o), Some(n)) => o.hpa.abs_diff(n.hpa) > 1,
            (o, n) => o.is_some() != n.is_some(),
        };
        if wind_changed || qnh_changed || old.info.runway != info.runway {
            let letter = match old.info.letter {
                'Z' => 'A',
                l => (l as u8 + 1) as char,
            };
            old.info = AtisInfo { letter, ..info };
            old.said = None;
        }
    }

    fn broadcast(&mut self, w: &World, a: &Airport, s: &Station, out: &mut Vec<Output>) {
        let listening = w.radios.com.iter().any(|r| {
            r.receiving
                && matches!(self.resolve(w, r), Resolution::Resolved { station, .. } if station.id == s.id)
        });
        let now = self.clock;
        let every = self.cfg.params.atis_every_s;
        let Some(atis) = self.st.atis.get_mut(&a.icao) else {
            return;
        };
        if !listening {
            // Tuning in again starts with a whole broadcast.
            atis.said = None;
            return;
        }
        if atis.said.is_some_and(|t| now - t < every) {
            return;
        }
        atis.said = Some(now);
        let info = atis.info.clone();
        self.st.atis_heard = Some((a.icao.clone(), info.letter));
        // Another radio: it does not hold up the controllers.
        let quiet = self.st.quiet_at;
        self.say(w, s, Action::Atis(info), None, out);
        self.st.quiet_at = quiet;
    }
}
