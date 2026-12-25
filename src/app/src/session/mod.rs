//! One flight from the simulator to the window: engine, PM, permissions, voice, AI and storage.
//!
//! It has no thread of its own: whoever owns it calls `step` with the real time in seconds.

mod commands;
mod deps;
mod model;
mod talk;
mod think;

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use atc_airport::{Airport, Airports};
use atc_contracts::atc::{Lang, LogLine, Origin, Profile, Speaker, Station};
use atc_contracts::guard::{AuditRecord, Guard};
use atc_contracts::raw::RawAirport;
use atc_contracts::sim::{AircraftState, FlightPlan, Hz, Radios, SimEvent, SimLink, TrafficTarget};
use atc_contracts::ui::{Conn, MapModel, MemoryUse, Proposal, PttBinding, PttKind, Settings};
use atc_engine::{Engine, EngineConfig, Output, Pm, PmAct, PmConfig, TxFrom, World};
use atc_phrase::station_name;
use atc_sim::demo::DemoSim;
use atc_sim::simconnect::MsfsLink;

use crate::ai::Ai;
use crate::audio::Devices;
use crate::demo_bridge::DemoBridge;
use crate::memory;
pub use deps::{AiDeps, CredentialManager, Deps, Install, Keys, LocalVoice, Sound, Voice};
pub use talk::Heard;

/// Simulated seconds per engine step: the simulators give about five samples per second.
const STEP_S: f64 = 0.2;
const MAX_STEP_S: f64 = 0.25;
/// A longer pause between two steps is a computer that slept: the flight goes on from where it was.
/// Real seconds.
const MAX_GAP_S: f64 = 5.0;
const MAX_LOG: usize = 200;
/// Alerts that stay while the data folder cannot be written.
const ONLY_LISTENING: &str = "Só ouvindo: não consigo gravar o registro de segurança na pasta de \
     dados, e sem ele nenhum comando vai para o avião. Mude você mesmo as frequências no painel.";
const NOTHING_KEPT: &str = "Não consigo gravar na pasta de dados: a demonstração continua, mas nada \
     fica guardado.";
const ALERT_S: f64 = 15.0;
/// What the simulator link has to say takes longer to read.
const WARNING_S: f64 = 30.0;
const MEMORY_EVERY_S: f64 = 5.0;
/// The nearest airport is looked for among tens of thousands.
const NEAREST_EVERY_S: f64 = 5.0;
/// An airport that did not come, or was discarded, is asked for again.
const ASK_AGAIN_S: f64 = 60.0;
/// Voices only up to this acceleration.
const MAX_VOICE_SCALE: f64 = 2.0;

enum Link {
    None,
    Demo(Box<DemoSim>),
    Sim(Box<dyn SimLink>),
}

/// Everything the engine looks at.
struct Scene {
    now: f64,
    ac: Option<AircraftState>,
    radios: Radios,
    plan: FlightPlan,
    traffic: Vec<TrafficTarget>,
    airports: Airports,
    connected: bool,
}

impl Scene {
    fn new(now: f64) -> Self {
        Self {
            now,
            ac: None,
            radios: Radios::default(),
            plan: FlightPlan {
                rules: None,
                origin: None,
                destination: None,
                cruise_ft: None,
                waypoints: vec![],
                source: Origin::User,
            },
            traffic: vec![],
            airports: Airports::default(),
            connected: false,
        }
    }

    fn world(&self) -> Option<World<'_>> {
        Some(World {
            now: self.now,
            ac: self.ac.as_ref()?,
            radios: &self.radios,
            plan: &self.plan,
            traffic: &self.traffic,
            airports: &self.airports,
            connected: self.connected,
        })
    }

    /// Airport the aircraft is at, or the closest one with runways.
    fn near(&self) -> Option<&Airport> {
        let pos = self.ac.as_ref()?.pos;
        self.airports.containing(pos).or_else(|| {
            let nm = |a: &Airport| atc_contracts::geo::distance_nm(a.pos, pos);
            let fields = self.airports.loaded().iter();
            fields
                .filter(|a| !a.runways.is_empty())
                .min_by(|a, b| nm(a).total_cmp(&nm(b)))
        })
    }
}

/// A command was sent; the radios must show it before `until`.
struct Expect {
    shown: Shown,
    what: String,
    until: f64,
}

enum Shown {
    Active(u8, Hz),
    Standby(u8, Hz),
    Transmitter(u8),
    Squawk(u16),
}

pub struct Session {
    deps: Deps,
    settings: Settings,
    link: Link,
    conn: Conn,
    scene: Scene,
    engine: Engine,
    profile: Profile,
    pm: Pm,
    pm_level: u8,
    guard: Guard,
    /// Audit of a demonstration that cannot be written to the disk.
    trail: VecDeque<AuditRecord>,
    bridge: DemoBridge,
    seed: u64,
    scale: f64,
    /// Real clock of the session, without the time the computer slept.
    real: Option<f64>,
    slept: f64,
    /// Session time when this flight started: the window and the conversation count from it.
    began: f64,
    /// The next demonstration takes the next seed.
    flown: bool,
    /// The window has something written that was not sent.
    typing: bool,
    /// Simulated seconds not stepped yet.
    owed: f64,
    /// Outputs the PM, and the demo crew, have not seen yet.
    for_pm: Vec<Output>,
    for_bridge: Vec<Output>,

    /// Last plan of the simulator: the same one again does not replace the user's.
    sim_plan: Option<FlightPlan>,
    /// When each airport was asked for.
    asked: BTreeMap<String, f64>,
    raws: BTreeMap<String, RawAirport>,
    nearest: Option<String>,
    nearest_at: f64,

    proposals: Vec<Proposal>,
    expects: Vec<Expect>,
    alerts: Vec<(String, f64)>,
    log: Vec<LogLine>,
    logged: u64,

    talk: talk::Talk,
    ai: Option<Arc<Ai>>,
    thinking: Option<think::Thinking>,
    has_key: bool,

    capture: Option<(PttKind, Receiver<Option<PttBinding>>)>,
    captured: Option<(PttKind, PttBinding)>,
    listing: Option<Receiver<Devices>>,
    devices: Devices,
    memory: MemoryUse,
    memory_at: f64,
    map: RefCell<Option<Arc<MapModel>>>,
}

impl Session {
    /// A flight in the simulator behind `link`.
    pub fn new(link: Box<dyn SimLink>, deps: Deps, settings: Settings) -> Self {
        let mut s = Self::idle(deps, settings);
        s.begin(Link::Sim(link));
        s
    }

    /// The built-in demonstration, flown by the crew.
    pub fn demo(seed: u64, deps: Deps, settings: Settings) -> Self {
        let mut s = Self::idle(deps, settings);
        s.seed = seed;
        s.start_demo();
        s
    }

    /// No simulator chosen yet.
    pub fn idle(mut deps: Deps, settings: Settings) -> Self {
        let warnings = deps.store.as_mut().map(|s| s.take_warnings());
        let mut s = Self {
            link: Link::None,
            conn: Conn::Idle,
            scene: Scene::new(0.0),
            engine: Engine::new(EngineConfig::default()),
            profile: settings.profile,
            pm: Pm::new(),
            pm_level: settings.pm_level,
            guard: Guard::new(settings.pm_level),
            trail: VecDeque::new(),
            bridge: DemoBridge::default(),
            seed: 0,
            scale: 1.0,
            real: None,
            slept: 0.0,
            began: 0.0,
            flown: false,
            typing: false,
            owed: 0.0,
            for_pm: vec![],
            for_bridge: vec![],
            sim_plan: None,
            asked: BTreeMap::new(),
            raws: BTreeMap::new(),
            nearest: None,
            nearest_at: f64::NEG_INFINITY,
            proposals: vec![],
            expects: vec![],
            alerts: vec![],
            log: vec![],
            logged: 0,
            talk: talk::Talk::default(),
            ai: None,
            thinking: None,
            has_key: false,
            capture: None,
            captured: None,
            listing: None,
            devices: Devices::default(),
            memory: MemoryUse::default(),
            memory_at: f64::NEG_INFINITY,
            map: RefCell::new(None),
            deps,
            settings,
        };
        for w in warnings.into_iter().flatten() {
            s.notify(&w);
        }
        s.check_voice();
        s.load_key();
        s.list_devices();
        s
    }

    /// Drops the current flight and starts another one; the clock and the permissions go on.
    fn begin(&mut self, link: Link) {
        if self.thinking.take().is_some()
            && let Some(ai) = &self.ai
        {
            ai.cancel();
        }
        self.silence();
        if matches!(self.link, Link::None) {
            // What was said on the start screen, such as a problem with the files, still counts.
            self.log.iter_mut().for_each(|l| l.t = 0.0);
        } else {
            self.log.clear();
            self.alerts.clear();
            self.trail.clear();
        }
        self.began = self.scene.now;
        self.link = link;
        self.conn = match self.link {
            Link::None => Conn::Idle,
            _ => Conn::Connecting,
        };
        self.scene = Scene::new(self.scene.now);
        self.profile = self.settings.profile;
        self.engine = Engine::new(EngineConfig {
            profile: self.profile,
            transition_alt_ft: self.settings.transition_alt_ft,
            seed: self.seed,
            ..EngineConfig::default()
        });
        self.pm = Pm::new();
        self.bridge = DemoBridge::default();
        self.scale = 1.0;
        self.owed = 0.0;
        self.for_pm.clear();
        self.talk.crew_said.clear();
        self.for_bridge.clear();
        self.sim_plan = None;
        self.asked.clear();
        self.raws.clear();
        self.nearest = None;
        self.nearest_at = f64::NEG_INFINITY;
        self.expects.clear();
        *self.map.borrow_mut() = None;
        let demo = self.is_demo();
        self.keep_history();
        if matches!(self.link, Link::Sim(_)) && !self.audits() {
            self.notify(ONLY_LISTENING);
        }
        self.set_level(if demo { 3 } else { self.settings.pm_level });
        self.retry_voice();
    }

    /// Whether a command can be written down before it goes out.
    fn audits(&self) -> bool {
        self.deps.store.as_ref().is_some_and(|s| s.audits())
    }

    /// Starts or stops writing the conversation, as the settings say.
    fn keep_history(&mut self) {
        let wanted = self.settings.save_history && !matches!(self.link, Link::None);
        let demo = self.is_demo();
        match &mut self.deps.store {
            Some(store) if wanted => store.start_flight(demo),
            Some(store) => store.end_flight(),
            None => {}
        }
    }

    fn start_demo(&mut self) {
        if std::mem::replace(&mut self.flown, true) {
            self.seed = self.seed.wrapping_add(1);
        }
        self.begin(Link::Demo(Box::new(DemoSim::new(self.seed))));
        self.notify(
            "Demonstração: o copiloto faz tudo sozinho. Para falar você mesmo no rádio, mude o \
             nível do copiloto para 0, 1 ou 2.",
        );
    }

    fn use_msfs(&mut self) {
        let path = self.settings.simconnect_path.as_ref().map(PathBuf::from);
        match MsfsLink::open(path.as_deref()) {
            Ok(link) => self.begin(Link::Sim(Box::new(link))),
            Err(why) => {
                let (short, steps) = explain(&why);
                self.notify_for(&short, WARNING_S);
                if !steps.is_empty() {
                    self.write(Speaker::System, None, steps);
                }
            }
        }
    }

    pub fn is_demo(&self) -> bool {
        matches!(self.link, Link::Demo(_))
    }

    /// The demonstration simulator, to inject faults in the tests.
    #[doc(hidden)]
    pub fn demo_sim(&mut self) -> Option<&mut DemoSim> {
        match &mut self.link {
            Link::Demo(sim) => Some(sim),
            _ => None,
        }
    }

    /// Airport where the flight ended, on a stand; `None` before that.
    pub fn parked_at(&self) -> Option<String> {
        let w = self.scene.world().filter(|_| self.engine.view().ended)?;
        let at = self.scene.airports.containing(w.ac.pos)?;
        at.locate(w.ac).stand.map(|_| at.icao.clone())
    }

    /// Simulated seconds since the application opened.
    pub fn now(&self) -> f64 {
        self.scene.now
    }

    /// Lines after the first `seen`, and how many there were in all.
    pub fn lines_since(&self, seen: u64) -> (u64, &[LogLine]) {
        let new = self.logged.saturating_sub(seen) as usize;
        let from = self.log.len().saturating_sub(new);
        (self.logged, &self.log[from..])
    }

    /// Advances to `real_now`, in real seconds, on a clock that never goes back. A jump of more than
    /// a few seconds is taken as a computer that slept, for the voice and the warnings too.
    pub fn step(&mut self, real_now: f64) {
        if !real_now.is_finite() {
            return;
        }
        let mut real_now = real_now - self.slept;
        let last = self.real.unwrap_or(real_now);
        if real_now - last > MAX_GAP_S {
            self.slept += real_now - last;
            real_now = last;
        }
        self.real = Some(real_now);
        self.poll_outside();
        if !self.relaying() {
            self.owed += (real_now - last).max(0.0) * self.pace();
        }
        // A hair less, so that sums of 0.05 count as whole steps.
        while self.owed >= STEP_S - 1e-9 && !self.relaying() {
            let dt = self.owed.min(MAX_STEP_S);
            self.owed -= dt;
            self.scene.now += dt;
            self.step_flight();
            if self.clock_held() {
                // What was left of a fast step would run over the pilot's turn.
                self.owed = self.owed.min(MAX_STEP_S);
            }
        }
        self.pump_speech();
        self.alerts.retain(|a| a.1 > real_now);
        if real_now - self.memory_at >= MEMORY_EVERY_S {
            self.memory_at = real_now;
            let mb = |u: memory::Usage| u.private_bytes as f32 / 1e6;
            let pid = self.deps.voice.as_ref().and_then(|v| v.pid());
            self.memory = MemoryUse {
                app_mb: memory::own().map_or(0.0, mb),
                voice_mb: pid.and_then(|p| memory::of(p).ok()).map(mb),
            };
        }
    }

    /// At a faster pace the few real seconds left would not be enough for a person.
    pub(crate) fn clock_held(&self) -> bool {
        self.scale > 1.0
            && self.is_demo()
            && !self.crew()
            && !self.guard.stopped()
            && self.talk.relay.is_none()
            && (self.typing || self.busy() || self.person_is_next())
    }

    /// The flight waits for the pilot to answer, tune, set the transponder or call.
    fn person_is_next(&self) -> bool {
        let Some(w) = self.scene.world() else {
            return false;
        };
        let view = self.engine.view();
        if view.ended {
            return false;
        }
        let radios = &self.scene.radios;
        let com = radios.transmitter.unwrap_or(1);
        let tuned = |s: &Station| {
            let mut coms = radios.com.iter();
            coms.any(|r| r.index == com && r.active == s.freq)
        };
        let squawk = view.assigned.squawk;
        !self.proposals.is_empty()
            || view.pending.is_some()
            || !view.expected.as_ref().is_none_or(tuned)
            || squawk.is_some() && radios.squawk.is_some() && squawk != radios.squawk
            || self.engine.cues(&w).iter().any(|c| c.primary)
    }

    /// Simulated seconds per real second now.
    fn pace(&self) -> f64 {
        if self.clock_held() { 1.0 } else { self.scale }
    }

    /// Everything that runs on the real clock.
    fn poll_outside(&mut self) {
        self.poll_ptt();
        self.poll_audio();
        self.poll_voice();
        self.poll_ai();
        if let Some(Ok(devices)) = self.listing.as_ref().map(|rx| rx.try_recv()) {
            self.devices = devices;
            self.listing = None;
        }
        let warnings = self.deps.store.as_mut().map(|s| s.take_warnings());
        for w in warnings.into_iter().flatten() {
            self.notify(&w);
        }
    }

    fn step_flight(&mut self) {
        self.read_sim();
        self.want_airports();
        self.check_expected();
        self.expire_proposals();
        if self.busy() || self.typing {
            // Nobody talks over the pilot, nor over a voice that is still sounding.
            self.engine.pilot_talking();
        }
        let Some(w) = self.scene.world() else {
            return;
        };
        let outs = self.engine.tick(&w);
        self.hear(outs);

        let cfg = self.pm_config();
        let heard = std::mem::take(&mut self.for_pm);
        let Some(w) = self.scene.world() else {
            return;
        };
        let acts = self.pm.on(&heard, &self.engine, &w, &cfg);
        self.act(acts);

        let outs = std::mem::take(&mut self.for_bridge);
        if let (Link::Demo(sim), Some(w)) = (&mut self.link, self.scene.world()) {
            let phase = self.engine.view().phase;
            for order in self.bridge.orders(&outs, phase, &w) {
                sim.obey(order);
            }
        }
    }

    fn crew(&self) -> bool {
        self.is_demo() && self.pm_level == 3
    }

    fn pm_config(&self) -> PmConfig {
        let quiet = self.guard.stopped() || (self.crew() && self.busy());
        PmConfig {
            level: if quiet { 0 } else { self.pm_level },
            reads_back: self.settings.pm_reads_back && !self.busy(),
            autopilot_crew: self.crew() && !quiet,
            seed: self.seed,
        }
    }

    fn act(&mut self, acts: Vec<PmAct>) {
        for act in acts {
            match act {
                PmAct::Intercom(t) => self.say_intercom(&self.local(&t)),
                _ if self.guard.stopped() => {}
                PmAct::Propose(cmd) => self.propose(cmd),
                PmAct::Transmit(t) if self.talk.relay.is_some() => self.relay(t),
                PmAct::Transmit(t) => self.transmit(&t, TxFrom::Pm, true),
            }
        }
    }

    /// Records and voices what was said, and keeps it for the PM and the demo crew.
    fn hear(&mut self, outs: Vec<Output>) {
        for o in &outs {
            if let Output::Say {
                station, rendered, ..
            } = o
            {
                let who = Speaker::Atc {
                    station: station_name(station, self.profile),
                };
                self.write(who, Some(station.freq), &rendered.written);
                self.say_station(station, rendered.spoken.clone());
            }
        }
        if self.is_demo() {
            self.for_bridge.extend(outs.iter().cloned());
        }
        self.for_pm.extend(outs);
    }

    fn read_sim(&mut self) {
        let mut events = vec![];
        match &mut self.link {
            Link::None => {}
            Link::Demo(l) => l.poll(self.scene.now, &mut events),
            Link::Sim(l) => l.poll(self.scene.now, &mut events),
        }
        let warnings = match &mut self.link {
            Link::Sim(l) => l.warnings(),
            _ => vec![],
        };
        for w in warnings {
            self.notify_for(&w, WARNING_S);
        }
        for e in events {
            self.on_event(e);
        }
    }

    fn on_event(&mut self, e: SimEvent) {
        match e {
            SimEvent::Connected { sim } => {
                if matches!(self.conn, Conn::Lost { .. }) {
                    self.notify("Conexão com o simulador recuperada: o voo continua.");
                }
                self.conn = Conn::Connected { sim };
                self.scene.connected = true;
                self.asked.clear();
            }
            SimEvent::Disconnected { reason } => {
                self.scene.connected = false;
                self.expects.clear();
                self.notify("Conexão com o simulador perdida. O voo fica guardado até ela voltar.");
                self.conn = Conn::Lost { reason };
            }
            SimEvent::Aircraft(a) => self.scene.ac = Some(*a),
            SimEvent::Radios(r) => {
                let tuned = |r: &Radios| r.com.iter().map(|c| c.active).collect::<Vec<_>>();
                let changed = tuned(&r) != tuned(&self.scene.radios);
                self.scene.radios = r;
                if changed {
                    self.left_frequency();
                    self.warm_up();
                }
            }
            SimEvent::Plan(p) => {
                if self.sim_plan.as_ref() != Some(&p) {
                    self.sim_plan = Some(p.clone());
                    self.set_plan(p);
                }
            }
            SimEvent::Traffic(t) => self.scene.traffic = t,
            SimEvent::AirportList(refs) => {
                self.scene.airports.set_refs(refs);
                self.nearest_at = f64::NEG_INFINITY;
            }
            SimEvent::Airport(raw) => self.airport_arrived(*raw),
            SimEvent::AirportMissing(icao) => {
                if self.asked.insert(icao.clone(), f64::INFINITY) != Some(f64::INFINITY) {
                    self.notify(&format!("O simulador não tem os dados de {icao}."));
                }
            }
            SimEvent::Crashed => self.notify("O simulador informou um acidente com a aeronave."),
            // The engine notices both by itself.
            SimEvent::FlightLoaded | SimEvent::AircraftSwitched => {}
        }
    }

    fn set_plan(&mut self, plan: FlightPlan) {
        let ends = [&plan.origin, &plan.destination];
        let ends = ends.into_iter().flatten().cloned().collect();
        self.scene.airports.pin(ends);
        self.scene.plan = plan;
    }

    /// Origin, destination and, on the ground, the nearest one. The demonstration has only four.
    fn want_airports(&mut self) {
        let now = self.scene.now;
        if let Some(ac) = self.scene.ac.as_ref().filter(|a| a.on_ground)
            && now - self.nearest_at >= NEAREST_EVERY_S
        {
            self.nearest_at = now;
            let nearest = self.scene.airports.nearest_ref(ac.pos);
            self.nearest = nearest.map(|r| r.icao.clone());
        }
        let demo: &[&str] = if self.is_demo() {
            &["ZZAA", "ZZBB", "ZZCC", "ZZDD"]
        } else {
            &[]
        };
        let plan = &self.scene.plan;
        let known = |i: &&str| self.scene.airports.reference(i).is_some();
        let mut wanted: Vec<String> = demo
            .iter()
            .filter(|i| known(i))
            .map(|i| i.to_string())
            .collect();
        for icao in [&plan.origin, &plan.destination, &self.nearest]
            .into_iter()
            .flatten()
        {
            if !wanted.contains(icao) {
                wanted.push(icao.clone());
            }
        }
        for icao in wanted {
            let loaded = self.scene.airports.get(&icao).is_some();
            let due = match self.asked.get(&icao) {
                None => true,
                Some(t) => !loaded && now - t >= ASK_AGAIN_S,
            };
            if !due || !self.scene.connected {
                continue;
            }
            self.asked.insert(icao.clone(), now);
            // The copy serves until the simulator answers.
            if let Link::Sim(link) = &mut self.link {
                link.request_airport(&icao);
                let copy = self.deps.store.as_mut().and_then(|s| s.airport(&icao));
                if let Some(raw) = copy.filter(|_| !loaded) {
                    self.insert_airport(raw);
                }
            } else if let Link::Demo(sim) = &mut self.link {
                sim.request_airport(&icao);
            }
        }
    }

    fn airport_arrived(&mut self, raw: RawAirport) {
        if !self.is_demo()
            && let Some(store) = &mut self.deps.store
        {
            store.save_airport(&raw);
        }
        // Through JSON, as the copy went: decimals may move by the last bit.
        let as_copy = || serde_json::from_str(&serde_json::to_string(&raw).ok()?).ok();
        let same = self.raws.get(&raw.icao).is_some_and(|old| {
            let same = |new: &RawAirport| {
                let read_at = old.read_at.clone();
                *old == RawAirport {
                    read_at,
                    ..new.clone()
                }
            };
            same(&raw) || as_copy().is_some_and(|c: RawAirport| same(&c))
        });
        // Replacing it would drop the taxi route being followed.
        if !same || self.scene.airports.get(&raw.icao).is_none() {
            self.insert_airport(raw);
        }
    }

    fn insert_airport(&mut self, raw: RawAirport) {
        let airports = &mut self.scene.airports;
        let airport = Airport::build(&raw, airports.convention());
        let pos = self.scene.ac.as_ref().map_or(airport.pos, |a| a.pos);
        let bad_runways = airport.report.discarded_runways > 0;
        airports.insert(airport, pos);
        self.raws.retain(|i, _| airports.get(i).is_some());
        *self.map.borrow_mut() = None;
        if bad_runways {
            self.notify(&format!(
                "Uma pista de {} veio com dados ruins e foi ignorada. Confira a pista antes de usar.",
                raw.icao
            ));
        }
        self.raws.insert(raw.icao.clone(), raw);
    }

    /// Station names of the data, "Aurora Tower", as the profile says them, "Torre Aurora".
    fn local(&self, text: &str) -> String {
        let mut out = text.to_string();
        if self.profile.lang() == Lang::Pt {
            for s in self
                .scene
                .airports
                .loaded()
                .iter()
                .flat_map(|a| &a.stations)
            {
                out = out.replace(&s.name, &station_name(s, self.profile));
            }
        }
        out
    }

    /// Shown on top for a while and kept in the conversation.
    fn notify(&mut self, text: &str) {
        self.notify_for(text, ALERT_S);
    }

    fn notify_for(&mut self, text: &str, seconds: f64) {
        self.write(Speaker::System, None, text);
        let until = self.real.unwrap_or(0.0) + seconds;
        self.alerts.retain(|a| a.0 != text);
        self.alerts.push((text.into(), until));
    }

    fn write(&mut self, speaker: Speaker, freq: Option<Hz>, text: &str) {
        let line = LogLine {
            t: self.scene.now - self.began,
            speaker,
            freq,
            text: text.into(),
        };
        if let Some(store) = &mut self.deps.store {
            store.log(&line);
        }
        if self.log.len() == MAX_LOG {
            self.log.remove(0);
        }
        self.log.push(line);
        self.logged += 1;
    }
}

/// Why there is no connection, and what to do step by step when a piece of the simulator is missing.
/// The window knows that message by its first words.
pub fn explain(why: &str) -> (String, &'static str) {
    if !why.contains("SimConnect.dll não encontrada") {
        return (format!("Não consegui usar o MSFS 2020: {why}."), "");
    }
    let short = "Falta a SimConnect.dll, uma peça gratuita da Microsoft que liga outros programas \
                 ao MSFS 2020.\nA demonstração funciona sem ela.";
    let steps = "Para ter a SimConnect.dll: 1) No jogo, abra Opções, Geral, Desenvolvedores e ligue \
                 o Modo de Desenvolvedor. 2) No menu que aparece em cima, abra Help e baixe o SDK; \
                 depois instale. Ajuda oficial: docs.flightsimulator.com. 3) Copie a \
                 SimConnect.dll, da pasta SimConnect SDK\\lib do SDK, para a pasta do \
                 atc-ai.exe. O passo a passo está no arquivo README, em \"Como ligar ao MSFS \
                 2020\".";
    (short.into(), steps)
}
