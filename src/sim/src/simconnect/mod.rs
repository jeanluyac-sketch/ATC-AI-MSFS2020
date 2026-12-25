//! MSFS 2020 through SimConnect (doc 03). Everything happens inside [`SimLink::poll`]; only the
//! flight plan file is read in a thread of its own.

mod airport;
mod data;
#[allow(unsafe_code)]
mod ffi;
mod pln;
mod report;
mod session;

use std::collections::{HashSet, VecDeque};
use std::env;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use atc_contracts::guard::{ApprovedCommand, SimCommand};
use atc_contracts::sim::{SimEvent, SimLink};

use ffi::{Api, Conn};
use pln::PlanReader;
pub use pln::{MAX_PLN_BYTES, MAX_WAYPOINTS, parse_pln};
pub use report::report;
use session::{Diary, End, Session};

/// Seconds between connection attempts.
const RETRY_S: f64 = 5.0;
const MAX_QUEUE: usize = 64;

/// The only events this program can send. Names from Aircraft_Radio_Navigation_Events.htm; COM1 to COM3 are consecutive.
const COMMAND_EVENTS: [&str; 12] = [
    "COM_RADIO_SET_HZ",
    "COM2_RADIO_SET_HZ",
    "COM3_RADIO_SET_HZ",
    "COM_STBY_RADIO_SET_HZ",
    "COM2_STBY_RADIO_SET_HZ",
    "COM3_STBY_RADIO_SET_HZ",
    "COM1_RADIO_SWAP",
    "COM2_RADIO_SWAP",
    "COM3_RADIO_SWAP",
    "PILOT_TRANSMITTER_SET",
    "XPNDR_SET",
    "XPNDR_IDENT_ON",
];

/// Problems counted since the DLL was loaded, for diagnostics.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Packets dropped because their size or content was invalid.
    pub discarded: u64,
    /// Errors reported by the simulator about our requests.
    pub exceptions: u64,
    /// SIMCONNECT_EXCEPTION and parameter index of the last one.
    pub last_exception: Option<(u32, u32)>,
    pub last_plan_error: Option<String>,
}

/// Connection to MSFS 2020; reconnects by itself.
pub struct MsfsLink {
    api: Arc<Api>,
    session: Option<Session>,
    next_try: f64,
    /// Set by errors that retrying cannot solve.
    stopped: bool,
    queue: VecDeque<String>,
    buf: Vec<u8>,
    plans: PlanReader,
    stats: Stats,
    /// Every warning given so far, and those the caller did not take yet.
    warned: HashSet<String>,
    warnings: Vec<String>,
    /// Of the last connection that ended.
    diary: Diary,
}

impl MsfsLink {
    /// Loads SimConnect.dll from `path`, the program folder or the SDK, in this order.
    /// The simulator does not have to be running: [`SimLink::poll`] connects when it appears.
    pub fn open(path: Option<&Path>) -> Result<MsfsLink, String> {
        Self::load(&Self::find(path)?)
    }

    fn find(path: Option<&Path>) -> Result<PathBuf, String> {
        const DLL: &str = "SimConnect.dll";
        let exe = env::current_exe().ok();
        let sdk = env::var_os("MSFS_SDK").map(PathBuf::from);
        let candidates = [
            path.and_then(|p| std::path::absolute(p).ok()),
            exe.and_then(|e| Some(e.parent()?.join(DLL))),
            sdk.filter(|s| s.is_absolute())
                .map(|s| s.join("SimConnect SDK").join("lib").join(DLL)),
        ];
        candidates
            .into_iter()
            .flatten()
            .find(|p| p.is_file())
            .ok_or_else(|| {
                "SimConnect.dll não encontrada: indique o arquivo nas configurações, \
                 copie-o para a pasta do programa ou instale o SDK do MSFS 2020"
                    .into()
            })
    }

    fn load(dll: &Path) -> Result<MsfsLink, String> {
        Ok(MsfsLink {
            api: Api::load(dll)?,
            session: None,
            next_try: f64::NEG_INFINITY,
            stopped: false,
            queue: VecDeque::new(),
            buf: Vec::new(),
            plans: PlanReader::start(),
            stats: Stats::default(),
            warned: HashSet::new(),
            warnings: Vec::new(),
            diary: Diary::default(),
        })
    }

    pub fn stats(&self) -> &Stats {
        &self.stats
    }
}

impl SimLink for MsfsLink {
    fn poll(&mut self, now: f64, out: &mut Vec<SimEvent>) {
        if self.stopped {
            return;
        }
        if self.session.is_none() {
            if now < self.next_try {
                return;
            }
            self.next_try = now + RETRY_S;
            self.session = Conn::open(&self.api).map(|c| Session::new(c, now));
        }
        let Some(session) = &mut self.session else {
            return;
        };
        let result = session.pump(
            now,
            &mut self.buf,
            &mut self.queue,
            &mut self.plans,
            &mut self.stats,
            out,
        );
        for text in session.warnings.drain(..) {
            if self.warned.insert(text.clone()) {
                self.warnings.push(text);
            }
        }
        let Err(end) = result else { return };
        let was_open = session.build.is_some();
        // The interrupted airport is asked again on the next connection.
        if let Some(r) = session.reader.take() {
            self.queue.push_front(r.reader.icao);
        }
        self.diary = std::mem::take(&mut session.diary);
        self.session = None;
        self.next_try = now + RETRY_S;
        self.stopped = matches!(end, End::Fatal(_));
        if was_open || self.stopped {
            let reason = match end {
                End::Lost(r) => r.to_owned(),
                End::Fatal(r) => r,
            };
            out.push(SimEvent::Disconnected { reason });
        }
    }

    fn request_airport(&mut self, icao: &str) {
        // An invalid name is queued as it came, so that poll answers AirportMissing.
        let icao = valid_icao(icao).unwrap_or_else(|| icao.to_owned());
        let reading = self
            .session
            .as_ref()
            .and_then(|s| s.reader.as_ref())
            .is_some_and(|r| r.reader.icao == icao);
        if !reading && !self.queue.contains(&icao) && self.queue.len() < MAX_QUEUE {
            self.queue.push_back(icao);
        }
    }

    fn execute(&mut self, cmd: &ApprovedCommand) -> Result<(), String> {
        let Some(s) = self.session.as_mut().filter(|s| s.build.is_some()) else {
            return Err("sem conexão com o simulador".into());
        };
        if s.paused() {
            return Err("o simulador está em pausa".into());
        }
        s.send(cmd.cmd())
    }

    fn warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }
}

/// Index in `COMMAND_EVENTS` and event data.
fn command_event(cmd: SimCommand) -> Option<(u32, u32)> {
    let com = |c: u8| (1..=3).contains(&c).then(|| u32::from(c) - 1);
    Some(match cmd {
        SimCommand::SetActive { com: c, hz } => (com(c)?, hz),
        SimCommand::SetStandby { com: c, hz } => (3 + com(c)?, hz),
        SimCommand::Swap { com: c } => (6 + com(c)?, 0),
        SimCommand::SelectTransmitter { com: c } => (9, com(c)?),
        SimCommand::SetSquawk { code } => (10, data::to_bcd(code)?),
        SimCommand::Ident => (11, 0),
    })
}

/// Upper case; SimConnect takes at most 8 characters.
fn valid_icao(s: &str) -> Option<String> {
    let s = s.trim();
    ((1..=8).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then(|| s.to_ascii_uppercase())
}

fn utc_now() -> String {
    let s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    iso8601(s)
}

/// Seconds since 1970 as `YYYY-MM-DDThh:mm:ssZ`.
fn iso8601(secs: u64) -> String {
    let (mut days, s) = (secs / 86_400, secs % 86_400);
    let leap = |y: u64| y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    let mut year = 1970;
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    let feb = 28 + u64::from(leap(year));
    let mut month = 1;
    for len in [31, feb, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if days < len {
            break;
        }
        days -= len;
        month += 1;
    }
    format!(
        "{year:04}-{month:02}-{:02}T{:02}:{:02}:{:02}Z",
        days + 1,
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps() {
        assert_eq!(iso8601(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso8601(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso8601(1_798_761_599), "2026-12-31T23:59:59Z");
    }

    #[test]
    fn commands_map_to_the_catalogue() {
        let name = |cmd| command_event(cmd).map(|(e, v)| (COMMAND_EVENTS[e as usize], v));
        let hz = 118_700_000;
        assert_eq!(
            name(SimCommand::SetActive { com: 1, hz }),
            Some(("COM_RADIO_SET_HZ", hz))
        );
        assert_eq!(
            name(SimCommand::SetStandby { com: 3, hz }),
            Some(("COM3_STBY_RADIO_SET_HZ", hz))
        );
        assert_eq!(
            name(SimCommand::Swap { com: 2 }),
            Some(("COM2_RADIO_SWAP", 0))
        );
        assert_eq!(
            name(SimCommand::SelectTransmitter { com: 2 }),
            Some(("PILOT_TRANSMITTER_SET", 1))
        );
        assert_eq!(
            name(SimCommand::SetSquawk { code: 4271 }),
            Some(("XPNDR_SET", 0x4271))
        );
        assert_eq!(name(SimCommand::Ident), Some(("XPNDR_IDENT_ON", 0)));
        for bad in [
            SimCommand::Swap { com: 0 },
            SimCommand::SelectTransmitter { com: 4 },
            SimCommand::SetSquawk { code: 8000 },
        ] {
            assert_eq!(command_event(bad), None);
        }
    }

    #[test]
    fn a_missing_dll_is_explained_in_portuguese() {
        let Err(e) = MsfsLink::open(Some(Path::new("nao-existe/SimConnect.dll"))) else {
            // A developer machine may have the SDK installed.
            assert!(env::var_os("MSFS_SDK").is_some());
            return;
        };
        assert!(e.contains("SimConnect.dll não encontrada"), "{e}");
    }
}
