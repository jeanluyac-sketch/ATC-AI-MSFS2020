//! At most one recogniser and one synthesiser, loaded when first needed.

use std::collections::HashSet;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use atc_contracts::atc::Lang;
use atc_contracts::voice::{VoiceReply, VoiceRequest, read_frame, write_frame};

use crate::ffi::{Recognizer, Sherpa, Tts, threads};
use crate::speech;

/// Request in progress, for the panic report.
pub static CURRENT: Mutex<Option<u64>> = Mutex::new(None);

const TTS_STEPS: i32 = 5;

struct Stt {
    lang: Lang,
    model: Recognizer,
    letters: HashSet<char>,
}

pub struct Engine {
    dir: PathBuf,
    lib: Option<Sherpa>,
    stt: Option<Stt>,
    tts: Option<(Lang, Tts)>,
}

impl Engine {
    pub fn new(dir: &Path) -> Engine {
        Engine {
            // Absolute now: loading the library changes the current folder.
            dir: std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf()),
            lib: None,
            stt: None,
            tts: None,
        }
    }

    fn lib(&mut self) -> Result<Sherpa, String> {
        if let Some(lib) = &self.lib {
            return Ok(lib.clone());
        }
        let dir = &self.dir;
        if !dir.join("lib/sherpa-onnx-c-api.dll").is_file() {
            return Err("voice library not installed; run atc-voice --fetch".into());
        }
        // The library gets relative ASCII paths, so an accented user name in `dir` does no harm.
        std::env::set_current_dir(dir).map_err(|e| e.to_string())?;
        let lib = Sherpa::load(&dir.join("lib"))?;
        self.lib = Some(lib.clone());
        Ok(lib)
    }

    pub fn load_stt(&mut self, lang: Lang) -> Result<(), String> {
        self.stt(lang).map(|_| ())
    }

    fn stt(&mut self, lang: Lang) -> Result<&Stt, String> {
        if self.stt.as_ref().is_none_or(|s| s.lang != lang) {
            let lib = self.lib()?;
            let dir = code(lang);
            let tokens = std::fs::read_to_string(format!("{dir}/tokens.txt")).map_err(|_| {
                format!(
                    "speech recognition model '{dir}' not installed; run atc-voice --fetch {dir}"
                )
            })?;
            // Freed first: two never share the memory.
            self.stt = None;
            self.stt = Some(Stt {
                lang,
                model: lib.recognizer(dir, threads())?,
                letters: speech::letters(&tokens),
            });
        }
        self.stt.as_ref().ok_or("no recogniser".into())
    }

    /// One model speaks both languages; the language is chosen per phrase.
    pub fn load_tts(&mut self, lang: Lang) -> Result<(), String> {
        if let Some((current, _)) = &mut self.tts {
            *current = lang;
            return Ok(());
        }
        let lib = self.lib()?;
        if !Path::new("tts/voice.bin").is_file() {
            return Err("speech synthesis model not installed; run atc-voice --fetch".into());
        }
        self.tts = Some((lang, lib.tts("tts", threads())?));
        Ok(())
    }

    /// Text and milliseconds of recognition, model load not included.
    pub fn transcribe(
        &mut self,
        lang: Lang,
        hints: &[String],
        rate: u32,
        pcm: &[f32],
    ) -> Result<(String, u32), String> {
        let Some(pcm) = speech::prepare(pcm, rate as usize) else {
            return Ok((String::new(), 0));
        };
        let stt = self.stt(lang)?;
        let start = Instant::now();
        let hot = speech::hotwords(hints, lang, &stt.letters);
        let text = stt.model.transcribe(rate as i32, &pcm, &hot)?;
        let text = if speech::is_loop(&text) {
            eprintln!("transcript dropped: repetition loop");
            String::new()
        } else {
            text.trim().to_string()
        };
        Ok((text, ms(start)))
    }

    /// Samples, rate and milliseconds of synthesis.
    pub fn speak(
        &mut self,
        lang: Lang,
        voice: u32,
        speed: f32,
        text: &str,
    ) -> Result<(Vec<f32>, u32, u32), String> {
        if text.trim().is_empty() {
            return Err("nothing to say".into());
        }
        if !(0.5..=2.0).contains(&speed) {
            return Err(format!("speed {speed} out of 0.5 to 2"));
        }
        self.load_tts(lang)?;
        let (_, tts) = self.tts.as_ref().ok_or("no synthesiser")?;
        if voice >= tts.voices() {
            return Err(format!("voice {voice} does not exist"));
        }
        let extra = format!(r#"{{"lang":"{}"}}"#, code(lang));
        let start = Instant::now();
        let (pcm, rate) = tts.speak(text, voice as i32, speed, TTS_STEPS, &extra)?;
        Ok((pcm, rate, ms(start)))
    }

    fn answer(&mut self, req: VoiceRequest, pcm: &[u8]) -> Result<(VoiceReply, Vec<u8>), String> {
        Ok(match req {
            VoiceRequest::Load { stt, tts } => {
                if let Some(lang) = stt {
                    self.load_stt(lang)?;
                }
                if let Some(lang) = tts {
                    self.load_tts(lang)?;
                }
                let ready = VoiceReply::Ready {
                    stt: self.stt.as_ref().map(|s| s.lang),
                    tts: self.tts.as_ref().map(|(l, _)| *l),
                };
                (ready, vec![])
            }
            VoiceRequest::Transcribe { id, lang, hints } => {
                let (text, ms) = self.transcribe(lang, &hints, 16_000, &speech::to_f32(pcm))?;
                (VoiceReply::Transcript { id, text, ms }, vec![])
            }
            VoiceRequest::Speak {
                id,
                lang,
                voice,
                speed,
                text,
            } => {
                let (pcm, rate, ms) = self.speak(lang, voice, speed, &text)?;
                (VoiceReply::Audio { id, rate, ms }, speech::to_i16(&pcm))
            }
            VoiceRequest::Quit => return Err("quit is not a job".into()),
        })
    }
}

/// Answers frames until `Quit` or the end of the stream. An error here means the stream itself broke.
pub fn serve(r: &mut impl Read, w: &mut impl Write, engine: &mut Engine) -> io::Result<()> {
    loop {
        let (req, pcm) = match read_frame::<VoiceRequest>(r) {
            Ok(None) | Ok(Some((VoiceRequest::Quit, _))) => return Ok(()),
            Ok(Some(frame)) => frame,
            // The whole frame was consumed: only its JSON was bad, the next one is intact.
            Err(e) if e.get_ref().is_some_and(|e| e.is::<serde_json::Error>()) => {
                write_error(w, None, &format!("bad request: {e}"))?;
                continue;
            }
            Err(e) => {
                let _ = write_error(w, None, &format!("voice stream broken: {e}"));
                return Err(e);
            }
        };
        let id = match &req {
            VoiceRequest::Transcribe { id, .. } | VoiceRequest::Speak { id, .. } => Some(*id),
            _ => None,
        };
        set_current(id);
        match engine.answer(req, &pcm) {
            Ok((reply, audio)) => match write_frame(w, &reply, &audio) {
                Err(e) if e.kind() == io::ErrorKind::InvalidInput => {
                    write_error(w, id, &e.to_string())?;
                }
                other => other?,
            },
            Err(message) => write_error(w, id, &message)?,
        }
        set_current(None);
    }
}

fn set_current(id: Option<u64>) {
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = id;
}

pub fn write_error(w: &mut impl Write, id: Option<u64>, message: &str) -> io::Result<()> {
    eprintln!("{message}");
    let message = message.chars().take(500).collect();
    write_frame(w, &VoiceReply::Error { id, message }, &[])
}

/// Folder of the recogniser and code the synthesiser expects.
pub fn code(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "en",
        Lang::Pt => "pt",
    }
}

fn ms(start: Instant) -> u32 {
    start.elapsed().as_millis() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(input: &[u8]) -> (io::Result<()>, Vec<VoiceReply>) {
        let mut out = Vec::new();
        let mut engine = Engine::new(Path::new("no-such-folder"));
        let end = serve(&mut &input[..], &mut out, &mut engine);
        let mut r = &out[..];
        let replies = std::iter::from_fn(|| read_frame(&mut r).unwrap())
            .map(|(reply, _): (VoiceReply, _)| reply)
            .collect();
        (end, replies)
    }

    fn id_of_error(r: &VoiceReply) -> Option<u64> {
        match r {
            VoiceReply::Error { id, .. } => *id,
            other => panic!("not an error: {other:?}"),
        }
    }

    #[test]
    fn errors_do_not_stop_the_loop_and_quit_does() {
        let mut input = Vec::new();
        let speak = |id, text: &str, speed| VoiceRequest::Speak {
            id,
            lang: Lang::Pt,
            voice: 0,
            speed,
            text: text.into(),
        };
        let hear = |id| VoiceRequest::Transcribe {
            id,
            lang: Lang::En,
            hints: vec![],
        };
        write_frame(&mut input, &speak(1, "torre", 1.0), &[]).unwrap();
        write_frame(&mut input, &"garbage", &[1, 2, 3]).unwrap();
        write_frame(&mut input, &speak(2, " ", 1.0), &[]).unwrap();
        write_frame(&mut input, &speak(3, "torre", 9.0), &[]).unwrap();
        // Silence needs no model.
        write_frame(&mut input, &hear(4), &[0; 32_000]).unwrap();
        write_frame(&mut input, &hear(5), &[0x40; 32_000]).unwrap();
        write_frame(&mut input, &VoiceRequest::Quit, &[]).unwrap();
        write_frame(&mut input, &hear(6), &[]).unwrap();

        let (end, r) = run(&input);
        end.unwrap();
        assert_eq!(r.len(), 6);
        assert_eq!(id_of_error(&r[0]), Some(1));
        assert_eq!(id_of_error(&r[1]), None);
        assert_eq!(id_of_error(&r[2]), Some(2));
        assert_eq!(id_of_error(&r[3]), Some(3));
        let text = String::new();
        assert_eq!(r[4], VoiceReply::Transcript { id: 4, text, ms: 0 });
        assert_eq!(id_of_error(&r[5]), Some(5));
    }

    #[test]
    fn a_broken_stream_is_reported_and_ends() {
        let (end, r) = run(&[0xff; 8]);
        assert!(end.is_err());
        assert_eq!(id_of_error(&r[0]), None);
        assert!(run(&[]).0.is_ok());
    }
}
