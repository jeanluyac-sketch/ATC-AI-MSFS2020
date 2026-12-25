//! The whole demonstration flight without a window, and the memory report.

use std::collections::BTreeSet;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::{say, warn};
use atc_app::memory;
use atc_app::session::{Deps, Heard, LocalVoice, Session, Voice};
use atc_app::store::Store;
use atc_contracts::atc::{LogLine, Profile, Speaker};
use atc_contracts::ui::{Settings, UiCommand, VoiceStatus};

/// Simulated seconds; the flight takes about 3,300.
const LIMIT_S: f64 = 6000.0;
/// Real time for one sentence to be spoken and recognised, model loading included.
const VOICE_WAIT: Duration = Duration::from_secs(120);

pub struct Options {
    pub seed: u64,
    pub profile: Profile,
    pub voice_loop: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            seed: 0,
            profile: Profile::IcaoEn,
            voice_loop: false,
        }
    }
}

pub fn fly(o: &Options, data: Option<&Path>) -> Result<(), String> {
    let settings = Settings {
        profile: o.profile,
        ..Settings::default()
    };
    let mut deps = Deps::default();
    if o.voice_loop {
        // The clock of the session is not the real one here: the process must not be thought idle.
        let voice = LocalVoice::find(data, u32::MAX)?;
        if !voice.installed(o.profile.lang()) {
            return Err("A voz deste idioma não está instalada.".into());
        }
        deps.voice = Some(Box::new(voice));
    }
    let mut s = Session::demo(o.seed, deps, settings);
    if o.voice_loop {
        s.relay_crew();
    }
    s.command(UiCommand::SetTimeScale(60.0));
    let (mut t, mut seen) = (0.0, 0);
    let (mut waiting, mut last) = (0.0, Instant::now());
    while s.parked_at().is_none() && s.now() < LIMIT_S {
        s.step(t);
        let (all, lines) = s.lines_since(seen);
        for l in lines {
            say(&line(l))?;
        }
        seen = all;
        let passed = std::mem::replace(&mut last, Instant::now()).elapsed();
        if s.relaying() {
            // The real clock, for the voice alone. A jump is a computer that slept.
            let passed = passed.as_secs_f64().min(1.0);
            t += passed;
            waiting += passed;
            if waiting > VOICE_WAIT.as_secs_f64() {
                return Err("A voz parou de responder.".into());
            }
            sleep(Duration::from_millis(5));
        } else {
            waiting = 0.0;
            // Short steps with the voice, so that one sentence is dealt with at a time.
            t += if o.voice_loop { 0.05 } else { 0.5 };
        }
    }
    if o.voice_loop {
        report(s.relayed())?;
    }
    match s.parked_at().as_deref() {
        Some("ZZBB") => say("Voo completo: estacionado em ZZBB."),
        Some(other) => Err(format!("O voo terminou no lugar errado: {other}.")),
        None => Err("O voo não terminou.".into()),
    }
}

pub fn line(l: &LogLine) -> String {
    let who = match &l.speaker {
        Speaker::Pilot => "Piloto",
        Speaker::Pm => "Copiloto (rádio)",
        Speaker::Atc { station } => station,
        Speaker::Intercom => "Copiloto (interfone)",
        Speaker::System => "Sistema",
    };
    let t = l.t as u32;
    format!("{:02}:{:02}  {who}: {}", t / 60, t % 60, l.text)
}

fn report(all: &[Heard]) -> Result<(), String> {
    let (mut first, mut again, mut failed) = (0, 0, BTreeSet::new());
    say("\nFalas que o reconhecedor entendeu diferente:")?;
    for h in all {
        if !h.understood {
            say(&format!("  dito:   {}\n  ouvido: {}", h.said, h.heard))?;
            failed.insert(&h.said);
        } else if failed.remove(&h.said) {
            again += 1;
        } else {
            first += 1;
        }
    }
    say(&format!(
        "Falas: {}. Entendidas de primeira: {first}. Exigiram repetição: {again}. Nunca \
         entendidas por inteiro: {}.",
        first + again + failed.len(),
        failed.len()
    ))
}

/// Memory of this program and, when installed, of the voice process with a recogniser loaded.
pub fn memory(data: Option<&Path>) -> Result<(), String> {
    let show = |name: &str, u: memory::Usage| {
        let mb = |b: u64| b as f64 / 1e6;
        let (private, set) = (mb(u.private_bytes), mb(u.working_set_bytes));
        say(&format!(
            "{name}: {private:.1} MB privados, {set:.1} MB em uso na RAM"
        ))
    };
    show("atc-ai", memory::own()?)?;
    let lang = Settings::default().profile.lang();
    let mut voice = LocalVoice::find(data, 90)?;
    if !voice.installed(lang) {
        return say("atc-voice: voz não instalada");
    }
    voice.warm_up(lang);
    let start = Instant::now();
    while voice.status() == VoiceStatus::Loading && start.elapsed() < VOICE_WAIT {
        voice.poll();
        sleep(Duration::from_millis(50));
    }
    let pid = voice.pid().ok_or("O programa de voz não abriu.")?;
    show("atc-voice", memory::of(pid)?)
}

/// Only listens. The same text goes to the terminal and to a file the user can send.
pub fn msfs_report(seconds: u32, data: Option<&Path>) -> Result<(), String> {
    let settings = data.map(|d| Store::open(d.into()).settings());
    let path = settings.and_then(|s| s.simconnect_path);
    let text = atc_sim::simconnect::report(path.as_deref().map(Path::new), seconds, &mut |p| {
        warn(p);
    });
    let shown = say(&text);
    let file = data.ok_or("Não encontrei a pasta de dados.")?;
    std::fs::write(file.join("msfs-report.txt"), &text)
        .map_err(|_| "Não consegui gravar o relatório em arquivo.")?;
    shown?;
    say("Gravado em msfs-report.txt, na pasta de dados do aplicativo (%LOCALAPPDATA%\\ATC-AI).")
}
