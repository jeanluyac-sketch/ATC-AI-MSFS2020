//! Opens the window with made-up models.
//!
//! `--live` changes the model 10 times a second, with 200 lines of conversation.
//!
//! `cargo run -p atc-ui --example preview -- [scene] [--page N] [--size WxH] [--scale S] [--shot file.png] [--place X,Y,W,H] [--live]`
//! Scenes: idle, taxi, flight, stopped, compact, novoice, proposal, squawk, nodll, end. Pages: 0 flight, 1 settings, 2 about.

use std::sync::Arc;
use std::sync::mpsc::channel;

use atc_contracts::atc::{LogLine, Origin, Phase, Role, Speaker, Station};
use atc_contracts::geo::{LatLon, Xy};
use atc_contracts::guard::SimCommand;
use atc_contracts::sim::{FlightPlan, FlightRules, Hz, Waypoint};
use atc_contracts::ui::*;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let option = |name: &str| {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1).cloned()
    };
    let scene = args
        .first()
        .filter(|a| !a.starts_with("--"))
        .map_or("taxi", |a| a);
    let mut model = match scene {
        "idle" => idle(),
        "taxi" | "compact" => taxi(),
        "flight" => flight(),
        "novoice" => UiModel {
            voice: VoiceStatus::NotInstalled,
            ..idle()
        },
        "proposal" => proposal(),
        "nodll" => UiModel {
            alerts: vec!["Falta a SimConnect.dll, a peça da Microsoft.".into()],
            ..idle()
        },
        "end" => end(),
        "squawk" => UiModel {
            proposals: vec![Proposal {
                id: 9,
                cmd: SimCommand::SetSquawk { code: 5767 },
                text: "Transponder 5767?".into(),
                expires: 99999.0,
            }],
            ..taxi()
        },
        "stopped" => UiModel {
            stopped: true,
            ..taxi()
        },
        other => return Err(format!("unknown scene: {other}")),
    };
    // The scenes are written newest first; the model lists the oldest first.
    model.strips.reverse();
    let model = Arc::new(model);
    let settings = Settings {
        compact: scene == "compact" || args.iter().any(|a| a == "--compact"),
        ui_scale: option("--scale")
            .and_then(|s| s.parse().ok())
            .unwrap_or(1.0),
        window: option("--place").and_then(|p| {
            let n: Vec<i32> = p.split(',').filter_map(|n| n.parse().ok()).collect();
            let &[x, y, w, h] = n.as_slice() else {
                return None;
            };
            Some(WindowPlace {
                x,
                y,
                width: w.unsigned_abs(),
                height: h.unsigned_abs(),
                maximized: false,
            })
        }),
        ..Settings::default()
    };
    let (commands, received) = channel();
    let live = args.iter().any(|a| a == "--live");
    let mut n = 0;
    let mut shown: Option<Arc<UiModel>> = None;
    let mut model = model;
    let source = move || {
        for c in received.try_iter() {
            println!("{c:?}");
            apply(Arc::make_mut(&mut model), &c);
        }
        if !live {
            let same = shown.as_ref().is_some_and(|s| Arc::ptr_eq(s, &model));
            shown = Some(model.clone());
            return (!same).then(|| model.clone());
        }
        n += 1;
        Some(Arc::new(moving(&model, n)))
    };

    if let Some(file) = option("--shot") {
        let page = option("--page").and_then(|p| p.parse().ok()).unwrap_or(0);
        let size = option("--size").and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        });
        let (w, h, rgba) = atc_ui::snapshot(source, settings, page, size)?;
        let out = std::fs::File::create(&file).map_err(|e| e.to_string())?;
        let mut png = png::Encoder::new(std::io::BufWriter::new(out), w, h);
        png.set_color(png::ColorType::Rgba);
        let mut png = png.write_header().map_err(|e| e.to_string())?;
        png.write_image_data(&rgba).map_err(|e| e.to_string())?;
        println!("{w}x{h}");
        return Ok(());
    }
    atc_ui::run(source, commands, settings)
}

/// Enough of the real session to try the controls.
fn apply(m: &mut UiModel, c: &UiCommand) {
    match c {
        UiCommand::Tune { com, hz, active } => {
            if let Some(r) = m.radios.iter_mut().find(|r| r.index == *com) {
                *(if *active {
                    &mut r.active
                } else {
                    &mut r.standby
                }) = *hz;
            }
        }
        UiCommand::Swap { com } => {
            if let Some(r) = m.radios.iter_mut().find(|r| r.index == *com) {
                std::mem::swap(&mut r.active, &mut r.standby);
            }
        }
        UiCommand::SetPmLevel(level) => m.pm_level = *level,
        _ => {}
    }
}

fn station(airport: &str, role: Role, name: &str, freq: Hz) -> Station {
    Station {
        id: format!("{airport}:{role:?}:{freq}"),
        airport: airport.into(),
        role,
        freq,
        name: name.into(),
        pos: LatLon { lat: 0.0, lon: 0.0 },
        elev_ft: 0.0,
        role_by_name: false,
    }
}

fn strip(
    station: &str,
    title: &str,
    state: StripState,
    items: &[(&str, &str, ItemCheck)],
) -> Strip {
    Strip {
        station: station.into(),
        title: title.into(),
        state,
        items: items
            .iter()
            .map(|&(label, value, check)| StripItem {
                label: label.into(),
                value: value.into(),
                check,
            })
            .collect(),
    }
}

fn cue(title: &str, say: &str, primary: bool) -> Cue {
    Cue {
        title: title.into(),
        say: say.into(),
        primary,
    }
}

fn atc(station: &str) -> Speaker {
    Speaker::Atc {
        station: station.into(),
    }
}

fn log(lines: &[(f64, Speaker, &str)]) -> Vec<LogLine> {
    lines
        .iter()
        .map(|(t, speaker, text)| LogLine {
            t: *t,
            speaker: speaker.clone(),
            freq: None,
            text: (*text).into(),
        })
        .collect()
}

fn idle() -> UiModel {
    UiModel {
        inputs: vec!["Grupo de microfones do computador (Tecnologia de som inteligente para microfones digitais)".into(), "Headset".into()],
        outputs: vec!["Alto-falantes".into(), "Headset".into()],
        memory: MemoryUse {
            app_mb: 8.0,
            voice_mb: None,
        },
        ..UiModel::default()
    }
}

/// The `n`-th tenth of a second of a scene.
fn moving(start: &UiModel, n: u32) -> UiModel {
    let mut m = start.clone();
    let t = f64::from(n) / 10.0;
    m.now += t;
    if let Some((p, _)) = &mut m.overlay.aircraft {
        p.x += (t * 6.0) % 600.0;
    }
    if let Some(a) = &mut m.aircraft {
        a.alt_ft += 100.0 * (t / 5.0).sin();
        a.gs_kt += 3.0 * t.sin();
        a.dest_nm = a.dest_nm.map(|nm| nm - (t * 0.07) % 30.0);
    }
    // One more line every two seconds, always 200.
    let first = n as usize / 20;
    m.log = (first..first + 200)
        .map(|i| {
            let mut line = start.log[i % start.log.len()].clone();
            line.t = i as f64 * 2.0;
            line
        })
        .collect();
    m
}

fn taxi() -> UiModel {
    use ItemCheck::{Info, Ok, Pending, Wrong};
    let ground = station("ZZAA", Role::Ground, "Aurora Ground", 121_900_000);
    let tower = station("ZZAA", Role::Tower, "Aurora Tower", 118_700_000);
    UiModel {
        conn: Conn::Connected {
            sim: "demonstração".into(),
        },
        demo: true,
        time_scale: 4.0,
        clock_held: true,
        callsign: "N123AB".into(),
        airport: Some("ZZAA".into()),
        phase: Phase::TaxiOut,
        aircraft: Some(AircraftSummary {
            title: "Demo".into(),
            on_ground: true,
            alt_ft: 1210.0,
            gs_kt: 12.0,
            vs_fpm: 0.0,
            hdg_mag: 90.0,
            squawk: Some(4271),
            dest_nm: Some(82.4),
            dest_bearing_mag: Some(87.0),
        }),
        radios: vec![
            UiRadio {
                index: 1,
                active: 121_900_000,
                standby: 118_700_000,
                station: Some("Aurora Ground".into()),
                status: UiStation::Resolved,
            },
            UiRadio {
                index: 2,
                active: 122_800_000,
                standby: 121_500_000,
                station: None,
                status: UiStation::Unknown,
            },
        ],
        transmitter: Some(1),
        active: Some(ground),
        expected: Some(tower),
        strips: vec![
            strip(
                "Aurora Ground",
                "Táxi até a pista 27",
                StripState::Pending,
                &[
                    ("Pista", "27", Ok),
                    ("Antes da", "27", Pending),
                    ("Cruzar", "04", Wrong),
                    ("QNH", "1013", Info),
                    ("Via", "A, B, B2, K", Info),
                ],
            ),
            strip(
                "Aurora Ground",
                "Empurrar do portão",
                StripState::Done,
                &[("Proa", "090", Info)],
            ),
            strip(
                "Aurora Clearance",
                "Autorização do voo",
                StripState::Done,
                &[
                    ("Até", "ZZBB", Ok),
                    ("Altitude", "5.000 pés", Ok),
                    ("Transponder", "4271", Ok),
                ],
            ),
            strip(
                "Aurora Clearance",
                "Autorização do voo",
                StripState::Superseded,
                &[("Até", "ZZBB", Ok), ("Altitude", "4.000 pés", Ok)],
            ),
        ],
        cues: vec![
            cue(
                "Repetir a instrução",
                "Runway 27, hold short runway 27, N123AB",
                true,
            ),
            cue(
                "Pedir para esperar",
                "Aurora Ground, N123AB, holding position",
                false,
            ),
            cue(
                "Pedir ajuda no caminho",
                "Aurora Ground, N123AB, request progressive taxi",
                false,
            ),
            cue(
                "Testar o rádio",
                "Aurora Ground, N123AB, radio check",
                false,
            ),
        ],
        log: log(&[
            (12.0, Speaker::System, "Voo de demonstração iniciado."),
            (
                31.0,
                Speaker::Pilot,
                "Aurora Clearance, N123AB, request IFR clearance to ZZBB",
            ),
            (
                38.0,
                atc("Aurora Clearance"),
                "N123AB, cleared to ZZBB, runway 27, climb 5000 feet, squawk 4271",
            ),
            (
                46.0,
                Speaker::Pm,
                "Cleared to ZZBB, runway 27, 5000 feet, squawk 4271, N123AB",
            ),
            (52.0, atc("Aurora Clearance"), "N123AB, readback correct"),
            (
                75.0,
                Speaker::Intercom,
                "Próximo passo: chame Aurora Ground em 121.900 para pedir o táxi.",
            ),
            (90.0, Speaker::Pilot, "Aurora Ground, N123AB, request taxi"),
            (
                97.0,
                atc("Aurora Ground"),
                "N123AB, taxi to runway 27 via A, B, B2, K, cross runway 04, hold short runway 27, QNH 1013",
            ),
        ]),
        map: Some(Arc::new(airport_map())),
        overlay: MapOverlay {
            aircraft: Some((
                Xy {
                    x: 260.0,
                    y: -200.0,
                },
                90.0,
            )),
            route: [
                (150.0, -330.0),
                (150.0, -200.0),
                (900.0, -200.0),
                (1150.0, -100.0),
                (1150.0, -62.0),
            ]
            .map(|(x, y)| Xy { x, y })
            .to_vec(),
            traffic: vec![(Xy { x: 700.0, y: 0.0 }, 270.0)],
            hold: Some(Xy {
                x: 1150.0,
                y: -62.0,
            }),
        },
        alerts: vec!["O rádio COM2 está numa frequência sem estação.".into()],
        voice: VoiceStatus::Ready,
        plan: FlightPlan {
            rules: Some(FlightRules::Ifr),
            origin: Some("ZZAA".into()),
            destination: Some("ZZBB".into()),
            cruise_ft: Some(9000),
            waypoints: [("ZZAA", 0.0), ("ZZBB", 2.0)]
                .map(|(id, lon)| Waypoint {
                    id: id.into(),
                    pos: Some(LatLon { lat: 0.0, lon }),
                })
                .to_vec(),
            source: Origin::User,
        },
        assigned_squawk: Some(4271),
        now: 100.0,
        ..idle()
    }
}

fn airport_map() -> MapModel {
    let xy = |x: f64, y: f64| Xy { x, y };
    let edge = |name: &str, a: Xy, b: Xy| MapEdge {
        a,
        b,
        width_m: 20.0,
        name: (!name.is_empty()).then(|| name.into()),
    };
    MapModel {
        icao: "ZZAA".into(),
        runways: vec![
            MapRunway {
                a: xy(-1200.0, 0.0),
                b: xy(1200.0, 0.0),
                width_m: 45.0,
                name_a: "09".into(),
                name_b: "27".into(),
            },
            MapRunway {
                a: xy(300.0, -700.0),
                b: xy(900.0, 500.0),
                width_m: 30.0,
                name_a: "04".into(),
                name_b: "22".into(),
            },
        ],
        taxiways: vec![
            edge("A", xy(150.0, -330.0), xy(150.0, -200.0)),
            edge("B", xy(-1150.0, -200.0), xy(900.0, -200.0)),
            edge("B2", xy(900.0, -200.0), xy(1150.0, -100.0)),
            edge("K", xy(1150.0, -100.0), xy(1150.0, 0.0)),
            edge("C", xy(-1150.0, -200.0), xy(-1150.0, 0.0)),
            edge("", xy(-200.0, -330.0), xy(400.0, -330.0)),
        ],
        stands: (0..6)
            .map(|i| MapStand {
                pos: xy(-150.0 + 100.0 * f64::from(i), -380.0),
                radius_m: 18.0,
                name: format!("{}", i + 1),
            })
            .collect(),
        holds: vec![xy(1150.0, -62.0), xy(-1150.0, -62.0)],
        frame_ref: LatLon { lat: 0.0, lon: 0.0 },
    }
}

fn flight() -> UiModel {
    use ItemCheck::{Info, Ok};
    let center = station("ZZAA", Role::Center, "Boreal Center", 128_350_000);
    let approach = station("ZZBB", Role::Approach, "Cristal Approach", 119_100_000);
    let other = station("ZZCC", Role::Approach, "Delta Approach", 119_100_000);
    UiModel {
        demo: false,
        conn: Conn::Connected {
            sim: "MSFS 2020".into(),
        },
        phase: Phase::Enroute,
        airport: None,
        aircraft: Some(AircraftSummary {
            title: "Demo".into(),
            on_ground: false,
            alt_ft: 9003.0,
            gs_kt: 242.0,
            vs_fpm: 0.0,
            hdg_mag: 84.0,
            squawk: Some(1200),
            dest_nm: Some(38.2),
            dest_bearing_mag: Some(87.0),
        }),
        radios: vec![
            UiRadio {
                index: 1,
                active: 128_350_000,
                standby: 119_100_000,
                station: Some("Boreal Center".into()),
                status: UiStation::Resolved,
            },
            UiRadio {
                index: 2,
                active: 119_100_000,
                standby: 121_500_000,
                station: None,
                status: UiStation::Ambiguous(vec![approach.clone(), other]),
            },
        ],
        active: Some(center),
        expected: Some(approach),
        strips: vec![
            strip(
                "Boreal Center",
                "Trocar de controlador",
                StripState::Pending,
                &[
                    ("Chamar", "Cristal Approach", Info),
                    ("Frequência", "119.100", ItemCheck::Pending),
                ],
            ),
            strip(
                "Boreal Center",
                "Subir",
                StripState::Done,
                &[("Altitude", "9.000 pés", Ok)],
            ),
            strip(
                "Aurora Tower",
                "Decolagem",
                StripState::Done,
                &[("Pista", "27", Ok)],
            ),
            strip(
                "Aurora Clearance",
                "Autorização do voo",
                StripState::Done,
                &[("Até", "ZZBB", Ok), ("Transponder", "4271", Ok)],
            ),
        ],
        cues: vec![
            cue(
                "Repetir a frequência",
                "Cristal Approach, 119.100, N123AB",
                true,
            ),
            cue(
                "Pedir para descer",
                "Boreal Center, N123AB, request descent",
                false,
            ),
        ],
        map: None,
        overlay: MapOverlay::default(),
        proposals: vec![Proposal {
            id: 7,
            cmd: SimCommand::SetStandby {
                com: 1,
                hz: 119_100_000,
            },
            text: "Colocar 119.100 (Cristal Approach) na espera do COM1?".into(),
            expires: 1830.0,
        }],
        alerts: vec![],
        log: log(&[
            (
                1702.0,
                atc("Boreal Center"),
                "N123AB, climb and maintain 9000 feet",
            ),
            (
                1709.0,
                Speaker::Pilot,
                "Climb and maintain 9000 feet, N123AB",
            ),
            (
                1795.0,
                atc("Boreal Center"),
                "N123AB, contact Cristal Approach on 119.100",
            ),
            (
                1800.0,
                Speaker::Intercom,
                "Posso deixar 119.100 na espera do COM1. Você aceita?",
            ),
        ]),
        now: 1811.0,
        pm_level: 2,
        ..taxi()
    }
}

/// Parked after the whole flight.
fn end() -> UiModel {
    let mut m = taxi();
    m.phase = Phase::Parked;
    m.cues.clear();
    m.strips.iter_mut().for_each(|s| s.state = StripState::Done);
    m.strips.push(Strip {
        station: "Boreal Tower".into(),
        title: "Pouso".into(),
        items: vec![StripItem {
            label: "Vento".into(),
            value: "160/7".into(),
            check: ItemCheck::Info,
        }],
        state: StripState::Done,
    });
    m
}

fn proposal() -> UiModel {
    let mut m = flight();
    // Only the proposal in the way: the second radio is off.
    m.radios[1].status = UiStation::Off;
    UiModel {
        voice: VoiceStatus::NotInstalled,
        has_api_key: true,
        ..m
    }
}
