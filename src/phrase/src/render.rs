//! Controller speech: call sign → station on first contact → content → limit (doc 05 §11).
//!
//! FAA-EN and DECEA-PT wording has not been checked against the editions in force (V05-04).

use atc_contracts::atc::{
    Action, Altimeter, AtisInfo, Callsign, ClearanceVerb, Grounding, Item, Lang, Profile, Rendered,
    Role, Side, Station, UnableReason,
};

use crate::numbers::{self as num, Say, digits};
use crate::parse::ParseCtx;
use crate::station::{name_for, station_name};
use crate::tokens::{Kind, lex};
use crate::words::phonetic;

pub struct RenderCtx<'a> {
    pub callsign: &'a Callsign,
    pub station: &'a Station,
    pub profile: Profile,
    pub transition_alt_ft: Option<i32>,
    pub seed: u64,
    pub first_contact: bool,
}

impl RenderCtx<'_> {
    pub(crate) fn parse_ctx(&self) -> ParseCtx {
        ParseCtx {
            callsign: Some(self.callsign.clone()),
            stations: vec![self.station.name.clone()],
            ..ParseCtx::default()
        }
    }
}

/// Collects the segments of one transmission and the proper names it uses.
pub(crate) struct Phrase<'a> {
    pub ctx: &'a RenderCtx<'a>,
    pub lang: Lang,
    segments: Vec<Say>,
    names: Vec<String>,
}

impl<'a> Phrase<'a> {
    pub fn new(ctx: &'a RenderCtx<'a>) -> Self {
        Phrase {
            ctx,
            lang: ctx.profile.lang(),
            segments: Vec::new(),
            names: Vec::new(),
        }
    }

    pub fn en(&self) -> bool {
        self.lang == Lang::En
    }
    pub fn faa(&self) -> bool {
        self.ctx.profile == Profile::FaaEn
    }

    /// Adds a segment; each `{}` takes the next argument.
    pub fn say(&mut self, template: &str, args: &[&Say]) {
        let mut out = Say::default();
        let mut args = args.iter();
        for (i, part) in template.split("{}").enumerate() {
            if i > 0 {
                let arg = args.next().expect("one argument per placeholder");
                out.s.push_str(&arg.s);
                out.w.push_str(&arg.w);
            }
            out.s.push_str(part);
            out.w.push_str(part);
        }
        self.segments.push(out);
    }

    /// Picks the text of the profile's language.
    pub fn tr(&mut self, en: &str, pt: &str, args: &[&Say]) {
        self.say(if self.en() { en } else { pt }, args);
    }

    /// Non-critical variation, chosen by the session seed.
    fn courtesy(&mut self, en: [&str; 3], pt: [&str; 3]) {
        let options = if self.en() { en } else { pt };
        let text = options[(self.ctx.seed % 3) as usize];
        if !text.is_empty() {
            self.say(text, &[]);
        }
    }

    pub fn callsign(&mut self) -> Say {
        let cs = self.ctx.callsign;
        match &cs.airline {
            Some((telephony, number)) => {
                self.names.push(telephony.clone());
                let number = self.spell(number);
                Say::new(format!("{telephony} {number}"), cs.written.clone())
            }
            None => Say::new(self.spell(&cs.written), cs.written.clone()),
        }
    }

    pub fn station(&mut self) -> Say {
        let name = station_name(self.ctx.station, self.ctx.profile);
        self.name(&name)
    }

    fn spell(&self, text: &str) -> String {
        text.chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| self.character(c))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn character(&self, c: char) -> String {
        if c.is_ascii_digit() {
            digits(&c.to_string(), self.lang)
        } else {
            phonetic(c, self.lang).to_string()
        }
    }

    /// Proper name or free text from the simulator: words stay, codes and numbers are spelled.
    pub fn name(&mut self, text: &str) -> Say {
        let text = text.trim();
        self.names.push(text.to_string());
        let mut spoken: Vec<String> = Vec::new();
        for word in text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '.'))) {
            let word = word.trim_matches('.');
            if word.is_empty() {
                continue;
            }
            let numeric = word.chars().all(|c| c.is_ascii_digit() || c == '.');
            if numeric {
                let point = match self.ctx.profile {
                    Profile::FaaEn => " point ",
                    _ => " decimal ",
                };
                let parts: Vec<_> = word.split('.').map(|p| digits(p, self.lang)).collect();
                spoken.push(parts.join(point));
            } else if word.chars().any(|c| c.is_ascii_digit()) {
                spoken.push(self.code(word));
            } else if word.len() == 1 || word == self.ctx.station.airport {
                spoken.push(self.spell(word));
            } else {
                spoken.push(titled(word));
            }
        }
        let written: String = text
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || matches!(c, '\'' | '.' | '-' | ' ') {
                    c
                } else {
                    ' '
                }
            })
            .collect();
        Say::new(spoken.join(" "), written)
    }

    /// "AUR1A" → "Aur one alpha"; groups of one or two letters are spelled.
    fn code(&self, word: &str) -> String {
        let mut out = Vec::new();
        let mut group = String::new();
        let flush = |group: &mut String, out: &mut Vec<String>| {
            match group.len() {
                0 => {}
                1 | 2 => out.push(self.spell(group)),
                _ => out.push(titled(group)),
            }
            group.clear();
        };
        for c in word.chars() {
            if c.is_ascii_digit() {
                flush(&mut group, &mut out);
                out.push(self.character(c));
            } else {
                group.push(c);
            }
        }
        flush(&mut group, &mut out);
        out.join(" ")
    }

    /// Airport: a four-letter code is spelled, a name is said.
    pub fn airport(&mut self, text: &str) -> Say {
        let text = text.trim();
        if text.len() == 4 && text.bytes().all(|b| b.is_ascii_uppercase()) {
            self.names.push(text.to_string());
            return Say::new(self.spell(text), text);
        }
        for suffix in [" Airport", " airport", " Aeroporto", " aeroporto"] {
            if let Some(short) = text.strip_suffix(suffix) {
                return self.name(short);
            }
        }
        self.name(text)
    }

    pub fn runway(&mut self, id: &str) -> Say {
        if num::runway_parts(id).is_none() {
            return self.name(id);
        }
        let r = spoken_runway(id, self.ctx.profile);
        let (_, digits) = r.split_once(' ').unwrap_or(("", &r));
        Say::new(digits, id.trim())
    }

    /// "runway two seven", or the bare name of a holding point.
    pub fn runway_or_point(&mut self, id: &str) -> Say {
        let r = self.runway(id);
        if num::runway_parts(id).is_none() {
            return r;
        }
        let word = if self.en() { "runway" } else { "pista" };
        Say::new(format!("{word} {}", r.s), format!("{word} {}", r.w))
    }

    pub fn vias(&mut self, vias: &[String]) -> Say {
        let spoken: Vec<String> = vias
            .iter()
            .map(|v| {
                self.names.push(v.clone());
                self.spell(v)
            })
            .collect();
        Say::new(spoken.join(", "), vias.join(", "))
    }

    pub fn altitude(&self, ft: i32) -> Say {
        num::altitude(ft, self.ctx.profile, self.ctx.transition_alt_ft)
    }

    pub fn item(&mut self, item: &Item) {
        match item {
            Item::Runway(r) => {
                let r = self.runway_or_point(r);
                self.say("{}", &[&r]);
            }
            Item::HoldShort(r) => self.hold_short(r),
            Item::CrossRunway(r) => self.cross(r),
            Item::Altitude(ft) => {
                let a = self.altitude(*ft);
                self.tr("altitude {}", "altitude {}", &[&a]);
            }
            Item::Heading(h) => {
                let h = num::heading(*h, self.lang);
                self.tr("heading {}", "proa {}", &[&h]);
            }
            Item::Speed(kt) => self.speed(*kt),
            Item::Squawk(code) => {
                let c = num::squawk(*code, self.lang);
                self.tr("squawk {}", "acione transponder {}", &[&c]);
            }
            Item::Frequency(hz) => {
                let f = num::frequency(*hz, self.ctx.profile);
                self.tr("frequency {}", "frequência {}", &[&f]);
            }
            Item::Limit(l) => self.limit(l),
            Item::Via(v) => {
                let v = self.vias(v);
                self.tr("via {}", "via {}", &[&v]);
            }
            Item::Clearance(v) => self.verb(*v),
            Item::Altimeter(a) => {
                let a = num::altimeter(*a, self.ctx.profile);
                self.say("{}", &[&a]);
            }
        }
    }

    pub fn verb(&mut self, verb: ClearanceVerb) {
        let (en, pt) = match verb {
            ClearanceVerb::Takeoff => ("cleared for takeoff", "autorizado decolar"),
            ClearanceVerb::Land => ("cleared to land", "autorizado pouso"),
            ClearanceVerb::TouchAndGo => ("cleared touch and go", "autorizado toque e arremetida"),
            ClearanceVerb::LineUp => ("line up and wait", "alinhe e mantenha"),
            ClearanceVerb::Pushback => ("pushback approved", "pushback aprovado"),
            ClearanceVerb::Approach => ("cleared approach", "autorizado aproximação"),
            ClearanceVerb::GoAround => ("go around", "arremeta"),
        };
        self.tr(en, pt, &[]);
    }

    pub fn limit(&mut self, limit: &str) {
        let l = self.airport(limit);
        self.tr("cleared to {} airport", "autorizado até {}", &[&l]);
    }

    pub fn hold_short(&mut self, id: &str) {
        let r = self.runway_or_point(id);
        self.tr(
            "hold short of {}",
            if num::runway_parts(id).is_some() {
                "mantenha antes da {}"
            } else {
                "mantenha antes de {}"
            },
            &[&r],
        );
    }

    pub fn cross(&mut self, id: &str) {
        let r = self.runway_or_point(id);
        self.tr("cross {}", "cruze a {}", &[&r]);
    }

    pub fn speed(&mut self, kt: u16) {
        let kt = kt.to_string();
        let kt = Say::new(digits(&kt, self.lang), kt);
        if kt.w == "1" {
            self.tr("speed {} knot", "velocidade {} nó", &[&kt]);
        } else {
            self.tr("speed {} knots", "velocidade {} nós", &[&kt]);
        }
    }

    /// Joins the segments and lists every number, phonetic word and name in both forms.
    pub fn finish(self) -> Rendered {
        let join = |f: fn(&Say) -> &str| {
            let text = self.segments.iter().map(f).collect::<Vec<_>>().join(", ");
            let mut chars = text.chars();
            match chars.next() {
                Some(c) => c.to_uppercase().chain(chars).collect(),
                None => text,
            }
        };
        let spoken: String = join(|s| &s.s);
        let written: String = join(|s| &s.w);
        let mut grounding = Grounding::default();
        for text in [&spoken, &written] {
            for t in lex(text, self.lang, &ParseCtx::default(), false).tokens {
                match t.kind {
                    Kind::Num(n) => {
                        grounding.numbers.insert(n.text());
                    }
                    Kind::Letter(c) => {
                        grounding.words.insert(phonetic(c, self.lang).to_string());
                    }
                    _ => {}
                }
            }
        }
        grounding.names = self.names.into_iter().filter(|n| !n.is_empty()).collect();
        Rendered {
            spoken,
            written,
            grounding,
        }
    }
}

/// Upper-case names from the simulator are said as words; short ones are acronyms.
fn titled(word: &str) -> String {
    let upper = word.chars().all(char::is_uppercase);
    if !upper || word.chars().count() <= 3 || word == "RNAV" {
        return word.to_string();
    }
    let mut chars = word.chars();
    let first = chars.next();
    first
        .into_iter()
        .chain(chars.flat_map(char::to_lowercase))
        .collect()
}

pub fn render(action: &Action, ctx: &RenderCtx) -> Rendered {
    let mut p = Phrase::new(ctx);
    if let Action::Atis(info) = action {
        atis(&mut p, info);
        return p.finish();
    }
    opening(&mut p, action);
    content(&mut p, action);
    p.finish()
}

/// Call sign and, on the first contact, the station.
fn opening(p: &mut Phrase, action: &Action) {
    let cs = p.callsign();
    p.say("{}", &[&cs]);
    if p.ctx.first_contact {
        let st = p.station();
        p.say("{}", &[&st]);
        // A clearance goes without ceremony.
        if !action.is_clearance() && !matches!(action, Action::Handoff { .. }) {
            p.courtesy(["", "hello", "good day"], ["", "olá", "bom dia"]);
        }
    }
}

/// What a controller says beyond the closed set of actions: the end of a clearance and the
/// situation instead of an instruction that no longer holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// Before the take-off roll.
    CancelTakeoff,
    /// The take-off roll has begun.
    StopImmediately,
    /// Not to enter, cross or go on along the runway.
    Hold,
    /// Answer to an emergency on the ground.
    EmergencyOnGround { pan: bool },
    /// The last instruction no longer matters.
    Disregard,
    /// First contact when radar service goes on from another controller.
    Identified,
}

/// `reason` is one of those known in both languages; any other is left out.
pub fn render_notice(notice: Notice, reason: Option<&str>, ctx: &RenderCtx) -> Rendered {
    let mut p = Phrase::new(ctx);
    let cs = p.callsign();
    p.say("{}", &[&cs]);
    match notice {
        Notice::CancelTakeoff => p.tr(
            "hold position, cancel takeoff, I say again, cancel takeoff",
            "mantenha posição, cancele a decolagem, repito, cancele a decolagem",
            &[],
        ),
        Notice::StopImmediately => p.tr(
            "stop immediately, I say again, stop immediately",
            "pare imediatamente, repito, pare imediatamente",
            &[],
        ),
        Notice::Hold => p.tr(
            "hold position, I say again, hold position",
            "mantenha posição, repito, mantenha posição",
            &[],
        ),
        Notice::EmergencyOnGround { pan } => {
            if pan {
                p.tr("roger pan pan", "ciente pan pan", &[]);
            } else {
                p.tr("roger mayday", "ciente mayday", &[]);
            }
            p.tr(
                "hold position, say assistance required",
                "mantenha posição, informe a assistência necessária",
                &[],
            );
        }
        Notice::Disregard => p.tr("disregard", "desconsidere", &[]),
        Notice::Identified if p.faa() => p.say("roger", &[]),
        Notice::Identified => p.tr("identified", "identificado", &[]),
    }
    say_reason(&mut p, reason);
    p.finish()
}

/// `action` with the altimeter setting after it, for one that has no field for it.
pub fn render_with_altimeter(action: &Action, altimeter: Altimeter, ctx: &RenderCtx) -> Rendered {
    let mut p = Phrase::new(ctx);
    opening(&mut p, action);
    content(&mut p, action);
    p.item(&Item::Altimeter(altimeter));
    p.finish()
}

fn content(p: &mut Phrase, action: &Action) {
    let profile = p.ctx.profile;
    let lang = p.lang;
    match action {
        Action::IfrClearance {
            limit,
            sid,
            runway,
            initial_alt_ft,
            squawk,
            dep_freq,
        } => {
            p.limit(limit);
            match sid {
                Some(sid) => {
                    let sid = p.name(sid);
                    p.tr("{} departure", "via saída {}", &[&sid]);
                }
                None => p.tr("as filed", "via plano de voo", &[]),
            }
            if let Some(r) = runway {
                p.item(&Item::Runway(r.clone()));
            }
            climb(p, *initial_alt_ft);
            p.item(&Item::Squawk(*squawk));
            if let Some(f) = dep_freq {
                let f = num::frequency(*f, profile);
                p.tr("departure frequency {}", "frequência da saída {}", &[&f]);
            }
        }
        Action::Pushback { facing_mag } => {
            p.verb(ClearanceVerb::Pushback);
            if let Some(mag) = facing_mag {
                let dir = Say::same(compass(*mag, lang));
                p.tr("facing {}", "de frente para {}", &[&dir]);
            }
        }
        Action::Taxi {
            runway,
            parking,
            vias,
            crossings,
            hold_short,
            altimeter,
            degraded,
        } => {
            let to_hold = taxi_to_hold(p, runway.as_deref(), hold_short.as_deref(), vias);
            if !to_hold {
                if let Some(r) = runway {
                    p.item(&Item::Runway(r.clone()));
                }
                taxi_route(p, vias, parking.as_deref());
            }
            if *degraded {
                p.tr("at your discretion", "a seu critério", &[]);
            }
            for r in crossings {
                p.cross(r);
            }
            if let Some(a) = altimeter {
                p.item(&Item::Altimeter(*a));
            }
            if let Some(h) = hold_short.as_ref().filter(|_| !to_hold) {
                p.hold_short(h);
            }
        }
        Action::CrossRunway { runway } => p.cross(runway),
        Action::HoldPosition => p.tr("hold position", "mantenha posição", &[]),
        Action::TaxiCorrection {
            vias,
            hold_short,
            parking,
        } => {
            p.tr("amended routing", "nova rota", &[]);
            taxi_route(p, vias, parking.as_deref());
            if let Some(h) = hold_short {
                p.hold_short(h);
            }
        }
        Action::LineUp { runway } => runway_clearance(p, runway, ClearanceVerb::LineUp),
        Action::Takeoff { runway, wind } | Action::VfrTakeoff { runway, wind } => {
            say_wind(p, wind);
            runway_clearance(p, runway, ClearanceVerb::Takeoff);
        }
        Action::Land { runway, wind } => {
            say_wind(p, wind);
            runway_clearance(p, runway, ClearanceVerb::Land);
        }
        Action::TouchAndGo { runway, wind } => {
            say_wind(p, wind);
            runway_clearance(p, runway, ClearanceVerb::TouchAndGo);
        }
        Action::ContinueApproach { runway, reason } => {
            p.item(&Item::Runway(runway.clone()));
            p.tr("continue approach", "continue aproximação", &[]);
            say_reason(p, reason.as_deref());
        }
        Action::GoAround { alt_ft, .. } => {
            p.verb(ClearanceVerb::GoAround);
            climb(p, *alt_ft);
        }
        Action::Circuit {
            runway,
            side,
            alt_ft,
        } => {
            let r = p.runway_or_point(runway);
            // The side comes before the runway, so it is never heard as "runway two seven left".
            let side = side_word(*side, lang);
            if p.faa() {
                p.say("make {} traffic {}", &[&side, &r]);
            } else {
                p.tr(
                    "join {} hand circuit {}",
                    "entre no circuito de tráfego pela {} para a {}",
                    &[&side, &r],
                );
            }
            if let Some(alt) = alt_ft {
                p.item(&Item::Altitude(*alt));
            }
        }
        Action::ExitRunway { via } => match via {
            Some(v) => {
                let v = p.vias(std::slice::from_ref(v));
                p.tr("exit runway via {}", "livre a pista via {}", &[&v]);
            }
            None => p.tr(
                "exit runway when able",
                "livre a pista quando possível",
                &[],
            ),
        },
        Action::RadarContact { position } => {
            p.tr("radar contact", "contato radar", &[]);
            free_text(p, Some(position));
        }
        Action::Climb { alt_ft } => climb(p, *alt_ft),
        Action::Descend { alt_ft, altimeter } => {
            descend(p, *alt_ft);
            if let Some(a) = altimeter {
                p.item(&Item::Altimeter(*a));
            }
        }
        Action::Heading { mag, turn } => {
            let h = num::heading(*mag, lang);
            match turn {
                Some(side) => {
                    let side = side_word(*side, lang);
                    p.tr("turn {} heading {}", "curva à {}, proa {}", &[&side, &h]);
                }
                None => p.tr("fly heading {}", "voe proa {}", &[&h]),
            }
        }
        Action::Direct { fix } => {
            let fix = p.name(fix);
            p.tr("proceed direct {}", "voe direto {}", &[&fix]);
        }
        Action::Speed { kt } => p.speed(*kt),
        Action::ResumeNav => p.tr("resume own navigation", "reassuma navegação própria", &[]),
        Action::ClearApproach {
            name,
            runway,
            altimeter,
        } => {
            approach_clearance(p, name, runway);
            if let Some(a) = altimeter {
                p.item(&Item::Altimeter(*a));
            }
            p.tr("report established", "informe estabilizado", &[]);
        }
        Action::AssignStar { name } => {
            let name = p.name(name);
            p.tr("cleared {} arrival", "autorizado chegada {}", &[&name]);
        }
        Action::Atis(info) => atis(p, info),
        Action::Traffic {
            clock,
            nm,
            alt_ft,
            kind,
        } => {
            p.tr("traffic", "tráfego", &[]);
            let clock = Say::new(small(*clock, lang), clock.to_string());
            let nm_say = Say::new(small(*nm, lang), nm.to_string());
            let hours = if clock.w == "1" {
                "{} hora"
            } else {
                "{} horas"
            };
            p.tr("{} o'clock", hours, &[&clock]);
            if *nm == 1 {
                p.tr("{} mile", "{} milha", &[&nm_say]);
            } else {
                p.tr("{} miles", "{} milhas", &[&nm_say]);
            }
            match alt_ft {
                Some(alt) => {
                    let a = p.altitude(*alt);
                    p.say("{}", &[&a]);
                }
                None => p.tr("altitude unknown", "altitude desconhecida", &[]),
            }
            free_text(p, Some(kind));
        }
        Action::WindAndRunway { runway, wind } => {
            if wind.is_none() && runway.is_none() {
                p.tr(
                    "wind and runway not available",
                    "vento e pista não disponíveis",
                    &[],
                );
            }
            say_wind(p, wind);
            if let Some(r) = runway {
                let r = p.runway(r);
                p.tr("runway in use {}", "pista em uso {}", &[&r]);
            }
        }
        Action::ExpectApproach { name, runway } => {
            let name = p.name(&approach_name(name, runway));
            let r = p.runway_or_point(runway);
            if name.s.is_empty() {
                p.tr("expect approach {}", "espere aproximação {}", &[&r]);
            } else {
                p.tr(
                    "expect {} approach {}",
                    "espere aproximação {} {}",
                    &[&name, &r],
                );
            }
        }
        Action::Handoff { name, role, freq } => {
            contact(p, name, Some(*role), *freq);
            p.courtesy(["", "good day", "goodbye"], ["", "bom voo", "até logo"]);
        }
        Action::ReadbackCorrect => p.tr("readback correct", "cotejamento correto", &[]),
        Action::CorrectReadback { items } => {
            p.tr("negative", "negativo", &[]);
            for item in items {
                p.item(item);
            }
        }
        Action::RequestReadback { items } => {
            let mut names: Vec<&str> = Vec::new();
            for item in items {
                let name = item_name(item, lang);
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            let names = Say::same(&names.join(", "));
            p.tr("read back {}", "coteje {}", &[&names]);
        }
        Action::SayAgain => p.tr("say again", "repita", &[]),
        Action::RepeatLast => p.tr("I say again", "vou repetir", &[]),
        Action::Standby => p.tr("standby", "aguarde", &[]),
        Action::Roger => p.tr("roger", "ciente", &[]),
        Action::RadioCheck => {
            let five = Say::new(digits("5", lang), "5");
            p.tr("read you {}", "leio você {}", &[&five]);
        }
        Action::Unable { reason } => {
            p.tr("unable", "impossibilitado", &[]);
            let (en, pt) = match reason {
                UnableReason::NotMyRole => (
                    "not handled on this frequency",
                    "não atendo nesta frequência",
                ),
                UnableReason::NoData => ("information not available", "informação não disponível"),
                UnableReason::RunwayOccupied => ("runway occupied", "pista ocupada"),
                UnableReason::NoFlightPlan => ("no flight plan on file", "sem plano de voo"),
                UnableReason::NotNow => ("not at this time", "não neste momento"),
            };
            p.tr(en, pt, &[]);
        }
        Action::RedirectTo { name, freq } => {
            p.tr("for that request", "para essa solicitação", &[]);
            contact(p, name, None, *freq);
        }
        Action::CheckAltitude { alt_ft } => {
            let a = p.altitude(*alt_ft);
            p.tr("check altitude", "verifique altitude", &[]);
            p.tr("maintain {}", "mantenha {}", &[&a]);
        }
        Action::OffRoute => {
            p.tr("you appear off route", "você parece fora da rota", &[]);
            p.tr("say intentions", "informe intenções", &[]);
        }
        Action::AckEmergency { pan, runway } => {
            if *pan {
                p.tr("roger pan pan", "ciente pan pan", &[]);
            } else {
                p.tr("roger mayday", "ciente mayday", &[]);
            }
            if let Some(r) = runway {
                let r = p.runway_or_point(r);
                p.tr("{} available", "{} disponível", &[&r]);
            }
            p.tr("say intentions", "informe intenções", &[]);
        }
    }
}

pub(crate) fn runway_clearance(p: &mut Phrase, runway: &str, verb: ClearanceVerb) {
    p.item(&Item::Runway(runway.to_string()));
    p.verb(verb);
}

pub(crate) fn climb(p: &mut Phrase, alt_ft: i32) {
    vertical(p, alt_ft, ["climb", "suba"]);
}

pub(crate) fn descend(p: &mut Phrase, alt_ft: i32) {
    vertical(p, alt_ft, ["descend", "desça"]);
}

fn vertical(p: &mut Phrase, alt_ft: i32, [en, pt]: [&str; 2]) {
    let a = p.altitude(alt_ft);
    let (en, pt) = if p.faa() {
        (format!("{en} and maintain {{}}"), String::new())
    } else if a.w.starts_with("FL") {
        (format!("{en} to {{}}"), format!("{pt} para {{}}"))
    } else {
        // The word keeps "to" from being heard as a two.
        (format!("{en} to altitude {{}}"), format!("{pt} para {{}}"))
    };
    p.tr(&en, &pt, &[&a]);
}

/// "taxi to holding point runway 27 via A": the whole way out in the words of ICAO and of Brazil.
/// False when this is another taxi and nothing was said.
pub(crate) fn taxi_to_hold(
    p: &mut Phrase,
    runway: Option<&str>,
    hold: Option<&str>,
    vias: &[String],
) -> bool {
    let Some(r) = runway.filter(|r| hold == Some(*r) && !p.faa()) else {
        return false;
    };
    let r = p.runway_or_point(r);
    if vias.is_empty() {
        p.tr(
            "taxi to holding point {}",
            "taxie até o ponto de espera da {}",
            &[&r],
        );
    } else {
        let v = p.vias(vias);
        p.tr(
            "taxi to holding point {} via {}",
            "taxie até o ponto de espera da {} via {}",
            &[&r, &v],
        );
    }
    true
}

pub(crate) fn approach_clearance(p: &mut Phrase, name: &str, runway: &str) {
    let name = approach_name(name, runway);
    let name = p.name(&name);
    let r = p.runway_or_point(runway);
    if name.s.is_empty() {
        p.tr("cleared approach {}", "autorizado aproximação {}", &[&r]);
    } else {
        p.tr(
            "cleared {} approach {}",
            "autorizado aproximação {} {}",
            &[&name, &r],
        );
    }
}

/// "ILS 27L" for runway 27L is said "ILS approach runway two seven left".
pub(crate) fn approach_name(name: &str, runway: &str) -> String {
    name.split_whitespace()
        .filter(|w| {
            let same =
                num::runway_parts(w).is_some() && num::runway_parts(w) == num::runway_parts(runway);
            !same
                && !matches!(
                    w.to_ascii_lowercase().as_str(),
                    "approach" | "runway" | "rwy"
                )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn taxi_route(p: &mut Phrase, vias: &[String], parking: Option<&str>) {
    if let Some(stand) = parking {
        let stand = p.name(stand);
        p.tr("taxi to stand {}", "taxie para o box {}", &[&stand]);
    } else if vias.is_empty() {
        p.tr("taxi", "taxie", &[]);
    }
    if !vias.is_empty() {
        let v = p.vias(vias);
        if parking.is_some() {
            p.tr("via {}", "via {}", &[&v]);
        } else {
            p.tr("taxi via {}", "taxie via {}", &[&v]);
        }
    }
}

fn contact(p: &mut Phrase, name: &str, role: Option<Role>, freq: atc_contracts::sim::Hz) {
    let name = p.name(&name_for(name, role, p.lang));
    let f = num::frequency(freq, p.ctx.profile);
    p.tr("contact {} {}", "chame {} em {}", &[&name, &f]);
}

fn say_wind(p: &mut Phrase, wind: &Option<atc_contracts::atc::Wind>) {
    if let Some(w) = wind {
        let w = num::wind(*w, p.ctx.profile);
        p.say("{}", &[&w]);
    }
}

pub(crate) fn free_text(p: &mut Phrase, text: Option<&str>) {
    if let Some(text) = text.filter(|t| !t.trim().is_empty()) {
        let text = p.name(text);
        p.say("{}", &[&text]);
    }
}

/// Reasons the engine gives, in both languages. Any other text is left out: its language is unknown.
const REASONS: &[(&str, &str)] = &[
    ("traffic on the runway", "tráfego na pista"),
    ("traffic on final", "tráfego na final"),
    ("traffic departing", "tráfego decolando"),
    (
        "traffic on the crossing runway",
        "tráfego na pista transversal",
    ),
    ("runway change", "mudança de pista"),
    ("wrong runway", "pista errada"),
];

fn say_reason(p: &mut Phrase, reason: Option<&str>) {
    let known = REASONS
        .iter()
        .find(|(en, pt)| reason.is_some_and(|r| r.trim() == *en || r.trim() == *pt));
    if let Some((en, pt)) = known {
        p.tr(en, pt, &[]);
    }
}

fn atis(p: &mut Phrase, info: &AtisInfo) {
    let lang = p.lang;
    let airport = p.airport(&info.airport);
    let letter = Say::new(
        phonetic(info.letter, lang),
        info.letter.to_ascii_uppercase().to_string(),
    );
    p.tr(
        "{} information {}",
        "{} informação {}",
        &[&airport, &letter],
    );
    if let Some(r) = &info.runway {
        let r = p.runway(r);
        p.tr("runway in use {}", "pista em uso {}", &[&r]);
    }
    if info.calm {
        p.tr("wind calm", "vento calmo", &[]);
    } else {
        say_wind(p, &info.wind);
    }
    if let Some(m) = info.visibility_m {
        visibility(p, m);
    }
    if info.precipitation == Some(true) {
        p.tr("precipitation", "precipitação", &[]);
    }
    if let Some(t) = info.temp_c {
        let n = t.unsigned_abs().to_string();
        let mut say = Say::new(digits(&n, lang), n);
        if t < 0 {
            let minus = if p.en() { "minus" } else { "menos" };
            say = Say::new(format!("{minus} {}", say.s), format!("{minus} {}", say.w));
        }
        p.tr("temperature {}", "temperatura {}", &[&say]);
    }
    if let Some(a) = info.altimeter {
        p.item(&Item::Altimeter(a));
    }
    p.tr(
        "advise on initial contact you have information {}",
        "informe no primeiro contato que recebeu informação {}",
        &[&letter],
    );
}

fn visibility(p: &mut Phrase, m: u32) {
    let lang = p.lang;
    let count = |n: u32| Say::new(small(n as u8, lang), n.to_string());
    if p.faa() && m >= 1609 {
        // Rounded down: never report better visibility than there is.
        let miles = (m / 1609).min(10);
        let unit = if miles == 1 { "mile" } else { "miles" };
        p.say(&format!("visibility {{}} statute {unit}"), &[&count(miles)]);
    } else if m >= 5000 {
        p.tr(
            "visibility {} kilometres",
            "visibilidade {} quilômetros",
            &[&count((m / 1000).min(10))],
        );
    } else {
        let m = m / 50 * 50;
        let say = Say::new(num::quantity(m, lang), m.to_string());
        p.tr("visibility {} metres", "visibilidade {} metros", &[&say]);
    }
}

fn side_word(side: Side, lang: Lang) -> Say {
    Say::same(match (side, lang) {
        (Side::Left, Lang::En) => "left",
        (Side::Right, Lang::En) => "right",
        (Side::Left, Lang::Pt) => "esquerda",
        (Side::Right, Lang::Pt) => "direita",
    })
}

fn compass(mag: u16, lang: Lang) -> &'static str {
    const EN: [&str; 8] = [
        "north",
        "northeast",
        "east",
        "southeast",
        "south",
        "southwest",
        "west",
        "northwest",
    ];
    const PT: [&str; 8] = [
        "norte", "nordeste", "leste", "sudeste", "sul", "sudoeste", "oeste", "noroeste",
    ];
    let i = usize::from((mag % 360 + 22) / 45 % 8);
    match lang {
        Lang::En => EN[i],
        Lang::Pt => PT[i],
    }
}

/// Clock positions and miles are said as plain numbers ("twelve o'clock").
fn small(n: u8, lang: Lang) -> String {
    match (n, lang) {
        (10, Lang::En) => "ten".into(),
        (11, Lang::En) => "eleven".into(),
        (12, Lang::En) => "twelve".into(),
        (1, Lang::Pt) => "uma".into(),
        (2, Lang::Pt) => "duas".into(),
        (6, Lang::Pt) => "seis".into(),
        (10, Lang::Pt) => "dez".into(),
        (11, Lang::Pt) => "onze".into(),
        (12, Lang::Pt) => "doze".into(),
        _ => digits(&n.to_string(), lang),
    }
}

fn item_name(item: &Item, lang: Lang) -> &'static str {
    let (en, pt) = match item {
        Item::Runway(_) => ("runway", "pista"),
        Item::HoldShort(_) => ("holding point", "ponto de espera"),
        Item::CrossRunway(_) => ("runway crossing", "cruzamento de pista"),
        Item::Altitude(_) => ("altitude", "altitude"),
        Item::Heading(_) => ("heading", "proa"),
        Item::Speed(_) => ("speed", "velocidade"),
        Item::Squawk(_) => ("squawk", "código transponder"),
        Item::Frequency(_) => ("frequency", "frequência"),
        Item::Limit(_) => ("clearance limit", "limite da autorização"),
        Item::Via(_) => ("taxi route", "rota de táxi"),
        Item::Clearance(_) => ("clearance", "autorização"),
        Item::Altimeter(_) => ("altimeter setting", "ajuste de altímetro"),
    };
    match lang {
        Lang::En => en,
        Lang::Pt => pt,
    }
}

/// "runway two seven left"; empty when `id` is not a runway number.
pub(crate) fn spoken_runway(id: &str, profile: Profile) -> String {
    let lang = profile.lang();
    let Some((n, side)) = num::runway_parts(id) else {
        return String::new();
    };
    let number = match profile {
        Profile::FaaEn => n.to_string(),
        Profile::IcaoEn | Profile::DeceaPt => format!("{n:02}"),
    };
    let (word, sides) = match lang {
        Lang::En => ("runway", ["left", "right", "center"]),
        Lang::Pt => ("pista", ["esquerda", "direita", "centro"]),
    };
    let side = match side {
        Some('L') => format!(" {}", sides[0]),
        Some('R') => format!(" {}", sides[1]),
        Some(_) => format!(" {}", sides[2]),
        None => String::new(),
    };
    format!("{word} {}{side}", digits(&number, lang))
}
