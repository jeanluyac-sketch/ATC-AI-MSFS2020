//! One connection, from `SimConnect_Open` to its loss; every identifier dies with it.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use atc_contracts::geo::LatLon;
use atc_contracts::guard::SimCommand;
use atc_contracts::sim::{
    AircraftIdent, AircraftState, AirportRef, Environment, FlightPlan, SimEvent, TrafficTarget,
};

use super::airport::{self, Reader};
use super::data::{self, Config, Datum, Flight, Position, Sample};
use super::ffi::{
    self, Conn, FacilityKind, Next, RecvEvent, RecvEventFilename, RecvException,
    RecvFacilitiesList, RecvFacilityDataEnd, RecvOpen, RecvSimobjectData, RecvSystemState,
    SendFailed, read, recv_id,
};
use super::pln::PlanReader;
use super::{COMMAND_EVENTS, Stats, command_event, utc_now, valid_icao};

/// Seconds the simulator has to answer an accepted connection.
const OPEN_TIMEOUT_S: f64 = 30.0;
/// Packets handled per poll, so that a burst never holds the caller.
const POLL_BUDGET: usize = 500;
const POLL_TIME: Duration = Duration::from_millis(30);
/// Seconds without a position, with the simulator running, before asking again.
const SILENCE_S: f64 = 10.0;
/// `1sec` events without any position before the connection is considered dead.
// UNCONFIRMED: no measured value exists (doc 03 §3.2.2).
const SILENT_PULSES: u32 = 30;
/// Seconds without packets before asking something just to see whether the call fails.
const PROBE_AFTER_S: f64 = 15.0;
const PROBE_EVERY_S: f64 = 5.0;
const FACILITY_TIMEOUT_S: f64 = 20.0;
const LIST_TIMEOUT_S: f64 = 30.0;
const MAX_AIRPORTS: usize = 200_000;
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
/// Reference point of an airliner standing on its wheels, with some margin.
const WHEELS_FT: f64 = 25.0;
/// Calls remembered to explain a later exception; more than one connection registers.
const MAX_ASKED: usize = 512;

/// Request ids. Definitions start with the same numbers and get new ones when rebuilt.
pub(super) mod id {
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
    /// Definitions rebuilt without the refused variables.
    pub const REBUILT: u32 = 100;
    /// Facility requests: a new number each time, so late answers are recognised.
    pub const FACILITY_REQUEST: u32 = 1_000;
    /// Requests answered once: a new number each time.
    pub const ONCE_REQUEST: u32 = 1_000_000;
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

/// Client event id of `COMMAND_EVENTS[0]`; system events start at 0.
const COMMAND_BASE: u32 = 100;

/// Why a session ended.
pub(super) enum End {
    Lost(&'static str),
    Fatal(String),
}

impl From<SendFailed> for End {
    fn from(_: SendFailed) -> Self {
        End::Lost("o simulador parou de responder")
    }
}

/// Variables that arrive together.
pub(super) struct Group {
    pub fields: &'static [Datum],
    pub refused: Vec<bool>,
    define: u32,
    /// Data of the expected size arrived, so every variable was accepted.
    proved: bool,
    /// A variable was refused and the definition has to be made again.
    rebuild: bool,
    pub last: Option<Sample>,
}

/// What a call asked for, to explain an exception about it.
enum Asked {
    Variable { group: usize, field: usize },
    Data(u32),
    Event(usize),
    SystemEvent(&'static str),
    FacilityField(String),
    Command(SimCommand),
}

/// Airport being read.
pub(super) struct Reading {
    pub reader: Reader,
    request: u32,
    /// Identifies the request in an exception.
    sent: Option<u32>,
    deadline: f64,
}

/// Airport list being received.
struct List {
    airports: Vec<AirportRef>,
    /// Entry numbers of the packets that arrived; a repeated one does not count.
    seen: HashSet<u32>,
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

/// What the first run against the real simulator has to teach us; see `report`.
#[derive(Default)]
pub(super) struct Diary {
    /// Version announced by SimConnect.
    pub simconnect: Option<[u32; 4]>,
    pub exceptions: Vec<String>,
    /// (SIMCONNECT_RECV_ID, facility type) -> packets, smallest and largest size.
    pub facilities: BTreeMap<(u32, Option<u32>), (u32, usize, usize)>,
    /// Row size of the airport list -> rows.
    pub list_rows: BTreeMap<usize, usize>,
}

pub(super) struct Session {
    conn: Conn,
    /// Simulator name and version; present once the simulator accepted us.
    pub build: Option<String>,
    pub groups: Vec<Group>,
    pub diary: Diary,
    /// Handed to the user by the link, without repetition.
    pub warnings: Vec<String>,
    asked: VecDeque<(u32, Asked)>,
    /// Commands the simulator does not know.
    unknown_events: [bool; COMMAND_EVENTS.len()],
    opened_at: f64,
    last_packet: f64,
    last_probe: f64,
    /// Last position, or last moment in which none was expected.
    heard: f64,
    running: Option<bool>,
    pause: u32,
    pulses: u32,
    fast: bool,
    last_sample: f64,
    position: Option<Position>,
    flight: Option<Flight>,
    /// Time and height of the last sample, to work out a missing vertical speed.
    last_alt: Option<(f64, f64)>,
    /// Height of the ground the last time the aircraft stood on it.
    ground_ft: Option<f64>,
    config: Config,
    env: Environment,
    ident: Option<AircraftIdent>,
    ident_request: u32,
    aircraft_loaded: bool,
    plan: Option<FlightPlan>,
    /// Plan file to read; empty when there is none.
    plan_path: String,
    list: Option<List>,
    traffic: Traffic,
    pub reader: Option<Reading>,
    requests: u32,
    /// Definitions and one-off requests made so far.
    made: u32,
}

impl Session {
    pub fn new(conn: Conn, now: f64) -> Self {
        let groups = GROUPS.map(|(define, fields)| Group {
            fields,
            refused: vec![false; fields.len()],
            define,
            proved: false,
            rebuild: false,
            last: None,
        });
        Session {
            conn,
            build: None,
            groups: groups.into(),
            diary: Diary::default(),
            warnings: Vec::new(),
            asked: VecDeque::new(),
            unknown_events: [false; COMMAND_EVENTS.len()],
            opened_at: now,
            last_packet: now,
            last_probe: now,
            heard: now,
            running: None,
            pause: 0,
            pulses: 0,
            fast: false,
            last_sample: f64::NEG_INFINITY,
            position: None,
            flight: None,
            last_alt: None,
            ground_ft: None,
            config: Config::default(),
            env: Environment::default(),
            ident: None,
            ident_request: 0,
            aircraft_loaded: false,
            plan: None,
            plan_path: String::new(),
            list: None,
            traffic: Traffic::default(),
            reader: None,
            requests: 0,
            made: 0,
        }
    }

    /// A simulator showing menus or loading counts as paused.
    pub fn paused(&self) -> bool {
        self.pause != 0 || self.running == Some(false)
    }

    pub fn position(&self) -> Option<LatLon> {
        self.position.as_ref().map(|p| p.pos)
    }

    fn warn(&mut self, text: impl Into<String>) {
        self.warnings.push(text.into());
    }

    /// Remembers the call just made.
    fn asked(&mut self, what: Asked) {
        if let Some(sent) = self.conn.last_sent() {
            if self.asked.len() == MAX_ASKED {
                self.asked.pop_front();
            }
            self.asked.push_back((sent, what));
        }
    }

    pub fn pump(
        &mut self,
        now: f64,
        buf: &mut Vec<u8>,
        queue: &mut VecDeque<String>,
        plans: &mut PlanReader,
        stats: &mut Stats,
        out: &mut Vec<SimEvent>,
    ) -> Result<(), End> {
        let start = Instant::now();
        for _ in 0..POLL_BUDGET {
            if start.elapsed() > POLL_TIME {
                break;
            }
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
        self.rebuild_groups()?;
        self.break_silence(now)?;
        plans.want(std::mem::take(&mut self.plan_path));
        if let Some(result) = plans.poll(now) {
            self.take_plan(result, stats, out);
        }
        self.finish_late_list(now, out);
        self.traffic_step(now, out)?;
        self.airport_step(now, queue, out)
    }

    /// Asks again when the position stops although the simulator runs.
    fn break_silence(&mut self, now: f64) -> Result<(), SendFailed> {
        if now - self.last_packet > PROBE_AFTER_S && now - self.last_probe > PROBE_EVERY_S {
            self.last_probe = now;
            self.conn.request_state(id::SIM_STATE, "Sim")?;
        }
        if self.paused() {
            self.heard = now;
        } else if now - self.heard > SILENCE_S {
            self.heard = now;
            self.warn(
                "O simulador ficou 10 segundos sem informar a posição do avião. O programa está pedindo de novo e volta sozinho quando ela chegar.",
            );
            self.conn.request_state(id::SIM_STATE, "Sim")?;
            self.request_group(id::POSITION)?;
            self.request_group(id::FLIGHT)?;
        }
        Ok(())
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
                self.refused(now, exception, send_id, out)?;
            }
            recv_id::EVENT => {
                let e = valid!(read::<RecvEvent>(p, 0));
                self.event(now, e.event_id, e.data, None, out)?;
            }
            recv_id::EVENT_FILENAME => {
                let e = valid!(read::<RecvEventFilename>(p, 0));
                let file = ffi::text(&e.file_name);
                let (event_id, value) = (e.event.event_id, e.event.data);
                self.event(now, event_id, value, Some(file), out)?;
            }
            recv_id::SYSTEM_STATE => {
                let s = valid!(read::<RecvSystemState>(p, 0));
                match s.request_id {
                    id::FLIGHT_PLAN => self.want_plan(ffi::text(&s.string)),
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
                    // The request id is the first field after the header, the type the fourth.
                    let request = valid!(read::<u32>(p, 12));
                    if let Some(r) = self.reader.as_mut().filter(|r| r.request == request) {
                        r.deadline = now + FACILITY_TIMEOUT_S;
                        self.diary.facility(other, read(p, 24), p.len());
                        valid!(r.reader.packet(p));
                    }
                }
                Some(FacilityKind::End) => {
                    let e = valid!(read::<RecvFacilityDataEnd>(p, 0));
                    let request = e.request_id;
                    if self.reader.as_ref().is_some_and(|r| r.request == request) {
                        self.diary.facility(other, None, p.len());
                        self.next_section(now, out)?;
                    }
                }
                // Packets nobody asked for are not an error.
                None => {}
            },
        }
        Ok(Some(()))
    }

    /// An exception about the call that had this send id.
    fn refused(
        &mut self,
        now: f64,
        code: u32,
        send_id: u32,
        out: &mut Vec<SimEvent>,
    ) -> Result<(), SendFailed> {
        let known = self.asked.iter().position(|a| a.0 == send_id);
        let what = known.and_then(|i| self.asked.remove(i));
        let about = match what.map(|w| w.1) {
            Some(Asked::Variable { group, field }) => {
                let g = &mut self.groups[group];
                let name = g.fields[field].name;
                // Complete data proves the opposite, so the exception is about something else.
                if !g.proved {
                    g.refused[field] = true;
                    g.rebuild = true;
                    self.warn(format!(
                        "O simulador não reconheceu a variável {name}: {}.",
                        without(name)
                    ));
                }
                format!("variável {name}")
            }
            Some(Asked::Data(group)) => {
                let about = format!("dados de {}", group_name(group));
                self.warn(format!(
                    "O simulador recusou um pedido de {about}; eles podem faltar."
                ));
                about
            }
            Some(Asked::Event(i)) => {
                self.unknown_events[i] = true;
                let name = COMMAND_EVENTS[i];
                self.warn(format!(
                    "O simulador não reconheceu o comando {name}: essa ação terá de ser feita no painel do avião."
                ));
                format!("evento {name}")
            }
            Some(Asked::SystemEvent(name)) => {
                self.warn(format!(
                    "O simulador não vai avisar o programa sobre o evento {name}; mudanças desse tipo podem demorar a aparecer."
                ));
                format!("evento de sistema {name}")
            }
            Some(Asked::FacilityField(field)) => {
                self.warn("O simulador recusou parte dos dados de aeroportos; o mapa pode ficar incompleto.");
                format!("campo de aeroporto {field}")
            }
            Some(Asked::Command(cmd)) => {
                let text = command_text(cmd);
                self.warn(format!(
                    "O simulador recusou o comando de {text}. Confira o painel do avião."
                ));
                format!("comando de {text}")
            }
            None if self
                .reader
                .as_ref()
                .is_some_and(|r| r.sent == Some(send_id)) =>
            {
                self.next_section(now, out)?;
                "leitura de um aeroporto".to_owned()
            }
            None => "pedido não identificado".to_owned(),
        };
        if self.diary.exceptions.len() < 100 {
            self.diary.exceptions.push(format!("{code} ({about})"));
        }
        Ok(())
    }

    fn define_group(&mut self, group: usize) -> Result<(), SendFailed> {
        let g = &self.groups[group];
        let (define, fields) = (g.define, g.fields);
        for (field, d) in fields.iter().enumerate() {
            if !self.groups[group].refused[field] {
                self.conn
                    .add_datum(define, d.name, d.unit, d.kind.datatype(), d.epsilon)?;
                self.asked(Asked::Variable { group, field });
            }
        }
        Ok(())
    }

    /// Defines again, without the refused variables, the groups that lost one.
    fn rebuild_groups(&mut self) -> Result<(), SendFailed> {
        for i in 0..self.groups.len() {
            if !std::mem::take(&mut self.groups[i].rebuild) {
                continue;
            }
            self.groups[i].define = id::REBUILT + self.made;
            self.made += 1;
            self.define_group(i)?;
            self.request_group(GROUPS[i].0)?;
        }
        Ok(())
    }

    /// Asks for a group with the period it needs now.
    fn request_group(&mut self, group: u32) -> Result<(), SendFailed> {
        let g = &self.groups[group as usize - 1];
        if g.refused.iter().all(|r| *r) {
            return Ok(());
        }
        let define = g.define;
        let (request, period, flags, interval) = match group {
            id::POSITION if self.fast => (group, ffi::PERIOD_SIM_FRAME, 0, FAST_INTERVAL),
            id::CONFIG | id::RADIO => (group, ffi::PERIOD_SECOND, ffi::FLAG_CHANGED, 0),
            id::ENVIRONMENT => (group, ffi::PERIOD_SECOND, 0, ENVIRONMENT_INTERVAL),
            id::IDENT => {
                self.ident_request = id::ONCE_REQUEST + self.made;
                self.made += 1;
                (self.ident_request, ffi::PERIOD_ONCE, 0, 0)
            }
            // Asked by `traffic_step`.
            id::TRAFFIC => return Ok(()),
            _ => (group, ffi::PERIOD_SECOND, 0, 0),
        };
        self.conn
            .request_data(request, define, period, flags, interval)?;
        self.asked(Asked::Data(group));
        Ok(())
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
        let sim = format!("{name} {}", dotted(version));
        self.diary.simconnect = Some([
            o.simconnect_version_major,
            o.simconnect_version_minor,
            o.simconnect_build_major,
            o.simconnect_build_minor,
        ]);
        for i in 0..self.groups.len() {
            self.define_group(i)?;
        }
        for section in 0..airport::SECTION_COUNT {
            for field in airport::definition(section) {
                self.conn
                    .add_facility_field(id::FACILITY + section as u32, &field)?;
                self.asked(Asked::FacilityField(field));
            }
        }
        for (i, name) in COMMAND_EVENTS.iter().enumerate() {
            self.conn.map_event(COMMAND_BASE + i as u32, name)?;
            self.asked(Asked::Event(i));
        }
        for (i, (_, name)) in SYSTEM_EVENTS.iter().enumerate() {
            self.conn.subscribe(i as u32, name)?;
            self.asked(Asked::SystemEvent(name));
        }
        for (group, _) in GROUPS {
            self.request_group(group)?;
        }
        self.conn.request_state(id::FLIGHT_PLAN, "FlightPlan")?;
        self.conn.request_airport_list(id::AIRPORT_LIST)?;
        self.list = Some(List {
            airports: Vec::new(),
            seen: HashSet::new(),
            deadline: now + LIST_TIMEOUT_S,
        });
        self.heard = now;
        self.build = Some(sim.clone());
        out.push(SimEvent::Connected { sim });
        Ok(())
    }

    pub fn send(&mut self, cmd: SimCommand) -> Result<(), String> {
        let (event, value) = command_event(cmd).ok_or("comando com rádio ou código inválido")?;
        if self.unknown_events[event as usize] {
            return Err("o simulador não reconhece este comando; use o painel do avião".into());
        }
        self.conn
            .transmit(COMMAND_BASE + event, value)
            .map_err(|SendFailed| "o simulador não recebeu o comando")?;
        self.asked(Asked::Command(cmd));
        Ok(())
    }

    fn event(
        &mut self,
        now: f64,
        event: u32,
        value: u32,
        file: Option<String>,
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
                self.request_group(id::IDENT)?;
            }
            Sys::FlightLoaded => {
                out.push(SimEvent::FlightLoaded);
                self.refresh()?;
            }
            Sys::PlanActivated => self.want_plan(file.unwrap_or_default()),
            Sys::Crashed => out.push(SimEvent::Crashed),
        }
        Ok(())
    }

    /// Asks again for what has no change notification.
    fn refresh(&mut self) -> Result<(), SendFailed> {
        self.request_group(id::IDENT)?;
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
            self.heard = now;
            self.push_aircraft(now, out);
        }
    }

    /// Told by the simulator, or worked out from height and speed.
    // shortcut: a pass below 25 ft at taxi speed or in level flight counts as ground, only while SIM ON GROUND is missing.
    fn on_ground(&self) -> Option<bool> {
        let p = self.position.as_ref()?;
        p.on_ground.or_else(|| {
            let slow = p.gs_kt.map(|v| v < data::TAXI_KT);
            let vs = self.flight.as_ref().and_then(|f| f.vs_fpm);
            let level = vs.map(|v| v.abs() < 100.0);
            let still = slow == Some(true) || level == Some(true);
            p.alt_agl_ft.map(|ft| ft < WHEELS_FT && still)
        })
    }

    /// A value that is missing comes from the closest one that means the same.
    fn aircraft(&self, now: f64) -> Result<AircraftState, &'static str> {
        const NONE: &str = "posição do avião";
        let p = self.position.as_ref().ok_or(NONE)?;
        let f = self.flight.as_ref().ok_or(NONE)?;
        let alt_msl_ft = f.alt_msl_ft.or(f.alt_ind_ft).ok_or("altitude")?;
        let on_ground = self.on_ground().ok_or("indicação de solo")?;
        let above = |ground: f64| (alt_msl_ft - ground).max(0.0);
        let alt_agl_ft = p
            .alt_agl_ft
            .or_else(|| on_ground.then_some(0.0))
            .or_else(|| self.ground_ft.map(above))
            .ok_or("altura sobre o solo")?;
        let hdg_true = p.hdg_true.or(f.hdg_mag).or(f.track_true).ok_or("proa")?;
        Ok(AircraftState {
            t: now,
            paused: self.paused(),
            on_ground,
            pos: p.pos,
            alt_msl_ft,
            alt_ind_ft: f.alt_ind_ft.unwrap_or(alt_msl_ft),
            alt_agl_ft,
            gs_kt: p.gs_kt.or(f.ias_kt).ok_or("velocidade")?,
            ias_kt: f.ias_kt.or(p.gs_kt).ok_or("velocidade")?,
            vs_fpm: f.vs_fpm.ok_or("velocidade vertical")?,
            hdg_true,
            hdg_mag: f.hdg_mag.unwrap_or(hdg_true),
            track_true: f.track_true.unwrap_or(hdg_true),
            parking_brake: self.config.parking_brake,
            engines_running: self.config.engines_running,
            weight_lb: self.config.weight_lb,
            ident: self.ident.clone().unwrap_or_default(),
            env: self.env,
        })
    }

    fn push_aircraft(&mut self, now: f64, out: &mut Vec<SimEvent>) {
        if self.position.is_none() || self.flight.is_none() {
            return;
        }
        match self.aircraft(now) {
            Ok(a) => {
                if a.on_ground {
                    self.ground_ft = Some(a.alt_msl_ft);
                }
                out.push(SimEvent::Aircraft(Box::new(a)));
            }
            Err(what) => self.warn(format!(
                "O simulador não informou um valor utilizável de {what}; o avião não pode ser acompanhado enquanto isso faltar."
            )),
        }
    }

    fn object_data(
        &mut self,
        now: f64,
        h: &RecvSimobjectData,
        b: &[u8],
        out: &mut Vec<SimEvent>,
    ) -> Result<Option<()>, End> {
        // Nothing was asked yet.
        if self.build.is_none() {
            return Ok(Some(()));
        }
        let request = h.request_id;
        let group = match request {
            r if r == self.ident_request => id::IDENT,
            id::TRAFFIC if !self.traffic.pending => return Ok(Some(())),
            id::TRAFFIC if h.out_of == 0 => {
                self.push_traffic(out);
                return Ok(Some(()));
            }
            // Only one-off requests answer about the identification.
            id::IDENT | 0 | id::AIRPORT_LIST.. => return Ok(Some(())),
            r => r,
        };
        let g = &mut self.groups[group as usize - 1];
        let sample = Sample::read(g.fields, &g.refused, b);
        g.proved |= sample.is_some();
        if group == id::TRAFFIC {
            g.last.clone_from(&sample);
            return Ok(self.traffic_data(h, sample.as_ref(), out));
        }
        let Some(s) = sample else { return Ok(None) };
        // In the menus the aircraft sits at a meaningless place.
        if self.running != Some(false) {
            for name in s.impossible() {
                self.warn(format!(
                    "O simulador mandou um valor impossível em {name}, que foi ignorado: {}.",
                    without(name)
                ));
            }
        }
        let valid = self.group_data(now, group, &s, out)?;
        self.groups[group as usize - 1].last = Some(s);
        Ok(valid)
    }

    fn group_data(
        &mut self,
        now: f64,
        group: u32,
        s: &Sample,
        out: &mut Vec<SimEvent>,
    ) -> Result<Option<()>, End> {
        match group {
            id::POSITION => {
                let Some(p) = data::position(s) else {
                    return Ok(None);
                };
                self.pulses = 0;
                self.heard = now;
                let limit = if self.fast {
                    SLOW_ABOVE_FT
                } else {
                    FAST_BELOW_FT
                };
                let low = p.alt_agl_ft.is_none_or(|ft| ft < limit);
                self.position = Some(p);
                let fast = low || self.on_ground() == Some(true);
                if fast != self.fast {
                    self.fast = fast;
                    self.request_group(id::POSITION)?;
                }
                if self.running != Some(false)
                    && self.flight.is_some()
                    && now - self.last_sample >= FAST_MIN_S
                {
                    self.last_sample = now;
                    self.push_aircraft(now, out);
                }
            }
            id::FLIGHT => {
                let mut f = data::flight(s);
                if let Some(ft) = f.alt_msl_ft.or(f.alt_ind_ft) {
                    if f.vs_fpm.is_none() {
                        f.vs_fpm = Some(match self.last_alt {
                            Some((t, before)) if now - t > 0.1 => (ft - before) / (now - t) * 60.0,
                            _ => 0.0,
                        });
                    }
                    self.last_alt = Some((now, ft));
                }
                self.flight = Some(f);
            }
            id::CONFIG => self.config = data::config(s),
            id::ENVIRONMENT => self.env = data::environment(s),
            id::IDENT => {
                let new = data::ident(s);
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
            id::RADIO => out.push(SimEvent::Radios(data::radios(s))),
            _ => {}
        }
        Ok(Some(()))
    }

    fn traffic_data(
        &mut self,
        h: &RecvSimobjectData,
        s: Option<&Sample>,
        out: &mut Vec<SimEvent>,
    ) -> Option<()> {
        let own = self.position();
        let t = &mut self.traffic;
        let valid = s.and_then(|s| data::traffic(h.object_id, s, own));
        t.received += 1;
        t.targets.extend(valid.clone().flatten());
        if t.received >= h.out_of {
            self.push_traffic(out);
        }
        valid.map(|_| ())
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
        let define = self.groups[id::TRAFFIC as usize - 1].define;
        self.conn
            .request_aircraft_around(id::TRAFFIC, define, TRAFFIC_RADIUS_M)?;
        self.asked(Asked::Data(id::TRAFFIC));
        Ok(())
    }

    /// An empty answer must not hide a path that came just before.
    fn want_plan(&mut self, path: String) {
        if !path.is_empty() {
            self.plan_path = path;
        }
    }

    fn take_plan(
        &mut self,
        result: Result<FlightPlan, String>,
        stats: &mut Stats,
        out: &mut Vec<SimEvent>,
    ) {
        match result {
            Ok(plan) => {
                if self.plan.as_ref() != Some(&plan) {
                    self.plan = Some(plan.clone());
                    out.push(SimEvent::Plan(plan));
                }
            }
            Err(e) => {
                self.warn(format!("Plano de voo do simulador ignorado: {e}."));
                stats.last_plan_error = Some(e);
            }
        }
    }

    /// One packet of the world airport list; only name, position and elevation are kept.
    fn airport_list(&mut self, now: f64, p: &[u8], out: &mut Vec<SimEvent>) -> Option<()> {
        /// Name (6 bytes) and region (3), then three numbers of 8 bytes: the 2020 page.
        /// The 2024 page has a name of 9 bytes, so both are read from the end.
        const SIZES: [usize; 2] = [33, 36];
        const NUMBERS: usize = 24;
        const REGION: usize = 3;

        let h = read::<RecvFacilitiesList>(p, 0)?;
        if self.list.is_none() || h.request_id != id::AIRPORT_LIST {
            return Some(());
        }
        let rows = &p[size_of::<RecvFacilitiesList>()..];
        let count = h.array_size as usize;
        if count > MAX_AIRPORTS {
            return None;
        }
        let mut airports = Vec::with_capacity(count.min(rows.len() / SIZES[0]));
        if let Some(size) = rows.len().checked_div(count) {
            if !rows.len().is_multiple_of(count) || !SIZES.contains(&size) {
                self.warn(format!(
                    "A lista de aeroportos veio num formato desconhecido ({} bytes para {count} aeroportos) e foi recusada; o aeroporto terá de ser informado à mão.",
                    rows.len()
                ));
                return None;
            }
            *self.diary.list_rows.entry(size).or_default() += count;
            let mut impossible = 0;
            for row in rows.chunks_exact(size) {
                let number = |i: usize| read::<f64>(row, size - NUMBERS + 8 * i);
                let (lat, lon) = (number(0)?, number(1)?);
                let elev_ft = number(2)? / 0.3048;
                if !(lat.abs() <= 90.0
                    && lon.abs() <= 180.0
                    && (-2_000.0..=60_000.0).contains(&elev_ft))
                {
                    impossible += 1;
                } else if let Some(icao) = valid_icao(&ffi::text(&row[..size - NUMBERS - REGION])) {
                    let pos = LatLon { lat, lon };
                    airports.push(AirportRef { icao, pos, elev_ft });
                }
            }
            if impossible > 0 {
                // One odd airport is an oddity of the scenery; many mean that the rows were misread.
                let misread = impossible * 10 > count;
                self.warn(if misread {
                    "A lista de aeroportos veio com coordenadas impossíveis e foi recusada; o aeroporto terá de ser informado à mão."
                } else {
                    "Alguns aeroportos da lista do simulador têm coordenadas impossíveis e foram ignorados."
                });
                if misread {
                    return None;
                }
            }
        }
        let list = self.list.as_mut()?;
        list.deadline = now + LIST_TIMEOUT_S;
        if list.seen.insert(h.entry_number) && list.airports.len() + airports.len() <= MAX_AIRPORTS
        {
            list.airports.append(&mut airports);
        }
        if list.seen.len() >= h.out_of as usize {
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
            self.warn("O simulador não mandou a lista de aeroportos completa; alguns podem não ser encontrados.");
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

impl Diary {
    fn facility(&mut self, recv: u32, kind: Option<u32>, len: usize) {
        // Real data has a dozen kinds; the limit is for garbage.
        if self.facilities.len() < 100 || self.facilities.contains_key(&(recv, kind)) {
            let e = self.facilities.entry((recv, kind)).or_insert((0, len, len));
            *e = (e.0 + 1, e.1.min(len), e.2.max(len));
        }
    }
}

pub(super) fn dotted(v: [u32; 4]) -> String {
    format!("{}.{}.{}.{}", v[0], v[1], v[2], v[3])
}

pub(super) fn group_name(group: u32) -> &'static str {
    match group {
        id::POSITION => "posição",
        id::FLIGHT => "altitude e velocidade",
        id::CONFIG => "motores, freio e peso",
        id::ENVIRONMENT => "tempo",
        id::IDENT => "identificação do avião",
        id::RADIO => "rádios e transponder",
        _ => "tráfego",
    }
}

/// What the user loses without a variable.
fn without(name: &str) -> &'static str {
    match name {
        "PLANE LATITUDE" | "PLANE LONGITUDE" => {
            "sem ela o avião não aparece no mapa e o controle não funciona"
        }
        "SIM ON GROUND" => "o solo será deduzido pela altura e pela velocidade",
        "PLANE ALT ABOVE GROUND" => {
            "a altura será contada a partir do último lugar em que o avião esteve no chão"
        }
        "PLANE ALTITUDE" => "será usada a altitude do altímetro",
        "INDICATED ALTITUDE" => "será usada a altitude verdadeira",
        "GROUND VELOCITY" | "AIRSPEED INDICATED" => "será usada a outra velocidade disponível",
        "VERTICAL SPEED" => "ela será calculada pela mudança de altitude",
        "PLANE HEADING DEGREES TRUE"
        | "PLANE HEADING DEGREES MAGNETIC"
        | "GPS GROUND TRUE TRACK" => "será usada outra direção disponível, menos exata",
        _ => "essa informação fica em branco",
    }
}

fn command_text(cmd: SimCommand) -> String {
    match cmd {
        SimCommand::SetActive { com, .. } => format!("sintonizar o COM{com}"),
        SimCommand::SetStandby { com, .. } => format!("mudar a frequência de espera do COM{com}"),
        SimCommand::Swap { com } => format!("trocar as frequências do COM{com}"),
        SimCommand::SelectTransmitter { com } => format!("falar no COM{com}"),
        SimCommand::SetSquawk { .. } => "mudar o código do transponder".into(),
        SimCommand::Ident => "identificar no transponder (IDENT)".into(),
    }
}
