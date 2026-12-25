//! What the pilot can say now (cue cards, and the calls of the PM).

use atc_contracts::atc::{Action, Phase, Rendered, Role, Station};
use atc_contracts::geo::distance_nm;
use atc_contracts::sim::FlightRules;
use atc_contracts::ui::Cue;
use atc_phrase::{Intent, PilotRequest, pilot_readback, pilot_request};

use crate::World;
use crate::controllers::is_radar;
use crate::state::Engine;

const MAX_CUES: usize = 4;

fn title(req: &PilotRequest) -> &'static str {
    match req {
        PilotRequest::RadioCheck => "Testar o rádio",
        PilotRequest::IfrClearance { .. } => "Pedir autorização",
        PilotRequest::VfrDeparture { .. } => "Pedir saída VFR",
        PilotRequest::Pushback => "Pedir pushback",
        PilotRequest::Taxi { .. } => "Pedir táxi",
        PilotRequest::ReadyForDeparture { .. } => "Pronto para decolar",
        PilotRequest::InitialCall { .. } => "Primeira chamada",
        PilotRequest::Descent { .. } => "Pedir descida",
        PilotRequest::Approach { .. } => "Pedir aproximação",
        PilotRequest::Established { .. } => "Informar na final",
        PilotRequest::RunwayVacated { .. } => "Informar pista livre",
        PilotRequest::TaxiToParking { .. } => "Pedir táxi ao pátio",
        PilotRequest::SayAgain => "Repetir, por favor",
        PilotRequest::Mayday { .. } => "Declarar emergência",
    }
}

impl Engine {
    /// Up to four exact sentences, best first. `primary` marks what is due now; the others are
    /// only possible.
    pub fn cues(&self, w: &World) -> Vec<Cue> {
        let mut out: Vec<Cue> = Vec::new();
        if !w.connected || self.st.ended {
            return out;
        }
        let Some(s) = self.tuned(w) else {
            return out;
        };
        if let Some(say) = self.readback_text(&s) {
            let pending = self.st.pending.as_ref().is_some_and(|p| p.hard);
            out.push(Cue {
                title: "Cotejar".into(),
                say: say.written,
                primary: true,
            });
            if pending {
                out.push(self.cue(&s, &PilotRequest::SayAgain, false));
                return out;
            }
        }
        let (due, possible) = self.requests(w, &s);
        let busy = !out.is_empty();
        out.extend(due.iter().map(|r| self.cue(&s, r, !busy)));
        out.extend(possible.iter().map(|r| self.cue(&s, r, false)));
        if self.st.last_said.as_ref().is_some_and(|l| l.0.id == s.id) {
            out.push(self.cue(&s, &PilotRequest::SayAgain, false));
        }
        out.truncate(MAX_CUES);
        out
    }

    fn cue(&self, s: &Station, req: &PilotRequest, primary: bool) -> Cue {
        Cue {
            title: title(req).into(),
            say: pilot_request(req, &self.render_ctx(s)).written,
            primary,
        }
    }

    /// Readback of what this station is waiting for.
    fn readback_text(&self, s: &Station) -> Option<Rendered> {
        let p = self.st.pending.as_ref().filter(|p| p.station.id == s.id)?;
        // Not understood twice: only what is missing.
        let items = p.left.clone();
        let short = p.hard && p.failures > 1 && !items.is_empty();
        let rest = Action::CorrectReadback { items };
        let action = if short { &rest } else { &p.action };
        Some(pilot_readback(action, &self.render_ctx(s)))
    }

    /// Sentence for a request the pilot named on the intercom; `None` when it makes no sense now.
    pub(crate) fn sentence(&self, w: &World, intent: Intent) -> Option<String> {
        let s = self.tuned(w)?;
        let (due, possible) = self.requests(w, &s);
        let known = due
            .into_iter()
            .chain(possible)
            .find(|r| r.intent() == intent);
        let runway = || self.st.arr_runway.clone();
        let req = match known {
            Some(r) => r,
            None => match intent {
                Intent::RadioCheck => PilotRequest::RadioCheck,
                Intent::SayAgain => PilotRequest::SayAgain,
                Intent::Mayday => PilotRequest::Mayday { reason: None },
                Intent::RequestIfrClearance => self.ask_clearance(w),
                Intent::RequestVfrDeparture => PilotRequest::VfrDeparture { info: self.info(w) },
                Intent::RequestPushback => PilotRequest::Pushback,
                Intent::RequestTaxi => PilotRequest::Taxi { info: self.info(w) },
                Intent::ReportReady | Intent::RequestTakeoff => PilotRequest::ReadyForDeparture {
                    runway: self.st.dep_runway.clone(),
                },
                Intent::InitialCall if !w.ac.on_ground => self.call_in(w),
                Intent::RequestDescent => PilotRequest::Descent { alt_ft: None },
                Intent::RequestApproach => PilotRequest::Approach {
                    name: None,
                    runway: runway(),
                },
                Intent::ReportEstablished => PilotRequest::Established { runway: runway()? },
                Intent::ReportRunwayVacated => PilotRequest::RunwayVacated { runway: runway() },
                Intent::RequestParking => PilotRequest::TaxiToParking { parking: None },
                _ => return None,
            },
        };
        Some(pilot_request(&req, &self.render_ctx(&s)).written)
    }

    pub(crate) fn readback_now(&self, w: &World) -> Option<String> {
        Some(self.readback_text(&self.tuned(w)?)?.written)
    }

    /// Letter to report, until a controller has heard it.
    fn info(&self, w: &World) -> Option<char> {
        let here = self.near(w)?;
        let (icao, letter) = self.st.atis_heard.as_ref()?;
        (*icao == here.icao && !self.st.info_reported).then_some(*letter)
    }

    fn ask_clearance(&self, w: &World) -> PilotRequest {
        PilotRequest::IfrClearance {
            destination: self.destination_name(w),
            info: self.info(w),
        }
    }

    fn call_in(&self, w: &World) -> PilotRequest {
        let alt_ft = (w.ac.alt_ind_ft / 100.0).round() as i32 * 100;
        let target = self.st.assigned.alt_ft;
        // Level already: report the assigned altitude itself.
        let level = target.filter(|t| (f64::from(*t) - w.ac.alt_ind_ft).abs() < 200.0);
        PilotRequest::InitialCall {
            alt_ft: level.unwrap_or(alt_ft),
            target_ft: target,
            info: None,
        }
    }

    /// (what is due now, what is merely possible) with station `s`.
    fn requests(&self, w: &World, s: &Station) -> (Vec<PilotRequest>, Vec<PilotRequest>) {
        use Phase as P;
        let st = &self.st;
        let (mut due, mut can) = (Vec::new(), Vec::new());
        if matches!(
            s.role,
            Role::Atis | Role::Awos | Role::Ctaf | Role::Multicom
        ) {
            return (due, can);
        }
        // Told to go elsewhere: nothing more to say here.
        if st.handoff.as_ref().is_some_and(|h| h.to.id != s.id) {
            return (due, can);
        }
        let active = st.active.as_ref().is_some_and(|a| a.id == s.id);
        let ground = self.serves(w, s, Role::Ground);
        let tower = self.serves(w, s, Role::Tower);
        let ifr = self.rules(w) == FlightRules::Ifr;
        let info = || self.info(w);
        match st.phase {
            P::Parked
                if ifr
                    && !st.ifr_cleared
                    && w.plan.destination.is_some()
                    && self.serves(w, s, Role::Clearance) =>
            {
                due.push(self.ask_clearance(w));
            }
            P::Parked | P::ClearanceDelivered if ground => {
                let taxi = if ifr {
                    PilotRequest::Taxi { info: info() }
                } else {
                    PilotRequest::VfrDeparture { info: info() }
                };
                if self.pushback(w).is_some() {
                    due.push(PilotRequest::Pushback);
                    can.push(taxi);
                } else {
                    due.push(taxi);
                }
            }
            P::Pushback if ground && st.pushed && w.ac.gs_kt < 0.5 => {
                due.push(PilotRequest::Taxi { info: info() });
            }
            P::TaxiOut if ground && !st.taxi_done => {
                due.push(PilotRequest::Taxi { info: info() });
            }
            P::HoldingShort | P::LinedUp if tower && !self.cleared_takeoff() && !st.ready => {
                due.push(PilotRequest::ReadyForDeparture {
                    runway: st.dep_runway.clone(),
                });
            }
            P::TaxiIn if ground && !st.taxi_done => {
                let vacated = PilotRequest::RunwayVacated {
                    runway: st.arr_runway.clone(),
                };
                if active {
                    can.push(vacated);
                } else {
                    due.push(vacated);
                }
                can.push(PilotRequest::TaxiToParking { parking: None });
            }
            P::Final | P::Approach | P::Pattern if tower && !self.cleared_to_land() => {
                if let Some(runway) = st.arr_runway.clone().filter(|_| st.phase == P::Final) {
                    let call = PilotRequest::Established { runway };
                    if active {
                        can.push(call);
                    } else {
                        due.push(call);
                    }
                } else if !active {
                    due.push(self.call_in(w));
                }
            }
            // Asked to report it.
            P::Final if is_radar(s.role) && active && st.approach_cleared => {
                if let Some(runway) = st.arr_runway.clone() {
                    due.push(PilotRequest::Established { runway });
                }
            }
            _ if is_radar(s.role) && !w.ac.on_ground => {
                if st.radar_contact.as_ref() != Some(&s.id) || !active {
                    due.push(self.call_in(w));
                } else if ifr && !st.approach_cleared {
                    let near = self.arr(w).is_some_and(|a| {
                        distance_nm(a.pos, w.ac.pos) < self.cfg.params.approach_nm
                    });
                    // Being vectored to it already.
                    let served = st.assigned.heading_mag.is_some();
                    if near && !served && self.arriving(w) && self.serves(w, s, Role::Approach) {
                        can.push(PilotRequest::Approach {
                            name: None,
                            runway: st.arr_runway.clone(),
                        });
                    }
                    let lower = |ft: i32| st.assigned.alt_ft.is_none_or(|now| ft < now);
                    if matches!(st.phase, P::Enroute | P::Descent | P::Approach)
                        && self.asked_descent(w, s, None).is_some_and(lower)
                    {
                        can.push(PilotRequest::Descent { alt_ft: None });
                    }
                }
            }
            _ => {}
        }
        if !active && st.last_said.is_none() {
            can.push(PilotRequest::RadioCheck);
        }
        (due, can)
    }

    /// Station the pilot should call, when it is not on the transmitting radio.
    pub(crate) fn wanted_station(&self, w: &World) -> Option<Station> {
        let st = &self.st;
        let wanted = match &st.handoff {
            // First the readback, then the change.
            Some(h) => h.acked.map(|_| h.to.clone())?,
            None if st.active.is_some() => return None,
            None => self.expected_station(w)?,
        };
        let on = self
            .transmitter(w)
            .is_some_and(|r| wanted.freq.abs_diff(r.active) < 12_500);
        (!on).then_some(wanted)
    }

    /// The transmitting radio is on an ATIS that is about to be heard.
    pub(crate) fn waiting_for_atis(&self, w: &World) -> bool {
        self.tuned(w).is_some_and(|s| {
            let heard = self.st.atis_heard.as_ref();
            matches!(s.role, Role::Atis | Role::Awos)
                && heard.is_none_or(|(a, _)| *a != s.airport)
                && self.near(w).is_some_and(|a| self.weather_valid(w, a))
        })
    }
}
