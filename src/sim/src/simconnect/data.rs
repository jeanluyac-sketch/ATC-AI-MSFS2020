//! Aircraft data definitions and their decoding (doc 03 §§3.5 to 3.7).
//! Names and units: docs.flightsimulator.com/html/Programming_Tools/SimVars (MSFS 2020 tree).

use atc_contracts::geo::{LatLon, distance_nm, norm360};
use atc_contracts::sim::{AircraftIdent, Environment, Hz, RadioState, Radios, TrafficTarget};

use super::ffi::read;

/// Wire type of a variable.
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

    /// Any number, even infinite.
    fn raw(&mut self) -> Option<f64> {
        let at = self.skip(8);
        read::<f64>(self.bytes, at)
    }

    /// A finite number.
    pub fn f64(&mut self) -> Option<f64> {
        self.raw().filter(|v| v.is_finite())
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
}

pub struct Datum {
    pub name: &'static str,
    /// `None` for strings.
    pub unit: Option<&'static str>,
    pub kind: Kind,
    /// Smallest change reported by groups sent on change.
    pub epsilon: f32,
    /// Physically possible values; anything else is treated as absent.
    range: (f64, f64),
}

const fn num(name: &'static str, unit: &'static str, lo: f64, hi: f64) -> Datum {
    Datum {
        name,
        unit: Some(unit),
        kind: Kind::F64,
        epsilon: 0.0,
        range: (lo, hi),
    }
}

const fn flag(name: &'static str) -> Datum {
    num(name, "Bool", -1.0, 1.0)
}

const fn string(name: &'static str, n: usize) -> Datum {
    Datum {
        name,
        unit: None,
        kind: Kind::Str(n),
        epsilon: 0.0,
        range: (0.0, 0.0),
    }
}

const ALT_FT: (f64, f64) = (-2_000.0, 60_000.0);
const MAX_KT: f64 = 800.0;

const fn heading(name: &'static str) -> Datum {
    num(name, "degrees", -360.0, 720.0)
}

const fn altitude(name: &'static str) -> Datum {
    num(name, "feet", ALT_FT.0, ALT_FT.1)
}

/// Slightly negative speeds are rounding, not nonsense.
const fn speed(name: &'static str) -> Datum {
    num(name, "knots", -5.0, MAX_KT)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Num(f64),
    Text(String),
}

/// One decoded packet: a value for each variable the simulator accepted.
#[derive(Clone)]
pub struct Sample {
    fields: &'static [Datum],
    values: Vec<Option<Value>>,
}

impl Sample {
    /// `None` when the packet is shorter than the accepted variables.
    pub fn read(fields: &'static [Datum], refused: &[bool], b: &[u8]) -> Option<Sample> {
        let mut f = Fields::new(b);
        let mut values = Vec::with_capacity(fields.len());
        for (d, &refused) in fields.iter().zip(refused) {
            values.push(if refused {
                None
            } else {
                Some(match d.kind {
                    Kind::F64 => Value::Num(f.raw()?),
                    Kind::F32 => Value::Num(f.f32()?),
                    Kind::I32 => Value::Num(f.i32()?.into()),
                    Kind::Str(n) => Value::Text(f.str(n)?),
                })
            });
        }
        Some(Sample { fields, values })
    }

    /// As the simulator sent it.
    pub fn raw(&self, name: &str) -> Option<&Value> {
        let i = self.fields.iter().position(|d| d.name == name)?;
        self.values[i].as_ref()
    }

    /// A physically possible number.
    pub fn num(&self, name: &str) -> Option<f64> {
        let d = self.fields.iter().find(|d| d.name == name)?;
        match self.raw(name)? {
            // A NaN is in no range.
            Value::Num(v) => (d.range.0..=d.range.1).contains(v).then_some(*v),
            Value::Text(_) => None,
        }
    }

    pub fn flag(&self, name: &str) -> Option<bool> {
        self.num(name).map(|v| v != 0.0)
    }

    pub fn text(&self, name: &str) -> Option<String> {
        match self.raw(name)? {
            Value::Text(s) => Some(s.clone()),
            Value::Num(_) => None,
        }
    }

    /// Variables with a value that cannot be true.
    pub fn impossible(&self) -> Vec<&'static str> {
        let bad = |d: &&Datum| match self.raw(d.name) {
            Some(Value::Num(v)) => {
                let com = d.name.split_once(" FREQUENCY:").map(|(_, n)| n);
                self.num(d.name).is_none()
                    || com.is_some_and(|n| {
                        // Radios the aircraft does not have usually read zero.
                        self.flag(&format!("COM AVAILABLE:{n}")) == Some(true)
                            && frequency(*v).is_none()
                    })
            }
            _ => false,
        };
        self.fields.iter().filter(bad).map(|d| d.name).collect()
    }
}

pub const POSITION: &[Datum] = &[
    num("PLANE LATITUDE", "degrees", -90.0, 90.0),
    num("PLANE LONGITUDE", "degrees", -180.0, 180.0),
    altitude("PLANE ALT ABOVE GROUND"),
    speed("GROUND VELOCITY"),
    heading("PLANE HEADING DEGREES TRUE"),
    flag("SIM ON GROUND"),
];

#[derive(Clone, Debug)]
pub struct Position {
    pub pos: LatLon,
    pub alt_agl_ft: Option<f64>,
    pub gs_kt: Option<f64>,
    pub hdg_true: Option<f64>,
    pub on_ground: Option<bool>,
}

/// `None` without a place on Earth.
pub fn position(s: &Sample) -> Option<Position> {
    Some(Position {
        pos: place(s)?,
        alt_agl_ft: s.num("PLANE ALT ABOVE GROUND"),
        gs_kt: s.num("GROUND VELOCITY").map(|v| v.max(0.0)),
        hdg_true: s.num("PLANE HEADING DEGREES TRUE").map(norm360),
        on_ground: s.flag("SIM ON GROUND"),
    })
}

fn place(s: &Sample) -> Option<LatLon> {
    Some(LatLon {
        lat: s.num("PLANE LATITUDE")?,
        lon: s.num("PLANE LONGITUDE")?,
    })
}

pub const FLIGHT: &[Datum] = &[
    altitude("PLANE ALTITUDE"),
    altitude("INDICATED ALTITUDE"),
    speed("AIRSPEED INDICATED"),
    num("VERTICAL SPEED", "feet/minute", -30_000.0, 30_000.0),
    heading("PLANE HEADING DEGREES MAGNETIC"),
    heading("GPS GROUND TRUE TRACK"),
];

#[derive(Clone, Debug)]
pub struct Flight {
    pub alt_msl_ft: Option<f64>,
    pub alt_ind_ft: Option<f64>,
    pub ias_kt: Option<f64>,
    pub vs_fpm: Option<f64>,
    pub hdg_mag: Option<f64>,
    pub track_true: Option<f64>,
}

pub fn flight(s: &Sample) -> Flight {
    Flight {
        alt_msl_ft: s.num("PLANE ALTITUDE"),
        alt_ind_ft: s.num("INDICATED ALTITUDE"),
        ias_kt: s.num("AIRSPEED INDICATED").map(|v| v.max(0.0)),
        vs_fpm: s.num("VERTICAL SPEED"),
        hdg_mag: s.num("PLANE HEADING DEGREES MAGNETIC").map(norm360),
        track_true: s.num("GPS GROUND TRUE TRACK").map(norm360),
    }
}

/// The weight changes with every drop of fuel, hence its epsilon.
pub const CONFIG: &[Datum] = &[
    flag("BRAKE PARKING POSITION"),
    num("NUMBER OF ENGINES", "number", 0.0, 16.0),
    flag("ENG COMBUSTION:1"),
    flag("ENG COMBUSTION:2"),
    flag("ENG COMBUSTION:3"),
    flag("ENG COMBUSTION:4"),
    Datum {
        epsilon: 100.0,
        ..num("TOTAL WEIGHT", "pounds", 0.0, 2_000_000.0)
    },
];

#[derive(Clone, Debug, Default)]
pub struct Config {
    pub parking_brake: Option<bool>,
    pub engines_running: Option<bool>,
    pub weight_lb: Option<f64>,
}

pub fn config(s: &Sample) -> Config {
    // Without the count, every engine that answers matters.
    let engines = s
        .num("NUMBER OF ENGINES")
        .map_or(4, |n| n.min(4.0) as usize);
    let running: Vec<bool> = (1..=engines)
        .filter_map(|i| s.flag(&format!("ENG COMBUSTION:{i}")))
        .collect();
    Config {
        parking_brake: s.flag("BRAKE PARKING POSITION"),
        engines_running: (!running.is_empty()).then(|| running.contains(&true)),
        weight_lb: s.num("TOTAL WEIGHT").filter(|w| *w > 0.0),
    }
}

pub const ENVIRONMENT: &[Datum] = &[
    num("AMBIENT WIND VELOCITY", "knots", 0.0, 400.0),
    heading("AMBIENT WIND DIRECTION"),
    num("SEA LEVEL PRESSURE", "millibars", 800.0, 1_100.0),
    num("AMBIENT TEMPERATURE", "celsius", -120.0, 70.0),
    num("AMBIENT VISIBILITY", "meters", 0.0, 1_000_000.0),
    num("AMBIENT PRECIP STATE", "mask", 0.0, 65_535.0),
];

pub fn environment(s: &Sample) -> Environment {
    Environment {
        wind_kt: s.num("AMBIENT WIND VELOCITY"),
        wind_dir_true: s.num("AMBIENT WIND DIRECTION").map(norm360),
        qnh_hpa: s.num("SEA LEVEL PRESSURE"),
        temp_c: s.num("AMBIENT TEMPERATURE"),
        visibility_m: s.num("AMBIENT VISIBILITY"),
        // Bits: 2 none, 4 rain, 8 snow.
        precipitation: s
            .num("AMBIENT PRECIP STATE")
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

pub fn ident(s: &Sample) -> AircraftIdent {
    let text = |name| s.text(name).unwrap_or_default();
    AircraftIdent {
        title: text("TITLE"),
        atc_id: text("ATC ID"),
        airline: text("ATC AIRLINE"),
        flight_number: text("ATC FLIGHT NUMBER"),
        model: model(text("ATC MODEL")),
    }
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
    num("PLANE LATITUDE", "degrees", -90.0, 90.0),
    num("PLANE LONGITUDE", "degrees", -180.0, 180.0),
    altitude("PLANE ALTITUDE"),
    heading("PLANE HEADING DEGREES TRUE"),
    speed("GROUND VELOCITY"),
    flag("SIM ON GROUND"),
    flag("IS USER SIM"),
    string("ATC MODEL", 64),
];

/// The outer `None` is unusable data, the inner one the user's own aircraft, which is at `own`.
pub fn traffic(id: u32, s: &Sample, own: Option<LatLon>) -> Option<Option<TrafficTarget>> {
    let pos = place(s)?;
    let user = s
        .flag("IS USER SIM")
        // About 20 m: nothing else fits there.
        .unwrap_or_else(|| own.is_some_and(|o| distance_nm(o, pos) < 0.01));
    if user {
        return Some(None);
    }
    let gs_kt = s.num("GROUND VELOCITY").unwrap_or(0.0).max(0.0);
    Some(Some(TrafficTarget {
        id,
        pos,
        alt_ft: s.num("PLANE ALTITUDE")?,
        hdg_true: s.num("PLANE HEADING DEGREES TRUE").map_or(0.0, norm360),
        gs_kt,
        on_ground: s.flag("SIM ON GROUND").unwrap_or(gs_kt < TAXI_KT),
        kind: model(s.text("ATC MODEL").unwrap_or_default()),
    }))
}

/// Slower than this, an aeroplane is not flying.
pub const TAXI_KT: f64 = 40.0;

const COMS: u8 = 3;

const fn com_status(name: &'static str) -> Datum {
    num(name, "Enum", -1.0, 10.0)
}

/// The unit received is settled by [`frequency`], so any number passes here.
const fn com_frequency(name: &'static str) -> Datum {
    num(name, "Hz", 0.0, 1e9)
}

pub const RADIO: &[Datum] = &[
    flag("COM AVAILABLE:1"),
    com_status("COM STATUS:1"),
    com_frequency("COM ACTIVE FREQUENCY:1"),
    com_frequency("COM STANDBY FREQUENCY:1"),
    flag("COM RECEIVE:1"),
    com_status("COM SPACING MODE:1"),
    string("COM ACTIVE FREQ IDENT:1", 32),
    string("COM ACTIVE FREQ TYPE:1", 32),
    flag("COM AVAILABLE:2"),
    com_status("COM STATUS:2"),
    com_frequency("COM ACTIVE FREQUENCY:2"),
    com_frequency("COM STANDBY FREQUENCY:2"),
    flag("COM RECEIVE:2"),
    com_status("COM SPACING MODE:2"),
    string("COM ACTIVE FREQ IDENT:2", 32),
    string("COM ACTIVE FREQ TYPE:2", 32),
    flag("COM AVAILABLE:3"),
    com_status("COM STATUS:3"),
    com_frequency("COM ACTIVE FREQUENCY:3"),
    com_frequency("COM STANDBY FREQUENCY:3"),
    flag("COM RECEIVE:3"),
    com_status("COM SPACING MODE:3"),
    string("COM ACTIVE FREQ IDENT:3", 32),
    string("COM ACTIVE FREQ TYPE:3", 32),
    num("PILOT TRANSMITTER TYPE", "Enum", 0.0, 10.0),
    num("COM VOLUME", "percent over 100", 0.0, 1.0),
    flag("TRANSPONDER AVAILABLE"),
    num("TRANSPONDER CODE:1", "Bco16", 0.0, 65_535.0),
];

/// A frequency that is absent or outside the airband becomes 0, which no station uses.
pub fn radios(s: &Sample) -> Radios {
    // 0 to 2 are COM1 to COM3; 3 is TEL and 4 none.
    let transmitter = s.num("PILOT TRANSMITTER TYPE").map(|t| t as u8);
    let transmitter = transmitter.filter(|t| *t < COMS).map(|t| t + 1);
    let volume = s.num("COM VOLUME").map(|v| v as f32);
    let com = (1..=COMS)
        .map(|index| {
            let name = |what: &str| format!("COM {what}:{index}");
            let hz = |what| {
                let v = s.num(&name(what)).and_then(frequency);
                v.map_or(0, |(hz, _)| hz)
            };
            let active = hz("ACTIVE FREQUENCY");
            let available = s.flag(&name("AVAILABLE")).unwrap_or(active != 0);
            RadioState {
                index,
                available,
                status_ok: s.num(&name("STATUS")).map_or(available, |v| v == 0.0),
                active,
                standby: hz("STANDBY FREQUENCY"),
                receiving: s
                    .flag(&name("RECEIVE"))
                    .unwrap_or(transmitter == Some(index)),
                spacing_833: s.num(&name("SPACING MODE")) == Some(1.0),
                sim_ident: filled(s.text(&name("ACTIVE FREQ IDENT"))),
                sim_type: filled(s.text(&name("ACTIVE FREQ TYPE"))),
                volume,
            }
        })
        .collect();
    let code = s.num("TRANSPONDER CODE:1").and_then(from_bcd);
    Radios {
        com,
        transmitter,
        squawk: code.filter(|_| s.flag("TRANSPONDER AVAILABLE") != Some(false)),
    }
}

fn filled(s: Option<String>) -> Option<String> {
    s.filter(|s| !s.is_empty())
}

/// Frequency in Hz and the unit the simulator used, told by its magnitude; `None` outside the COM band.
// UNCONFIRMED: the pages give "Frequency BCD16" as the native unit and do not say that asking for Hz converts it.
pub fn frequency(v: f64) -> Option<(Hz, &'static str)> {
    let (hz, unit) = if (100.0..1_000.0).contains(&v) {
        (v * 1e6, "MHz")
    } else if (4_096.0..65_536.0).contains(&v) {
        // 0x1870 is 118.70; the third decimal, 2 or 5, is not sent.
        let bcd = v as u32;
        let khz = [12, 8, 4, 0].iter().try_fold(0, |n, shift| {
            let digit = bcd >> shift & 0xF;
            (digit <= 9).then_some(n * 10 + digit)
        })?;
        let dropped = if matches!(khz % 10, 2 | 7) { 5 } else { 0 };
        (f64::from(100_000 + khz * 10 + dropped) * 1e3, "BCD16")
    } else if (100_000.0..1_000_000.0).contains(&v) {
        (v * 1e3, "kHz")
    } else if (1e8..1e9).contains(&v) {
        (v, "Hz")
    } else {
        return None;
    };
    // Channel names step by 5 kHz, so rounding undoes 8.33 kHz carriers.
    let hz = (hz / 5_000.0).round() as Hz * 5_000;
    (118_000_000..137_000_000)
        .contains(&hz)
        .then_some((hz, unit))
}

/// 0x4271 -> 4271; `None` when a digit is not octal.
pub fn from_bcd(v: f64) -> Option<u16> {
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

    fn sample(fields: &'static [Datum], set: &[(&str, f64)]) -> Sample {
        let mut b = Vec::new();
        for d in fields {
            match d.kind {
                Kind::F64 | Kind::F32 | Kind::I32 => {
                    let v = set.iter().find(|s| s.0 == d.name).map_or(0.0, |s| s.1);
                    b.extend(v.to_le_bytes());
                }
                Kind::Str(n) => b.resize(b.len() + n, 0),
            }
        }
        let accepted = vec![false; fields.len()];
        assert!(Sample::read(fields, &accepted, &b[..b.len() - 1]).is_none());
        Sample::read(fields, &accepted, &b).unwrap()
    }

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
    fn frequencies_in_any_unit() {
        for (v, hz, unit) in [
            (118_700_000.0, 118_700_000, "Hz"),
            (120_804_992.0, 120_805_000, "Hz"),
            (118_008_333.0, 118_010_000, "Hz"),
            (118_700.0, 118_700_000, "kHz"),
            (118.7, 118_700_000, "MHz"),
            (136.975, 136_975_000, "MHz"),
            (f64::from(0x1870), 118_700_000, "BCD16"),
            // 124.725 and 121.775 lose the last digit.
            (f64::from(0x2472), 124_725_000, "BCD16"),
            (f64::from(0x2177), 121_775_000, "BCD16"),
        ] {
            assert_eq!(frequency(v), Some((hz, unit)), "{v}");
        }
        for v in [
            0.0,
            -5.0,
            1.0,
            110.3,
            137.0,
            f64::from(0x187A),
            f64::from(0x1030),
            110_300.0,
            243_000_000.0,
            1e300,
            f64::NAN,
        ] {
            assert_eq!(frequency(v), None, "{v}");
        }
    }

    #[test]
    fn models() {
        assert_eq!(model("TT:ATCCOM.AC_MODEL_A320.0.text".into()), "A320");
        assert_eq!(model("ZZ-DMO".into()), "ZZ-DMO");
    }

    #[test]
    fn impossible_values_are_absent() {
        let s = sample(
            POSITION,
            &[("GROUND VELOCITY", 900.0), ("PLANE LATITUDE", -30.0)],
        );
        let p = position(&s).unwrap();
        assert_eq!((p.gs_kt, p.alt_agl_ft), (None, Some(0.0)));
        assert_eq!(s.impossible(), ["GROUND VELOCITY"]);
        for lat in [f64::NAN, 91.0] {
            assert!(position(&sample(POSITION, &[("PLANE LATITUDE", lat)])).is_none());
        }
        let s = sample(FLIGHT, &[("PLANE ALTITUDE", 1e300)]);
        assert_eq!(flight(&s).alt_msl_ft, None);
        let s = sample(
            RADIO,
            &[
                ("PILOT TRANSMITTER TYPE", 65_536.0),
                ("COM AVAILABLE:1", 1.0),
                ("COM ACTIVE FREQUENCY:1", 1e300),
                ("COM STANDBY FREQUENCY:1", 121.9),
            ],
        );
        let r = radios(&s);
        assert_eq!(r.transmitter, None);
        assert_eq!((r.com[0].active, r.com[0].standby), (0, 121_900_000));
        assert_eq!(
            s.impossible(),
            ["COM ACTIVE FREQUENCY:1", "PILOT TRANSMITTER TYPE"]
        );
    }

    #[test]
    fn refused_variables_take_no_space() {
        let mut refused = vec![false; POSITION.len()];
        refused[5] = true;
        let b: Vec<u8> = [1.0, 2.0, 3.0, 4.0, 5.0]
            .iter()
            .flat_map(|v: &f64| v.to_le_bytes())
            .collect();
        let p = position(&Sample::read(POSITION, &refused, &b).unwrap()).unwrap();
        assert_eq!((p.on_ground, p.hdg_true), (None, Some(5.0)));
        let nothing = Sample::read(ENVIRONMENT, &[true; 6], &[]).unwrap();
        assert_eq!(environment(&nothing), Environment::default());
        let nothing = Sample::read(CONFIG, &[true; 7], &[]).unwrap();
        assert_eq!(config(&nothing).engines_running, None);
    }

    #[test]
    fn every_string_size_has_a_simconnect_type() {
        for g in [POSITION, FLIGHT, CONFIG, ENVIRONMENT, IDENT, TRAFFIC, RADIO] {
            assert!(g.iter().all(|d| d.kind.datatype() != 0));
        }
    }
}
