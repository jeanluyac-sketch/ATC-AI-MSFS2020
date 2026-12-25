//! The other pilot: warnings on the intercom, calls on request and cockpit proposals (doc 08 §3.7).

use std::collections::BTreeMap;

use atc_contracts::atc::{Action, Phase, Role, Station};
use atc_contracts::guard::SimCommand;
use atc_phrase::{PmOrder, station_name};

use crate::World;
use crate::state::{Alert, Emergency, Engine, Output, SilentReason};
use crate::values::{fnv1a, speech_s};
use crate::view::mhz;

/// The same warning is not repeated before this.
const WARN_EVERY_S: f64 = 30.0;
/// An unanswered call or an ignored proposal is made again after this.
const AGAIN_S: f64 = 35.0;

#[derive(Clone, Debug, PartialEq)]
pub enum PmAct {
    /// Said to the pilot.
    Intercom(String),
    /// Said on the transmitting radio, through the same path as the pilot's voice.
    Transmit(String),
    /// Needs the pilot's confirmation, through `Guard`.
    Propose(SimCommand),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PmConfig {
    /// 0 advises, 1 also talks on request, 2 also proposes; 3 works as 2 in this version.
    pub level: u8,
    /// Reads back for the pilot (level 1 or more).
    pub reads_back: bool,
    /// Demonstration only: makes every call and proposes every change by itself.
    pub autopilot_crew: bool,
    pub seed: u64,
}

impl Default for PmConfig {
    fn default() -> Self {
        Self {
            level: 1,
            reads_back: false,
            autopilot_crew: false,
            seed: 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Pm {
    warned: BTreeMap<String, f64>,
    /// Told already that nobody answers on this frequency.
    empty: bool,
    /// The frequency is free, and the PM has had time to react, from here on.
    free_at: f64,
    /// Transmissions heard, for the reaction time.
    heard: u64,
    last_call: Option<(String, f64)>,
    last_proposal: Option<(SimCommand, f64)>,
    last_said: Option<String>,
    /// Asked to stop: silent on the radio until the next order.
    stopped: bool,
}

impl Pm {
    pub fn new() -> Self {
        Self::default()
    }

    /// 2 to 4 seconds, always the same for the same flight.
    fn reaction(&self, cfg: &PmConfig) -> f64 {
        2.0 + (fnv1a(&format!("{}|{}", cfg.seed, self.heard)) % 2001) as f64 / 1000.0
    }

    /// Reacts to what the engine did in this step. Call it every step, even without outputs.
    pub fn on(&mut self, outs: &[Output], e: &Engine, w: &World, cfg: &PmConfig) -> Vec<PmAct> {
        let mut acts = Vec::new();
        let mut said = false;
        for o in outs {
            if let Output::Say { rendered, .. } = o {
                said = true;
                self.heard += 1;
                self.free_at = self.free_at.max(w.now) + speech_s(&rendered.spoken);
            }
        }
        if said {
            self.free_at += self.reaction(cfg);
        }
        for text in outs.iter().filter_map(|o| warning(o, e, w)) {
            self.warn(text, w.now, &mut acts);
        }
        if !w.connected || w.ac.paused {
            return acts;
        }
        self.remind(e, w, &mut acts);
        if self.stopped || w.now < self.free_at {
            return acts;
        }
        let crew = cfg.autopilot_crew;
        if (crew || (cfg.level >= 1 && cfg.reads_back))
            && let Some(text) = e.readback_now(w)
        {
            self.transmit(text, w, &mut acts);
            return acts;
        }
        if (crew || cfg.level >= 2) && self.propose(e, w, cfg, &mut acts) {
            return acts;
        }
        if crew && let Some(c) = e.cues(w).into_iter().find(|c| c.primary) {
            self.transmit(c.say, w, &mut acts);
        }
        acts
    }

    /// The pilot spoke on the intercom.
    pub fn order(&mut self, order: PmOrder, e: &Engine, w: &World, cfg: &PmConfig) -> Vec<PmAct> {
        let talk = |t: &str| vec![PmAct::Intercom(t.into())];
        self.stopped = order == PmOrder::Stop;
        let radio = matches!(order, PmOrder::Transmit(_) | PmOrder::ReadBack);
        if radio && cfg.level == 0 && !cfg.autopilot_crew {
            return talk("Estou só acompanhando: o rádio é seu.");
        }
        if radio && !w.connected {
            return talk("Sem conexão com o simulador.");
        }
        let proposes = cfg.level >= 2 || cfg.autopilot_crew;
        match order {
            PmOrder::Transmit(intent) => match e.sentence(w, intent) {
                Some(text) => vec![PmAct::Transmit(text)],
                None if e.tuned(w).is_none() => talk("Ninguém atende nesta frequência."),
                None => talk("Não sei fazer essa chamada agora."),
            },
            PmOrder::ReadBack => match e.readback_now(w) {
                Some(text) => vec![PmAct::Transmit(text)],
                None => talk("Não há nada para cotejar."),
            },
            PmOrder::Tune => {
                let Some(s) = e.wanted_station(w) else {
                    return talk("Não há frequência nova para sintonizar.");
                };
                let mut acts = talk(&format!("{}, {}.", name(e, &s), mhz(s.freq)));
                acts.extend(tune(e, w, &s).filter(|_| proposes).map(PmAct::Propose));
                acts
            }
            PmOrder::Squawk => {
                let Some(code) = e.st.assigned.squawk else {
                    return talk("Ainda não temos código transponder.");
                };
                let mut acts = talk(&format!("Transponder {code:04}."));
                if proposes {
                    acts.push(PmAct::Propose(SimCommand::SetSquawk { code }));
                }
                acts
            }
            PmOrder::Repeat => talk(
                self.last_said
                    .as_deref()
                    .unwrap_or("Eu não disse nada ainda."),
            ),
            PmOrder::Stop => {
                self.last_proposal = None;
                talk("Parado. Aguardo sua ordem.")
            }
            // Confirming a proposal belongs to the session, which owns the guard.
            PmOrder::Yes | PmOrder::No => vec![],
            PmOrder::Unknown => talk("Não entendi. Pode repetir?"),
        }
    }

    fn warn(&mut self, text: String, now: f64, acts: &mut Vec<PmAct>) {
        self.warned.retain(|_, t| now - *t < WARN_EVERY_S);
        if self.warned.contains_key(&text) {
            return;
        }
        self.warned.insert(text.clone(), now);
        self.last_said = Some(text.clone());
        acts.push(PmAct::Intercom(text));
    }

    /// Nobody on the frequency while somebody should be; once each time it goes silent.
    fn remind(&mut self, e: &Engine, w: &World, acts: &mut Vec<PmAct>) {
        let empty = e.transmitter(w).is_some() && e.tuned(w).is_none();
        let already = std::mem::replace(&mut self.empty, empty);
        if !empty || already {
            return;
        }
        if let Some(s) = e.st.expected.as_ref().filter(|_| !e.st.ended) {
            let next = format!("O próximo é {}, {}.", name(e, s), mhz(s.freq));
            self.warn(
                format!("Ninguém atende nesta frequência. {next}"),
                w.now,
                acts,
            );
        }
    }

    fn transmit(&mut self, text: String, w: &World, acts: &mut Vec<PmAct>) {
        let again = |(said, t): &(String, f64)| *said != text || w.now - t >= AGAIN_S;
        if !self.last_call.as_ref().is_none_or(again) {
            return;
        }
        self.last_call = Some((text.clone(), w.now));
        // Own voice: nothing else before it ends.
        self.free_at = w.now + speech_s(&text) + 1.0;
        acts.push(PmAct::Transmit(text));
    }

    /// One proposal at a time; true when something was proposed or is still waiting.
    fn propose(&mut self, e: &Engine, w: &World, cfg: &PmConfig, acts: &mut Vec<PmAct>) -> bool {
        // An emergency code set by the pilot is never replaced.
        let squawk =
            e.st.assigned
                .squawk
                .filter(|c| w.radios.squawk.is_some_and(|now| now != *c && now < 7500));
        let wanted = e.wanted_station(w).filter(|_| {
            // The crew listens to the ATIS first; otherwise only what ATC said is proposed.
            if cfg.autopilot_crew {
                !e.waiting_for_atis(w)
            } else {
                e.st.handoff.is_some()
            }
        });
        let cmd = squawk
            .map(|code| SimCommand::SetSquawk { code })
            .or_else(|| tune(e, w, &wanted?));
        let Some(cmd) = cmd else {
            return false;
        };
        let waiting = self
            .last_proposal
            .is_some_and(|(c, t)| c == cmd && w.now - t < AGAIN_S);
        if !waiting {
            self.last_proposal = Some((cmd, w.now));
            // Time to turn the knob before the next call.
            self.free_at = self.free_at.max(w.now + 2.0);
            acts.push(PmAct::Propose(cmd));
        }
        true
    }
}

/// As the controllers of this profile say it.
fn name(e: &Engine, s: &Station) -> String {
    station_name(s, e.cfg.profile)
}

fn tune(e: &Engine, w: &World, s: &Station) -> Option<SimCommand> {
    let r = e.transmitter(w).filter(|r| r.available && r.status_ok)?;
    let com = r.index;
    Some(if r.standby == s.freq {
        SimCommand::Swap { com }
    } else {
        SimCommand::SetActive { com, hz: s.freq }
    })
}

/// Sentence for the pilot about one output.
fn warning(o: &Output, e: &Engine, w: &World) -> Option<String> {
    Some(match o {
        Output::Acknowledged(Action::Handoff {
            name: said, freq, ..
        }) => {
            let to = e.st.handoff.as_ref().map(|h| name(e, &h.to));
            format!(
                "Troque para {}, {}.",
                to.unwrap_or(said.clone()),
                mhz(*freq)
            )
        }
        Output::PhaseChanged {
            to: Phase::Final, ..
        } => {
            let runway = e.st.arr_runway.as_ref()?;
            match e.wind(w).filter(|x| x.kt > 0) {
                Some(x) => format!(
                    "Na final da pista {runway}, vento {:03} com {} nós.",
                    x.dir_mag, x.kt
                ),
                None => format!("Na final da pista {runway}, vento calmo."),
            }
        }
        Output::Silent(why) => match why {
            SilentReason::Ambiguous(who) => {
                let names: Vec<String> = who.iter().map(|s| name(e, s)).collect();
                format!("Frequência compartilhada: {}.", names.join(", "))
            }
            SilentReason::Uncontrolled => {
                "Aqui não há controle: só anuncie o que vamos fazer.".into()
            }
            SilentReason::Broadcast => "Esta frequência só transmite informação.".into(),
            SilentReason::Unresolved(_) => "Ninguém atende nesta frequência.".into(),
            SilentReason::Disconnected => "Sem conexão com o simulador.".into(),
            SilentReason::Retuned => "Trocamos de frequência antes da resposta.".into(),
            SilentReason::NoSuchRadio => "Esse rádio não está disponível.".into(),
        },
        Output::Alert(alert) => match alert {
            Alert::HoldShortAhead => {
                match e.st.route.as_ref().and_then(|r| r.hold_short.as_ref()) {
                    Some(h) => format!(
                        "Ponto de espera da pista {} à frente.",
                        h.end.as_ref().unwrap_or(&h.runway)
                    ),
                    None => "Ponto de espera à frente.".into(),
                }
            }
            Alert::Incursion { runway } => {
                format!("Atenção: pista {runway} sem autorização!")
            }
            Alert::OffTaxiRoute => "Saímos da rota de táxi.".into(),
            Alert::OffRoute => "Estamos fora da rota.".into(),
            Alert::AltitudeDeviation {
                assigned_ft,
                actual_ft,
            } => format!("Altitude: estamos a {actual_ft}, autorizado {assigned_ft} pés."),
            Alert::ReadbackFailed => {
                "Não entenderam. Repita com calma ou escreva a resposta.".into()
            }
            Alert::NoService(role) => match role {
                Role::Center => "Sem serviço de rota daqui em diante.".into(),
                Role::Tower => "Aeroporto sem torre: sem autorização de pista.".into(),
                _ => "Sem serviço radar aqui.".into(),
            },
            Alert::NoTaxiGuidance => "Sem mapa confiável: táxi por nossa conta.".into(),
            Alert::LostComm => "Perdemos contato com o controle.".into(),
            Alert::Emergency(Emergency::None) => "Emergência cancelada.".into(),
            Alert::Emergency(_) => "Emergência declarada.".into(),
            Alert::SessionReset => "Mudamos de lugar: autorizações canceladas.".into(),
            Alert::AircraftChanged => "Outra aeronave: confira o indicativo.".into(),
            Alert::Desync { .. } => "Retomei o acompanhamento do voo.".into(),
            Alert::SessionEnded => "Estacionados. Fim do voo.".into(),
            Alert::Delegated { .. } | Alert::UnlawfulInterference => return None,
        },
        _ => return None,
    })
}
