//! Window model, independent of the graphics library.

use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::atc::{Lang, LogLine, Origin, Phase, Profile, Station};
use crate::geo::{LatLon, Xy};
use crate::guard::SimCommand;
use crate::sim::{FlightPlan, FlightRules, Hz};

/// Snapshot the session publishes at up to 10 Hz; `log` keeps the last 200 lines.
#[derive(Clone, Debug, PartialEq)]
pub struct UiModel {
    pub conn: Conn,
    pub demo: bool,
    pub time_scale: f64,
    /// The faster clock went back to 1x because it is the turn of the pilot.
    pub clock_held: bool,
    pub callsign: String,
    pub aircraft: Option<AircraftSummary>,
    pub airport: Option<String>,
    pub phase: Phase,
    pub radios: Vec<UiRadio>,
    pub transmitter: Option<u8>,
    pub active: Option<Station>,
    pub expected: Option<Station>,
    pub strips: Vec<Strip>,
    pub cues: Vec<Cue>,
    pub log: Vec<LogLine>,
    pub map: Option<Arc<MapModel>>,
    pub overlay: MapOverlay,
    pub proposals: Vec<Proposal>,
    pub alerts: Vec<String>,
    pub voice: VoiceStatus,
    pub ai: AiStatus,
    pub pm_level: u8,
    pub stopped: bool,
    pub plan: FlightPlan,
    /// Session clock, in seconds: the same as `LogLine::t` and `Proposal::expires`.
    pub now: f64,
    pub assigned_squawk: Option<u16>,
    /// Names of the audio devices, refreshed by `UiCommand::RefreshDevices`.
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    /// Answer to `UiCommand::CapturePtt`; back to `None` when a capture starts or is cancelled.
    pub captured: Option<(PttKind, PttBinding)>,
    pub has_api_key: bool,
    pub memory: MemoryUse,
}

impl Default for UiModel {
    fn default() -> Self {
        Self {
            conn: Conn::Idle,
            demo: false,
            time_scale: 1.0,
            clock_held: false,
            callsign: String::new(),
            aircraft: None,
            airport: None,
            phase: Phase::Initializing,
            radios: vec![],
            transmitter: None,
            active: None,
            expected: None,
            strips: vec![],
            cues: vec![],
            log: vec![],
            map: None,
            overlay: MapOverlay::default(),
            proposals: vec![],
            alerts: vec![],
            voice: VoiceStatus::default(),
            ai: AiStatus::default(),
            pm_level: Settings::default().pm_level,
            stopped: false,
            plan: FlightPlan {
                rules: None,
                origin: None,
                destination: None,
                cruise_ft: None,
                waypoints: vec![],
                source: Origin::User,
            },
            now: 0.0,
            assigned_squawk: None,
            inputs: vec![],
            outputs: vec![],
            captured: None,
            has_api_key: false,
            memory: MemoryUse::default(),
        }
    }
}

/// Private memory in MB; `voice_mb` is `None` while the voice process is closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MemoryUse {
    pub app_mb: f32,
    pub voice_mb: Option<f32>,
}

/// Simulator connection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Conn {
    /// No simulator chosen yet (start screen).
    Idle,
    Connecting,
    Connected {
        sim: String,
    },
    Lost {
        reason: String,
    },
}

/// Aircraft numbers shown in the window; `dest_*` are `None` without a located destination.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AircraftSummary {
    pub title: String,
    pub on_ground: bool,
    pub alt_ft: f64,
    pub gs_kt: f64,
    pub vs_fpm: f64,
    pub hdg_mag: f64,
    pub squawk: Option<u16>,
    pub dest_nm: Option<f64>,
    pub dest_bearing_mag: Option<f64>,
}

/// Voice process state, for the language of the chosen profile.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VoiceStatus {
    /// The voice files are not on this computer.
    NotInstalled,
    /// Percent downloaded.
    Downloading(u8),
    /// Installed and not running; starts on demand.
    #[default]
    Idle,
    Loading,
    Ready,
    Listening,
    Transcribing,
    Speaking,
    Unavailable(String),
}

/// Optional AI state.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiStatus {
    #[default]
    Off,
    Ready,
    Thinking,
    Unavailable(String),
}

/// PM proposal waiting for the pilot; `id` goes back in `UiCommand::Approve` or `Reject`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    pub id: u64,
    pub cmd: SimCommand,
    pub text: String,
    pub expires: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UiRadio {
    pub index: u8,
    pub active: Hz,
    pub standby: Hz,
    pub station: Option<String>,
    pub status: UiStation,
}

/// Who answers on a radio's active frequency.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum UiStation {
    Resolved,
    Ambiguous(Vec<Station>),
    Unknown,
    Off,
}

/// Flight progress strip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Strip {
    pub station: String,
    pub title: String,
    pub items: Vec<StripItem>,
    pub state: StripState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StripState {
    Pending,
    Done,
    /// A new instruction of the same kind took its place.
    Superseded,
    /// Ended without the right answer: never in force, unless it only informed.
    Unconfirmed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StripItem {
    pub label: String,
    pub value: String,
    pub check: ItemCheck,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemCheck {
    Pending,
    Ok,
    Wrong,
    Info,
}

/// What the pilot can say now: `title` in pt-BR, `say` in exact phraseology.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cue {
    pub title: String,
    pub say: String,
    pub primary: bool,
}

/// Static airport drawing, in the local frame of `frame_ref`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapModel {
    pub icao: String,
    pub runways: Vec<MapRunway>,
    pub taxiways: Vec<MapEdge>,
    pub stands: Vec<MapStand>,
    pub holds: Vec<Xy>,
    pub frame_ref: LatLon,
}

/// Runway from threshold `a` to threshold `b`, with the name painted at each end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapRunway {
    pub a: Xy,
    pub b: Xy,
    pub width_m: f64,
    pub name_a: String,
    pub name_b: String,
}

/// Taxiway segment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapEdge {
    pub a: Xy,
    pub b: Xy,
    pub width_m: f64,
    pub name: Option<String>,
}

/// Parking stand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapStand {
    pub pos: Xy,
    pub radius_m: f64,
    pub name: String,
}

/// Moving part of the map; pairs are (position, true heading).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MapOverlay {
    pub aircraft: Option<(Xy, f64)>,
    pub route: Vec<Xy>,
    pub traffic: Vec<(Xy, f64)>,
    pub hold: Option<Xy>,
}

/// What the window asks the session to do.
#[derive(Clone, Debug, PartialEq)]
pub enum UiCommand {
    PttDown(PttKind),
    PttUp(PttKind),
    /// Take the next key or joystick button pressed after every one is released; Esc never counts.
    CapturePtt(PttKind),
    CancelCapture,
    RefreshDevices,
    /// Download the voice files of a language.
    InstallVoice(Lang),
    /// The text field started (`true`) or stopped having something written.
    Typing(bool),
    /// Delete the conversations saved on this computer.
    ClearHistory,
    SendText {
        kind: PttKind,
        text: String,
    },
    Tune {
        com: u8,
        hz: Hz,
        active: bool,
    },
    Swap {
        com: u8,
    },
    SelectTransmitter {
        com: u8,
    },
    SetSquawk(u16),
    ChooseStation {
        com: u8,
        station: String,
    },
    Approve(u64),
    Reject(u64),
    Stop,
    Resume,
    SetPmLevel(u8),
    SetPlan {
        origin: String,
        destination: String,
        rules: FlightRules,
        cruise_ft: i32,
    },
    SetTimeScale(f64),
    StartDemo,
    UseMsfs,
    /// Drop the current flight and go back to `Conn::Idle`.
    EndFlight,
    SaveSettings(Box<Settings>),
    SetApiKey(ApiKey),
    ClearApiKey,
    Repeat,
}

/// API key on its way to the credential store; not serialisable and hidden from `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(pub String);

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(***)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PttKind {
    Radio,
    Intercom,
}

/// Push-to-talk button: Windows virtual key or joystick button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PttBinding {
    Key(u16),
    Joy { device: u8, button: u8 },
}

/// User settings (`settings.json`); missing fields take the defaults.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub profile: Profile,
    pub pm_level: u8,
    pub pm_reads_back: bool,
    pub always_on_top: bool,
    pub compact: bool,
    pub ui_scale: f32,
    pub ptt_radio: PttBinding,
    pub ptt_intercom: PttBinding,
    /// `None` is the system default device.
    pub input_device: Option<String>,
    pub output_device: Option<String>,
    /// 0 to 1.
    pub volume: f32,
    /// 0 (clean) to 1.
    pub radio_effect: f32,
    pub ai_enabled: bool,
    pub ai_model: String,
    /// Given by the user; the simulator does not provide it (ADR-0011).
    pub transition_alt_ft: Option<i32>,
    pub simconnect_path: Option<String>,
    pub voice_idle_s: u32,
    /// Keep the conversation of each flight on this computer; the sound is never kept.
    pub save_history: bool,
    /// Where the window was; `None` until it is known.
    pub window: Option<WindowPlace>,
}

/// Outer corner and inner size of the window when not maximised, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            profile: Profile::IcaoEn,
            pm_level: 1,
            pm_reads_back: false,
            always_on_top: false,
            compact: false,
            ui_scale: 1.0,
            ptt_radio: PttBinding::Key(0xA3),    // right Ctrl
            ptt_intercom: PttBinding::Key(0xA1), // right Shift
            input_device: None,
            output_device: None,
            volume: 0.8,
            radio_effect: 0.5,
            ai_enabled: false,
            ai_model: "claude-haiku-5-5".into(),
            transition_alt_ft: None,
            simconnect_path: None,
            voice_idle_s: 90,
            save_history: false,
            window: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_fill_missing_fields() {
        let s: Settings = serde_json::from_str(r#"{"pm_level":2}"#).unwrap();
        assert_eq!(
            s,
            Settings {
                pm_level: 2,
                ..Settings::default()
            }
        );
    }

    #[test]
    fn api_key_never_reaches_debug_output() {
        let cmd = UiCommand::SetApiKey(ApiKey("canary".into()));
        assert!(!format!("{cmd:?}").contains("canary"));
    }
}
