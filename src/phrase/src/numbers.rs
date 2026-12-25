//! Numbers: engine value → speech and screen, and spoken number → digits.

use atc_contracts::atc::{Altimeter, Lang, Profile, Wind};
use atc_contracts::sim::Hz;

const DIGITS_EN: [&str; 10] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "niner",
];
const DIGITS_PT: [&str; 10] = [
    "zero", "um", "dois", "três", "quatro", "cinco", "meia", "sete", "oito", "nove",
];
const TEENS_PT: [&str; 10] = [
    "dez",
    "onze",
    "doze",
    "treze",
    "quatorze",
    "quinze",
    "dezesseis",
    "dezessete",
    "dezoito",
    "dezenove",
];
const TENS_PT: [&str; 10] = [
    "",
    "",
    "vinte",
    "trinta",
    "quarenta",
    "cinquenta",
    "sessenta",
    "setenta",
    "oitenta",
    "noventa",
];
const HUNDREDS_PT: [&str; 10] = [
    "",
    "cento",
    "duzentos",
    "trezentos",
    "quatrocentos",
    "quinhentos",
    "seiscentos",
    "setecentos",
    "oitocentos",
    "novecentos",
];

/// One value in its spoken and written forms.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Say {
    pub s: String,
    pub w: String,
}

impl Say {
    pub fn new(s: impl Into<String>, w: impl Into<String>) -> Self {
        Say {
            s: s.into(),
            w: w.into(),
        }
    }
    pub fn same(text: &str) -> Self {
        Say::new(text, text)
    }
}

/// Reads digits one by one; any other character is skipped.
pub fn digits(text: &str, lang: Lang) -> String {
    let table = match lang {
        Lang::En => &DIGITS_EN,
        Lang::Pt => &DIGITS_PT,
    };
    text.chars()
        .filter_map(|c| c.to_digit(10))
        .map(|d| table[d as usize])
        .collect::<Vec<_>>()
        .join(" ")
}

/// Thousands and hundreds: "two thousand five hundred", "dois mil e quinhentos".
pub fn quantity(n: u32, lang: Lang) -> String {
    let (th, rem) = (n / 1000, n % 1000);
    if th == 0 && rem < 100 {
        return digits(&rem.to_string(), lang);
    }
    let mut out = Vec::new();
    match lang {
        Lang::En => {
            if th > 0 {
                out.push(format!("{} thousand", digits(&th.to_string(), lang)));
            }
            if rem >= 100 {
                out.push(format!(
                    "{} hundred",
                    digits(&(rem / 100).to_string(), lang)
                ));
                if rem % 100 > 0 {
                    out.push(digits(&format!("{:02}", rem % 100), lang));
                }
            } else if rem > 0 {
                out.push(digits(&format!("{rem:03}"), lang));
            }
            out.join(" ")
        }
        Lang::Pt => {
            if th > 1 {
                out.push(format!("{} mil", digits(&th.to_string(), lang)));
            } else if th == 1 {
                out.push("mil".into());
            }
            if rem > 0 {
                if th > 0 && (rem <= 100 || rem % 100 == 0) {
                    out.push("e".into());
                }
                out.push(below_thousand_pt(rem));
            }
            out.join(" ")
        }
    }
}

fn below_thousand_pt(n: u32) -> String {
    if n == 100 {
        return "cem".into();
    }
    let mut parts = Vec::new();
    if n >= 100 {
        parts.push(HUNDREDS_PT[(n / 100) as usize]);
    }
    match n % 100 {
        0 => {}
        r @ 10..=19 => parts.push(TEENS_PT[(r - 10) as usize]),
        r => {
            if r >= 20 {
                parts.push(TENS_PT[(r / 10) as usize]);
            }
            if r % 10 > 0 {
                parts.push(DIGITS_PT[(r % 10) as usize]);
            }
        }
    }
    parts.join(" e ")
}

/// Feet, or a flight level above the transition altitude the user gave.
pub fn altitude(ft: i32, profile: Profile, transition_ft: Option<i32>) -> Say {
    let lang = profile.lang();
    let n = ft.unsigned_abs();
    if transition_ft.is_some_and(|t| ft > t) && ft % 100 == 0 {
        let level = format!("{:03}", n / 100);
        let word = match lang {
            Lang::En => "flight level",
            Lang::Pt => "nível de voo",
        };
        return Say::new(
            format!("{word} {}", digits(&level, lang)),
            format!("FL{level}"),
        );
    }
    let spoken = quantity(n, lang);
    match profile {
        Profile::FaaEn if n >= 1000 => Say::new(spoken, format!("{n} ft")),
        Profile::IcaoEn | Profile::FaaEn => Say::new(format!("{spoken} feet"), format!("{n} ft")),
        Profile::DeceaPt => Say::new(format!("{spoken} pés"), format!("{n} pés")),
    }
}

pub fn frequency(hz: Hz, profile: Profile) -> Say {
    let khz = hz / 1000;
    let mut frac = format!("{:03}", khz % 1000);
    while frac.len() > 1 && frac.ends_with('0') {
        frac.pop();
    }
    let int = (khz / 1000).to_string();
    let point = match profile {
        Profile::FaaEn => "point",
        Profile::IcaoEn | Profile::DeceaPt => "decimal",
    };
    let lang = profile.lang();
    Say::new(
        format!("{} {point} {}", digits(&int, lang), digits(&frac, lang)),
        format!("{int}.{frac}"),
    )
}

pub fn heading(mag: u16, lang: Lang) -> Say {
    let mag = if mag % 360 == 0 { 360 } else { mag % 360 };
    let w = format!("{mag:03}");
    Say::new(digits(&w, lang), w)
}

pub fn squawk(code: u16, lang: Lang) -> Say {
    let w = format!("{code:04}");
    Say::new(digits(&w, lang), w)
}

pub fn wind(wind: Wind, profile: Profile) -> Say {
    let lang = profile.lang();
    if wind.kt == 0 {
        return Say::same(match lang {
            Lang::En => "wind calm",
            Lang::Pt => "vento calmo",
        });
    }
    let dir = heading(wind.dir_mag, lang);
    let kt = wind.kt.to_string();
    let kt_s = digits(&kt, lang);
    let one = wind.kt == 1;
    let knots = match (lang, one) {
        (Lang::En, true) => "knot",
        (Lang::En, false) => "knots",
        (Lang::Pt, true) => "nó",
        (Lang::Pt, false) => "nós",
    };
    match profile {
        Profile::IcaoEn => Say::new(
            format!("wind {} degrees {kt_s} {knots}", dir.s),
            format!("wind {} degrees {kt} {knots}", dir.w),
        ),
        Profile::FaaEn => Say::new(
            format!("wind {} at {kt_s}", dir.s),
            format!("wind {} at {kt}", dir.w),
        ),
        Profile::DeceaPt => Say::new(
            format!("vento {} graus {kt_s} {knots}", dir.s),
            format!("vento {} graus {kt} {knots}", dir.w),
        ),
    }
}

pub fn altimeter(a: Altimeter, profile: Profile) -> Say {
    let lang = profile.lang();
    match profile {
        Profile::IcaoEn => {
            let w = a.hpa.to_string();
            Say::new(format!("QNH {}", digits(&w, lang)), format!("QNH {w}"))
        }
        Profile::FaaEn => {
            let w = a.inhg_x100.to_string();
            let written = format!("altimeter {}.{:02}", a.inhg_x100 / 100, a.inhg_x100 % 100);
            Say::new(format!("altimeter {}", digits(&w, lang)), written)
        }
        Profile::DeceaPt => {
            let w = a.hpa.to_string();
            Say::new(
                format!("ajuste {}", digits(&w, lang)),
                format!("ajuste {w}"),
            )
        }
    }
}

/// Splits "27L" into 27 and the designator; `None` when it is not a runway number.
pub fn runway_parts(id: &str) -> Option<(u8, Option<char>)> {
    let id = id.trim();
    let end = id.find(|c: char| !c.is_ascii_digit()).unwrap_or(id.len());
    let n: u8 = id[..end].parse().ok()?;
    let mut rest = id[end..].chars();
    let side = rest.next().map(|c| c.to_ascii_uppercase());
    let ok = (1..=36).contains(&n)
        && rest.next().is_none()
        && matches!(side, None | Some('L' | 'R' | 'C'));
    ok.then_some((n, side))
}

/// A piece of a spoken number.
#[derive(Clone, Debug, PartialEq)]
pub enum Elem {
    Lit {
        int: String,
        frac: Option<String>,
        grouped: bool,
    },
    Digit(u8),
    Teen(u8),
    Tens(u8),
    Hundred,
    Hundreds(u8),
    Thousand,
    And,
    Point,
    /// Sounds like a number word but is not one; spoils the whole number.
    Garbled,
}

/// `int` is not all digits when the number could not be understood.
#[derive(Clone, Debug, PartialEq)]
pub struct Number {
    pub int: String,
    pub frac: Option<String>,
    /// Said with "hundred"/"thousand" or a thousands separator.
    pub quantity: bool,
}

impl Number {
    pub fn garbled() -> Self {
        Number {
            int: "?".into(),
            frac: None,
            quantity: false,
        }
    }
    pub fn text(&self) -> String {
        match &self.frac {
            Some(f) => format!("{}.{f}", self.int),
            None => self.int.clone(),
        }
    }
    /// The whole number, when it has no decimals.
    pub fn whole(&self) -> Option<u32> {
        if self.frac.is_some() || !self.int.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        self.int.parse().ok()
    }
}

pub fn number_word(raw: &str, lang: Lang) -> Option<Elem> {
    use Elem::*;
    Some(match lang {
        Lang::En => match raw {
            "zero" | "oh" => Digit(0),
            "one" | "wun" => Digit(1),
            "two" => Digit(2),
            "three" | "tree" => Digit(3),
            "four" | "fower" => Digit(4),
            "five" | "fife" => Digit(5),
            "six" => Digit(6),
            "seven" => Digit(7),
            "eight" | "ait" => Digit(8),
            "nine" | "niner" => Digit(9),
            "ten" => Teen(10),
            "eleven" => Teen(11),
            "twelve" => Teen(12),
            "thirteen" => Teen(13),
            "fourteen" => Teen(14),
            "fifteen" => Teen(15),
            "sixteen" => Teen(16),
            "seventeen" => Teen(17),
            "eighteen" => Teen(18),
            "nineteen" => Teen(19),
            "twenty" => Tens(2),
            "thirty" => Tens(3),
            "forty" | "fourty" => Tens(4),
            "fifty" => Tens(5),
            "sixty" => Tens(6),
            "seventy" => Tens(7),
            "eighty" => Tens(8),
            "ninety" => Tens(9),
            "hundred" => Hundred,
            "thousand" => Thousand,
            _ => return None,
        },
        Lang::Pt => match raw {
            "zero" => Digit(0),
            "um" | "uma" | "uno" | "hum" => Digit(1),
            "dois" | "duas" => Digit(2),
            "tres" | "trez" => Digit(3),
            "quatro" => Digit(4),
            "cinco" => Digit(5),
            "seis" | "meia" => Digit(6),
            "sete" => Digit(7),
            "oito" => Digit(8),
            "nove" => Digit(9),
            "dez" => Teen(10),
            "onze" => Teen(11),
            "doze" => Teen(12),
            "treze" => Teen(13),
            "quatorze" | "catorze" => Teen(14),
            "quinze" => Teen(15),
            "dezesseis" => Teen(16),
            "dezessete" => Teen(17),
            "dezoito" => Teen(18),
            "dezenove" => Teen(19),
            "vinte" => Tens(2),
            "trinta" => Tens(3),
            "quarenta" => Tens(4),
            "cinquenta" => Tens(5),
            "sessenta" => Tens(6),
            "setenta" => Tens(7),
            "oitenta" => Tens(8),
            "noventa" => Tens(9),
            "cem" | "cento" => Hundreds(1),
            "duzentos" => Hundreds(2),
            "trezentos" => Hundreds(3),
            "quatrocentos" => Hundreds(4),
            "quinhentos" => Hundreds(5),
            "seiscentos" => Hundreds(6),
            "setecentos" => Hundreds(7),
            "oitocentos" => Hundreds(8),
            "novecentos" => Hundreds(9),
            "mil" => Thousand,
            _ => return None,
        },
    })
}

/// Longer number words, to notice a garbled one.
pub fn number_like(raw: &str, lang: Lang) -> bool {
    const EN: &str = "zero three four five seven eight nine niner eleven twelve thirteen fourteen fifteen sixteen \
        seventeen eighteen nineteen twenty thirty forty fifty sixty seventy eighty ninety hundred thousand";
    const PT: &str = "zero dois duas tres quatro cinco seis meia sete oito nove onze doze treze quatorze quinze \
        dezesseis dezessete dezoito dezenove vinte trinta quarenta cinquenta sessenta setenta oitenta noventa cento \
        duzentos trezentos quatrocentos quinhentos seiscentos setecentos oitocentos novecentos";
    let table = match lang {
        Lang::En => EN,
        Lang::Pt => PT,
    };
    (3..=24).contains(&raw.len())
        && table
            .split_whitespace()
            .any(|w| crate::words::distance(raw, w) <= 1)
}

/// Turns a run of pieces into one number; anything ambiguous comes back garbled.
pub fn evaluate(run: &[Elem]) -> Number {
    evaluate_opt(run).unwrap_or_else(Number::garbled)
}

fn evaluate_opt(run: &[Elem]) -> Option<Number> {
    let mut halves = run.split(|e| *e == Elem::Point);
    let head = halves.next()?;
    let tail = halves.next();
    if halves.next().is_some() {
        return None;
    }
    if let (Elem::Lit { frac: Some(f), .. }, None) = (head.last()?, tail) {
        let int = concat(&strip_frac(head))?;
        return Some(Number {
            int,
            frac: Some(f.clone()),
            quantity: false,
        });
    }
    // "118.7 5" continues the decimals.
    if let (Some(i), None) = (
        head.iter()
            .position(|e| matches!(e, Elem::Lit { frac: Some(_), .. })),
        tail,
    ) {
        let int = concat(&strip_frac(&head[..=i]))?;
        let Elem::Lit { frac: Some(f), .. } = &head[i] else {
            return None;
        };
        let more = concat(&head[i + 1..])?;
        return Some(Number {
            int,
            frac: Some(format!("{f}{more}")),
            quantity: false,
        });
    }
    // "cento e vinte e um nove": the recogniser dropped "decimal" of a frequency.
    if tail.is_none()
        && let Some(n) = spoken_frequency(head)
    {
        return Some(n);
    }
    let quantity = head.iter().any(|e| {
        matches!(
            e,
            Elem::Hundred | Elem::Hundreds(_) | Elem::Thousand | Elem::Lit { grouped: true, .. }
        )
    });
    let int = if head
        .iter()
        .any(|e| matches!(e, Elem::Hundred | Elem::Hundreds(_) | Elem::Thousand))
    {
        magnitude(head)?.to_string()
    } else {
        concat(head)?
    };
    let frac = match tail {
        Some(t) => Some(concat(t)?),
        None => None,
    };
    Some(Number {
        quantity: quantity && frac.is_none(),
        int,
        frac,
    })
}

fn spoken_frequency(run: &[Elem]) -> Option<Number> {
    let tail = match run {
        [Elem::Hundreds(1), tail @ ..] | [Elem::Digit(1), Elem::Hundred, tail @ ..] => tail,
        _ => return None,
    };
    let said = concat(tail)?;
    let (mhz, frac) = (said.get(..2)?, said.get(2..)?);
    let vhf = (18..=36).contains(&mhz.parse::<u32>().ok()?);
    (vhf && (1..=3).contains(&frac.len())).then(|| Number {
        int: format!("1{mhz}"),
        frac: Some(frac.into()),
        quantity: false,
    })
}

fn strip_frac(run: &[Elem]) -> Vec<Elem> {
    let mut run = run.to_vec();
    if let Some(Elem::Lit { frac, .. }) = run.last_mut() {
        *frac = None;
    }
    run
}

fn concat(run: &[Elem]) -> Option<String> {
    let mut out = String::new();
    for (i, e) in run.iter().enumerate() {
        match e {
            Elem::Lit {
                int, frac: None, ..
            } => out.push_str(int),
            Elem::Digit(d) => out.push_str(&d.to_string()),
            Elem::Teen(n) => out.push_str(&n.to_string()),
            Elem::Tens(t) => {
                out.push_str(&t.to_string());
                let next = run[i + 1..].iter().find(|e| **e != Elem::And);
                if !matches!(next, Some(Elem::Digit(1..=9))) {
                    out.push('0');
                }
            }
            Elem::And => {}
            _ => return None,
        }
    }
    (!out.is_empty()).then_some(out)
}

fn magnitude(run: &[Elem]) -> Option<u32> {
    let mut parts = run.split(|e| *e == Elem::Thousand);
    let first = parts.next()?;
    let Some(rest) = parts.next() else {
        return group(first);
    };
    if parts.next().is_some() {
        return None;
    }
    let thousands = if first.is_empty() { 1 } else { group(first)? };
    if rest.is_empty() {
        return thousands.checked_mul(1000);
    }
    let has_hundred = rest
        .iter()
        .any(|e| matches!(e, Elem::Hundred | Elem::Hundreds(_)));
    // "four thousand five" may mean 4,005 or 4,500: only an explicit form is a number.
    let explicit = has_hundred
        || rest[0] == Elem::And
        || matches!(rest[0], Elem::Teen(_) | Elem::Tens(_))
        || concat(rest)?.len() == 3;
    if !explicit {
        return None;
    }
    let rest = group(rest).filter(|r| *r < 1000)?;
    thousands.checked_mul(1000)?.checked_add(rest)
}

fn group(run: &[Elem]) -> Option<u32> {
    let Some(i) = run
        .iter()
        .position(|e| matches!(e, Elem::Hundred | Elem::Hundreds(_)))
    else {
        return concat(run)?.parse().ok();
    };
    let hundreds = match (&run[i], &run[..i]) {
        (Elem::Hundreds(h), [] | [Elem::And]) => u32::from(*h),
        (Elem::Hundred, before) => concat(before)?.parse().ok()?,
        _ => return None,
    };
    let after = &run[i + 1..];
    let rest: u32 = if after.iter().all(|e| *e == Elem::And) {
        0
    } else {
        concat(after).filter(|s| s.len() <= 2)?.parse().ok()?
    };
    hundreds.checked_mul(100)?.checked_add(rest)
}
