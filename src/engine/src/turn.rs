//! One pilot transmission: what may be answered and what the answer changes (doc 05 §§8 to 10).

use atc_airport::Resolution;
use atc_contracts::atc::{Action, Item, Phase, Rendered, Role, Station, UnableReason};
use atc_contracts::geo::distance_nm;
use atc_contracts::sim::FlightRules;
use atc_phrase::{
    CallsignMatch, Intent, ParseCtx, Parsed, Readback, check_readback, parse, validate,
};

use crate::World;
use crate::controllers::{Next, is_radar, on_surface};
use crate::state::{Alert, Emergency, Engine, Output, Pending, SilentReason};
use crate::values::{round_to, speech_s};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TxFrom {
    Pilot,
    Pm,
}

/// A transmission on radio `com` (1 to 3).
#[derive(Clone, Debug, PartialEq)]
pub struct PilotTx {
    pub text: String,
    pub from: TxFrom,
    pub com: u8,
    pub low_confidence: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlannedAction {
    pub action: Action,
    pub rendered: Rendered,
}

/// Answers allowed to one transmission.
///
/// `options` is empty when silence is right: nobody is there, or the readback was complete.
/// `apply` must be called all the same, because the readback takes effect there.
#[derive(Clone, Debug, PartialEq)]
pub struct TurnPlan {
    pub version: u64,
    pub resolution: Resolution,
    pub station: Option<Station>,
    pub parsed: Parsed,
    pub options: Vec<PlannedAction>,
    pub default: usize,
    pub com: u8,
    pub from: TxFrom,
    pub low_confidence: bool,
}

/// Two frequencies closer than this are the same channel.
const CHANNEL_HZ: u32 = 12_500;

/// Result of a readback and what is still owed after it.
struct Verdict {
    result: Readback,
    left: Vec<Item>,
}

fn answers(role: Role) -> bool {
    !matches!(role, Role::Atis | Role::Awos | Role::Ctaf | Role::Multicom)
}

/// Informs, but never controls.
fn informs(role: Role) -> bool {
    matches!(role, Role::Unicom | Role::Fss)
}

fn asked_altitude(p: &Parsed) -> Option<i32> {
    p.items.iter().find_map(|i| match i {
        Item::Altitude(ft) => Some(*ft),
        _ => None,
    })
}

impl Engine {
    /// Vocabulary of the moment, for `parse` and for the recogniser's hints.
    pub fn parse_ctx(&self, w: &World) -> ParseCtx {
        let near: Vec<_> = w
            .airports
            .loaded()
            .iter()
            .filter(|a| {
                distance_nm(a.pos, w.ac.pos) < 60.0 || w.plan.destination.as_ref() == Some(&a.icao)
            })
            .collect();
        let mut names: Vec<String> = near
            .iter()
            .flat_map(|a| [a.name.clone(), a.icao.clone()])
            .collect();
        names.extend(w.plan.destination.clone());
        names.extend(self.fixes(w).map(|f| f.0.to_string()));
        names.extend(
            near.iter()
                .flat_map(|a| &a.procedures)
                .map(|p| p.name.clone()),
        );
        let ends = near.iter().flat_map(|a| &a.runways).flat_map(|r| &r.ends);
        let mut vias: Vec<String> = Vec::new();
        for a in &near {
            for name in a.graph.edges.iter().filter_map(|e| e.name.as_ref()) {
                if !vias.contains(name) {
                    vias.push(name.clone());
                }
            }
        }
        let stations = w.airports.stations_in_range(w.ac.pos, w.ac.alt_msl_ft);
        ParseCtx {
            callsign: Some(self.callsign.clone()),
            stations: stations.iter().map(|s| s.name.clone()).collect(),
            runways: ends.filter_map(|e| e.name.clone()).collect(),
            vias,
            names,
        }
    }

    pub fn plan_turn(&self, w: &World, tx: &PilotTx) -> TurnPlan {
        let parsed = parse(&tx.text, self.cfg.profile.lang(), &self.parse_ctx(w));
        self.plan(w, tx.com, tx.from, tx.low_confidence, parsed)
    }

    fn plan(
        &self,
        w: &World,
        com: u8,
        from: TxFrom,
        low_confidence: bool,
        parsed: Parsed,
    ) -> TurnPlan {
        let radio = w.radios.com.iter().find(|r| r.index == com);
        let resolution = radio.map_or(
            Resolution::Unknown(atc_airport::UnknownReason::RadioNotReceiving),
            |r| self.resolve(w, r),
        );
        let station = match &resolution {
            Resolution::Resolved { station, .. } => Some(station.clone()),
            _ => None,
        };
        let mut actions = Vec::new();
        if w.connected
            && let Some(s) = station.as_ref().filter(|s| answers(s.role))
        {
            actions = if low_confidence || matches!(parsed.callsign, CallsignMatch::Other(_)) {
                vec![Action::SayAgain]
            } else {
                self.answer(w, s, &parsed)
            };
        }
        let options = station.as_ref().map_or(vec![], |s| {
            let planned = |action: Action| PlannedAction {
                rendered: self.render(s, &action),
                action,
            };
            actions.into_iter().map(planned).collect()
        });
        TurnPlan {
            version: self.version,
            resolution,
            station,
            parsed,
            options,
            default: 0,
            com,
            from,
            low_confidence,
        }
    }

    /// Says option `option`, in the words of `text` when they carry exactly the same content.
    ///
    /// A plan made before something changed is made again once, keeping the same choice if it is
    /// still allowed.
    pub fn apply(
        &mut self,
        w: &World,
        plan: &TurnPlan,
        option: usize,
        text: Option<String>,
    ) -> Vec<Output> {
        let mut out = Vec::new();
        if !w.connected {
            return vec![Output::Silent(SilentReason::Disconnected)];
        }
        // Whoever heard it answers on that frequency; the pilot is no longer there.
        if let Some(heard) = &plan.station
            && let Some(radio) = w.radios.com.iter().find(|r| r.index == plan.com)
            && heard.freq.abs_diff(radio.active) >= CHANNEL_HZ
        {
            let complete = |v: &Verdict| v.result == Readback::Complete;
            if !plan.low_confidence
                && let Some(v) = self.verdict(heard, &plan.parsed).filter(complete)
            {
                self.settle(w, v, &mut out);
            }
            out.push(Output::Silent(SilentReason::Retuned));
            self.touch(w);
            return out;
        }
        let chosen = plan.options.get(option).map(|o| o.action.clone());
        let fresh = plan.version == self.version && self.key == Some(self.key_of(w));
        let again;
        let plan = if fresh {
            plan
        } else {
            self.touch(w);
            let parsed = plan.parsed.clone();
            again = self.plan(w, plan.com, plan.from, plan.low_confidence, parsed);
            &again
        };
        let Some(station) = plan.station.clone() else {
            out.push(Output::Silent(match &plan.resolution {
                Resolution::Ambiguous(who) => SilentReason::Ambiguous(who.clone()),
                Resolution::Unknown(why) if w.radios.com.iter().any(|r| r.index == plan.com) => {
                    SilentReason::Unresolved(*why)
                }
                _ => SilentReason::NoSuchRadio,
            }));
            return out;
        };
        if !answers(station.role) {
            out.push(Output::Silent(match station.role {
                Role::Atis | Role::Awos => SilentReason::Broadcast,
                _ => SilentReason::Uncontrolled,
            }));
            return out;
        }
        self.clock = self.time(w);
        self.last_now = Some(w.now);
        let talking = match plan.from {
            // The PM's voice is still to be synthesised; the pilot has already finished.
            TxFrom::Pm => speech_s(&plan.parsed.normalized),
            TxFrom::Pilot => 0.0,
        };
        self.st.quiet_at = self.st.quiet_at.max(self.clock + talking);

        let same = plan
            .options
            .iter()
            .find(|o| Some(&o.action) == chosen.as_ref());
        let option = same.or(plan.options.get(plan.default)).cloned();
        let redirects = matches!(
            option.as_ref().map(|o| &o.action),
            Some(Action::RedirectTo { .. })
        );
        let active = self.st.active.as_ref().is_some_and(|a| a.id == station.id);
        // Not understood: the answer is a question and nothing else changes.
        let noise = plan.low_confidence
            || matches!(plan.parsed.callsign, CallsignMatch::Other(_))
            || matches!(option.as_ref().map(|o| &o.action), Some(Action::SayAgain));
        if option.is_some() && !noise && !informs(station.role) && !redirects {
            self.take_over(w, &station, &mut out);
        } else if active {
            self.st.lost = false;
        }
        if !noise {
            self.absorb(w, &station, &plan.parsed, &mut out);
        }
        let Some(PlannedAction { action, rendered }) = option else {
            self.touch(w);
            return out;
        };
        // Taking the aircraft over or its words may have changed what is possible.
        let (action, rendered) = if self.runway_permit(w, &action).is_err() {
            let action = self.refusal(w, &action);
            (action.clone(), self.render(&station, &action))
        } else {
            (action, rendered)
        };
        let rendered = match text {
            Some(t)
                if Some(&action) == chosen.as_ref()
                    && validate(&t, &rendered, &action, &self.render_ctx(&station)).is_ok() =>
            {
                Rendered {
                    spoken: t.clone(),
                    written: t,
                    ..rendered
                }
            }
            _ => rendered,
        };
        let repeat = matches!(action, Action::RepeatLast);
        let goes_on = matches!(
            action,
            Action::RadarContact { .. } | Action::ReadbackCorrect
        );
        self.say(w, &station, action, Some(rendered), &mut out);
        if repeat && let Some((last, words)) = self.say_again(w, &station) {
            self.say(w, &station, last, words, &mut out);
        }
        if goes_on {
            self.follow_up(w, &mut out);
        }
        self.touch(w);
        out
    }

    /// Effects of what the pilot said, whatever the answer.
    fn absorb(&mut self, w: &World, s: &Station, p: &Parsed, out: &mut Vec<Output>) {
        let near = self.near(w).map(|a| a.icao.clone());
        if let (Some(letter), Some(icao)) = (p.info_letter, near)
            && self
                .st
                .atis
                .get(&icao)
                .is_some_and(|a| a.info.letter == letter)
        {
            self.st.info_reported = true;
        }
        // Any reply settles an instruction that needs no readback; it is in force already.
        let soft = |x: &mut Pending| !x.hard && x.station.id == s.id;
        self.st.pending.take_if(soft);
        match self.verdict(s, p) {
            Some(v) => {
                self.settle(w, v, out);
                return;
            }
            None if is_reply(p) => return,
            None => {}
        }
        let now = self.clock;
        let st = &mut self.st;
        if moves(p.intent) {
            st.held = false;
        }
        match p.intent {
            Intent::ReportReady | Intent::RequestTakeoff | Intent::RequestLineUp => {
                st.ready = true;
            }
            Intent::InitialCall if matches!(st.phase, Phase::HoldingShort | Phase::LinedUp) => {
                st.ready = true;
            }
            Intent::RequestVfrDeparture => {
                st.rules = Some(FlightRules::Vfr);
                st.landed = false;
                st.ready |= matches!(st.phase, Phase::HoldingShort | Phase::LinedUp);
            }
            Intent::RequestTouchAndGo => st.touch_and_go = true,
            Intent::RequestLanding => st.touch_and_go = false,
            Intent::ReportGoAround => {
                self.missed_approach();
            }
            Intent::Mayday | Intent::PanPan => {
                let level = if p.intent == Intent::Mayday {
                    Emergency::Mayday
                } else {
                    Emergency::Pan
                };
                self.declare(w, level, out);
            }
            Intent::CancelEmergency => {
                st.emergency = Emergency::None;
                st.held = false;
                out.push(Output::Alert(Alert::Emergency(Emergency::None)));
            }
            Intent::Unable => {
                st.hold_off = now + 60.0;
                st.ready = false;
                if matches!(&st.pending, Some(p) if matches!(p.action, Action::Handoff { .. })) {
                    st.handoff = None;
                }
                self.drop_pending();
            }
            Intent::Standby => st.quiet_at += 20.0,
            Intent::RequestFrequencyChange if self.rules(w) == FlightRules::Vfr => {
                self.drop_pending();
                self.st.active = None;
                self.st.handoff = None;
            }
            _ => {}
        }
    }

    fn settle(&mut self, w: &World, v: Verdict, out: &mut Vec<Output>) {
        if let Some(id) = self.st.pending.as_ref().and_then(|p| p.strip) {
            let wrong: &[Item] = match &v.result {
                Readback::Wrong(items) => items,
                _ => &[],
            };
            self.mark_strip(id, &v.left, wrong);
        }
        if v.result == Readback::Complete {
            self.acknowledge(w, out);
            return;
        }
        let Some(p) = &mut self.st.pending else {
            return;
        };
        p.failures += 1;
        p.repeats = 0;
        p.left = v.left;
        p.corrected |= matches!(v.result, Readback::Wrong(_));
        out.push(Output::ReadbackBad(v.result));
        if p.failures >= 2 {
            // The whole instruction is said again, so all of it is owed again.
            p.failures = 0;
            p.left = p.action.readback();
            out.push(Output::Alert(Alert::ReadbackFailed));
        }
    }

    /// `None` when the transmission is not a readback of what is pending with this station.
    fn verdict(&self, s: &Station, p: &Parsed) -> Option<Verdict> {
        let pending: &Pending = self.st.pending.as_ref().filter(|x| x.station.id == s.id)?;
        if !pending.hard {
            return None;
        }
        let mut all = pending.action.readback();
        // Only the altimeter setting is owed, but a runway said with it has to be the right one.
        if let Action::ExpectApproach { runway, .. } = &pending.action
            && p.items.iter().any(|i| matches!(i, Item::Runway(_)))
        {
            all.push(Item::Runway(runway.clone()));
        }
        let first = check_readback(&all, p);
        if !is_reply(p) && first != Readback::Complete {
            return None;
        }
        // Said once more, perhaps because nobody confirmed it. A new value for the same thing is
        // still a mistake.
        let known = |(by, a): &(String, Action)| {
            *by == s.id
                && a.name() != pending.action.name()
                && check_readback(&a.readback(), p) == Readback::Complete
        };
        if first != Readback::Complete && self.st.accepted.iter().any(known) {
            return None;
        }
        let owed = |items: &[Item]| -> Vec<Item> {
            pending
                .left
                .iter()
                .filter(|i| items.contains(i))
                .cloned()
                .collect()
        };
        let (result, left) = match first {
            Readback::Complete => (Readback::Complete, vec![]),
            Readback::Missing(m) => {
                let left = owed(&m);
                if left.is_empty() {
                    (Readback::Complete, left)
                } else {
                    (Readback::Missing(left.clone()), left)
                }
            }
            Readback::Wrong(wrong) => {
                let rest: Vec<Item> = all.iter().filter(|i| !wrong.contains(i)).cloned().collect();
                let mut left = wrong.clone();
                if let Readback::Missing(m) = check_readback(&rest, p) {
                    left.extend(owed(&m));
                }
                (Readback::Wrong(wrong), left)
            }
        };
        Some(Verdict { result, left })
    }

    /// Answers in order of preference.
    fn answer(&self, w: &World, s: &Station, p: &Parsed) -> Vec<Action> {
        use Intent as I;
        match p.intent {
            I::Mayday | I::PanPan => {
                return vec![self.emergency_reply(w, p.intent == I::PanPan)];
            }
            I::RadioCheck => return vec![Action::RadioCheck],
            I::SayAgain => {
                return vec![match self.say_again(w, s) {
                    Some(_) => Action::RepeatLast,
                    None => Action::SayAgain,
                }];
            }
            _ => {}
        }
        if informs(s.role) {
            let a = self.near(w).filter(|a| self.weather_valid(w, a));
            return vec![Action::WindAndRunway {
                runway: a.and_then(|a| self.runway_in_use(w, a)),
                wind: a.and_then(|_| self.wind(w)),
            }];
        }
        let active = self.st.active.as_ref().is_some_and(|a| a.id == s.id);
        if let Some(h) = self
            .st
            .handoff
            .as_ref()
            .filter(|h| h.to.id != s.id && !active)
        {
            return vec![Action::RedirectTo {
                name: h.to.name.clone(),
                freq: h.to.freq,
            }];
        }
        if let Some(v) = self.verdict(s, p) {
            let pending = self.st.pending.as_ref();
            let Some(pending) = pending else {
                return vec![];
            };
            let again = pending.failures >= 1;
            return match v.result {
                // The clearance ended meanwhile; `apply` says so.
                Readback::Complete if self.runway_permit(w, &pending.action).is_err() => vec![],
                Readback::Complete => {
                    let confirm =
                        pending.corrected || matches!(pending.action, Action::IfrClearance { .. });
                    confirm
                        .then_some(Action::ReadbackCorrect)
                        .into_iter()
                        .collect()
                }
                _ if again => vec![pending.action.clone()],
                Readback::Missing(_) => vec![Action::RequestReadback { items: v.left }],
                Readback::Wrong(items) => vec![Action::CorrectReadback { items }],
            };
        }
        if is_reply(p) {
            return vec![];
        }
        if p.intent == I::Unknown {
            return vec![Action::SayAgain];
        }
        if let Some(h) = self.st.handoff.as_ref().filter(|_| active)
            && !matches!(p.intent, I::Unable | I::Standby | I::CancelEmergency)
        {
            return vec![Action::Handoff {
                name: h.to.name.clone(),
                role: h.to.role,
                freq: h.to.freq,
            }];
        }
        let mut options = self.serve(w, s, p);
        if !options.is_empty() && !options.contains(&Action::SayAgain) {
            options.push(Action::SayAgain);
        }
        options
    }

    /// Requests and reports.
    fn serve(&self, w: &World, s: &Station, p: &Parsed) -> Vec<Action> {
        use Intent as I;
        use Phase as P;
        if self.st.held && moves(p.intent) {
            let mut later = self.clone();
            later.st.held = false;
            return later.serve(w, s, p);
        }
        let phase = self.st.phase;
        let unable = |reason| vec![Action::Unable { reason }];
        let or_no_data =
            |a: Option<Action>| a.map_or_else(|| unable(UnableReason::NoData), |a| vec![a]);
        let surface = on_surface(phase);
        let not_now = || unable(UnableReason::NotNow);
        match p.intent {
            I::RequestIfrClearance => self.need(w, s, Role::Clearance, || self.ifr_clearance(w)),
            I::RequestPushback => self.need(w, s, Role::Ground, || match phase {
                P::Parked | P::ClearanceDelivered => or_no_data(self.pushback(w)),
                _ => not_now(),
            }),
            I::RequestTaxi | I::RequestProgressiveTaxi | I::RequestParking => {
                self.need(w, s, Role::Ground, || {
                    if !surface || matches!(phase, P::TakeoffRoll | P::Landing) {
                        return not_now();
                    }
                    or_no_data(self.taxi(w).map(|t| t.0))
                })
            }
            I::RequestVfrDeparture => match phase {
                P::HoldingShort | P::LinedUp => {
                    self.need(w, s, Role::Tower, || self.takeoff_or_wait(w))
                }
                _ if !surface => not_now(),
                _ => self.need(w, s, Role::Ground, || {
                    or_no_data(self.taxi_out(w).map(|t| t.0))
                }),
            },
            I::RequestRunwayCrossing => {
                self.need(w, s, Role::Ground, || match self.next_surface(w, s) {
                    Some(Next::Say(a @ Action::CrossRunway { .. })) => vec![a],
                    _ if self.st.crossing.is_some() => unable(UnableReason::RunwayOccupied),
                    _ => not_now(),
                })
            }
            I::ReportReady | I::RequestTakeoff | I::RequestLineUp => match phase {
                P::HoldingShort | P::LinedUp => self.need(w, s, Role::Tower, || {
                    let runway = self.near(w).and_then(|a| self.departure_runway(w, a));
                    let enter = runway.map(|runway| Action::LineUp { runway });
                    match enter.filter(|_| p.intent == I::RequestLineUp && phase == P::HoldingShort)
                    {
                        Some(a) if self.runway_permit(w, &a).is_ok() => vec![a],
                        _ => self.takeoff_or_wait(w),
                    }
                }),
                P::TaxiOut => vec![Action::Roger],
                // "Ready" at the stand is ready to push or to taxi.
                P::Parked | P::ClearanceDelivered | P::Pushback => {
                    self.need(w, s, Role::Ground, || {
                        or_no_data(self.taxi_out(w).map(|t| t.0))
                    })
                }
                _ => not_now(),
            },
            I::InitialCall => self.first_call(w, s),
            I::RequestClimb if is_radar(s.role) => {
                let ft = asked_altitude(p).or_else(|| self.climb_target(w, s));
                let ok = |ft: &i32| {
                    !surface && ft % 500 == 0 && f64::from(*ft) > w.ac.alt_msl_ft && *ft <= 60_000
                };
                match ft.filter(ok) {
                    Some(alt_ft) => vec![Action::Climb { alt_ft }],
                    None => not_now(),
                }
            }
            I::RequestDescent if is_radar(s.role) => {
                match self
                    .asked_descent(w, s, asked_altitude(p))
                    .filter(|_| !surface)
                {
                    Some(alt_ft) => {
                        let altimeter = self.arr(w).and_then(|a| self.new_altimeter(w, a));
                        vec![Action::Descend { alt_ft, altimeter }]
                    }
                    None => not_now(),
                }
            }
            I::RequestDirect if is_radar(s.role) => {
                let said = p.normalized.to_lowercase();
                let named = self
                    .fixes(w)
                    .find(|(id, pos)| pos.is_some() && said.contains(&id.to_lowercase()))
                    .map(|f| f.0);
                or_no_data(
                    named
                        .or_else(|| Some(self.next_fix(w)?.0))
                        .map(|fix| Action::Direct { fix: fix.into() }),
                )
            }
            I::RequestClimb | I::RequestDescent | I::RequestDirect | I::RequestVectors
                if !is_radar(s.role) =>
            {
                match self.role_needed(w).filter(|r| is_radar(*r)) {
                    Some(role) => self.elsewhere(w, s, role),
                    None => unable(UnableReason::NotMyRole),
                }
            }
            I::RequestVectors | I::RequestApproach => self.need(w, s, Role::Approach, || {
                let Some(a) = self.arr(w).filter(|_| !surface) else {
                    return not_now();
                };
                let Some(runway) = self.landing_runway(w, a) else {
                    return unable(UnableReason::NoData);
                };
                if distance_nm(a.pos, w.ac.pos) > self.cfg.params.approach_nm {
                    return not_now();
                }
                match self.approach_for(a, &runway) {
                    Some(x) if p.intent == I::RequestApproach => {
                        let name = x.name.clone();
                        vec![if self.can_intercept(w, a, &runway) {
                            let altimeter = self.new_altimeter(w, a);
                            Action::ClearApproach {
                                name,
                                runway,
                                altimeter,
                            }
                        } else {
                            // First a heading to the final course.
                            self.vector(w, a, &runway)
                                .unwrap_or(Action::ExpectApproach {
                                    name,
                                    runway,
                                    altimeter: self.st.qnh,
                                })
                        }]
                    }
                    _ => self.vector(w, a, &runway).map_or_else(not_now, |v| vec![v]),
                }
            }),
            I::RequestLanding | I::RequestTouchAndGo | I::ReportEstablished => {
                if surface {
                    return not_now();
                }
                let mut later = self.clone();
                later.st.touch_and_go = p.intent == I::RequestTouchAndGo
                    || (self.st.touch_and_go && p.intent != I::RequestLanding);
                self.need(w, s, Role::Tower, || or_no_data(later.landing(w)))
            }
            I::ReportGoAround => {
                let Some(a) = self.arr(w) else {
                    return vec![Action::Roger];
                };
                match self.landing_runway(w, a) {
                    Some(r) if self.serves(w, s, Role::Tower) => vec![self.go_around(a, r)],
                    _ => vec![Action::Roger],
                }
            }
            I::ReportRunwayVacated => {
                if self.serves(w, s, Role::Ground) {
                    return match self.st.taxi_done {
                        true => vec![Action::Roger],
                        false => or_no_data(self.taxi(w).map(|t| t.0)),
                    };
                }
                match self.hand(w, s, Role::Ground) {
                    Some(Next::Say(a)) => vec![a],
                    _ => vec![Action::Roger],
                }
            }
            I::RequestFrequencyChange => {
                if self.rules(w) == FlightRules::Vfr {
                    return vec![Action::Roger];
                }
                match self.role_needed(w).and_then(|r| self.hand(w, s, r)) {
                    Some(Next::Say(a)) => vec![a],
                    _ => not_now(),
                }
            }
            I::RequestWeather => {
                let a = self.near(w).filter(|a| self.weather_valid(w, a));
                or_no_data(a.map(|a| Action::WindAndRunway {
                    runway: self.runway_in_use(w, a),
                    wind: self.wind(w),
                }))
            }
            I::Standby => vec![],
            _ => vec![Action::Roger],
        }
    }

    /// `f` when this station does the job, else where to ask.
    fn need(
        &self,
        w: &World,
        s: &Station,
        role: Role,
        f: impl FnOnce() -> Vec<Action>,
    ) -> Vec<Action> {
        if self.serves(w, s, role) {
            f()
        } else {
            self.elsewhere(w, s, role)
        }
    }

    fn elsewhere(&self, w: &World, s: &Station, role: Role) -> Vec<Action> {
        let active = self.st.active.as_ref().is_some_and(|a| a.id == s.id);
        vec![match self.station_for(w, role) {
            Some(to) if to.id != s.id => {
                // Its turn has come anyway, so this is an ordinary handoff.
                if active && self.role_needed(w) == Some(role) {
                    Action::Handoff {
                        name: to.name.clone(),
                        role: to.role,
                        freq: to.freq,
                    }
                } else {
                    Action::RedirectTo {
                        name: to.name.clone(),
                        freq: to.freq,
                    }
                }
            }
            _ => Action::Unable {
                reason: UnableReason::NotMyRole,
            },
        }]
    }

    fn ifr_clearance(&self, w: &World) -> Vec<Action> {
        let unable = |reason| vec![Action::Unable { reason }];
        let Some(limit) = self.destination_name(w) else {
            return unable(UnableReason::NoFlightPlan);
        };
        if on_surface(self.st.phase)
            && !matches!(
                self.st.phase,
                Phase::Parked
                    | Phase::ClearanceDelivered
                    | Phase::Pushback
                    | Phase::TaxiOut
                    | Phase::HoldingShort
            )
        {
            return unable(UnableReason::NotNow);
        }
        if !w.ac.on_ground {
            let level = round_to(w.ac.alt_msl_ft, 1000.0);
            return vec![Action::IfrClearance {
                limit,
                sid: None,
                runway: None,
                initial_alt_ft: self.cruise(w).unwrap_or(level),
                squawk: self.squawk(w),
                dep_freq: None,
            }];
        }
        let Some(a) = self.near(w) else {
            return unable(UnableReason::NoData);
        };
        let runway = self.departure_runway(w, a);
        vec![Action::IfrClearance {
            limit,
            sid: runway.as_ref().and_then(|r| self.sid_for(w, a, r)),
            runway,
            initial_alt_ft: self.initial_altitude(w, a),
            squawk: self.squawk(w),
            dep_freq: self.station_for(w, Role::Departure).map(|s| s.freq),
        }]
    }

    fn takeoff_or_wait(&self, w: &World) -> Vec<Action> {
        vec![self.departure(w).unwrap_or(Action::HoldPosition)]
    }

    fn first_call(&self, w: &World, s: &Station) -> Vec<Action> {
        use Phase as P;
        let phase = self.st.phase;
        let surface = on_surface(phase);
        let right_place = || match self.role_needed(w) {
            Some(role) if !self.serves(w, s, role) => self.elsewhere(w, s, role),
            _ => vec![Action::Roger],
        };
        if is_radar(s.role) {
            if surface {
                return right_place();
            }
            let arriving = self.arriving(w);
            let mine = if arriving {
                self.serves(w, s, Role::Approach) || self.serves(w, s, Role::Center)
            } else {
                self.serves(w, s, Role::Departure) || self.serves(w, s, Role::Center)
            };
            if !mine {
                return right_place();
            }
            if self.st.radar_contact.as_ref() == Some(&s.id) {
                return vec![Action::Roger];
            }
            return vec![Action::RadarContact {
                position: self.position_text(w),
            }];
        }
        match phase {
            P::HoldingShort | P::LinedUp if self.serves(w, s, Role::Tower) => {
                self.takeoff_or_wait(w)
            }
            P::TaxiIn if self.serves(w, s, Role::Ground) && !self.st.taxi_done => {
                self.taxi(w).map_or(vec![Action::Roger], |t| vec![t.0])
            }
            P::Approach | P::Pattern | P::Final | P::Descent | P::Enroute | P::Departure
                if self.serves(w, s, Role::Tower)
                    && self.arr(w).is_some_and(|a| a.icao == s.airport) =>
            {
                self.landing(w).map_or(vec![Action::Roger], |a| vec![a])
            }
            // Going up or coming down: only the pilot knows.
            P::TakeoffRoll if self.st.unsure => vec![Action::SayAgain],
            _ => right_place(),
        }
    }
}

/// Asks to move on the ground.
fn moves(intent: Intent) -> bool {
    matches!(
        intent,
        Intent::ReportReady
            | Intent::RequestTakeoff
            | Intent::RequestLineUp
            | Intent::RequestTaxi
            | Intent::RequestProgressiveTaxi
            | Intent::RequestParking
            | Intent::RequestPushback
            | Intent::RequestRunwayCrossing
            | Intent::RequestVfrDeparture
    )
}

/// Answers rather than asks.
fn is_reply(p: &Parsed) -> bool {
    matches!(
        p.intent,
        Intent::Readback
            | Intent::Acknowledge
            | Intent::Affirm
            | Intent::Negative
            | Intent::Correction
    ) || (p.intent == Intent::Unknown && !p.items.is_empty())
}
