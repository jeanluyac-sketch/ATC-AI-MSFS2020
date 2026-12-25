//! Files of the application (ADR-0022): settings, airports read from the simulator, flights and audit.
//!
//! A file that cannot be read is renamed and reported, never deleted and never a reason to fail.

use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{SystemTime, UNIX_EPOCH};

use atc_contracts::atc::LogLine;
use atc_contracts::guard::AuditRecord;
use atc_contracts::raw::RawAirport;
use atc_contracts::ui::{PttBinding, Settings};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

const MAX_FILE: u64 = 64 << 20;
/// A flight file stops growing here; the audit moves to `audit.1.jsonl`.
const MAX_LOG: u64 = 5 << 20;
const KEEP_FLIGHTS: usize = 50;
const KEEP_AIRPORTS: usize = 200;

/// Copies of the application that can each have their own audit file.
const MAX_COPIES: u32 = 9;

pub struct Store {
    /// `None` when Windows gives no place for it: nothing is read nor written.
    dir: Option<PathBuf>,
    warnings: Vec<String>,
    flight: Option<File>,
    /// Held open, so that another copy of the application takes another file.
    audit: Option<(PathBuf, File)>,
    /// Goes in every audit line: the ids of the records start again at each run.
    run: String,
}

impl Store {
    /// `%LOCALAPPDATA%\ATC-AI`.
    pub fn default_dir() -> Option<PathBuf> {
        let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
        base.is_absolute().then(|| base.join("ATC-AI"))
    }

    pub fn open(dir: PathBuf) -> Self {
        let mut made = true;
        for sub in ["airports", "flights"] {
            made &= fs::create_dir_all(dir.join(sub)).is_ok();
        }
        prune(&dir.join("airports"), KEEP_AIRPORTS);
        prune(&dir.join("flights"), KEEP_FLIGHTS);
        let mut s = Self::nowhere();
        s.dir = Some(dir);
        s.audit = s.open_audit();
        if made && s.audit.is_some() {
            s.warnings.clear();
        }
        s
    }

    pub fn open_default() -> Self {
        Self::default_dir().map_or_else(Self::nowhere, Self::open)
    }

    /// Windows did not say where the data goes.
    pub fn nowhere() -> Self {
        static RUNS: AtomicU32 = AtomicU32::new(0);
        let n = RUNS.fetch_add(1, Relaxed);
        Self {
            dir: None,
            warnings: vec!["Não consigo gravar na pasta de dados do aplicativo.".into()],
            flight: None,
            audit: None,
            run: format!("{}-{}-{n}", unix(), std::process::id()),
        }
    }

    fn path(&self, name: &str) -> Option<PathBuf> {
        Some(self.dir.as_ref()?.join(name))
    }

    /// Problems since the last call, in words for the pilot.
    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }

    pub fn settings(&mut self) -> Settings {
        self.settings_or(Settings::default())
    }

    /// `first` gives what the file does not say. A value this version does not know is ignored alone.
    pub fn settings_or(&mut self, first: Settings) -> Settings {
        let Ok(Value::Object(mut all)) = serde_json::to_value(&first) else {
            return first;
        };
        let read: Option<Map<String, Value>> = self
            .path("settings.json")
            .and_then(|p| self.read(&p, "As configurações", |_| true));
        for (name, value) in read.into_iter().flatten() {
            let alone = Map::from_iter([(name.clone(), value.clone())]);
            if serde_json::from_value::<Settings>(alone.into()).is_err() {
                self.reset(&name);
            } else {
                all.insert(name, value);
            }
        }
        let read = serde_json::from_value(all.into()).unwrap_or(first);
        let good = checked(read.clone());
        if let (Ok(Value::Object(read)), Ok(Value::Object(good))) =
            (serde_json::to_value(&read), serde_json::to_value(&good))
        {
            let bad = read.iter().filter(|(name, v)| good.get(*name) != Some(v));
            bad.for_each(|(name, _)| self.reset(name));
        }
        good
    }

    fn reset(&mut self, field: &str) {
        self.warnings.push(format!(
            "A configuração \"{}\" tinha um valor inválido e voltou ao padrão.",
            on_screen(field)
        ));
    }

    /// Fields written by a newer version stay in the file.
    pub fn save_settings(&self, s: &Settings) -> Result<(), String> {
        let save = |path: PathBuf| -> std::io::Result<()> {
            let old = fs::read(&path).unwrap_or_default();
            let mut all: Map<String, Value> = serde_json::from_slice(&old).unwrap_or_default();
            if let Value::Object(new) = serde_json::to_value(s)? {
                all.extend(new);
            }
            write(&path, &all)
        };
        self.path("settings.json")
            .and_then(|p| save(p).ok())
            .ok_or_else(|| "Não consegui gravar as configurações.".into())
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
        let dir = self.path("airports").filter(|_| plain && !device)?;
        Some(dir.join(format!("{icao}.json")))
    }

    /// Starts writing the conversation of a flight.
    pub fn start_flight(&mut self, demo: bool) {
        let kind = if demo { "demo" } else { "msfs" };
        self.flight = self.path("flights").and_then(|dir| {
            // Another copy may have started a flight in this same second.
            (1..1000).find_map(|n| {
                let name = format!("{}-{n:03}-{kind}.jsonl", unix());
                let file = OpenOptions::new()
                    .create_new(true)
                    .append(true)
                    .open(dir.join(name));
                file.ok()
            })
        });
        if self.flight.is_none() {
            self.warnings
                .push("Não consigo gravar o histórico deste voo.".into());
        }
    }

    pub fn end_flight(&mut self) {
        self.flight = None;
    }

    /// Deletes the conversations, and nothing else. False when some file stayed.
    pub fn clear_history(&mut self) -> bool {
        self.flight = None;
        let entries = self.path("flights").and_then(|d| fs::read_dir(d).ok());
        let files = entries.into_iter().flatten().flatten();
        let stayed = files
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .filter(|e| fs::remove_file(e.path()).is_err());
        stayed.count() == 0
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

    /// The first audit file no other copy is using.
    fn open_audit(&self) -> Option<(PathBuf, File)> {
        /// Others may read it meanwhile, not write nor delete.
        const SHARE_READ: u32 = 1;
        const IN_USE: i32 = 32;
        for n in 1..=MAX_COPIES {
            let path = self.path(&match n {
                1 => "audit.jsonl".into(),
                n => format!("audit-{n}.jsonl"),
            })?;
            let mut options = OpenOptions::new();
            options.create(true).append(true).share_mode(SHARE_READ);
            match options.open(&path) {
                Ok(file) => return Some((path, file)),
                Err(e) if e.raw_os_error() == Some(IN_USE) => {}
                Err(_) => return None,
            }
        }
        None
    }

    /// Whether the last record went to the disk; before the first, whether its file is open.
    pub fn audits(&self) -> bool {
        self.audit.is_some()
    }

    /// False when it is not safely on the disk: then no command may be sent.
    pub fn audit(&mut self, r: &AuditRecord) -> bool {
        let full = |(path, file): &mut (PathBuf, File)| {
            let full = file.metadata().is_ok_and(|m| m.len() > MAX_LOG);
            full.then(|| path.clone())
        };
        if let Some(path) = self.audit.as_mut().and_then(full) {
            self.audit = None;
            // If it fails the file only keeps growing.
            let _ = fs::rename(&path, path.with_extension("1.jsonl"));
        }
        let line = json!({ "unix": unix(), "run": self.run, "record": r });
        // After a failure, tried again from the start.
        let open = self.audit.take().or_else(|| self.open_audit());
        self.audit = open.filter(|(_, f)| {
            let mut f = f;
            append_json(&mut f, &line)
                .and_then(|()| f.sync_data())
                .is_ok()
        });
        self.audit.is_some()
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
/// The name the settings page gives to a field of the file.
fn on_screen(field: &str) -> &str {
    match field {
        "profile" => "Idioma do rádio",
        "pm_level" => "Copiloto",
        "pm_reads_back" => "O copiloto coteja por mim",
        "always_on_top" => "Manter sempre por cima das outras janelas",
        "compact" => "Compacto",
        "ui_scale" => "Tamanho do texto",
        "ptt_radio" => "Falar no rádio",
        "ptt_intercom" => "Falar com o copiloto",
        "input_device" => "Microfone",
        "output_device" => "Saída de som",
        "volume" => "Volume",
        "radio_effect" => "Som de rádio",
        "ai_enabled" => "Usar IA para frases mais naturais",
        "transition_alt_ft" => "Altitude de transição",
        "simconnect_path" => "SimConnect.dll",
        "save_history" => "Guardar a conversa dos voos neste computador",
        // Not on the page.
        "ai_model" => "Modelo da IA",
        "voice_idle_s" => "Tempo até fechar a voz",
        "window" => "Tamanho e posição da janela",
        other => other,
    }
}

/// Values out of range go back to the default.
fn checked(mut s: Settings) -> Settings {
    let d = Settings::default();
    let within = |v: &mut f32, lo: f32, hi: f32, or: f32| {
        if !(lo..=hi).contains(v) {
            *v = or;
        }
    };
    if s.pm_level > 3 {
        s.pm_level = d.pm_level;
    }
    within(&mut s.ui_scale, 0.5, 3.0, d.ui_scale);
    within(&mut s.volume, 0.0, 1.0, d.volume);
    within(&mut s.radio_effect, 0.0, 1.0, d.radio_effect);
    if !(10..=3600).contains(&s.voice_idle_s) {
        s.voice_idle_s = d.voice_idle_s;
    }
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

/// One write per line, so a crash can only cut the last one.
fn append_json(file: &mut impl Write, value: &impl Serialize) -> std::io::Result<()> {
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
