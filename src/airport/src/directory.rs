//! Stations, loaded airports, zones and frequency resolution (doc 06).

use atc_contracts::atc::{Phase, Role, Station, Zone};
use atc_contracts::geo::{LatLon, distance_nm};
use atc_contracts::raw::RawAirport;
use atc_contracts::sim::{AirportRef, Hz, RadioState};

use crate::model::Airport;

fn role(kind: i32, name: &str) -> Option<(Role, bool)> {
    let by_type = match kind {
        1 => Role::Atis,
        2 => Role::Multicom,
        3 => Role::Unicom,
        4 => Role::Ctaf,
        5 => Role::Ground,
        6 => Role::Tower,
        7 | 14 | 15 => Role::Clearance,
        8 => Role::Approach,
        9 => Role::Departure,
        10 => Role::Center,
        11 => Role::Fss,
        12 | 13 => Role::Awos,
        _ => return None,
    };
    let apron = name
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| ["apron", "ramp", "pátio", "patio"].contains(&w.to_lowercase().as_str()));
    Some(if by_type == Role::Ground && apron {
        (Role::Apron, true)
    } else {
        (by_type, false)
    })
}

/// "ZZAA:TOWER:118700000".
fn station_id(icao: &str, role: Role, freq: Hz) -> String {
    format!("{icao}:{}:{freq}", format!("{role:?}").to_uppercase())
}

/// One station per usable frequency row.
pub(crate) fn stations(raw: &RawAirport) -> Vec<Station> {
    let mut out: Vec<Station> = Vec::new();
    for f in &raw.freqs {
        let Some((role, role_by_name)) = role(f.kind, &f.name) else {
            continue;
        };
        let id = station_id(&raw.icao, role, f.hz);
        if out.iter().any(|s| s.id == id) {
            continue;
        }
        let name = match f.name.trim() {
            "" => format!("{} {role:?}", raw.icao),
            n => n.to_string(),
        };
        out.push(Station {
            id,
            airport: raw.icao.clone(),
            role,
            freq: f.hz,
            name,
            pos: raw.tower.unwrap_or(raw.pos),
            elev_ft: raw.elev_m / 0.3048,
            role_by_name,
        });
    }
    out
}

const MAX_LOADED: usize = 4;
const AERODROME_NM: f64 = 5.0;
const AERODROME_AGL_FT: f64 = 2500.0;
const TERMINAL_NM: f64 = 40.0;
const TERMINAL_TOP_FT: f64 = 10_000.0;
const SECTOR_HYSTERESIS_NM: f64 = 10.0;
const ACCEPT_SCORE: i32 = 60;
const ACCEPT_MARGIN: i32 = 15;
const COM_BAND: std::ops::RangeInclusive<Hz> = 118_000_000..=136_975_000;

/// Application rule, never a real airspace class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AirspaceZone {
    pub zone: Zone,
    /// Airport that defines the zone; `None` en route.
    pub airport: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    High,
    Medium,
    /// Picked by the user among the candidates.
    User,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    RadioNotReceiving,
    FrequencyInvalid,
    /// Also when the only one in range is not the one the simulator identifies.
    NoStationInRange,
    /// No airport data loaded yet.
    NoData,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Resolution {
    Resolved {
        station: Station,
        confidence: Confidence,
        score: i32,
    },
    /// Nobody answers; at least two candidates, best first.
    Ambiguous(Vec<Station>),
    Unknown(UnknownReason),
}

/// What the engine knows when a frequency is resolved.
#[derive(Clone, Copy, Debug)]
pub struct ResolveCtx<'a> {
    pub pos: LatLon,
    pub alt_msl_ft: f64,
    pub on_ground: bool,
    pub phase: Phase,
    /// Station id: target of a pending handoff, else the controller already active.
    pub expected: Option<&'a str>,
    /// Station id the user picked for this radio.
    pub choice: Option<&'a str>,
}

/// Airport list of the simulator and the few airports loaded in full.
#[derive(Clone, Debug, Default)]
pub struct Airports {
    refs: Vec<AirportRef>,
    loaded: Vec<Airport>,
    pinned: Vec<String>,
}

impl Airports {
    pub fn set_refs(&mut self, refs: Vec<AirportRef>) {
        self.refs = refs;
    }

    /// Airports that are not discarded while there is another choice (origin and destination).
    pub fn pin(&mut self, icaos: Vec<String>) {
        self.pinned = icaos;
    }

    /// Replaces the airport or adds it, discarding the loaded one farthest from `aircraft`.
    pub fn insert(&mut self, airport: Airport, aircraft: LatLon) {
        self.loaded.retain(|a| a.icao != airport.icao);
        if self.loaded.len() >= MAX_LOADED {
            let key = |a: &Airport| (!self.pinned.contains(&a.icao), distance_nm(a.pos, aircraft));
            let far = (0..self.loaded.len()).max_by(|&i, &j| {
                let (a, b) = (key(&self.loaded[i]), key(&self.loaded[j]));
                a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
            });
            if let Some(i) = far {
                self.loaded.remove(i);
            }
        }
        self.loaded.push(airport);
    }

    pub fn get(&self, icao: &str) -> Option<&Airport> {
        self.loaded.iter().find(|a| a.icao == icao)
    }

    pub fn loaded(&self) -> &[Airport] {
        &self.loaded
    }

    pub fn reference(&self, icao: &str) -> Option<&AirportRef> {
        self.refs.iter().find(|r| r.icao == icao)
    }

    pub fn nearest_ref(&self, pos: LatLon) -> Option<&AirportRef> {
        self.refs
            .iter()
            .min_by(|a, b| distance_nm(a.pos, pos).total_cmp(&distance_nm(b.pos, pos)))
    }

    /// BIAS convention proved by the loaded airports, for `Airport::build`; `None` if they differ.
    pub fn convention(&self) -> Option<u8> {
        let mut proved = self
            .loaded
            .iter()
            .filter(|a| !a.calibration.from_prior)
            .filter_map(|a| a.calibration.hypothesis);
        let first = proved.next()?;
        proved.all(|h| h == first).then_some(first)
    }

    /// Loaded airport whose surface holds `pos`.
    pub fn containing(&self, pos: LatLon) -> Option<&Airport> {
        self.loaded
            .iter()
            .filter(|a| a.contains(pos))
            .min_by(|a, b| distance_nm(a.pos, pos).total_cmp(&distance_nm(b.pos, pos)))
    }

    fn all_stations(&self) -> impl Iterator<Item = &Station> {
        self.loaded.iter().flat_map(|a| &a.stations)
    }

    pub fn station(&self, id: &str) -> Option<&Station> {
        self.all_stations().find(|s| s.id == id)
    }

    pub fn by_role(&self, icao: &str, role: Role) -> Option<&Station> {
        self.get(icao)?.stations.iter().find(|s| s.role == role)
    }

    /// Closest first.
    pub fn stations_in_range(&self, pos: LatLon, alt_msl_ft: f64) -> Vec<&Station> {
        let mut out: Vec<&Station> = self
            .all_stations()
            .filter(|s| distance_nm(s.pos, pos) <= range_nm(s, alt_msl_ft))
            .collect();
        out.sort_by(|a, b| distance_nm(a.pos, pos).total_cmp(&distance_nm(b.pos, pos)));
        out
    }

    /// Center in charge here; `current` keeps the sector until another is 10 NM closer.
    pub fn center(&self, pos: LatLon, alt_msl_ft: f64, current: Option<&str>) -> Option<&Station> {
        let centers = self.stations_in_range(pos, alt_msl_ft);
        let mut centers = centers.into_iter().filter(|s| s.role == Role::Center);
        let nearest = centers.next()?;
        let kept = centers.find(|s| {
            Some(s.id.as_str()) == current
                && distance_nm(s.pos, pos) < distance_nm(nearest.pos, pos) + SECTOR_HYSTERESIS_NM
        });
        Some(kept.unwrap_or(nearest))
    }

    /// Over the loaded airports (doc 06 §3.7).
    pub fn zone(&self, pos: LatLon, alt_msl_ft: f64, on_ground: bool) -> AirspaceZone {
        let of = |zone, a: &Airport| AirspaceZone {
            zone,
            airport: Some(a.icao.clone()),
        };
        if let Some(a) = self.containing(pos).filter(|_| on_ground) {
            return of(Zone::Surface, a);
        }
        let nearest = |limit: f64, ok: &dyn Fn(&Airport) -> bool| {
            self.loaded
                .iter()
                .map(|a| (distance_nm(a.pos, pos), a))
                .filter(|(d, a)| *d <= limit && ok(a))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, a)| a)
        };
        if let Some(a) = nearest(AERODROME_NM, &|a| {
            !a.runways.is_empty() && alt_msl_ft - a.elev_ft <= AERODROME_AGL_FT
        }) {
            return of(Zone::Aerodrome, a);
        }
        if let Some(a) = nearest(TERMINAL_NM, &|a| {
            alt_msl_ft <= TERMINAL_TOP_FT
                && a.stations
                    .iter()
                    .any(|s| matches!(s.role, Role::Approach | Role::Departure))
        }) {
            return of(Zone::Terminal, a);
        }
        AirspaceZone {
            zone: Zone::Enroute,
            airport: None,
        }
    }

    /// Who answers on the radio's active frequency (doc 06 §3.4).
    pub fn resolve(&self, radio: &RadioState, ctx: &ResolveCtx) -> Resolution {
        if !(radio.available && radio.status_ok && radio.receiving) {
            return Resolution::Unknown(UnknownReason::RadioNotReceiving);
        }
        if !COM_BAND.contains(&radio.active) {
            return Resolution::Unknown(UnknownReason::FrequencyInvalid);
        }
        if self.all_stations().next().is_none() {
            return Resolution::Unknown(UnknownReason::NoData);
        }
        // Half a channel on each side. shortcut: 8.33 kHz channels are compared by raw value and
        // lose confidence off the 25 kHz grid; use the ICAO channel table once validated (V06-01).
        let (channel, tolerance) = if radio.spacing_833 {
            (radio.active, 4_166)
        } else {
            ((radio.active + 12_500) / 25_000 * 25_000, 12_499)
        };
        let unsure = radio.spacing_833 && !radio.active.is_multiple_of(25_000);
        let near: Vec<&Station> = self
            .stations_in_range(ctx.pos, ctx.alt_msl_ft)
            .into_iter()
            .filter(|s| s.freq.abs_diff(channel) <= tolerance)
            .collect();
        let Some(first) = near.first() else {
            return Resolution::Unknown(UnknownReason::NoStationInRange);
        };
        let closest = distance_nm(first.pos, ctx.pos).max(1.0);
        let enroute = self.zone(ctx.pos, ctx.alt_msl_ft, ctx.on_ground).zone == Zone::Enroute;
        let center = |current| self.center(ctx.pos, ctx.alt_msl_ft, current);
        let keeps_sector =
            center(ctx.expected).is_some_and(|s| ctx.expected == Some(s.id.as_str()));
        let sector_nm = center(None).map_or(0.0, |s| distance_nm(s.pos, ctx.pos));
        let ident = |s: &Station| {
            let ident = radio.sim_ident.as_deref()?;
            ident_matches(ident, s)
        };
        let kind = |s: &Station| {
            let kind = radio.sim_type.as_deref()?;
            type_matches(kind, s.role)
        };

        let mut scored: Vec<(i32, &Station)> = near
            .iter()
            .map(|&s| {
                let expected = ctx.expected == Some(s.id.as_str());
                let mut score = 0;
                if ident(s) == Some(true) {
                    score += 40;
                }
                if kind(s) == Some(true) {
                    score += 20;
                }
                if expected {
                    score += 15;
                }
                let d = distance_nm(s.pos, ctx.pos).max(1.0);
                score += (10.0 * closest / d).round() as i32;
                if fits(s.role, ctx.phase) {
                    score += 5;
                }
                if s.role == Role::Center {
                    // The simulator never identifies a Center, so its own zone rule stands in for
                    // the 60 points of sim_ident and sim_type. `expected` keeps it on the air while
                    // the aircraft crosses into or out of a terminal zone. Without an expected one,
                    // sectors closer than the hysteresis are equally good.
                    let ok = if keeps_sector {
                        expected
                    } else {
                        enroute && distance_nm(s.pos, ctx.pos) <= sector_nm + SECTOR_HYSTERESIS_NM
                    };
                    score += if ok { 60 } else { -30 };
                }
                if unsure {
                    score -= 10;
                }
                (score, s)
            })
            .collect();
        // Stable: equal scores stay closest first.
        scored.sort_by_key(|s| std::cmp::Reverse(s.0));

        if let Some(&(score, s)) = scored.iter().find(|s| Some(s.1.id.as_str()) == ctx.choice) {
            return Resolution::Resolved {
                station: s.clone(),
                confidence: Confidence::User,
                score,
            };
        }
        let (score, best) = scored[0];
        let accepted = match scored.get(1) {
            // Alone in range: enough unless the simulator says it is someone else.
            None if ident(best) == Some(false) || kind(best) == Some(false) => {
                return Resolution::Unknown(UnknownReason::NoStationInRange);
            }
            None => true,
            Some(second) => score >= ACCEPT_SCORE && score - second.0 >= ACCEPT_MARGIN,
        };
        if accepted {
            return Resolution::Resolved {
                station: best.clone(),
                confidence: if score >= 80 {
                    Confidence::High
                } else {
                    Confidence::Medium
                },
                score,
            };
        }
        Resolution::Ambiguous(scored.into_iter().map(|s| s.1.clone()).collect())
    }
}

/// Radio horizon with a ceiling per role; both antennas are at least 50 ft up.
fn range_nm(s: &Station, alt_msl_ft: f64) -> f64 {
    let cap = match s.role {
        Role::Ground | Role::Clearance | Role::Apron => 15.0,
        Role::Tower | Role::Unicom | Role::Ctaf | Role::Multicom => 30.0,
        Role::Atis | Role::Awos => 60.0,
        Role::Approach | Role::Departure | Role::Fss => 80.0,
        Role::Center => 250.0,
    };
    (1.23 * (alt_msl_ft.max(50.0).sqrt() + s.elev_ft.max(50.0).sqrt())).min(cap)
}

/// `None` when the simulator gives no identification.
fn ident_matches(ident: &str, s: &Station) -> Option<bool> {
    let ident = ident.trim().to_lowercase();
    (!ident.is_empty())
        .then(|| ident == s.airport.to_lowercase() || s.name.to_lowercase().contains(&ident))
}

/// Does `COM ACTIVE FREQ TYPE` name this role? `None` when it says nothing usable.
fn type_matches(kind: &str, role: Role) -> Option<bool> {
    let named = match kind.trim().to_uppercase().as_str() {
        "GND" => Role::Ground,
        "TWR" => Role::Tower,
        "CLR" => Role::Clearance,
        "APPR" => Role::Approach,
        "DEP" => Role::Departure,
        "ATIS" => Role::Atis,
        "AWS" => Role::Awos,
        "UNI" => Role::Unicom,
        "CTAF" => Role::Ctaf,
        "FSS" => Role::Fss,
        _ => return None,
    };
    // Apron is our reading of the name; the simulator calls it Ground.
    Some(named == role || (named == Role::Ground && role == Role::Apron))
}

fn fits(role: Role, phase: Phase) -> bool {
    use Phase as P;
    match role {
        Role::Clearance => matches!(phase, P::Initializing | P::Parked),
        Role::Ground | Role::Apron => matches!(
            phase,
            P::Parked
                | P::ClearanceDelivered
                | P::Pushback
                | P::TaxiOut
                | P::RunwayExit
                | P::TaxiIn
        ),
        Role::Tower => matches!(
            phase,
            P::HoldingShort
                | P::LinedUp
                | P::TakeoffRoll
                | P::RejectedTakeoff
                | P::InitialClimb
                | P::Pattern
                | P::Final
                | P::GoAround
                | P::Landing
        ),
        Role::Departure => matches!(phase, P::InitialClimb | P::Departure),
        Role::Center => matches!(phase, P::Enroute | P::Descent),
        Role::Approach => matches!(phase, P::Descent | P::Approach | P::GoAround),
        // Uncontrolled and information frequencies serve any phase.
        _ => true,
    }
}
