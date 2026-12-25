//! Runs `atc-voice.exe` on demand and talks to it without ever blocking the caller.

use std::collections::VecDeque;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;

use atc_contracts::atc::Lang;
use atc_contracts::ui::VoiceStatus;
use atc_contracts::voice::{VoiceReply, VoiceRequest, read_frame, write_frame};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Silence from the process with work pending: it is stuck. Includes loading a model.
const STUCK_S: f64 = 30.0;

struct Pending {
    id: u64,
    frame: Arc<[u8]>,
}

struct Process {
    child: Child,
    frames: Sender<Arc<[u8]>>,
    replies: Receiver<(VoiceReply, Vec<u8>)>,
    ready: bool,
    _job: job::Job,
}

impl Drop for Process {
    fn drop(&mut self) {
        // It keeps nothing on disk, so there is nothing to finish.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct VoiceClient {
    exe: PathBuf,
    dir: PathBuf,
    idle_s: f64,
    /// Last time given to `tick`.
    now: f64,
    last_activity: f64,
    process: Option<Process>,
    pending: VecDeque<Pending>,
    failed_early: Vec<VoiceReply>,
    restarted: bool,
    unavailable: Option<String>,
}

impl VoiceClient {
    /// Does not start the process. `dir` holds the models and the native library.
    pub fn new(exe: PathBuf, dir: PathBuf, idle_s: u32) -> Self {
        Self {
            exe,
            dir,
            idle_s: f64::from(idle_s),
            now: 0.0,
            last_activity: 0.0,
            process: None,
            pending: VecDeque::new(),
            failed_early: Vec::new(),
            restarted: false,
            unavailable: None,
        }
    }

    /// `atc-voice.exe` and `voice/` next to the running executable.
    pub fn beside_app(idle_s: u32) -> Result<Self, String> {
        let app = std::env::current_exe()
            .map_err(|_| "Não foi possível localizar a pasta do aplicativo.")?;
        let folder = app.parent().ok_or("Pasta do aplicativo inválida.")?;
        Ok(Self::new(
            folder.join("atc-voice.exe"),
            folder.join("voice"),
            idle_s,
        ))
    }

    pub fn set_idle(&mut self, idle_s: u32) {
        self.idle_s = f64::from(idle_s);
    }

    /// Starts the process and loads the recogniser, so it is ready when the pilot stops talking.
    pub fn warm_up(&mut self, lang: Lang) {
        let load = VoiceRequest::Load {
            stt: Some(lang),
            tts: None,
        };
        self.request(None, &load, &[]);
    }

    /// `pcm` is 16 kHz mono.
    pub fn transcribe(&mut self, id: u64, lang: Lang, hints: Vec<String>, pcm: &[i16]) {
        let binary: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
        let request = VoiceRequest::Transcribe { id, lang, hints };
        self.request(Some(id), &request, &binary);
    }

    pub fn speak(&mut self, id: u64, lang: Lang, voice: u32, speed: f32, text: String) {
        let request = VoiceRequest::Speak {
            id,
            lang,
            voice,
            speed,
            text,
        };
        self.request(Some(id), &request, &[]);
    }

    /// Replies since the last call; the samples are empty except for `VoiceReply::Audio`.
    /// Every `transcribe` and `speak` gets exactly one reply, an `Error` if the process is lost.
    pub fn poll(&mut self) -> Vec<(VoiceReply, Vec<i16>)> {
        let mut out = Vec::new();
        while let Some(process) = &mut self.process {
            match process.replies.try_recv() {
                Ok((reply, binary)) => {
                    self.last_activity = self.now;
                    let id = match &reply {
                        VoiceReply::Ready { .. } => {
                            process.ready = true;
                            None
                        }
                        VoiceReply::Transcript { id, .. } | VoiceReply::Audio { id, .. } => {
                            process.ready = true;
                            // It works again: a later crash deserves its own restart.
                            self.restarted = false;
                            Some(*id)
                        }
                        VoiceReply::Error { id, .. } => *id,
                    };
                    self.pending.retain(|p| Some(p.id) != id);
                    let pcm = binary
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|b| i16::from_le_bytes(*b))
                        .collect();
                    out.push((reply, pcm));
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.lost("O programa de voz parou de funcionar.");
                }
            }
        }
        out.extend(self.failed_early.drain(..).map(|r| (r, Vec::new())));
        out
    }

    /// Call often, with a clock in seconds that never goes back.
    pub fn tick(&mut self, now: f64) {
        self.now = now;
        if self.process.is_none() {
            return;
        }
        let quiet = now - self.last_activity;
        if !self.pending.is_empty() {
            if quiet > STUCK_S {
                self.lost("O programa de voz não respondeu a tempo.");
            }
        } else if quiet >= self.idle_s {
            self.process = None;
            self.restarted = false;
        }
    }

    pub fn status(&self) -> VoiceStatus {
        match (&self.unavailable, &self.process) {
            (Some(why), _) => VoiceStatus::Unavailable(why.clone()),
            (None, None) => VoiceStatus::Idle,
            (None, Some(p)) if p.ready => VoiceStatus::Ready,
            (None, Some(_)) => VoiceStatus::Loading,
        }
    }

    /// Process id, to measure its memory.
    pub fn pid(&self) -> Option<u32> {
        self.process.as_ref().map(|p| p.child.id())
    }

    /// Lets the voice be tried again after it became unavailable.
    pub fn retry(&mut self) {
        self.unavailable = None;
        self.restarted = false;
    }

    fn request(&mut self, id: Option<u64>, request: &VoiceRequest, binary: &[u8]) {
        let mut frame = Vec::with_capacity(binary.len() + 256);
        if write_frame(&mut frame, request, binary).is_err() {
            return self.fail(id, "Fala longa demais para o programa de voz.");
        }
        if let Some(why) = self.unavailable.clone() {
            return self.fail(id, &why);
        }
        if self.process.is_none() {
            match self.spawn() {
                Ok(p) => self.process = Some(p),
                Err(why) => return self.fail(id, &why),
            }
        }
        // Waiting starts now, unless the process already owes an older reply.
        if self.pending.is_empty() {
            self.last_activity = self.now;
        }
        let frame: Arc<[u8]> = frame.into();
        if let Some(p) = &self.process {
            // A closed channel shows up in `poll` as a lost process.
            let _ = p.frames.send(frame.clone());
        }
        if let Some(id) = id {
            self.pending.push_back(Pending { id, frame });
        }
    }

    fn fail(&mut self, id: Option<u64>, message: &str) {
        self.failed_early.push(VoiceReply::Error {
            id,
            message: message.into(),
        });
    }

    /// First loss: restart and send the unanswered requests again. Second: give up. With nothing
    /// unanswered the next request starts it again.
    fn lost(&mut self, why: &str) {
        self.process = None;
        if self.pending.is_empty() {
            return;
        }
        if !self.restarted {
            self.restarted = true;
            if let Ok(p) = self.spawn() {
                for r in &self.pending {
                    let _ = p.frames.send(r.frame.clone());
                }
                self.last_activity = self.now;
                self.process = Some(p);
                return;
            }
        }
        for p in std::mem::take(&mut self.pending) {
            self.fail(Some(p.id), why);
        }
        self.unavailable = Some(why.into());
    }

    fn spawn(&self) -> Result<Process, String> {
        let mut child = Command::new(&self.exe)
            .arg("--dir")
            .arg(&self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    "Programa de voz (atc-voice.exe) não encontrado. Você pode continuar por texto."
                        .to_string()
                } else {
                    format!("Não foi possível abrir o programa de voz: {e}")
                }
            })?;
        let (Some(mut stdin), Some(mut stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err("Não foi possível falar com o programa de voz.".into());
        };
        let job = match job::Job::holding(&child) {
            Ok(job) => job,
            Err(e) => {
                let _ = child.kill();
                return Err(format!("Não foi possível controlar o programa de voz: {e}"));
            }
        };
        // Pipes block while the process is busy with a model; both threads end with it.
        let (frames, frames_rx) = channel::<Arc<[u8]>>();
        thread::spawn(move || {
            for frame in frames_rx {
                if stdin
                    .write_all(&frame)
                    .and_then(|()| stdin.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
        let (replies_tx, replies) = channel();
        thread::spawn(move || {
            while let Ok(Some(reply)) = read_frame::<VoiceReply>(&mut stdout) {
                if replies_tx.send(reply).is_err() {
                    break;
                }
            }
        });
        Ok(Process {
            child,
            frames,
            replies,
            ready: false,
            _job: job,
        })
    }
}

/// Windows ends the voice process when the last handle to the job closes, even if the app crashes.
#[allow(unsafe_code)]
mod job {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::process::Child;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };
    use windows::core::PCWSTR;

    pub struct Job(#[allow(dead_code)] OwnedHandle);

    impl Job {
        pub fn holding(child: &Child) -> windows::core::Result<Job> {
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: the handle is new and owned by `job` alone; `limits` outlives the call and its
            // size is given; the child handle is valid while `child` is borrowed.
            unsafe {
                let handle = CreateJobObjectW(None, PCWSTR::null())?;
                let job = OwnedHandle::from_raw_handle(handle.0);
                SetInformationJobObject(
                    handle,
                    JobObjectExtendedLimitInformation,
                    (&raw const limits).cast(),
                    size_of_val(&limits) as u32,
                )?;
                AssignProcessToJobObject(handle, HANDLE(child.as_raw_handle()))?;
                Ok(Job(job))
            }
        }
    }
}
