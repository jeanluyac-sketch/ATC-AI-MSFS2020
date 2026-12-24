//! What goes into the recogniser and what is accepted from it.

use std::collections::{BTreeSet, HashSet};

use atc_contracts::atc::Lang;

const EN_NUMBERS: &[&str] = &[
    "zero",
    "oh",
    "one",
    "wun",
    "two",
    "three",
    "tree",
    "four",
    "fower",
    "five",
    "fife",
    "six",
    "seven",
    "eight",
    "ait",
    "nine",
    "niner",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
    "hundred",
    "thousand",
    "million",
];
const PT_NUMBERS: &[&str] = &[
    "zero",
    "um",
    "uma",
    "uno",
    "dois",
    "duas",
    "três",
    "tres",
    "quatro",
    "cinco",
    "seis",
    "meia",
    "sete",
    "oito",
    "nove",
    "dez",
    "onze",
    "doze",
    "treze",
    "catorze",
    "quatorze",
    "quinze",
    "dezesseis",
    "dezessete",
    "dezoito",
    "dezenove",
    "vinte",
    "trinta",
    "quarenta",
    "cinquenta",
    "sessenta",
    "setenta",
    "oitenta",
    "noventa",
    "cem",
    "cento",
    "duzentos",
    "trezentos",
    "quatrocentos",
    "quinhentos",
    "seiscentos",
    "setecentos",
    "oitocentos",
    "novecentos",
    "mil",
    "milhão",
];

const MAX_SECONDS: usize = 30;

/// Hotwords for one stream. Numbers are cut out of each hint, because with them the models fell
/// into loops (ADR-0021); so is any word with a letter the model has no token for.
pub fn hotwords(hints: &[String], lang: Lang, letters: &HashSet<char>) -> String {
    let numbers = match lang {
        Lang::En => EN_NUMBERS,
        Lang::Pt => PT_NUMBERS,
    };
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for hint in hints {
        let words: Vec<&str> = hint.split_whitespace().collect();
        for part in words.split(|w| {
            // Any part, so that "twenty-two" goes too.
            w.to_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .any(|p| numbers.contains(&p))
                || !w.chars().all(|c| c.is_alphabetic() || "-'".contains(c))
        }) {
            let phrase = part.join(" ");
            let mut chars = phrase.chars();
            let Some(first) = chars.next() else { continue };
            // Both spellings, as measured: the models write capitals.
            for s in [
                phrase.clone(),
                first.to_uppercase().collect::<String>() + chars.as_str(),
            ] {
                if s.chars().all(|c| c == ' ' || letters.contains(&c)) && seen.insert(s.clone()) {
                    out.push(s);
                }
            }
        }
    }
    out.join("/")
}

/// Letters the model can write on their own.
pub fn letters(tokens: &str) -> HashSet<char> {
    tokens
        .lines()
        .filter_map(|l| {
            let mut c = l.rsplit_once(' ')?.0.chars();
            c.next().filter(|_| c.next().is_none())
        })
        .collect()
}

/// `bpe.vocab`, which the model packages lack, made from `tokens.txt`.
pub fn bpe_vocab(tokens: &str) -> String {
    tokens
        .lines()
        .filter_map(|l| l.rsplit_once(' '))
        .filter(|(t, _)| !t.starts_with(['<', '#']))
        .map(|(t, id)| format!("{t}\t-{id}\n"))
        .collect()
}

/// Cuts leading silence and everything past 30 s, then adds 1 s of silence; `None` if nobody spoke.
pub fn prepare(pcm: &[f32], rate: usize) -> Option<Vec<f32>> {
    let window = rate / 50;
    let loud = |w: &[f32]| (w.iter().map(|s| s * s).sum::<f32>() / w.len() as f32).sqrt();
    let peak = pcm.chunks(window).map(loud).fold(0.0, f32::max);
    // shortcut: a fixed floor (-54 dBFS), calibrate when real microphones are measured.
    if peak < 0.002 {
        return None;
    }
    let first = pcm.chunks(window).position(|w| loud(w) >= peak * 0.05)?;
    let start = (first * window).saturating_sub(rate / 5);
    let mut out = pcm[start..pcm.len().min(start + MAX_SECONDS * rate)].to_vec();
    out.resize(out.len() + rate, 0.0);
    Some(out)
}

/// The same word 6 times in a row or more: the recogniser is stuck, nobody talks like that.
pub fn is_loop(text: &str) -> bool {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect();
    words.windows(6).any(|w| w.iter().all(|x| *x == w[0]))
}

pub fn to_f32(pcm: &[u8]) -> Vec<f32> {
    pcm.as_chunks()
        .0
        .iter()
        .map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0)
        .collect()
}

pub fn to_i16(pcm: &[f32]) -> Vec<u8> {
    // `as` saturates and turns NaN into 0.
    pcm.iter()
        .flat_map(|s| ((s * 32767.0) as i16).to_le_bytes())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hot(hints: &[&str], lang: Lang) -> String {
        let letters = ('a'..='z').chain('A'..='Z').chain("áãç".chars()).collect();
        let hints: Vec<String> = hints.iter().map(|s| s.to_string()).collect();
        hotwords(&hints, lang, &letters)
    }

    #[test]
    fn numbers_never_reach_the_hotwords() {
        assert_eq!(
            hot(&["Speedbird four five six", "runway 27 right"], Lang::En),
            "Speedbird/runway/Runway/right/Right"
        );
        assert_eq!(hot(&["Niner", "twenty-two", "B2", "118.1"], Lang::En), "");
        assert_eq!(
            hot(&["pista dois sete direita", "Meia", "mil pés"], Lang::Pt),
            "pista/Pista/direita/Direita"
        );
    }

    #[test]
    fn hotwords_drop_unknown_letters_separators_and_repeats() {
        assert_eq!(
            hot(&["x-ray", "a/b", "hold :9", "", "Ω"], Lang::En),
            "hold/Hold"
        );
        assert_eq!(hot(&["táxi", "táxi", "Táxi"], Lang::Pt), "táxi/Táxi");
    }

    #[test]
    fn vocabulary_comes_from_tokens() {
        let tokens = "<unk> 0\n▁t 1\na 2\né 3\n<blk> 4\n";
        assert_eq!(bpe_vocab(tokens), "▁t\t-1\na\t-2\né\t-3\n");
        assert_eq!(letters(tokens), HashSet::from(['a', 'é']));
    }

    #[test]
    fn loops_are_found() {
        assert!(is_loop("taxi via one one one, One one one."));
        assert!(!is_loop("one one one one one"));
        assert!(!is_loop("one one one two one one one"));
        assert!(!is_loop(""));
    }

    #[test]
    fn silence_is_cut_and_speech_kept() {
        assert_eq!(prepare(&[0.0; 16_000], 16_000), None);
        assert_eq!(prepare(&[], 16_000), None);
        let mut pcm = vec![0.0; 32_000];
        pcm.extend([0.5; 16_000]);
        let out = prepare(&pcm, 16_000).unwrap();
        // 0.2 s kept before the speech, 1 s added after it.
        assert_eq!(out.len(), 3_200 + 16_000 + 16_000);
        assert_eq!(out[3_199..=3_200], [0.0, 0.5]);
        let long = prepare(&vec![0.5; 40 * 16_000], 16_000).unwrap();
        assert_eq!(long.len(), 31 * 16_000);
    }

    #[test]
    fn pcm_conversion() {
        assert_eq!(to_f32(&[0, 0x80, 0, 0x40, 9]), [-1.0, 0.5]);
        assert_eq!(to_i16(&[2.0, -2.0, f32::NAN]), [0xff, 0x7f, 0, 0x80, 0, 0]);
    }
}
