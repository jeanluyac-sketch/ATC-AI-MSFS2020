//! What the pilot (or the PM) says: requests and readbacks.

use atc_contracts::atc::{Action, ClearanceVerb, Item, Rendered};

use crate::numbers::{self as num, Say};
use crate::parse::Intent;
use crate::render::{
    Phrase, RenderCtx, approach_clearance, approach_name, climb, descend, runway_clearance,
    taxi_route, taxi_to_hold,
};
use crate::station::name_for;
use crate::words::phonetic;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PilotRequest {
    RadioCheck,
    IfrClearance {
        destination: Option<String>,
        info: Option<char>,
    },
    VfrDeparture {
        info: Option<char>,
    },
    Pushback,
    Taxi {
        info: Option<char>,
    },
    ReadyForDeparture {
        runway: Option<String>,
    },
    /// First call to Departure, Center or Approach; `target_ft` is the altitude being climbed or descended to.
    InitialCall {
        alt_ft: i32,
        target_ft: Option<i32>,
        info: Option<char>,
    },
    Descent {
        alt_ft: Option<i32>,
    },
    Approach {
        name: Option<String>,
        runway: Option<String>,
    },
    Established {
        runway: String,
    },
    RunwayVacated {
        runway: Option<String>,
    },
    TaxiToParking {
        parking: Option<String>,
    },
    SayAgain,
    Mayday {
        reason: Option<String>,
    },
}

impl PilotRequest {
    /// The intent `parse` finds in the rendered sentence.
    pub fn intent(&self) -> Intent {
        match self {
            PilotRequest::RadioCheck => Intent::RadioCheck,
            PilotRequest::IfrClearance { .. } => Intent::RequestIfrClearance,
            PilotRequest::VfrDeparture { .. } => Intent::RequestVfrDeparture,
            PilotRequest::Pushback => Intent::RequestPushback,
            PilotRequest::Taxi { .. } => Intent::RequestTaxi,
            PilotRequest::ReadyForDeparture { .. } => Intent::ReportReady,
            PilotRequest::InitialCall { .. } => Intent::InitialCall,
            PilotRequest::Descent { .. } => Intent::RequestDescent,
            PilotRequest::Approach { .. } => Intent::RequestApproach,
            PilotRequest::Established { .. } => Intent::ReportEstablished,
            PilotRequest::RunwayVacated { .. } => Intent::ReportRunwayVacated,
            PilotRequest::TaxiToParking { .. } => Intent::RequestParking,
            PilotRequest::SayAgain => Intent::SayAgain,
            PilotRequest::Mayday { .. } => Intent::Mayday,
        }
    }
}

/// Exact sentence for cue cards and the PM.
pub fn pilot_request(req: &PilotRequest, ctx: &RenderCtx) -> Rendered {
    let mut p = Phrase::new(ctx);
    if let PilotRequest::Mayday { .. } = req {
        p.say("mayday, mayday, mayday", &[]);
    }
    let calls_station = ctx.first_contact
        || matches!(
            req,
            PilotRequest::InitialCall { .. }
                | PilotRequest::Mayday { .. }
                | PilotRequest::RadioCheck
        );
    if calls_station {
        let st = p.station();
        p.say("{}", &[&st]);
    }
    let cs = p.callsign();
    p.say("{}", &[&cs]);
    let runway = |p: &mut Phrase, r: &Option<String>| {
        if let Some(r) = r {
            p.item(&Item::Runway(r.clone()));
        }
    };
    match req {
        PilotRequest::RadioCheck => p.tr("radio check", "teste de rádio", &[]),
        PilotRequest::IfrClearance { destination, info } => {
            match destination {
                Some(d) => {
                    let d = p.airport(d);
                    p.tr(
                        "request IFR clearance to {}",
                        "solicita autorização IFR para {}",
                        &[&d],
                    );
                }
                None => p.tr("request IFR clearance", "solicita autorização IFR", &[]),
            }
            information(&mut p, *info);
        }
        PilotRequest::VfrDeparture { info } => {
            p.tr("request VFR departure", "solicita saída VFR", &[]);
            information(&mut p, *info);
        }
        PilotRequest::Pushback => p.tr("request pushback", "solicita pushback", &[]),
        PilotRequest::Taxi { info } => {
            p.tr("request taxi", "solicita táxi", &[]);
            information(&mut p, *info);
        }
        PilotRequest::ReadyForDeparture { runway: r } => {
            p.tr("ready for departure", "pronto para decolagem", &[]);
            runway(&mut p, r);
        }
        PilotRequest::InitialCall {
            alt_ft,
            target_ft,
            info,
        } => {
            let now = p.altitude(*alt_ft);
            match target_ft.filter(|t| t != alt_ft) {
                Some(t) => {
                    let to = p.altitude(t);
                    p.tr("passing {}", "passando {}", &[&now]);
                    if t > *alt_ft {
                        p.tr("climbing {}", "subindo para {}", &[&to]);
                    } else {
                        p.tr("descending {}", "descendo para {}", &[&to]);
                    }
                }
                None => p.tr("maintaining {}", "mantendo {}", &[&now]),
            }
            information(&mut p, *info);
        }
        PilotRequest::Descent { alt_ft } => match alt_ft {
            Some(a) => {
                let a = p.altitude(*a);
                p.tr("request descent to {}", "solicita descida para {}", &[&a]);
            }
            None => p.tr("request descent", "solicita descida", &[]),
        },
        PilotRequest::Approach { name, runway: r } => {
            let name = name
                .as_deref()
                .map(|n| approach_name(n, r.as_deref().unwrap_or("")))
                .filter(|n| !n.is_empty());
            match name {
                Some(n) => {
                    let n = p.name(&n);
                    p.tr("request {} approach", "solicita aproximação {}", &[&n]);
                }
                None => p.tr("request approach", "solicita aproximação", &[]),
            }
            runway(&mut p, r);
        }
        PilotRequest::Established { runway: r } => {
            p.tr("established on final", "estabilizado na final", &[]);
            p.item(&Item::Runway(r.clone()));
        }
        PilotRequest::RunwayVacated { runway: r } => match r {
            Some(r) => {
                let r = p.runway_or_point(r);
                p.tr("{} vacated", "livramos a {}", &[&r]);
            }
            None => p.tr("runway vacated", "livramos a pista", &[]),
        },
        PilotRequest::TaxiToParking { parking } => match parking {
            Some(s) => {
                let s = p.name(s);
                p.tr(
                    "request taxi to stand {}",
                    "solicita táxi para o box {}",
                    &[&s],
                );
            }
            None => p.tr("request taxi to parking", "solicita táxi para o pátio", &[]),
        },
        PilotRequest::SayAgain => p.tr("say again", "repita", &[]),
        PilotRequest::Mayday { reason } => match reason {
            Some(_) => crate::render::free_text(&mut p, reason.as_deref()),
            None => p.tr("declaring emergency", "declarando emergência", &[]),
        },
    }
    p.finish()
}

fn information(p: &mut Phrase, letter: Option<char>) {
    if let Some(c) = letter {
        let l = Say::new(phonetic(c, p.lang), c.to_ascii_uppercase().to_string());
        p.tr("information {}", "informação {}", &[&l]);
    }
}

/// Reads back every mandatory item; the call sign comes last.
pub fn pilot_readback(action: &Action, ctx: &RenderCtx) -> Rendered {
    let mut p = Phrase::new(ctx);
    match action {
        Action::IfrClearance {
            limit,
            sid,
            runway,
            initial_alt_ft,
            squawk,
            dep_freq,
        } => {
            p.limit(limit);
            if let Some(sid) = sid {
                let sid = p.name(sid);
                p.tr("{} departure", "via saída {}", &[&sid]);
            }
            if let Some(r) = runway {
                p.item(&Item::Runway(r.clone()));
            }
            climb(&mut p, *initial_alt_ft);
            p.item(&Item::Squawk(*squawk));
            if let Some(f) = dep_freq {
                p.item(&Item::Frequency(*f));
            }
        }
        Action::Taxi {
            runway,
            parking,
            vias,
            crossings,
            hold_short,
            altimeter,
            ..
        } => {
            let to_hold = taxi_to_hold(&mut p, runway.as_deref(), hold_short.as_deref(), vias);
            if !to_hold {
                if let Some(r) = runway {
                    p.item(&Item::Runway(r.clone()));
                }
                taxi_route(&mut p, vias, parking.as_deref());
            }
            for r in crossings {
                p.cross(r);
            }
            if let Some(a) = altimeter {
                p.item(&Item::Altimeter(*a));
            }
            if let Some(h) = hold_short.as_ref().filter(|_| !to_hold) {
                p.hold_short(h);
            }
        }
        Action::TaxiCorrection {
            vias,
            hold_short,
            parking,
        } => {
            taxi_route(&mut p, vias, parking.as_deref());
            if let Some(h) = hold_short {
                p.hold_short(h);
            }
        }
        Action::LineUp { runway } => runway_clearance(&mut p, runway, ClearanceVerb::LineUp),
        Action::Takeoff { runway, .. } | Action::VfrTakeoff { runway, .. } => {
            runway_clearance(&mut p, runway, ClearanceVerb::Takeoff);
        }
        Action::Land { runway, .. } => runway_clearance(&mut p, runway, ClearanceVerb::Land),
        Action::TouchAndGo { runway, .. } => {
            runway_clearance(&mut p, runway, ClearanceVerb::TouchAndGo);
        }
        Action::GoAround { alt_ft, .. } => {
            p.verb(ClearanceVerb::GoAround);
            climb(&mut p, *alt_ft);
        }
        Action::Climb { alt_ft } => climb(&mut p, *alt_ft),
        Action::Descend { alt_ft, altimeter } => {
            descend(&mut p, *alt_ft);
            if let Some(a) = altimeter {
                p.item(&Item::Altimeter(*a));
            }
        }
        Action::ClearApproach {
            name,
            runway,
            altimeter,
        } => {
            approach_clearance(&mut p, name, runway);
            if let Some(a) = altimeter {
                p.item(&Item::Altimeter(*a));
            }
        }
        Action::Handoff { name, freq, .. } | Action::RedirectTo { name, freq } => {
            let role = match action {
                Action::Handoff { role, .. } => Some(*role),
                _ => None,
            };
            let name = p.name(&name_for(name, role, p.lang));
            let f = num::frequency(*freq, ctx.profile);
            p.say("{} {}", &[&name, &f]);
        }
        Action::ExpectApproach {
            name,
            runway,
            altimeter,
        } => {
            if let Some(a) = altimeter {
                p.item(&Item::Altimeter(*a));
            }
            let name = p.name(&approach_name(name, runway));
            let r = p.runway_or_point(runway);
            if name.s.is_empty() {
                p.tr("expect approach {}", "ciente aproximação {}", &[&r]);
            } else {
                p.tr(
                    "expect {} approach {}",
                    "ciente aproximação {} {}",
                    &[&name, &r],
                );
            }
        }
        Action::HoldPosition => p.tr("holding position", "mantendo posição", &[]),
        Action::ContinueApproach { .. } => {
            p.tr("continue approach", "continuando aproximação", &[]);
        }
        Action::ExitRunway { via: Some(v) } => {
            let v = p.vias(std::slice::from_ref(v));
            p.tr("exit via {}", "livraremos via {}", &[&v]);
        }
        Action::Direct { fix } => {
            let fix = p.name(fix);
            p.tr("direct {}", "direto {}", &[&fix]);
        }
        Action::ResumeNav => p.tr("own navigation", "navegação própria", &[]),
        Action::AssignStar { name } => {
            let name = p.name(name);
            p.tr("{} arrival", "chegada {}", &[&name]);
        }
        Action::CheckAltitude { alt_ft } => {
            let a = p.altitude(*alt_ft);
            p.tr("maintaining {}", "mantendo {}", &[&a]);
        }
        Action::CorrectReadback { items } if !items.is_empty() => {
            for item in items {
                p.item(item);
            }
        }
        other => {
            let items = other.readback();
            for item in &items {
                p.item(item);
            }
            if items.is_empty() {
                p.tr("roger", "ciente", &[]);
            }
        }
    }
    let cs = p.callsign();
    p.say("{}", &[&cs]);
    p.finish()
}
