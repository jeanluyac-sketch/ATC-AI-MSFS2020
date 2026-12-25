//! Scripted stand-in for SimConnect.dll, used only by tests. All data is invented.
//!
//! It answers from the names the client registers, so a field out of order shows up as a wrong value.
//! It shares no structure with the client: packets are written byte by byte from the documentation.
//! Two extra exports drive it: `fake_command` (see `Fake::command`) and `fake_log`.
#![allow(unsafe_code)]

use std::collections::{BTreeMap, VecDeque};
use std::ffi::{CStr, c_char, c_void};
use std::sync::{Mutex, MutexGuard, PoisonError};

const S_OK: i32 = 0;
const E_FAIL: i32 = 0x8000_4005_u32 as i32;
const REMOTE_DISCONNECT: i32 = 0xC000_013C_u32 as i32;

static FAKE: Mutex<Fake> = Mutex::new(Fake::new());

enum Value {
    F64(f64),
    F32(f32),
    I32(i32),
    Str(&'static str, usize),
    /// Raw bytes cut or padded to the field size: may be unterminated or not UTF-8.
    Bytes(Vec<u8>, usize),
}
use Value::{Bytes, F32, F64, I32, Str};

/// Bytes of a packet being written.
#[derive(Default)]
struct Packet(Vec<u8>);

impl Packet {
    fn new(id: u32) -> Self {
        // The size is filled in by `done`.
        Packet::default().u32(0).u32(4).u32(id)
    }
    fn u32(mut self, v: u32) -> Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn f64(mut self, v: f64) -> Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn str(mut self, s: &str, n: usize) -> Self {
        let end = self.0.len() + n;
        self.0.extend(s.bytes().take(n - 1));
        self.0.resize(end, 0);
        self
    }
    fn value(mut self, v: Value) -> Self {
        match v {
            F64(v) => self.f64(v),
            F32(v) => {
                self.0.extend(v.to_le_bytes());
                self
            }
            I32(v) => self.u32(v as u32),
            Str(s, n) => self.str(s, n),
            Bytes(b, n) => self.bytes(&b, n),
        }
    }
    fn bytes(mut self, b: &[u8], n: usize) -> Self {
        let end = self.0.len() + n;
        self.0.extend(b.iter().take(n));
        self.0.resize(end, 0);
        self
    }
    fn done(mut self) -> Vec<u8> {
        let n = (self.0.len() as u32).to_le_bytes();
        self.0[..4].copy_from_slice(&n);
        self.0
    }
}

struct Fake {
    down: bool,
    dropped: bool,
    sent: u32,
    queue: VecDeque<Vec<u8>>,
    /// The packet handed out last; the client may read it until the next call.
    current: Vec<u8>,
    data: BTreeMap<u32, Vec<(String, u32)>>,
    facilities: BTreeMap<u32, Vec<String>>,
    periodic: BTreeMap<u32, u32>,
    subscribed: BTreeMap<String, u32>,
    mapped: BTreeMap<u32, String>,
    vars: BTreeMap<String, f64>,
    plan: String,
    log: Vec<String>,
    script: Script,
}

/// Hostile behaviour asked for by the acceptance tests; survives a reconnection.
#[derive(Default)]
struct Script {
    /// Function (or `*`) -> SIMCONNECT_EXCEPTION it answers with instead of data.
    except: BTreeMap<String, u32>,
    /// Functions (or `*`) that return E_FAIL.
    fail: Vec<String>,
    /// Functions that succeed and answer nothing.
    mute: Vec<String>,
    /// Data definition names the simulator does not recognise.
    reject: Vec<String>,
    /// Facility node -> rows sent.
    rows: BTreeMap<String, u32>,
    /// `AIRPORT.N_*` field -> count announced.
    announce: BTreeMap<String, i32>,
    /// Variable, `NODE.FIELD` or `APP` -> raw text.
    text: BTreeMap<String, Vec<u8>>,
}

impl Fake {
    const fn new() -> Self {
        Fake {
            down: false,
            dropped: false,
            sent: 0,
            queue: VecDeque::new(),
            current: Vec::new(),
            data: BTreeMap::new(),
            facilities: BTreeMap::new(),
            periodic: BTreeMap::new(),
            subscribed: BTreeMap::new(),
            mapped: BTreeMap::new(),
            vars: BTreeMap::new(),
            plan: String::new(),
            log: Vec::new(),
            script: Script {
                except: BTreeMap::new(),
                fail: Vec::new(),
                mute: Vec::new(),
                reject: Vec::new(),
                rows: BTreeMap::new(),
                announce: BTreeMap::new(),
                text: BTreeMap::new(),
            },
        }
    }

    /// `down`, `up`: the simulator is closed or running. `quit`, `drop`: the two ways to lose it.
    /// `tick`: sends every periodic group. `set <var>=<value>`, `plan <path>`.
    /// `event <name>=<data>`, `file <name>=<path>`: system events. `bad`: malformed packets.
    fn command(&mut self, line: &str) {
        let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
        let (key, value) = rest.split_once('=').unwrap_or((rest, ""));
        match verb {
            "down" => self.down = true,
            "up" => self.down = false,
            "drop" => self.dropped = true,
            "quit" => self.queue.push_back(Packet::new(3).done()),
            "tick" => {
                for (request, define) in self.periodic.clone() {
                    self.send_data(request, define);
                }
            }
            "set" => {
                self.vars
                    .insert(key.to_owned(), value.parse().unwrap_or(f64::NAN));
            }
            "plan" => self.plan = rest.to_owned(),
            "event" | "file" => {
                if key == "Sim" {
                    self.vars
                        .insert("SIM STATE".into(), value.parse().unwrap_or(1.0));
                }
                let Some(&event) = self.subscribed.get(key) else {
                    return self.log.push(format!("not subscribed: {key}"));
                };
                self.queue.push_back(if verb == "event" {
                    system_event(4, event, value.parse().unwrap_or(0)).done()
                } else {
                    system_event(6, event, 0).str(value, 260).u32(0).done()
                });
            }
            "bad" => {
                let whole = Packet::new(8)
                    .u32(1)
                    .u32(0)
                    .u32(1)
                    .u32(0)
                    .u32(1)
                    .u32(1)
                    .u32(6);
                // The buffer is shorter than the size it announces.
                let mut cut = whole.done();
                cut[0] = 200;
                self.queue.push_back(cut);
                // Consistent size, data missing.
                self.queue
                    .push_back(Packet::new(8).u32(1).u32(0).u32(1).done());
                self.queue
                    .push_back(object_header(8, 1, 1, 0, 1).f64(1.0).done());
                // Not even a header.
                self.queue.push_back(vec![1, 2, 3]);
                // A list with fewer rows than announced.
                self.queue
                    .push_back(Packet::new(18).u32(8).u32(u32::MAX).u32(0).u32(1).done());
                // Sizes smaller than the header.
                let mut tiny = Packet::new(4).done();
                tiny[0] = 0;
                self.queue.push_back(tiny);
            }
            // Acceptance tests.
            "raw" => self.queue.push_back(unhex(rest)),
            "except" => {
                self.script
                    .except
                    .insert(key.to_owned(), value.parse().unwrap_or(1));
            }
            "fail" => self.script.fail.push(rest.to_owned()),
            "mute" => self.script.mute.push(rest.to_owned()),
            "reject" => self.script.reject.push(rest.to_owned()),
            "rows" => {
                self.script
                    .rows
                    .insert(key.to_owned(), value.parse().unwrap_or(0));
            }
            "announce" => {
                self.script
                    .announce
                    .insert(key.to_owned(), value.parse().unwrap_or(0));
            }
            "text" => {
                self.script.text.insert(key.to_owned(), unhex(value));
            }
            "heal" => self.script = Script::default(),
            _ => self.log.push(format!("unknown command: {line}")),
        }
    }

    fn listed(list: &[String], function: &str) -> bool {
        list.iter().any(|f| f == function || f == "*")
    }

    /// The result of a call, and whether it goes on to answer.
    fn call(&mut self, function: &str) -> (i32, bool) {
        if Self::listed(&self.script.fail, function) || self.dropped || self.down {
            return (E_FAIL, false);
        }
        let except = &self.script.except;
        if let Some(&code) = except.get(function).or_else(|| except.get("*")) {
            let p = Packet::new(1).u32(code).u32(self.sent).u32(1).done();
            self.queue.push_back(p);
            return (S_OK, false);
        }
        (S_OK, !Self::listed(&self.script.mute, function))
    }

    fn open(&mut self) {
        let mut vars = std::mem::take(&mut self.vars);
        // A new simulator is running, as the "Sim" subscription will say.
        vars.remove("SIM STATE");
        let (plan, log) = (
            std::mem::take(&mut self.plan),
            std::mem::take(&mut self.log),
        );
        let script = std::mem::take(&mut self.script);
        *self = Fake {
            vars,
            plan,
            log,
            script,
            ..Fake::new()
        };
        if Self::listed(&self.script.mute, "open") {
            return;
        }
        let app = self.script.text.get("APP").map_or(&b"KittyHawk"[..], |v| v);
        let mut p = Packet::new(2).bytes(app, 256);
        for v in [11, 0, 62651, 3, 11, 0, 62651, 3, 0, 0] {
            p = p.u32(v);
        }
        self.queue.push_back(p.done());
    }

    fn var(&self, name: &str) -> f64 {
        if let Some(v) = self.vars.get(name) {
            return *v;
        }
        match name {
            "PLANE LATITUDE" => -30.0,
            "PLANE LONGITUDE" => -20.0,
            "PLANE ALTITUDE" => 300.0,
            "INDICATED ALTITUDE" => 310.0,
            "PLANE ALT ABOVE GROUND" => 5.0,
            "GROUND VELOCITY" => 12.0,
            "AIRSPEED INDICATED" => 14.0,
            "VERTICAL SPEED" => -60.0,
            "PLANE HEADING DEGREES TRUE" => 90.0,
            "PLANE HEADING DEGREES MAGNETIC" => 110.0,
            "GPS GROUND TRUE TRACK" => 91.0,
            "SIM ON GROUND" => 1.0,
            "NUMBER OF ENGINES" => 1.0,
            "ENG COMBUSTION:1" => 1.0,
            "TOTAL WEIGHT" => 2500.0,
            "AMBIENT WIND VELOCITY" => 8.0,
            "AMBIENT WIND DIRECTION" => 120.0,
            "SEA LEVEL PRESSURE" => 1018.0,
            "AMBIENT TEMPERATURE" => 21.0,
            "AMBIENT VISIBILITY" => 9999.0,
            "AMBIENT PRECIP STATE" => 4.0,
            "COM AVAILABLE:1" | "COM AVAILABLE:2" => 1.0,
            "COM STATUS:3" => 1.0,
            "COM ACTIVE FREQUENCY:1" => 118_700_000.0,
            "COM STANDBY FREQUENCY:1" => 121_900_000.0,
            "COM ACTIVE FREQUENCY:2" => 120_804_992.0,
            "COM STANDBY FREQUENCY:2" => 122_800_000.0,
            "COM RECEIVE:1" => 1.0,
            "COM SPACING MODE:2" => 1.0,
            "PILOT TRANSMITTER TYPE" => 0.0,
            "COM VOLUME" => 0.5,
            "TRANSPONDER AVAILABLE" => 1.0,
            "TRANSPONDER CODE:1" => f64::from(0x4271),
            _ => 0.0,
        }
    }

    fn data_packet(
        &self,
        id: u32,
        request: u32,
        object: u32,
        entry: (u32, u32),
        define: u32,
    ) -> Vec<u8> {
        let mut p = object_header(id, request, object, entry.0, entry.1);
        for (name, datatype) in self.data.get(&define).into_iter().flatten() {
            let user = object == 1;
            p = match datatype {
                4 if name == "IS USER SIM" => p.f64(f64::from(u8::from(user))),
                4 if name == "PLANE LATITUDE" && !user => p.f64(-30.05),
                4 => p.f64(self.var(name)),
                5..=8 => {
                    let size = [8, 32, 64, 128][*datatype as usize - 5];
                    match self.script.text.get(name) {
                        Some(raw) => p.bytes(raw, size),
                        None => p.str(string_var(name), size),
                    }
                }
                // Forces a size error in the client.
                _ => p,
            };
        }
        p.done()
    }

    fn send_data(&mut self, request: u32, define: u32) {
        let p = self.data_packet(8, request, 1, (1, 1), define);
        self.queue.push_back(p);
    }

    fn send_facility(&mut self, define: u32, request: u32, icao: &str) {
        // ZZPP announces one taxi point more than it sends.
        // ZZGG is whatever the script says.
        if !["ZZAA", "ZZPP", "ZZGG"].contains(&icao) {
            let p = Packet::new(1).u32(1).u32(self.sent).u32(4).done();
            return self.queue.push_back(p);
        }
        let Some(lines) = self.facilities.get(&define).cloned() else {
            // UNRECOGNIZED_ID: nothing of the definition was accepted.
            let p = Packet::new(1).u32(3).u32(self.sent).u32(2).done();
            return self.queue.push_back(p);
        };
        let mut unique = 100;
        self.send_node(&lines, request, (0, 0), &mut unique, icao);
        self.queue.push_back(Packet::new(29).u32(request).done());
    }

    fn announced(&self, node: &str, field: &str) -> Option<i32> {
        if node != "AIRPORT" {
            return None;
        }
        if let Some(&n) = self.script.announce.get(field) {
            return Some(n);
        }
        let child = match field {
            "N_RUNWAYS" => "RUNWAY",
            "N_STARTS" => "START",
            "N_FREQUENCIES" => "FREQUENCY",
            "N_TAXI_POINTS" => "TAXI_POINT",
            "N_TAXI_PARKINGS" => "TAXI_PARKING",
            "N_TAXI_PATHS" => "TAXI_PATH",
            "N_TAXI_NAMES" => "TAXI_NAME",
            "N_DEPARTURES" => "DEPARTURE",
            "N_ARRIVALS" => "ARRIVAL",
            "N_APPROACHES" => "APPROACH",
            _ => return None,
        };
        self.script.rows.get(child).map(|&n| n as i32)
    }

    /// `lines` starts at an OPEN; sends its rows and those of its children.
    /// `parent` is the unique id and the row number of the parent.
    fn send_node(
        &mut self,
        lines: &[String],
        request: u32,
        parent: (u32, u32),
        unique: &mut u32,
        icao: &str,
    ) {
        let node = lines[0].trim_start_matches("OPEN ").to_owned();
        let count = match self.script.rows.get(&node) {
            Some(&n) => n,
            None => rows(&node, &parent),
        };
        for row in 0..count {
            *unique += 1;
            let me = *unique;
            let mut p = Packet::new(28)
                .u32(request)
                .u32(me)
                .u32(parent.0)
                .u32(code(&node))
                .u32(u32::from(node != "AIRPORT"))
                .u32(row)
                .u32(count);
            let mut children = Vec::new();
            let mut i = 1;
            while i + 1 < lines.len() {
                if let Some(child) = lines[i].strip_prefix("OPEN ") {
                    let close = format!("CLOSE {child}");
                    let len = lines[i..].iter().position(|l| *l == close).unwrap() + 1;
                    children.push(i..i + len);
                    i += len;
                } else {
                    let value = field(&node, row, &lines[i], icao);
                    let value = match (self.script.text.get(&format!("{node}.{}", lines[i])), value)
                    {
                        (Some(raw), Str(_, n) | Bytes(_, n)) => Bytes(raw.clone(), n),
                        (_, value) => self.announced(&node, &lines[i]).map_or(value, I32),
                    };
                    p = p.value(value);
                    i += 1;
                }
            }
            self.queue.push_back(p.done());
            for c in children {
                self.send_node(&lines[c], request, (me, code(&node)), unique, icao);
            }
        }
    }
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2)
        .filter_map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok())
        .collect()
}

fn system_event(id: u32, event: u32, data: u32) -> Packet {
    Packet::new(id).u32(u32::MAX).u32(event).u32(data)
}

fn object_header(id: u32, request: u32, object: u32, entry: u32, out_of: u32) -> Packet {
    Packet::new(id)
        .u32(request)
        .u32(object)
        .u32(request)
        .u32(0)
        .u32(entry)
        .u32(out_of)
        .u32(0)
}

fn string_var(name: &str) -> &'static str {
    match name {
        "TITLE" => "Aeronave de Teste",
        "ATC ID" => "ZZ-TST",
        "ATC MODEL" => "TT:ATCCOM.AC_MODEL_C172.0.text",
        "ATC FLIGHT NUMBER" => "123",
        "COM ACTIVE FREQ IDENT:1" => "ZZAA",
        "COM ACTIVE FREQ TYPE:1" => "TWR",
        _ => "",
    }
}

fn code(node: &str) -> u32 {
    const NAMES: [&str; 18] = [
        "AIRPORT",
        "RUNWAY",
        "START",
        "FREQUENCY",
        "HELIPAD",
        "APPROACH",
        "APPROACH_TRANSITION",
        "APPROACH_LEG",
        "FINAL_APPROACH_LEG",
        "MISSED_APPROACH_LEG",
        "DEPARTURE",
        "ARRIVAL",
        "RUNWAY_TRANSITION",
        "ENROUTE_TRANSITION",
        "TAXI_POINT",
        "TAXI_PARKING",
        "TAXI_PATH",
        "TAXI_NAME",
    ];
    NAMES.iter().position(|n| *n == node).unwrap() as u32
}

fn rows(node: &str, parent: &(u32, u32)) -> u32 {
    match node {
        "START" | "FREQUENCY" | "TAXI_PARKING" | "TAXI_NAME" | "FINAL_APPROACH_LEG" => 2,
        "TAXI_POINT" | "TAXI_PATH" => 3,
        // The arrival has fixes only in its runway transition.
        "APPROACH_LEG" if parent.1 == code("ARRIVAL") => 0,
        "APPROACH_LEG" => 2,
        _ => 1,
    }
}

fn field(node: &str, row: u32, name: &str, icao: &str) -> Value {
    let n = row as i32;
    match (node, name) {
        (_, "LATITUDE") => F64(-30.0),
        (_, "LONGITUDE") => F64(-20.0),
        ("AIRPORT", "ALTITUDE") => F64(91.44),
        ("AIRPORT", "MAGVAR") => F32(-20.0),
        ("AIRPORT", "NAME64") => Str("Aeroporto de Teste", 64),
        ("AIRPORT", "ICAO") => Str("ZZAA", 8),
        ("AIRPORT", "REGION") => Str("ZZ", 8),
        ("AIRPORT", "TOWER_LATITUDE") => F64(-30.001),
        ("AIRPORT", "TOWER_LONGITUDE") => F64(-20.001),
        ("AIRPORT", "N_TAXI_POINTS") if icao == "ZZPP" => I32(4),
        ("AIRPORT", "N_TAXI_POINTS" | "N_TAXI_PATHS") => I32(3),
        ("AIRPORT", "N_RUNWAYS" | "N_DEPARTURES" | "N_ARRIVALS" | "N_APPROACHES") => I32(1),
        ("AIRPORT", "N_STARTS" | "N_FREQUENCIES" | "N_TAXI_PARKINGS" | "N_TAXI_NAMES") => I32(2),
        ("RUNWAY", "HEADING") => F32(90.0),
        ("RUNWAY", "LENGTH") => F32(2000.0),
        ("RUNWAY", "WIDTH") => F32(45.0),
        ("RUNWAY", "PATTERN_ALTITUDE") => F32(0.0),
        ("RUNWAY", "SURFACE") => I32(4),
        ("RUNWAY", "PRIMARY_NUMBER") => I32(9),
        ("RUNWAY", "SECONDARY_NUMBER") => I32(27),
        ("RUNWAY", "PRIMARY_DESIGNATOR" | "SECONDARY_DESIGNATOR") => I32(0),
        ("RUNWAY", "PRIMARY_ILS_ICAO") => Str("ITST", 8),
        ("RUNWAY", "SECONDARY_ILS_ICAO") => Str("", 8),
        ("START", "HEADING") => F32(90.0 + 180.0 * row as f32),
        ("START", "NUMBER") => I32(9 + 18 * n),
        ("START", "DESIGNATOR") => I32(0),
        ("START", "TYPE") => I32(1),
        ("FREQUENCY", "TYPE") => I32(5 + n),
        ("FREQUENCY", "FREQUENCY") => I32(121_900_000 - 3_200_000 * n),
        ("FREQUENCY", "NAME") => Str("TESTE", 64),
        ("TAXI_POINT", "TYPE") => I32(1 + n % 2),
        ("TAXI_POINT", "ORIENTATION") => I32(0),
        (_, "BIAS_X") => F32(10.0 * row as f32),
        (_, "BIAS_Z") => F32(-5.0),
        ("TAXI_PARKING", "TYPE") => I32(9),
        ("TAXI_PARKING", "NAME") => I32(12),
        ("TAXI_PARKING", "SUFFIX") => I32(0),
        ("TAXI_PARKING", "NUMBER") => I32(n + 1),
        ("TAXI_PARKING", "HEADING") => F32(180.0),
        ("TAXI_PARKING", "RADIUS") => F32(18.0),
        ("TAXI_PATH", "TYPE") => I32(1),
        ("TAXI_PATH", "WIDTH") => F32(23.0),
        ("TAXI_PATH", "WEIGHT") => I32(100_000),
        ("TAXI_PATH", "RUNWAY_NUMBER" | "RUNWAY_DESIGNATOR") => I32(0),
        ("TAXI_PATH", "START") => I32(n),
        ("TAXI_PATH", "END") => I32((n + 1) % 3),
        ("TAXI_PATH", "NAME_INDEX") => I32(1),
        ("TAXI_NAME", "NAME") => Str(["", "A"][row as usize % 2], 32),
        ("APPROACH", "TYPE") => I32(4),
        ("APPROACH", "SUFFIX") => I32(i32::from(b'Z')),
        ("APPROACH" | "RUNWAY_TRANSITION", "RUNWAY_NUMBER") => I32(9),
        ("APPROACH" | "RUNWAY_TRANSITION", "RUNWAY_DESIGNATOR") => I32(0),
        ("APPROACH", "FAF_ALTITUDE") => F32(609.6),
        ("DEPARTURE", "NAME") => Str("TSTE1A", 8),
        ("ARRIVAL", "NAME") => Str("TSTE2B", 8),
        (_, "FIX_ICAO") => Str(["FIXAA", "FIXBB"][row as usize % 2], 8),
        _ => panic!("undocumented field {node}.{name}"),
    }
}

fn fake() -> MutexGuard<'static, Fake> {
    let mut f = FAKE.lock().unwrap_or_else(PoisonError::into_inner);
    f.sent += 1;
    f
}

/// # Safety
/// `s` is null or a NUL-terminated string.
unsafe fn string(s: *const c_char) -> String {
    if s.is_null() {
        return String::new();
    }
    // SAFETY: guaranteed by the caller.
    unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned()
}

/// Declares exports with the documented signatures, minus the handle, which every function ignores.
macro_rules! export {
    ($($name:ident($($arg:ident: $t:ty),*) $body:expr;)*) => { $(
        /// # Safety
        /// Pointers follow the SimConnect documentation.
        // SAFETY: the name exists in no other library of the test process.
        #[unsafe(no_mangle)]
        pub unsafe extern "system" fn $name(_h: *mut c_void, $($arg: $t),*) -> i32 {
            // SAFETY: the client passes valid strings and out pointers.
            #[allow(unused_unsafe)]
            unsafe { $body }
        }
    )* };
}

/// # Safety
/// `out` is a valid out pointer.
// SAFETY: the name exists in no other library of the test process.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn SimConnect_Open(
    out: *mut *mut c_void,
    _name: *const c_char,
    _window: *mut c_void,
    _message: u32,
    _event: *mut c_void,
    _config: u32,
) -> i32 {
    let mut f = fake();
    f.log.push("open".into());
    if f.down {
        return E_FAIL;
    }
    f.open();
    // SAFETY: guaranteed by the caller; the handle is a tag that is never dereferenced.
    unsafe { *out = std::ptr::dangling_mut() };
    S_OK
}

export! {
    SimConnect_Close() {
        fake().log.push("close".into());
        S_OK
    };
    SimConnect_GetNextDispatch(data: *mut *const u8, len: *mut u32) {
        let mut f = fake();
        match f.queue.pop_front() {
            Some(p) => {
                f.current = p;
                *data = f.current.as_ptr();
                *len = f.current.len() as u32;
                S_OK
            }
            None if f.dropped => REMOTE_DISCONNECT,
            None => E_FAIL,
        }
    };
    SimConnect_GetLastSentPacketID(id: *mut u32) {
        let mut f = fake();
        // This call sends nothing.
        f.sent -= 1;
        *id = f.sent;
        S_OK
    };
    SimConnect_AddToDataDefinition(define: u32, name: *const c_char, unit: *const c_char, datatype: u32, _epsilon: f32, _datum: u32) {
        let mut f = fake();
        assert_eq!(unit.is_null(), datatype >= 5);
        let name = string(name);
        let (hr, ok) = f.call("add_datum");
        if f.script.reject.contains(&name) {
            // NAME_UNRECOGNIZED: the datum does not enter the definition.
            let p = Packet::new(1).u32(7).u32(f.sent).u32(2).done();
            f.queue.push_back(p);
        } else if ok {
            f.data.entry(define).or_default().push((name, datatype));
        }
        hr
    };
    SimConnect_RequestDataOnSimObject(request: u32, define: u32, _object: u32, period: u32, _flags: u32, _origin: u32, interval: u32, _limit: u32) {
        let mut f = fake();
        f.log.push(format!("data {request} period={period} interval={interval}"));
        let (hr, ok) = f.call("request_data");
        if ok {
            if period > 1 {
                f.periodic.insert(request, define);
            }
            f.send_data(request, define);
        }
        hr
    };
    SimConnect_RequestDataOnSimObjectType(request: u32, define: u32, radius: u32, kind: u32) {
        let mut f = fake();
        f.log.push(format!("around {radius} {kind}"));
        let (hr, ok) = f.call("request_around");
        if ok {
            for (entry, object) in [(1, 1), (2, 77)] {
                let p = f.data_packet(9, request, object, (entry, 2), define);
                f.queue.push_back(p);
            }
        }
        hr
    };
    SimConnect_SubscribeToSystemEvent(event: u32, name: *const c_char) {
        let mut f = fake();
        let name = string(name);
        // These two report their state at once.
        let state = match name.as_str() {
            "Sim" => Some(1),
            "Pause_EX1" => Some(0),
            _ => None,
        };
        let (hr, ok) = f.call("subscribe");
        if ok {
            if let Some(v) = state {
                f.queue.push_back(system_event(4, event, v).done());
            }
            f.subscribed.insert(name, event);
        }
        hr
    };
    SimConnect_RequestSystemState(request: u32, name: *const c_char) {
        let mut f = fake();
        let plan = if string(name) == "FlightPlan" { f.plan.clone() } else { String::new() };
        let running = f.vars.get("SIM STATE").map_or(1, |v| *v as u32);
        let (hr, ok) = f.call("request_state");
        if ok {
            f.queue.push_back(Packet::new(15).u32(request).u32(running).u32(0).str(&plan, 260).done());
        }
        hr
    };
    SimConnect_MapClientEventToSimEvent(event: u32, name: *const c_char) {
        let mut f = fake();
        let (hr, ok) = f.call("map_event");
        if ok {
            f.mapped.insert(event, string(name));
        }
        hr
    };
    SimConnect_TransmitClientEvent(object: u32, event: u32, value: u32, group: u32, flags: u32) {
        let mut f = fake();
        let name = f.mapped.get(&event).cloned().unwrap_or_default();
        f.log.push(format!("transmit {name} {value} object={object} group={group} flags={flags}"));
        f.call("transmit").0
    };
    SimConnect_RequestFacilitesList(kind: u32, request: u32) {
        let mut f = fake();
        assert_eq!(kind, 0);
        let (hr, ok) = f.call("request_list");
        if !ok {
            return hr;
        }
        for (packet, rows) in [&["ZZBB", "ZZAA"][..], &["ZZAA"][..]].iter().enumerate() {
            let mut p = Packet::new(18).u32(request).u32(rows.len() as u32).u32(packet as u32).u32(2);
            for icao in *rows {
                p = p.str(icao, 6).str("ZZ", 3).f64(-30.0).f64(-20.0).f64(304.8);
            }
            f.queue.push_back(p.done());
        }
        hr
    };
    SimConnect_AddToFacilityDefinition(define: u32, field: *const c_char) {
        let mut f = fake();
        let (hr, ok) = f.call("add_facility");
        if ok {
            f.facilities.entry(define).or_default().push(string(field));
        }
        hr
    };
    SimConnect_RequestFacilityData(define: u32, request: u32, icao: *const c_char, _region: *const c_char) {
        let mut f = fake();
        let icao = string(icao);
        f.log.push(format!("airport {icao} {define}"));
        let (hr, ok) = f.call("request_facility");
        if ok {
            f.send_facility(define, request, &icao);
        }
        hr
    };
}

/// Runs one line of the script.
///
/// # Safety
/// `line` is a NUL-terminated string.
// SAFETY: the name exists in no other library of the test process.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn fake_command(line: *const c_char) {
    // SAFETY: guaranteed by the caller.
    let line = unsafe { string(line) };
    fake().command(&line);
}

/// Copies the log, one call per line, and returns its full length.
///
/// # Safety
/// `out` has room for `capacity` bytes.
// SAFETY: the name exists in no other library of the test process.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn fake_log(out: *mut u8, capacity: usize) -> usize {
    let log = fake().log.join("\n");
    let n = log.len().min(capacity);
    // SAFETY: at most `capacity` bytes go to a buffer the caller owns.
    unsafe { std::ptr::copy_nonoverlapping(log.as_ptr(), out, n) };
    log.len()
}
