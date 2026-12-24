//! This executable is the test and, when started with `--dir`, the fake voice process.
//! The last part of the `--dir` path says how the fake behaves.

use std::io::{BufRead, BufReader, stdin, stdout};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use atc_app::voice_client::VoiceClient;
use atc_contracts::atc::Lang;
use atc_contracts::ui::VoiceStatus;
use atc_contracts::voice::{VoiceReply, VoiceRequest, read_frame, write_frame};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--dir") => return fake(Path::new(&args[2])),
        Some("--app") => return app(&args[2]),
        _ => {}
    }
    let tests: [(&str, fn()); 8] = [
        ("answers", answers),
        ("large_audio_does_not_block", large_audio_does_not_block),
        ("idle_ends_the_process", idle_ends_the_process),
        ("one_crash_is_hidden", one_crash_is_hidden),
        ("second_crash_gives_up", second_crash_gives_up),
        ("stuck_process_is_replaced", stuck_process_is_replaced),
        ("missing_executable", missing_executable),
        ("dies_with_the_app", dies_with_the_app),
    ];
    for (name, test) in tests {
        test();
        println!("test {name} ... ok");
    }
    let _ = std::fs::remove_dir_all(folder("ok").parent().unwrap());
}

fn fake(dir: &Path) {
    let mode = dir.file_name().unwrap().to_str().unwrap();
    let (mut r, mut w) = (stdin().lock(), stdout().lock());
    if mode == "deaf" {
        // Ignores even the end of its input.
        std::thread::sleep(Duration::from_secs(60));
    }
    while let Some((request, binary)) = read_frame::<VoiceRequest>(&mut r).unwrap() {
        let work = !matches!(request, VoiceRequest::Load { .. });
        // `create_new` succeeds only for the first process of the test.
        let first = || std::fs::File::create_new(dir.join("seen")).is_ok();
        if work && (mode == "crash" || mode == "crash-once" && first()) {
            std::process::exit(3);
        }
        if work && mode == "hang-once" && first() {
            std::thread::sleep(Duration::from_secs(60));
        }
        let (reply, out) = match request {
            VoiceRequest::Load { stt, tts } => (VoiceReply::Ready { stt, tts }, vec![]),
            VoiceRequest::Transcribe { id, hints, .. } => {
                let text = format!("{} {}", binary.len() / 2, hints.join(" "));
                (VoiceReply::Transcript { id, text, ms: 1 }, vec![])
            }
            VoiceRequest::Speak { id, .. } => {
                let rate = 24_000;
                (
                    VoiceReply::Audio { id, rate, ms: 1 },
                    vec![1, 0, 0xff, 0xff],
                )
            }
            VoiceRequest::Quit => return,
        };
        write_frame(&mut w, &reply, &out).unwrap();
    }
}

/// Plays the app that is killed: starts a voice process and prints its id.
fn app(dir: &str) {
    let mut c = VoiceClient::new(std::env::current_exe().unwrap(), dir.into(), 90);
    c.warm_up(Lang::En);
    println!("{}", c.pid().unwrap());
    std::thread::sleep(Duration::from_secs(60));
}

fn folder(mode: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("voice-{}", std::process::id()))
        .join(mode)
}

fn dir(mode: &str) -> PathBuf {
    let dir = folder(mode);
    std::fs::create_dir_all(&dir).unwrap();
    let _ = std::fs::remove_file(dir.join("seen"));
    dir
}

fn client(mode: &str) -> VoiceClient {
    VoiceClient::new(std::env::current_exe().unwrap(), dir(mode), 90)
}

fn next(c: &mut VoiceClient) -> (VoiceReply, Vec<i16>) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        let mut replies = c.poll();
        if !replies.is_empty() {
            assert_eq!(replies.len(), 1, "{replies:?}");
            return replies.remove(0);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("no reply");
}

fn transcript(id: u64, text: &str) -> (VoiceReply, Vec<i16>) {
    let text = text.into();
    (VoiceReply::Transcript { id, text, ms: 1 }, vec![])
}

fn answers() {
    let mut c = client("ok");
    assert_eq!(c.status(), VoiceStatus::Idle);
    c.warm_up(Lang::Pt);
    assert_eq!(c.status(), VoiceStatus::Loading);
    assert!(matches!(
        next(&mut c).0,
        VoiceReply::Ready {
            stt: Some(Lang::Pt),
            tts: None
        }
    ));
    assert_eq!(c.status(), VoiceStatus::Ready);
    c.transcribe(1, Lang::En, vec!["Alpha".into()], &[0; 160]);
    assert_eq!(next(&mut c), transcript(1, "160 Alpha"));
    c.speak(2, Lang::En, 0, 1.0, "hello".into());
    let audio = VoiceReply::Audio {
        id: 2,
        rate: 24_000,
        ms: 1,
    };
    assert_eq!(next(&mut c), (audio, vec![1, -1]));
}

fn large_audio_does_not_block() {
    let mut c = client("ok");
    let start = Instant::now();
    c.transcribe(1, Lang::En, vec![], &vec![0; 16_000 * 60]);
    assert!(start.elapsed() < Duration::from_secs(2));
    assert_eq!(next(&mut c), transcript(1, "960000 "));
    c.transcribe(2, Lang::En, vec![], &vec![0; 17 * 1024 * 1024]);
    assert!(matches!(
        next(&mut c).0,
        VoiceReply::Error { id: Some(2), .. }
    ));
}

fn idle_ends_the_process() {
    let mut c = client("ok");
    c.tick(100.0);
    c.speak(1, Lang::En, 0, 1.0, "hello".into());
    next(&mut c);
    c.tick(189.0);
    assert!(c.pid().is_some());
    c.tick(190.0);
    assert_eq!((c.pid(), c.status()), (None, VoiceStatus::Idle));
    c.speak(2, Lang::En, 0, 1.0, "hello".into());
    assert!(matches!(next(&mut c).0, VoiceReply::Audio { id: 2, .. }));
}

fn one_crash_is_hidden() {
    let mut c = client("crash-once");
    c.transcribe(1, Lang::En, vec![], &[0; 16]);
    assert_eq!(next(&mut c), transcript(1, "16 "));
}

fn second_crash_gives_up() {
    let mut c = client("crash");
    c.transcribe(1, Lang::En, vec![], &[0; 16]);
    assert!(matches!(
        next(&mut c).0,
        VoiceReply::Error { id: Some(1), .. }
    ));
    assert!(matches!(c.status(), VoiceStatus::Unavailable(_)));
    c.speak(2, Lang::En, 0, 1.0, "hello".into());
    assert!(matches!(
        next(&mut c).0,
        VoiceReply::Error { id: Some(2), .. }
    ));
    assert_eq!(c.pid(), None);
    c.retry();
    assert_eq!(c.status(), VoiceStatus::Idle);
}

fn stuck_process_is_replaced() {
    let mut c = client("hang-once");
    c.transcribe(1, Lang::En, vec![], &[0; 16]);
    let seen = folder("hang-once").join("seen");
    let start = Instant::now();
    while !seen.exists() {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
    }
    c.tick(31.0);
    assert_eq!(next(&mut c), transcript(1, "16 "));
}

fn missing_executable() {
    let mut c = VoiceClient::new("no-such-voice.exe".into(), "x".into(), 90);
    c.transcribe(1, Lang::En, vec![], &[0; 16]);
    let (
        VoiceReply::Error {
            id: Some(1),
            message,
        },
        _,
    ) = next(&mut c)
    else {
        panic!("expected an error");
    };
    assert!(message.contains("não encontrado"), "{message}");
}

fn dies_with_the_app() {
    let mut app = Command::new(std::env::current_exe().unwrap())
        .arg("--app")
        .arg(dir("deaf"))
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(app.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let pid = line.trim();
    assert!(running(pid));
    app.kill().unwrap();
    app.wait().unwrap();
    let start = Instant::now();
    while running(pid) {
        assert!(start.elapsed() < Duration::from_secs(10), "still running");
    }
}

fn running(pid: &str) -> bool {
    let out = Command::new("tasklist")
        .args(["/NH", "/FO", "CSV", "/FI", &format!("PID eq {pid}")])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
}
