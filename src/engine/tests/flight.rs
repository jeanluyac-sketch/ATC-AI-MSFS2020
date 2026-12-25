//! A whole flight from stand to stand, everything through text (doc 05 §17).

mod common;

use atc_airport::Resolution;
use atc_airport::ResolveCtx;
use atc_contracts::atc::{Phase, Profile};
use atc_engine::{Alert, EngineConfig, Output};
use common::Bench;

const LIMIT_S: f64 = 4000.0;

fn numbers(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_digit() && c != '.')
        .map(|n| n.trim_matches('.').to_string())
        .filter(|n| !n.is_empty())
        .collect()
}

fn check(b: &Bench, outs: &[Output]) {
    for o in outs {
        match o {
            Output::Say {
                station, rendered, ..
            } => {
                let w = b.world();
                let heard = b.radios.com.iter().any(|r| {
                    let ctx = ResolveCtx {
                        pos: w.ac.pos,
                        alt_msl_ft: w.ac.alt_msl_ft,
                        on_ground: w.ac.on_ground,
                        phase: b.phase(),
                        expected: Some(&station.id),
                        choice: None,
                    };
                    matches!(b.airports.resolve(r, &ctx),
                        Resolution::Resolved { station: s, .. } if s.id == station.id)
                });
                assert!(
                    heard,
                    "{} is not on the frequency\n{}",
                    station.name,
                    b.text()
                );
                let known: Vec<String> = rendered
                    .grounding
                    .numbers
                    .iter()
                    .flat_map(|n| numbers(n))
                    .chain(rendered.grounding.names.iter().flat_map(|n| numbers(n)))
                    .collect();
                for n in numbers(&rendered.written) {
                    assert!(known.contains(&n), "{n} has no source: {rendered:?}");
                }
            }
            Output::Alert(
                a @ (Alert::Incursion { .. } | Alert::Desync { .. } | Alert::LostComm),
            ) => {
                panic!("{a:?}\n{}", b.text())
            }
            _ => {}
        }
    }
}

fn fly(seed: u64) -> Bench {
    finish(Bench::new(seed))
}

fn finish(mut b: Bench) -> Bench {
    while !b.engine.view().ended {
        assert!(b.now < LIMIT_S, "never parked\n{}", b.text());
        let outs = b.step();
        check(&b, &outs);
    }
    b
}

#[test]
fn stand_to_stand_with_every_seed() {
    for seed in 0..4 {
        let b = fly(seed);
        if let Ok(dir) = std::env::var("ATC_TRANSCRIPTS") {
            std::fs::write(format!("{dir}/flight_{seed}.txt"), b.text()).unwrap();
        }
        let w = b.world();
        let at = b.airports.containing(w.ac.pos).expect("at an airport");
        assert_eq!(at.icao, "ZZBB");
        assert!(at.locate(w.ac).stand.is_some());
        assert_eq!(b.phase(), Phase::Parked);
        assert!(b.engine.view().active.is_none());
        assert!(
            !b.all.iter().any(|o| matches!(o, Output::ReadbackBad(_))),
            "the crew reads back well\n{}",
            b.text()
        );
    }
}

#[test]
fn the_same_flight_twice_is_identical() {
    let (a, b) = (fly(1), fly(1));
    assert_eq!(a.text(), b.text());
    assert_eq!(format!("{:?}", a.all), format!("{:?}", b.all));
}

#[test]
fn the_other_phraseology_profiles_reach_the_stand_too() {
    for profile in [Profile::DeceaPt, Profile::FaaEn] {
        let cfg = EngineConfig {
            profile,
            ..EngineConfig::default()
        };
        let b = finish(Bench::with(0, cfg, true));
        if let Ok(dir) = std::env::var("ATC_TRANSCRIPTS") {
            std::fs::write(format!("{dir}/flight_{profile:?}.txt"), b.text()).unwrap();
        }
        let bad = |o: &Output| matches!(o, Output::ReadbackBad(_));
        assert!(!b.all.iter().any(bad), "{}", b.text());
    }
}
