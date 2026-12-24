//! The real executable, spoken to as the application does.

use std::io::Write;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use atc_contracts::atc::Lang;
use atc_contracts::voice::{VoiceReply, VoiceRequest, read_frame, write_frame};

struct Voice {
    child: Child,
    to: ChildStdin,
    from: ChildStdout,
}

impl Voice {
    fn start(dir: &std::ffi::OsStr) -> Voice {
        let mut child = Command::new(env!("CARGO_BIN_EXE_atc-voice"))
            .arg("--dir")
            .arg(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (to, from) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        Voice { child, to, from }
    }

    fn ask(&mut self, req: &VoiceRequest, pcm: &[u8]) -> (VoiceReply, Vec<u8>) {
        write_frame(&mut self.to, req, pcm).unwrap();
        read_frame(&mut self.from).unwrap().unwrap()
    }

    fn quit(mut self) {
        write_frame(&mut self.to, &VoiceRequest::Quit, &[]).unwrap();
        assert!(self.child.wait().unwrap().success());
        let rest = read_frame::<VoiceReply>(&mut self.from).unwrap();
        assert!(rest.is_none(), "{rest:?}");
    }
}

fn speak(id: u64, lang: Lang, text: &str) -> VoiceRequest {
    VoiceRequest::Speak {
        id,
        lang,
        voice: 1,
        speed: 1.1,
        text: text.into(),
    }
}

#[test]
fn without_models_it_answers_and_quits() {
    let mut v = Voice::start("no-such-folder".as_ref());
    for id in [1, 2] {
        let (reply, _) = v.ask(&speak(id, Lang::En, "tower"), &[]);
        let VoiceReply::Error { id: got, message } = reply else {
            panic!("{reply:?}")
        };
        assert_eq!(got, Some(id));
        assert!(message.contains("--fetch"), "{message}");
    }
    v.quit();
}

#[test]
fn end_of_input_ends_the_process() {
    let mut v = Voice::start("no-such-folder".as_ref());
    v.to.flush().unwrap();
    drop(v.to);
    assert!(v.child.wait().unwrap().success());
}

#[test]
#[ignore = "needs voice models"]
fn speaks_hears_and_changes_language() {
    let dir = std::env::var_os("ATC_VOICE_DIR").expect("ATC_VOICE_DIR");
    let mut v = Voice::start(&dir);
    for (id, lang, text, word) in [
        (1, Lang::En, "tower ready for departure", "departure"),
        (2, Lang::Pt, "torre pronto para decolagem", "decolagem"),
        (3, Lang::En, "contact departure good day", "contact"),
    ] {
        let load = VoiceRequest::Load {
            stt: Some(lang),
            tts: Some(lang),
        };
        let ready = VoiceReply::Ready {
            stt: Some(lang),
            tts: Some(lang),
        };
        assert_eq!(v.ask(&load, &[]).0, ready);

        let (reply, audio) = v.ask(&speak(id, lang, text), &[]);
        let VoiceReply::Audio { id: got, rate, ms } = reply else {
            panic!("{reply:?}")
        };
        assert_eq!(got, id);
        // Nearest sample is enough to bring the test sentence to 16 kHz.
        let samples = audio.as_chunks::<2>().0;
        let n = samples.len() * 16_000 / rate as usize;
        let pcm: Vec<u8> = (0..n)
            .flat_map(|i| samples[i * rate as usize / 16_000])
            .collect();
        let hear = VoiceRequest::Transcribe {
            id,
            lang,
            hints: vec![word.into(), "runway two seven".into()],
        };
        let (reply, _) = v.ask(&hear, &pcm);
        println!("spoken in {ms} ms; {reply:?}");
        let VoiceReply::Transcript { text, .. } = reply else {
            panic!("{reply:?}")
        };
        assert!(text.to_lowercase().contains(word), "{text}");
    }
    v.quit();
}
