//! What the window, the PM and the guard read from the engine.

use atc_airport::TaxiRoute;
use atc_contracts::atc::{Action, Item, Phase, Station};
use atc_contracts::guard::{ComRadio, GroundedValues};
use atc_contracts::sim::FlightRules;
use atc_phrase::station_name;

use atc_contracts::ui::{ItemCheck, Strip, StripItem, StripState};

use crate::World;
use crate::state::{Assigned, Emergency, Engine};

const MAX_STRIPS: usize = 20;

/// Snapshot of the engine.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineView {
    pub version: u64,
    pub callsign: String,
    pub phase: Phase,
    pub active: Option<Station>,
    /// Who should be talking to the aircraft now: the handoff target, if there is one.
    pub expected: Option<Station>,
    /// Station of an accepted or pending frequency change.
    pub handoff: Option<Station>,
    /// Oldest first.
    pub strips: Vec<Strip>,
    pub route: Option<TaxiRoute>,
    /// Instruction waiting for a readback.
    pub pending: Option<Action>,
    pub assigned: Assigned,
    /// Declared by voice or by a clearance; else the plan's.
    pub rules: Option<FlightRules>,
    pub emergency: Emergency,
    pub lost_comm: bool,
    pub departure_runway: Option<String>,
    pub landing_runway: Option<String>,
    /// Airport and letter of the last ATIS heard.
    pub atis: Option<(String, char)>,
    pub ended: bool,
}

impl Engine {
    pub fn view(&self) -> EngineView {
        let st = &self.st;
        EngineView {
            version: self.version,
            callsign: self.callsign.written.clone(),
            phase: st.phase,
            active: st.active.clone(),
            expected: st.expected.clone(),
            handoff: st.handoff.as_ref().map(|h| h.to.clone()),
            strips: self.strips.iter().map(|s| s.1.clone()).collect(),
            route: st.route.clone(),
            pending: st
                .pending
                .as_ref()
                .filter(|p| p.hard)
                .map(|p| p.action.clone()),
            assigned: st.assigned.clone(),
            rules: st.rules,
            emergency: st.emergency,
            lost_comm: st.lost,
            departure_runway: st.dep_runway.clone(),
            landing_runway: st.arr_runway.clone(),
            atis: st.atis_heard.clone(),
            ended: st.ended,
        }
    }

    /// Values and equipment a cockpit command may refer to.
    pub fn grounded(&self, w: &World) -> GroundedValues {
        let stations = w.airports.loaded().iter().flat_map(|a| &a.stations);
        let usable = w.radios.com.iter().filter(|r| r.available && r.status_ok);
        GroundedValues {
            freqs: stations.map(|s| s.freq).collect(),
            squawk: self.st.assigned.squawk,
            coms: usable
                .map(|r| {
                    let com = ComRadio {
                        standby: r.standby,
                        spacing_833: r.spacing_833,
                    };
                    (r.index, com)
                })
                .collect(),
            transponder: w.radios.squawk.is_some(),
            paused: w.ac.paused || !w.connected,
        }
    }

    pub(crate) fn open_strip(&mut self, station: &Station, action: &Action) -> u64 {
        let id = self.next_strip;
        self.next_strip += 1;
        let owed = action.readback();
        let mut items: Vec<StripItem> = owed
            .iter()
            .map(|i| strip_item(i, ItemCheck::Pending))
            .collect();
        items.extend(extra_items(action));
        self.strips.push((
            id,
            Strip {
                station: station_name(station, self.cfg.profile),
                title: title(action).into(),
                items,
                state: StripState::Pending,
            },
        ));
        if self.strips.len() > MAX_STRIPS {
            self.strips.remove(0);
        }
        id
    }

    pub(crate) fn close_strip(&mut self, id: Option<u64>, done: bool) {
        let Some((_, s)) = self.strips.iter_mut().find(|s| Some(s.0) == id) else {
            return;
        };
        if s.state != StripState::Pending {
            return;
        }
        s.state = if done {
            StripState::Done
        } else {
            StripState::Superseded
        };
        if done {
            for i in s.items.iter_mut().filter(|i| i.check != ItemCheck::Info) {
                i.check = ItemCheck::Ok;
            }
        }
    }

    pub(crate) fn mark_strip(&mut self, id: u64, left: &[Item], wrong: &[Item]) {
        let Some((_, s)) = self.strips.iter_mut().find(|s| s.0 == id) else {
            return;
        };
        let row = |i: &Item| strip_item(i, ItemCheck::Pending);
        let has = |items: &[Item], it: &StripItem| {
            items
                .iter()
                .map(row)
                .any(|r| r.label == it.label && r.value == it.value)
        };
        for it in s.items.iter_mut().filter(|i| i.check != ItemCheck::Info) {
            it.check = if has(wrong, it) {
                ItemCheck::Wrong
            } else if has(left, it) {
                ItemCheck::Pending
            } else {
                ItemCheck::Ok
            };
        }
    }
}

/// "118.700".
pub(crate) fn mhz(hz: u32) -> String {
    format!("{}.{:03}", hz / 1_000_000, hz % 1_000_000 / 1000)
}

fn title(action: &Action) -> &'static str {
    match action {
        Action::IfrClearance { .. } => "AUTORIZAÇÃO IFR",
        Action::Pushback { .. } => "PUSHBACK",
        Action::Taxi { .. } => "TÁXI",
        Action::CrossRunway { .. } => "CRUZAR PISTA",
        Action::HoldPosition => "MANTER POSIÇÃO",
        Action::TaxiCorrection { .. } => "NOVA ROTA DE TÁXI",
        Action::LineUp { .. } => "ALINHAR E MANTER",
        Action::Takeoff { .. } | Action::VfrTakeoff { .. } => "DECOLAGEM",
        Action::Land { .. } => "POUSO",
        Action::TouchAndGo { .. } => "TOQUE E ARREMETIDA",
        Action::ContinueApproach { .. } => "CONTINUAR APROXIMAÇÃO",
        Action::GoAround { .. } => "ARREMETER",
        Action::Circuit { .. } => "CIRCUITO",
        Action::ExitRunway { .. } => "LIVRAR PISTA",
        Action::Climb { .. } => "SUBIR",
        Action::Descend { .. } => "DESCER",
        Action::Heading { .. } => "PROA",
        Action::Direct { .. } => "DIRETO",
        Action::Speed { .. } => "VELOCIDADE",
        Action::ResumeNav => "NAVEGAÇÃO PRÓPRIA",
        Action::ClearApproach { .. } => "APROXIMAÇÃO",
        Action::AssignStar { .. } => "CHEGADA",
        _ => "INSTRUÇÃO",
    }
}

fn strip_item(item: &Item, check: ItemCheck) -> StripItem {
    let (label, value) = match item {
        Item::Runway(r) => ("PISTA", r.clone()),
        Item::HoldShort(r) => ("ANTES DA", r.clone()),
        Item::CrossRunway(r) => ("CRUZAR", r.clone()),
        Item::Altitude(ft) => ("ALTITUDE", format!("{ft} ft")),
        Item::Heading(h) => ("PROA", format!("{h:03}")),
        Item::Speed(kt) => ("VELOCIDADE", format!("{kt} kt")),
        Item::Squawk(c) => ("SQUAWK", format!("{c:04}")),
        Item::Frequency(hz) => ("FREQUÊNCIA", mhz(*hz)),
        Item::Limit(l) => ("ATÉ", l.clone()),
        Item::Via(v) => ("VIA", v.join(" ")),
        Item::Clearance(_) => ("AUTORIZAÇÃO", "sim".into()),
        Item::Altimeter(a) => ("QNH", a.hpa.to_string()),
    };
    StripItem {
        label: label.into(),
        value,
        check,
    }
}

/// Values worth seeing that need no readback.
fn extra_items(action: &Action) -> Vec<StripItem> {
    let info = |label: &str, value: String| StripItem {
        label: label.into(),
        value,
        check: ItemCheck::Info,
    };
    let mut out = Vec::new();
    match action {
        Action::IfrClearance { sid: Some(sid), .. } => out.push(info("SAÍDA", sid.clone())),
        Action::Taxi { vias, parking, .. } | Action::TaxiCorrection { vias, parking, .. } => {
            if !vias.is_empty() {
                out.push(info("VIA", vias.join(" ")));
            }
            out.extend(parking.as_ref().map(|p| info("BOX", p.clone())));
        }
        Action::ClearApproach { name, .. } | Action::AssignStar { name } => {
            out.push(info("NOME", name.clone()));
        }
        Action::Direct { fix } => out.push(info("FIXO", fix.clone())),
        _ => {}
    }
    let altimeter = match action {
        Action::Taxi { altimeter, .. }
        | Action::Descend { altimeter, .. }
        | Action::ClearApproach { altimeter, .. } => *altimeter,
        _ => None,
    };
    out.extend(altimeter.map(|a| strip_item(&Item::Altimeter(a), ItemCheck::Info)));
    let wind = match action {
        Action::Takeoff { wind, .. }
        | Action::VfrTakeoff { wind, .. }
        | Action::Land { wind, .. }
        | Action::TouchAndGo { wind, .. } => *wind,
        _ => None,
    };
    out.extend(wind.map(|w| info("VENTO", format!("{:03}/{}", w.dir_mag, w.kt))));
    out
}
