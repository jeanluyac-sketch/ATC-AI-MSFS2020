//! Voice process (STT and TTS), driven by frames on stdin/stdout.

mod engine;
#[allow(unsafe_code)]
mod ffi;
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

fn run() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut dir = exe.with_file_name("voice");
    let mut args = std::env::args_os().skip(1);
    while let Some(a) = args.next() {
        match a.to_str() {
            Some("--dir") => dir = PathBuf::from(args.next().ok_or("--dir needs a folder")?),
            _ => return Err("usage: atc-voice [--dir FOLDER]".into()),
        }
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
