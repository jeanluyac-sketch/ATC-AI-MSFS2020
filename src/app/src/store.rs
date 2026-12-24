//! Files of the application (ADR-0022): settings, airports read from the simulator, flights and audit.
//!
//! A file that cannot be read is renamed and reported, never deleted and never a reason to fail.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use atc_contracts::atc::LogLine;
use atc_contracts::guard::AuditRecord;
use atc_contracts::raw::RawAirport;
use atc_contracts::ui::{PttBinding, Settings};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;

const MAX_FILE: u64 = 64 << 20;
/// A flight file stops growing here; the audit moves to `audit.1.jsonl`.
const MAX_LOG: u64 = 5 << 20;
const KEEP_FLIGHTS: usize = 50;
const KEEP_AIRPORTS: usize = 200;

pub struct Store {
    dir: PathBuf,
    warnings: Vec<String>,
    flight: Option<File>,
    flights: u32,
}

impl Store {
    /// `%LOCALAPPDATA%\ATC-AI`.
    pub fn default_dir() -> Option<PathBuf> {
        let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
        base.is_absolute().then(|| base.join("ATC-AI"))
    }

    pub fn open(dir: PathBuf) -> Self {
        let mut warnings = vec![];
        for sub in ["airports", "flights"] {
            if fs::create_dir_all(dir.join(sub)).is_err() {
                warnings = vec!["Não consigo gravar na pasta de dados do aplicativo.".into()];
            }
        }
        prune(&dir.join("airports"), KEEP_AIRPORTS);
        prune(&dir.join("flights"), KEEP_FLIGHTS);
        Self {
            dir,
            warnings,
            flight: None,
            flights: 0,
        }
    }

    /// Problems since the last call, in words for the pilot.
    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }

    pub fn settings(&mut self) -> Settings {
        let read = self.read(
            &self.dir.join("settings.json"),
            "As configurações",
            |_| true,
        );
        checked(read.unwrap_or_default())
    }

    pub fn save_settings(&self, s: &Settings) -> Result<(), String> {
        write(&self.dir.join("settings.json"), s)
            .map_err(|_| "Não consegui gravar as configurações.".into())
    }

    /// Last reading of this airport from the simulator.
    pub fn airport(&mut self, icao: &str) -> Option<RawAirport> {
        let what = format!("Os dados gravados de {icao}");
        self.read(&self.airport_path(icao)?, &what, |a: &RawAirport| {
            a.icao == icao
        })
    }

    pub fn save_airport(&mut self, a: &RawAirport) {
        let saved = self.airport_path(&a.icao).map(|p| write(&p, a));
        if let Some(Err(_)) = saved {
            self.warnings
                .push(format!("Não consegui gravar os dados de {}.", a.icao));
        }
    }

    /// The code becomes a file name, so anything unusual is refused.
    fn airport_path(&self, icao: &str) -> Option<PathBuf> {
        const DEVICES: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
        let plain = (1..=8).contains(&icao.len())
            && icao
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
        let port = icao.len() == 4 && (icao.starts_with("COM") || icao.starts_with("LPT"));
        let device = DEVICES.contains(&icao) || port && icao.ends_with(|c: char| c.is_numeric());
        (plain && !device).then(|| self.dir.join("airports").join(format!("{icao}.json")))
    }

    pub fn start_flight(&mut self, demo: bool) {
        self.flights += 1;
        let kind = if demo { "demo" } else { "msfs" };
        let name = format!("{}-{:03}-{kind}.jsonl", unix(), self.flights);
        let path = self.dir.join("flights").join(name);
        self.flight = append(&path).ok();
        if self.flight.is_none() {
            self.warnings
                .push("Não consigo gravar o histórico deste voo.".into());
        }
    }

    pub fn log(&mut self, line: &LogLine) {
        let Some(file) = &mut self.flight else {
            return;
        };
        let full = file.metadata().is_ok_and(|m| m.len() > MAX_LOG);
        if full || append_json(file, line).is_err() {
            self.flight = None;
            self.warnings
                .push("O histórico deste voo parou de ser gravado.".into());
        }
    }

    /// False when it is not safely on the disk: then no command may be sent.
    pub fn audit(&mut self, r: &AuditRecord) -> bool {
        let path = self.dir.join("audit.jsonl");
        if fs::metadata(&path).is_ok_and(|m| m.len() > MAX_LOG) {
            // If it fails the file only keeps growing.
            let _ = fs::rename(&path, self.dir.join("audit.1.jsonl"));
        }
        let line = json!({ "unix": unix(), "record": r });
        append(&path)
            .and_then(|mut f| append_json(&mut f, &line).and_then(|()| f.sync_data()))
            .is_ok()
    }

    fn read<T: DeserializeOwned>(
        &mut self,
        path: &Path,
        what: &str,
        valid: impl Fn(&T) -> bool,
    ) -> Option<T> {
        let mut text = Vec::new();
        let read = File::open(path).and_then(|f| f.take(MAX_FILE).read_to_end(&mut text));
        match read {
            Err(e) if e.kind() == ErrorKind::NotFound => return None,
            Err(_) => {
                self.warnings
                    .push(format!("{what} não puderam ser lidos agora."));
                return None;
            }
            Ok(_) => {}
        }
        if let Ok(v) = serde_json::from_slice(&text)
            && valid(&v)
        {
            return Some(v);
        }
        let mut aside = path.as_os_str().to_owned();
        aside.push(format!(".{}.corrompido", unix()));
        let _ = fs::rename(path, aside);
        self.warnings.push(format!(
            "{what} estavam com defeito. Guardei o arquivo com outro nome e segui sem ele."
        ));
        None
    }
}

/// The file may have been edited by hand.
fn checked(mut s: Settings) -> Settings {
    let d = Settings::default();
    let within = |v: f32, lo: f32, hi: f32, or: f32| {
        if v.is_finite() { v.clamp(lo, hi) } else { or }
    };
    s.pm_level = s.pm_level.min(3);
    s.ui_scale = within(s.ui_scale, 0.5, 3.0, d.ui_scale);
    s.volume = within(s.volume, 0.0, 1.0, d.volume);
    s.radio_effect = within(s.radio_effect, 0.0, 1.0, d.radio_effect);
    s.voice_idle_s = s.voice_idle_s.clamp(10, 3600);
    // Left and right mouse buttons would talk at every click.
    for (b, or) in [
        (&mut s.ptt_radio, d.ptt_radio),
        (&mut s.ptt_intercom, d.ptt_intercom),
    ] {
        if matches!(b, PttBinding::Key(0..=2 | 0xFF..)) {
            *b = or;
        }
    }
    s
}

pub fn unix() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |d| d.as_secs())
}

/// Whole or not at all: a temporary file, then a rename.
fn write(path: &Path, value: &impl Serialize) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let done = File::create(&tmp).and_then(|mut f| {
        f.write_all(&serde_json::to_vec_pretty(value)?)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    });
    if done.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    done
}

fn append(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

/// One write per line, so a crash can only cut the last one.
fn append_json(file: &mut File, value: &impl Serialize) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(value)?;
    line.push(b'\n');
    file.write_all(&line)
}

/// Deletes the oldest of our own files; the ones set aside as corrupt stay.
fn prune(dir: &Path, keep: usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|e| {
            let path = e.path();
            let ext = path.extension().and_then(|x| x.to_str());
            matches!(ext, Some("json" | "jsonl"))
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    files.sort();
    let extra = files.len().saturating_sub(keep);
    for (_, path) in &files[..extra] {
        let _ = fs::remove_file(path);
    }
}
