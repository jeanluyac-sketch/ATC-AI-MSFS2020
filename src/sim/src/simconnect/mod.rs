//! MSFS 2020 through SimConnect (doc 03). Everything happens inside [`SimLink::poll`]: no thread, no waiting.

mod airport;
mod data;
#[allow(unsafe_code)]
mod ffi;
mod pln;

use std::collections::VecDeque;
use std::env;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use atc_contracts::geo::LatLon;
use atc_contracts::guard::{ApprovedCommand, SimCommand};
use atc_contracts::sim::{
    AircraftIdent, AircraftState, AirportRef, Environment, FlightPlan, SimEvent, SimLink,
    TrafficTarget,
};

use airport::Reader;
use data::{Config, Datum, Flight, Position};
use ffi::{
    Api, Conn, FacilityKind, Next, RecvEvent, RecvEventFilename, RecvException, RecvFacilitiesList,
    RecvFacilityDataEnd, RecvOpen, RecvSimobjectData, RecvSystemState, SendFailed, read, recv_id,
};
pub use pln::{MAX_PLN_BYTES, parse_pln};

/// Seconds between connection attempts.
const RETRY_S: f64 = 5.0;
/// Seconds the simulator has to answer an accepted connection.
const OPEN_TIMEOUT_S: f64 = 30.0;
/// Packets handled per poll, so that a burst never holds the caller.
const POLL_BUDGET: usize = 500;
/// `1sec` events without any position before the connection is considered dead.
// UNCONFIRMED: no measured value exists (doc 03 §3.2.2).
const SILENT_PULSES: u32 = 30;
/// Seconds without packets before asking something just to see whether the call fails.
const PROBE_AFTER_S: f64 = 15.0;
const FACILITY_TIMEOUT_S: f64 = 20.0;
const LIST_TIMEOUT_S: f64 = 30.0;
const MAX_AIRPORTS: usize = 200_000;
const MAX_QUEUE: usize = 64;
const TRAFFIC_PERIOD_S: f64 = 3.0;
/// 40 NM; SimConnect accepts up to 200 km.
const TRAFFIC_RADIUS_M: u32 = 74_080;
/// On the ground and close to it the position comes several times per second (D03-01).
const FAST_BELOW_FT: f64 = 1_000.0;
const SLOW_ABOVE_FT: f64 = 1_200.0;
/// Frames skipped between fast samples, and the shortest time between two events.
// shortcut: gives 4 to 6 Hz from 20 fps up, use the 6Hz system event if the measured rate is too low.
const FAST_INTERVAL: u32 = 4;
const FAST_MIN_S: f64 = 0.15;
/// `SECOND` periods skipped between weather samples: one every 5 s.
const ENVIRONMENT_INTERVAL: u32 = 4;

/// Definition and request ids; they are the same number for aircraft data.
mod id {
    pub const POSITION: u32 = 1;
    pub const FLIGHT: u32 = 2;
    pub const CONFIG: u32 = 3;
    pub const ENVIRONMENT: u32 = 4;
    pub const IDENT: u32 = 5;
    pub const RADIO: u32 = 6;
    pub const TRAFFIC: u32 = 7;
    pub const AIRPORT_LIST: u32 = 8;
    pub const FLIGHT_PLAN: u32 = 9;
    pub const SIM_STATE: u32 = 10;
    /// Facility definitions: one per section.
    pub const FACILITY: u32 = 20;
    /// Facility requests: a new number each time, so late answers are recognised.
    pub const FACILITY_REQUEST: u32 = 1_000;
}

const GROUPS: [(u32, &[Datum]); 7] = [
    (id::POSITION, data::POSITION),
    (id::FLIGHT, data::FLIGHT),
    (id::CONFIG, data::CONFIG),
    (id::ENVIRONMENT, data::ENVIRONMENT),
    (id::IDENT, data::IDENT),
    (id::RADIO, data::RADIO),
    (id::TRAFFIC, data::TRAFFIC),
];

/// Names from SimConnect_SubscribeToSystemEvent.htm.
#[derive(Clone, Copy, PartialEq)]
enum Sys {
    Second,
    Sim,
    SimStart,
    SimStop,
    Pause,
    AircraftLoaded,
    FlightLoaded,
    PlanActivated,
    Crashed,
}

const SYSTEM_EVENTS: [(Sys, &str); 9] = [
    (Sys::Second, "1sec"),
    (Sys::Sim, "Sim"),
    (Sys::SimStart, "SimStart"),
    (Sys::SimStop, "SimStop"),
    (Sys::Pause, "Pause_EX1"),
    (Sys::AircraftLoaded, "AircraftLoaded"),
    (Sys::FlightLoaded, "FlightLoaded"),
    (Sys::PlanActivated, "FlightPlanActivated"),
    (Sys::Crashed, "Crashed"),
];

/// The only events this program can send. Names from Aircraft_Radio_Navigation_Events.htm; COM1 to COM3 are consecutive.
const COMMAND_EVENTS: [&str; 12] = [
    "COM_RADIO_SET_HZ",
    "COM2_RADIO_SET_HZ",
    "COM3_RADIO_SET_HZ",
    "COM_STBY_RADIO_SET_HZ",
    "COM2_STBY_RADIO_SET_HZ",
    "COM3_STBY_RADIO_SET_HZ",
    "COM1_RADIO_SWAP",
    "COM2_RADIO_SWAP",
    "COM3_RADIO_SWAP",
    "PILOT_TRANSMITTER_SET",
    "XPNDR_SET",
    "XPNDR_IDENT_ON",
];
/// Client event id of `COMMAND_EVENTS[0]`; system events start at 0.
const COMMAND_BASE: u32 = 100;

/// Problems counted since the DLL was loaded, for diagnostics.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Packets dropped because their size or content was invalid.
    pub discarded: u64,
    /// Errors reported by the simulator about our requests.
    pub exceptions: u64,
    /// SIMCONNECT_EXCEPTION and parameter index of the last one.
    pub last_exception: Option<(u32, u32)>,
    pub last_plan_error: Option<String>,
}

/// Connection to MSFS 2020; reconnects by itself.
pub struct MsfsLink {
    api: Arc<Api>,
    session: Option<Session>,
    next_try: f64,
    /// Set by errors that retrying cannot solve.
    stopped: bool,
    queue: VecDeque<String>,
    buf: Vec<u8>,
    stats: Stats,
}

impl MsfsLink {
    /// Loads SimConnect.dll from `path`, the program folder or the SDK, in this order.
    /// The simulator does not have to be running: [`SimLink::poll`] connects when it appears.
    pub fn open(path: Option<&Path>) -> Result<MsfsLink, String> {
        const DLL: &str = "SimConnect.dll";
        let exe = env::current_exe().ok();
        let sdk = env::var_os("MSFS_SDK").map(PathBuf::from);
        let candidates = [
            path.and_then(|p| std::path::absolute(p).ok()),
            exe.and_then(|e| Some(e.parent()?.join(DLL))),
            sdk.filter(|s| s.is_absolute())
                .map(|s| s.join("SimConnect SDK").join("lib").join(DLL)),
        ];
        let found = candidates
            .into_iter()
            .flatten()
            .find(|p| p.is_file())
            .ok_or(
                "SimConnect.dll não encontrada: indique o arquivo nas configurações, \
                 copie-o para a pasta do programa ou instale o SDK do MSFS 2020",
            )?;
        Ok(MsfsLink {
            api: Api::load(&found)?,
            session: None,
            next_try: f64::NEG_INFINITY,
            stopped: false,
            queue: VecDeque::new(),
            buf: Vec::new(),
            stats: Stats::default(),
        })
    }

    pub fn stats(&self) -> &Stats {
        &self.stats
    }
}

impl SimLink for MsfsLink {
    fn poll(&mut self, now: f64, out: &mut Vec<SimEvent>) {
        if self.stopped {
            return;
        }
        if self.session.is_none() {
            if now < self.next_try {
                return;
            }
            self.next_try = now + RETRY_S;
            self.session = Conn::open(&self.api).map(|c| Session::new(c, now));
        }
        let Some(session) = &mut self.session else {
            return;
        };
        let result = session.pump(now, &mut self.buf, &mut self.queue, &mut self.stats, out);
        let Err(end) = result else { return };
        let was_open = session.build.is_some();
        // The interrupted airport is asked again on the next connection.
        if let Some(r) = session.reader.take() {
            self.queue.push_front(r.reader.icao);
        }
        self.session = None;
        self.next_try = now + RETRY_S;
        self.stopped = matches!(end, End::Fatal(_));
        if was_open || self.stopped {
            let reason = match end {
                End::Lost(r) => r.to_owned(),
                End::Fatal(r) => r,
            };
            out.push(SimEvent::Disconnected { reason });
        }
    }

    fn request_airport(&mut self, icao: &str) {
        // An invalid name is queued as it came, so that poll answers AirportMissing.
        let icao = valid_icao(icao).unwrap_or_else(|| icao.to_owned());
        let reading = self
            .session
            .as_ref()
            .and_then(|s| s.reader.as_ref())
            .is_some_and(|r| r.reader.icao == icao);
        if !reading && !self.queue.contains(&icao) && self.queue.len() < MAX_QUEUE {
            self.queue.push_back(icao);
        }
    }

    fn execute(&mut self, cmd: &ApprovedCommand) -> Result<(), String> {
        let Some(s) = self.session.as_mut().filter(|s| s.build.is_some()) else {
            return Err("sem conexão com o simulador".into());
        };
        if s.paused() {
            return Err("o simulador está em pausa".into());
        }
        let (event, value) =
            command_event(cmd.cmd()).ok_or("comando com rádio ou código inválido")?;
        s.conn
            .transmit(COMMAND_BASE + event, value)
            .map_err(|SendFailed| "o simulador não recebeu o comando".into())
    }
}

/// Index in `COMMAND_EVENTS` and event data.
fn command_event(cmd: SimCommand) -> Option<(u32, u32)> {
    let com = |c: u8| (1..=3).contains(&c).then(|| u32::from(c) - 1);
    Some(match cmd {
        SimCommand::SetActive { com: c, hz } => (com(c)?, hz),
        SimCommand::SetStandby { com: c, hz } => (3 + com(c)?, hz),
        SimCommand::Swap { com: c } => (6 + com(c)?, 0),
        SimCommand::SelectTransmitter { com: c } => (9, com(c)?),
        SimCommand::SetSquawk { code } => (10, data::to_bcd(code)?),
        SimCommand::Ident => (11, 0),
    })
}

/// Upper case; SimConnect takes at most 8 characters.
fn valid_icao(s: &str) -> Option<String> {
    let s = s.trim();
    ((1..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then(|| s.to_ascii_uppercase())
}

/// Why a session ended.
enum End {
    Lost(&'static str),
    Fatal(String),
}

impl From<SendFailed> for End {
    fn from(_: SendFailed) -> Self {
        End::Lost("o simulador parou de responder")
    }
}

/// Airport being read.
struct Reading {
    reader: Reader,
    request: u32,
    /// Identifies the request in an exception.
    sent: Option<u32>,
    deadline: f64,
}

/// Airport list being received.
struct List {
    airports: Vec<AirportRef>,
    packets: u32,
    deadline: f64,
}

#[derive(Default)]
struct Traffic {
    targets: Vec<TrafficTarget>,
    received: u32,
    /// The last request was not fully answered yet.
    pending: bool,
    next: f64,
    /// Something was reported, so an empty sky is news.
    reported: bool,
}

/// One connection, from `SimConnect_Open` to its loss; every identifier dies with it.
struct Session {
    conn: Conn,
    /// Simulator name and version; present once the simulator accepted us.
    build: Option<String>,
    opened_at: f64,
    last_packet: f64,
    last_probe: f64,
    running: Option<bool>,
    pause: u32,
    pulses: u32,
    fast: bool,
    last_sample: f64,
    position: Option<Position>,
    flight: Option<Flight>,
    config: Config,
    env: Environment,
    ident: Option<AircraftIdent>,
    aircraft_loaded: bool,
    plan: Option<FlightPlan>,
    list: Option<List>,
    traffic: Traffic,
    reader: Option<Reading>,
    requests: u32,
}

impl Session {
    fn new(conn: Conn, now: f64) -> Self {
        Session {
            conn,
            build: None,
            opened_at: now,
            last_packet: now,
            last_probe: now,
            running: None,
            pause: 0,
            pulses: 0,
            fast: false,
            last_sample: f64::NEG_INFINITY,
            position: None,
            flight: None,
            config: Config::default(),
            env: Environment::default(),
            ident: None,
            aircraft_loaded: false,
            plan: None,
            list: None,
            traffic: Traffic::default(),
            reader: None,
            requests: 0,
        }
    }

    /// A simulator showing menus or loading counts as paused.
    fn paused(&self) -> bool {
        self.pause != 0 || self.running == Some(false)
    }

    fn pump(
        &mut self,
        now: f64,
        buf: &mut Vec<u8>,
        queue: &mut VecDeque<String>,
        stats: &mut Stats,
        out: &mut Vec<SimEvent>,
    ) -> Result<(), End> {
        for _ in 0..POLL_BUDGET {
            match self.conn.next(buf) {
                Next::Empty => break,
                Next::Invalid => stats.discarded += 1,
                Next::Lost => return Err(End::Lost("a conexão com o simulador caiu")),
                Next::Packet => {
                    self.last_packet = now;
                    if self.packet(now, buf, stats, out)?.is_none() {
                        stats.discarded += 1;
                    }
                }
            }
        }
        if self.build.is_none() {
            return if now - self.opened_at > OPEN_TIMEOUT_S {
                Err(End::Lost("o simulador não respondeu"))
            } else {
                Ok(())
            };
        }
        if self.pulses >= SILENT_PULSES {
            return Err(End::Lost("o simulador parou de enviar a posição"));
        }
        if now - self.last_packet > PROBE_AFTER_S && now - self.last_probe > RETRY_S {
            self.last_probe = now;
            self.conn.request_state(id::SIM_STATE, "Sim")?;
        }
        self.finish_late_list(now, out);
        self.traffic_step(now, out)?;
        self.airport_step(now, queue, out)
    }

    /// Handles one packet; `Ok(None)` when it is not valid.
    fn packet(
        &mut self,
        now: f64,
        p: &[u8],
        stats: &mut Stats,
        out: &mut Vec<SimEvent>,
    ) -> Result<Option<()>, End> {
        let Some(head) = read::<ffi::Recv>(p, 0) else {
            return Ok(None);
        };
        // `?` cannot be used for both an invalid packet and a lost connection.
        macro_rules! valid {
            ($e:expr) => {
                match $e {
                    Some(v) => v,
                    None => return Ok(None),
                }
            };
        }
        match head.id {
            recv_id::OPEN => {
                let o = valid!(read::<RecvOpen>(p, 0));
                self.opened(now, &o, out)?;
            }
            recv_id::QUIT => return Err(End::Lost("o simulador foi fechado")),
            recv_id::EXCEPTION => {
                let e = valid!(read::<RecvException>(p, 0));
                let (exception, send_id, index) = (e.exception, e.send_id, e.index);
                stats.exceptions += 1;
                stats.last_exception = Some((exception, index));
                if exception == ffi::EXCEPTION_VERSION_MISMATCH {
                    return Err(End::Fatal(
                        "esta SimConnect.dll é mais nova que o simulador; use a do SDK do MSFS 2020 e reinicie o programa".into(),
                    ));
                }
                if self
                    .reader
                    .as_ref()
                    .is_some_and(|r| r.sent == Some(send_id))
                {
                    self.next_section(now, out)?;
                }
            }
            recv_id::EVENT => {
                let e = valid!(read::<RecvEvent>(p, 0));
                self.event(now, e.event_id, e.data, None, stats, out)?;
            }
            recv_id::EVENT_FILENAME => {
                let e = valid!(read::<RecvEventFilename>(p, 0));
                let file = ffi::text(&e.file_name);
                let (event_id, value) = (e.event.event_id, e.event.data);
                self.event(now, event_id, value, Some(&file), stats, out)?;
            }
            recv_id::SYSTEM_STATE => {
                let s = valid!(read::<RecvSystemState>(p, 0));
                match s.request_id {
                    id::FLIGHT_PLAN => self.load_plan(&ffi::text(&s.string), stats, out),
                    id::SIM_STATE => self.set_running(now, s.integer != 0, out),
                    _ => {}
                }
            }
            recv_id::SIMOBJECT_DATA | recv_id::SIMOBJECT_DATA_BYTYPE => {
                let h = valid!(read::<RecvSimobjectData>(p, 0));
                valid!(self.object_data(now, &h, &p[size_of::<RecvSimobjectData>()..], out)?);
            }
            recv_id::AIRPORT_LIST => valid!(self.airport_list(now, p, out)),
            other => match ffi::facility_kind(other, p.len()) {
                Some(FacilityKind::Data) => {
                    // The request id is the first field after the header.
                    let request = valid!(read::<u32>(p, 12));
                    if let Some(r) = self.reader.as_mut().filter(|r| r.request == request) {
                        r.deadline = now + FACILITY_TIMEOUT_S;
                        valid!(r.reader.packet(p));
                    }
                }
                Some(FacilityKind::End) => {
                    let e = valid!(read::<RecvFacilityDataEnd>(p, 0));
                    let request = e.request_id;
                    if self.reader.as_ref().is_some_and(|r| r.request == request) {
                        self.next_section(now, out)?;
                    }
                }
                // Packets nobody asked for are not an error.
                None => {}
            },
        }
        Ok(Some(()))
    }

    /// The simulator accepted the connection: registers everything (doc 03 §3.2.2).
    fn opened(&mut self, now: f64, o: &RecvOpen, out: &mut Vec<SimEvent>) -> Result<(), End> {
        if self.build.is_some() {
            return Ok(());
        }
        let name = ffi::text(&o.application_name);
        // UNCONFIRMED: MSFS 2024 is known to identify itself as "SunRise"; the 2020 pages do not list names.
        if name.eq_ignore_ascii_case("SunRise") {
            return Err(End::Fatal(
                "o simulador aberto é o MSFS 2024; este programa funciona com o MSFS 2020. Abra o 2020 e reinicie o programa".into(),
            ));
        }
        let version = [
            o.application_version_major,
            o.application_version_minor,
            o.application_build_major,
            o.application_build_minor,
        ];
        let sim = format!(
            "{name} {}.{}.{}.{}",
            version[0], version[1], version[2], version[3]
        );
        let c = &mut self.conn;
        for (group, fields) in GROUPS {
            for d in fields {
                c.add_datum(group, d.name, d.unit, d.kind.datatype(), d.epsilon)?;
            }
        }
        for section in 0..airport::SECTION_COUNT {
            for field in airport::definition(section) {
                c.add_facility_field(id::FACILITY + section as u32, &field)?;
            }
        }
        for (i, name) in COMMAND_EVENTS.iter().enumerate() {
            c.map_event(COMMAND_BASE + i as u32, name)?;
        }
        for (i, (_, name)) in SYSTEM_EVENTS.iter().enumerate() {
            c.subscribe(i as u32, name)?;
        }
        let changed = ffi::FLAG_CHANGED;
        c.request_data(id::POSITION, ffi::PERIOD_SECOND, 0, 0)?;
        c.request_data(id::FLIGHT, ffi::PERIOD_SECOND, 0, 0)?;
        c.request_data(id::CONFIG, ffi::PERIOD_SECOND, changed, 0)?;
        c.request_data(id::RADIO, ffi::PERIOD_SECOND, changed, 0)?;
        c.request_data(id::ENVIRONMENT, ffi::PERIOD_SECOND, 0, ENVIRONMENT_INTERVAL)?;
        c.request_data(id::IDENT, ffi::PERIOD_ONCE, 0, 0)?;
        c.request_state(id::FLIGHT_PLAN, "FlightPlan")?;
        c.request_airport_list(id::AIRPORT_LIST)?;
        self.list = Some(List {
            airports: Vec::new(),
            packets: 0,
            deadline: now + LIST_TIMEOUT_S,
        });
        self.build = Some(sim.clone());
        out.push(SimEvent::Connected { sim });
        Ok(())
    }

    fn event(
        &mut self,
        now: f64,
        event: u32,
        value: u32,
        file: Option<&str>,
        stats: &mut Stats,
        out: &mut Vec<SimEvent>,
    ) -> Result<(), End> {
        let Some(&(sys, _)) = SYSTEM_EVENTS.get(event as usize) else {
            return Ok(());
        };
        match sys {
            Sys::Second => {
                if self.running == Some(true) && !self.paused() && self.position.is_some() {
                    self.pulses += 1;
                }
            }
            Sys::Sim => self.set_running(now, value != 0, out),
            Sys::SimStop => self.set_running(now, false, out),
            Sys::SimStart => {
                self.set_running(now, true, out);
                self.refresh()?;
            }
            Sys::Pause => {
                let before = self.paused();
                self.pause = value;
                self.pause_changed(now, before, out);
            }
            Sys::AircraftLoaded => {
                self.aircraft_loaded = true;
                self.conn.request_data(id::IDENT, ffi::PERIOD_ONCE, 0, 0)?;
            }
            Sys::FlightLoaded => {
                out.push(SimEvent::FlightLoaded);
                self.refresh()?;
            }
            Sys::PlanActivated => self.load_plan(file.unwrap_or(""), stats, out),
            Sys::Crashed => out.push(SimEvent::Crashed),
        }
        Ok(())
    }

    /// Asks again for what has no change notification.
    fn refresh(&mut self) -> Result<(), SendFailed> {
        self.conn.request_data(id::IDENT, ffi::PERIOD_ONCE, 0, 0)?;
        self.conn.request_state(id::FLIGHT_PLAN, "FlightPlan")
    }

    fn set_running(&mut self, now: f64, running: bool, out: &mut Vec<SimEvent>) {
        let before = self.paused();
        self.running = Some(running);
        self.pause_changed(now, before, out);
    }

    /// While paused no sample arrives, so the change itself is reported.
    fn pause_changed(&mut self, now: f64, before: bool, out: &mut Vec<SimEvent>) {
        self.pulses = 0;
        if self.paused() != before {
            self.push_aircraft(now, out);
        }
    }

    fn push_aircraft(&mut self, now: f64, out: &mut Vec<SimEvent>) {
        let (Some(p), Some(f)) = (&self.position, &self.flight) else {
            return;
        };
        out.push(SimEvent::Aircraft(Box::new(AircraftState {
            t: now,
            paused: self.paused(),
            on_ground: p.on_ground,
            pos: p.pos,
            alt_msl_ft: f.alt_msl_ft,
            alt_ind_ft: f.alt_ind_ft,
            alt_agl_ft: p.alt_agl_ft,
            gs_kt: p.gs_kt,
            ias_kt: f.ias_kt,
            vs_fpm: f.vs_fpm,
            hdg_true: p.hdg_true,
            hdg_mag: f.hdg_mag,
            track_true: f.track_true,
            parking_brake: self.config.parking_brake,
            engines_running: self.config.engines_running,
            weight_lb: self.config.weight_lb,
            ident: self.ident.clone().unwrap_or_default(),
            env: self.env,
        })));
    }

    fn object_data(
        &mut self,
        now: f64,
        h: &RecvSimobjectData,
        b: &[u8],
        out: &mut Vec<SimEvent>,
    ) -> Result<Option<()>, End> {
        match h.request_id {
            id::POSITION => {
                let Some(p) = data::position(b) else {
                    return Ok(None);
                };
                self.pulses = 0;
                let limit = if self.fast {
                    SLOW_ABOVE_FT
                } else {
                    FAST_BELOW_FT
                };
                let fast = p.on_ground || p.alt_agl_ft < limit;
                self.position = Some(p);
                if fast != self.fast {
                    self.fast = fast;
                    let (period, interval) = if fast {
                        (ffi::PERIOD_SIM_FRAME, FAST_INTERVAL)
                    } else {
                        (ffi::PERIOD_SECOND, 0)
                    };
                    self.conn.request_data(id::POSITION, period, 0, interval)?;
                }
                // In the menus the aircraft sits at a meaningless place.
                if self.running != Some(false)
                    && self.flight.is_some()
                    && now - self.last_sample >= FAST_MIN_S
                {
                    self.last_sample = now;
                    self.push_aircraft(now, out);
                }
            }
            id::FLIGHT => {
                let Some(f) = data::flight(b) else {
                    return Ok(None);
                };
                self.flight = Some(f);
            }
            id::CONFIG => {
                if b.len() < data_size(data::CONFIG) {
                    return Ok(None);
                }
                self.config = data::config(b);
            }
            id::ENVIRONMENT => {
                if b.len() < data_size(data::ENVIRONMENT) {
                    return Ok(None);
                }
                self.env = data::environment(b);
            }
            id::IDENT => {
                let Some(new) = data::ident(b) else {
                    return Ok(None);
                };
                let loaded = std::mem::take(&mut self.aircraft_loaded);
                // AircraftLoaded may not fire when two aircraft share the same .AIR file.
                let switched = self.ident.as_ref().is_some_and(|old| {
                    loaded || (&old.title, &old.atc_id) != (&new.title, &new.atc_id)
                });
                self.ident = Some(new);
                if switched {
                    out.push(SimEvent::AircraftSwitched);
                }
            }
            id::RADIO => {
                let Some(r) = data::radios(b) else {
                    return Ok(None);
                };
                out.push(SimEvent::Radios(r));
            }
            id::TRAFFIC => {
                let t = &mut self.traffic;
                if !t.pending {
                    return Ok(Some(()));
                }
                let valid = if h.out_of == 0 {
                    Some(None)
                } else {
                    data::traffic(h.object_id, b)
                };
                t.received += 1;
                t.targets.extend(valid.clone().flatten());
                if t.received >= h.out_of {
                    self.push_traffic(out);
                }
                return Ok(valid.map(|_| ()));
            }
            _ => {}
        }
        Ok(Some(()))
    }

    fn push_traffic(&mut self, out: &mut Vec<SimEvent>) {
        let t = &mut self.traffic;
        t.pending = false;
        t.received = 0;
        let targets = std::mem::take(&mut t.targets);
        if t.reported || !targets.is_empty() {
            t.reported = !targets.is_empty();
            out.push(SimEvent::Traffic(targets));
        }
    }

    fn traffic_step(&mut self, now: f64, out: &mut Vec<SimEvent>) -> Result<(), End> {
        if self.paused() || self.position.is_none() || now < self.traffic.next {
            return Ok(());
        }
        if self.traffic.pending {
            // Incomplete or no answer: report what came.
            self.push_traffic(out);
        }
        self.traffic.next = now + TRAFFIC_PERIOD_S;
        self.traffic.pending = true;
        self.conn
            .request_aircraft_around(id::TRAFFIC, TRAFFIC_RADIUS_M)?;
        Ok(())
    }

    fn load_plan(&mut self, path: &str, stats: &mut Stats, out: &mut Vec<SimEvent>) {
        if path.is_empty() {
            return;
        }
        match pln::load(path) {
            Ok(plan) => {
                if self.plan.as_ref() != Some(&plan) {
                    self.plan = Some(plan.clone());
                    out.push(SimEvent::Plan(plan));
                }
            }
            Err(e) => stats.last_plan_error = Some(e),
        }
    }

    /// One packet of the world airport list; only name, position and elevation are kept.
    fn airport_list(&mut self, now: f64, p: &[u8], out: &mut Vec<SimEvent>) -> Option<()> {
        let h = read::<RecvFacilitiesList>(p, 0)?;
        let Some(list) = self
            .list
            .as_mut()
            .filter(|_| h.request_id == id::AIRPORT_LIST)
        else {
            return Some(());
        };
        let rows = &p[size_of::<RecvFacilitiesList>()..];
        let count = h.array_size as usize;
        let size = size_of::<ffi::DataFacilityAirport>();
        if count > MAX_AIRPORTS || rows.len() < count * size {
            return None;
        }
        list.deadline = now + LIST_TIMEOUT_S;
        list.packets += 1;
        for row in rows.chunks_exact(size).take(count) {
            let r = read::<ffi::DataFacilityAirport>(row, 0)?;
            let pos = LatLon {
                lat: r.latitude,
                lon: r.longitude,
            };
            let elev_ft = r.altitude / 0.3048;
            let sane = pos.lat.abs() <= 90.0 && pos.lon.abs() <= 180.0 && elev_ft.is_finite();
            if let Some(icao) = valid_icao(&ffi::text(&r.ident))
                && sane
                && list.airports.len() < MAX_AIRPORTS
            {
                list.airports.push(AirportRef { icao, pos, elev_ft });
            }
        }
        if list.packets >= h.out_of {
            self.push_list(out);
        }
        Some(())
    }

    fn push_list(&mut self, out: &mut Vec<SimEvent>) {
        let Some(list) = self.list.take() else { return };
        let mut airports = list.airports;
        // The simulator is reported to repeat entries (doc 03 §3.11.6).
        airports.sort_by(|a, b| a.icao.cmp(&b.icao));
        airports.dedup_by(|a, b| a.icao == b.icao);
        airports.shrink_to_fit();
        if !airports.is_empty() {
            out.push(SimEvent::AirportList(airports));
        }
    }

    /// A lost packet must not hide the rest of the list.
    fn finish_late_list(&mut self, now: f64, out: &mut Vec<SimEvent>) {
        if self.list.as_ref().is_some_and(|l| now > l.deadline) {
            self.push_list(out);
        }
    }

    fn airport_step(
        &mut self,
        now: f64,
        queue: &mut VecDeque<String>,
        out: &mut Vec<SimEvent>,
    ) -> Result<(), End> {
        if self.reader.as_ref().is_some_and(|r| now > r.deadline) {
            self.next_section(now, out)?;
        }
        while self.reader.is_none() {
            let Some(icao) = queue.pop_front() else { break };
            if valid_icao(&icao).is_none() {
                out.push(SimEvent::AirportMissing(icao));
                continue;
            }
            self.reader = Some(Reading {
                reader: Reader::new(icao),
                request: 0,
                sent: None,
                deadline: 0.0,
            });
            self.request_section(now)?;
        }
        Ok(())
    }

    fn request_section(&mut self, now: f64) -> Result<(), SendFailed> {
        if let Some(r) = &mut self.reader {
            r.request = id::FACILITY_REQUEST + self.requests;
            self.requests += 1;
            r.deadline = now + FACILITY_TIMEOUT_S;
            let define = id::FACILITY + r.reader.section as u32;
            self.conn
                .request_facility(define, r.request, &r.reader.icao)?;
            r.sent = self.conn.last_sent();
        }
        Ok(())
    }

    /// The current section ended, well or not.
    fn next_section(&mut self, now: f64, out: &mut Vec<SimEvent>) -> Result<(), SendFailed> {
        let Some(r) = &mut self.reader else {
            return Ok(());
        };
        if r.reader.advance() {
            return self.request_section(now);
        }
        if let Some(r) = self.reader.take() {
            let icao = r.reader.icao.clone();
            let build = self.build.as_deref().unwrap_or("");
            out.push(match r.reader.finish(build, utc_now()) {
                Some(a) => SimEvent::Airport(Box::new(a)),
                None => SimEvent::AirportMissing(icao),
            });
        }
        Ok(())
    }
}

fn data_size(group: &[Datum]) -> usize {
    group.iter().map(|d| d.kind.size()).sum()
}

fn utc_now() -> String {
    let s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    iso8601(s)
}

/// Seconds since 1970 as `YYYY-MM-DDThh:mm:ssZ`.
fn iso8601(secs: u64) -> String {
    let (mut days, s) = (secs / 86_400, secs % 86_400);
    let leap = |y: u64| y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    let mut year = 1970;
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    let feb = 28 + u64::from(leap(year));
    let mut month = 1;
    for len in [31, feb, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if days < len {
            break;
        }
        days -= len;
        month += 1;
    }
    format!(
        "{year:04}-{month:02}-{:02}T{:02}:{:02}:{:02}Z",
        days + 1,
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps() {
        assert_eq!(iso8601(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso8601(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso8601(1_798_761_599), "2026-12-31T23:59:59Z");
    }

    #[test]
    fn commands_map_to_the_catalogue() {
        let name = |cmd| command_event(cmd).map(|(e, v)| (COMMAND_EVENTS[e as usize], v));
        let hz = 118_700_000;
        assert_eq!(
            name(SimCommand::SetActive { com: 1, hz }),
            Some(("COM_RADIO_SET_HZ", hz))
        );
        assert_eq!(
            name(SimCommand::SetStandby { com: 3, hz }),
            Some(("COM3_STBY_RADIO_SET_HZ", hz))
        );
        assert_eq!(
            name(SimCommand::Swap { com: 2 }),
            Some(("COM2_RADIO_SWAP", 0))
        );
        assert_eq!(
            name(SimCommand::SelectTransmitter { com: 2 }),
            Some(("PILOT_TRANSMITTER_SET", 1))
        );
        assert_eq!(
            name(SimCommand::SetSquawk { code: 4271 }),
            Some(("XPNDR_SET", 0x4271))
        );
        assert_eq!(name(SimCommand::Ident), Some(("XPNDR_IDENT_ON", 0)));
        for bad in [
            SimCommand::Swap { com: 0 },
            SimCommand::SelectTransmitter { com: 4 },
            SimCommand::SetSquawk { code: 8000 },
        ] {
            assert_eq!(command_event(bad), None);
        }
    }

    #[test]
    fn a_missing_dll_is_explained_in_portuguese() {
        let Err(e) = MsfsLink::open(Some(Path::new("nao-existe/SimConnect.dll"))) else {
            // A developer machine may have the SDK installed.
            assert!(env::var_os("MSFS_SDK").is_some());
            return;
        };
        assert!(e.contains("SimConnect.dll não encontrada"), "{e}");
    }
}
