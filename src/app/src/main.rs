//! `atc-ai`: the window on the main thread and the session on another one.
#![windows_subsystem = "windows"]

mod headless;

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use atc_app::audio::Audio;
use atc_app::memory;
use atc_app::ptt::Ptt;
use atc_app::session::{AiDeps, Deps, LocalVoice, Session};
use atc_app::store::{Store, unix};
use atc_contracts::atc::Profile;
use atc_contracts::ui::{Settings, UiCommand, UiModel};

const HELP: &str = "\
atc-ai: controle de tráfego aéreo por voz para o MSFS 2020. Somente para simulação.

  atc-ai                  abre a janela
  atc-ai --demo           abre a janela já no voo de demonstração
  atc-ai --headless-demo  faz o voo de demonstração sem janela e imprime a conversa
      --seed N                  outro voo (0, 1, 2...)
      --profile icao|faa|br     fraseologia
      --voice-loop              cada fala da tripulação passa pela voz e volta por reconhecimento
  atc-ai --msfs-report [segundos]
                          escuta o MSFS sem comandar nada e grava um relatório de diagnóstico
  atc-ai --soak N         prova longa: N demonstrações a 60x na janela, com a memória de cada uma
                          em prova-longa.txt, na pasta de dados
  atc-ai --memory         mostra a memória usada pelo aplicativo e pela voz
  atc-ai --help           mostra esta ajuda";

/// Period of the session, and the shortest time between two models.
const STEP: Duration = Duration::from_millis(50);
const PUBLISH: Duration = Duration::from_millis(100);
/// How long the report listens to the simulator.
const REPORT_S: u32 = 30;

fn main() -> ExitCode {
    console::attach();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match parse(&args) {
        Ok(mode) => mode,
        Err(why) => {
            warn(&format!("{why}\n\n{HELP}"));
            return ExitCode::from(2);
        }
    };
    let dir = Store::default_dir();
    if let Some(dir) = &dir {
        record_crashes(dir);
    }
    let ok = match mode {
        Mode::Help => say(HELP),
        Mode::Memory => headless::memory(dir.as_deref()),
        Mode::Report(seconds) => headless::msfs_report(seconds, dir.as_deref()),
        Mode::Headless(options) => headless::fly(&options, dir.as_deref()),
        Mode::Window { demo } => {
            let _open = dir.as_deref().and_then(Running::start);
            window(demo, 0)
        }
        Mode::Soak(flights) => {
            let _open = dir.as_deref().and_then(Running::start);
            window(true, flights)
        }
    };
    match ok {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            warn(&why);
            ExitCode::FAILURE
        }
    }
}

/// Fails, instead of crashing, when nobody reads the output any more, as in `| head`.
fn say(text: &str) -> Result<(), String> {
    writeln!(std::io::stdout(), "{text}").map_err(|_| "A saída de texto foi fechada.".into())
}

fn warn(text: &str) {
    let _ = writeln!(std::io::stderr(), "{text}");
}

enum Mode {
    Help,
    Memory,
    Report(u32),
    Window {
        demo: bool,
    },
    /// Demonstrations flown one after the other in the window at the highest speed.
    Soak(u32),
    Headless(headless::Options),
}

fn parse(args: &[String]) -> Result<Mode, String> {
    let mut mode = None;
    let mut options = headless::Options::default();
    let mut only_headless = false;
    let mut args = args.iter().peekable();
    while let Some(a) = args.next() {
        let new = match a.as_str() {
            "--help" | "-h" => return Ok(Mode::Help),
            "--memory" => Mode::Memory,
            "--msfs-report" => match args.next_if(|n| !n.starts_with('-')) {
                None => Mode::Report(REPORT_S),
                Some(n) => {
                    let n = n.parse().ok().filter(|n| (1..=600).contains(n));
                    Mode::Report(n.ok_or("--msfs-report aceita de 1 a 600 segundos.")?)
                }
            },
            "--soak" => {
                let n = args.next().and_then(|n| n.parse().ok());
                let n = n.filter(|n| (1..=1000).contains(n));
                Mode::Soak(n.ok_or("--soak pede quantos voos, de 1 a 1000.")?)
            }
            "--demo" => Mode::Window { demo: true },
            "--headless-demo" => Mode::Headless(headless::Options::default()),
            option => {
                only_headless = true;
                match option {
                    "--seed" => {
                        let n = args.next().and_then(|n| n.parse().ok());
                        options.seed = n.ok_or("--seed pede um número.")?;
                    }
                    "--profile" => {
                        options.profile = match args.next().map(String::as_str) {
                            Some("icao") => Profile::IcaoEn,
                            Some("faa") => Profile::FaaEn,
                            Some("br") => Profile::DeceaPt,
                            _ => return Err("--profile pede icao, faa ou br.".into()),
                        };
                    }
                    "--voice-loop" => options.voice_loop = true,
                    _ => return Err(format!("Opção desconhecida: {option}")),
                }
                continue;
            }
        };
        if mode.replace(new).is_some() {
            return Err("Escolha só um modo.".into());
        }
    }
    match mode {
        Some(Mode::Headless(_)) => Ok(Mode::Headless(options)),
        _ if only_headless => {
            Err("--seed, --profile e --voice-loop só valem com --headless-demo.".into())
        }
        Some(mode) => Ok(mode),
        None => Ok(Mode::Window { demo: false }),
    }
}

/// The newest model not shown yet.
type Slot = Arc<Mutex<Option<Arc<UiModel>>>>;

fn window(demo: bool, soak: u32) -> Result<(), String> {
    let mut store = Store::open_default();
    let settings = store.settings_or(Settings {
        profile: language::profile(),
        ..Settings::default()
    });
    let (commands, orders) = channel();
    let slot = Slot::default();
    let closing = Arc::new(AtomicBool::new(false));
    let worker = {
        let (settings, slot, closing) = (settings.clone(), slot.clone(), closing.clone());
        thread::Builder::new()
            .name("session".into())
            .spawn(move || serve(demo, soak, store, settings, &orders, &slot, &closing))
            .map_err(|e| format!("Não foi possível iniciar o aplicativo: {e}"))?
    };
    let take = move || slot.lock().unwrap_or_else(PoisonError::into_inner).take();
    let shown = atc_ui::run(take, commands, settings);
    closing.store(true, SeqCst);
    // Ends the voice process and closes the files.
    let _ = worker.join();
    shown.map_err(|e| format!("Não foi possível abrir a janela: {e}"))
}

fn serve(
    demo: bool,
    soak: u32,
    store: Store,
    settings: Settings,
    orders: &Receiver<UiCommand>,
    slot: &Slot,
    closing: &AtomicBool,
) {
    let (input, output) = (&settings.input_device, &settings.output_device);
    let audio = Audio::start(input.as_deref(), output.as_deref());
    let data = Store::default_dir();
    let voice = LocalVoice::find(data.as_deref(), settings.voice_idle_s);
    let deps = Deps {
        voice: voice.ok().map(|v| Box::new(v) as _),
        audio: audio.ok().map(|a| Box::new(a) as _),
        ai: Some(AiDeps::default()),
        store: Some(store),
        ptt: Some(Ptt::start(settings.ptt_radio, settings.ptt_intercom)),
    };
    let mut session = if demo {
        Session::demo(0, deps, settings)
    } else {
        Session::idle(deps, settings)
    };
    let mut soak = Soak {
        flights: soak,
        done: 0,
    };
    soak.next(&mut session);
    let start = Instant::now();
    let mut shown: Option<(Instant, Arc<UiModel>)> = None;
    while !closing.load(SeqCst) {
        match orders.recv_timeout(STEP) {
            Ok(command) => {
                session.command(command);
                orders.try_iter().for_each(|c| session.command(c));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        session.step(start.elapsed().as_secs_f64());
        if session.parked_at().is_some() {
            soak.next(&mut session);
        }
        if shown.as_ref().is_some_and(|s| s.0.elapsed() < PUBLISH) {
            continue;
        }
        let new = session.model();
        if shown.as_ref().is_none_or(|s| differs(&s.1, &new)) {
            let new = Arc::new(new);
            *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(new.clone());
            shown = Some((Instant::now(), new));
        }
    }
}

struct Soak {
    flights: u32,
    done: u32,
}

impl Soak {
    /// Called before the first flight and at the end of each one.
    fn next(&mut self, session: &mut Session) {
        if self.done > self.flights || self.flights == 0 {
            return;
        }
        let mb = memory::own().map_or(0.0, |u| u.private_bytes as f64 / 1e6);
        let line = format!("{} voos: {mb:.1} MB privados", self.done);
        let path = Store::default_dir().map(|d| d.join("prova-longa.txt"));
        let mut options = OpenOptions::new();
        let options = options.create(true).append(true);
        if let Some(Ok(mut file)) = path.map(|p| options.open(p)) {
            let _ = writeln!(file, "{} {line}", unix());
        }
        if self.done > 0 && self.done < self.flights {
            session.command(UiCommand::StartDemo);
        }
        session.command(UiCommand::SetTimeScale(60.0));
        self.done += 1;
    }
}

/// The clock alone is no news, except for the countdown of a proposal.
fn differs(old: &UiModel, new: &UiModel) -> bool {
    let ticked = !new.proposals.is_empty() && old.now.floor() != new.now.floor();
    let same_clock = UiModel {
        now: old.now,
        ..new.clone()
    };
    ticked || same_clock != *old
}

const CRASHES: &str = "falhas.log";

/// One line in `falhas.log`.
fn record_crash(dir: &Path, what: &str) {
    const MAX: u64 = 100_000;
    let path = dir.join(CRASHES);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let version = env!("CARGO_PKG_VERSION");
        let _ = writeln!(file, "{} versão {version} {what}", unix());
    }
}

/// Only our file name and line, because the message of a panic may quote what the user said and a
/// full path tells the user's name.
fn record_crashes(dir: &Path) {
    let dir = dir.to_path_buf();
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(at) = info.location() {
            let name = Path::new(at.file()).file_name().unwrap_or_default();
            let thread = thread::current();
            let what = format!(
                "falhou em {}:{} ({})",
                name.to_string_lossy(),
                at.line(),
                thread.name().unwrap_or("?")
            );
            record_crash(&dir, &what);
        }
        default(info);
    }));
}

/// A file that exists while the window is open. Found at the next start and held by nobody, it
/// tells of an end that leaves no other trace: stack overflow, a kill or a power cut.
struct Running(PathBuf, Option<File>);

impl Running {
    fn start(dir: &Path) -> Option<Self> {
        std::fs::create_dir_all(dir).ok()?;
        for old in std::fs::read_dir(dir).ok()?.flatten() {
            let ours = old.path().extension().is_some_and(|e| e == "aberto");
            // Windows does not delete the one a living copy holds.
            if ours && std::fs::remove_file(old.path()).is_ok() {
                record_crash(dir, "a janela da vez anterior fechou sem terminar direito");
            }
        }
        let path = dir.join(format!("{}.aberto", std::process::id()));
        let mut options = OpenOptions::new();
        let file = options
            .create(true)
            .write(true)
            .truncate(true)
            .share_mode(0);
        let file = file.open(&path).ok()?;
        Some(Self(path, Some(file)))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.1 = None;
        let _ = std::fs::remove_file(&self.0);
    }
}

#[allow(unsafe_code)]
mod language {
    use atc_contracts::atc::Profile;
    use windows::Win32::Globalization::GetUserDefaultUILanguage;

    /// Phraseology of the first run: the Brazilian one when Windows speaks Portuguese.
    pub fn profile() -> Profile {
        const PORTUGUESE: u16 = 0x16;
        // SAFETY: takes nothing and returns a number.
        match unsafe { GetUserDefaultUILanguage() } & 0x3FF {
            PORTUGUESE => Profile::DeceaPt,
            _ => Profile::IcaoEn,
        }
    }
}

#[allow(unsafe_code)]
mod console {
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

    /// Text goes to the terminal that called the program; opened from Explorer there is none.
    pub fn attach() {
        // SAFETY: takes a constant and touches no memory of ours; failing means no terminal.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(line: &str) -> Result<Mode, String> {
        parse(
            &line
                .split_whitespace()
                .map(String::from)
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn command_line() {
        assert!(matches!(mode(""), Ok(Mode::Window { demo: false })));
        assert!(matches!(mode("--demo"), Ok(Mode::Window { demo: true })));
        let Ok(Mode::Headless(o)) = mode("--headless-demo --seed 3 --profile br") else {
            panic!("headless");
        };
        assert_eq!(
            (o.seed, o.profile, o.voice_loop),
            (3, Profile::DeceaPt, false)
        );
        assert!(matches!(mode("--msfs-report"), Ok(Mode::Report(REPORT_S))));
        assert!(matches!(mode("--msfs-report 5"), Ok(Mode::Report(5))));
        for bad in [
            "--seed 1",
            "--headless-demo --seed x",
            "--headless-demo --profile",
            "--demo --memory",
            "--what",
            "--msfs-report x",
            "--msfs-report 0",
            "--soak",
            "--soak 0",
        ] {
            assert!(mode(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_clock_alone_is_not_published() {
        let old = UiModel::default();
        let later = UiModel {
            now: 5.0,
            ..UiModel::default()
        };
        assert!(!differs(&old, &later));
        assert!(differs(
            &old,
            &UiModel {
                stopped: true,
                ..later
            }
        ));
    }
}
