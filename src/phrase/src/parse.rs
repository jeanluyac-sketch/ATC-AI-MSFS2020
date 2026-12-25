//! Restricted grammar: recogniser text → intent and values (doc 05 §8, doc 08 §3.12).

use atc_contracts::atc::{Callsign, Item, Lang};

use crate::motion::{Motion, motions};
use crate::scan::Scan;
use crate::tokens::{Kind, Lexed, Token, lex};

/// What is known this turn. Everything is optional; it only improves recognition.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParseCtx {
    pub callsign: Option<Callsign>,
    pub stations: Vec<String>,
    /// Runway identifiers as the airport data writes them.
    pub runways: Vec<String>,
    pub vias: Vec<String>,
    /// Airports, fixes and procedures that may be said.
    pub names: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Intent {
    RequestIfrClearance,
    RequestVfrDeparture,
    RequestPushback,
    RequestTaxi,
    RequestProgressiveTaxi,
    RequestTakeoff,
    RequestLineUp,
    RequestRunwayCrossing,
    RequestClimb,
    RequestDescent,
    RequestDirect,
    RequestVectors,
    RequestApproach,
    RequestLanding,
    RequestTouchAndGo,
    RequestFrequencyChange,
    RequestWeather,
    RequestParking,
    InitialCall,
    PositionReport,
    ReportAltitude,
    ReportReady,
    ReportEstablished,
    ReportRunwayVacated,
    ReportGoAround,
    ReportInformationReceived,
    Readback,
    Acknowledge,
    Unable,
    Affirm,
    Negative,
    SayAgain,
    Correction,
    Standby,
    RadioCheck,
    Mayday,
    PanPan,
    MinimumFuel,
    CancelEmergency,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallsignMatch {
    Full,
    Suffix,
    None,
    Other(String),
}

/// In `items`, an `Altimeter` carries only the unit that was said; the other field is 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    pub intent: Intent,
    pub callsign: CallsignMatch,
    pub items: Vec<Item>,
    pub info_letter: Option<char>,
    pub negated: bool,
    pub confidence: f32,
    pub normalized: String,
    /// Something said is a question, a request or unexplained: never a complete readback.
    pub(crate) doubt: bool,
    pub(crate) motions: Vec<Motion>,
}

pub fn parse(text: &str, lang: Lang, ctx: &ParseCtx) -> Parsed {
    if too_long(text) {
        return Parsed {
            intent: Intent::Unknown,
            callsign: CallsignMatch::None,
            items: Vec::new(),
            info_letter: None,
            negated: false,
            confidence: 0.0,
            normalized: String::new(),
            doubt: true,
            motions: Vec::new(),
        };
    }
    let lexed = lex(text, lang, ctx, true);
    let scan = &lexed.scan;
    let tokens = &lexed.tokens;
    let asking = is_question(text, tokens, lang);
    let intent = intent(&lexed, asking);
    let total = tokens.iter().filter(|t| t.kind != Kind::Gap).count();
    let known = tokens
        .iter()
        .filter(|t| match &t.kind {
            Kind::Gap | Kind::Unknown | Kind::Piece(_) => false,
            Kind::Num(n) => !n.int.contains('?'),
            Kind::Letter(_) | Kind::Word(_) => true,
        })
        .count();
    let share = if total == 0 {
        1.0
    } else {
        known as f32 / total as f32
    };
    Parsed {
        intent,
        negated: tokens.iter().any(|t| t.is("negative") || t.is("unable")),
        confidence: if intent == Intent::Unknown {
            share * 0.3
        } else {
            0.4 + share * 0.6
        },
        normalized: normalized(tokens),
        doubt: asking
            || scan.doubts > 0
            || matches!(lexed.callsign, CallsignMatch::Other(_))
            || ["request", "ready", "cancel"]
                .iter()
                .any(|c| tokens.iter().any(|t| t.is(c))),
        motions: motions(tokens, &scan.named, lang),
        info_letter: scan.info,
        items: lexed.scan.items,
        callsign: lexed.callsign,
    }
}

/// No radio call is this long; the limit keeps every step cheap.
pub(crate) fn too_long(text: &str) -> bool {
    text.chars().nth(2000).is_some() || text.split_whitespace().nth(300).is_some()
}

/// "are we cleared", "was that 4271", "é a pista 27", or a question mark.
pub(crate) fn is_question(text: &str, t: &[Token], lang: Lang) -> bool {
    if text.contains('?') {
        return true;
    }
    let raw = |i: usize| t.get(i).map_or("", |t| t.raw.as_str());
    let head = |i: usize| i == 0 || t[i - 1].kind == Kind::Gap || t[i].brk;
    match lang {
        Lang::En => (0..t.len()).any(|i| {
            let subject = matches!(
                raw(i + 1),
                "we" | "i" | "you" | "that" | "it" | "this" | "the" | "they"
            );
            match raw(i) {
                "what" | "which" | "whether" | "verify" | "verifying" => true,
                "is" | "are" | "was" | "were" | "am" | "do" | "does" | "did" | "can" | "could"
                | "may" | "should" => subject || head(i),
                "will" | "would" | "have" | "has" => subject && head(i),
                _ => false,
            }
        }),
        Lang::Pt => {
            let asked = (0..t.len()).any(|i| {
                matches!(
                    raw(i),
                    "qual"
                        | "quais"
                        | "era"
                        | "seria"
                        | "sera"
                        | "disse"
                        | "falou"
                        | "posso"
                        | "podemos"
                        | "poderia"
                        | "pode"
                        | "verifique"
                ) || head(i)
                    && raw(i) == "e"
                    && !matches!(t[i].kind, Kind::Letter(_))
                    && matches!(raw(i + 1), "a" | "o")
            });
            // The hesitation "é" is written alone or with a comma; "é a pista 27" asks.
            let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
            asked
                || words
                    .windows(2)
                    .any(|w| w[0] == "é" && matches!(w[1].as_str(), "a" | "o"))
        }
    }
}

fn normalized(tokens: &[Token]) -> String {
    let mut words: Vec<String> = Vec::new();
    for t in tokens {
        match &t.kind {
            Kind::Num(n) => words.push(n.text()),
            Kind::Letter(c) => words.push(c.to_ascii_uppercase().to_string()),
            Kind::Gap => {
                if words.last().is_none_or(|w| w != "…") {
                    words.push("…".into());
                }
            }
            _ => words.push(t.raw.clone()),
        }
    }
    words.join(" ").trim_matches(['…', ' ']).to_string()
}

fn intent(lexed: &Lexed, asking: bool) -> Intent {
    use Intent::*;
    let scan: &Scan = &lexed.scan;
    let t = &lexed.tokens;
    let has = |c: &str| t.iter().any(|t| t.is(c));
    if has("cancel") && (has("mayday") || has("emergency") || has("panpan")) {
        return CancelEmergency;
    }
    if has("mayday") {
        return Mayday;
    }
    if has("panpan") {
        return PanPan;
    }
    if has("emergency") {
        return Mayday;
    }
    if has("minimum") && has("fuel") {
        return MinimumFuel;
    }
    if has("sayagain") || has("confirm") {
        return SayAgain;
    }
    if has("radio") && has("check") || has("howread") {
        return RadioCheck;
    }
    if has("unable") {
        return Unable;
    }
    if asking && !has("request") && (has("wind") || has("weather")) {
        return RequestWeather;
    }
    if has("ready") && !["push", "taxi", "clearance", "ifr"].iter().any(|c| has(c)) {
        return ReportReady;
    }
    if has("request") || has("ready") {
        const ASKED: [(&str, Intent); 21] = [
            ("push", RequestPushback),
            ("progressive", RequestProgressiveTaxi),
            ("parking", RequestParking),
            ("taxi", RequestTaxi),
            ("lineup", RequestLineUp),
            ("cross", RequestRunwayCrossing),
            ("takeoff", RequestTakeoff),
            ("touch", RequestTouchAndGo),
            ("descend", RequestDescent),
            ("climb", RequestClimb),
            ("vectors", RequestVectors),
            ("direct", RequestDirect),
            ("approach", RequestApproach),
            ("land", RequestLanding),
            ("vfr", RequestVfrDeparture),
            ("ifr", RequestIfrClearance),
            ("clearance", RequestIfrClearance),
            ("freq", RequestFrequencyChange),
            ("weather", RequestWeather),
            ("wind", RequestWeather),
            ("info", RequestWeather),
        ];
        if let Some((_, i)) = ASKED.iter().find(|(c, _)| has(c)) {
            return *i;
        }
        return Unknown;
    }
    // "clear of runway 27", "clear of the active", "runway 27 clear"; "clear to" is a clearance.
    let clear = t.iter().enumerate().any(|(i, tok)| {
        let next = t.get(i + 1);
        tok.is("clear")
            && (next.is_some_and(|n| n.raw == "of")
                || has("runway") && next.is_none_or(|n| n.brk || n.kind == Kind::Gap))
    });
    if (has("vacated") || clear) && !has("cleared") {
        return ReportRunwayVacated;
    }
    if has("goingaround") {
        return ReportGoAround;
    }
    if !has("cleared") && (has("established") || has("final")) {
        return ReportEstablished;
    }
    // "Boreal Approach, N123AB, maintaining five thousand"
    let level_call = lexed.after_station
        && t.iter()
            .any(|t| matches!(t.raw.as_str(), "maintaining" | "mantendo"))
        && matches!(scan.items[..], [Item::Altitude(_)]);
    if has("withyou") || has("passing") && lexed.after_station || level_call {
        return InitialCall;
    }
    if has("passing") {
        return ReportAltitude;
    }
    if has("miles") || has("position") && !has("hold") && !has("maintain") {
        return PositionReport;
    }
    const INSTRUCTIONS: [&str; 15] = [
        "cleared", "taxi", "via", "hold", "short", "cross", "lineup", "climb", "descend",
        "maintain", "direct", "own", "vacate", "arrival", "approach",
    ];
    if !scan.items.is_empty() || INSTRUCTIONS.iter().any(|c| has(c)) {
        return Readback;
    }
    if has("standby") {
        return Standby;
    }
    if scan.info.is_some() {
        return ReportInformationReceived;
    }
    if has("negative") {
        return Negative;
    }
    if has("affirm") {
        return Affirm;
    }
    if has("ack") {
        return Acknowledge;
    }
    if has("correction") {
        return Correction;
    }
    let only_call = t
        .iter()
        .all(|t| matches!(t.kind, Kind::Gap | Kind::Word("" | "greet" | "station")));
    if lexed.callsign != CallsignMatch::None && only_call {
        return if lexed.after_station || has("greet") {
            InitialCall
        } else {
            Acknowledge
        };
    }
    Unknown
}
