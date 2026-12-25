//! The next step: one sentence that tells the pilot what to do now, and the button that does it.

use atc_contracts::atc::{Phase, Speaker};
use atc_contracts::guard::SimCommand;
use atc_contracts::ui::{Conn, ItemCheck, PttKind, StripState, UiCommand, UiModel, UiStation};

use crate::format;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Step {
    pub title: String,
    pub detail: String,
    /// A word of aviation in the sentence, explained.
    pub note: &'static str,
    /// Text of the button and what it sends.
    pub button: Option<(&'static str, UiCommand)>,
    /// Second button; without a command it opens the start page.
    pub other: Option<(&'static str, Option<UiCommand>)>,
}

fn step(title: impl Into<String>, detail: impl Into<String>) -> Step {
    Step {
        title: title.into(),
        detail: detail.into(),
        ..Step::default()
    }
}

impl Step {
    fn with(mut self, label: &'static str, command: UiCommand) -> Self {
        self.button = Some((label, command));
        self
    }

    fn or(mut self, label: &'static str, command: Option<UiCommand>) -> Self {
        self.other = Some((label, command));
        self
    }

    /// The demonstration can run faster while the pilot only watches.
    fn faster(self, m: &UiModel) -> Self {
        if m.demo && m.time_scale < FAST {
            self.with("Acelerar o tempo", UiCommand::SetTimeScale(FAST))
        } else {
            self
        }
    }
}

/// Clock of the demonstration while there is nothing to do.
const FAST: f64 = 15.0;

/// Radio that transmits, or the first one.
pub fn com(m: &UiModel) -> u8 {
    let first = m.radios.first().map(|r| r.index);
    m.transmitter.or(first).unwrap_or(1)
}

/// The copilot makes every call in the demonstration at this level.
fn copilot_flies(m: &UiModel) -> bool {
    m.demo && m.pm_level >= 3
}

pub fn next(m: &UiModel) -> Step {
    if m.stopped {
        return step(
            "Tudo parado",
            "Aperte Retomar para voltar a falar e a mexer nos rádios.",
        )
        .with("Retomar", UiCommand::Resume);
    }
    match &m.conn {
        Conn::Connected { .. } => {}
        Conn::Idle => {
            return step(
                "Conecte o simulador",
                "Ou volte à tela inicial para ver a demonstração.",
            )
            .with("Conectar", UiCommand::UseMsfs);
        }
        Conn::Connecting => {
            return step("Abra um voo no MSFS 2020", "Procurando o simulador…")
                .or("Voltar ao início", None);
        }
        Conn::Lost { .. } => {
            return step("Ligue de novo ao simulador", "A ligação caiu.")
                .with("Ligar de novo", UiCommand::UseMsfs)
                .or("Voltar ao início", None);
        }
    }
    if ended(m) {
        let again = if m.demo {
            UiCommand::StartDemo
        } else {
            UiCommand::UseMsfs
        };
        return step("Fim do voo", "Você chegou ao portão. Bom trabalho!")
            .with("Voar de novo", again)
            .or("Voltar ao início", None);
    }
    if let Some(p) = m.proposals.first() {
        return Step {
            note: match p.cmd {
                SimCommand::SetSquawk { .. } => TRANSPONDER,
                _ => "",
            },
            ..step(
                question(&p.cmd, m),
                "O copiloto propõe. Só muda no avião se você aceitar.",
            )
            .with("Aceitar", UiCommand::Approve(p.id))
            .or("Recusar", Some(UiCommand::Reject(p.id)))
        };
    }
    let com = com(m);
    let radio = m.radios.iter().find(|r| r.index == com);
    if radio.is_some_and(|r| matches!(r.status, UiStation::Ambiguous(_))) {
        return step(
            format!("Escolha com quem falar no COM{com}"),
            "Mais de uma estação usa essa frequência.",
        );
    }
    if copilot_flies(m) {
        return step(
            "Acompanhe: o copiloto faz as chamadas",
            format!(
                "{} Para falar você mesmo, mude o nível do copiloto em Configurações.",
                happening(m)
            ),
        )
        .faster(m);
    }
    let tune = tune(m, com);
    // A transfer already read back: the old controller has nothing else to hear.
    if tune.is_some() && answered(m) {
        return tune.unwrap_or_default();
    }
    if let Some(cue) = m.cues.iter().find(|c| c.primary) {
        let text = UiCommand::SendText {
            kind: PttKind::Radio,
            text: cue.say.clone(),
        };
        return Step {
            note: explain(&format!("{} {}", cue.title, cue.say)),
            ..step(order(&cue.title), format!("“{}”", cue.say)).with("Dizer isto", text)
        };
    }
    let squawk = m.aircraft.as_ref().and_then(|a| a.squawk);
    if let (Some(asked), Some(now)) = (m.assigned_squawk, squawk)
        && asked != now
    {
        return step(
            format!("Ajuste o transponder para {asked:04}"),
            "É o código que identifica você no radar do controlador.",
        )
        .with("Ajustar", UiCommand::SetSquawk(asked));
    }
    if let Some(tune) = tune {
        return tune;
    }
    step("Aguarde o controlador", happening(m)).faster(m)
}

/// The station that takes care of the flight is not the one this radio talks to.
fn tune(m: &UiModel, com: u8) -> Option<Step> {
    let s = m.expected.as_ref()?;
    let on = |index| {
        m.radios
            .iter()
            .any(|r| r.index == index && r.active == s.freq)
    };
    if on(com) {
        return None;
    }
    let title = |verb: &str| format!("{verb} {} ({})", s.name, format::freq(s.freq));
    if let Some(r) = m.radios.iter().find(|r| r.active == s.freq) {
        let there = format!("A frequência já está no COM{}.", r.index);
        return Some(
            step(title("Fale com"), there)
                .with("Falar neste", UiCommand::SelectTransmitter { com: r.index }),
        );
    }
    let order = UiCommand::Tune {
        com,
        hz: s.freq,
        active: true,
    };
    Some(step(title("Sintonize"), "É quem cuida de você agora.").with("Sintonizar", order))
}

/// The last word on the radio is ours and no strip waits for a readback.
fn answered(m: &UiModel) -> bool {
    let last = m.log.iter().rev().find_map(|l| match l.speaker {
        Speaker::Pilot | Speaker::Pm => Some(true),
        Speaker::Atc { .. } => Some(false),
        Speaker::Intercom | Speaker::System => None,
    });
    let waits = |s: &atc_contracts::ui::Strip| {
        let open = |c| matches!(c, ItemCheck::Pending | ItemCheck::Wrong);
        s.state == StripState::Pending && s.items.iter().any(|i| open(i.check))
    };
    last == Some(true) && !m.strips.iter().any(waits)
}

/// Parked after a landing.
fn ended(m: &UiModel) -> bool {
    m.phase == Phase::Parked && m.strips.iter().any(|s| s.title == "Pouso")
}

/// What a proposal changes in the aircraft.
fn question(cmd: &SimCommand, m: &UiModel) -> String {
    let named = |hz: u32| {
        let known = [&m.expected, &m.active].into_iter().flatten();
        let name = known.into_iter().find(|s| s.freq == hz).map(|s| &s.name);
        let name = name.map(|n| format!(" ({n})")).unwrap_or_default();
        format!("{}{name}", format::freq(hz))
    };
    match *cmd {
        SimCommand::SetActive { com, hz } => format!("Pôr {} no COM{com}?", named(hz)),
        SimCommand::SetStandby { com, hz } => {
            format!("Pôr {} na espera do COM{com}?", named(hz))
        }
        SimCommand::Swap { com } => match m.radios.iter().find(|r| r.index == com) {
            Some(r) => format!("Trocar o COM{com} para {}?", named(r.standby)),
            None => format!("Trocar ativa e espera do COM{com}?"),
        },
        SimCommand::SelectTransmitter { com } => format!("Passar a falar pelo COM{com}?"),
        SimCommand::SetSquawk { code } => format!("Pôr {code:04} no transponder?"),
        SimCommand::Ident => "Apertar o botão de identificação do transponder?".into(),
    }
}

/// What the flight is doing while nobody talks.
fn happening(m: &UiModel) -> String {
    let left = m.aircraft.as_ref().and_then(|a| a.dest_nm);
    let going = |verb: &str| match (&m.plan.destination, left) {
        (Some(to), Some(nm)) => {
            let nm = nm.round();
            let miles = if nm == 1.0 {
                "falta 1 milha"
            } else {
                "faltam {} milhas"
            };
            let miles = miles.replace("{}", &format::thousands(nm));
            format!("{verb} para {to}, {miles}.")
        }
        _ => format!("{verb}. Siga voando como foi autorizado."),
    };
    match m.phase {
        Phase::Initializing => "Preparando o voo.".into(),
        Phase::Parked | Phase::ClearanceDelivered => "O avião está parado no portão.".into(),
        Phase::Pushback => "O trator está empurrando o avião para fora do portão.".into(),
        Phase::TaxiOut => "Siga pelo caminho azul do mapa até antes da pista.".into(),
        Phase::HoldingShort => "Fique parado antes da pista até ser autorizado.".into(),
        Phase::LinedUp => "Na pista, à espera da autorização para decolar.".into(),
        Phase::TakeoffRoll => "Decolando.".into(),
        Phase::RejectedTakeoff => "A decolagem foi interrompida.".into(),
        Phase::InitialClimb | Phase::Departure => going("Subindo e voando"),
        Phase::Enroute => going("Voando"),
        Phase::Descent => going("Descendo"),
        Phase::Approach | Phase::Pattern | Phase::Final => going("Chegando"),
        Phase::GoAround => "Arremetendo: subindo para tentar o pouso de novo.".into(),
        Phase::Landing => "Pousando.".into(),
        Phase::RunwayExit => "Saia da pista pela próxima via.".into(),
        Phase::TaxiIn => "Siga pelo caminho azul do mapa até o portão.".into(),
    }
}

const TRANSPONDER: &str =
    "Transponder: o código de 4 números que mostra ao controlador quem é você no radar.";

/// The first word of aviation found in a text, explained for who never flew.
pub fn explain(text: &str) -> &'static str {
    let text = text.to_lowercase();
    let words: [(&[&str], &str); 9] = [
        (
            &["pushback", "push back"],
            "Pushback: um trator empurra o avião para trás, para fora do portão.",
        ),
        (
            &["ils"],
            "ILS: sinais de rádio da pista que guiam o avião até o pouso.",
        ),
        (&["transponder", "squawk"], TRANSPONDER),
        (
            &["proa", "heading"],
            "Proa: a direção do nariz do avião, em graus. 360 é o norte e 090 é o leste.",
        ),
        (
            &["qnh", "altimeter", "ajuste"],
            "QNH: a pressão do ar, que se põe no altímetro para a altitude ficar certa.",
        ),
        (
            &["táxi", "taxi", "taxie"],
            "Táxi: andar com o avião no chão, pelas vias marcadas com letras.",
        ),
        (
            &["ifr"],
            "IFR: voo guiado pelos instrumentos e pelos controladores.",
        ),
        (
            &["arremeter", "arremetida"],
            "Arremeter: desistir do pouso e subir de novo.",
        ),
        (
            &["final", "established"],
            "Final: o trecho reto que leva à pista, já alinhado com ela.",
        ),
    ];
    let has = |word: &str| {
        text.match_indices(word).any(|(at, _)| {
            let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
            edge(text[..at].chars().next_back()) && edge(text[at + word.len()..].chars().next())
        })
    };
    words
        .iter()
        .find(|(keys, _)| keys.iter().any(|k| has(k)))
        .map_or("", |w| w.1)
}

/// "Pedir táxi" becomes "Peça táxi": the cards name an action, the next step gives an order.
fn order(title: &str) -> String {
    match title {
        "Cotejar" => return "Repita a instrução".into(),
        "Pedir táxi" => return "Peça o táxi".into(),
        "Pronto para decolar" => return "Diga que está pronto para decolar".into(),
        "Primeira chamada" => return "Chame o controlador".into(),
        _ => {}
    }
    let verbs = [
        ("Pedir ", "Peça "),
        ("Informar ", "Informe "),
        ("Declarar ", "Declare "),
        ("Repetir ", "Repita "),
        ("Testar ", "Teste "),
    ];
    verbs
        .iter()
        .find_map(|(from, to)| Some(format!("{to}{}", title.strip_prefix(from)?)))
        .unwrap_or_else(|| title.into())
}

#[cfg(test)]
mod tests {
    use atc_contracts::atc::{Role, Station};
    use atc_contracts::geo::LatLon;
    use atc_contracts::ui::{Cue, Proposal, Strip, UiRadio};

    use super::*;

    /// Two radios, neither on the expected station.
    fn flying() -> UiModel {
        let radio = |index, active| UiRadio {
            index,
            active,
            standby: 118_000_000,
            station: None,
            status: UiStation::Unknown,
        };
        let expected = Station {
            id: "ZZAA:CLR".into(),
            airport: "ZZAA".into(),
            role: Role::Clearance,
            freq: 121_700_000,
            name: "Aurora Clearance".into(),
            pos: LatLon { lat: 0.0, lon: 0.0 },
            elev_ft: 0.0,
            role_by_name: false,
        };
        UiModel {
            conn: Conn::Connected { sim: "MSFS".into() },
            radios: vec![radio(1, 122_800_000), radio(2, 121_500_000)],
            expected: Some(expected),
            ..UiModel::default()
        }
    }

    #[test]
    fn there_is_always_a_next_step() {
        let mut m = UiModel::default();
        assert_eq!(next(&m).button, Some(("Conectar", UiCommand::UseMsfs)));
        m.conn = Conn::Connected { sim: "MSFS".into() };
        assert_eq!(next(&m).title, "Aguarde o controlador");

        m = flying();
        let tune = next(&m);
        assert_eq!(tune.title, "Sintonize Aurora Clearance (121.700)");
        let order = UiCommand::Tune {
            com: 1,
            hz: 121_700_000,
            active: true,
        };
        assert_eq!(tune.button, Some(("Sintonizar", order)));

        // Tuned on the other radio: talk there.
        m.radios[1].active = 121_700_000;
        let there = UiCommand::SelectTransmitter { com: 2 };
        assert_eq!(next(&m).button, Some(("Falar neste", there)));

        m.cues = vec![Cue {
            title: "Cotejar".into(),
            say: "Cleared to ZZBB".into(),
            primary: true,
        }];
        assert_eq!(next(&m).title, "Repita a instrução");
        m.demo = true;
        m.pm_level = 3;
        assert!(next(&m).title.starts_with("Acompanhe"));
        m.stopped = true;
        assert_eq!(next(&m).button, Some(("Retomar", UiCommand::Resume)));
    }

    #[test]
    fn transfer_comes_before_repeating_once_read_back() {
        let line = |speaker| atc_contracts::atc::LogLine {
            t: 0.0,
            speaker,
            freq: None,
            text: String::new(),
        };
        let mut m = flying();
        m.cues = vec![Cue {
            title: "Cotejar".into(),
            say: "121.700".into(),
            primary: true,
        }];
        m.log = vec![line(Speaker::Atc {
            station: "Aurora Ground".into(),
        })];
        assert_eq!(next(&m).title, "Repita a instrução");
        m.log.push(line(Speaker::Pilot));
        assert!(next(&m).title.starts_with("Sintonize"));
    }

    #[test]
    fn a_proposal_says_what_changes_and_can_be_refused() {
        let mut m = flying();
        m.proposals = vec![Proposal {
            id: 7,
            cmd: SimCommand::SetSquawk { code: 5767 },
            text: "x".into(),
            expires: 30.0,
        }];
        let s = next(&m);
        assert_eq!(s.title, "Pôr 5767 no transponder?");
        assert_eq!(s.other, Some(("Recusar", Some(UiCommand::Reject(7)))));
        let hz = 121_700_000;
        let ask = question(&SimCommand::SetActive { com: 1, hz }, &m);
        assert_eq!(ask, "Pôr 121.700 (Aurora Clearance) no COM1?");
    }

    #[test]
    fn the_end_of_the_flight_has_a_way_out() {
        let mut m = flying();
        m.demo = true;
        m.phase = Phase::Parked;
        m.strips = vec![Strip {
            station: "Torre Aurora".into(),
            title: "Pouso".into(),
            items: vec![],
            state: StripState::Done,
        }];
        let s = next(&m);
        assert_eq!(s.title, "Fim do voo");
        assert_eq!(s.button, Some(("Voar de novo", UiCommand::StartDemo)));
        assert_eq!(s.other, Some(("Voltar ao início", None)));
    }

    #[test]
    fn words_of_aviation_are_explained() {
        assert!(explain("Pedir pushback").starts_with("Pushback"));
        assert!(explain("fly heading 120").starts_with("Proa"));
        // Only whole words.
        assert_eq!(explain("detaILS"), "");
    }

    #[test]
    fn cue_titles_become_orders() {
        assert_eq!(order("Pedir descida"), "Peça descida");
        assert_eq!(order("Informar pista livre"), "Informe pista livre");
        assert_eq!(order("Outra coisa"), "Outra coisa");
    }
}
