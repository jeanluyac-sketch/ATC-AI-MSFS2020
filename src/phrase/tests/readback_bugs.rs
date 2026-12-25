//! Wrong readbacks accepted as correct.

use atc_contracts::atc::*;
use atc_phrase::*;

fn runway(verb: ClearanceVerb) -> Vec<Item> {
    vec![Item::Runway("27L".into()), Item::Clearance(verb)]
}

fn hold_short() -> Vec<Item> {
    vec![Item::HoldShort("27L".into())]
}

fn none_complete(lang: Lang, cases: &[(Vec<Item>, &str)]) {
    let ctx = ParseCtx::default();
    let bad: Vec<&str> = cases
        .iter()
        .filter(|(want, text)| check_readback(want, &parse(text, lang, &ctx)) == Readback::Complete)
        .map(|c| c.1)
        .collect();
    assert!(bad.is_empty(), "accepted as correct: {bad:#?}");
}

#[test]
fn pro_is_not_a_heading() {
    none_complete(
        Lang::Pt,
        &[
            (vec![Item::Heading(270)], "suba pro dois sete zero"),
            (vec![Item::Heading(270)], "desça pro dois sete zero"),
            (vec![Item::Heading(90)], "reduzindo pro zero nove zero"),
        ],
    );
}

#[test]
fn take_off_is_not_a_line_up() {
    let want = runway(ClearanceVerb::LineUp);
    none_complete(
        Lang::En,
        &[
            (want.clone(), "line up and takeoff runway 27 left"),
            (want.clone(), "line up and wait runway 27 left then takeoff"),
        ],
    );
    none_complete(Lang::Pt, &[(want, "alinhar e decolar pista 27 esquerda")]);
}

#[test]
fn waiting_is_not_a_take_off_readback() {
    let want = runway(ClearanceVerb::Takeoff);
    none_complete(
        Lang::En,
        &[
            (
                want.clone(),
                "holding position runway 27 left cleared for takeoff",
            ),
            (
                want.clone(),
                "holding short until clear for takeoff runway 27 left",
            ),
            (
                want.clone(),
                "waiting to be cleared for takeoff runway 27 left",
            ),
        ],
    );
    none_complete(
        Lang::Pt,
        &[
            (
                want.clone(),
                "mantenho posição até autorizado decolar pista 27 esquerda",
            ),
            (
                want.clone(),
                "mantendo posição pista 27 esquerda autorizado decolar",
            ),
            (want, "aguardo autorizado decolar pista 27 esquerda"),
        ],
    );
}

#[test]
fn crossing_is_not_holding_short() {
    none_complete(
        Lang::En,
        &[
            (hold_short(), "holding short runway 27 left and crossing"),
            (
                hold_short(),
                "holding short runway 27 left cleared to cross",
            ),
            (hold_short(), "hold short runway 27 left then cross"),
        ],
    );
    none_complete(
        Lang::Pt,
        &[(
            hold_short(),
            "mantendo antes da pista 27 esquerda e cruzando",
        )],
    );
}

#[test]
fn or_left_does_not_invent_a_nine() {
    none_complete(
        Lang::En,
        &[(vec![Item::Runway("29L".into())], "runway two or left")],
    );
}

/// The other side of the "pro" repair: a right altitude said the colloquial way is refused.
#[test]
fn colloquial_pro_before_an_altitude() {
    let heard = parse("desça pro cinco mil", Lang::Pt, &ParseCtx::default());
    assert_eq!(
        check_readback(&[Item::Altitude(5000)], &heard),
        Readback::Complete
    );
}

/// "Clear to" is what the recogniser often returns for "cleared to". With "runway" in the same call
/// it becomes a runway-vacated report, so the engine never corrects the wrong values and hands off.
#[test]
fn clear_to_is_still_a_readback() {
    for text in [
        "clear to Boreal airport, runway 09, climb 7000 ft, squawk 1111, ZZ-DMO",
        "clear to cross runway 09",
    ] {
        let heard = parse(text, Lang::En, &ParseCtx::default());
        assert_eq!(heard.intent, Intent::Readback, "{text}");
    }
}

/// Heard from the Brazilian voice flight with seed 2: "sete meia" comes back as "sete e meia", and
/// the clearance was asked for again and again for 24 minutes of the flight.
#[test]
fn e_between_two_digits_of_a_code() {
    let text = "acione transponder um sete e meia zero";
    let heard = parse(text, Lang::Pt, &ParseCtx::default());
    assert_eq!(
        check_readback(&[Item::Squawk(1760)], &heard),
        Readback::Complete
    );
}

/// Bare ways of saying each action, besides its own readback.
const SAID: [(&str, &[&str], &[&str]); 12] = [
    (
        "LineUp",
        &["lining up", "line up and wait"],
        &["alinhando", "alinhar e manter"],
    ),
    (
        "Takeoff",
        &[
            "cleared for takeoff",
            "clear for takeoff",
            "takeoff",
            "departing",
        ],
        &["autorizado decolar", "decolando"],
    ),
    (
        "Land",
        &["cleared to land", "landing"],
        &["autorizado pouso", "pousando"],
    ),
    (
        "TouchAndGo",
        &["cleared touch and go"],
        &["autorizado toque e arremetida"],
    ),
    (
        "GoAround",
        &["going around", "go around"],
        &["arremetendo", "arremeter"],
    ),
    (
        "CrossRunway",
        &["crossing", "cleared to cross", "cross runway 09"],
        &["cruzando", "cruzar a pista 09"],
    ),
    (
        "HoldShort",
        &["holding short", "hold short of runway 09"],
        &["mantendo antes da pista", "mantenho antes da pista 09"],
    ),
    (
        "HoldPosition",
        &["holding position", "hold position"],
        &["mantendo posição", "mantenho posição"],
    ),
    (
        "Wait",
        &["until cleared", "waiting", "when cleared", "standing by"],
        &[
            "até autorizado",
            "aguardo",
            "aguardando",
            "quando autorizado",
        ],
    ),
    (
        "Enter",
        &["entering the runway"],
        &["entrando na pista", "ingressando na pista"],
    ),
    (
        "Pushback",
        &["pushback approved", "pushing back"],
        &["pushback aprovado"],
    ),
    (
        "Approach",
        &["cleared approach", "continuing approach"],
        &["autorizado aproximação", "continuando aproximação"],
    ),
];

fn owed() -> Vec<(Action, &'static [&'static str])> {
    let r = || "27L".to_string();
    let wind = None;
    vec![
        (Action::LineUp { runway: r() }, &["LineUp"]),
        (Action::Takeoff { runway: r(), wind }, &["Takeoff"]),
        (Action::Land { runway: r(), wind }, &["Land"]),
        (Action::TouchAndGo { runway: r(), wind }, &["TouchAndGo"]),
        (
            Action::GoAround {
                runway: r(),
                alt_ft: 3000,
            },
            &["GoAround"],
        ),
        (Action::CrossRunway { runway: r() }, &["CrossRunway"]),
        (
            Action::TaxiCorrection {
                vias: vec!["B".into()],
                hold_short: Some(r()),
                parking: None,
            },
            &["HoldShort"],
        ),
        (
            Action::Taxi {
                runway: Some(r()),
                parking: None,
                vias: vec!["A".into()],
                crossings: vec!["04".into()],
                hold_short: Some(r()),
                altimeter: None,
                degraded: false,
            },
            &["HoldShort", "CrossRunway"],
        ),
        (
            Action::Pushback {
                facing_mag: Some(90),
            },
            &["Pushback"],
        ),
        (
            Action::ClearApproach {
                name: "ILS 27L".into(),
                runway: r(),
                altimeter: None,
            },
            &["Approach"],
        ),
        (
            Action::Circuit {
                runway: r(),
                side: Side::Left,
                alt_ft: Some(1300),
            },
            &[],
        ),
        (Action::Climb { alt_ft: 6000 }, &[]),
        (
            Action::Descend {
                alt_ft: 4000,
                altimeter: None,
            },
            &[],
        ),
        (
            Action::Heading {
                mag: 270,
                turn: Some(Side::Left),
            },
            &[],
        ),
        (Action::Speed { kt: 180 }, &[]),
        (
            Action::Handoff {
                name: "Boreal Tower".into(),
                role: Role::Tower,
                freq: 118_700_000,
            },
            &[],
        ),
        (
            Action::IfrClearance {
                limit: "Boreal".into(),
                sid: Some("AUR1A".into()),
                runway: Some(r()),
                initial_alt_ft: 5000,
                squawk: 4271,
                dep_freq: Some(119_100_000),
            },
            &[],
        ),
    ]
}

/// Every action owed, with every other one added in three places: never complete.
#[test]
fn one_more_action_is_never_complete() {
    let cs = Callsign {
        written: "ZZ-DMO".into(),
        airline: None,
    };
    let station = Station {
        id: "ZZAA:TOWER:0".into(),
        name: "Aurora Tower".into(),
        role: Role::Tower,
        airport: "ZZAA".into(),
        freq: 118_700_000,
        pos: atc_contracts::geo::LatLon { lat: 0.0, lon: 0.0 },
        elev_ft: 0.0,
        role_by_name: false,
    };
    let (mut total, mut bad) = (0, Vec::new());
    for profile in [Profile::IcaoEn, Profile::FaaEn, Profile::DeceaPt] {
        let lang = profile.lang();
        let ctx = RenderCtx {
            callsign: &cs,
            station: &station,
            profile,
            transition_alt_ft: None,
            seed: 0,
            first_contact: false,
        };
        let known = ParseCtx {
            callsign: Some(cs.clone()),
            ..ParseCtx::default()
        };
        let bodies = |a: &Action| {
            let r = pilot_readback(a, &ctx);
            [r.spoken, r.written].map(|t| t.rsplit_once(", ").unwrap().0.to_string())
        };
        for (want, own) in owed() {
            let mut others: Vec<String> = Vec::new();
            for (name, en, pt) in SAID {
                if !own.contains(&name) && !(name == "Wait" && own == ["LineUp"]) {
                    others.extend(
                        (if lang == Lang::En { en } else { pt })
                            .iter()
                            .map(|s| s.to_string()),
                    );
                }
            }
            for (a, _) in owed() {
                // Holding short of the same runway is already part of the taxi.
                let same = a.name() == want.name()
                    || matches!(
                        (&want, &a),
                        (Action::Taxi { .. }, Action::TaxiCorrection { .. })
                    );
                if !same {
                    others.extend(bodies(&a));
                }
            }
            for body in bodies(&want) {
                let honest = parse(&format!("{body}, ZZ-DMO"), lang, &known);
                assert_eq!(
                    check_readback(&want.readback(), &honest),
                    Readback::Complete,
                    "{body}"
                );
                let (first, rest) = body.split_once(", ").unwrap_or((&body, ""));
                let and = if lang == Lang::En { "and" } else { "e" };
                for other in &others {
                    for text in [
                        format!("{other}, {body}, ZZ-DMO"),
                        format!("{first}, {other}, {rest}, ZZ-DMO"),
                        format!("{body} {and} {other}, ZZ-DMO"),
                    ] {
                        total += 1;
                        let heard = parse(&text, lang, &known);
                        if check_readback(&want.readback(), &heard) == Readback::Complete {
                            bad.push(format!("{}: {text}", want.name()));
                        }
                    }
                }
            }
        }
    }
    println!("{total} cases");
    let sample: Vec<_> = bad.iter().step_by(bad.len() / 60 + 1).collect();
    assert!(bad.is_empty(), "{} of {total}: {sample:#?}", bad.len());
}

/// The recogniser's mistakes are mended only where the mended sentence is the only one possible.
#[test]
fn a_repair_never_makes_a_wrong_value_right() {
    let runway = |r: &str| vec![Item::Runway(r.into())];
    none_complete(
        Lang::En,
        &[
            (runway("29L"), "runway two or left"),
            (runway("19R"), "runway one or right"),
            (vec![Item::Heading(270)], "climb to two seven zero"),
        ],
    );
    none_complete(
        Lang::Pt,
        &[
            (vec![Item::Heading(150)], "suba prom cinco zero"),
            (vec![Item::Heading(150)], "mantenha pro um cinco zero"),
            (vec![Item::Heading(270)], "acelerando pro dois sete zero"),
            (vec![Item::Heading(270)], "taxiando pro dois sete zero"),
            (runway("21"), "pista dois ou uno"),
            (runway("27"), "tráfego à vista dois sete"),
            (vec![Item::Squawk(7600)], "acione sete e meia"),
        ],
    );
    for (want, text) in [
        (Item::Heading(150), "curva à direita, pro um cinco zero"),
        (Item::Heading(150), "Prom cinco, zero, ZZ-DMO"),
        (Item::Altitude(3000), "desça pro três mil pés"),
        (Item::Runway("15".into()), "pistam cinco"),
    ] {
        let heard = parse(text, Lang::Pt, &ParseCtx::default());
        assert_eq!(
            check_readback(&[want], &heard),
            Readback::Complete,
            "{text}"
        );
    }
}

#[test]
fn a_vacated_runway_is_still_reported() {
    for (lang, text) in [
        (Lang::En, "clear of runway 27"),
        (Lang::En, "runway 27 vacated"),
        (Lang::En, "clear of the active"),
        (Lang::Pt, "livramos a pista 27"),
        (Lang::Pt, "pista 27 livre"),
    ] {
        let heard = parse(text, lang, &ParseCtx::default());
        assert_eq!(heard.intent, Intent::ReportRunwayVacated, "{text}");
    }
}
