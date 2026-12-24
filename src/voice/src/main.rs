//! Voice process (STT and TTS), driven by frames on stdin/stdout.

mod engine;
mod fetch;
#[allow(unsafe_code)]
mod ffi;
mod selftest;
mod speech;

use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

enum Mode {
    Selftest,
    Fetch(String),
}

fn run() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut dir = exe.with_file_name("voice");
    let mut mode = None;
    let mut args = std::env::args_os().skip(1).peekable();
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--dir") => dir = PathBuf::from(args.next().ok_or("--dir needs a folder")?),
            Some("--selftest") => mode = Some(Mode::Selftest),
            Some("--fetch") => {
                let what = args.next_if(|a| !a.to_string_lossy().starts_with("--"));
                let what = what.map_or("all".into(), |w| w.to_string_lossy().into_owned());
                mode = Some(Mode::Fetch(what));
            }
            _ => {
                return Err(
                    "usage: atc-voice [--dir FOLDER] [--selftest | --fetch [en|pt|all]]".into(),
                );
            }
        }
    }
    // Loading the library changes the current folder.
    let dir = std::path::absolute(dir).map_err(|e| e.to_string())?;
    match mode {
        Some(Mode::Selftest) => return selftest::run(&dir),
        Some(Mode::Fetch(what)) => return fetch::run(&dir, &what),
        None => {}
    }
    report_panics();
    engine::serve(
        &mut io::stdin().lock(),
        &mut io::stdout(),
        &mut engine::Engine::new(&dir),
    )
    .map_err(|e| e.to_string())
}

/// The release profile aborts on panic, so the hook is the only place left to answer the request.
fn report_panics() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default(info);
        let id = engine::CURRENT.try_lock().map(|g| *g).unwrap_or_default();
        let _ = engine::write_error(&mut io::stdout(), id, &format!("voice process bug: {info}"));
    }));
}
