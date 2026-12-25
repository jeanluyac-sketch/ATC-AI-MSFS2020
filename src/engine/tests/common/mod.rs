//! A whole session around the engine: demo simulator, PM, guard and bridge.
#![allow(dead_code)]

pub mod demo_bridge;

use atc_airport::{Airport, Airports};
use atc_contracts::atc::{Action, Phase, Role, Station};
use atc_contracts::guard::{CommandRequest, Decision, Guard, RequestedBy, SimCommand};
use atc_contracts::sim::{AircraftState, FlightPlan, Radios, SimEvent, SimLink, TrafficTarget};
use atc_contracts::ui::StripState;
use atc_engine::{
    Alert, Engine, EngineConfig, Output, PilotTx, Pm, PmAct, PmConfig, TurnPlan, TxFrom, World,
};
use atc_sim::demo::{DemoOrder, DemoSim};
use demo_bridge::DemoBridge;

pub const DT: f64 = 0.5;

pub struct Bench {
    pub sim: DemoSim,
    pub airports: Airports,
    pub ac: Option<AircraftState>,
    pub radios: Radios,
    pub plan: FlightPlan,
    pub traffic: Vec<TrafficTarget>,
    simulated: Vec<TrafficTarget>,
    /// Added to the simulator's own traffic.
    pub extra: Vec<TrafficTarget>,
    /// Wind over the simulated one: knots, true direction.
    pub wind: Option<(f64, f64)>,
    pub connected: bool,
    pub now: f64,
    pub engine: Engine,
    pub pm: Pm,
    pub pm_cfg: PmConfig,
    pub guard: Guard,
    pub bridge: DemoBridge,
    /// The demo pilot obeys the controllers.
    pub obeys: bool,
    pub log: Vec<String>,
    /// Every output, in order.
    pub all: Vec<Output>,
    carried: Vec<Output>,
    /// Instruction whose answer is owed.
    pub owed: Option<Action>,
}

impl Bench {
    pub fn new(seed: u64) -> Self {
        Self::with(seed, EngineConfig::default(), true)
    }

    pub fn with(seed: u64, cfg: EngineConfig, crew: bool) -> Self {
        let engine = Engine::new(EngineConfig { seed, ..cfg });
        let mut b = Self {
            sim: DemoSim::new(seed),
            airports: Airports::default(),
            ac: None,
            radios: Radios::default(),
            plan: atc_airport::synthetic::plan(),
            traffic: vec![],
            simulated: vec![],
            extra: vec![],
            wind: None,
            connected: false,
            now: 0.0,
            engine,
            pm: Pm::new(),
            pm_cfg: PmConfig {
                level: 2,
                reads_back: crew,
                autopilot_crew: crew,
                seed,
            },
            guard: Guard::new(2),
            bridge: DemoBridge::default(),
            obeys: true,
            log: vec![],
            all: vec![],
            carried: vec![],
            owed: None,
        };
        for _ in 0..4 {
            b.step();
        }
        b
    }

    pub fn world(&self) -> World<'_> {
        World {
            now: self.now,
            ac: self.ac.as_ref().expect("aircraft state"),
            radios: &self.radios,
            plan: &self.plan,
            traffic: &self.traffic,
            airports: &self.airports,
            connected: self.connected,
        }
    }

    fn read_sim(&mut self) {
        let mut events = vec![];
        self.sim.poll(self.now, &mut events);
        for e in events {
            match e {
                SimEvent::Connected { .. } => self.connected = true,
                SimEvent::Disconnected { .. } => self.connected = false,
                SimEvent::Aircraft(a) => self.ac = Some(*a),
                SimEvent::Radios(r) => self.radios = r,
                SimEvent::Plan(p) => {
                    let ends = [&p.origin, &p.destination];
                    self.airports
                        .pin(ends.into_iter().flatten().cloned().collect());
                    self.plan = p;
                }
                SimEvent::Traffic(t) => self.simulated = t,
                SimEvent::AirportList(refs) => {
                    for r in &refs {
                        self.sim.request_airport(&r.icao);
                    }
                    self.airports.set_refs(refs);
                }
                SimEvent::Airport(raw) => {
                    let airport = Airport::build(&raw, self.airports.convention());
                    let pos = self.ac.as_ref().map_or(airport.pos, |a| a.pos);
                    self.airports.insert(airport, pos);
                }
                _ => {}
            }
        }
        if let (Some((kt, dir)), Some(ac)) = (self.wind, &mut self.ac) {
            (ac.env.wind_kt, ac.env.wind_dir_true) = (Some(kt), Some(dir));
        }
        self.traffic.clone_from(&self.simulated);
        self.traffic.extend(self.extra.iter().cloned());
    }

    /// One step; returns what the engine produced in it.
    pub fn step(&mut self) -> Vec<Output> {
        self.now += DT;
        self.read_sim();
        if self.ac.is_none() {
            return vec![];
        }
        let mut engine = self.engine.clone();
        let mut outs = engine.tick(&self.world());
        self.engine = engine;
        self.record(&outs);
        let mut heard = std::mem::take(&mut self.carried);
        heard.extend(outs.iter().cloned());
        let mut pm = self.pm.clone();
        let acts = pm.on(&heard, &self.engine, &self.world(), &self.pm_cfg);
        self.pm = pm;
        for act in acts {
            match act {
                PmAct::Intercom(t) => self.note("PM (intercom)", &t),
                PmAct::Propose(cmd) => self.propose(cmd),
                PmAct::Transmit(t) => {
                    let more = self.transmit(&t, TxFrom::Pm);
                    outs.extend(more);
                }
            }
        }
        let phase = self.engine.view().phase;
        let mut bridge = self.bridge.clone();
        let orders = bridge.orders(&outs, phase, &self.world());
        self.bridge = bridge;
        if self.obeys {
            for o in orders {
                self.sim.obey(o);
            }
        }
        outs
    }

    pub fn plan_text(&self, text: &str, from: TxFrom) -> TurnPlan {
        let tx = PilotTx {
            text: text.into(),
            from,
            com: self.radios.transmitter.unwrap_or(1),
            low_confidence: false,
        };
        self.engine.plan_turn(&self.world(), &tx)
    }

    pub fn transmit(&mut self, text: &str, from: TxFrom) -> Vec<Output> {
        let who = if from == TxFrom::Pm { "PM" } else { "PILOT" };
        self.note(who, text);
        let plan = self.plan_text(text, from);
        let mut engine = self.engine.clone();
        let outs = engine.apply(&self.world(), &plan, plan.default, None);
        self.engine = engine;
        self.record(&outs);
        self.carried.extend(outs.iter().cloned());
        outs
    }

    /// The pilot speaks, and the demo obeys what comes into force.
    pub fn pilot(&mut self, text: &str) -> Vec<Output> {
        let outs = self.transmit(text, TxFrom::Pilot);
        let phase = self.engine.view().phase;
        let orders = self.bridge.clone().orders(&outs, phase, &self.world());
        if self.obeys {
            orders.into_iter().for_each(|o| self.sim.obey(o));
        }
        outs
    }

    /// Says the first cue card.
    pub fn say_cue(&mut self, title: &str) -> Vec<Output> {
        let cues = self.engine.cues(&self.world());
        let cue = cues.iter().find(|c| c.title == title);
        let say = cue.unwrap_or_else(|| panic!("no cue {title:?} in {cues:?}\n{}", self.text()));
        let say = say.say.clone();
        self.pilot(&say)
    }

    fn propose(&mut self, cmd: SimCommand) {
        let grounded = self.engine.grounded(&self.world());
        let req = CommandRequest {
            by: RequestedBy::Pm,
            cmd,
        };
        let mut audit = |_: &_| true;
        let mut decision = self.guard.request(req, &grounded, self.now, &mut audit);
        if let Decision::NeedsConfirmation { id, .. } = decision {
            decision = self.guard.confirm(id, &grounded, self.now, &mut audit);
        }
        match decision {
            Decision::Approved(ok) => {
                self.sim.execute(&ok).expect("the demo accepts the command");
                self.note("PM (cockpit)", &format!("{cmd:?}"));
            }
            other => panic!("{cmd:?} refused: {other:?}\n{}", self.text()),
        }
    }

    /// Tunes COM1 as a pilot would, past the PM.
    pub fn tune(&mut self, hz: u32) {
        let mut guard = Guard::new(2);
        let req = CommandRequest {
            by: RequestedBy::User,
            cmd: SimCommand::SetActive { com: 1, hz },
        };
        let mut grounded = self.engine.grounded(&self.world());
        grounded.freqs.insert(hz);
        let mut audit = |_: &_| true;
        match guard.request(req, &grounded, self.now, &mut audit) {
            Decision::Approved(ok) => self.sim.execute(&ok).expect("tuned"),
            other => panic!("{other:?}"),
        }
        self.step();
        self.step();
    }

    pub fn station(&self, icao: &str, role: Role) -> Station {
        let s = self.airports.by_role(icao, role);
        s.unwrap_or_else(|| panic!("{icao} {role:?}")).clone()
    }

    pub fn tune_role(&mut self, icao: &str, role: Role) {
        let hz = self.station(icao, role).freq;
        self.tune(hz);
    }

    pub fn phase(&self) -> Phase {
        self.engine.view().phase
    }

    pub fn run(&mut self, seconds: f64) -> Vec<Output> {
        let end = self.now + seconds;
        let mut outs = vec![];
        while self.now < end {
            outs.extend(self.step());
        }
        outs
    }

    pub fn run_until(&mut self, limit_s: f64, done: impl Fn(&Self) -> bool) -> Vec<Output> {
        let end = self.now + limit_s;
        let mut outs = vec![];
        while !done(self) {
            assert!(self.now < end, "never happened:\n{}", self.text());
            outs.extend(self.step());
        }
        outs
    }

    pub fn order(&mut self, o: DemoOrder) {
        self.sim.obey(o);
    }

    fn record(&mut self, outs: &[Output]) {
        for o in outs {
            match o {
                Output::Say {
                    station, rendered, ..
                } => self.note(&station.name, &rendered.written),
                Output::PhaseChanged { from, to } => {
                    self.note("--", &format!("{from:?} > {to:?}"));
                }
                Output::Alert(a) => self.note("!!", &format!("{a:?}")),
                Output::ReadbackBad(r) => self.note("!!", &format!("readback {r:?}")),
                Output::Silent(s) => self.note("!!", &format!("silence: {s:?}")),
                _ => {}
            }
        }
        self.all.extend(outs.iter().cloned());
        self.one_step_at_a_time(outs);
    }

    /// Nobody goes on to the next step, or hands the aircraft over, while a readback is owed.
    fn one_step_at_a_time(&mut self, outs: &[Output]) {
        for o in outs {
            match o {
                Output::Issued(new) => {
                    if let Some(old) = self.owed.replace(new.clone()) {
                        let stop = matches!(new, Action::HoldPosition | Action::GoAround { .. });
                        // Only informs, so it may end without an answer.
                        let told = matches!(old, Action::ExpectApproach { .. });
                        assert!(
                            stop || told || kind(&old) == kind(new),
                            "{new:?} while {old:?} was not read back\n{}",
                            self.text()
                        );
                    }
                }
                // Something else ended it: flown already, another station, an emergency.
                Output::Acknowledged(_)
                | Output::HandoffDone { .. }
                | Output::PhaseChanged { .. }
                | Output::Alert(
                    Alert::Emergency(_) | Alert::SessionReset | Alert::AircraftChanged,
                ) => self.owed = None,
                _ => {}
            }
        }
        let view = self.engine.view();
        self.owed = view.pending;
        for (i, s) in view.strips.iter().enumerate() {
            if s.state == StripState::Superseded {
                let next = view.strips.get(i + 1).map(|n| title_kind(&n.title));
                assert_eq!(next, Some(title_kind(&s.title)), "{s:?}\n{}", self.text());
            }
        }
    }

    fn note(&mut self, who: &str, text: &str) {
        let t = self.now as u32;
        let line = format!("{:02}:{:02}  {who}: {text}", t / 60, t % 60);
        self.log.push(line);
    }

    pub fn text(&self) -> String {
        self.log.join("\n")
    }
}

/// Names of the actions said.
pub fn said(outs: &[Output]) -> Vec<&'static str> {
    outs.iter()
        .filter_map(|o| match o {
            Output::Say { action, .. } => Some(action.name()),
            _ => None,
        })
        .collect()
}

pub fn alerts(outs: &[Output]) -> Vec<&Alert> {
    outs.iter()
        .filter_map(|o| match o {
            Output::Alert(a) => Some(a),
            _ => None,
        })
        .collect()
}

fn kind(a: &Action) -> &str {
    match a {
        Action::VfrTakeoff { .. } => "Takeoff",
        Action::TaxiCorrection { .. } => "Taxi",
        Action::TouchAndGo { .. } | Action::ContinueApproach { .. } => "Land",
        Action::Descend { .. } | Action::CheckAltitude { .. } => "Climb",
        Action::Direct { .. } | Action::ResumeNav => "Heading",
        other => other.name(),
    }
}

fn title_kind(title: &str) -> &str {
    match title {
        "Nova rota de táxi" => "Táxi",
        "Toque e arremetida" | "Continuar aproximação" | "Arremeter" => "Pouso",
        "Descer" => "Subir",
        "Direto" | "Navegação própria" => "Proa",
        other => other,
    }
}
