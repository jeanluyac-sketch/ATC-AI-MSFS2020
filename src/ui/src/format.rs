//! Model values as the text shown in the window.

use atc_contracts::atc::{Phase, Role, Speaker};
use atc_contracts::sim::Hz;
use atc_contracts::ui::{AiStatus, Conn, PttBinding, VoiceStatus};

pub fn freq(hz: Hz) -> String {
    let khz = (hz + 500) / 1000;
    format!("{}.{:03}", khz / 1000, khz % 1000)
}

/// Typed COM frequency: "121.9", "121,900" or "121900"; "118.02" means 118.025.
pub fn parse_freq(text: &str) -> Option<Hz> {
    let text = text.trim().replace(',', ".");
    let (mhz, dec) = text
        .split_once('.')
        .or_else(|| text.split_at_checked(3))
        .unwrap_or((&text, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if mhz.len() != 3 || dec.len() > 3 || !digits(mhz) || !digits(dec) {
        return None;
    }
    let mut dec = dec.to_string();
    if dec.len() == 2 && dec.ends_with(['2', '7']) {
        dec.push('5');
    }
    let khz: u32 = format!("{mhz}{dec:0<3}").parse().ok()?;
    // 25 kHz channels and the 8.33 kHz channel names between them.
    ((118_000..=136_990).contains(&khz) && khz % 25 <= 15 && khz % 5 == 0).then_some(khz * 1000)
}

pub fn time(t: f64) -> String {
    let s = t.max(0.0) as u64;
    match s / 3600 {
        0 => format!("{:02}:{:02}", s / 60, s % 60),
        h => format!("{h}:{:02}:{:02}", s / 60 % 60, s % 60),
    }
}

/// Whole number with a dot every three digits, as written in Brazil.
pub fn thousands(n: f64) -> String {
    let n = n.round() as i64;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::from(if n < 0 { "-" } else { "" });
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Heading from 001 to 360.
pub fn heading(deg: f64) -> String {
    let h = deg.round().rem_euclid(360.0) as u32;
    format!("{:03}°", if h == 0 { 360 } else { h })
}

pub fn phase(p: Phase) -> &'static str {
    match p {
        Phase::Initializing => "Preparando",
        Phase::Parked => "Estacionado",
        Phase::ClearanceDelivered => "Voo autorizado, no portão",
        Phase::Pushback => "Sendo empurrado do portão",
        Phase::TaxiOut => "Táxi para decolagem",
        Phase::HoldingShort => "Esperando antes da pista",
        Phase::LinedUp => "Alinhado na pista",
        Phase::TakeoffRoll => "Decolando",
        Phase::RejectedTakeoff => "Decolagem interrompida",
        Phase::InitialClimb => "Subida inicial",
        Phase::Departure => "Saída",
        Phase::Enroute => "Em rota",
        Phase::Descent => "Descida",
        Phase::Approach => "Aproximação",
        Phase::Pattern => "Circuito de tráfego",
        Phase::Final => "Reta final",
        Phase::GoAround => "Arremetida",
        Phase::Landing => "Pousando",
        Phase::RunwayExit => "Saindo da pista",
        Phase::TaxiIn => "Táxi para o portão",
    }
}

/// Position on the nine-step progress bar of the flight, -1 before it starts.
pub fn step(p: Phase) -> i32 {
    match p {
        Phase::Initializing => -1,
        Phase::Parked | Phase::ClearanceDelivered => 0,
        Phase::Pushback | Phase::TaxiOut | Phase::HoldingShort => 1,
        Phase::LinedUp | Phase::TakeoffRoll | Phase::RejectedTakeoff => 2,
        Phase::InitialClimb | Phase::Departure => 3,
        Phase::Enroute => 4,
        Phase::Descent => 5,
        Phase::Approach | Phase::Pattern | Phase::Final | Phase::GoAround => 6,
        Phase::Landing => 7,
        Phase::RunwayExit | Phase::TaxiIn => 8,
    }
}

pub fn role(r: Role) -> &'static str {
    match r {
        Role::Atis => "ATIS",
        Role::Awos => "AWOS",
        Role::Clearance => "CLR",
        Role::Apron => "APN",
        Role::Ground => "GND",
        Role::Tower => "TWR",
        Role::Departure => "DEP",
        Role::Approach => "APP",
        Role::Center => "CTR",
        Role::Fss => "FSS",
        Role::Unicom | Role::Ctaf | Role::Multicom => "TFC",
    }
}

/// Role read from a station name, for strips of stations no longer in the model.
pub fn role_from_name(name: &str) -> &'static str {
    let name = name.to_lowercase();
    let known: [(&[&str], Role); 7] = [
        (&["atis"], Role::Atis),
        (
            &["clearance", "delivery", "tráfego", "autoriza"],
            Role::Clearance,
        ),
        (&["ground", "solo"], Role::Ground),
        (&["tower", "torre"], Role::Tower),
        (&["departure", "saída"], Role::Departure),
        (&["approach", "aproximação", "controle"], Role::Approach),
        (&["center", "centre", "centro"], Role::Center),
    ];
    known
        .iter()
        .find(|(words, _)| words.iter().any(|w| name.contains(w)))
        .map_or("ATC", |(_, r)| role(*r))
}

pub fn conn(c: &Conn) -> (i32, String) {
    match c {
        Conn::Idle => (0, "Sem ligação".into()),
        Conn::Connecting => (1, "Ligando ao simulador…".into()),
        Conn::Connected { sim } => (2, format!("Ligado: {sim}")),
        Conn::Lost { reason } => (3, format!("Ligação perdida: {reason}")),
    }
}

pub fn voice(v: &VoiceStatus) -> String {
    match v {
        VoiceStatus::Idle => "Voz: em descanso".into(),
        VoiceStatus::Loading => "Voz: carregando…".into(),
        VoiceStatus::Ready => "Voz: pronta".into(),
        VoiceStatus::Listening => "Voz: ouvindo você…".into(),
        VoiceStatus::Transcribing => "Voz: entendendo o que você disse…".into(),
        VoiceStatus::Speaking => "Voz: falando".into(),
        VoiceStatus::Unavailable(why) => format!("Voz indisponível: {why}"),
    }
}

pub fn ai(a: &AiStatus) -> String {
    match a {
        AiStatus::Off => "IA: desligada".into(),
        AiStatus::Ready => "IA: pronta".into(),
        AiStatus::Thinking => "IA: pensando…".into(),
        AiStatus::Unavailable(why) => format!("IA indisponível: {why}"),
    }
}

/// Kind (colour in the window) and label of whoever spoke.
pub fn speaker(s: &Speaker) -> (i32, String) {
    match s {
        Speaker::Pilot => (0, "Você".into()),
        Speaker::Atc { station } => (1, station.clone()),
        Speaker::Pm => (2, "Copiloto, no rádio".into()),
        Speaker::Intercom => (3, "Interfone".into()),
        Speaker::System => (4, "Sistema".into()),
    }
}

/// Text of each special key in Slint, its Windows virtual key and its name.
const KEYS: [(char, u16, &str); 21] = [
    ('\u{0010}', 0xA0, "Shift esquerdo"),
    ('\u{0015}', 0xA1, "Shift direito"),
    ('\u{0011}', 0xA2, "Ctrl esquerdo"),
    ('\u{0016}', 0xA3, "Ctrl direito"),
    ('\u{0012}', 0xA4, "Alt"),
    ('\u{0013}', 0xA5, "Alt Gr"),
    (' ', 0x20, "Espaço"),
    ('\t', 0x09, "Tab"),
    ('\u{0014}', 0x14, "Caps Lock"),
    ('\u{F700}', 0x26, "Seta para cima"),
    ('\u{F701}', 0x28, "Seta para baixo"),
    ('\u{F702}', 0x25, "Seta para a esquerda"),
    ('\u{F703}', 0x27, "Seta para a direita"),
    ('\u{F727}', 0x2D, "Insert"),
    ('\u{007f}', 0x2E, "Delete"),
    ('\u{F729}', 0x24, "Home"),
    ('\u{F72B}', 0x23, "End"),
    ('\u{F72C}', 0x21, "Page Up"),
    ('\u{F72D}', 0x22, "Page Down"),
    ('\u{F72F}', 0x91, "Scroll Lock"),
    ('\u{F730}', 0x13, "Pause"),
];

/// Windows virtual key of a key event of Slint; `None` for keys that depend on the keyboard layout.
pub fn virtual_key(text: &str) -> Option<u16> {
    let c = text.chars().next()?;
    match c {
        'a'..='z' | 'A'..='Z' | '0'..='9' => Some(c.to_ascii_uppercase() as u16),
        '\u{F704}'..='\u{F71B}' => Some(0x70 + (c as u32 - 0xF704) as u16),
        _ => KEYS.iter().find(|k| k.0 == c).map(|k| k.1),
    }
}

pub fn binding(b: PttBinding) -> String {
    match b {
        PttBinding::Joy { device, button } => format!("Joystick {device}, botão {button}"),
        PttBinding::Key(vk) => match vk {
            0x30..=0x39 | 0x41..=0x5A => format!("Tecla {}", vk as u8 as char),
            0x70..=0x87 => format!("F{}", vk - 0x6F),
            _ => KEYS
                .iter()
                .find(|k| k.1 == vk)
                .map_or(format!("Tecla nº {vk}"), |k| k.2.into()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frequencies() {
        assert_eq!(freq(121_900_000), "121.900");
        assert_eq!(freq(118_005_000), "118.005");
        for (typed, hz) in [
            ("121.9", 121_900_000),
            ("121,900", 121_900_000),
            ("121900", 121_900_000),
            ("118.02", 118_025_000),
            (" 132.005 ", 132_005_000),
        ] {
            assert_eq!(parse_freq(typed), Some(hz), "{typed}");
        }
        for typed in [
            "", "12", "108.5", "137.0", "121.920", "121.9000", "12a.900", "ção",
        ] {
            assert_eq!(parse_freq(typed), None, "{typed}");
        }
    }

    #[test]
    fn numbers_and_time() {
        assert_eq!(time(65.9), "01:05");
        assert_eq!(time(3723.0), "1:02:03");
        assert_eq!(thousands(35000.0), "35.000");
        assert_eq!(thousands(-1234567.0), "-1.234.567");
        assert_eq!(thousands(900.0), "900");
        assert_eq!(heading(359.7), "360°");
        assert_eq!(heading(7.0), "007°");
    }

    #[test]
    fn phases_and_roles() {
        assert_eq!(phase(Phase::TaxiOut), "Táxi para decolagem");
        assert_eq!(step(Phase::TaxiIn), 8);
        assert_eq!(role_from_name("Aurora Ground"), "GND");
        assert_eq!(role_from_name("Torre Aurora"), "TWR");
    }

    #[test]
    fn keys() {
        assert_eq!(virtual_key("\u{0016}"), Some(0xA3));
        assert_eq!(virtual_key("\u{F70F}"), Some(0x7B));
        assert_eq!(binding(PttBinding::Key(0x7B)), "F12");
        assert_eq!(binding(PttBinding::Key(0xA3)), "Ctrl direito");
        assert_eq!(virtual_key("ç"), None);
    }
}
