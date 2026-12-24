//! Stations, loaded airports, zones and frequency resolution (doc 06).

use atc_contracts::atc::{Role, Station};
use atc_contracts::raw::RawAirport;
use atc_contracts::sim::Hz;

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
