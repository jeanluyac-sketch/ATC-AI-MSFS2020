//! Departure, Center and Approach: a simplified radar service (doc 05 §§6.4, 7.8).

use atc_airport::Airport;
use atc_contracts::atc::{Action, Altimeter, Phase, Profile, Role, Side, Station, Zone};
use atc_contracts::geo::{bearing_true, diff180, distance_nm, norm360, offset};
use atc_contracts::sim::FlightRules;

use crate::World;
use crate::controllers::Next;
use crate::phase::final_view;
use crate::state::Engine;
use crate::values::round_to;

const TERMINAL_NM: f64 = 40.0;
const TERMINAL_TOP_FT: i32 = 10_000;
/// Without an approach controller the Tower takes the arrival from here.
const NO_APPROACH_NM: f64 = 15.0;
/// Passing this far from the start of the final is good enough.
const GATE_MISS_NM: f64 = 1.5;
const VECTOR_EVERY_S: f64 = 20.0;
/// Time to report established before being sent to the Tower.
const REPORT_S: f64 = 15.0;

/// Three to one, plus ten miles to slow down.
pub(crate) fn time_to_descend(alt_ft: f64, target_ft: i32, dist_nm: f64) -> bool {
    alt_ft > f64::from(target_ft) + 100.0
        && dist_nm < (alt_ft - f64::from(target_ft)) / 300.0 + 10.0
}

impl Engine {
    pub(crate) fn cruise(&self, w: &World) -> Option<i32> {
        w.plan.cruise_ft.filter(|c| *c > 0)
    }

    /// Climb limit of this controller.
    pub(crate) fn climb_target(&self, w: &World, s: &Station) -> Option<i32> {
        let cruise = self.cruise(w)?;
        let above = s.role != Role::Center && self.station_for(w, Role::Center).is_some();
        Some(if above {
            cruise.min(TERMINAL_TOP_FT)
        } else {
            cruise
        })
    }

    /// Altitude the arrival descends to under this controller.
    pub(crate) fn descent_target(&self, w: &World, s: &Station, a: &Airport) -> i32 {
        let floor = self.approach_altitude(w, a);
        if self.serves(w, s, Role::Approach) {
            floor
        } else {
            floor.max(TERMINAL_TOP_FT)
        }
    }

    pub(crate) fn next_radar(&self, w: &World, s: &Station) -> Option<Next> {
        let ifr = self.rules(w) == FlightRules::Ifr;
        // Contact comes first, in answer to the pilot's call.
        if self.st.radar_contact.as_ref() != Some(&s.id) || !ifr || w.ac.on_ground {
            return None;
        }
        let next = if self.arriving(w) {
            self.next_arrival(w, s)
        } else {
            self.next_departure(w, s)
        };
        next.or_else(|| self.traffic_info(w).map(Next::Say))
    }

    fn next_departure(&self, w: &World, s: &Station) -> Option<Next> {
        let st = &self.st;
        if s.role == Role::Center {
            let sector = self.station_for(w, Role::Center)?;
            if sector.id != s.id {
                return self.hand(w, s, Role::Center);
            }
        } else if self.zone(w) == Zone::Enroute {
            return self.hand(w, s, Role::Center);
        }
        if let Some(a) = self.arr(w) {
            let d = distance_nm(a.pos, w.ac.pos);
            let target = self.descent_target(w, s, a);
            if time_to_descend(w.ac.alt_msl_ft, target, d) && s.role == Role::Center {
                return self.descend(w, a, target);
            }
        }
        if let Some(target) = self.climb_target(w, s)
            && st.assigned.alt_ft.is_none_or(|now| now < target)
            && w.ac.alt_msl_ft < f64::from(target) - 100.0
        {
            return Some(Next::Say(Action::Climb { alt_ft: target }));
        }
        if !st.direct_given
            && let Some((fix, _)) = self.next_fix(w)
        {
            return Some(Next::Say(Action::Direct { fix: fix.into() }));
        }
        None
    }

    fn descend(&self, w: &World, a: &Airport, target: i32) -> Option<Next> {
        if self.st.assigned.alt_ft.is_some_and(|now| now <= target) {
            return None;
        }
        Some(Next::Say(Action::Descend {
            alt_ft: target,
            altimeter: self.new_altimeter(w, a),
        }))
    }

    fn next_arrival(&self, w: &World, s: &Station) -> Option<Next> {
        let st = &self.st;
        let a = self.arr(w)?;
        let d = distance_nm(a.pos, w.ac.pos);
        if !self.serves(w, s, Role::Approach) {
            if d <= TERMINAL_NM {
                return self.hand(w, s, Role::Approach);
            }
            if s.role == Role::Center
                && let Some(sector) = self.station_for(w, Role::Center)
                && sector.id != s.id
            {
                return self.hand(w, s, Role::Center);
            }
        }
        // A Center standing in for Approach does not vector (doc 05 §5.4).
        let vectors = s.role != Role::Center;
        let runway = self.landing_runway(w, a)?;
        let view = final_view(w, a, &runway)?;
        let established = st.phase == Phase::Final;
        let inbound = view.off_deg.abs() < 60.0 && view.to_go_nm > 0.0;
        let approach = self.approach_for(a, &runway);
        let near_enough = if vectors {
            let cleared = st.approach_cleared || approach.is_none();
            // The pilot reports it first.
            let known = established && self.time(w) - st.phase_since > REPORT_S;
            cleared && (known || (inbound && d <= self.cfg.params.tower_nm))
        } else {
            d <= NO_APPROACH_NM
        };
        if near_enough {
            return self.hand(w, s, Role::Tower);
        }
        if st.approach_cleared {
            return None;
        }
        if !st.arrival_told {
            if let Some(p) = approach {
                return Some(Next::Say(Action::ExpectApproach {
                    name: p.name.clone(),
                    runway,
                    altimeter: st.qnh,
                }));
            }
            let wind = self.wind(w).filter(|_| self.weather_valid(w, a));
            if wind.is_some() {
                return Some(Next::Say(Action::WindAndRunway {
                    runway: Some(runway),
                    wind,
                }));
            }
        }
        let target = self.descent_target(w, s, a);
        if time_to_descend(w.ac.alt_msl_ft, target, d)
            && let Some(next) = self.descend(w, a, target)
        {
            return Some(next);
        }
        if !vectors || d > self.cfg.params.approach_nm {
            return None;
        }
        match approach {
            Some(p) if self.can_intercept(w, a, &runway) => {
                Some(Next::Say(Action::ClearApproach {
                    name: p.name.clone(),
                    runway,
                    altimeter: self.new_altimeter(w, a),
                }))
            }
            _ => self.vector(w, a, &runway).map(Next::Say),
        }
    }

    /// On a course that meets the final, or bound for the fix where the procedure starts.
    pub(crate) fn can_intercept(&self, w: &World, a: &Airport, runway: &str) -> bool {
        let Some(v) = final_view(w, a, runway) else {
            return false;
        };
        let first = self
            .approach_for(a, runway)
            .and_then(|p| p.first_fix.as_ref());
        let start = first.and_then(|id| self.fixes(w).find(|f| f.0 == id)?.1);
        if let (Some(start), Some((_, to, _))) = (start, self.st.leg)
            && distance_nm(start, to) < 0.5
        {
            return true;
        }
        let (side, off) = (v.aside_nm.abs(), v.off_deg.abs());
        if side < 0.5 && off <= 30.0 {
            return v.to_go_nm > 0.0;
        }
        let closing = v.aside_nm * v.off_deg < 0.0 && (15.0..=50.0).contains(&off);
        closing && v.to_go_nm - side / off.to_radians().tan() > 4.0
    }

    /// The altimeter setting, when it is not the one said last.
    pub(crate) fn new_altimeter(&self, w: &World, a: &Airport) -> Option<Altimeter> {
        let faa = self.cfg.profile == Profile::FaaEn;
        let same = |q: &Altimeter| {
            let unit = |x: &Altimeter| if faa { x.inhg_x100 } else { x.hpa };
            self.st
                .qnh_told
                .as_ref()
                .is_some_and(|t| unit(t) == unit(q))
        };
        self.altimeter(w)
            .filter(|q| self.weather_valid(w, a) && !same(q))
    }

    /// Next heading towards the final course: the start of a 13 NM final, then a 30 degree cut.
    pub(crate) fn vector(&self, w: &World, a: &Airport, runway: &str) -> Option<Action> {
        if self.time(w) - self.st.vector_at < VECTOR_EVERY_S {
            return None;
        }
        let end = a.end(runway)?.end;
        let v = final_view(w, a, runway)?;
        let course = end.heading_true;
        let threshold = a.frame.to_latlon(end.threshold);
        let gate = offset(threshold, norm360(course + 180.0), 13.0);
        let (track, to_gate) = if v.to_go_nm > 4.0 && v.aside_nm.abs() < 0.4 {
            (course, false)
        } else if v.to_go_nm > 5.0 && v.aside_nm.abs() < 2.5 && v.off_deg.abs() < 130.0 {
            (norm360(course - 30.0 * v.aside_nm.signum()), false)
        } else {
            (bearing_true(w.ac.pos, gate), true)
        };
        // Wind drift as flown now.
        let drift = diff180(w.ac.hdg_true, w.ac.track_true);
        let mag = self.spoken_heading(w, norm360(track - drift));
        let now = self.st.assigned.heading_mag;
        let far = distance_nm(w.ac.pos, gate);
        // Close enough to the gate, or to the course: no more words for a few degrees.
        let fine = |h: u16| {
            let off = diff180(f64::from(h), f64::from(mag)).abs();
            off < 8.0 || (to_gate && off < 60.0 && far * off.to_radians().sin() < GATE_MISS_NM)
        };
        if now.is_some_and(fine) {
            return None;
        }
        let turn = diff180(w.ac.hdg_mag, f64::from(mag));
        Some(Action::Heading {
            mag,
            turn: (turn.abs() > 5.0).then_some(if turn < 0.0 { Side::Left } else { Side::Right }),
        })
    }

    /// Altitude the pilot asked for, or the one due next; `None` when it cannot be given.
    pub(crate) fn asked_descent(&self, w: &World, s: &Station, asked: Option<i32>) -> Option<i32> {
        let a = self.arr(w)?;
        let ft = asked.unwrap_or_else(|| self.descent_target(w, s, a));
        let lowest = [self.near(w), self.dep(w), Some(a)]
            .into_iter()
            .flatten()
            .filter(|x| distance_nm(x.pos, w.ac.pos) < 2.0 * TERMINAL_NM)
            .map(|x| self.approach_altitude_of(w, x))
            .max()
            .unwrap_or_else(|| self.approach_altitude(w, a));
        let step = asked.is_none() || ft % 100 == 0;
        (step
            && ft >= lowest.min(round_to(w.ac.alt_msl_ft, 100.0))
            && f64::from(ft) < w.ac.alt_msl_ft)
            .then_some(ft)
    }

    fn approach_altitude_of(&self, w: &World, a: &Airport) -> i32 {
        if self.arr(w).is_some_and(|x| x.icao == a.icao) {
            self.approach_altitude(w, a)
        } else {
            crate::values::over(a, 3000.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::time_to_descend;

    #[test]
    fn the_descent_starts_three_to_one_plus_ten_miles() {
        // 6,000 ft to lose: 20 NM plus 10.
        assert!(!time_to_descend(9000.0, 3000, 30.1));
        assert!(time_to_descend(9000.0, 3000, 29.9));
        assert!(!time_to_descend(3050.0, 3000, 1.0));
    }
}
