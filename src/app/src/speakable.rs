//! Written phraseology to words a synthesiser reads well: the engine gives the PM only written text.

use atc_contracts::atc::{Callsign, Lang, Profile};
use atc_phrase::{ParseCtx, hints};

/// "ZZ-DMO, runway 27L, climb to 5000 ft" to "Zulu Zulu Delta Mike Oscar, runway two seven left, ...".
pub fn speakable(text: &str, profile: Profile, callsign: Option<&Callsign>) -> String {
    let lang = profile.lang();
    let spoken = callsign.filter(|c| !c.written.is_empty()).and_then(|c| {
        let ctx = ParseCtx {
            callsign: Some(c.clone()),
            ..ParseCtx::default()
        };
        Some((c.written.as_str(), hints(&ctx, lang).into_iter().next()?))
    });
    let text = match &spoken {
        Some((written, spoken)) => text.replace(written, spoken),
        None => text.to_string(),
    };
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut out: Vec<String> = Vec::with_capacity(words.len());
    for (i, w) in words.iter().enumerate() {
        let core = w.trim_end_matches([',', '.', ';', ':', '?', '!']);
        let unit = words
            .get(i + 1)
            .map_or("", |n| n.trim_end_matches([',', '.']));
        let said = word(core, matches!(unit, "ft" | "pés"), profile);
        out.push(said + &w[core.len()..]);
    }
    out.join(" ")
}

/// The words of `speakable` said again after "say again": a pause before each number and between
/// pairs of digits, because the recognisers lose a digit said twice in a row.
pub fn with_pauses(spoken: &str) -> String {
    let words: Vec<&str> = spoken.split_whitespace().collect();
    let digit = |w: &&&str| DIGITS.contains(&w.trim_end_matches([',', '.']));
    let mut out: Vec<String> = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        // A comma inside ends the number.
        let mut n = words[i..].iter().take_while(digit).count();
        if let Some(end) = words[i..i + n].iter().position(|w| w.ends_with([',', '.'])) {
            n = end + 1;
        }
        if n == 0 {
            out.push(words[i].into());
            i += 1;
            continue;
        }
        let named = i > 0 && VALUES.contains(&words[i - 1].to_lowercase().as_str());
        if named && let Some(name) = out.last_mut() {
            name.push(',');
        }
        let same = |k: usize| words[i + k] == words[i + k + 1].trim_end_matches([',', '.']);
        for k in 0..n {
            let pause = k + 1 < n && if named && n == 4 { k == 1 } else { same(k) };
            out.push(format!("{}{}", words[i + k], if pause { "," } else { "" }));
        }
        i += n;
    }
    out.join(" ")
}

/// Words that a number follows directly.
const VALUES: [&str; 12] = [
    "runway",
    "heading",
    "squawk",
    "squawking",
    "qnh",
    "altimeter",
    "pista",
    "proa",
    "acione",
    "acionando",
    "ajuste",
    "transponder",
];

const DIGITS: [&str; 23] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "niner", "um",
    "uno", "dois", "três", "quatro", "cinco", "seis", "meia", "sete", "oito", "nove", "tree",
];

fn word(w: &str, altitude: bool, profile: Profile) -> String {
    let lang = profile.lang();
    let pt = lang == Lang::Pt;
    let digits = w.chars().filter(char::is_ascii_digit).count();
    if digits == 0 {
        return match w {
            "ft" => if pt { "pés" } else { "feet" }.into(),
            _ if w.len() == 1 && w.chars().all(|c| c.is_ascii_uppercase()) && w != "I" => {
                spell(w, lang)
            }
            _ => w.into(),
        };
    }
    if digits == w.len() && altitude {
        return thousands(w, lang);
    }
    if let Some((whole, part)) = w.split_once('.')
        && digits == w.len() - 1
    {
        let part = match part.trim_end_matches('0') {
            "" => "0",
            p => p,
        };
        let point = if profile == Profile::FaaEn {
            "point"
        } else {
            "decimal"
        };
        return format!("{} {point} {}", spell(whole, lang), spell(part, lang));
    }
    if digits == w.len() {
        return spell(w, lang);
    }
    let side = |l, en: &'static str, br: &'static str| (l, if pt { br } else { en });
    let sides = [
        side('L', "left", "esquerda"),
        side('R', "right", "direita"),
        side('C', "center", "central"),
    ];
    if digits == w.len() - 1
        && digits <= 2
        && let Some((_, name)) = sides.iter().find(|s| w.ends_with(s.0))
    {
        return format!("{} {name}", spell(&w[..w.len() - 1], lang));
    }
    if !w.is_ascii() {
        return w.into();
    }
    // "AUR1A": the letters before the number are read as a word.
    let at = w.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
    format!("{} {}", &w[..at], spell(&w[at..], lang))
        .trim()
        .into()
}

/// Digit by digit, letters by the phonetic alphabet.
fn spell(w: &str, lang: Lang) -> String {
    let ctx = ParseCtx {
        vias: vec![w.into()],
        ..ParseCtx::default()
    };
    hints(&ctx, lang).into_iter().next().unwrap_or_default()
}

/// Altitudes: "one zero thousand five hundred"; anything not in hundreds goes digit by digit.
fn thousands(w: &str, lang: Lang) -> String {
    const PT: [&str; 10] = [
        "",
        "cem",
        "duzentos",
        "trezentos",
        "quatrocentos",
        "quinhentos",
        "seiscentos",
        "setecentos",
        "oitocentos",
        "novecentos",
    ];
    let Some(n) = w.parse::<u32>().ok().filter(|n| n % 100 == 0 && *n > 0) else {
        return spell(w, lang);
    };
    let (k, h) = (n / 1000, n % 1000 / 100);
    let mut out = vec![];
    if k > 0 && (lang == Lang::En || k > 1) {
        out.push(spell(&k.to_string(), lang));
    }
    if k > 0 {
        out.push(if lang == Lang::En { "thousand" } else { "mil" }.into());
    }
    match lang {
        Lang::En if h > 0 => out.push(format!("{} hundred", spell(&h.to_string(), lang))),
        Lang::Pt if h > 0 => {
            if k > 0 && (h == 1 || h == 2 || h == 5) {
                out.push("e".into());
            }
            out.push(PT[h as usize].into());
        }
        _ => {}
    }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use atc_phrase::parse;

    #[test]
    fn numbers_and_letters_become_words_and_keep_their_meaning() {
        let cs = Callsign {
            written: "ZZ-DMO".into(),
            airline: None,
        };
        let en = "Runway 27L, taxi via B, E, A, hold short of runway 27L, ZZ-DMO";
        let said = speakable(en, Profile::IcaoEn, Some(&cs));
        assert!(said.contains("two seven left"), "{said}");
        assert!(!said.contains(|c: char| c.is_ascii_digit()), "{said}");

        let ctx = ParseCtx {
            callsign: Some(cs.clone()),
            stations: vec!["Aurora Departure".into()],
            runways: vec!["27".into(), "27L".into()],
            vias: vec!["A".into(), "B".into(), "E".into()],
            names: vec!["Boreal".into(), "AUR1A".into()],
        };
        let texts = [
            (Profile::IcaoEn, en),
            (Profile::IcaoEn, "Climb to 5000 ft, ZZ-DMO"),
            (
                Profile::IcaoEn,
                "Aurora Departure, ZZ-DMO, passing 1800 ft, climbing 15500 ft",
            ),
            (Profile::FaaEn, "Aurora Departure 119.1, ZZ-DMO"),
            (
                Profile::DeceaPt,
                "Suba para 5500 pés, acione 5767, frequência 119.100, ZZ-DMO",
            ),
            (Profile::DeceaPt, "Desça para 3200 pés, ajuste 1009, ZZ-DMO"),
            (Profile::DeceaPt, "Pista 15, ajuste 1011, proa 220, ZZ-DMO"),
            (Profile::IcaoEn, "Runway 33L, QNH 1011, squawk 5533, ZZ-DMO"),
            (Profile::IcaoEn, "Cleared to land runway 33, ZZ-DMO"),
            (Profile::IcaoEn, "Turn right heading 055, ZZ-DMO"),
            (Profile::DeceaPt, "Curva à direita, proa 055, ZZ-DMO"),
        ];
        for (profile, text) in texts {
            let said = speakable(text, profile, Some(&cs));
            let of = |t: &str| parse(t, profile.lang(), &ctx);
            assert_eq!(of(&said).items, of(text).items, "{said}");
            assert_eq!(of(&said).callsign, of(text).callsign, "{said}");
            let slow = with_pauses(&said);
            assert_eq!(of(&slow).items, of(text).items, "{slow}");
            assert_eq!(of(&slow).callsign, of(text).callsign, "{slow}");
        }
    }

    #[test]
    fn said_again_the_numbers_come_in_groups() {
        for (once, again) in [
            ("Pista um cinco", "Pista, um cinco"),
            ("QNH one zero one one", "QNH, one zero, one one"),
            (
                "heading zero five five, Zulu",
                "heading, zero five, five, Zulu",
            ),
            ("runway three three, Zulu", "runway, three, three, Zulu"),
            (
                "Aurora Tower one one niner decimal one",
                "Aurora Tower one, one niner decimal one",
            ),
            (
                "climb to one zero thousand feet",
                "climb to one zero thousand feet",
            ),
        ] {
            assert_eq!(with_pauses(once), again);
        }
    }
}
