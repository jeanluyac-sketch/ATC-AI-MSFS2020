//! Tokens → values. Whatever no value, call sign or station explains is counted as a doubt.

use std::mem::discriminant;

use atc_contracts::atc::{Altimeter, ClearanceVerb, Item};

use crate::numbers::{Number, runway_parts};
use crate::parse::ParseCtx;
use crate::tokens::{Kind, Token};
use crate::words::{fold, similar};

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
    /// A number that is no readback item: stand, temperature, visibility.
    Other,
}

impl Slot {
    /// Slots whose number comes right after the word: a stranger in between may be a lost digit.
    fn strict(self) -> bool {
        matches!(
            self,
            Slot::Runway
                | Slot::Short
                | Slot::Cross
                | Slot::Heading
                | Slot::Speed
                | Slot::Squawk
                | Slot::Level
                | Slot::Qnh
        )
    }

    fn holds(self, item: &Item) -> bool {
        matches!(
            (self, item),
            (Slot::Runway, Item::Runway(_))
                | (Slot::Short, Item::HoldShort(_))
                | (Slot::Cross, Item::CrossRunway(_))
                | (Slot::Heading | Slot::Turn, Item::Heading(_))
                | (Slot::Speed, Item::Speed(_))
                | (Slot::Squawk, Item::Squawk(_))
                | (Slot::Level | Slot::Altitude, Item::Altitude(_))
                | (Slot::Qnh, Item::Altimeter(_))
                | (Slot::Freq | Slot::None, Item::Frequency(_))
        )
    }
}

#[derive(Default)]
pub struct Scan {
    pub items: Vec<Item>,
    pub info: Option<char>,
    /// Every number with the word that governs it, for the validator.
    pub slots: Vec<(Slot, String)>,
    pub letters: String,
    /// Numbers, runway sides and letters nothing explains, and corrections left open.
    pub doubts: usize,
    /// Second values of a kind already said.
    pub rivals: usize,
    /// Tokens that belong to the clearance limit or to a procedure's name.
    pub named: Vec<bool>,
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
        "parking" | "temperature" => Slot::Other,
        "cleared" | "approach" | "circuit" | "position" => Slot::None,
        _ => return None,
    })
}

/// Words allowed between a slot word and its number.
const MAX_GAP: usize = 4;

struct Scanner<'a> {
    t: &'a [Token],
    ctx: &'a ParseCtx,
    used: Vec<bool>,
    out: Scan,
    slot: Slot,
    gap: usize,
    stranger: bool,
    /// The runway to come is the limit of a taxi, "holding point runway 27", and so its end too.
    point: bool,
    /// Slot of the last number, for a second value said without repeating the word.
    last: Slot,
    /// Items before this index may be replaced by what follows a correction.
    correcting: Option<usize>,
}

pub fn scan(t: &[Token], ctx: &ParseCtx) -> Scan {
    let mut s = Scanner {
        t,
        ctx,
        used: vec![false; t.len()],
        out: Scan::default(),
        slot: Slot::None,
        gap: 0,
        stranger: false,
        last: Slot::None,
        point: false,
        correcting: None,
    };
    let limits = s.limits();
    s.procedures();
    s.out.named = s.used.clone();
    let vias = s.values();
    s.out.items.extend(limits.into_iter().map(Item::Limit));
    if !vias.is_empty() {
        s.out.items.push(Item::Via(join_known(vias, &ctx.vias)));
    }
    s.clearances();
    s.out.doubts += usize::from(s.correcting.is_some());
    s.out
}

impl Scanner<'_> {
    fn is(&self, i: usize, concept: &str) -> bool {
        self.t.get(i).is_some_and(|t| t.is(concept))
    }

    fn set(&mut self, slot: Slot) {
        (self.slot, self.gap, self.stranger) = (slot, 0, false);
    }

    /// Words after "cleared to" that name a place.
    fn limits(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        let t = self.t;
        for i in (0..t.len()).filter(|i| t[*i].is("cleared")) {
            let rest = &t[i + 1..];
            let end = rest
                .iter()
                .position(|t| t.is("cleared"))
                .unwrap_or(rest.len());
            if let Some((name, n)) = limit(&rest[..end], self.ctx) {
                self.used[i + 1..=i + n].fill(true);
                out.push(name);
            } else if let [a, b, ..] = rest
                && matches!(a.raw.as_str(), "2" | "two" | "4" | "four")
                && matches!(b.kind, Kind::Word(_))
            {
                // "cleared 2 land", "cleared 4 takeoff".
                self.used[i + 1] = true;
            }
        }
        out
    }

    /// Codes inside procedure names: "Aur one alpha departure", "chegada Bor um alfa", "ILS zulu".
    fn procedures(&mut self) {
        let t = self.t;
        let code = |t: &Token| match &t.kind {
            Kind::Letter(_) => true,
            Kind::Num(n) => n.frac.is_none() && n.int.len() == 1,
            Kind::Word("left" | "right" | "center") => t.raw.len() == 1,
            _ => false,
        };
        for i in 0..t.len() {
            if t[i].is("departure") || t[i].is("arrival") {
                let from = (0..i).rev().find(|j| !code(&t[*j])).map_or(0, |j| j + 1);
                let named = from > 0 && t[from - 1].kind == Kind::Unknown;
                if named || matches!(t[from].kind, Kind::Letter(_)) {
                    self.used[from..i].fill(true);
                }
                let mut j = i + 1;
                // "saída ao aor um alfa", "saída da orze um alfa"
                while t.get(j).is_some_and(|t| {
                    matches!(t.kind, Kind::Unknown | Kind::Word(""))
                        || matches!(&t.kind, Kind::Num(n) if n.int == "?")
                }) {
                    j += 1;
                }
                let garbled = matches!(t[j - 1].kind, Kind::Num(_));
                let ends = matches!(t.get(j..j + 2), Some([n, l])
                    if code(n) && matches!(l.kind, Kind::Letter(_)))
                    || garbled && matches!(t.get(j).map(|t| &t.kind), Some(Kind::Letter(_)));
                let named = t[i + 1..j].iter().any(|t| t.kind == Kind::Unknown) || ends;
                if ends {
                    self.used[i + 1..j].fill(true);
                }
                while j > i + 1 && named && t.get(j).is_some_and(code) {
                    self.used[j] = true;
                    j += 1;
                }
            }
            if t[i].is("approach") {
                for j in [i.wrapping_sub(1), i + 1] {
                    if t.get(j).is_some_and(|t| matches!(t.kind, Kind::Letter(_))) {
                        self.used[j] = true;
                    }
                }
            }
        }
    }

    fn values(&mut self) -> Vec<String> {
        let t = self.t;
        let mut vias: Vec<String> = Vec::new();
        let mut i = 0;
        while i < t.len() {
            let tok = &t[i];
            if self.used[i] {
                match &tok.kind {
                    Kind::Num(n) => self.out.slots.push((Slot::Other, n.text())),
                    Kind::Letter(c) => self.out.letters.push(*c),
                    _ => {}
                }
                i += 1;
                continue;
            }
            match &tok.kind {
                Kind::Gap => self.set(Slot::None),
                // Lower-case "via a" from the recogniser is taxiway A.
                Kind::Word("")
                    if tok.raw == "a"
                        && self.slot == Slot::Via
                        && self.gap == 0
                        && !t.get(i + 1).is_some_and(|n| {
                            n.is("runway") || n.is("departure") || n.kind == Kind::Unknown
                        }) =>
                {
                    vias.push("A".into());
                }
                // "zero nine or last": the end of the number was not understood.
                Kind::Word("skip")
                    if matches!(tok.raw.as_str(), "or" | "ou")
                        && i > 0
                        && matches!(t[i - 1].kind, Kind::Num(_))
                        && t.get(i + 1).is_some_and(|n| n.kind == Kind::Unknown) =>
                {
                    self.out.doubts += 1;
                }
                Kind::Word("" | "skip" | "hold") if self.holding_point(i) => {
                    self.set(Slot::Short);
                    self.point = true;
                }
                Kind::Word("" | "skip") => {}
                Kind::Word("correction") => self.correction(i),
                Kind::Word("left" | "right" | "center") => self.loose_side(i),
                // "alinhe e mantenha" gives no altitude.
                Kind::Word("maintain") if self.near(i, 2, 0, &["lineup"]) => self.set(Slot::None),
                Kind::Word(c) => match slot_of(c, self.slot, self.gap) {
                    Some(s) => self.set(s),
                    None => self.gap += 1,
                },
                Kind::Unknown | Kind::Piece(_) => {
                    self.gap += 1;
                    self.stranger = true;
                }
                Kind::Letter(c) => i = self.letter(i, *c, &mut vias),
                Kind::Num(n) => self.number(i, n),
            }
            i += 1;
        }
        vias
    }

    /// Returns the index of the last token it used.
    fn letter(&mut self, mut i: usize, c: char, vias: &mut Vec<String>) -> usize {
        self.out.letters.push(c);
        let mut name = c.to_ascii_uppercase().to_string();
        match self.slot {
            Slot::Info if self.out.info.is_none() => self.out.info = Some(c.to_ascii_uppercase()),
            Slot::Via | Slot::Short => {
                if let Some(Kind::Num(n)) = self.t.get(i + 1).map(|t| &t.kind)
                    && n.whole().is_some()
                    && n.int.len() <= 2
                {
                    name.push_str(&n.int);
                    self.out.slots.push((self.slot, n.text()));
                    i += 1;
                }
                if self.slot == Slot::Via {
                    vias.push(name);
                } else {
                    self.out.items.push(Item::HoldShort(name));
                    self.set(Slot::None);
                }
            }
            Slot::Other => {}
            // "à direita" while no taxiway is expected.
            _ if self.t[i].raw == "a" && (self.is(i + 1, "left") || self.is(i + 1, "right")) => {}
            // "Lima Tower"
            _ if self.is(i + 1, "station") => {}
            _ => {
                self.out.doubts += 1;
                self.gap += 1;
            }
        }
        i
    }

    fn number(&mut self, i: usize, n: &Number) {
        let t = self.t;
        let side = self.side_after(i);
        let next = t[i + 1..].iter().find(|t| !t.is(""));
        let family = matches!(self.last, Slot::Runway | Slot::Short | Slot::Cross);
        let says_kind = n.frac.is_some()
            || n.quantity
            || side.is_some() && !family
            || ["feet", "knots", "miles", "oclock"]
                .iter()
                .any(|c| next.is_some_and(|t| t.is(c)));
        let mut slot = self.slot;
        if self.gap > MAX_GAP {
            slot = Slot::None;
        }
        // "squawk 4271, 4217": a second value of the same kind.
        if slot == Slot::None && !says_kind {
            slot = self.last;
        }
        let mut text = n.text();
        if matches!(slot, Slot::Runway | Slot::Short | Slot::Cross) {
            text = text.trim_start_matches('0').to_string();
        } else if slot == Slot::Qnh {
            text = text.replace('.', "");
        }
        self.out.slots.push((slot, text));
        let item = classify(n, slot, side, next, self.ctx)
            .filter(|_| !(self.stranger && slot.strict() && slot == self.slot));
        if side.is_some()
            && matches!(
                item,
                Some(Item::Runway(_) | Item::HoldShort(_) | Item::CrossRunway(_))
            )
        {
            self.used[i + 1] = true;
        }
        if let Some(before) = self.correcting.take() {
            // What was corrected never survives, even when the new value makes no sense.
            let mut k = 0;
            self.out.items.retain(|old| {
                k += 1;
                k > before
                    || match &item {
                        Some(new) => discriminant(old) != discriminant(new),
                        None => !slot.holds(old),
                    }
            });
        }
        let measured = next.is_some_and(|t| t.is("miles") || t.is("oclock"));
        match item {
            Some(item) => {
                if let Item::HoldShort(r) = &item
                    && std::mem::take(&mut self.point)
                {
                    let end = Item::Runway(r.clone());
                    if !self.out.items.contains(&end) {
                        self.out.items.push(end);
                    }
                }
                if !self.out.items.contains(&item) {
                    let same_kind = |old: &Item| discriminant(old) == discriminant(&item);
                    let rival = self.slot == Slot::None && self.out.items.iter().any(same_kind);
                    self.out.rivals += usize::from(rival);
                    self.out.items.push(item);
                }
            }
            None if measured || matches!(slot, Slot::Wind | Slot::Passing | Slot::Other) => {}
            None => self.out.doubts += 1,
        }
        self.last = slot;
        if !matches!(slot, Slot::Wind | Slot::Freq | Slot::Passing | Slot::Other) {
            slot = Slot::None;
        }
        self.set(slot);
    }

    fn side_after(&self, i: usize) -> Option<char> {
        let side = side_of(self.t.get(i + 1)?)?;
        // "runway two seven, left turn ...": the side belongs to what follows.
        let other = ["turn", "circuit", "position"]
            .iter()
            .any(|c| self.is(i + 2, c));
        // "31, Center Boreal 122.8": the station.
        let station = side == 'C'
            && self.t[(i + 2).min(self.t.len())..]
                .iter()
                .take(4)
                .find(|t| t.kind != Kind::Unknown)
                .is_some_and(|t| matches!(&t.kind, Kind::Num(n) if n.frac.is_some()));
        (!other && !station).then_some(side)
    }

    /// At "point" of "taxi to holding point" or at "espera" of "taxie até o ponto de espera".
    fn holding_point(&self, i: usize) -> bool {
        let before = |raw: &str, back: usize| {
            let from = i.saturating_sub(back);
            self.t[from..i].iter().any(|t| t.raw == raw)
        };
        let here = match self.t[i].raw.as_str() {
            "point" => before("holding", 1) || before("hold", 1),
            "espera" => before("ponto", 2),
            _ => false,
        };
        here && self.t[..i].iter().any(|t| t.is("taxi"))
    }

    fn near(&self, i: usize, back: usize, ahead: usize, concepts: &[&str]) -> bool {
        let range = i.saturating_sub(back)..(i + ahead + 1).min(self.t.len());
        self.t[range]
            .iter()
            .any(|t| concepts.iter().any(|c| t.is(c)))
    }

    /// A side that no runway number took.
    fn loose_side(&mut self, i: usize) {
        let t = self.t;
        let turning = self.near(i, 3, 0, &["turn", "circuit"])
            || self.near(i, 0, 1, &["turn", "circuit", "heading", "position"]);
        let after_side = i > 0 && self.used[i - 1] && side_of(&t[i - 1]).is_some();
        let named = t[i].is("center")
            && (i == 0
                || !after_side
                    && matches!(
                        t[i - 1].kind,
                        Kind::Unknown | Kind::Gap | Kind::Word("freq")
                    )
                || t.get(i + 1).is_some_and(|t| {
                    t.kind == Kind::Unknown || matches!(&t.kind, Kind::Num(n) if n.text().len() > 2)
                }));
        if turning || named {
            self.gap += 1;
            return;
        }
        self.out.doubts += 1;
        // "27 left or right": the other runway is a rival value.
        let rival = self.out.items.iter().rev().find_map(|item| {
            let other = |id: &str| {
                let (n, _) = runway_parts(id)?;
                Some(format!("{n:02}{}", side_of(&t[i])?))
            };
            match item {
                Item::Runway(id) => other(id).map(Item::Runway),
                Item::HoldShort(id) => other(id).map(Item::HoldShort),
                Item::CrossRunway(id) => other(id).map(Item::CrossRunway),
                _ => None,
            }
        });
        self.out.items.extend(rival);
    }

    fn correction(&mut self, i: usize) {
        let next = (i + 1..self.t.len()).find(|j| {
            !matches!(
                self.t[*j].kind,
                Kind::Word("" | "skip" | "correction") | Kind::Gap
            )
        });
        if let Some(j) = next.filter(|j| side_of(&self.t[*j]).is_some()) {
            // Only the side was said again: the runway has to be read back whole.
            self.used[j] = true;
            if let Some(k) = self.out.items.iter().rposition(|item| {
                matches!(
                    item,
                    Item::Runway(_) | Item::HoldShort(_) | Item::CrossRunway(_)
                )
            }) {
                self.out.items.remove(k);
            }
            return;
        }
        self.correcting = Some(self.out.items.len());
        let last = self.last;
        self.set(last);
    }

    fn clearances(&mut self) {
        let is_verb = |t: &Token| {
            ["cleared", "lineup", "push", "goaround", "goingaround"]
                .iter()
                .any(|c| t.is(c))
        };
        // "cleared to land, correction, cleared for takeoff": only what comes after counts.
        let from = self
            .t
            .iter()
            .rposition(|t| t.is("correction"))
            .filter(|i| self.t[*i..].iter().any(is_verb));
        if from.is_some() {
            self.correcting = None;
        }
        let t = &self.t[from.unwrap_or(0)..];
        let used = &self.used[from.unwrap_or(0)..];
        let any = |c: &str| t.iter().any(|t| t.is(c));
        let mut verbs = Vec::new();
        for (i, tok) in t.iter().enumerate() {
            let is_limit = used.get(i + 1) == Some(&true) && used.get(i + 2) == Some(&true);
            if tok.is("cleared") && !is_limit {
                verbs.extend(
                    t[i + 1..]
                        .iter()
                        .take_while(|t| !t.is("cleared"))
                        .find_map(|t| match t.kind {
                            Kind::Word("takeoff") => Some(ClearanceVerb::Takeoff),
                            Kind::Word("land") => Some(ClearanceVerb::Land),
                            Kind::Word("touch") => Some(ClearanceVerb::TouchAndGo),
                            Kind::Word("approach") => Some(ClearanceVerb::Approach),
                            Kind::Word("push") => Some(ClearanceVerb::Pushback),
                            _ => None,
                        }),
                );
            }
        }
        if !any("request") && !any("ready") {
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
        for v in verbs.into_iter().map(Item::Clearance) {
            if !self.out.items.contains(&v) {
                self.out.items.push(v);
            }
        }
    }
}

fn side_of(t: &Token) -> Option<char> {
    match t.kind {
        Kind::Word("left") => Some('L'),
        Kind::Word("right") => Some('R'),
        Kind::Word("center") => Some('C'),
        _ => None,
    }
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
        Slot::Speed if v <= 600 => u16::try_from(v).ok().map(Item::Speed),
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
    // Channels end in 00, 05, 10, 15 and so on, never in 20, 45, 70 or 95.
    if khz % 5 != 0 || khz % 25 == 20 {
        return None;
    }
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

/// "cleared to <place>" and how many tokens it took: a known name when there is one, else the words
/// up to the next slot word or number.
fn limit(segment: &[Token], ctx: &ParseCtx) -> Option<(String, usize)> {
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
            // One letter off an airport code is another airport.
            if !exact && key.len() <= 4 {
                continue;
            }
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
        if let Some((n, name)) = best {
            return Some((name.clone(), skip + n));
        }
    }
    let words: Vec<&Token> = rest
        .iter()
        .take_while(|t| {
            !matches!(t.raw.as_str(), "airport" | "aeroporto" | "as")
                && match t.kind {
                    Kind::Word(c) => {
                        matches!(c, "" | "skip" | "greet" | "station" | "center" | "own")
                    }
                    Kind::Unknown | Kind::Letter(_) => true,
                    _ => false,
                }
        })
        .collect();
    let first = words.first()?;
    if matches!(first.raw.as_str(), "destination" | "destino") {
        return None;
    }
    let taken = skip + words.len();
    if words.len() >= 3 && words.iter().all(|t| matches!(t.kind, Kind::Letter(_))) {
        let code = words.iter().filter_map(|t| match t.kind {
            Kind::Letter(c) => Some(c.to_ascii_uppercase()),
            _ => None,
        });
        return Some((code.collect(), taken));
    }
    let words: Vec<&str> = words.iter().map(|t| t.raw.as_str()).collect();
    Some((words.join(" "), taken))
}
