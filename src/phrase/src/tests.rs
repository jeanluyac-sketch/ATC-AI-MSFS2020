use atc_contracts::atc::*;
use atc_contracts::geo::LatLon;

use crate::words::fold;
use crate::*;

const PROFILES: [Profile; 3] = [Profile::IcaoEn, Profile::FaaEn, Profile::DeceaPt];

fn registration() -> Callsign {
    Callsign {
        written: "N123AB".into(),
        airline: None,
    }
}
fn callsigns() -> Vec<Callsign> {
    vec![
        registration(),
        Callsign {
            written: "PT-ABC".into(),
            airline: None,
        },
        Callsign {
            written: "9H-XYZ".into(),
            airline: None,
        },
        Callsign {
            written: "BRD452".into(),
            airline: Some(("Speedbird".into(), "452".into())),
        },
    ]
}
fn station() -> Station {
    Station {
        id: "ZZAA:APPROACH:119100000".into(),
        airport: "ZZAA".into(),
        role: Role::Approach,
        freq: 119_100_000,
        name: "Boreal Approach".into(),
        pos: LatLon { lat: 0.0, lon: 0.0 },
        elev_ft: 0.0,
        role_by_name: false,
    }
}
fn ctx<'a>(cs: &'a Callsign, st: &'a Station, profile: Profile, seed: u64) -> RenderCtx<'a> {
    RenderCtx {
        callsign: cs,
        station: st,
        profile,
        transition_alt_ft: Some(18_000),
        seed,
        first_contact: seed % 2 == 1,
    }
}
fn pctx(cs: &Callsign) -> ParseCtx {
    ParseCtx {
        callsign: Some(cs.clone()),
        ..ParseCtx::default()
    }
}

/// Every variant, over varied values.
fn actions() -> Vec<Action> {
    use Action as A;
    let mut out = Vec::new();
    let qnh = |hpa, inhg_x100| Some(Altimeter { hpa, inhg_x100 });
    let wind = |dir_mag, kt| Some(Wind { dir_mag, kt });
    let alts = [
        800, 1000, 1300, 2050, 2500, 2805, 3005, 4000, 5000, 9000, 10_000, 11_500, 17_999, 19_000,
        24_000, 35_000, 40_000,
    ];
    for r in ["04", "9", "18C", "27L", "36", "10R", "22", "28"] {
        let runway = r.to_string();
        out.extend([
            A::Taxi {
                runway: Some(runway.clone()),
                parking: None,
                vias: vec!["A".into(), "B2".into(), "E".into()],
                crossings: vec!["13R".into(), "08".into()],
                hold_short: Some(runway.clone()),
                altimeter: qnh(1013, 2992),
                degraded: r == "9",
            },
            A::CrossRunway {
                runway: runway.clone(),
            },
            A::LineUp {
                runway: runway.clone(),
            },
            A::Takeoff {
                runway: runway.clone(),
                wind: wind(270, 8),
            },
            A::VfrTakeoff {
                runway: runway.clone(),
                wind: None,
            },
            A::Land {
                runway: runway.clone(),
                wind: wind(0, 12),
            },
            A::TouchAndGo {
                runway: runway.clone(),
                wind: wind(90, 0),
            },
            A::ContinueApproach {
                runway: runway.clone(),
                reason: Some("traffic on the runway".into()),
            },
            A::Circuit {
                runway: runway.clone(),
                side: Side::Left,
                alt_ft: Some(1300),
            },
            A::Circuit {
                runway: runway.clone(),
                side: Side::Right,
                alt_ft: None,
            },
            A::ClearApproach {
                name: format!("ILS {r}"),
                runway: runway.clone(),
                altimeter: qnh(998, 2947),
            },
            A::ClearApproach {
                name: "RNAV Z".into(),
                runway: runway.clone(),
                altimeter: None,
            },
            A::WindAndRunway {
                runway: Some(runway.clone()),
                wind: wind(120, 15),
            },
            A::AckEmergency {
                pan: false,
                runway: Some(runway),
            },
        ]);
    }
    for alt_ft in alts {
        out.extend([
            A::Climb { alt_ft },
            A::Descend {
                alt_ft,
                altimeter: qnh(1021, 3015),
            },
            A::GoAround {
                runway: "27L".into(),
                alt_ft,
            },
            A::CheckAltitude { alt_ft },
            A::IfrClearance {
                limit: "ZZBB".into(),
                sid: Some("AUR1A".into()),
                runway: Some("27L".into()),
                initial_alt_ft: alt_ft,
                squawk: 4271,
                dep_freq: Some(119_100_000),
            },
        ]);
    }
    for limit in [
        "Boreal",
        "São José dos Campos",
        "Lima",
        "Porto Alegre",
        "Boreal Airport",
        "Ate Point",
    ] {
        out.push(A::IfrClearance {
            limit: limit.into(),
            sid: None,
            runway: None,
            initial_alt_ft: 5000,
            squawk: 17,
            dep_freq: None,
        });
    }
    for freq in [
        118_700_000,
        121_900_000,
        118_000_000,
        119_025_000,
        135_455_000,
        122_805_000,
        128_050_000,
    ] {
        out.extend([
            A::Handoff {
                name: "Boreal Tower".into(),
                role: Role::Tower,
                freq,
            },
            A::RedirectTo {
                name: "Boreal Approach".into(),
                freq,
            },
            A::Handoff {
                name: "BOREAL CENTRO".into(),
                role: Role::Center,
                freq,
            },
        ]);
    }
    for mag in [0, 5, 90, 270, 360, 182] {
        out.push(A::Heading { mag, turn: None });
        out.push(A::Heading {
            mag,
            turn: Some(Side::Left),
        });
        out.push(A::Pushback {
            facing_mag: Some(mag),
        });
    }
    for kt in [90, 180, 210, 250] {
        out.push(A::Speed { kt });
    }
    let items = vec![
        Item::Runway("27L".into()),
        Item::HoldShort("A3".into()),
        Item::CrossRunway("04".into()),
        Item::Altitude(5000),
        Item::Heading(270),
        Item::Speed(180),
        Item::Squawk(4271),
        Item::Frequency(118_700_000),
        Item::Limit("ZZBB".into()),
        Item::Via(vec!["A".into(), "C1".into()]),
        Item::Clearance(ClearanceVerb::Approach),
        Item::Altimeter(Altimeter {
            hpa: 1013,
            inhg_x100: 2992,
        }),
    ];
    let atis = AtisInfo {
        airport: "ZZAA".into(),
        letter: 'K',
        runway: Some("27L".into()),
        wind: wind(270, 8),
        calm: false,
        altimeter: qnh(1013, 2992),
        temp_c: Some(-5),
        visibility_m: Some(9999),
        precipitation: Some(true),
    };
    out.extend([
        A::Pushback { facing_mag: None },
        A::Taxi {
            runway: None,
            parking: Some("GATE A12".into()),
            vias: vec![],
            crossings: vec!["27".into()],
            hold_short: Some("H1".into()),
            altimeter: None,
            degraded: false,
        },
        A::HoldPosition,
        A::TaxiCorrection {
            vias: vec!["C".into()],
            hold_short: Some("31".into()),
            parking: None,
        },
        A::TaxiCorrection {
            vias: vec![],
            hold_short: None,
            parking: Some("3".into()),
        },
        A::ExitRunway {
            via: Some("B".into()),
        },
        A::ExitRunway { via: None },
        A::RadarContact {
            position: "5 miles north of Boreal".into(),
        },
        A::Direct {
            fix: "BORAL".into(),
        },
        A::ResumeNav,
        A::AssignStar {
            name: "BOR1A".into(),
        },
        A::Atis(AtisInfo {
            calm: true,
            temp_c: Some(31),
            visibility_m: Some(1200),
            ..atis.clone()
        }),
        A::Atis(atis),
        A::Traffic {
            clock: 12,
            nm: 5,
            alt_ft: Some(3000),
            kind: "A320".into(),
        },
        A::Traffic {
            clock: 2,
            nm: 11,
            alt_ft: None,
            kind: "Cessna".into(),
        },
        A::WindAndRunway {
            runway: None,
            wind: None,
        },
        A::ReadbackCorrect,
        A::CorrectReadback {
            items: items.clone(),
        },
        A::RequestReadback { items },
        A::SayAgain,
        A::RepeatLast,
        A::Standby,
        A::Roger,
        A::RadioCheck,
        A::CheckAltitude { alt_ft: 5000 },
        A::OffRoute,
        A::AckEmergency {
            pan: true,
            runway: None,
        },
    ]);
    for reason in [
        UnableReason::NotMyRole,
        UnableReason::NoData,
        UnableReason::RunwayOccupied,
        UnableReason::NoFlightPlan,
        UnableReason::NotNow,
    ] {
        out.push(A::Unable { reason });
    }
    let names: std::collections::BTreeSet<_> = out.iter().map(Action::name).collect();
    assert_eq!(names.len(), 41);
    out
}

/// What recognisers do to a sentence: no punctuation, any case.
fn styles(r: &Rendered) -> Vec<String> {
    let bare: String = r.spoken.replace([',', '.'], "");
    vec![
        r.spoken.clone(),
        r.written.clone(),
        bare.to_uppercase(),
        fold(&bare),
        bare,
    ]
}

#[test]
fn own_readback_is_complete_for_every_action() {
    let st = station();
    for cs in callsigns() {
        for profile in PROFILES {
            let c = ctx(&cs, &st, profile, 0);
            for a in actions() {
                for text in styles(&pilot_readback(&a, &c)) {
                    let heard = parse(&text, profile.lang(), &pctx(&cs));
                    let got = check_readback(&a.readback(), &heard);
                    assert_eq!(got, Readback::Complete, "{a:?}\n{text}\n{heard:?}");
                    assert_eq!(heard.callsign, CallsignMatch::Full, "{text}");
                }
            }
        }
    }
}

#[test]
fn any_changed_number_is_never_complete() {
    const EN: [&str; 10] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "niner",
    ];
    const PT: [&str; 10] = [
        "zero", "um", "dois", "três", "quatro", "cinco", "meia", "sete", "oito", "nove",
    ];
    const HUNDREDS: [&str; 9] = [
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
    let st = station();
    // No digit outside the mandatory items, so every change must be noticed.
    let cs = Callsign {
        written: "PT-ABC".into(),
        airline: None,
    };
    let mut checked = 0;
    for profile in PROFILES {
        let c = ctx(&cs, &st, profile, 0);
        let table = if profile.lang() == Lang::En { EN } else { PT };
        for mut a in actions() {
            match &mut a {
                Action::Taxi {
                    altimeter,
                    vias,
                    parking,
                    ..
                } => {
                    *altimeter = None;
                    *parking = None;
                    *vias = vec!["A".into()];
                }
                Action::Descend { altimeter, .. } | Action::ClearApproach { altimeter, .. } => {
                    *altimeter = None
                }
                Action::IfrClearance { sid, dep_freq, .. } => {
                    *sid = None;
                    *dep_freq = None;
                }
                _ => {}
            }
            let want = a.readback();
            if want.is_empty() {
                continue;
            }
            let said = pilot_readback(&a, &c);
            let mut check = |text: String| {
                let heard = parse(&text, profile.lang(), &pctx(&cs));
                let got = check_readback(&want, &heard);
                assert_ne!(got, Readback::Complete, "{a:?}\n{text}\n{heard:?}");
                checked += 1;
            };
            for source in [said.spoken.clone(), said.spoken.replace(',', "")] {
                let words: Vec<&str> = source.split(' ').collect();
                for (i, w) in words.iter().enumerate() {
                    let bare = w.trim_end_matches(',').to_lowercase();
                    let table: &[&str] = if HUNDREDS.contains(&bare.as_str()) {
                        &HUNDREDS
                    } else if table.contains(&bare.as_str()) {
                        &table
                    } else {
                        continue;
                    };
                    for other in table.iter().filter(|o| **o != bare) {
                        let mut words = words.clone();
                        words[i] = other;
                        check(words.join(" "));
                    }
                    let mut dropped = words.clone();
                    dropped.remove(i);
                    // "zero four" without the zero is the same runway, "one thousand" is "mil".
                    if bare != "zero" && dropped.get(i) != Some(&"mil") {
                        check(dropped.join(" "));
                    }
                }
            }
            for (i, ch) in said
                .written
                .char_indices()
                .filter(|(_, c)| c.is_ascii_digit())
            {
                for d in ('0'..='9').filter(|d| *d != ch) {
                    let mut text = said.written.clone();
                    text.replace_range(i..=i, &d.to_string());
                    check(text);
                }
            }
        }
    }
    assert!(checked > 10_000, "{checked}");
}

fn requests() -> Vec<PilotRequest> {
    use PilotRequest as R;
    vec![
        R::RadioCheck,
        R::IfrClearance {
            destination: Some("ZZBB".into()),
            info: Some('A'),
        },
        R::IfrClearance {
            destination: Some("Porto Alegre".into()),
            info: None,
        },
        R::IfrClearance {
            destination: None,
            info: None,
        },
        R::VfrDeparture { info: Some('Z') },
        R::Pushback,
        R::Taxi { info: Some('B') },
        R::Taxi { info: None },
        R::ReadyForDeparture {
            runway: Some("27L".into()),
        },
        R::ReadyForDeparture { runway: None },
        R::InitialCall {
            alt_ft: 3000,
            target_ft: Some(9000),
            info: None,
        },
        R::InitialCall {
            alt_ft: 24_000,
            target_ft: Some(5000),
            info: Some('C'),
        },
        R::InitialCall {
            alt_ft: 24_000,
            target_ft: None,
            info: None,
        },
        R::Descent { alt_ft: Some(8000) },
        R::Descent { alt_ft: None },
        R::Approach {
            name: Some("ILS 27L".into()),
            runway: Some("27L".into()),
        },
        R::Approach {
            name: None,
            runway: None,
        },
        R::Established {
            runway: "04".into(),
        },
        R::RunwayVacated {
            runway: Some("27L".into()),
        },
        R::RunwayVacated { runway: None },
        R::TaxiToParking {
            parking: Some("A12".into()),
        },
        R::TaxiToParking { parking: None },
        R::SayAgain,
        R::Mayday {
            reason: Some("engine failure".into()),
        },
        R::Mayday { reason: None },
    ]
}

#[test]
fn every_request_is_understood() {
    let mut st = station();
    for name in [
        "Boreal Approach",
        "Boreal Clearance",
        "Boreal Departure",
        "Torre Boreal",
        "Boreal Center",
    ] {
        st.name = name.into();
        for cs in callsigns() {
            for profile in PROFILES {
                for seed in 0..2 {
                    let c = ctx(&cs, &st, profile, seed);
                    for r in requests() {
                        for text in styles(&pilot_request(&r, &c)) {
                            let p = parse(&text, profile.lang(), &pctx(&cs));
                            assert_eq!(p.intent, r.intent(), "{r:?}\n{text}\n{p:?}");
                            assert_eq!(p.callsign, CallsignMatch::Full, "{text}");
                            let info = match r {
                                PilotRequest::IfrClearance { info, .. }
                                | PilotRequest::VfrDeparture { info }
                                | PilotRequest::Taxi { info }
                                | PilotRequest::InitialCall { info, .. } => info,
                                _ => None,
                            };
                            assert_eq!(p.info_letter, info, "{text}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn rendered_text_validates_and_is_grounded() {
    let st = station();
    for cs in callsigns() {
        for profile in PROFILES {
            for seed in 0..6 {
                let c = ctx(&cs, &st, profile, seed);
                for a in actions() {
                    let r = render(&a, &c);
                    assert_eq!(r, render(&a, &c));
                    assert_eq!(
                        validate(&r.spoken, &r, &a, &c),
                        Ok(()),
                        "{a:?}\n{}",
                        r.spoken
                    );
                    // An airport code is one written word but four spoken letters.
                    if !matches!(a, Action::Atis(_)) && !r.written.contains("ZZBB") {
                        assert_eq!(
                            validate(&r.written, &r, &a, &c),
                            Ok(()),
                            "{a:?}\n{}",
                            r.written
                        );
                    }
                    assert!(
                        !r.spoken.chars().any(|c| c.is_ascii_digit()),
                        "{}",
                        r.spoken
                    );
                    assert!(
                        !r.spoken.contains("  ") && !r.spoken.contains(", ,"),
                        "{}",
                        r.spoken
                    );
                }
            }
        }
    }
}

#[test]
fn seed_changes_only_courtesy() {
    let (cs, st) = (registration(), station());
    let a = Action::Handoff {
        name: "Boreal Tower".into(),
        role: Role::Tower,
        freq: 118_700_000,
    };
    let texts: std::collections::BTreeSet<_> = (0..9)
        .map(|s| render(&a, &ctx(&cs, &st, Profile::IcaoEn, s * 2)).spoken)
        .collect();
    assert_eq!(texts.len(), 3);
    assert!(
        texts
            .iter()
            .all(|t| t.contains("contact Boreal Tower one one eight decimal seven"))
    );
}

#[test]
fn exact_wording() {
    let (cs, st) = (registration(), station());
    let takeoff = Action::Takeoff {
        runway: "27L".into(),
        wind: Some(Wind {
            dir_mag: 270,
            kt: 8,
        }),
    };
    let r = render(&takeoff, &ctx(&cs, &st, Profile::IcaoEn, 0));
    assert_eq!(
        r.spoken,
        "November one two three alpha bravo, wind two seven zero degrees eight knots, runway two seven left, cleared for takeoff"
    );
    assert_eq!(
        r.written,
        "N123AB, wind 270 degrees 8 knots, runway 27L, cleared for takeoff"
    );
    let climb = render(
        &Action::Climb { alt_ft: 24_000 },
        &ctx(&cs, &st, Profile::DeceaPt, 0),
    );
    assert_eq!(
        climb.spoken,
        "November um dois três alfa bravo, suba para nível de voo dois quatro zero"
    );
    let taxi = Action::Taxi {
        runway: Some("04".into()),
        parking: None,
        vias: vec!["A".into(), "B2".into()],
        crossings: vec!["13".into()],
        hold_short: Some("04".into()),
        altimeter: None,
        degraded: false,
    };
    assert_eq!(
        render(&taxi, &ctx(&cs, &st, Profile::FaaEn, 1)).spoken,
        "November one two three alpha bravo, Boreal Approach, hello, runway four, taxi via alpha, bravo two, \
         cross runway one three, hold short of runway four"
    );
    assert_eq!(
        render(&taxi, &ctx(&cs, &st, Profile::DeceaPt, 0)).written,
        "N123AB, pista 04, táxi via A, B2, cruze a pista 13, mantenha antes da pista 04"
    );
}

fn items(text: &str, lang: Lang) -> Vec<Item> {
    parse(text, lang, &pctx(&registration())).items
}

#[test]
fn recogniser_spellings() {
    use Item as I;
    let en: &[(&str, Vec<Item>)] = &[
        (
            "contact tower 121 decimal 9",
            vec![I::Frequency(121_900_000)],
        ),
        (
            "one twenty one point nine N one two three AB",
            vec![I::Frequency(121_900_000)],
        ),
        (
            "tower on one two one decimal niner",
            vec![I::Frequency(121_900_000)],
        ),
        ("tower 121.900 3AB", vec![I::Frequency(121_900_000)]),
        ("ground 1219", vec![I::Frequency(121_900_000)]),
        (
            "one two one decimal nine one two three alpha bravo",
            vec![I::Frequency(121_900_000)],
        ),
        (
            "one two one decimal nine november one to three alpha bravo",
            vec![I::Frequency(121_900_000)],
        ),
        ("runway 2 7", vec![I::Runway("27".into())]),
        ("runway twenty seven left", vec![I::Runway("27L".into())]),
        ("runaway to seven left", vec![I::Runway("27L".into())]),
        ("taxi to runway 27", vec![I::Runway("27".into())]),
        ("hold short of runway 9 r", vec![I::HoldShort("09R".into())]),
        ("hold short two seven", vec![I::HoldShort("27".into())]),
        (
            "cross runways 04 and 13",
            vec![I::CrossRunway("04".into()), I::CrossRunway("13".into())],
        ),
        ("squawk for to seven won", vec![I::Squawk(4271)]),
        (
            "squawk 42 71 november 123 alpha bravo",
            vec![I::Squawk(4271)],
        ),
        ("climb to to thousand", vec![I::Altitude(2000)]),
        (
            "climb to two thousand five hundred",
            vec![I::Altitude(2500)],
        ),
        ("climb and maintain 2,500", vec![I::Altitude(2500)]),
        ("climbing twenty five hundred", vec![I::Altitude(2500)]),
        ("descend 5 thousand feet", vec![I::Altitude(5000)]),
        ("flight level to for zero", vec![I::Altitude(24_000)]),
        ("climb flight level one hundred", vec![I::Altitude(10_000)]),
        ("FL240", vec![I::Altitude(24_000)]),
        ("heading to seven zero", vec![I::Heading(270)]),
        ("turn left to 270", vec![I::Heading(270)]),
        ("heading ate zero", vec![I::Heading(80)]),
        ("reduce speed 180 knots", vec![I::Speed(180)]),
        (
            "QNH 1013",
            vec![I::Altimeter(Altimeter {
                hpa: 1013,
                inhg_x100: 0,
            })],
        ),
        (
            "altimeter 29.92",
            vec![I::Altimeter(Altimeter {
                hpa: 0,
                inhg_x100: 2992,
            })],
        ),
        (
            "cleared 2 land runway 27",
            vec![I::Runway("27".into()), I::Clearance(ClearanceVerb::Land)],
        ),
        (
            "CLEARED FOR TAKE OFF 27L",
            vec![
                I::Runway("27L".into()),
                I::Clearance(ClearanceVerb::Takeoff),
            ],
        ),
        ("climb 5000 correction 6000", vec![I::Altitude(6000)]),
    ];
    for (text, want) in en {
        assert_eq!(&items(text, Lang::En), want, "{text}");
    }
    let pt: &[(&str, Vec<Item>)] = &[
        ("pista dois sete esquerda", vec![I::Runway("27L".into())]),
        ("pista vinte e sete", vec![I::Runway("27".into())]),
        (
            "suba para dois mil e quinhentos pés",
            vec![I::Altitude(2500)],
        ),
        ("suba para 5.000 pés", vec![I::Altitude(5000)]),
        ("desça mil e trezentos", vec![I::Altitude(1300)]),
        ("nível meia zero", vec![I::Altitude(6000)]),
        (
            "torre em cento e vinte e um decimal nove",
            vec![I::Frequency(121_900_000)],
        ),
        ("solo 121,9", vec![I::Frequency(121_900_000)]),
        ("um um oito ponto sete", vec![I::Frequency(118_700_000)]),
        (
            "mantenha antes da pista zero quatro",
            vec![I::HoldShort("04".into())],
        ),
        (
            "autorizado decolar pista 27",
            vec![I::Runway("27".into()), I::Clearance(ClearanceVerb::Takeoff)],
        ),
        ("acione quatro dois sete um", vec![I::Squawk(4271)]),
    ];
    for (text, want) in pt {
        assert_eq!(&items(text, Lang::Pt), want, "{text}");
    }
}

#[test]
fn a_wrong_or_doubtful_number_never_passes() {
    let cases: &[(&str, Item)] = &[
        ("runway two sevn", Item::Runway("02".into())),
        ("runway two blah seven", Item::Runway("02".into())),
        ("runway two seven right", Item::Runway("27L".into())),
        ("runway two seven", Item::Runway("27L".into())),
        ("runway two for departure", Item::Runway("24".into())),
        ("tower 118.7 5", Item::Frequency(118_700_000)),
        ("tower 118.75", Item::Frequency(118_700_000)),
        ("climb four thousand five", Item::Altitude(4500)),
        ("climb to thousand", Item::Altitude(2000)),
        ("climb 6000 passing 5000", Item::Altitude(5000)),
        ("climb 5000 or 6000", Item::Altitude(5000)),
        ("heading 27 0 5", Item::Heading(27)),
        ("squawk 427", Item::Squawk(4271)),
        ("squawk 1 2 3 for departure", Item::Squawk(1234)),
        ("flight level 24", Item::Altitude(24_000)),
        ("hold short runway 27", Item::Runway("27".into())),
        ("roger", Item::Altitude(5000)),
        ("unable climb 5000", Item::Altitude(5000)),
        (
            "not cleared for takeoff",
            Item::Clearance(ClearanceVerb::Takeoff),
        ),
        ("ready for takeoff", Item::Clearance(ClearanceVerb::Takeoff)),
        ("confirm heading 270", Item::Heading(270)),
        (
            "altimeter 2991",
            Item::Altimeter(Altimeter {
                hpa: 1013,
                inhg_x100: 2992,
            }),
        ),
        ("cleared to Boreas airport", Item::Limit("Boreal".into())),
    ];
    for (text, want) in cases {
        let heard = parse(text, Lang::En, &pctx(&registration()));
        assert_ne!(
            check_readback(std::slice::from_ref(want), &heard),
            Readback::Complete,
            "{text} {heard:?}"
        );
    }
}

#[test]
fn callsign_forms() {
    let airline = &callsigns()[3];
    let of = |text: &str, cs: &Callsign| parse(text, Lang::En, &pctx(cs)).callsign;
    let reg = &registration();
    assert_eq!(of("N one two three AB ready", reg), CallsignMatch::Full);
    assert_eq!(
        of("november one twenty three alfa bravo", reg),
        CallsignMatch::Full
    );
    assert_eq!(
        of("tower three alpha bravo ready", reg),
        CallsignMatch::Suffix
    );
    assert_eq!(of("roger november alpha bravo", reg), CallsignMatch::Suffix);
    assert_eq!(of("request taxi", reg), CallsignMatch::None);
    assert_eq!(
        of("november one two four alpha bravo request taxi", reg),
        CallsignMatch::Other("N124AB".into())
    );
    assert_eq!(of("speed bird 452 ready", airline), CallsignMatch::None);
    assert_eq!(
        of("speedbird four fifty two ready", airline),
        CallsignMatch::Full
    );
    assert_eq!(
        of("speedbird 453 ready", airline),
        CallsignMatch::Other("Speedbird 453".into())
    );
}

#[test]
fn other_intents() {
    let cases = [
        (
            "tower N123AB ready to push",
            Intent::RequestPushback,
            Lang::En,
        ),
        ("N123AB request takeoff", Intent::RequestTakeoff, Lang::En),
        (
            "request to cross runway 27",
            Intent::RequestRunwayCrossing,
            Lang::En,
        ),
        ("request direct BORAL", Intent::RequestDirect, Lang::En),
        ("request touch and go", Intent::RequestTouchAndGo, Lang::En),
        ("N123AB going around", Intent::ReportGoAround, Lang::En),
        ("pan pan pan pan N123AB", Intent::PanPan, Lang::En),
        ("minimum fuel", Intent::MinimumFuel, Lang::En),
        ("cancel mayday", Intent::CancelEmergency, Lang::En),
        ("stand by", Intent::Standby, Lang::En),
        ("wilco N123AB", Intent::Acknowledge, Lang::En),
        ("affirmative", Intent::Affirm, Lang::En),
        (
            "boreal tower N123AB good morning",
            Intent::InitialCall,
            Lang::En,
        ),
        ("N123AB passing 3000", Intent::ReportAltitude, Lang::En),
        (
            "five miles north of the field",
            Intent::PositionReport,
            Lang::En,
        ),
        ("I'd like a pizza", Intent::Unknown, Lang::En),
        ("what a lovely view", Intent::Unknown, Lang::En),
        ("arremetendo", Intent::ReportGoAround, Lang::Pt),
        ("peço subida", Intent::RequestClimb, Lang::Pt),
        ("ciente", Intent::Acknowledge, Lang::Pt),
        ("combustível mínimo", Intent::MinimumFuel, Lang::Pt),
    ];
    for (text, want, lang) in cases {
        assert_eq!(
            parse(text, lang, &pctx(&registration())).intent,
            want,
            "{text}"
        );
    }
}

#[test]
fn validator_rejects() {
    let (cs, st) = (registration(), station());
    let c = ctx(&cs, &st, Profile::DeceaPt, 0);
    let a = Action::Taxi {
        runway: Some("27L".into()),
        parking: None,
        vias: vec!["A".into(), "B".into()],
        crossings: vec!["04".into()],
        hold_short: Some("27L".into()),
        altimeter: None,
        degraded: false,
    };
    let r = render(&a, &c);
    let check = |text: &str| validate(text, &r, &a, &c);
    let good = r.spoken.as_str();
    assert_eq!(check(&r.written), Ok(()));
    assert_eq!(check(&format!("{good}, bom dia")), Ok(()));
    let bad = [
        good.replacen("dois sete", "dois oito", 1),
        good.replace("bravo, cruze", "charlie, cruze"),
        good.replace("bravo, cruze", "Sierra, cruze"),
        good.replace("alfa, bravo, cruze", "bravo, alfa, cruze"),
        good.replace("cruze a pista zero quatro, ", ""),
        good.replace(
            "cruze a pista zero quatro",
            "cruze a pista dois sete esquerda",
        ),
        good.replace("esquerda", "direita"),
        format!("**{good}**"),
        format!("Claro, {good}"),
        format!("{good}, autorizado decolar"),
        format!("{good}, contate Boreal"),
        format!("{good} 😀"),
        format!("\"{good}\""),
        good.split_once(", ").unwrap().1.to_string(),
        "N123AB, taxi via alpha, bravo".into(),
        String::new(),
        good.repeat(4),
    ];
    for text in bad {
        assert_ne!(text, good);
        assert!(check(&text).is_err(), "{text}");
    }
    assert_eq!(check(&format!("Claro, {good}")), Err(Reject::MetaText));
    assert_eq!(
        check(&format!("{good}, autorizado decolar")),
        Err(Reject::UnauthorizedClearance)
    );

    let c = ctx(&cs, &st, Profile::IcaoEn, 0);
    let a = Action::Takeoff {
        runway: "09".into(),
        wind: Some(Wind {
            dir_mag: 90,
            kt: 12,
        }),
    };
    let r = render(&a, &c);
    for text in [
        "N123AB, wind 012 degrees 90 knots, runway 09, cleared for takeoff",
        "N123AB, wind 090 degrees 12 knots, runway 09",
        "N123AB, runway 09, cleared for takeoff",
        "N123AB, wind 090 degrees 12 knots, runway 09, cleared to land",
        "N124AB, wind 090 degrees 12 knots, runway 09, cleared for takeoff",
    ] {
        assert!(validate(text, &r, &a, &c).is_err(), "{text}");
    }
}

#[test]
fn intercom_orders() {
    let cases = [
        ("PM, peça táxi", PmOrder::Transmit(Intent::RequestTaxi)),
        (
            "copiloto, solicita autorização",
            PmOrder::Transmit(Intent::RequestIfrClearance),
        ),
        (
            "PM diga que estamos prontos",
            PmOrder::Transmit(Intent::ReportReady),
        ),
        (
            "PM informe que livramos a pista",
            PmOrder::Transmit(Intent::ReportRunwayVacated),
        ),
        ("PM peça para repetir", PmOrder::Transmit(Intent::SayAgain)),
        ("PM, declara mayday", PmOrder::Transmit(Intent::Mayday)),
        ("PM, pare", PmOrder::Stop),
        ("para", PmOrder::Stop),
        ("PM, sintonize", PmOrder::Tune),
        ("troca a frequência", PmOrder::Tune),
        ("PM, coteja", PmOrder::ReadBack),
        ("repete", PmOrder::Repeat),
        ("sim", PmOrder::Yes),
        ("não", PmOrder::No),
        ("que horas são", PmOrder::Unknown),
    ];
    for (text, want) in cases {
        assert_eq!(parse_intercom(text, Lang::Pt), want, "{text}");
    }
    assert_eq!(
        parse_intercom("PM, request pushback", Lang::En),
        PmOrder::Transmit(Intent::RequestPushback)
    );
}

#[test]
fn hints_list_the_turn_first() {
    let ctx = ParseCtx {
        callsign: Some(registration()),
        stations: vec!["Boreal Tower".into()],
        runways: vec!["27L".into()],
        vias: vec!["B2".into()],
        names: vec!["BORAL".into()],
    };
    let got = hints(&ctx, Lang::En);
    assert_eq!(
        got[..5],
        [
            "november one two three alpha bravo",
            "Boreal Tower",
            "runway two seven left",
            "bravo two",
            "BORAL"
        ]
    );
    assert!(got.contains(&"squawk".to_string()));
}

#[test]
fn garbage_does_not_panic() {
    for lang in [Lang::En, Lang::Pt] {
        for text in [
            "",
            " ",
            ",.,",
            "ñ ß 東京 😀",
            "1.2.3.4",
            "999999999999999999999 thousand thousand",
            "runway",
            "one hundred hundred hundred thousand 99999999 feet",
            "via a",
            "N",
            "123.",
            ".5",
            "1,",
            "mil mil",
        ] {
            let p = parse(text, lang, &pctx(&registration()));
            assert!((0.0..=1.0).contains(&p.confidence));
            parse_intercom(text, lang);
        }
    }
}
