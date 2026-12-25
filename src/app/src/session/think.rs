//! Optional AI: it works on another thread and never holds a step.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use atc_contracts::atc::Station;
use atc_contracts::ui::AiStatus;
use atc_engine::TurnPlan;
use atc_phrase::{PmOrder, RenderCtx, validate};

use super::commands::mhz;
use super::{MAX_VOICE_SCALE, Session};
use crate::ai::{Ai, AiError, ChatCtx, Choice, ChooseCtx};

/// A little over the AI's own deadline. Real seconds.
const WAIT_S: f64 = 4.5;

pub(super) struct Thinking {
    kind: Kind,
    until: f64,
}

enum Kind {
    Turn(Box<TurnPlan>, Receiver<Result<Choice, AiError>>),
    Chat(Receiver<Result<String, AiError>>),
}

impl Session {
    /// Builds the client from the saved key; without one, or turned off, there is no AI.
    pub(super) fn load_key(&mut self) {
        self.finish_thinking(None);
        self.ai = None;
        self.has_key = false;
        let Some(deps) = &self.deps.ai else {
            return;
        };
        match deps.keys.load() {
            Ok(Some(key)) => {
                self.has_key = true;
                if self.settings.ai_enabled {
                    let (model, transport) = (&self.settings.ai_model, deps.transport.clone());
                    self.ai = Some(Arc::new(Ai::with_transport(model, key, transport)));
                }
            }
            Ok(None) => {}
            Err(why) => self.notify(&why),
        }
    }

    pub(super) fn ai_status(&self) -> AiStatus {
        match &self.ai {
            _ if !self.settings.ai_enabled => AiStatus::Off,
            None => AiStatus::Unavailable("falta guardar a chave".into()),
            Some(_) if self.thinking.is_some() => AiStatus::Thinking,
            Some(ai) => ai.status(),
        }
    }

    fn ready_ai(&self) -> Option<Arc<Ai>> {
        let ai = self.ai.as_ref().filter(|_| {
            !self.guard.stopped() && self.pace() <= MAX_VOICE_SCALE && self.talk.relay.is_none()
        })?;
        (ai.status() == AiStatus::Ready).then(|| ai.clone())
    }

    /// Lets the AI choose and word the answer; false when the engine must answer by itself.
    pub(super) fn think(&mut self, transcript: &str, plan: &TurnPlan) -> bool {
        let (Some(ai), Some(station), Some(callsign)) =
            (self.ready_ai(), plan.station.clone(), self.callsign())
        else {
            return false;
        };
        if plan.options.is_empty() {
            return false;
        }
        let (tx, rx) = channel();
        let (options, default) = (plan.options.clone(), plan.default);
        let (profile, transition_alt_ft) = (self.profile, self.settings.transition_alt_ft);
        let (transcript, situation) = (transcript.to_string(), self.situation());
        thread::spawn(move || {
            let ctx = RenderCtx {
                callsign: &callsign,
                station: &station,
                profile,
                transition_alt_ft,
                seed: 0,
                first_contact: false,
            };
            let check = |c: &Choice| {
                let o = options.get(c.option).ok_or("no such option")?;
                validate(&c.text, &o.rendered, &o.action, &ctx).map_err(|e| format!("{e:?}"))
            };
            let spoken: Vec<&str> = options.iter().map(|o| &*o.rendered.spoken).collect();
            let _ = tx.send(ai.choose(&ChooseCtx {
                transcript: &transcript,
                options: &spoken,
                default,
                profile,
                situation: &situation,
                check: &check,
            }));
        });
        self.start_thinking(Kind::Turn(Box::new(plan.clone()), rx));
        true
    }

    /// Conversation with the PM; false when there is no AI to do it.
    pub(super) fn chat(&mut self, transcript: &str) -> bool {
        self.finish_thinking(None);
        let Some(ai) = self.ready_ai() else {
            return false;
        };
        let (tx, rx) = channel();
        let (transcript, situation) = (transcript.to_string(), self.situation());
        thread::spawn(move || {
            let _ = tx.send(ai.chat(&ChatCtx {
                transcript: &transcript,
                situation: &situation,
            }));
        });
        self.start_thinking(Kind::Chat(rx));
        true
    }

    fn start_thinking(&mut self, kind: Kind) {
        let until = self.real.unwrap_or(0.0) + WAIT_S;
        self.thinking = Some(Thinking { kind, until });
    }

    pub(super) fn poll_ai(&mut self) {
        let Some(t) = &self.thinking else {
            return;
        };
        let late = self.real.unwrap_or(0.0) > t.until;
        let failed = |e| late || e == TryRecvError::Disconnected;
        match &t.kind {
            Kind::Turn(_, rx) => match rx.try_recv() {
                Ok(answer) => self.finish_thinking(answer.ok()),
                Err(e) if failed(e) => self.finish_thinking(None),
                Err(_) => {}
            },
            Kind::Chat(rx) => match rx.try_recv() {
                Ok(Ok(text)) => {
                    self.thinking = None;
                    self.say_intercom(&text);
                }
                Ok(Err(_)) => self.finish_thinking(None),
                Err(e) if failed(e) => self.finish_thinking(None),
                Err(_) => {}
            },
        }
    }

    /// Ends the turn with the AI's choice or, without one, in the engine's own words.
    pub(super) fn finish_thinking(&mut self, choice: Option<Choice>) {
        let Some(t) = self.thinking.take() else {
            return;
        };
        if choice.is_none()
            && let Some(ai) = &self.ai
        {
            ai.cancel();
        }
        match (t.kind, choice) {
            (Kind::Turn(plan, _), Some(c)) => self.answer(&plan, c.option, Some(c.text)),
            (Kind::Turn(plan, _), None) => self.answer(&plan, plan.default, None),
            (Kind::Chat(_), _) => {
                let cfg = self.pm_config();
                if let Some(w) = self.scene.world() {
                    let acts = self.pm.order(PmOrder::Unknown, &self.engine, &w, &cfg);
                    self.act(acts);
                }
            }
        }
    }

    /// The only facts the AI gets, one per line.
    fn situation(&self) -> String {
        let v = self.engine.view();
        let mut out = vec![
            format!("callsign={}", v.callsign),
            format!("phase={:?}", v.phase),
        ];
        let mut add = |name: &str, value: Option<String>| {
            out.extend(value.map(|v| format!("{name}={v}")));
        };
        let station = |s: &Station| format!("{} {}", s.name, mhz(s.freq));
        add("controller", v.active.as_ref().map(station));
        add("next_controller", v.expected.as_ref().map(station));
        add("departure_runway", v.departure_runway);
        add("landing_runway", v.landing_runway);
        add(
            "assigned_altitude_ft",
            v.assigned.alt_ft.map(|a| a.to_string()),
        );
        add("squawk", v.assigned.squawk.map(|s| format!("{s:04}")));
        add("origin", self.scene.plan.origin.clone());
        add("destination", self.scene.plan.destination.clone());
        if let Some(a) = &self.scene.ac {
            add("altitude_ft", Some(format!("{:.0}", a.alt_ind_ft)));
            add("ground_speed_kt", Some(format!("{:.0}", a.gs_kt)));
            add("heading", Some(format!("{:03.0}", a.hdg_mag)));
        }
        let last = self.log.len().saturating_sub(4);
        for l in &self.log[last..] {
            add("recent", Some(l.text.clone()));
        }
        out.join("\n")
    }
}
