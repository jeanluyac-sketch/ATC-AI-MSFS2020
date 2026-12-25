//! The next step: one sentence that tells the pilot what to do now, and the button that does it.

use atc_contracts::ui::{Conn, UiCommand, UiModel, UiStation};

use crate::format;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Step {
    pub title: String,
    pub detail: String,
    /// Text of the button and what it sends.
    pub button: Option<(&'static str, UiCommand)>,
}

fn step(title: impl Into<String>, detail: impl Into<String>) -> Step {
    Step {
        title: title.into(),
        detail: detail.into(),
        button: None,
    }
}

impl Step {
    fn with(mut self, label: &'static str, command: UiCommand) -> Self {
        self.button = Some((label, command));
        self
    }
}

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
            return step("Abra um voo no MSFS 2020", "Procurando o simulador…");
        }
        Conn::Lost { .. } => {
            return step("Ligue de novo ao simulador", "A ligação caiu.")
                .with("Ligar de novo", UiCommand::UseMsfs);
        }
    }
    if let Some(p) = m.proposals.first() {
        return step("Responda ao copiloto", p.text.as_str())
            .with("Aceitar", UiCommand::Approve(p.id));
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
            "Para falar você mesmo, mude o nível do copiloto em Configurações.",
        );
    }
    if let Some(cue) = m.cues.iter().find(|c| c.primary) {
        let text = UiCommand::SendText {
            kind: atc_contracts::ui::PttKind::Radio,
            text: cue.say.clone(),
        };
        return step(order(&cue.title), format!("“{}”", cue.say)).with("Dizer isto", text);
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
    if let Some(s) = &m.expected
        && radio.is_none_or(|r| r.active != s.freq)
    {
        let title = |verb: &str| format!("{verb} {} ({})", s.name, format::freq(s.freq));
        if let Some(r) = m.radios.iter().find(|r| r.active == s.freq) {
            return step(
                title("Fale com"),
                format!("A frequência já está no COM{}.", r.index),
            )
            .with("Falar neste", UiCommand::SelectTransmitter { com: r.index });
        }
        return step(title("Sintonize"), "É quem cuida de você agora.").with(
            "Sintonizar",
            UiCommand::Tune {
                com,
                hz: s.freq,
                active: true,
            },
        );
    }
    let ground = m.aircraft.as_ref().is_none_or(|a| a.on_ground);
    step(
        "Aguarde o controlador",
        if ground {
            "Nada a fazer no rádio agora."
        } else {
            "Nada a fazer no rádio agora. Siga voando como foi autorizado."
        },
    )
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
    use atc_contracts::ui::{Cue, UiRadio};

    use super::*;

    #[test]
    fn there_is_always_a_next_step() {
        let mut m = UiModel::default();
        assert_eq!(next(&m).button, Some(("Conectar", UiCommand::UseMsfs)));
        m.conn = Conn::Connected { sim: "MSFS".into() };
        assert_eq!(next(&m).title, "Aguarde o controlador");

        let radio = |index, active| UiRadio {
            index,
            active,
            standby: 118_000_000,
            station: None,
            status: UiStation::Unknown,
        };
        m.radios = vec![radio(1, 122_800_000), radio(2, 121_500_000)];
        m.expected = Some(Station {
            id: "ZZAA:CLR".into(),
            airport: "ZZAA".into(),
            role: Role::Clearance,
            freq: 121_700_000,
            name: "Aurora Clearance".into(),
            pos: LatLon { lat: 0.0, lon: 0.0 },
            elev_ft: 0.0,
            role_by_name: false,
        });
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
    fn cue_titles_become_orders() {
        assert_eq!(order("Pedir descida"), "Peça descida");
        assert_eq!(order("Informar pista livre"), "Informe pista livre");
        assert_eq!(order("Outra coisa"), "Outra coisa");
    }
}
