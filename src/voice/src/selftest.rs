//! `--selftest`: says one sentence per installed language, hears it back, prints times and memory.

use std::path::Path;
use std::time::Instant;

use atc_contracts::atc::Lang;

use crate::engine::{Engine, code};
use crate::ffi::memory_mb;

const PHRASES: [(Lang, &str); 2] = [
    (
        Lang::En,
        "climb and maintain eight thousand squawk four three two one",
    ),
    (
        Lang::Pt,
        "autorizado pouso pista dois sete direita papa tango romeo echo bravo",
    ),
];

pub fn run(dir: &Path) -> Result<(), String> {
    println!("memory, no model: {} MB", memory_mb());
    let mut tested = 0;
    for (lang, phrase) in PHRASES {
        let name = code(lang);
        if !dir.join(name).is_dir() {
            println!("[{name}] not installed");
            continue;
        }
        // A new engine each time: the numbers are those of a process with one language.
        let mut engine = Engine::new(dir);
        let start = Instant::now();
        engine.load_stt(lang)?;
        println!(
            "[{name}] recogniser: {:?}, {} MB",
            start.elapsed(),
            memory_mb()
        );
        let start = Instant::now();
        engine.load_tts(lang)?;
        println!(
            "[{name}] synthesiser: {:?}, {} MB",
            start.elapsed(),
            memory_mb()
        );

        let (pcm, rate, tts_ms) = engine.speak(lang, 0, 1.0, phrase)?;
        let seconds = pcm.len() as f32 / rate as f32;
        let (text, stt_ms) = engine.transcribe(lang, &[], rate, &pcm)?;
        println!("[{name}] said : {phrase}\n[{name}] heard: {text}");
        println!(
            "[{name}] {seconds:.1} s of audio, spoken in {tts_ms} ms, heard in {stt_ms} ms, {} MB",
            memory_mb()
        );
        let score = likeness(phrase, &text);
        if score < 0.5 {
            return Err(format!("[{name}] too little understood: {score:.2}"));
        }
        tested += 1;
    }
    if tested == 0 {
        return Err("no language installed; run atc-voice --fetch".into());
    }
    println!("ok");
    Ok(())
}

/// Share of the words of `said` present in `heard`.
fn likeness(said: &str, heard: &str) -> f32 {
    let words = |s: &str| -> Vec<String> {
        s.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect()
    };
    let (said, heard) = (words(said), words(heard));
    said.iter().filter(|w| heard.contains(w)).count() as f32 / said.len().max(1) as f32
}

/// Run with `ATC_VOICE_DIR=<voice folder> cargo test --release -p atc-voice -- --ignored`.
#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Engine {
        let dir = std::env::var_os("ATC_VOICE_DIR").expect("ATC_VOICE_DIR");
        Engine::new(Path::new(&dir))
    }

    #[test]
    fn likeness_counts_words() {
        assert_eq!(likeness("pista dois", "Pista."), 0.5);
        assert_eq!(likeness("pista", ""), 0.0);
    }

    #[test]
    #[ignore = "needs voice models"]
    fn both_languages_round_trip_with_hints() {
        let mut e = engine();
        for (lang, phrase) in PHRASES {
            let hints: Vec<String> = ["romeo", "echo", "bravo", "climb", "x-ray", "two", "日本"]
                .map(String::from)
                .into();
            for voice in [0, 9] {
                let (pcm, rate, _) = e.speak(lang, voice, 1.0, phrase).unwrap();
                let (text, _) = e.transcribe(lang, &hints, rate, &pcm).unwrap();
                println!("{voice} {text}");
                assert!(likeness(phrase, &text) >= 0.5, "{text}");
            }
        }
        assert!(e.speak(Lang::En, 10, 1.0, "tower").is_err());
    }

    #[test]
    #[ignore = "needs voice models"]
    fn speed_changes_the_duration() {
        let mut e = engine();
        let mut len = |speed| e.speak(Lang::En, 0, speed, PHRASES[0].1).unwrap().0.len();
        assert!(len(0.8) as f32 > len(1.3) as f32 * 1.3);
    }

    #[test]
    #[ignore = "needs voice models"]
    fn odd_text_does_not_kill_the_process() {
        let mut e = engine();
        for text in ["✈ 日本 ok", "…", "a\nb\t\"c\" \\", "118.1 / 27R", "\u{0}"] {
            println!(
                "{text:?}: {:?}",
                e.speak(Lang::Pt, 0, 1.0, text).map(|r| r.0.len())
            );
        }
        assert!(e.speak(Lang::Pt, 0, 1.0, "torre").is_ok());
    }

    /// The language only reaches the model through a JSON string, which it could silently ignore.
    #[test]
    #[ignore = "needs voice models"]
    fn the_synthesiser_obeys_the_language() {
        let mut e = engine();
        let phrases = [
            PHRASES[1].1,
            "curva à esquerda proa dois uno zero desça para três mil e quinhentos pés",
            "solicita autorização de plano de voo com informação charlie",
        ];
        let mut scores = [0.0, 0.0];
        for phrase in phrases {
            let mut audio = Vec::new();
            for (i, lang) in [Lang::Pt, Lang::En].into_iter().enumerate() {
                let (pcm, rate, _) = e.speak(lang, 0, 1.0, phrase).unwrap();
                let (text, _) = e.transcribe(Lang::Pt, &[], rate, &pcm).unwrap();
                scores[i] += likeness(phrase, &text) / phrases.len() as f32;
                println!("{lang:?} {:.2} s: {text}", pcm.len() as f32 / rate as f32);
                audio.push(pcm);
            }
            assert_ne!(audio[0].len(), audio[1].len());
        }
        println!("understood: pt {:.2}, en {:.2}", scores[0], scores[1]);
        assert!(scores[0] > scores[1] + 0.2);
    }
}
