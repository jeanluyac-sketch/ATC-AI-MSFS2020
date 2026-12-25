//! Engine state and its step.

use std::collections::{BTreeMap, BTreeSet};

use atc_airport::{RunwayMemory, TaxiEvent, TaxiMonitor, TaxiRoute, UnknownReason};
use atc_contracts::atc::{
    Action, Altimeter, AtisInfo, Callsign, Item, Phase, Profile, Rendered, Role, Station,
};
use atc_contracts::geo::{LatLon, distance_nm};
use atc_contracts::sim::{FlightRules, Hz};
use atc_contracts::ui::{Strip, StripState};
use atc_phrase::{Notice, Readback, RenderCtx, render, render_notice};

use crate::World;
use crate::permit::Blocked;
use crate::values::speech_s;

/// Application rules (doc 05 §1.2 P1): initial values, not calibrated.
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    /// T1: silence after an instruction before it is repeated.
    pub readback_s: f64,
    /// T2: still on the old frequency after reading back a handoff.
    pub change_s: f64,
    /// T3: silence that counts as lost communication.
    pub lost_s: f64,
    /// Pause between two transmissions the pilot did not ask for.
    pub pause_s: f64,
    pub atis_every_s: f64,
    pub initial_climb_ft: f64,
    pub handoff_agl_ft: f64,
    pub tower_nm: f64,
    pub approach_nm: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            readback_s: 25.0,
            change_s: 60.0,
            lost_s: 120.0,
            pause_s: 1.5,
            atis_every_s: 45.0,
            initial_climb_ft: 5000.0,
            handoff_agl_ft: 1000.0,
            tower_nm: 8.0,
            approach_nm: 25.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EngineConfig {
    pub profile: Profile,
    /// Replaces the identification read from the aircraft.
    pub callsign: Option<Callsign>,
    /// Given by the user (ADR-0011); without it every altitude is said in feet.
    pub transition_alt_ft: Option<i32>,
    /// Chooses squawk and courtesy words.
    pub seed: u64,
    pub params: Params,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            profile: Profile::IcaoEn,
            callsign: None,
            transition_alt_ft: None,
            seed: 0,
            params: Params::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emergency {
    None,
    Pan,
    Mayday,
}

/// Values in force: read back, not merely issued.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Assigned {
    pub alt_ft: Option<i32>,
    pub heading_mag: Option<u16>,
    pub speed_kt: Option<u16>,
    pub squawk: Option<u16>,
    pub runway: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SilentReason {
    Unresolved(UnknownReason),
    Ambiguous(Vec<Station>),
    /// CTAF or MULTICOM: nobody answers there.
    Uncontrolled,
    /// ATIS or AWOS only transmits.
    Broadcast,
    Disconnected,
    NoSuchRadio,
    /// The pilot left the frequency before the answer.
    Retuned,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Alert {
    HoldShortAhead,
    Incursion {
        runway: String,
    },
    OffTaxiRoute,
    OffRoute,
    AltitudeDeviation {
        assigned_ft: i32,
        actual_ft: i32,
    },
    /// Two bad readbacks or more of the same instruction.
    ReadbackFailed,
    /// Nobody provides this service here (doc 05 §5.4): `Center`, `Departure`, `Approach` or `Tower`.
    NoService(Role),
    /// `by` does the work of `role` (application rule).
    Delegated {
        role: Role,
        by: Station,
    },
    LostComm,
    Emergency(Emergency),
    /// 7500 is only recorded.
    UnlawfulInterference,
    /// Phase and telemetry disagreed; the phase was inferred again.
    Desync {
        from: Phase,
        to: Phase,
    },
    /// The aircraft jumped: every clearance was dropped.
    SessionReset,
    AircraftChanged,
    /// The taxi data is missing or unreliable: no route is given.
    NoTaxiGuidance,
    SessionEnded,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Output {
    Say {
        station: Station,
        action: Action,
        rendered: Rendered,
    },
    PhaseChanged {
        from: Phase,
        to: Phase,
    },
    /// A clearance or a frequency change was said.
    Issued(Action),
    /// It is now in force.
    Acknowledged(Action),
    ReadbackBad(Readback),
    HandoffDone {
        from: Option<Station>,
        to: Station,
    },
    /// Taxi route to follow from now on, or none.
    Route(Option<TaxiRoute>),
    Silent(SilentReason),
    Alert(Alert),
}

/// Instruction waiting for its answer. `hard`: not in force before it; `left`: values still owed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pending {
    pub action: Action,
    pub station: Station,
    pub left: Vec<Item>,
    pub hard: bool,
    pub failures: u32,
    pub repeats: u32,
    /// A mistake was corrected, so the controller confirms the next correct readback.
    pub corrected: bool,
    /// Said in these words; an instruction to stop, so it is said again soon.
    pub words: Option<Rendered>,
    pub route: Option<TaxiRoute>,
    pub strip: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Handoff {
    pub from: Option<Station>,
    pub to: Station,
    pub acked: Option<f64>,
    pub reminders: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AtisState {
    pub info: AtisInfo,
    pub said: Option<f64>,
}

/// What a turn plan depends on; a difference makes the plan stale.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Key {
    phase: Phase,
    active: Option<String>,
    handoff: Option<String>,
    pending: Option<Action>,
    tuned: Option<String>,
    occupied: Vec<String>,
    /// Whether the runway allows line-up, take-off, landing and crossing now, and the decision.
    permits: Vec<Result<(), Blocked>>,
    decisions: [Option<&'static str>; 2],
    runways: Vec<Option<String>>,
    connected: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct State {
    pub phase: Phase,
    pub phase_since: f64,
    /// Changes of ground contact are only believed after a while.
    pub grounded: bool,
    pub ground_change: Option<f64>,
    pub roll_peak_kt: f64,
    pub climbing_since: Option<f64>,
    pub rules: Option<FlightRules>,
    pub dep: Option<String>,

    pub active: Option<Station>,
    pub handoff: Option<Handoff>,
    pub pending: Option<Pending>,
    /// Since when the active controller's frequency is not tuned.
    pub away_since: Option<f64>,
    pub contacted: BTreeSet<String>,
    /// End of the last transmission, by its estimated duration.
    pub quiet_at: f64,
    /// Nothing unasked before this, after an "unable".
    pub hold_off: f64,
    pub last_said: Option<(Station, Action)>,
    pub said: u64,
    pub lost: bool,
    pub emergency: Emergency,
    pub squawk_seen: Option<u16>,
    pub expected: Option<Station>,

    pub ifr_cleared: bool,
    pub assigned: Assigned,
    pub alt_captured: bool,
    pub alt_off_since: Option<f64>,
    pub alt_warned: Option<f64>,
    pub dep_runway: Option<String>,
    pub arr_runway: Option<String>,
    pub ready: bool,
    pub pushed: bool,
    /// Runway clearance read back and not yet used up, cancelled or replaced.
    pub grant: Option<Action>,
    /// The last instructions accepted, with who gave them.
    pub accepted: Vec<(String, Action)>,
    /// Emergency on the ground: nothing more is cleared until the pilot asks.
    pub held: bool,
    /// Lined up on this one instead of the assigned runway.
    pub wrong_runway: Option<String>,
    pub wrong_told: bool,
    /// First seen moving along a runway: it may be taking off or landing.
    pub unsure: bool,
    pub landed: bool,
    pub ended: bool,
    pub touch_and_go: bool,
    pub told_continue: bool,
    pub approach_cleared: bool,
    pub arrival_told: bool,
    pub radar_contact: Option<String>,
    pub radar_role: Option<Role>,
    /// Setting now, and the one said last.
    pub qnh: Option<Altimeter>,
    pub qnh_told: Option<Altimeter>,
    pub direct_given: bool,
    /// Leg being flown: from where, to which fix, since when.
    pub leg: Option<(LatLon, LatLon, f64)>,
    pub off_leg_since: Option<f64>,
    pub off_leg_warned: Option<f64>,
    pub vector_at: f64,
    pub exit_told: bool,

    pub monitor: TaxiMonitor,
    pub route: Option<TaxiRoute>,
    /// Runway the aircraft waits to cross, by id.
    pub crossing: Option<String>,
    pub crossed: Vec<String>,
    pub resume_taxi: bool,
    pub off_route: bool,
    pub taxi_done: bool,

    pub runways: BTreeMap<String, RunwayMemory>,
    pub atis: BTreeMap<String, AtisState>,
    pub atis_heard: Option<(String, char)>,
    pub info_reported: bool,
    /// (time, x, y) wind samples in knots.
    pub winds: Vec<(f64, f64, f64)>,
    pub traffic_told: BTreeMap<u32, f64>,
    pub alerted: BTreeSet<Role>,
}

impl State {
    fn new() -> Self {
        Self {
            phase: Phase::Initializing,
            phase_since: 0.0,
            grounded: true,
            ground_change: None,
            roll_peak_kt: 0.0,
            climbing_since: None,
            rules: None,
            dep: None,
            active: None,
            handoff: None,
            pending: None,
            away_since: None,
            contacted: BTreeSet::new(),
            quiet_at: 0.0,
            hold_off: 0.0,
            last_said: None,
            said: 0,
            lost: false,
            emergency: Emergency::None,
            squawk_seen: None,
            expected: None,
            ifr_cleared: false,
            assigned: Assigned::default(),
            alt_captured: false,
            alt_off_since: None,
            alt_warned: None,
            dep_runway: None,
            arr_runway: None,
            ready: false,
            pushed: false,
            grant: None,
            accepted: vec![],
            held: false,
            wrong_runway: None,
            wrong_told: false,
            unsure: false,
            landed: false,
            ended: false,
            touch_and_go: false,
            told_continue: false,
            approach_cleared: false,
            arrival_told: false,
            radar_contact: None,
            radar_role: None,
            qnh: None,
            qnh_told: None,
            direct_given: false,
            leg: None,
            off_leg_since: None,
            off_leg_warned: None,
            vector_at: f64::NEG_INFINITY,
            exit_told: false,
            monitor: TaxiMonitor::default(),
            route: None,
            crossing: None,
            crossed: vec![],
            resume_taxi: false,
            off_route: false,
            taxi_done: false,
            runways: BTreeMap::new(),
            atis: BTreeMap::new(),
            atis_heard: None,
            info_reported: false,
            winds: vec![],
            traffic_told: BTreeMap::new(),
            alerted: BTreeSet::new(),
        }
    }
}

/// The controllers. Cloning it copies the whole situation.
#[derive(Clone, Debug)]
pub struct Engine {
    pub(crate) cfg: EngineConfig,
    pub(crate) st: State,
    pub(crate) version: u64,
    pub(crate) key: Option<Key>,
    /// Time that passed while connected and not paused.
    pub(crate) clock: f64,
    pub(crate) last_now: Option<f64>,
    last_seen: Option<(f64, LatLon, f64)>,
    title: Option<String>,
    pub(crate) callsign: Callsign,
    /// Station picked by the user for a radio, and the frequency it was picked on.
    pub(crate) choices: BTreeMap<u8, (String, Option<Hz>)>,
    pub(crate) strips: Vec<(u64, Strip)>,
    pub(crate) next_strip: u64,
}

impl Engine {
    pub fn new(cfg: EngineConfig) -> Self {
        let callsign = cfg.callsign.clone().unwrap_or(Callsign {
            written: String::new(),
            airline: None,
        });
        Self {
            cfg,
            st: State::new(),
            version: 0,
            key: None,
            clock: 0.0,
            last_now: None,
            last_seen: None,
            title: None,
            callsign,
            choices: BTreeMap::new(),
            strips: vec![],
            next_strip: 0,
        }
    }

    /// The user picked a station on a shared frequency; `None` undoes it.
    pub fn retune(&mut self, com: u8, choice: Option<String>) {
        match choice {
            Some(id) => self.choices.insert(com, (id, None)),
            None => self.choices.remove(&com),
        };
    }

    /// The pilot is on the push-to-talk or being transcribed: silence does not count against them.
    pub fn pilot_talking(&mut self) {
        self.st.quiet_at = self.st.quiet_at.max(self.clock);
    }

    /// Phases, timers, handoffs, deviations, ATIS and everything a controller says unasked.
    pub fn tick(&mut self, w: &World) -> Vec<Output> {
        let mut out = Vec::new();
        let dt = self.last_now.map_or(0.0, |t| (w.now - t).max(0.0));
        self.last_now = Some(w.now);
        if !w.connected || w.ac.paused || !sane(w) {
            return out;
        }
        self.clock += dt;
        self.identify(w, &mut out);
        self.detect_jump(w, &mut out);
        if w.airports.loaded().is_empty() {
            return out;
        }
        self.keep_choices(w);
        self.watch_weather(w, &mut out);
        self.watch_surface(w, &mut out);
        self.update_phase(w, &mut out);
        self.watch_squawk(w, &mut out);
        if !self.st.ended {
            self.revalidate(w, &mut out);
            self.watch_radio(w, &mut out);
            self.watch_deviations(w, &mut out);
            self.speak_unasked(w, &mut out);
            self.st.expected = self.expected_station(w);
        }
        self.touch(w);
        out
    }

    /// Seconds on the engine's own clock at `w`.
    pub(crate) fn time(&self, w: &World) -> f64 {
        let since = self.last_now.map_or(0.0, |t| (w.now - t).max(0.0));
        if w.connected && !w.ac.paused {
            self.clock + since
        } else {
            self.clock
        }
    }

    fn identify(&mut self, w: &World, out: &mut Vec<Output>) {
        let ident = &w.ac.ident;
        if self.cfg.callsign.is_none() {
            let (airline, number) = (ident.airline.trim(), ident.flight_number.trim());
            self.callsign = if !airline.is_empty() && !number.is_empty() {
                Callsign {
                    written: format!("{airline} {number}"),
                    airline: Some((airline.into(), number.into())),
                }
            } else {
                Callsign {
                    written: ident.atc_id.trim().into(),
                    airline: None,
                }
            };
        }
        if self.title.as_ref().is_some_and(|t| *t != ident.title) {
            // Equipment is another one: what was agreed with the old aircraft no longer holds.
            // The plan and the code stay, the clearances for this moment do not (doc 05 §14, 8).
            self.drop_pending();
            self.void_grant(w);
            self.st.contacted.clear();
            self.st.assigned.alt_ft = None;
            self.st.assigned.heading_mag = None;
            out.push(Output::Alert(Alert::AircraftChanged));
        }
        if self.title.as_ref() != Some(&ident.title) {
            self.title = Some(ident.title.clone());
        }
    }

    fn detect_jump(&mut self, w: &World, out: &mut Vec<Output>) {
        if let Some((t, pos, gs)) = self.last_seen {
            let hours = (w.now - t).max(0.0) / 3600.0;
            let possible = gs.max(w.ac.gs_kt).max(50.0) * hours * 1.5 + 0.5;
            if distance_nm(pos, w.ac.pos) > possible {
                self.reset(w);
                out.push(Output::Route(None));
                out.push(Output::Alert(Alert::SessionReset));
            }
        }
        self.last_seen = Some((w.now, w.ac.pos, w.ac.gs_kt));
    }

    /// New session: nothing said before is still valid.
    pub(crate) fn reset(&mut self, w: &World) {
        self.drop_pending();
        self.st = State::new();
        self.st.grounded = w.ac.on_ground;
        self.st.quiet_at = self.clock;
        self.st.phase_since = self.clock;
    }

    fn keep_choices(&mut self, w: &World) {
        let radios = w.radios;
        self.choices.retain(|com, (_, on)| {
            let Some(r) = radios.com.iter().find(|r| r.index == *com) else {
                return false;
            };
            *on.get_or_insert(r.active) == r.active
        });
    }

    /// Bumps the version when something a plan depends on changed.
    pub(crate) fn touch(&mut self, w: &World) {
        let key = self.key_of(w);
        if self.key.as_ref() != Some(&key) {
            self.version += 1;
            self.key = Some(key);
        }
        self.check_invariants();
    }

    pub(crate) fn key_of(&self, w: &World) -> Key {
        let occupied = |a: &atc_airport::Airport| {
            a.runways
                .iter()
                .filter(|r| self.occupied(w, a, &r.id))
                .map(|r| format!("{} {}", a.icao, r.id))
                .collect::<Vec<_>>()
        };
        Key {
            phase: self.st.phase,
            active: self.st.active.as_ref().map(|s| s.id.clone()),
            handoff: self.st.handoff.as_ref().map(|h| h.to.id.clone()),
            pending: self.st.pending.as_ref().map(|p| p.action.clone()),
            tuned: self.tuned(w).map(|s| s.id),
            occupied: w.airports.loaded().iter().flat_map(occupied).collect(),
            runways: w
                .airports
                .loaded()
                .iter()
                .map(|a| self.runway_in_use(w, a))
                .collect(),
            permits: self.permits(w),
            decisions: [self.departure(w), self.landing(w)].map(|a| a.map(|a| a.name())),
            connected: w.connected,
        }
    }

    fn permits(&self, w: &World) -> Vec<Result<(), Blocked>> {
        let (dep, arr) = (self.near(w), self.arr(w));
        let mut ask: Vec<Action> = Vec::new();
        if let Some(runway) = dep.and_then(|a| self.departure_runway(w, a)) {
            let wind = None;
            ask.push(Action::LineUp {
                runway: runway.clone(),
            });
            ask.push(Action::Takeoff { runway, wind });
        }
        if let Some(runway) = arr.and_then(|a| self.landing_runway(w, a)) {
            ask.push(Action::Land { runway, wind: None });
        }
        if let Some(id) = &self.st.crossing {
            let runway = dep.and_then(|a| crate::surface::spoken_end(a, id));
            ask.extend(runway.map(|runway| Action::CrossRunway { runway }));
        }
        ask.extend(self.st.pending.as_ref().map(|p| p.action.clone()));
        ask.extend(self.st.grant.clone());
        ask.iter().map(|a| self.runway_permit(w, a)).collect()
    }

    /// Doc 05 §4.4. A state that breaks them is put right: the flight goes on.
    fn check_invariants(&mut self) {
        let active = self.st.active.as_ref().map(|s| s.id.clone());
        let own = |h: &mut Handoff| active.as_ref() == Some(&h.to.id);
        self.st.handoff.take_if(own);
        let orphan = |p: &Pending| p.hard && active.as_ref() != Some(&p.station.id);
        if self.st.pending.as_ref().is_some_and(orphan) {
            self.drop_pending();
        }
    }

    pub(crate) fn render_ctx<'a>(&'a self, station: &'a Station) -> RenderCtx<'a> {
        RenderCtx {
            callsign: &self.callsign,
            station,
            profile: self.cfg.profile,
            transition_alt_ft: self.cfg.transition_alt_ft,
            seed: self.cfg.seed.wrapping_add(self.st.said),
            first_contact: !self.st.contacted.contains(&station.id),
        }
    }

    pub(crate) fn render(&self, station: &Station, action: &Action) -> Rendered {
        let mut ctx = self.render_ctx(station);
        let arrived = matches!(
            self.st.phase,
            Phase::Descent
                | Phase::Approach
                | Phase::Pattern
                | Phase::Final
                | Phase::GoAround
                | Phase::Landing
                | Phase::RunwayExit
                | Phase::TaxiIn
        );
        // The second farewell wishes a good flight in Portuguese.
        if arrived && matches!(action, Action::Handoff { .. }) && ctx.seed % 3 == 1 {
            ctx.seed += 1;
        }
        let owed = self.st.pending.as_ref().filter(|p| p.hard);
        match action {
            Action::RequestReadback { items } | Action::CorrectReadback { items }
                if let Some(p) = owed.filter(|p| p.failures > 0 || items.is_empty()) =>
            {
                self.ask_again(
                    p,
                    matches!(action, Action::CorrectReadback { .. }),
                    items,
                    &ctx,
                )
            }
            Action::AckEmergency { pan, .. } if self.st.grounded => {
                render_notice(Notice::EmergencyOnGround { pan: *pan }, None, &ctx)
            }
            // From one sector to the next radar service just goes on.
            Action::RadarContact { .. }
                if station.role == Role::Center
                    && self.st.radar_role == Some(Role::Center)
                    && self
                        .st
                        .radar_contact
                        .as_ref()
                        .is_some_and(|c| *c != station.id) =>
            {
                render_notice(Notice::Identified, None, &ctx)
            }
            _ => render(action, &ctx),
        }
    }

    /// Puts a transmission on the air and records what it changes.
    pub(crate) fn say(
        &mut self,
        w: &World,
        station: &Station,
        action: Action,
        rendered: Option<Rendered>,
        out: &mut Vec<Output>,
    ) {
        let rendered = rendered.unwrap_or_else(|| self.render(station, &action));
        let st = &mut self.st;
        st.contacted.insert(station.id.clone());
        st.said += 1;
        let start = st.quiet_at.max(self.clock);
        st.quiet_at = start + speech_s(&rendered.spoken);
        out.push(Output::Say {
            station: station.clone(),
            action: action.clone(),
            rendered,
        });
        let said = match &action {
            Action::Atis(_) => return,
            Action::Taxi { altimeter, .. }
            | Action::Descend { altimeter, .. }
            | Action::ExpectApproach { altimeter, .. }
            | Action::ClearApproach { altimeter, .. } => *altimeter,
            _ => None,
        };
        self.st.qnh_told = said.or(self.st.qnh_told);
        if !matches!(
            action,
            Action::RepeatLast | Action::ReadbackCorrect | Action::SayAgain | Action::Standby
        ) {
            self.st.last_said = Some((station.clone(), action.clone()));
        }
        self.record_issue(w, station, action, out);
    }

    pub(crate) fn drop_pending(&mut self) {
        if let Some(p) = self.st.pending.take() {
            self.close_strip(p.strip, StripState::Unconfirmed);
        }
    }

    pub(crate) fn taxi_events(&mut self, w: &World) -> Vec<TaxiEvent> {
        let Some(a) = self.near(w) else {
            return vec![];
        };
        self.st.monitor.update(a, w.ac)
    }
}

fn sane(w: &World) -> bool {
    let a = w.ac;
    [
        w.now,
        a.pos.lat,
        a.pos.lon,
        a.alt_msl_ft,
        a.alt_agl_ft,
        a.gs_kt,
        a.vs_fpm,
        a.hdg_true,
        a.track_true,
    ]
    .iter()
    .all(|v| v.is_finite())
}
