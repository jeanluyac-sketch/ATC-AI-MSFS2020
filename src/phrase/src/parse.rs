//! Restricted grammar: recogniser text → intent and values (doc 05 §8, doc 08 §3.12).

use atc_contracts::atc::{Altimeter, Callsign, ClearanceVerb, Item, Lang};

use crate::numbers::{Number, runway_parts};
use crate::tokens::{Kind, Lexed, Token, lex};
use crate::words::{fold, similar};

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
}

pub fn parse(text: &str, lang: Lang, ctx: &ParseCtx) -> Parsed {
    let lexed = lex(text, lang, ctx, true);
    let scan = scan(&lexed, ctx);
    let tokens = &lexed.tokens;
    let intent = intent(&lexed, &scan);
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
        callsign: lexed.callsign,
        items: scan.items,
        info_letter: scan.info,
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

/// The word that says what the next number means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot {
    None,
    Runway,
    Short,
    Cross,
    Heading,
    Turn,
    Speed,
    Squawk,
    Level,
    Altitude,
    Passing,
    Qnh,
    Freq,
    Wind,
    Info,
    Via,
    Other,
}

pub struct Scan {
    pub items: Vec<Item>,
    pub info: Option<char>,
    /// Every number with the word that governs it, for the validator.
    pub slots: Vec<(Slot, String)>,
    pub letters: String,
}

fn slot_of(concept: &str, now: Slot, gap: usize) -> Option<Slot> {
    Some(match concept {
        "runway" if matches!(now, Slot::Short | Slot::Cross) && gap <= 2 => now,
        "runway" => Slot::Runway,
        "short" => Slot::Short,
        "cross" => Slot::Cross,
        "heading" => Slot::Heading,
        "turn" => Slot::Turn,
        "speed" => Slot::Speed,
        "squawk" => Slot::Squawk,
        "level" | "altitude" if now == Slot::Passing => Slot::Passing,
        "level" => Slot::Level,
        "climb" | "descend" | "maintain" | "altitude" => Slot::Altitude,
        "passing" => Slot::Passing,
        "qnh" => Slot::Qnh,
        "freq" => Slot::Freq,
        "wind" => Slot::Wind,
        "info" => Slot::Info,
        "via" => Slot::Via,
        "parking" | "temperature" | "circuit" | "position" => Slot::Other,
        "cleared" | "approach" => Slot::None,
        _ => return None,
    })
}

/// Words allowed between a slot word and its number.
const MAX_GAP: usize = 3;

pub fn scan(lexed: &Lexed, ctx: &ParseCtx) -> Scan {
    let t = &lexed.tokens;
    let mut out = Scan {
        items: Vec::new(),
        info: None,
        slots: Vec::new(),
        letters: String::new(),
    };
    let mut vias: Vec<String> = Vec::new();
    let (mut slot, mut gap) = (Slot::None, 0);
    let mut last_runway = Slot::None;
    let mut corrected_from = None;
    let mut i = 0;
    while i < t.len() {
        let tok = &t[i];
        match &tok.kind {
            Kind::Gap => slot = Slot::None,
            // Lower-case "via a" from the recogniser is taxiway A.
            Kind::Word("")
                if tok.raw == "a"
                    && slot == Slot::Via
                    && gap == 0
                    && !t
                        .get(i + 1)
                        .is_some_and(|n| n.is("runway") || n.kind == Kind::Unknown) =>
            {
                vias.push("A".into());
            }
            Kind::Word("") => {}
            Kind::Word("correction") => {
                corrected_from = Some(out.items.len());
                (slot, gap) = (out.slots.last().map_or(Slot::None, |(s, _)| *s), 0);
            }
            Kind::Word(c) => match slot_of(c, slot, gap) {
                Some(s) => (slot, gap) = (s, 0),
                None => gap += 1,
            },
            Kind::Unknown | Kind::Piece(_) => gap += 1,
            Kind::Letter(c) => {
                out.letters.push(*c);
                let mut name = c.to_ascii_uppercase().to_string();
                match slot {
                    Slot::Info if out.info.is_none() => {
                        out.info = Some(c.to_ascii_uppercase());
                    }
                    Slot::Via | Slot::Short => {
                        if let Some(Kind::Num(n)) = t.get(i + 1).map(|t| &t.kind)
                            && n.whole().is_some()
                            && n.int.len() <= 2
                        {
                            name.push_str(&n.int);
                            out.slots.push((slot, n.text()));
                            i += 1;
                        }
                        if slot == Slot::Via {
                            vias.push(name);
                        } else {
                            out.items.push(Item::HoldShort(name));
                            slot = Slot::None;
                        }
                    }
                    _ => gap += 1,
                }
            }
            Kind::Num(n) => {
                if slot == Slot::None
                    && i > 0
                    && matches!(t[i - 1].raw.as_str(), "and" | "e")
                    && n.int.len() <= 2
                {
                    slot = last_runway;
                }
                if gap > MAX_GAP {
                    slot = Slot::None;
                }
                let side = side_after(t, i);
                let next = t[i + 1..].iter().find(|t| !t.is(""));
                let mut text = n.text();
                if matches!(slot, Slot::Runway | Slot::Short | Slot::Cross) {
                    text = text.trim_start_matches('0').to_string();
                } else if slot == Slot::Qnh {
                    text = text.replace('.', "");
                }
                out.slots.push((slot, text));
                last_runway = Slot::None;
                if let Some(item) = classify(n, slot, side, next, ctx) {
                    if matches!(
                        item,
                        Item::Runway(_) | Item::HoldShort(_) | Item::CrossRunway(_)
                    ) {
                        last_runway = slot;
                    }
                    if !out.items.contains(&item) {
                        out.items.push(item);
                    }
                }
                if !matches!(slot, Slot::Wind | Slot::Freq | Slot::Passing) {
                    slot = Slot::None;
                }
                gap = 0;
            }
        }
        i += 1;
    }
    if !vias.is_empty() {
        out.items.push(Item::Via(join_known(vias, &ctx.vias)));
    }
    if let Some(from) = corrected_from {
        let after: Vec<_> = out.items[from.min(out.items.len())..]
            .iter()
            .map(std::mem::discriminant)
            .collect();
        let mut i = 0;
        out.items.retain(|item| {
            i += 1;
            i > from || !after.contains(&std::mem::discriminant(item))
        });
    }
    clearances(t, ctx, &mut out.items);
    out
}

fn side_after(t: &[Token], i: usize) -> Option<char> {
    let next = t.get(i + 1)?;
    let side = match &next.kind {
        Kind::Word("left") => 'L',
        Kind::Word("right") => 'R',
        Kind::Word("center") => 'C',
        _ => return None,
    };
    // "runway two seven, left turn ...": the side belongs to what follows.
    let other = t
        .get(i + 2)
        .is_some_and(|t| ["turn", "circuit", "position"].iter().any(|c| t.is(c)));
    (!other).then_some(side)
}

fn classify(
    n: &Number,
    slot: Slot,
    side: Option<char>,
    next: Option<&Token>,
    ctx: &ParseCtx,
) -> Option<Item> {
    let followed = |c: &str| next.is_some_and(|t| t.is(c));
    if let Some(frac) = &n.frac {
        if slot == Slot::Qnh {
            let v = format!("{}{frac}", n.int).parse().ok()?;
            return altimeter(v);
        }
        return frequency(&n.int, frac);
    }
    if followed("miles") || followed("oclock") || slot == Slot::Wind || slot == Slot::Passing {
        return None;
    }
    let v = n.whole()?;
    if followed("degrees") && slot == Slot::None {
        return None;
    }
    if followed("feet") {
        return i32::try_from(v).ok().map(Item::Altitude);
    }
    if followed("knots") {
        return u16::try_from(v).ok().map(Item::Speed);
    }
    let runway = |text: &str| -> Option<String> {
        if n.quantity || text.len() > 2 || !(1..=36).contains(&v) {
            return None;
        }
        let id = format!("{v:02}{}", side.map(String::from).unwrap_or_default());
        let known = ctx
            .runways
            .iter()
            .find(|r| runway_parts(r) == runway_parts(&id));
        Some(known.cloned().unwrap_or(id))
    };
    match slot {
        Slot::Runway => runway(&n.int).map(Item::Runway),
        Slot::Short => runway(&n.int).map(Item::HoldShort),
        Slot::Cross => runway(&n.int).map(Item::CrossRunway),
        Slot::Heading if v <= 360 && !n.quantity => Some(Item::Heading(v as u16)),
        Slot::Turn if v <= 360 && n.int.len() == 3 => Some(Item::Heading(v as u16)),
        Slot::Speed => u16::try_from(v).ok().map(Item::Speed),
        Slot::Squawk if n.int.len() == 4 && n.int.bytes().all(|b| b < b'8') => {
            Some(Item::Squawk(v as u16))
        }
        Slot::Level if n.int.len() <= 3 => Some(Item::Altitude(v as i32 * 100)),
        Slot::Altitude if n.int.len() >= 3 && v < 100_000 => Some(Item::Altitude(v as i32)),
        Slot::Qnh => altimeter(v),
        Slot::None | Slot::Freq => {
            if side.is_some() {
                return runway(&n.int).map(Item::Runway);
            }
            if n.quantity && v < 100_000 {
                return Some(Item::Altitude(v as i32));
            }
            // The recogniser may drop "decimal": "contact tower 1187".
            if !n.quantity && (4..=6).contains(&n.int.len()) {
                let (int, frac) = n.int.split_at(3);
                if int.parse().is_ok_and(|i: u32| (118..=136).contains(&i)) {
                    return frequency(int, frac);
                }
            }
            None
        }
        _ => None,
    }
}

fn frequency(int: &str, frac: &str) -> Option<Item> {
    let mhz: u32 = int.parse().ok()?;
    let frac = frac.trim_end_matches('0');
    if !(100..=399).contains(&mhz) || frac.len() > 3 {
        return None;
    }
    let khz: u32 = format!("{frac:0<3}").parse().ok()?;
    Some(Item::Frequency((mhz * 1000 + khz) * 1000))
}

fn altimeter(v: u32) -> Option<Item> {
    let (hpa, inhg_x100) = match v {
        850..=1100 => (v as u16, 0),
        2500..=3300 => (0, v as u16),
        _ => return None,
    };
    Some(Item::Altimeter(Altimeter { hpa, inhg_x100 }))
}

/// "alpha bravo" is taxiway AB only when the airport has one.
fn join_known(vias: Vec<String>, known: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for via in vias {
        if let Some(last) = out.last_mut() {
            let joined = format!("{last}{via}");
            if known.iter().any(|k| k.eq_ignore_ascii_case(&joined)) {
                *last = joined;
                continue;
            }
        }
        out.push(via);
    }
    out
}

fn clearances(t: &[Token], ctx: &ParseCtx, items: &mut Vec<Item>) {
    let any = |c: &str| t.iter().any(|t| t.is(c));
    let asking = any("request") || any("ready");
    let mut verbs = Vec::new();
    for (i, tok) in t.iter().enumerate() {
        if tok.is("cleared") {
            let end = t[i + 1..]
                .iter()
                .position(|t| t.is("cleared"))
                .map_or(t.len(), |n| i + 1 + n);
            let segment = &t[i + 1..end];
            let verb = segment.iter().find_map(|t| match t.kind {
                Kind::Word("takeoff") => Some(ClearanceVerb::Takeoff),
                Kind::Word("land") => Some(ClearanceVerb::Land),
                Kind::Word("touch") => Some(ClearanceVerb::TouchAndGo),
                Kind::Word("approach") => Some(ClearanceVerb::Approach),
                Kind::Word("push") => Some(ClearanceVerb::Pushback),
                _ => None,
            });
            match limit(segment, ctx) {
                Some(l) => items.push(Item::Limit(l)),
                None => verbs.extend(verb),
            }
        }
    }
    if !asking {
        if any("lineup") {
            verbs.push(ClearanceVerb::LineUp);
        }
        if any("push") {
            verbs.push(ClearanceVerb::Pushback);
        }
        if (any("goaround") || any("goingaround")) && !any("touch") {
            verbs.push(ClearanceVerb::GoAround);
        }
    }
    for v in verbs {
        if !items.contains(&Item::Clearance(v)) {
            items.push(Item::Clearance(v));
        }
    }
}

/// "cleared to <place>": a known name when there is one, else the words up to the next slot word.
fn limit(segment: &[Token], ctx: &ParseCtx) -> Option<String> {
    let is_to = |t: &Token| matches!(t.raw.as_str(), "to" | "2" | "two" | "ate" | "para");
    segment.first().filter(|t| is_to(t))?;
    let skip = segment
        .iter()
        .skip(1)
        .take_while(|t| matches!(t.raw.as_str(), "the" | "o" | "airport" | "aeroporto" | "de"))
        .count()
        + 1;
    let rest = &segment[skip..];
    for exact in [true, false] {
        let mut best: Option<(usize, &String)> = None;
        for name in &ctx.names {
            let key = fold(name);
            let words: Vec<&str> = key.split_whitespace().collect();
            let hit = !words.is_empty()
                && words.len() <= rest.len()
                && words.iter().zip(rest).all(|(w, t)| {
                    t.raw == *w || !exact && t.kind == Kind::Unknown && similar(&t.raw, w)
                });
            if hit && best.is_none_or(|(n, _)| words.len() > n) {
                best = Some((words.len(), name));
            }
        }
        if let Some((_, name)) = best {
            return Some(name.clone());
        }
    }
    let words: Vec<&Token> = rest
        .iter()
        .take_while(|t| {
            t.kind != Kind::Gap
                && !matches!(t.raw.as_str(), "airport" | "aeroporto" | "as")
                && !matches!(
                    t.kind,
                    Kind::Word(c) if !matches!(c, "" | "greet" | "station" | "center" | "own")
                )
        })
        .collect();
    if words.is_empty() || matches!(words[0].raw.as_str(), "destination" | "destino") {
        return None;
    }
    if words.len() >= 3 && words.iter().all(|t| matches!(t.kind, Kind::Letter(_))) {
        let code = words.iter().filter_map(|t| match t.kind {
            Kind::Letter(c) => Some(c.to_ascii_uppercase()),
            _ => None,
        });
        return Some(code.collect());
    }
    let words: Vec<&str> = words.iter().map(|t| t.raw.as_str()).collect();
    Some(words.join(" "))
}

fn intent(lexed: &Lexed, scan: &Scan) -> Intent {
    use Intent::*;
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
    if has("vacated") || has("clear") && has("runway") {
        return ReportRunwayVacated;
    }
    if has("goingaround") {
        return ReportGoAround;
    }
    if !has("cleared") && (has("established") || has("final")) {
        return ReportEstablished;
    }
    if has("withyou") || has("passing") && lexed.after_station {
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
