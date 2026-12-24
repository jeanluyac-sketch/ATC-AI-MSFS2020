//! Aircraft data definitions and their decoding (doc 03 §§3.5 to 3.7).
//! Names and units: docs.flightsimulator.com/html/Programming_Tools/SimVars (MSFS 2020 tree).

use atc_contracts::geo::{LatLon, norm360};
use atc_contracts::sim::{AircraftIdent, Environment, Hz, RadioState, Radios, TrafficTarget};

use super::ffi::read;

/// Wire type of a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    F64,
    F32,
    I32,
    /// Fixed-size string.
    Str(usize),
}

impl Kind {
    pub fn size(self) -> usize {
        match self {
            Kind::F64 => 8,
            Kind::F32 | Kind::I32 => 4,
            Kind::Str(n) => n,
        }
    }

    /// SIMCONNECT_DATATYPE, in the order of its page.
    pub fn datatype(self) -> u32 {
        match self {
            Kind::I32 => 1,
            Kind::F32 => 3,
            Kind::F64 => 4,
            Kind::Str(8) => 5,
            Kind::Str(32) => 6,
            Kind::Str(64) => 7,
            Kind::Str(128) => 8,
            Kind::Str(_) => 0,
        }
    }
}

/// Reads fields in definition order; `None` past the end.
pub struct Fields<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Fields<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn skip(&mut self, n: usize) -> usize {
        self.at += n;
        self.at - n
    }

    /// A finite number.
    pub fn f64(&mut self) -> Option<f64> {
        let at = self.skip(8);
        read::<f64>(self.bytes, at).filter(|v| v.is_finite())
    }

    pub fn f32(&mut self) -> Option<f64> {
        let at = self.skip(4);
        read::<f32>(self.bytes, at)
            .filter(|v| v.is_finite())
            .map(f64::from)
    }

    pub fn i32(&mut self) -> Option<i32> {
        let at = self.skip(4);
        read(self.bytes, at)
    }

    pub fn str(&mut self, n: usize) -> Option<String> {
        let at = self.skip(n);
        self.bytes.get(at..at + n).map(super::ffi::text)
    }

    pub fn latlon(&mut self) -> Option<LatLon> {
        let (lat, lon) = (self.f64()?, self.f64()?);
        ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon))
            .then_some(LatLon { lat, lon })
    }

    fn flag(&mut self) -> Option<bool> {
        self.f64().map(|v| v != 0.0)
    }
}

pub struct Datum {
    pub name: &'static str,
    /// `None` for strings.
    pub unit: Option<&'static str>,
    pub kind: Kind,
    /// Smallest change reported by groups sent on change.
    pub epsilon: f32,
}

const fn num(name: &'static str, unit: &'static str) -> Datum {
    Datum {
        name,
        unit: Some(unit),
        kind: Kind::F64,
        epsilon: 0.0,
    }
}

const fn string(name: &'static str, n: usize) -> Datum {
    Datum {
        name,
        unit: None,
        kind: Kind::Str(n),
        epsilon: 0.0,
    }
}

pub const POSITION: &[Datum] = &[
    num("PLANE LATITUDE", "degrees"),
    num("PLANE LONGITUDE", "degrees"),
    num("PLANE ALT ABOVE GROUND", "feet"),
    num("GROUND VELOCITY", "knots"),
    num("PLANE HEADING DEGREES TRUE", "degrees"),
    num("SIM ON GROUND", "Bool"),
];

#[derive(Clone, Debug)]
pub struct Position {
    pub pos: LatLon,
    pub alt_agl_ft: f64,
    pub gs_kt: f64,
    pub hdg_true: f64,
    pub on_ground: bool,
}

pub fn position(b: &[u8]) -> Option<Position> {
    let mut f = Fields::new(b);
    Some(Position {
        pos: f.latlon()?,
        alt_agl_ft: f.f64()?,
        gs_kt: f.f64()?,
        hdg_true: norm360(f.f64()?),
        on_ground: f.flag()?,
    })
}

pub const FLIGHT: &[Datum] = &[
    num("PLANE ALTITUDE", "feet"),
    num("INDICATED ALTITUDE", "feet"),
    num("AIRSPEED INDICATED", "knots"),
    num("VERTICAL SPEED", "feet/minute"),
    num("PLANE HEADING DEGREES MAGNETIC", "degrees"),
    num("GPS GROUND TRUE TRACK", "degrees"),
];

#[derive(Clone, Debug)]
pub struct Flight {
    pub alt_msl_ft: f64,
    pub alt_ind_ft: f64,
    pub ias_kt: f64,
    pub vs_fpm: f64,
    pub hdg_mag: f64,
    pub track_true: f64,
}

pub fn flight(b: &[u8]) -> Option<Flight> {
    let mut f = Fields::new(b);
    Some(Flight {
        alt_msl_ft: f.f64()?,
        alt_ind_ft: f.f64()?,
        ias_kt: f.f64()?,
        vs_fpm: f.f64()?,
        hdg_mag: norm360(f.f64()?),
        track_true: norm360(f.f64()?),
    })
}

/// The weight changes with every drop of fuel, hence its epsilon.
pub const CONFIG: &[Datum] = &[
    num("BRAKE PARKING POSITION", "Bool"),
    num("NUMBER OF ENGINES", "number"),
    num("ENG COMBUSTION:1", "Bool"),
    num("ENG COMBUSTION:2", "Bool"),
    num("ENG COMBUSTION:3", "Bool"),
    num("ENG COMBUSTION:4", "Bool"),
    Datum {
        name: "TOTAL WEIGHT",
        unit: Some("pounds"),
        kind: Kind::F64,
        epsilon: 100.0,
    },
];

#[derive(Clone, Debug, Default)]
pub struct Config {
    pub parking_brake: Option<bool>,
    pub engines_running: Option<bool>,
    pub weight_lb: Option<f64>,
}

pub fn config(b: &[u8]) -> Config {
    let mut f = Fields::new(b);
    let parking_brake = f.flag();
    let engines = f.f64().unwrap_or(0.0).clamp(0.0, 4.0) as usize;
    let running = [f.flag(), f.flag(), f.flag(), f.flag()];
    Config {
        parking_brake,
        engines_running: (engines > 0).then(|| running[..engines].contains(&Some(true))),
        weight_lb: f.f64().filter(|w| *w > 0.0),
    }
}

pub const ENVIRONMENT: &[Datum] = &[
    num("AMBIENT WIND VELOCITY", "knots"),
    num("AMBIENT WIND DIRECTION", "degrees"),
    num("SEA LEVEL PRESSURE", "millibars"),
    num("AMBIENT TEMPERATURE", "celsius"),
    num("AMBIENT VISIBILITY", "meters"),
    num("AMBIENT PRECIP STATE", "mask"),
];

pub fn environment(b: &[u8]) -> Environment {
    let mut f = Fields::new(b);
    Environment {
        wind_kt: f.f64(),
        wind_dir_true: f.f64().map(norm360),
        qnh_hpa: f.f64().filter(|p| (800.0..=1100.0).contains(p)),
        temp_c: f.f64(),
        visibility_m: f.f64().filter(|v| *v >= 0.0),
        // Bits: 2 none, 4 rain, 8 snow.
        precipitation: f
            .f64()
            .map(|m| m as i64)
            .filter(|m| m & 14 != 0)
            .map(|m| m & 12 != 0),
    }
}

pub const IDENT: &[Datum] = &[
    string("TITLE", 128),
    string("ATC ID", 32),
    string("ATC AIRLINE", 64),
    string("ATC FLIGHT NUMBER", 32),
    string("ATC MODEL", 64),
];

pub fn ident(b: &[u8]) -> Option<AircraftIdent> {
    let mut f = Fields::new(b);
    Some(AircraftIdent {
        title: f.str(128)?,
        atc_id: f.str(32)?,
        airline: f.str(64)?,
        flight_number: f.str(32)?,
        model: model(f.str(64)?),
    })
}

/// Some aircraft give a translation key such as `TT:ATCCOM.AC_MODEL_A320.0.text` instead of the model.
// UNCONFIRMED: this form comes from community reports; other keys pass unchanged.
fn model(s: String) -> String {
    let key = s.split_once("AC_MODEL").map(|(_, r)| r);
    match key.and_then(|r| r.trim_start_matches(['_', ' ', '.']).split('.').next()) {
        Some(m) if !m.is_empty() => m.to_owned(),
        _ => s,
    }
}

pub const TRAFFIC: &[Datum] = &[
    num("PLANE LATITUDE", "degrees"),
    num("PLANE LONGITUDE", "degrees"),
    num("PLANE ALTITUDE", "feet"),
    num("PLANE HEADING DEGREES TRUE", "degrees"),
    num("GROUND VELOCITY", "knots"),
    num("SIM ON GROUND", "Bool"),
    num("IS USER SIM", "Bool"),
    string("ATC MODEL", 64),
];

/// The outer `None` is an invalid packet, the inner one the user's own aircraft.
pub fn traffic(id: u32, b: &[u8]) -> Option<Option<TrafficTarget>> {
    let mut f = Fields::new(b);
    let target = TrafficTarget {
        id,
        pos: f.latlon()?,
        alt_ft: f.f64()?,
        hdg_true: norm360(f.f64()?),
        gs_kt: f.f64()?,
        on_ground: f.flag()?,
        kind: String::new(),
    };
    let user = f.flag()?;
    let kind = model(f.str(64)?);
    Some((!user).then_some(TrafficTarget { kind, ..target }))
}

const COMS: u8 = 3;

pub const RADIO: &[Datum] = &[
    num("COM AVAILABLE:1", "Bool"),
    num("COM STATUS:1", "Enum"),
    num("COM ACTIVE FREQUENCY:1", "Hz"),
    num("COM STANDBY FREQUENCY:1", "Hz"),
    num("COM RECEIVE:1", "Bool"),
    num("COM SPACING MODE:1", "Enum"),
    string("COM ACTIVE FREQ IDENT:1", 32),
    string("COM ACTIVE FREQ TYPE:1", 32),
    num("COM AVAILABLE:2", "Bool"),
    num("COM STATUS:2", "Enum"),
    num("COM ACTIVE FREQUENCY:2", "Hz"),
    num("COM STANDBY FREQUENCY:2", "Hz"),
    num("COM RECEIVE:2", "Bool"),
    num("COM SPACING MODE:2", "Enum"),
    string("COM ACTIVE FREQ IDENT:2", 32),
    string("COM ACTIVE FREQ TYPE:2", 32),
    num("COM AVAILABLE:3", "Bool"),
    num("COM STATUS:3", "Enum"),
    num("COM ACTIVE FREQUENCY:3", "Hz"),
    num("COM STANDBY FREQUENCY:3", "Hz"),
    num("COM RECEIVE:3", "Bool"),
    num("COM SPACING MODE:3", "Enum"),
    string("COM ACTIVE FREQ IDENT:3", 32),
    string("COM ACTIVE FREQ TYPE:3", 32),
    num("PILOT TRANSMITTER TYPE", "Enum"),
    num("COM VOLUME", "percent over 100"),
    num("TRANSPONDER AVAILABLE", "Bool"),
    num("TRANSPONDER CODE:1", "Bco16"),
];

pub fn radios(b: &[u8]) -> Option<Radios> {
    let mut f = Fields::new(b);
    let mut com = Vec::with_capacity(COMS.into());
    for index in 1..=COMS {
        com.push(RadioState {
            index,
            available: f.flag()?,
            status_ok: f.f64()? == 0.0,
            active: hz(f.f64()?),
            standby: hz(f.f64()?),
            receiving: f.flag()?,
            spacing_833: f.f64()? == 1.0,
            sim_ident: filled(f.str(32)?),
            sim_type: filled(f.str(32)?),
            volume: None,
        });
    }
    let transmitter = f.f64()?;
    let volume = f.f64().map(|v| v.clamp(0.0, 1.0) as f32);
    com.iter_mut().for_each(|c| c.volume = volume);
    let transponder = f.flag()?;
    let code = f.f64()?;
    Some(Radios {
        com,
        // 0 to 2 are COM1 to COM3; 3 is TEL and 4 none.
        transmitter: (0.0..f64::from(COMS))
            .contains(&transmitter)
            .then_some(transmitter as u8 + 1),
        squawk: transponder.then(|| from_bcd(code)).flatten(),
    })
}

fn filled(s: String) -> Option<String> {
    (!s.is_empty()).then_some(s)
}

/// Channel names step by 5 kHz, so rounding undoes BCD truncation and 8.33 kHz carriers.
fn hz(v: f64) -> Hz {
    (v.clamp(0.0, 1e9) / 5_000.0).round() as Hz * 5_000
}

/// 0x4271 -> 4271; `None` when a digit is not octal.
fn from_bcd(v: f64) -> Option<u16> {
    let v = (0.0..=65_535.0).contains(&v).then_some(v as u16)?;
    [12, 8, 4, 0].iter().try_fold(0, |code, shift| {
        let digit = v >> shift & 0xF;
        (digit <= 7).then_some(code * 10 + digit)
    })
}

/// 4271 -> 0x4271; `None` when it is not a transponder code.
pub fn to_bcd(code: u16) -> Option<u32> {
    [1000, 100, 10, 1].iter().try_fold(0, |bcd, div| {
        let digit = u32::from(code / div);
        let digit = if *div == 1000 { digit } else { digit % 10 };
        (digit <= 7).then_some(bcd << 4 | digit)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transponder_codes() {
        for (code, bcd) in [(4271, 0x4271), (0, 0), (12, 0x12), (7777, 0x7777)] {
            assert_eq!(to_bcd(code), Some(bcd));
            assert_eq!(from_bcd(bcd.into()), Some(code));
        }
        for code in [8, 1290, 8000, 10_000, u16::MAX] {
            assert_eq!(to_bcd(code), None);
        }
        for v in [f64::from(0x4281), -1.0, 65_536.0] {
            assert_eq!(from_bcd(v), None);
        }
    }

    #[test]
    fn frequencies_and_models() {
        assert_eq!(hz(118_700_000.0), 118_700_000);
        assert_eq!(hz(120_804_992.0), 120_805_000);
        assert_eq!(hz(118_008_333.0), 118_010_000);
        assert_eq!(hz(-5.0), 0);
        assert_eq!(model("TT:ATCCOM.AC_MODEL_A320.0.text".into()), "A320");
        assert_eq!(model("ZZ-DMO".into()), "ZZ-DMO");
    }

    #[test]
    fn short_or_absurd_data_is_refused() {
        let size = |g: &[Datum]| g.iter().map(|d| d.kind.size()).sum::<usize>();
        let radio = vec![0u8; size(RADIO)];
        assert!(radios(&radio).is_some());
        assert!(radios(&radio[..radio.len() - 1]).is_none());
        let mut p = vec![0u8; size(POSITION)];
        assert!(position(&p).is_some());
        assert!(position(&p[..40]).is_none());
        p[..8].copy_from_slice(&f64::NAN.to_le_bytes());
        assert!(position(&p).is_none());
        p[..8].copy_from_slice(&91f64.to_le_bytes());
        assert!(position(&p).is_none());
        // Absent values stay absent.
        assert_eq!(environment(&[]), Environment::default());
        assert_eq!(config(&[]).engines_running, None);
        // Every string size has a SimConnect type.
        for g in [POSITION, FLIGHT, CONFIG, ENVIRONMENT, IDENT, TRAFFIC, RADIO] {
            assert!(g.iter().all(|d| d.kind.datatype() != 0));
        }
    }
}
