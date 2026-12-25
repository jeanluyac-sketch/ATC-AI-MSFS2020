//! Controllers, actions and transmissions.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::geo::LatLon;
use crate::sim::Hz;

/// Where a value came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Origin {
    Simulator,
    AppRule,
    Pilot,
    State,
    User,
    External,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Role {
    Atis,
    Awos,
    Clearance,
    Apron,
    Ground,
    Tower,
    Departure,
    Approach,
    Center,
    Fss,
    Unicom,
    Ctaf,
    Multicom,
}

/// `id` looks like "ZZAA:TOWER:118700000"; `role_by_name` marks a role deduced from the name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Station {
    pub id: String,
    pub airport: String,
    pub role: Role,
    pub freq: Hz,
    pub name: String,
    pub pos: LatLon,
    pub elev_ft: f64,
    pub role_by_name: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Lang {
    En,
    Pt,
}

/// Phraseology profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Profile {
    IcaoEn,
    FaaEn,
    DeceaPt,
}

impl Profile {
    pub fn lang(self) -> Lang {
        match self {
            Profile::IcaoEn | Profile::FaaEn => Lang::En,
            Profile::DeceaPt => Lang::Pt,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Wind {
    pub dir_mag: u16,
    pub kt: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Altimeter {
    pub hpa: u16,
    pub inhg_x100: u16,
}

/// `airline` is (telephony, flight number).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Callsign {
    pub written: String,
    pub airline: Option<(String, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Phase {
    Initializing,
    Parked,
    ClearanceDelivered,
    Pushback,
    TaxiOut,
    HoldingShort,
    LinedUp,
    TakeoffRoll,
    RejectedTakeoff,
    InitialClimb,
    Departure,
    Enroute,
    Descent,
    Approach,
    Pattern,
    Final,
    GoAround,
    Landing,
    RunwayExit,
    TaxiIn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Zone {
    Surface,
    Aerodrome,
    Terminal,
    Enroute,
}

/// Everything a controller can say; `Taxi::crossings` are runways cleared to cross.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Action {
    // Clearance
    IfrClearance {
        limit: String,
        sid: Option<String>,
        runway: Option<String>,
        initial_alt_ft: i32,
        squawk: u16,
        dep_freq: Option<Hz>,
    },
    // Ground
    Pushback {
        facing_mag: Option<u16>,
    },
    Taxi {
        runway: Option<String>,
        parking: Option<String>,
        vias: Vec<String>,
        crossings: Vec<String>,
        hold_short: Option<String>,
        altimeter: Option<Altimeter>,
        degraded: bool,
    },
    CrossRunway {
        runway: String,
    },
    HoldPosition,
    TaxiCorrection {
        vias: Vec<String>,
        hold_short: Option<String>,
        parking: Option<String>,
    },
    // Tower
    LineUp {
        runway: String,
    },
    Takeoff {
        runway: String,
        wind: Option<Wind>,
    },
    VfrTakeoff {
        runway: String,
        wind: Option<Wind>,
    },
    Land {
        runway: String,
        wind: Option<Wind>,
    },
    TouchAndGo {
        runway: String,
        wind: Option<Wind>,
    },
    ContinueApproach {
        runway: String,
        reason: Option<String>,
    },
    GoAround {
        runway: String,
        alt_ft: i32,
    },
    Circuit {
        runway: String,
        side: Side,
        alt_ft: Option<i32>,
    },
    ExitRunway {
        via: Option<String>,
    },
    // Radar
    RadarContact {
        position: String,
    },
    Climb {
        alt_ft: i32,
    },
    Descend {
        alt_ft: i32,
        altimeter: Option<Altimeter>,
    },
    Heading {
        mag: u16,
        turn: Option<Side>,
    },
    Direct {
        fix: String,
    },
    Speed {
        kt: u16,
    },
    ResumeNav,
    ClearApproach {
        name: String,
        runway: String,
        altimeter: Option<Altimeter>,
    },
    AssignStar {
        name: String,
    },
    // Information
    Atis(AtisInfo),
    Traffic {
        clock: u8,
        nm: u8,
        alt_ft: Option<i32>,
        kind: String,
    },
    WindAndRunway {
        runway: Option<String>,
        wind: Option<Wind>,
    },
    ExpectApproach {
        name: String,
        runway: String,
        altimeter: Option<Altimeter>,
    },
    // Handoff
    Handoff {
        name: String,
        role: Role,
        freq: Hz,
    },
    // Dialogue
    ReadbackCorrect,
    CorrectReadback {
        items: Vec<Item>,
    },
    RequestReadback {
        items: Vec<Item>,
    },
    SayAgain,
    RepeatLast,
    Standby,
    Roger,
    RadioCheck,
    Unable {
        reason: UnableReason,
    },
    RedirectTo {
        name: String,
        freq: Hz,
    },
    // Deviations and emergency
    CheckAltitude {
        alt_ft: i32,
    },
    OffRoute,
    AckEmergency {
        pan: bool,
        runway: Option<String>,
    },
}

impl Action {
    /// Variant name, stable for logs and the AI option list.
    pub fn name(&self) -> &'static str {
        match self {
            Action::IfrClearance { .. } => "IfrClearance",
            Action::Pushback { .. } => "Pushback",
            Action::Taxi { .. } => "Taxi",
            Action::CrossRunway { .. } => "CrossRunway",
            Action::HoldPosition => "HoldPosition",
            Action::TaxiCorrection { .. } => "TaxiCorrection",
            Action::LineUp { .. } => "LineUp",
            Action::Takeoff { .. } => "Takeoff",
            Action::VfrTakeoff { .. } => "VfrTakeoff",
            Action::Land { .. } => "Land",
            Action::TouchAndGo { .. } => "TouchAndGo",
            Action::ContinueApproach { .. } => "ContinueApproach",
            Action::GoAround { .. } => "GoAround",
            Action::Circuit { .. } => "Circuit",
            Action::ExitRunway { .. } => "ExitRunway",
            Action::RadarContact { .. } => "RadarContact",
            Action::Climb { .. } => "Climb",
            Action::Descend { .. } => "Descend",
            Action::Heading { .. } => "Heading",
            Action::Direct { .. } => "Direct",
            Action::Speed { .. } => "Speed",
            Action::ResumeNav => "ResumeNav",
            Action::ClearApproach { .. } => "ClearApproach",
            Action::AssignStar { .. } => "AssignStar",
            Action::Atis(_) => "Atis",
            Action::Traffic { .. } => "Traffic",
            Action::WindAndRunway { .. } => "WindAndRunway",
            Action::ExpectApproach { .. } => "ExpectApproach",
            Action::Handoff { .. } => "Handoff",
            Action::ReadbackCorrect => "ReadbackCorrect",
            Action::CorrectReadback { .. } => "CorrectReadback",
            Action::RequestReadback { .. } => "RequestReadback",
            Action::SayAgain => "SayAgain",
            Action::RepeatLast => "RepeatLast",
            Action::Standby => "Standby",
            Action::Roger => "Roger",
            Action::RadioCheck => "RadioCheck",
            Action::Unable { .. } => "Unable",
            Action::RedirectTo { .. } => "RedirectTo",
            Action::CheckAltitude { .. } => "CheckAltitude",
            Action::OffRoute => "OffRoute",
            Action::AckEmergency { .. } => "AckEmergency",
        }
    }

    /// Items the pilot must read back (doc 05 §9.1).
    ///
    /// `CorrectReadback` and `RequestReadback` return none: the original instruction stays pending.
    pub fn readback(&self) -> Vec<Item> {
        let on_runway =
            |runway: &String, verb| vec![Item::Runway(runway.clone()), Item::Clearance(verb)];
        match self {
            Action::IfrClearance {
                limit,
                runway,
                initial_alt_ft,
                squawk,
                dep_freq,
                ..
            } => {
                let mut items = vec![Item::Limit(limit.clone())];
                items.extend(runway.clone().map(Item::Runway));
                items.extend([Item::Altitude(*initial_alt_ft), Item::Squawk(*squawk)]);
                items.extend(dep_freq.map(Item::Frequency));
                items
            }
            Action::Pushback { .. } => vec![Item::Clearance(ClearanceVerb::Pushback)],
            Action::Taxi {
                runway,
                crossings,
                hold_short,
                ..
            } => {
                let mut items: Vec<Item> = runway.clone().map(Item::Runway).into_iter().collect();
                items.extend(crossings.iter().cloned().map(Item::CrossRunway));
                items.extend(hold_short.clone().map(Item::HoldShort));
                items
            }
            Action::CrossRunway { runway } => vec![Item::CrossRunway(runway.clone())],
            Action::TaxiCorrection { hold_short, .. } => hold_short
                .clone()
                .map(Item::HoldShort)
                .into_iter()
                .collect(),
            Action::LineUp { runway } => on_runway(runway, ClearanceVerb::LineUp),
            Action::Takeoff { runway, .. } | Action::VfrTakeoff { runway, .. } => {
                on_runway(runway, ClearanceVerb::Takeoff)
            }
            Action::Land { runway, .. } => on_runway(runway, ClearanceVerb::Land),
            Action::TouchAndGo { runway, .. } => on_runway(runway, ClearanceVerb::TouchAndGo),
            Action::GoAround { alt_ft, .. } => vec![
                Item::Clearance(ClearanceVerb::GoAround),
                Item::Altitude(*alt_ft),
            ],
            Action::Circuit { runway, alt_ft, .. } => {
                let mut items = vec![Item::Runway(runway.clone())];
                items.extend(alt_ft.map(Item::Altitude));
                items
            }
            Action::Climb { alt_ft }
            | Action::Descend { alt_ft, .. }
            | Action::CheckAltitude { alt_ft } => {
                vec![Item::Altitude(*alt_ft)]
            }
            Action::Heading { mag, .. } => vec![Item::Heading(*mag)],
            Action::Speed { kt } => vec![Item::Speed(*kt)],
            Action::ClearApproach { runway, .. } => on_runway(runway, ClearanceVerb::Approach),
            Action::Handoff { freq, .. } | Action::RedirectTo { freq, .. } => {
                vec![Item::Frequency(*freq)]
            }
            Action::ExpectApproach { altimeter, .. } => {
                altimeter.map(Item::Altimeter).into_iter().collect()
            }
            Action::HoldPosition
            | Action::ContinueApproach { .. }
            | Action::ExitRunway { .. }
            | Action::RadarContact { .. }
            | Action::Direct { .. }
            | Action::ResumeNav
            | Action::AssignStar { .. }
            | Action::Atis(_)
            | Action::Traffic { .. }
            | Action::WindAndRunway { .. }
            | Action::ReadbackCorrect
            | Action::CorrectReadback { .. }
            | Action::RequestReadback { .. }
            | Action::SayAgain
            | Action::RepeatLast
            | Action::Standby
            | Action::Roger
            | Action::RadioCheck
            | Action::Unable { .. }
            | Action::OffRoute
            | Action::AckEmergency { .. } => vec![],
        }
    }

    /// True when it authorises or restricts the aircraft's movement; a frequency change does not.
    pub fn is_clearance(&self) -> bool {
        matches!(
            self,
            Action::IfrClearance { .. }
                | Action::Pushback { .. }
                | Action::Taxi { .. }
                | Action::CrossRunway { .. }
                | Action::HoldPosition
                | Action::TaxiCorrection { .. }
                | Action::LineUp { .. }
                | Action::Takeoff { .. }
                | Action::VfrTakeoff { .. }
                | Action::Land { .. }
                | Action::TouchAndGo { .. }
                | Action::ContinueApproach { .. }
                | Action::GoAround { .. }
                | Action::Circuit { .. }
                | Action::ExitRunway { .. }
                | Action::Climb { .. }
                | Action::Descend { .. }
                | Action::Heading { .. }
                | Action::Direct { .. }
                | Action::Speed { .. }
                | Action::ResumeNav
                | Action::ClearApproach { .. }
                | Action::AssignStar { .. }
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AtisInfo {
    pub airport: String,
    pub letter: char,
    pub runway: Option<String>,
    pub wind: Option<Wind>,
    pub calm: bool,
    pub altimeter: Option<Altimeter>,
    pub temp_c: Option<i16>,
    pub visibility_m: Option<u32>,
    pub precipitation: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum UnableReason {
    NotMyRole,
    NoData,
    RunwayOccupied,
    NoFlightPlan,
    NotNow,
}

/// One value inside an instruction or a readback.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Item {
    Runway(String),
    HoldShort(String),
    CrossRunway(String),
    Altitude(i32),
    Heading(u16),
    Speed(u16),
    Squawk(u16),
    Frequency(Hz),
    Limit(String),
    Via(Vec<String>),
    Clearance(ClearanceVerb),
    Altimeter(Altimeter),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ClearanceVerb {
    Takeoff,
    Land,
    TouchAndGo,
    LineUp,
    Pushback,
    Approach,
    GoAround,
}

/// Closed set of values a transmission may contain.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grounding {
    pub numbers: BTreeSet<String>,
    pub words: BTreeSet<String>,
    pub names: BTreeSet<String>,
}

/// `spoken` goes to the TTS, `written` to the screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rendered {
    pub spoken: String,
    pub written: String,
    pub grounding: Grounding,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Speaker {
    Pilot,
    Pm,
    Atc { station: String },
    Intercom,
    System,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LogLine {
    pub t: f64,
    pub speaker: Speaker,
    pub freq: Option<Hz>,
    pub text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readback_name_and_clearance_of_every_action() {
        use Action as A;
        use ClearanceVerb as V;
        use Item as I;
        let r = || "27L".to_string();
        let rwy = |v| vec![I::Runway(r()), I::Clearance(v)];
        let qnh = Altimeter {
            hpa: 1013,
            inhg_x100: 2992,
        };
        let altimeter = Some(qnh);
        let wind = Some(Wind {
            dir_mag: 270,
            kt: 8,
        });
        let atis = AtisInfo {
            airport: "ZZAA".into(),
            letter: 'A',
            runway: Some(r()),
            wind,
            calm: false,
            altimeter,
            temp_c: None,
            visibility_m: None,
            precipitation: None,
        };
        let cases: Vec<(Action, Vec<Item>, bool)> = vec![
            (
                A::IfrClearance {
                    limit: "ZZBB".into(),
                    sid: Some("AUR1A".into()),
                    runway: Some(r()),
                    initial_alt_ft: 5000,
                    squawk: 4271,
                    dep_freq: Some(119_100_000),
                },
                vec![
                    I::Limit("ZZBB".into()),
                    I::Runway(r()),
                    I::Altitude(5000),
                    I::Squawk(4271),
                    I::Frequency(119_100_000),
                ],
                true,
            ),
            (
                A::Pushback {
                    facing_mag: Some(90),
                },
                vec![I::Clearance(V::Pushback)],
                true,
            ),
            (
                A::Taxi {
                    runway: Some(r()),
                    parking: None,
                    vias: vec!["A".into()],
                    crossings: vec!["04".into()],
                    hold_short: Some(r()),
                    altimeter,
                    degraded: false,
                },
                vec![
                    I::Runway(r()),
                    I::CrossRunway("04".into()),
                    I::HoldShort(r()),
                ],
                true,
            ),
            (
                A::CrossRunway { runway: r() },
                vec![I::CrossRunway(r())],
                true,
            ),
            (A::HoldPosition, vec![], true),
            (
                A::TaxiCorrection {
                    vias: vec!["B".into()],
                    hold_short: Some(r()),
                    parking: None,
                },
                vec![I::HoldShort(r())],
                true,
            ),
            (A::LineUp { runway: r() }, rwy(V::LineUp), true),
            (A::Takeoff { runway: r(), wind }, rwy(V::Takeoff), true),
            (A::VfrTakeoff { runway: r(), wind }, rwy(V::Takeoff), true),
            (A::Land { runway: r(), wind }, rwy(V::Land), true),
            (
                A::TouchAndGo { runway: r(), wind },
                rwy(V::TouchAndGo),
                true,
            ),
            (
                A::ContinueApproach {
                    runway: r(),
                    reason: None,
                },
                vec![],
                true,
            ),
            (
                A::GoAround {
                    runway: r(),
                    alt_ft: 3000,
                },
                vec![I::Clearance(V::GoAround), I::Altitude(3000)],
                true,
            ),
            (
                A::Circuit {
                    runway: r(),
                    side: Side::Left,
                    alt_ft: Some(1300),
                },
                vec![I::Runway(r()), I::Altitude(1300)],
                true,
            ),
            (A::ExitRunway { via: None }, vec![], true),
            (
                A::RadarContact {
                    position: String::new(),
                },
                vec![],
                false,
            ),
            (A::Climb { alt_ft: 9000 }, vec![I::Altitude(9000)], true),
            (
                A::Descend {
                    alt_ft: 4000,
                    altimeter,
                },
                vec![I::Altitude(4000)],
                true,
            ),
            (
                A::Heading {
                    mag: 270,
                    turn: None,
                },
                vec![I::Heading(270)],
                true,
            ),
            (
                A::Direct {
                    fix: "BORAL".into(),
                },
                vec![],
                true,
            ),
            (A::Speed { kt: 180 }, vec![I::Speed(180)], true),
            (A::ResumeNav, vec![], true),
            (
                A::ClearApproach {
                    name: "ILS 27L".into(),
                    runway: r(),
                    altimeter,
                },
                rwy(V::Approach),
                true,
            ),
            (
                A::AssignStar {
                    name: "BOR1A".into(),
                },
                vec![],
                true,
            ),
            (A::Atis(atis), vec![], false),
            (
                A::Traffic {
                    clock: 2,
                    nm: 5,
                    alt_ft: None,
                    kind: String::new(),
                },
                vec![],
                false,
            ),
            (
                A::WindAndRunway {
                    runway: Some(r()),
                    wind,
                },
                vec![],
                false,
            ),
            (
                A::ExpectApproach {
                    name: "ILS 27L".into(),
                    runway: r(),
                    altimeter,
                },
                vec![I::Altimeter(qnh)],
                false,
            ),
            (
                A::Handoff {
                    name: "Tower".into(),
                    role: Role::Tower,
                    freq: 118_700_000,
                },
                vec![I::Frequency(118_700_000)],
                false,
            ),
            (A::ReadbackCorrect, vec![], false),
            (
                A::CorrectReadback {
                    items: vec![I::Speed(180)],
                },
                vec![],
                false,
            ),
            (
                A::RequestReadback {
                    items: vec![I::Speed(180)],
                },
                vec![],
                false,
            ),
            (A::SayAgain, vec![], false),
            (A::RepeatLast, vec![], false),
            (A::Standby, vec![], false),
            (A::Roger, vec![], false),
            (A::RadioCheck, vec![], false),
            (
                A::Unable {
                    reason: UnableReason::NoData,
                },
                vec![],
                false,
            ),
            (
                A::RedirectTo {
                    name: "Ground".into(),
                    freq: 121_900_000,
                },
                vec![I::Frequency(121_900_000)],
                false,
            ),
            (
                A::CheckAltitude { alt_ft: 5000 },
                vec![I::Altitude(5000)],
                false,
            ),
            (A::OffRoute, vec![], false),
            (
                A::AckEmergency {
                    pan: false,
                    runway: Some(r()),
                },
                vec![],
                false,
            ),
        ];
        assert_eq!(cases.len(), 42);
        for (action, items, clearance) in cases {
            assert_eq!(action.readback(), items, "{action:?}");
            assert_eq!(action.is_clearance(), clearance, "{action:?}");
            let variant = format!("{action:?}");
            let variant = variant.split([' ', '(']).next().unwrap();
            assert_eq!(action.name(), variant);
        }
    }

    #[test]
    fn taxi_to_a_stand_needs_no_item() {
        let taxi = Action::Taxi {
            runway: None,
            parking: Some("3".into()),
            vias: vec![],
            crossings: vec![],
            hold_short: None,
            altimeter: None,
            degraded: false,
        };
        assert!(taxi.readback().is_empty());
    }
}
