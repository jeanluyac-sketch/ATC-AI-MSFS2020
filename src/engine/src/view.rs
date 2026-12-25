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
    /// Instruction waiting for a readback, with all its values: none of them is in force yet.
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
        let mut owed = action.readback();
        let mut items = Vec::new();
        if let Action::Taxi {
            runway: Some(r), ..
        } = action
        {
            owed.retain(|i| !matches!(i, Item::Runway(x) | Item::HoldShort(x) if x == r));
            items.push(taxi_end(r));
        }
        items.extend(
            owed.iter()
                .filter_map(|i| strip_item(i, ItemCheck::Pending)),
        );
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

    pub(crate) fn close_strip(&mut self, id: Option<u64>, state: StripState) {
        let Some((_, s)) = self.strips.iter_mut().find(|s| Some(s.0) == id) else {
            return;
        };
        if s.state != StripState::Pending {
            return;
        }
        s.state = state;
        if state == StripState::Done {
            for i in s.items.iter_mut().filter(|i| i.check != ItemCheck::Info) {
                i.check = ItemCheck::Ok;
            }
        }
    }

    pub(crate) fn mark_strip(&mut self, id: u64, left: &[Item], wrong: &[Item]) {
        let Some((_, s)) = self.strips.iter_mut().find(|s| s.0 == id) else {
            return;
        };
        let has = |items: &[Item], it: &StripItem| {
            items.iter().any(|i| {
                let end = match i {
                    Item::Runway(r) | Item::HoldShort(r) => Some(taxi_end(r)),
                    _ => None,
                };
                let mut rows = strip_item(i, it.check).into_iter().chain(end);
                rows.any(|r| r.label == it.label && r.value == it.value)
            })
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
        Action::IfrClearance { .. } => "Autorização do voo",
        Action::Pushback { .. } => "Pushback",
        Action::Taxi { .. } => "Táxi",
        Action::CrossRunway { .. } => "Cruzar pista",
        Action::HoldPosition => "Manter posição",
        Action::TaxiCorrection { .. } => "Nova rota de táxi",
        Action::LineUp { .. } => "Alinhar e manter",
        Action::Takeoff { .. } | Action::VfrTakeoff { .. } => "Decolagem",
        Action::Land { .. } => "Pouso",
        Action::TouchAndGo { .. } => "Toque e arremetida",
        Action::ContinueApproach { .. } => "Continuar aproximação",
        Action::GoAround { .. } => "Arremeter",
        Action::Circuit { .. } => "Circuito",
        Action::ExitRunway { .. } => "Livrar pista",
        Action::Climb { .. } => "Subir",
        Action::Descend { .. } => "Descer",
        Action::Heading { .. } => "Proa",
        Action::Direct { .. } => "Direto",
        Action::Speed { .. } => "Velocidade",
        Action::ResumeNav => "Navegação própria",
        Action::ClearApproach { .. } => "Aproximação",
        Action::ExpectApproach { .. } => "Aproximação prevista",
        Action::AssignStar { .. } => "Chegada",
        _ => "Instrução",
    }
}

/// The runway of a taxi clearance and its holding point are one row.
fn taxi_end(runway: &str) -> StripItem {
    StripItem {
        label: "Até".into(),
        value: format!("pista {runway}"),
        check: ItemCheck::Pending,
    }
}

fn strip_item(item: &Item, check: ItemCheck) -> Option<StripItem> {
    let (label, value) = match item {
        // The title says it.
        Item::Clearance(_) => return None,
        Item::Runway(r) => ("Pista", r.clone()),
        Item::HoldShort(r) => ("Antes da", r.clone()),
        Item::CrossRunway(r) => ("Cruzar", r.clone()),
        Item::Altitude(ft) => ("Altitude", format!("{ft} pés")),
        Item::Heading(h) => ("Proa", format!("{h:03}")),
        Item::Speed(kt) => ("Velocidade", format!("{kt} kt")),
        Item::Squawk(c) => ("Transponder", format!("{c:04}")),
        Item::Frequency(hz) => ("Frequência", mhz(*hz)),
        Item::Limit(l) => ("Até", l.clone()),
        Item::Via(v) => ("Via", v.join(", ")),
        Item::Altimeter(a) => ("QNH", a.hpa.to_string()),
    };
    Some(StripItem {
        label: label.into(),
        value,
        check,
    })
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
        Action::IfrClearance { sid: Some(sid), .. } => out.push(info("Saída", sid.clone())),
        Action::Taxi { vias, parking, .. } | Action::TaxiCorrection { vias, parking, .. } => {
            if !vias.is_empty() {
                out.push(info("Via", vias.join(", ")));
            }
            out.extend(parking.as_ref().map(|p| info("Box", p.clone())));
        }
        Action::ClearApproach { name, .. }
        | Action::ExpectApproach { name, .. }
        | Action::AssignStar { name } => {
            out.push(info("Nome", name.clone()));
        }
        Action::Direct { fix } => out.push(info("Fixo", fix.clone())),
        _ => {}
    }
    let altimeter = match action {
        Action::Taxi { altimeter, .. }
        | Action::Descend { altimeter, .. }
        | Action::ClearApproach { altimeter, .. } => *altimeter,
        _ => None,
    };
    out.extend(altimeter.and_then(|a| strip_item(&Item::Altimeter(a), ItemCheck::Info)));
    let wind = match action {
        Action::Takeoff { wind, .. }
        | Action::VfrTakeoff { wind, .. }
        | Action::Land { wind, .. }
        | Action::TouchAndGo { wind, .. } => *wind,
        _ => None,
    };
    out.extend(wind.map(|w| info("Vento", format!("{:03}/{}", w.dir_mag, w.kt))));
    out
}

#[cfg(test)]
mod tests {
    use atc_contracts::atc::{ClearanceVerb, Role};
    use atc_contracts::geo::LatLon;

    use super::*;
    use crate::EngineConfig;

    fn strip(action: &Action, wrong: &[Item]) -> (String, Vec<ItemCheck>) {
        let mut e = Engine::new(EngineConfig::default());
        let ground = Station {
            id: "g".into(),
            airport: "ZZAA".into(),
            role: Role::Ground,
            freq: 121_900_000,
            name: "Aurora Ground".into(),
            pos: LatLon { lat: 0.0, lon: 0.0 },
            elev_ft: 0.0,
            role_by_name: false,
        };
        let id = e.open_strip(&ground, action);
        e.mark_strip(id, &[], wrong);
        let s = e.view().strips.remove(0);
        let values = s.items.iter().map(|i| i.value.as_str());
        let line: Vec<&str> = std::iter::once(s.title.as_str()).chain(values).collect();
        (line.join(" · "), s.items.iter().map(|i| i.check).collect())
    }

    #[test]
    fn strips_say_only_what_matters() {
        let taxi = Action::Taxi {
            runway: Some("27".into()),
            parking: None,
            vias: vec!["B".into(), "E".into(), "A".into()],
            crossings: vec![],
            hold_short: Some("27".into()),
            altimeter: None,
            degraded: false,
        };
        let (line, checks) = strip(&taxi, &[Item::HoldShort("27".into())]);
        assert_eq!(line, "Táxi · pista 27 · B, E, A");
        assert_eq!(checks, [ItemCheck::Wrong, ItemCheck::Info]);
        let push = Action::Pushback { facing_mag: None };
        let verb = Item::Clearance(ClearanceVerb::Pushback);
        assert_eq!(strip(&push, &[verb]).0, "Pushback");
        assert_eq!(
            strip(&Action::Climb { alt_ft: 5000 }, &[]).0,
            "Subir · 5000 pés"
        );
    }
}
