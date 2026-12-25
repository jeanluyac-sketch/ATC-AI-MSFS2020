//! What the window asks for, and every write to the simulator, always through `Guard`.

use std::collections::VecDeque;

use atc_contracts::atc::{Origin, Speaker};
use atc_contracts::guard::{
    ApprovedCommand, AuditRecord, CommandRequest, Decision, Deny, RequestedBy, SimCommand,
};
use atc_contracts::sim::{FlightPlan, Hz, SimLink};
use atc_contracts::ui::{ApiKey, Proposal, PttKind, Settings, UiCommand};
use atc_engine::TxFrom;
use atc_phrase::{PmOrder, parse_intercom, station_name};

use super::{Expect, Link, Session, Shown};
use crate::ptt::Ptt;
use crate::store::Store;

/// The radios must show a new value within this time.
const CONFIRM_S: f64 = 3.0;

/// Records kept in memory.
const MAX_TRAIL: usize = 500;

/// Written before the command goes out; a failure refuses it. The demonstration has no real
/// aircraft, so there the memory is enough.
fn audit<'a>(
    store: &'a mut Option<Store>,
    trail: &'a mut VecDeque<AuditRecord>,
    link: &Link,
) -> impl FnMut(&AuditRecord) -> bool + use<'a> {
    let demo = matches!(link, Link::Demo(_));
    move |r| {
        if store.as_mut().is_some_and(|s| s.audit(r)) {
            return true;
        }
        if demo {
            trail.truncate(MAX_TRAIL - 1);
            trail.push_front(r.clone());
        }
        demo
    }
}

/// "121.900".
pub(super) fn mhz(hz: Hz) -> String {
    format!("{}.{:03}", hz / 1_000_000, hz % 1_000_000 / 1000)
}

impl Session {
    pub fn command(&mut self, c: UiCommand) {
        match c {
            UiCommand::PttDown(kind) => self.ptt_down(kind),
            UiCommand::PttUp(kind) => self.ptt_up(Some(kind)),
            UiCommand::CapturePtt(kind) => {
                self.captured = None;
                self.capture = self.deps.ptt.as_ref().map(|p| (kind, p.capture_next()));
            }
            UiCommand::CancelCapture => {
                self.captured = None;
                if self.capture.take().is_some() && self.deps.ptt.is_some() {
                    // The old thread would swallow the next key.
                    let s = &self.settings;
                    self.deps.ptt = Some(Ptt::start(s.ptt_radio, s.ptt_intercom));
                }
            }
            UiCommand::RefreshDevices => self.list_devices(),
            UiCommand::InstallVoice(lang) => self.install_voice(lang),
            UiCommand::Typing(on) => self.typing = on,
            UiCommand::ClearHistory => {
                let done = self.deps.store.as_mut().is_none_or(|s| s.clear_history());
                self.keep_history();
                self.notify(if done {
                    "Histórico de conversas apagado."
                } else {
                    "Não consegui apagar todo o histórico: há outro ATC AI aberto?"
                });
            }
            UiCommand::SendText { kind, text } => {
                let text = text.trim();
                match kind {
                    _ if text.is_empty() => {}
                    PttKind::Radio => self.transmit(text, TxFrom::Pilot, false),
                    PttKind::Intercom => self.intercom(text),
                }
            }
            UiCommand::Repeat => self.ask_repeat(),
            UiCommand::Tune { com, hz, active } => self.by_user(if active {
                SimCommand::SetActive { com, hz }
            } else {
                SimCommand::SetStandby { com, hz }
            }),
            UiCommand::Swap { com } => self.by_user(SimCommand::Swap { com }),
            UiCommand::SelectTransmitter { com } => {
                self.by_user(SimCommand::SelectTransmitter { com });
            }
            UiCommand::SetSquawk(code) => self.by_user(SimCommand::SetSquawk { code }),
            UiCommand::ChooseStation { com, station } => self.engine.retune(com, Some(station)),
            UiCommand::Approve(id) => self.approve(id),
            UiCommand::Reject(id) => self.reject(id),
            UiCommand::Stop => self.stop(),
            UiCommand::Resume => self.guard.release(),
            UiCommand::SetPmLevel(level) => self.user_level(level.min(3)),
            UiCommand::SetPlan {
                origin,
                destination,
                rules,
                cruise_ft,
            } => {
                let icao =
                    |s: String| Some(s.trim().to_ascii_uppercase()).filter(|s| !s.is_empty());
                let (origin, destination) = (icao(origin), icao(destination));
                let old = &self.scene.plan;
                let same = (&origin, &destination) == (&old.origin, &old.destination);
                self.set_plan(FlightPlan {
                    rules: Some(rules),
                    cruise_ft: Some(cruise_ft).filter(|c| *c > 0),
                    // The route is still good when only the numbers changed.
                    waypoints: if same { old.waypoints.clone() } else { vec![] },
                    origin,
                    destination,
                    source: Origin::User,
                });
            }
            UiCommand::SetTimeScale(x) => {
                if self.is_demo() && x.is_finite() {
                    self.scale = x.clamp(1.0, 60.0);
                    self.check_speed();
                } else if !self.is_demo() {
                    self.notify("Só a demonstração pode ser acelerada.");
                }
            }
            UiCommand::StartDemo => self.start_demo(),
            UiCommand::UseMsfs => self.use_msfs(),
            UiCommand::EndFlight => self.begin(Link::None),
            UiCommand::SaveSettings(new) => self.save_settings(*new),
            UiCommand::SetApiKey(key) => self.set_key(Some(key)),
            UiCommand::ClearApiKey => self.set_key(None),
        }
    }

    fn set_key(&mut self, key: Option<ApiKey>) {
        let Some(ai) = &self.deps.ai else {
            return;
        };
        let done = match key {
            Some(key) => ai.keys.save(key),
            None => ai.keys.clear(),
        };
        if let Err(why) = done {
            self.notify(&why);
        }
        self.load_key();
    }

    fn save_settings(&mut self, mut new: Settings) {
        // The level comes in `SetPmLevel`; here it may be the one of a demonstration.
        new.pm_level = self.settings.pm_level;
        let old = std::mem::replace(&mut self.settings, new.clone());
        let saved = self.deps.store.as_ref().map(|s| s.save_settings(&new));
        if let Some(Err(why)) = saved {
            self.notify(&why);
        }
        if let Some(audio) = &mut self.deps.audio
            && (&old.input_device, &old.output_device) != (&new.input_device, &new.output_device)
        {
            audio.set_devices(new.input_device.as_deref(), new.output_device.as_deref());
        }
        if let Some(ptt) = &self.deps.ptt
            && (old.ptt_radio, old.ptt_intercom) != (new.ptt_radio, new.ptt_intercom)
        {
            ptt.bind(new.ptt_radio, new.ptt_intercom);
        }
        if let Some(voice) = &mut self.deps.voice {
            voice.set_idle(new.voice_idle_s);
        }
        if (old.ai_enabled, &old.ai_model) != (new.ai_enabled, &new.ai_model) {
            self.load_key();
        }
        if old.save_history != new.save_history {
            self.keep_history();
        }
        let speech = |s: &Settings| (s.profile, s.transition_alt_ft);
        if matches!(self.link, Link::None) {
            self.profile = new.profile;
        } else if speech(&old) != speech(&new) {
            self.notify("A fraseologia e a altitude de transição novas valem no próximo voo.");
        }
        self.check_voice();
    }

    /// In the demonstration the level lasts only until it ends.
    fn user_level(&mut self, level: u8) {
        self.set_level(level);
        if self.is_demo() || self.settings.pm_level == level {
            return;
        }
        self.settings.pm_level = level;
        let saved = (self.deps.store.as_ref()).map(|s| s.save_settings(&self.settings));
        if let Some(Err(why)) = saved {
            self.notify(&why);
        }
    }

    pub(super) fn set_level(&mut self, level: u8) {
        self.pm_level = level;
        self.proposals.clear();
        self.guard.set_pm_level(
            level,
            self.scene.now,
            &mut audit(&mut self.deps.store, &mut self.trail, &self.link),
        );
    }

    /// Everything in the same step: commands refused, silence, no AI and no proposal.
    fn stop(&mut self) {
        self.guard.stop(
            self.scene.now,
            &mut audit(&mut self.deps.store, &mut self.trail, &self.link),
        );
        self.proposals.clear();
        self.expects.clear();
        self.silence();
        // What the pilot said still counts, so the turn ends in the engine's words, unvoiced.
        self.finish_thinking(None);
    }

    fn by_user(&mut self, cmd: SimCommand) {
        let Some(w) = self.scene.world() else {
            return self.notify("Ainda não há conexão com o simulador.");
        };
        let grounded = self.engine.grounded(&w);
        let req = CommandRequest {
            by: RequestedBy::User,
            cmd,
        };
        let now = self.scene.now;
        let decision = self.guard.request(
            req,
            &grounded,
            now,
            &mut audit(&mut self.deps.store, &mut self.trail, &self.link),
        );
        match decision {
            Decision::Approved(ok) => self.execute(&ok),
            Decision::Denied(why) => self.refused(why),
            Decision::NeedsConfirmation { .. } => {}
        }
    }

    pub(super) fn propose(&mut self, cmd: SimCommand) {
        let Some(w) = self.scene.world() else {
            return;
        };
        let grounded = self.engine.grounded(&w);
        let req = CommandRequest {
            by: RequestedBy::Pm,
            cmd,
        };
        let now = self.scene.now;
        let decision = self.guard.request(
            req,
            &grounded,
            now,
            &mut audit(&mut self.deps.store, &mut self.trail, &self.link),
        );
        // A refusal is in the audit; the PM proposes again later if it is still due.
        let Decision::NeedsConfirmation { id, expires } = decision else {
            return;
        };
        self.proposals.push(Proposal {
            id,
            cmd,
            text: self.describe(cmd),
            expires,
        });
        if self.crew() {
            self.approve(id);
        }
    }

    fn describe(&self, cmd: SimCommand) -> String {
        let at = |hz: Hz| {
            let mut all = self
                .scene
                .airports
                .loaded()
                .iter()
                .flat_map(|a| &a.stations);
            let expected = self.engine.view().expected.filter(|s| s.freq == hz);
            let who = expected.or_else(|| all.find(|s| s.freq == hz).cloned());
            who.map_or(mhz(hz), |s| {
                format!("{} ({})", mhz(hz), station_name(&s, self.profile))
            })
        };
        match cmd {
            SimCommand::SetActive { com, hz } => format!("Sintonizar {} no COM{com}", at(hz)),
            SimCommand::SetStandby { com, hz } => {
                format!("Deixar {} em espera no COM{com}", at(hz))
            }
            SimCommand::Swap { com } => match self.standby(com) {
                Some(hz) => format!("Trocar o COM{com} para {}", at(hz)),
                None => format!("Trocar a frequência do COM{com}"),
            },
            SimCommand::SelectTransmitter { com } => format!("Transmitir pelo COM{com}"),
            SimCommand::SetSquawk { code } => format!("Colocar {code:04} no transponder"),
            SimCommand::Ident => "Acionar a identificação do transponder".into(),
        }
    }

    fn standby(&self, com: u8) -> Option<Hz> {
        let coms = &self.scene.radios.com;
        coms.iter().find(|r| r.index == com).map(|r| r.standby)
    }

    pub(super) fn approve(&mut self, id: u64) {
        let Some(w) = self.scene.world() else {
            return;
        };
        let grounded = self.engine.grounded(&w);
        let now = self.scene.now;
        let decision = self.guard.confirm(
            id,
            &grounded,
            now,
            &mut audit(&mut self.deps.store, &mut self.trail, &self.link),
        );
        let waits = matches!(
            decision,
            Decision::Denied(Deny::RateLimited | Deny::SimPaused)
        );
        if !waits {
            self.proposals.retain(|p| p.id != id);
        }
        match decision {
            Decision::Approved(ok) => self.execute(&ok),
            // The crew tries again at the next step.
            Decision::Denied(_) if waits && self.crew() => {}
            Decision::Denied(why) => self.refused(why),
            Decision::NeedsConfirmation { .. } => {}
        }
    }

    pub(super) fn reject(&mut self, id: u64) {
        self.proposals.retain(|p| p.id != id);
        self.guard.reject(
            id,
            self.scene.now,
            &mut audit(&mut self.deps.store, &mut self.trail, &self.link),
        );
    }

    pub(super) fn expire_proposals(&mut self) {
        let now = self.scene.now;
        let expired = self.guard.expire(
            now,
            &mut audit(&mut self.deps.store, &mut self.trail, &self.link),
        );
        for id in expired {
            if let Some(i) = self.proposals.iter().position(|p| p.id == id) {
                let p = self.proposals.remove(i);
                self.notify(&format!(
                    "Ninguém respondeu, deixei como estava: {}.",
                    p.text
                ));
            }
        }
        if self.crew() {
            for id in self.proposals.iter().map(|p| p.id).collect::<Vec<_>>() {
                self.approve(id);
            }
        }
    }

    fn execute(&mut self, ok: &ApprovedCommand) {
        let cmd = ok.cmd();
        let what = self.describe(cmd);
        let shown = match cmd {
            SimCommand::SetActive { com, hz } => Some(Shown::Active(com, hz)),
            SimCommand::SetStandby { com, hz } => Some(Shown::Standby(com, hz)),
            SimCommand::Swap { com } => self.standby(com).map(|hz| Shown::Active(com, hz)),
            SimCommand::SelectTransmitter { com } => Some(Shown::Transmitter(com)),
            SimCommand::SetSquawk { code } => Some(Shown::Squawk(code)),
            SimCommand::Ident => None,
        };
        // The last look before the only place that writes to the simulator.
        if self.guard.stopped() {
            return;
        }
        let sent = match &mut self.link {
            Link::None => return,
            Link::Demo(l) => l.execute(ok),
            Link::Sim(l) => l.execute(ok),
        };
        if sent.is_err() {
            return self.notify(&format!("O simulador recusou o comando: {what}."));
        }
        if let Some(shown) = shown {
            // A newer command on the same control replaces the older expectation.
            let slot = |s: &Shown| match s {
                Shown::Active(c, _) => (0, *c),
                Shown::Standby(c, _) => (1, *c),
                Shown::Transmitter(_) => (2, 0),
                Shown::Squawk(_) => (3, 0),
            };
            self.expects.retain(|e| slot(&e.shown) != slot(&shown));
            let until = self.scene.now + CONFIRM_S;
            self.expects.push(Expect { shown, what, until });
        }
    }

    pub(super) fn check_expected(&mut self) {
        let (radios, now) = (&self.scene.radios, self.scene.now);
        let com = |i: u8| radios.com.iter().find(|r| r.index == i);
        self.expects.retain(|e| !match e.shown {
            Shown::Active(c, hz) => com(c).is_some_and(|r| r.active == hz),
            Shown::Standby(c, hz) => com(c).is_some_and(|r| r.standby == hz),
            Shown::Transmitter(c) => radios.transmitter == Some(c),
            Shown::Squawk(code) => radios.squawk == Some(code),
        });
        let late: Vec<Expect> = self.expects.extract_if(.., |e| e.until <= now).collect();
        for e in late {
            self.notify(&format!(
                "O simulador não confirmou: {}. Confira o painel da aeronave.",
                e.what
            ));
        }
    }

    fn refused(&mut self, why: Deny) {
        self.notify(match why {
            Deny::Stopped => "Está tudo parado. Clique em Retomar para voltar a usar os comandos.",
            Deny::RateLimited => "Espere 2 segundos entre um comando e outro.",
            Deny::SimPaused => "O simulador está em pausa ou sem conexão.",
            Deny::ConfirmationTimeout | Deny::UnknownRequest => "Esse pedido já não vale mais.",
            Deny::ValueNotGrounded => "Esse valor mudou ou não consta nos dados do voo.",
            Deny::InvalidArgument => "Esse valor não serve para este equipamento.",
            Deny::AuditUnavailable => {
                "Não consegui gravar o registro de segurança, então não mandei o comando."
            }
            Deny::OriginNotAllowed
            | Deny::RejectedByPilot
            | Deny::InvalidClock
            | Deny::LevelChanged => "O comando não foi enviado.",
        });
    }

    /// The pilot spoke, or wrote, on the intercom.
    pub(super) fn intercom(&mut self, text: &str) {
        self.write(Speaker::Pilot, None, text);
        let order = parse_intercom(text, self.profile.lang());
        let newest = self.proposals.last().map(|p| p.id);
        match (&order, newest) {
            (PmOrder::Yes, Some(id)) => return self.approve(id),
            (PmOrder::No, Some(id)) => {
                self.reject(id);
                return self.say_intercom("Certo, deixo como está.");
            }
            (PmOrder::Yes | PmOrder::No, None) => {
                return self.say_intercom("Não há nada para confirmar.");
            }
            (PmOrder::Stop, _) => self.silence(),
            (PmOrder::Unknown, _) if self.chat(text) => return,
            _ => {}
        }
        let mut cfg = self.pm_config();
        cfg.level = self.pm_level;
        cfg.autopilot_crew = self.crew();
        let Some(w) = self.scene.world() else {
            return self.say_intercom("Ainda não estamos conectados ao simulador.");
        };
        let acts = self.pm.order(order, &self.engine, &w, &cfg);
        self.act(acts);
    }
}
