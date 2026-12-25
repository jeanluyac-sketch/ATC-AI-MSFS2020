//! Invented voice, sound and AI, and a clock moved by hand.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use atc_app::ai::{AiError, Response, Transport};
use atc_app::audio::{AudioClip, AudioEvent, Devices};
use atc_app::secrets::Secret;
use atc_app::session::{AiDeps, Deps, Install, Keys, Session, Sound, Voice};
use atc_app::store::Store;
use atc_contracts::atc::{Lang, LogLine, Speaker};
use atc_contracts::sim::SimLink;
use atc_contracts::ui::{ApiKey, PttKind, Settings, UiCommand, VoiceStatus};
use atc_contracts::voice::VoiceReply;
use serde_json::{Value, json};

pub const KEY: &str = "sk-canary-456";
/// The window's rhythm.
const TICK: f64 = 0.05;

pub struct Bench {
    pub s: Session,
    /// Steps of `TICK`, counted so that every run is the same.
    ticks: u64,
    log: Vec<LogLine>,
    seen: u64,
    /// Dropped after the session.
    _folder: Option<Folder>,
}

impl Bench {
    pub fn new(s: Session) -> Self {
        let mut b = Self {
            s,
            ticks: 0,
            log: vec![],
            seen: 0,
            _folder: None,
        };
        b.collect();
        b
    }

    /// Behind a simulator every command needs an audit on the disk.
    pub fn sim(link: Box<dyn SimLink>, mut deps: Deps, settings: Settings) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let folder = Folder::new(&format!("sim{}", COUNT.fetch_add(1, SeqCst)));
        let own = || Store::open(folder.0.clone());
        deps.store = Some(deps.store.take().unwrap_or_else(own));
        let mut b = Self::new(Session::new(link, deps, settings));
        b._folder = Some(folder);
        b
    }

    pub fn demo(seed: u64, deps: Deps, settings: Settings) -> Self {
        Self::new(Session::demo(seed, deps, settings))
    }

    fn collect(&mut self) {
        let (all, new) = self.s.lines_since(self.seen);
        self.log.extend_from_slice(new);
        self.seen = all;
    }

    /// Real seconds.
    pub fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds / TICK).round() as u32 {
            self.s.step(self.ticks as f64 * TICK);
            self.ticks += 1;
            self.collect();
        }
    }

    /// The computer sleeps: the next step comes much later.
    pub fn sleep(&mut self, seconds: f64) {
        self.ticks += (seconds / TICK).round() as u64;
    }

    pub fn until(&mut self, limit_s: f64, done: impl Fn(&Self) -> bool) {
        for _ in 0..(limit_s / TICK) as u32 {
            if done(self) {
                return;
            }
            self.run(TICK);
        }
        assert!(done(self), "never happened\n{}", self.text());
    }

    /// For answers of another thread: the clock of the session stands almost still.
    pub fn wait(&mut self, done: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(start.elapsed() < Duration::from_secs(20), "{}", self.text());
            std::thread::sleep(Duration::from_millis(5));
            self.s.step(self.ticks as f64 * TICK);
            self.collect();
        }
    }

    /// The log, with what a command wrote after the last step.
    pub fn lines(&self) -> Vec<LogLine> {
        let mut all = self.log.clone();
        all.extend_from_slice(self.s.lines_since(self.seen).1);
        all
    }

    pub fn text(&self) -> String {
        let line = |l: &LogLine| format!("{:.1} {:?}: {}", l.t, l.speaker, l.text);
        self.lines().iter().map(line).collect::<Vec<_>>().join("\n")
    }

    pub fn has(&self, part: &str) -> bool {
        self.lines().iter().any(|l| l.text.contains(part))
    }

    pub fn count(&self, who: &Speaker) -> usize {
        self.lines().iter().filter(|l| l.speaker == *who).count()
    }

    fn send(&mut self, kind: PttKind, text: &str) {
        let text = text.into();
        self.s.command(UiCommand::SendText { kind, text });
    }

    pub fn radio(&mut self, text: &str) {
        self.send(PttKind::Radio, text);
    }

    pub fn intercom(&mut self, text: &str) {
        self.send(PttKind::Intercom, text);
    }
}

/// A temporary folder of one test.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("atc-session-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub fn files(&self) -> Vec<PathBuf> {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                if e.path().is_dir() {
                    walk(&e.path(), out);
                } else {
                    out.push(e.path());
                }
            }
        }
        let mut out = vec![];
        walk(&self.0, &mut out);
        out
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
pub struct VoiceState {
    pub warmed: u32,
    pub hints: Vec<String>,
    /// What the next recordings turn out to say.
    pub hears: Vec<String>,
    pub spoken: Vec<(u32, f32, String)>,
    pub dead: bool,
    pub missing: bool,
    installing: Option<Install>,
    replies: Vec<(VoiceReply, Vec<i16>)>,
}

struct FakeVoice(Rc<RefCell<VoiceState>>);

impl FakeVoice {
    fn reply(&self, id: u64, reply: VoiceReply, pcm: Vec<i16>) {
        let mut v = self.0.borrow_mut();
        let dead = VoiceReply::Error {
            id: Some(id),
            message: "dead".into(),
        };
        let reply = if v.dead { dead } else { reply };
        v.replies.push((reply, pcm));
    }
}

impl Voice for FakeVoice {
    fn installed(&self, _: Lang) -> bool {
        !self.0.borrow().missing
    }
    fn install(&mut self, _: Lang) -> Result<(), String> {
        self.0.borrow_mut().installing = Some(Install::Percent(40));
        Ok(())
    }
    fn installing(&mut self) -> Option<Install> {
        let mut v = self.0.borrow_mut();
        if v.installing.is_some() && !v.missing {
            v.installing = None;
            return Some(Install::Done);
        }
        v.installing
    }
    fn set_idle(&mut self, _: u32) {}
    fn warm_up(&mut self, _: Lang) {
        self.0.borrow_mut().warmed += 1;
    }
    fn transcribe(&mut self, id: u64, _: Lang, hints: Vec<String>, _: &[i16]) {
        let text = {
            let mut v = self.0.borrow_mut();
            v.hints = hints;
            v.hears.remove(0)
        };
        self.reply(id, VoiceReply::Transcript { id, text, ms: 1 }, vec![]);
    }
    fn speak(&mut self, id: u64, _: Lang, voice: u32, speed: f32, text: String) {
        self.0.borrow_mut().spoken.push((voice, speed, text));
        let rate = 16_000;
        self.reply(id, VoiceReply::Audio { id, rate, ms: 1 }, vec![1; 100]);
    }
    fn poll(&mut self) -> Vec<(VoiceReply, Vec<i16>)> {
        std::mem::take(&mut self.0.borrow_mut().replies)
    }
    fn tick(&mut self, _: f64) {}
    fn status(&self) -> VoiceStatus {
        // It gives up only after a request failed, as the real client.
        let v = self.0.borrow();
        if v.dead && v.replies.is_empty() {
            VoiceStatus::Unavailable("parou".into())
        } else {
            VoiceStatus::Ready
        }
    }
    fn pid(&self) -> Option<u32> {
        None
    }
    fn retry(&mut self) {}
}

#[derive(Default)]
pub struct SoundState {
    pub begun: u32,
    /// The first sample of the microphone arrived.
    pub recording: bool,
    pub clips: Vec<AudioClip>,
    pub playing: bool,
    pub no_microphone: bool,
    /// Looks at `poll` until the clip ends.
    left: u32,
    events: Vec<AudioEvent>,
}

struct FakeSound(Rc<RefCell<SoundState>>);

impl Sound for FakeSound {
    fn begin_capture(&mut self) {
        self.0.borrow_mut().begun += 1;
    }
    fn end_capture(&mut self) {
        let mut s = self.0.borrow_mut();
        s.recording = false;
        if s.no_microphone {
            let why = "Nenhum microfone encontrado.";
            s.events.push(AudioEvent::Problem(why.into()));
            s.events.push(AudioEvent::Captured(vec![]));
        } else {
            s.events.push(AudioEvent::Captured(vec![0; 16_000]));
        }
    }
    fn capturing(&self) -> bool {
        self.0.borrow().recording
    }
    fn play(&mut self, clip: AudioClip) {
        let mut s = self.0.borrow_mut();
        assert!(!s.playing, "two voices at once");
        s.clips.push(clip);
        s.playing = true;
        // One second at the window's rhythm.
        s.left = 20;
    }
    fn stop(&mut self) {
        let mut s = self.0.borrow_mut();
        (s.playing, s.recording) = (false, false);
    }
    fn busy(&self) -> bool {
        self.0.borrow().playing
    }
    fn poll(&mut self) -> Vec<AudioEvent> {
        let mut s = self.0.borrow_mut();
        s.left = s.left.saturating_sub(1);
        if s.left == 0 {
            s.playing = false;
        }
        std::mem::take(&mut s.events)
    }
    fn set_devices(&mut self, _: Option<&str>, _: Option<&str>) {}
    fn devices(&self) -> Receiver<Devices> {
        channel().1
    }
}

#[derive(Default)]
pub struct Fakes {
    pub voice: Rc<RefCell<VoiceState>>,
    pub sound: Rc<RefCell<SoundState>>,
}

impl Fakes {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn deps(&self) -> Deps {
        Deps {
            voice: Some(Box::new(FakeVoice(self.voice.clone()))),
            audio: Some(Box::new(FakeSound(self.sound.clone()))),
            ..Deps::default()
        }
    }
}

pub enum Reply {
    /// The default option with a courtesy word after the call sign.
    Greeting,
    /// A clearance nobody gave.
    Forbidden,
    Chat(&'static str),
    Fail,
    Slow(Duration),
}

/// The AI service.
pub struct Net {
    reply: Reply,
    calls: AtomicU32,
    key: Mutex<Option<String>>,
}

impl Net {
    pub fn new(reply: Reply) -> Arc<Self> {
        Arc::new(Self {
            reply,
            calls: AtomicU32::new(0),
            key: Mutex::new(Some(KEY.into())),
        })
    }

    pub fn deps(self: &Arc<Self>) -> AiDeps {
        AiDeps {
            transport: self.clone(),
            keys: Box::new(FakeKeys(self.clone())),
        }
    }

    pub fn forget_key(&self) {
        *self.key.lock().unwrap() = None;
    }

    pub fn calls(&self) -> u32 {
        self.calls.load(SeqCst)
    }
}

impl Transport for Net {
    fn post(&self, _: &Secret, body: &[u8], _: Duration) -> Result<Response, AiError> {
        self.calls.fetch_add(1, SeqCst);
        let body: Value = serde_json::from_slice(body).unwrap();
        let user = body["messages"][0]["content"].as_str().unwrap();
        let option = || {
            let line = user.lines().find_map(|l| l.strip_prefix("0: ")).unwrap();
            line.to_string()
        };
        let out = match &self.reply {
            Reply::Fail => return Err(AiError::Network),
            Reply::Slow(wait) => {
                std::thread::sleep(*wait);
                return Err(AiError::Timeout);
            }
            Reply::Greeting => {
                let option = option();
                let (callsign, rest) = option.split_once(", ").unwrap();
                json!({ "option": 0, "text": format!("{callsign}, good evening, {rest}") })
            }
            Reply::Forbidden => {
                json!({ "option": 0, "text": format!("{}, cleared to land", option()) })
            }
            Reply::Chat(text) => json!({ "text": text }),
        };
        let body = json!({
            "content": [{ "type": "text", "text": out.to_string() }],
            "stop_reason": "end_turn"
        });
        Ok(Response {
            status: 200,
            body: body.to_string().into_bytes(),
        })
    }
}

struct FakeKeys(Arc<Net>);

impl Keys for FakeKeys {
    fn load(&self) -> Result<Option<Secret>, String> {
        let key = self.0.key.lock().unwrap().clone();
        key.map(|k| Secret::new(ApiKey(k))).transpose()
    }
    fn save(&self, key: ApiKey) -> Result<(), String> {
        *self.0.key.lock().unwrap() = Some(key.0);
        Ok(())
    }
    fn clear(&self) -> Result<(), String> {
        self.0.forget_key();
        Ok(())
    }
}

/// Builds the scripted SimConnect.dll in `dir`, as `tests/fake-simconnect` does.
pub fn fake_simconnect(dir: &Path) -> PathBuf {
    let dll = dir.join("SimConnect.dll");
    let source = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fake-simconnect/src/lib.rs"
    );
    let status = Command::new(Path::new(env!("CARGO")).with_file_name("rustc"))
        .args(["--edition", "2024", "--crate-type", "cdylib", "-o"])
        .arg(&dll)
        .arg(source)
        .status();
    assert!(status.unwrap().success());
    dll
}
