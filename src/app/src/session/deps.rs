//! What the session uses from outside. Everything is optional: without any of it, it works by text.

use std::fs;
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use atc_contracts::atc::Lang;
use atc_contracts::ui::{ApiKey, VoiceStatus};
use atc_contracts::voice::VoiceReply;
use serde_json::Value;

use crate::ai::{Https, Transport};
use crate::audio::{self, Audio, AudioClip, AudioEvent, Devices};
use crate::ptt::Ptt;
use crate::secrets::{self, Secret};
use crate::store::Store;
use crate::voice_client::VoiceClient;

#[derive(Default)]
pub struct Deps {
    pub voice: Option<Box<dyn Voice>>,
    pub audio: Option<Box<dyn Sound>>,
    pub ai: Option<AiDeps>,
    pub store: Option<Store>,
    pub ptt: Option<Ptt>,
}

pub struct AiDeps {
    pub transport: Arc<dyn Transport>,
    pub keys: Box<dyn Keys>,
}

impl Default for AiDeps {
    fn default() -> Self {
        Self {
            transport: Arc::new(Https::default()),
            keys: Box::new(CredentialManager),
        }
    }
}

/// Progress of the voice installation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Install {
    Percent(u8),
    Done,
    Failed,
}

/// Speech recognition and synthesis; every call returns at once (see `VoiceClient`).
pub trait Voice {
    fn installed(&self, lang: Lang) -> bool;
    fn install(&mut self, lang: Lang) -> Result<(), String>;
    /// `Done` and `Failed` come once; `None` when nothing is being installed.
    fn installing(&mut self) -> Option<Install>;
    fn set_idle(&mut self, idle_s: u32);
    fn warm_up(&mut self, lang: Lang);
    fn transcribe(&mut self, id: u64, lang: Lang, hints: Vec<String>, pcm: &[i16]);
    fn speak(&mut self, id: u64, lang: Lang, voice: u32, speed: f32, text: String);
    fn poll(&mut self) -> Vec<(VoiceReply, Vec<i16>)>;
    fn tick(&mut self, now: f64);
    fn status(&self) -> VoiceStatus;
    fn pid(&self) -> Option<u32>;
    fn retry(&mut self);
}

/// Microphone and loudspeaker; every call returns at once (see `Audio`).
pub trait Sound {
    fn begin_capture(&mut self);
    fn end_capture(&mut self);
    fn capturing(&self) -> bool;
    fn play(&mut self, clip: AudioClip);
    fn stop(&mut self);
    fn busy(&self) -> bool;
    fn poll(&mut self) -> Vec<AudioEvent>;
    fn set_devices(&mut self, input: Option<&str>, output: Option<&str>);
    /// The list arrives later: asking Windows for it can take a while.
    fn devices(&self) -> Receiver<Devices>;
}

impl Sound for Audio {
    fn begin_capture(&mut self) {
        Audio::begin_capture(self);
    }
    fn end_capture(&mut self) {
        Audio::end_capture(self);
    }
    fn capturing(&self) -> bool {
        Audio::capturing(self)
    }
    fn play(&mut self, clip: AudioClip) {
        Audio::play(self, clip);
    }
    fn stop(&mut self) {
        Audio::stop(self);
    }
    fn busy(&self) -> bool {
        Audio::busy(self)
    }
    fn poll(&mut self) -> Vec<AudioEvent> {
        Audio::poll(self)
    }
    fn set_devices(&mut self, input: Option<&str>, output: Option<&str>) {
        Audio::set_devices(self, input, output);
    }
    fn devices(&self) -> Receiver<Devices> {
        let (tx, rx) = channel();
        thread::spawn(move || tx.send(audio::devices()));
        rx
    }
}

/// Where the user's API key is kept.
pub trait Keys {
    fn load(&self) -> Result<Option<Secret>, String>;
    fn save(&self, key: ApiKey) -> Result<(), String>;
    fn clear(&self) -> Result<(), String>;
}

pub struct CredentialManager;

impl Keys for CredentialManager {
    fn load(&self) -> Result<Option<Secret>, String> {
        secrets::load()
    }
    fn save(&self, key: ApiKey) -> Result<(), String> {
        secrets::save(key)
    }
    fn clear(&self) -> Result<(), String> {
        secrets::clear()
    }
}

/// `atc-voice.exe` beside the application, its files and their installation.
pub struct LocalVoice {
    exe: PathBuf,
    dir: PathBuf,
    client: VoiceClient,
    idle_s: u32,
    job: Option<Job>,
}

struct Job {
    child: Child,
    lines: Receiver<Value>,
    lang: Lang,
    done_mb: f64,
    percent: u8,
    ok: bool,
}

impl Drop for Job {
    fn drop(&mut self) {
        // An interrupted download starts again from the packages already in place.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl LocalVoice {
    /// Files are looked for in `ATC_VOICE_DIR`, beside the program and in the data folder. With none
    /// installed they go beside the program, when it can be written.
    pub fn find(data: Option<&Path>, idle_s: u32) -> Result<Self, String> {
        let app = std::env::current_exe()
            .map_err(|_| "Não foi possível localizar a pasta do aplicativo.")?;
        let beside = app.with_file_name("voice");
        let given = std::env::var_os("ATC_VOICE_DIR").map(PathBuf::from);
        let dir = given.unwrap_or_else(|| {
            let data = data.map(|d| d.join("voice"));
            let all = [Some(beside.clone()), data.clone()];
            let installed = all.into_iter().flatten().find(|d| has(d, "lib"));
            installed
                .or_else(|| data.filter(|_| !writable(&beside)))
                .unwrap_or(beside)
        });
        // The voice process runs in another folder.
        let dir = std::path::absolute(&dir).unwrap_or(dir);
        let exe = app.with_file_name("atc-voice.exe");
        Ok(Self {
            client: VoiceClient::new(exe.clone(), dir.clone(), idle_s),
            exe,
            dir,
            idle_s,
            job: None,
        })
    }
}

/// `atc-voice --fetch` writes this mark last.
fn has(dir: &Path, package: &str) -> bool {
    dir.join(package).join("sha256.txt").is_file()
}

fn writable(dir: &Path) -> bool {
    let probe = dir.join(".probe");
    let created = !dir.exists();
    let ok = fs::create_dir_all(dir).is_ok() && fs::write(&probe, "").is_ok();
    let _ = fs::remove_file(probe);
    if created {
        let _ = fs::remove_dir(dir);
    }
    ok
}

fn code(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "en",
        Lang::Pt => "pt",
    }
}

/// Approximate download, for the progress only.
fn megabytes(package: &str) -> f64 {
    match package {
        "lib" => 34.0,
        "tts" => 85.0,
        _ => 108.0,
    }
}

impl Voice for LocalVoice {
    fn installed(&self, lang: Lang) -> bool {
        ["lib", "tts", code(lang)]
            .into_iter()
            .all(|p| has(&self.dir, p))
    }

    fn install(&mut self, lang: Lang) -> Result<(), String> {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if self.job.is_some() {
            return Err("A voz já está sendo baixada.".into());
        }
        // A running process would keep the files open.
        self.client = VoiceClient::new(self.exe.clone(), self.dir.clone(), self.idle_s);
        let mut child = Command::new(&self.exe)
            .arg("--dir")
            .arg(&self.dir)
            .args(["--fetch", code(lang)])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|_| "Não encontrei o programa de voz (atc-voice.exe).")?;
        let (tx, lines) = channel();
        if let Some(out) = child.stdout.take() {
            thread::spawn(move || {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    let sent = serde_json::from_str(&line).map(|v| tx.send(v));
                    if matches!(sent, Ok(Err(_))) {
                        return;
                    }
                }
            });
        }
        self.job = Some(Job {
            child,
            lines,
            lang,
            done_mb: 0.0,
            percent: 0,
            ok: false,
        });
        Ok(())
    }

    fn installing(&mut self) -> Option<Install> {
        let job = self.job.as_mut()?;
        loop {
            match job.lines.try_recv() {
                Ok(v) => job.read(&v),
                Err(TryRecvError::Empty) => return Some(Install::Percent(job.percent)),
                Err(TryRecvError::Disconnected) => break,
            }
        }
        let done = job.ok;
        self.job = None;
        Some(if done { Install::Done } else { Install::Failed })
    }

    fn set_idle(&mut self, idle_s: u32) {
        self.idle_s = idle_s;
        self.client.set_idle(idle_s);
    }
    fn warm_up(&mut self, lang: Lang) {
        self.client.warm_up(lang);
    }
    fn transcribe(&mut self, id: u64, lang: Lang, hints: Vec<String>, pcm: &[i16]) {
        self.client.transcribe(id, lang, hints, pcm);
    }
    fn speak(&mut self, id: u64, lang: Lang, voice: u32, speed: f32, text: String) {
        self.client.speak(id, lang, voice, speed, text);
    }
    fn poll(&mut self) -> Vec<(VoiceReply, Vec<i16>)> {
        self.client.poll()
    }
    fn tick(&mut self, now: f64) {
        self.client.tick(now);
    }
    fn status(&self) -> VoiceStatus {
        self.client.status()
    }
    fn pid(&self) -> Option<u32> {
        self.client.pid()
    }
    fn retry(&mut self) {
        self.client.retry();
    }
}

impl Job {
    fn read(&mut self, v: &Value) {
        let package = v["package"].as_str().unwrap_or_default();
        let total: f64 = ["lib", "tts", code(self.lang)]
            .iter()
            .map(|p| megabytes(p))
            .sum();
        let part = match v["event"].as_str() {
            Some("done") => {
                self.ok = true;
                self.done_mb = total;
                0.0
            }
            Some("installed") => {
                self.done_mb += megabytes(package);
                0.0
            }
            Some("download") => v["bytes"].as_f64().unwrap_or(0.0) / 1e6,
            Some("extract") => megabytes(package),
            _ => return,
        };
        let percent = (self.done_mb + part) / total * 100.0;
        self.percent = self.percent.max(percent.clamp(0.0, 100.0) as u8);
    }
}
