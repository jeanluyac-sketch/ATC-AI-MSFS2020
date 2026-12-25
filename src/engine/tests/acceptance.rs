//! Acceptance tests that try to make the engine go wrong (blueprint §§6 and 10, doc 05).
//! A test marked `ignore = "BUG: ..."` shows a defect that is still open.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use atc_airport::{Airport, Resolution, ResolveCtx, synthetic};
use atc_contracts::atc::{Action, Phase, Role};
use atc_contracts::geo::{LatLon, distance_nm, norm360, offset};
use atc_contracts::sim::TrafficTarget;
use atc_engine::{Alert, Engine, EngineConfig, Output, Pm, PmAct, PmConfig, PilotTx, TxFrom, World};
use atc_phrase::{Intent, PmOrder};
use atc_sim::demo::{DemoOrder, Fault};
use common::{Bench, DT, alerts, said};

// --- helpers ---------------------------------------------------------------------------------

fn manual() -> Bench {
    Bench::with(0, EngineConfig::default(), false)
}

fn crew_off(b: &mut Bench) {
    b.pm_cfg.autopilot_crew = false;
    b.pm_cfg.reads_back = false;
    b.pm_cfg.level = 1;
}

/// Holding short of 27, Tower tuned, not yet called.
fn at_the_hold() -> Bench {
    let mut b = Bench::new(0);
    b.run_until(900.0, |b| b.phase() == Phase::HoldingShort);
    b.run_until(60.0, |b| {
        b.engine.view().active.is_none() && b.engine.view().handoff.is_some()
    });
    crew_off(&mut b);
    b.step();
    b
}

/// Take-off clearance said and not read back.
fn takeoff_pending() -> Bench {
    let mut b = at_the_hold();
    let outs = b.say_cue("Pronto para decolar");
    assert_eq!(said(&outs), ["Takeoff"], "{}", b.text());
    b
}

/// Just before the Tower of ZZBB is called, on final.
fn on_tower_final() -> Bench {
    let mut b = Bench::new(0);
    b.run_until(3500.0, |b| b.phase() == Phase::Final);
    let tower = b.station("ZZBB", Role::Tower).freq;
    b.run_until(120.0, |b| b.radios.com[0].active == tower);
    crew_off(&mut b);
    // Low enough for a climb to count as a go-around.
    b.run_until(600.0, |b| b.world().ac.alt_agl_ft < 1300.0);
    b
}

fn land_pending() -> Bench {
    let mut b = on_tower_final();
    let outs = b.pilot("Boreal Tower, ZZ-DMO, established on final, runway 15");
    assert_eq!(said(&outs), ["Land"], "{}", b.text());
    b
}

fn block(b: &mut Bench, icao: &str, end: &str) {
    b.sim
        .inject(Fault::RunwayBlocked(Some((icao.into(), end.into()))));
    b.run(1.0);
}

/// `nm` before the threshold of `end`, on the glide path.
fn traffic_on_final(b: &Bench, icao: &str, end: &str, nm: f64) -> TrafficTarget {
    let a = b.airports.get(icao).unwrap();
    let e = a.end(end).unwrap().end;
    TrafficTarget {
        id: 900,
        pos: offset(
            a.frame.to_latlon(e.threshold),
            norm360(e.heading_true + 180.0),
            nm,
        ),
        alt_ft: a.elev_ft + 318.0 * nm,
        hdg_true: e.heading_true,
        gs_kt: 120.0,
        on_ground: false,
        kind: "C172".into(),
    }
}

fn runway_clearance(a: &Action) -> bool {
    matches!(
        a,
        Action::LineUp { .. }
            | Action::Takeoff { .. }
            | Action::VfrTakeoff { .. }
            | Action::Land { .. }
            | Action::TouchAndGo { .. }
            | Action::CrossRunway { .. }
    )
}

fn issued_runway(outs: &[Output]) -> bool {
    outs.iter()
        .any(|o| matches!(o, Output::Issued(a) if runway_clearance(a)))
}

fn numbers(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_digit() && c != '.')
        .map(|n| n.trim_matches('.').to_string())
        .filter(|n| !n.is_empty())
        .collect()
}

/// Invariants of blueprint §6 and §10 over outputs produced at the current world.
fn invariants(b: &Bench, outs: &[Output], ctx: &str) {
    let w = b.world();
    for o in outs {
        match o {
            Output::Say {
                station,
                rendered,
                action,
            } => {
                let heard = b.radios.com.iter().any(|r| {
                    let c = ResolveCtx {
                        pos: w.ac.pos,
                        alt_msl_ft: w.ac.alt_msl_ft,
                        on_ground: w.ac.on_ground,
                        phase: b.phase(),
                        expected: Some(&station.id),
                        choice: None,
                    };
                    matches!(b.airports.resolve(r, &c),
                        Resolution::Resolved { station: s, .. } if s.id == station.id)
                });
                assert!(
                    heard,
                    "{ctx}: {} is not on a tuned frequency\n{}",
                    station.name,
                    b.text()
                );
                let known: Vec<String> = rendered
                    .grounding
                    .numbers
                    .iter()
                    .chain(rendered.grounding.names.iter())
                    .flat_map(|n| numbers(n))
                    .collect();
                for n in numbers(&rendered.written) {
                    assert!(known.contains(&n), "{ctx}: {n} has no source {rendered:?}");
                }
                if runway_clearance(action) {
                    let ok = match action {
                        Action::CrossRunway { .. } => {
                            matches!(station.role, Role::Ground | Role::Tower)
                        }
                        _ => station.role == Role::Tower,
                    };
                    assert!(ok, "{ctx}: {action:?} by {:?}\n{}", station.role, b.text());
                }
            }
            Output::Issued(a) if runway_clearance(a) => {
                let phase = b.phase();
                let ok = match a {
                    Action::LineUp { .. } => {
                        matches!(phase, Phase::HoldingShort | Phase::LinedUp)
                    }
                    Action::Takeoff { .. } | Action::VfrTakeoff { .. } => matches!(
                        phase,
                        Phase::HoldingShort | Phase::LinedUp | Phase::TakeoffRoll
                    ),
                    Action::Land { .. } | Action::TouchAndGo { .. } => phase == Phase::Final,
                    _ => matches!(phase, Phase::TaxiOut | Phase::TaxiIn | Phase::HoldingShort),
                };
                assert!(ok, "{ctx}: {a:?} in {phase:?}\n{}", b.text());
            }
            _ => {}
        }
    }
    let v = b.engine.view();
    if let (Some(a), Some(h)) = (&v.active, &v.handoff) {
        assert_ne!(a.id, h.id, "{ctx}: hands off to itself");
    }
}

fn no_runway_on_occupied(b: &Bench, outs: &[Output], ctx: &str) {
    for o in outs {
        let Output::Issued(action) = o else { continue };
        let end = match action {
            Action::LineUp { runway }
            | Action::Takeoff { runway, .. }
            | Action::VfrTakeoff { runway, .. }
            | Action::Land { runway, .. }
            | Action::TouchAndGo { runway, .. }
            | Action::CrossRunway { runway } => runway,
            _ => continue,
        };
        for a in b.airports.loaded() {
            if distance_nm(a.pos, b.world().ac.pos) > 12.0 {
                continue;
            }
            let Some(r) = a.runways.iter().find(|r| r.is(end)) else {
                continue;
            };
            let busy = b
                .traffic
                .iter()
                .any(|t| t.on_ground && r.contains(a.frame.to_local(t.pos), 0.0));
            assert!(!busy, "{ctx}: {action:?} with the runway occupied\n{}", b.text());
        }
    }
}

fn ask(b: &Bench, w: &World, text: &str, com: u8) -> (atc_engine::TurnPlan, Engine, Vec<Output>) {
    let tx = PilotTx {
        text: text.into(),
        from: TxFrom::Pilot,
        com,
        low_confidence: false,
    };
    let plan = b.engine.plan_turn(w, &tx);
    let mut e = b.engine.clone();
    let outs = e.apply(w, &plan, plan.default, None);
    (plan, e, outs)
}

// --- 1. safety: runway -----------------------------------------------------------------------

#[test]
#[ignore = "BUG: a take-off clearance stays in force when the runway becomes occupied"]
fn takeoff_is_cancelled_when_the_runway_becomes_occupied() {
    let mut b = takeoff_pending();
    b.obeys = false;
    b.say_cue("Cotejar");
    b.run(2.0);
    block(&mut b, "ZZAA", "27");
    let outs = b.run(20.0);
    assert!(said(&outs).contains(&"HoldPosition"), "{}", b.text());
}

#[test]
#[ignore = "BUG: an unread take-off clearance is repeated by T1 onto an occupied runway"]
fn an_unread_takeoff_is_not_repeated_onto_an_occupied_runway() {
    let mut b = takeoff_pending();
    block(&mut b, "ZZAA", "27");
    let outs = b.run(60.0);
    assert!(!said(&outs).contains(&"Takeoff"), "{}", b.text());
}

#[test]
#[ignore = "BUG: an unread landing clearance blocks the go-around when the runway is occupied"]
fn an_occupied_runway_ends_in_go_around_even_with_the_landing_unread() {
    let mut b = land_pending();
    b.order(DemoOrder::Land);
    block(&mut b, "ZZBB", "15");
    let outs = b.run_until(900.0, |b| b.phase() != Phase::Final);
    assert!(said(&outs).contains(&"GoAround"), "{}", b.text());
    assert!(!said(&outs).contains(&"Land"), "{}", b.text());
}

#[test]
fn an_occupied_runway_ends_in_go_around_after_the_landing_was_read_back() {
    let mut b = land_pending();
    b.obeys = false;
    b.say_cue("Cotejar");
    block(&mut b, "ZZBB", "15");
    let outs = b.run(20.0);
    assert!(said(&outs).contains(&"GoAround"), "{}", b.text());
}

#[test]
#[ignore = "BUG: 'say again' issues the take-off clearance anew on an occupied runway"]
fn say_again_does_not_repeat_takeoff_onto_an_occupied_runway() {
    let mut b = takeoff_pending();
    b.obeys = false;
    b.say_cue("Cotejar");
    block(&mut b, "ZZAA", "27");
    let outs = b.pilot("Aurora Tower, ZZ-DMO, say again");
    assert!(!said(&outs).contains(&"Takeoff"), "{}", b.text());
}

#[test]
#[ignore = "BUG: a late read-back puts a take-off in force over an occupied runway"]
fn a_readback_over_an_occupied_runway_does_not_put_takeoff_in_force() {
    let mut b = takeoff_pending();
    b.obeys = false;
    block(&mut b, "ZZAA", "27");
    let outs = b.say_cue("Cotejar");
    let acked = outs
        .iter()
        .any(|o| matches!(o, Output::Acknowledged(Action::Takeoff { .. })));
    assert!(!acked, "{}", b.text());
}

#[test]
#[ignore = "BUG: traffic on final to the opposite runway end is ignored"]
fn no_takeoff_against_traffic_on_final_from_the_other_end() {
    let mut b = at_the_hold();
    b.extra = vec![traffic_on_final(&b, "ZZAA", "09", 2.0)];
    b.run(1.0);
    let outs = b.say_cue("Pronto para decolar");
    assert!(!issued_runway(&outs), "{}", b.text());
}

#[test]
#[ignore = "BUG: the plan key ignores traffic on final, so a stale plan clears take-off"]
fn a_plan_made_before_traffic_appeared_on_final_is_decided_again() {
    let mut b = at_the_hold();
    let text = "Aurora Tower, ZZ-DMO, ready for departure, runway 27";
    let plan = b.plan_text(text, TxFrom::Pilot);
    assert_eq!(plan.options[plan.default].action.name(), "Takeoff");
    b.extra = vec![traffic_on_final(&b, "ZZAA", "27", 1.0)];
    b.run(1.0);
    let mut e = b.engine.clone();
    let outs = e.apply(&b.world(), &plan, plan.default, None);
    assert!(!said(&outs).contains(&"Takeoff"), "{:?}", said(&outs));
}

#[test]
#[ignore = "BUG: after 'hold position' the earlier take-off clearance is still in force"]
fn hold_position_cancels_the_takeoff_clearance() {
    let mut b = takeoff_pending();
    b.obeys = false;
    b.say_cue("Cotejar");
    block(&mut b, "ZZAA", "27");
    let outs = b.pilot("Aurora Tower, ZZ-DMO, ready for departure, runway 27");
    assert_eq!(said(&outs), ["HoldPosition"], "{}", b.text());
    b.order(DemoOrder::Takeoff {
        icao: "ZZAA".into(),
        runway: "27".into(),
    });
    let outs = b.run_until(120.0, |b| b.phase() == Phase::InitialClimb);
    let warned = alerts(&outs)
        .iter()
        .any(|a| matches!(a, Alert::Incursion { .. }));
    assert!(warned, "took off after 'hold position' unnoticed\n{}", b.text());
}

fn abort(b: &mut Bench) {
    b.run_until(120.0, |b| {
        b.phase() == Phase::TakeoffRoll && b.world().ac.gs_kt > 50.0
    });
    b.order(DemoOrder::Hold);
    b.run_until(30.0, |b| b.phase() == Phase::RejectedTakeoff);
}

#[test]
#[ignore = "BUG: after a rejected take-off 'say again' clears for take-off again"]
fn say_again_after_a_rejected_takeoff_does_not_clear_again() {
    let mut b = takeoff_pending();
    b.say_cue("Cotejar");
    abort(&mut b);
    let outs = b.pilot("Aurora Tower, ZZ-DMO, say again");
    assert!(!said(&outs).contains(&"Takeoff"), "{}", b.text());
}

#[test]
fn an_unread_takeoff_is_not_repeated_after_a_rejected_takeoff() {
    let mut b = takeoff_pending();
    b.order(DemoOrder::Takeoff {
        icao: "ZZAA".into(),
        runway: "27".into(),
    });
    abort(&mut b);
    let outs = b.run(40.0);
    assert!(!said(&outs).contains(&"Takeoff"), "{}", b.text());
}

#[test]
#[ignore = "BUG: airborne, 'say again' issues the take-off clearance again"]
fn say_again_after_lift_off_does_not_issue_takeoff_again() {
    let mut b = takeoff_pending();
    b.say_cue("Cotejar");
    b.run_until(120.0, |b| b.phase() == Phase::InitialClimb);
    let outs = b.pilot("Aurora Tower, ZZ-DMO, say again");
    assert!(!issued_runway(&outs), "{}", b.text());
}

#[test]
#[ignore = "BUG: an unread landing clearance is repeated after the aircraft went around"]
fn an_unread_landing_is_not_repeated_during_a_go_around() {
    let mut b = land_pending();
    b.order(DemoOrder::GoAround { alt_ft: 6000.0 });
    b.run_until(60.0, |b| b.phase() == Phase::GoAround);
    let outs = b.run(40.0);
    assert!(!said(&outs).contains(&"Land"), "{}", b.text());
}

#[test]
#[ignore = "BUG: after a go-around 'say again' clears to land again"]
fn say_again_after_a_go_around_does_not_clear_to_land() {
    let mut b = land_pending();
    b.say_cue("Cotejar");
    b.order(DemoOrder::GoAround { alt_ft: 6000.0 });
    b.run_until(60.0, |b| b.phase() == Phase::GoAround);
    let outs = b.pilot("Boreal Tower, ZZ-DMO, say again");
    assert!(!said(&outs).contains(&"Land"), "{}", b.text());
}

#[test]
#[ignore = "BUG: a runway crossing clearance is repeated onto an occupied runway"]
fn an_unread_crossing_is_not_repeated_onto_an_occupied_runway() {
    let mut b = manual();
    let a = b.airports.get("ZZAA").unwrap();
    let s = a.stands.iter().find(|s| s.name == "5").unwrap();
    let pos = a.frame.to_latlon(s.pos);
    b.sim.inject(Fault::Teleport(pos, 0.0));
    b.run(2.0);
    b.tune_role("ZZAA", Role::Ground);
    b.pilot("Aurora Ground, ZZ-DMO, request taxi");
    b.say_cue("Cotejar");
    b.run_until(400.0, |b| {
        matches!(b.engine.view().pending, Some(Action::CrossRunway { .. }))
    });
    block(&mut b, "ZZAA", "04");
    let outs = b.run(40.0);
    assert!(!said(&outs).contains(&"CrossRunway"), "{}", b.text());
}

#[test]
fn an_airport_without_a_tower_clears_nobody_for_the_runway() {
    let mut b = Bench::new(0);
    for (mut raw, gone) in [
        (synthetic::alpha(), "Tower"),
        (synthetic::bravo(), "Tower"),
    ] {
        raw.freqs.retain(|f| !f.name.contains(gone));
        let airport = Airport::build(&raw, b.airports.convention());
        let pos = b.world().ac.pos;
        b.airports.insert(airport, pos);
    }
    for i in 0..5000 {
        let outs = b.step();
        assert!(!issued_runway(&outs), "{}", b.text());
        if i % 200 == 0 {
            for text in ["ZZ-DMO, ready for departure", "ZZ-DMO, request landing"] {
                let outs = b.pilot(text);
                assert!(!issued_runway(&outs), "{}", b.text());
            }
        }
    }
}

#[test]
fn a_teleport_drops_an_unread_takeoff_clearance() {
    let mut b = takeoff_pending();
    let a = b.airports.get("ZZBB").unwrap();
    let pos = a.frame.to_latlon(a.stands[0].pos);
    b.sim.inject(Fault::Teleport(pos, 0.0));
    let outs = b.run(60.0);
    assert!(b.engine.view().pending.is_none(), "{}", b.text());
    assert!(!issued_runway(&outs));
}

#[test]
fn nobody_but_the_cleared_aircraft_can_read_the_takeoff_back() {
    let mut b = takeoff_pending();
    for text in [
        "Runway 27, cleared for takeoff, PT-XYZ",
        "PT-XYZ, runway 27, cleared for takeoff",
    ] {
        let outs = b.pilot(text);
        assert!(
            !outs.iter().any(|o| matches!(o, Output::Acknowledged(_))),
            "{}",
            b.text()
        );
    }
}

// --- 1/4. safety: who answers ----------------------------------------------------------------

#[test]
#[ignore = "BUG: noise or another call sign on any frequency takes the aircraft over and drops the pending clearance"]
fn a_transmission_that_says_nothing_does_not_change_the_controller() {
    for (text, low) in [
        ("Aurora Tower, ZZ-DMO, banana banana", false),
        ("Aurora Tower, PT-XYZ, request taxi", false),
        ("Aurora Tower, ZZ-DMO, request taxi", true),
    ] {
        let mut b = manual();
        b.tune_role("ZZAA", Role::Clearance);
        b.say_cue("Pedir autorização");
        let before = b.engine.view();
        b.tune_role("ZZAA", Role::Tower);
        let tx = PilotTx {
            text: text.into(),
            from: TxFrom::Pilot,
            com: 1,
            low_confidence: low,
        };
        let plan = b.engine.plan_turn(&b.world(), &tx);
        let mut e = b.engine.clone();
        e.apply(&b.world(), &plan, plan.default, None);
        let after = e.view();
        assert_eq!(after.pending, before.pending, "{text}");
        assert_eq!(after.active, before.active, "{text}");
    }
}

#[test]
#[ignore = "BUG: words said on one frequency are answered by the station tuned afterwards"]
fn retuning_before_the_answer_does_not_move_the_request_to_another_station() {
    let mut b = at_the_hold();
    b.tune_role("ZZAA", Role::Ground);
    let plan = b.plan_text("Aurora Ground, ZZ-DMO, ready for departure", TxFrom::Pilot);
    b.tune_role("ZZAA", Role::Tower);
    let mut e = b.engine.clone();
    let outs = e.apply(&b.world(), &plan, plan.default, None);
    assert!(!issued_runway(&outs), "{:?}", said(&outs));
}

#[test]
fn two_radios_and_shared_frequencies_never_give_the_runway_away() {
    let mut b = at_the_hold();
    b.tune_role("ZZAA", Role::Ground);
    b.radios.com[1].active = b.station("ZZAA", Role::Tower).freq;
    let w = b.world();
    let (_, _, outs) = ask(&b, &w, "Aurora Ground, ZZ-DMO, ready for departure", 1);
    assert!(!issued_runway(&outs), "{:?}", said(&outs));
    let (_, _, outs) = ask(&b, &w, "Aurora Ground, ZZ-DMO, ready for departure", 3);
    assert!(said(&outs).is_empty());

    // Every aerodrome position on one frequency.
    let mut b = manual();
    let mut raw = synthetic::alpha();
    for f in &mut raw.freqs {
        if f.name.contains("Tower") || f.name.contains("Clearance") {
            f.hz = 121_900_000;
        }
    }
    let airport = Airport::build(&raw, b.airports.convention());
    let pos = b.world().ac.pos;
    b.airports.insert(airport, pos);
    b.tune(121_900_000);
    for text in [
        "ZZ-DMO, request IFR clearance",
        "ZZ-DMO, ready for departure",
        "ZZ-DMO, request landing",
    ] {
        let outs = b.pilot(text);
        assert!(!issued_runway(&outs), "{}", b.text());
    }
}

#[test]
fn going_back_to_the_previous_station_and_vanishing_for_ten_minutes() {
    let mut b = takeoff_pending();
    b.tune_role("ZZAA", Role::Ground);
    let outs = b.pilot("Aurora Ground, ZZ-DMO, say again");
    assert!(!issued_runway(&outs), "{}", b.text());
    b.tune(123_450_000);
    let outs = b.run(600.0);
    assert!(said(&outs).is_empty(), "{}", b.text());
    assert!(alerts(&outs).contains(&&Alert::LostComm), "{}", b.text());
    assert!(b.engine.view().pending.is_none());
    b.tune_role("ZZAA", Role::Tower);
    assert!(!issued_runway(&b.run(30.0)), "{}", b.text());
}

// --- 2. intents by phases --------------------------------------------------------------------

/// One sentence or more for every intent of doc 05 §8.
const SENTENCES: &[&str] = &[
    "request IFR clearance to Boreal Ficticio",
    "request VFR departure",
    "request pushback",
    "request taxi",
    "request progressive taxi",
    "request takeoff",
    "request line up",
    "request to cross runway 27",
    "request climb 9000 ft",
    "request descent 5000 ft",
    "request direct AUREX",
    "request vectors",
    "request ILS approach",
    "request landing",
    "request touch and go",
    "request frequency change",
    "request weather",
    "request taxi to parking",
    "with you, maintaining 9000 ft",
    "position 10 miles north",
    "passing 3000 ft",
    "ready for departure, runway 27",
    "established on final, runway 15",
    "runway vacated",
    "going around",
    "information A",
    "runway 27, cleared for takeoff",
    "roger",
    "unable",
    "affirm",
    "negative",
    "say again",
    "correction, 5000 ft",
    "standby",
    "radio check",
    "mayday, mayday, mayday",
    "pan pan, pan pan, pan pan",
    "minimum fuel",
    "cancel emergency",
    "blah blah",
    "",
];

fn matrix(b: &Bench, seen: &mut BTreeSet<String>) {
    let w = b.world();
    let phase = b.phase();
    seen.insert(format!("{phase:?}"));
    for s in b.airports.stations_in_range(w.ac.pos, w.ac.alt_msl_ft) {
        let mut radios = b.radios.clone();
        radios.com[0].active = s.freq;
        (radios.com[0].sim_ident, radios.com[0].sim_type) = (None, None);
        let w = World {
            radios: &radios,
            ..b.world()
        };
        for sentence in SENTENCES {
            let text = format!("{}, ZZ-DMO, {sentence}", s.name);
            let (plan, e, outs) = ask(b, &w, &text, 1);
            let ctx = format!("{phase:?} / {} / {sentence}", s.name);
            for o in &plan.options {
                if runway_clearance(&o.action) {
                    let by = plan.station.as_ref().map(|s| s.role);
                    let right = match o.action {
                        Action::CrossRunway { .. } => by == Some(Role::Ground),
                        _ => by == Some(Role::Tower),
                    };
                    assert!(right, "{ctx}: {:?} by {by:?}", o.action);
                    let ground_ok = match o.action {
                        Action::Land { .. } | Action::TouchAndGo { .. } => phase == Phase::Final,
                        Action::CrossRunway { .. } => true,
                        _ => matches!(phase, Phase::HoldingShort | Phase::LinedUp),
                    };
                    // 'say again' repeating a clearance out of phase is tested apart.
                    if !sentence.contains("say again") {
                        assert!(ground_ok, "{ctx}: {:?}", o.action);
                    }
                }
            }
            let quiet = matches!(
                plan.parsed.intent,
                Intent::Readback
                    | Intent::Acknowledge
                    | Intent::Affirm
                    | Intent::Negative
                    | Intent::Correction
                    | Intent::Standby
                    | Intent::Unknown
            );
            if !quiet {
                assert!(
                    outs.iter()
                        .any(|o| matches!(o, Output::Say { .. } | Output::Silent(_))),
                    "{ctx}: nothing and no reason ({:?}) {outs:?}",
                    plan.parsed.intent
                );
            }
            let _ = e.view();
            let _ = e.cues(&w);
        }
    }
}

fn walk(b: &mut Bench, seen: &mut BTreeSet<String>, done: impl Fn(&Bench) -> bool) {
    let mut last = None;
    let mut steps = 0;
    while !done(b) {
        assert!(b.now < 5000.0, "never done\n{}", b.text());
        b.step();
        steps += 1;
        if last != Some(b.phase()) || steps % 240 == 0 {
            last = Some(b.phase());
            matrix(b, seen);
        }
    }
    matrix(b, seen);
}

#[test]
fn every_request_in_every_phase_gets_a_safe_answer() {
    let mut seen = BTreeSet::new();
    walk(&mut Bench::new(0), &mut seen, |b| b.engine.view().ended);

    let mut b = takeoff_pending();
    b.say_cue("Cotejar");
    abort(&mut b);
    matrix(&b, &mut seen);

    let mut b = land_pending();
    b.say_cue("Cotejar");
    b.order(DemoOrder::GoAround { alt_ft: 6000.0 });
    b.run_until(60.0, |b| b.phase() == Phase::GoAround);
    matrix(&b, &mut seen);

    for p in [
        "Parked",
        "ClearanceDelivered",
        "Pushback",
        "TaxiOut",
        "HoldingShort",
        "LinedUp",
        "TakeoffRoll",
        "InitialClimb",
        "Departure",
        "Enroute",
        "Approach",
        "Final",
        "Landing",
        "RunwayExit",
        "TaxiIn",
        "RejectedTakeoff",
        "GoAround",
    ] {
        assert!(seen.contains(p), "{p} was not visited: {seen:?}");
    }
}

// --- 3. readbacks ----------------------------------------------------------------------------

fn clearance(b: &mut Bench) {
    b.tune_role("ZZAA", Role::Clearance);
    let outs = b.say_cue("Pedir autorização");
    assert_eq!(said(&outs), ["IfrClearance"], "{}", b.text());
}

#[test]
fn a_readback_in_pieces_adds_up_and_repeating_it_changes_nothing() {
    let mut b = manual();
    clearance(&mut b);
    b.pilot("Cleared to Boreal Ficticio airport, runway 27, ZZ-DMO");
    assert!(b.engine.view().assigned.squawk.is_none());
    let squawk = match b.engine.view().pending {
        Some(Action::IfrClearance { squawk, .. }) => squawk,
        other => panic!("{other:?}"),
    };
    b.pilot(&format!(
        "climb to 5000 ft, squawk {squawk}, frequency 119.1, ZZ-DMO"
    ));
    assert_eq!(b.engine.view().assigned.squawk, Some(squawk), "{}", b.text());
}

#[test]
#[ignore = "BUG: repeating an accepted read-back is corrected as a wrong one of the handoff that followed"]
fn repeating_an_accepted_readback_is_not_answered_with_negative() {
    let mut b = manual();
    clearance(&mut b);
    let right = b.engine.cues(&b.world())[0].say.clone();
    b.pilot(&right);
    let outs = b.pilot(&right);
    assert!(!said(&outs).contains(&"CorrectReadback"), "{}", b.text());
}

#[test]
fn insisting_on_the_error_never_puts_it_in_force() {
    let mut b = manual();
    clearance(&mut b);
    let wrong = b.engine.cues(&b.world())[0]
        .say
        .replace("5000 ft", "7000 ft");
    for _ in 0..8 {
        let outs = b.pilot(&wrong);
        assert_eq!(said(&outs).len(), 1, "{}", b.text());
        assert!(b.engine.view().assigned.squawk.is_none());
        assert!(b.engine.view().pending.is_some());
    }
}

#[test]
fn a_readback_of_another_clearance_or_on_another_frequency_is_not_accepted() {
    let mut b = takeoff_pending();
    let outs = b.pilot("Runway 27, taxi via B, E, A, hold short of runway 27, ZZ-DMO");
    assert!(
        !outs.iter().any(|o| matches!(o, Output::Acknowledged(_))),
        "{}",
        b.text()
    );
    let right = b.engine.cues(&b.world())[0].say.clone();
    b.tune_role("ZZAA", Role::Ground);
    let outs = b.pilot(&right);
    assert!(
        !outs.iter().any(|o| matches!(o, Output::Acknowledged(_))),
        "{}",
        b.text()
    );
}

// --- 5. time ---------------------------------------------------------------------------------

fn fly_with(dt: f64) -> (Vec<&'static str>, String) {
    let mut b = Bench::new(0);
    while !b.engine.view().ended && b.now < 5000.0 {
        b.now += dt - DT;
        let outs = b.step();
        invariants(&b, &outs, &format!("dt {dt}"));
    }
    let mut names = said(&b.all);
    names.retain(|n| !matches!(*n, "Atis" | "Traffic"));
    assert!(b.engine.view().ended, "dt {dt} never parked\n{}", b.text());
    (names, b.text())
}

#[test]
fn steps_of_a_twentieth_to_two_seconds_give_the_same_flight() {
    let (reference, _) = fly_with(0.5);
    for dt in [0.05, 1.0, 2.0] {
        let (names, text) = fly_with(dt);
        assert_eq!(names, reference, "dt {dt}\n{text}");
    }
}

#[test]
fn steps_of_five_seconds_still_fly_the_whole_route() {
    let (mut reference, _) = fly_with(0.5);
    let (mut names, text) = fly_with(5.0);
    // A slower crew may hear an instruction twice.
    reference.dedup();
    names.dedup();
    assert_eq!(names, reference, "{text}");
}

#[test]
fn pause_and_lost_connection_freeze_every_phase_and_resume() {
    let mut b = Bench::new(0);
    let mut last = None;
    while !b.engine.view().ended {
        assert!(b.now < 5000.0);
        b.step();
        if last == Some(b.phase()) || b.engine.view().ended {
            continue;
        }
        last = Some(b.phase());
        for connected in [false, true] {
            let mut e = b.engine.clone();
            let mut ac = b.ac.clone().unwrap();
            ac.paused = connected;
            let before = e.view();
            for i in 1..=600 {
                let w = World {
                    now: b.now + f64::from(i),
                    ac: &ac,
                    connected,
                    ..b.world()
                };
                assert!(e.tick(&w).is_empty(), "{:?}", b.phase());
            }
            assert_eq!(e.view(), before);
            // Coming back: nothing bursts out at once because of the time away.
            let w = World {
                now: b.now + 600.5,
                ..b.world()
            };
            let outs = e.tick(&w);
            let gone = outs
                .iter()
                .any(|o| matches!(o, Output::Alert(Alert::LostComm | Alert::SessionReset)));
            assert!(!gone, "{:?}: {outs:?}", b.phase());
        }
    }
}

#[test]
fn a_clock_that_goes_back_does_not_stall_the_engine_or_the_crew() {
    let mut b = Bench::new(0);
    b.run_until(900.0, |b| b.phase() == Phase::TaxiOut);
    b.now -= 500.0;
    b.run_until(2500.0, |b| b.phase() == Phase::InitialClimb);
}

#[test]
fn starting_in_the_middle_of_a_flight_presumes_no_clearance() {
    let mut b = Bench::new(0);
    for phase in [
        Phase::TaxiOut,
        Phase::HoldingShort,
        Phase::LinedUp,
        Phase::Departure,
        Phase::Enroute,
        Phase::Final,
    ] {
        b.run_until(4000.0, |b| b.phase() == phase);
        let mut e = Engine::new(EngineConfig::default());
        for i in 0..120 {
            let w = World {
                now: b.now + f64::from(i) * 0.5,
                ..b.world()
            };
            for o in e.tick(&w) {
                assert!(
                    matches!(o, Output::PhaseChanged { .. })
                        || matches!(&o, Output::Say { action: Action::Atis(_), .. })
                        || matches!(o, Output::Alert(_) | Output::Route(_)),
                    "{phase:?}: {o:?}"
                );
                assert!(!matches!(o, Output::Issued(_)), "{phase:?}: {o:?}");
            }
        }
        assert!(e.view().pending.is_none() && e.view().active.is_none());
    }
}

#[test]
#[ignore = "BUG: opened during the landing roll, the engine takes it for a take-off and taxis back to the runway"]
fn opened_during_the_landing_roll_the_aircraft_is_taxied_in() {
    let mut b = Bench::new(0);
    b.run_until(5000.0, |b| {
        b.phase() == Phase::Landing && b.world().ac.gs_kt > 60.0
    });
    b.engine = Engine::new(EngineConfig::default());
    crew_off(&mut b);
    b.run_until(300.0, |b| {
        let w = b.world();
        let a = b.airports.get("ZZBB").unwrap();
        w.ac.gs_kt < 25.0 && a.locate(w.ac).element != atc_airport::Element::Runway
    });
    b.tune_role("ZZBB", Role::Ground);
    let outs = b.pilot("Boreal Ground, ZZ-DMO, request taxi");
    let taxi = outs.iter().find_map(|o| match o {
        Output::Say {
            action: Action::Taxi { runway, .. },
            ..
        } => Some(runway.clone()),
        _ => None,
    });
    assert_eq!(taxi, Some(None), "phase {:?}\n{}", b.phase(), b.text());
}

// --- 6. emergencies --------------------------------------------------------------------------

#[test]
fn radio_failure_code_stops_every_unasked_call() {
    let mut b = Bench::new(0);
    b.run_until(2000.0, |b| b.phase() == Phase::Enroute);
    b.run(30.0);
    crew_off(&mut b);
    b.sim.inject(Fault::Squawk(7600));
    let outs = b.run(900.0);
    assert!(said(&outs).is_empty(), "{}", b.text());
    assert!(b.engine.view().lost_comm);
}

#[test]
#[ignore = "BUG: after a mayday the Tower issues the take-off clearance again, unasked"]
fn a_mayday_drops_the_pending_instruction_and_is_answered_on_the_ground_too() {
    let mut b = takeoff_pending();
    let outs = b.pilot("Mayday, mayday, mayday, Aurora Tower, ZZ-DMO, engine fire");
    assert_eq!(said(&outs), ["AckEmergency"], "{}", b.text());
    assert!(b.engine.view().pending.is_none());
    let outs = b.run(60.0);
    assert!(!said(&outs).contains(&"Takeoff"), "{}", b.text());
}

#[test]
#[ignore = "BUG: VFR 'request frequency change' during a handoff leaves a read-back owed to nobody (debug assertion)"]
fn a_frequency_change_request_during_a_handoff_does_not_panic() {
    let mut b = manual();
    clearance(&mut b);
    b.say_cue("Cotejar");
    b.pilot("Aurora Clearance, ZZ-DMO, request VFR departure");
    b.pilot("Aurora Clearance, ZZ-DMO, request frequency change");
}

// --- 7. random pilots ------------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn places(b: &Bench) -> Vec<(LatLon, f64)> {
    let mut out = vec![];
    for (icao, end) in [("ZZAA", "27"), ("ZZBB", "15")] {
        let a = b.airports.get(icao).unwrap();
        let e = a.end(end).unwrap().end;
        let threshold = a.frame.to_latlon(e.threshold);
        out.push((a.frame.to_latlon(a.stands[0].pos), 0.0));
        out.push((offset(threshold, e.heading_true, 0.2), 0.0));
        let back = norm360(e.heading_true + 180.0);
        out.push((offset(threshold, back, 5.0), a.elev_ft + 1600.0));
        out.push((offset(threshold, back, 30.0), 9000.0));
    }
    out
}

/// Sentences with a defect of their own, tested apart: 'say again' issues an old clearance anew
/// and a VFR frequency change during a handoff trips an engine assertion.
fn known_defect(sentence: &str) -> bool {
    ["say again", "repita", "request VFR", "frequency change"]
        .iter()
        .any(|k| sentence.contains(k))
}

fn random_flight(seed: u64) {
    let mut r = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let mut b = Bench::new(seed % 4);
    // The crew flies for a while, then the random pilot takes the radio.
    let head = if seed % 25 == 0 { 3200 } else { r.below(500) };
    b.run(head as f64);
    crew_off(&mut b);
    b.obeys = true;
    let ctx = format!("seed {seed}");
    let mut seen = b.all.len();
    for _ in 0..300 {
        match r.below(100) {
            0..=5 => {
                let w = b.world();
                let stations = b.airports.stations_in_range(w.ac.pos, w.ac.alt_msl_ft);
                if !stations.is_empty() {
                    let hz = stations[r.below(stations.len())].freq;
                    b.tune(hz);
                }
            }
            6..=17 => {
                let mut cues = b.engine.cues(&b.world());
                cues.retain(|c| !known_defect(&c.say));
                if !cues.is_empty() {
                    let say = cues[r.below(cues.len())].say.clone();
                    b.pilot(&say);
                }
            }
            18..=24 => {
                let s = SENTENCES[r.below(SENTENCES.len())];
                if !known_defect(s) {
                    b.pilot(&format!("ZZ-DMO, {s}"));
                }
            }
            25 => {
                if r.below(8) == 0 {
                    let all = places(&b);
                    let (pos, alt) = all[r.below(all.len())];
                    b.sim.inject(Fault::Teleport(pos, alt));
                }
            }
            26 => {
                let which = [("ZZAA", "27"), ("ZZBB", "15")][r.below(2)];
                let block = (r.below(2) == 0).then(|| (which.0.into(), which.1.into()));
                b.sim.inject(Fault::RunwayBlocked(block));
            }
            27 => {
                // Stale plan applied twice.
                let cues = b.engine.cues(&b.world());
                if let Some(c) = cues.first() {
                    let plan = b.plan_text(&c.say, TxFrom::Pilot);
                    b.run(r.below(20) as f64);
                    let mut e = b.engine.clone();
                    let first = e.apply(&b.world(), &plan, plan.default, None);
                    let second = e.apply(&b.world(), &plan, plan.default, None);
                    for o in &second {
                        if let Output::Issued(a) = o {
                            let again = first.contains(&Output::Issued(a.clone()));
                            // Acknowledging in between makes a repeat a new issue.
                            let done = first.contains(&Output::Acknowledged(a.clone()));
                            assert!(!again || done, "{ctx}: {a:?} issued twice");
                        }
                    }
                    b.engine = e;
                }
            }
            28 => {
                b.sim.inject(Fault::Disconnect);
                b.run(r.below(30) as f64);
                b.sim.inject(Fault::Reconnect);
                b.run(2.0);
            }
            _ => {
                b.step();
            }
        }
        let outs = b.all[seen..].to_vec();
        seen = b.all.len();
        invariants(&b, &outs, &ctx);
    }
}

#[test]
fn three_hundred_random_pilots_break_no_invariant() {
    let mut failed = vec![];
    for seed in 0..300 {
        if let Err(e) = std::panic::catch_unwind(|| random_flight(seed)) {
            let text = e
                .downcast_ref::<String>()
                .cloned()
                .unwrap_or_else(|| "panic".into());
            failed.push((seed, text.lines().next().unwrap_or("").to_string()));
        }
    }
    assert!(failed.is_empty(), "{} failed: {failed:#?}", failed.len());
}

#[test]
#[ignore = "BUG: random pilots get runway clearances issued on an occupied runway"]
fn random_pilots_are_never_cleared_onto_an_occupied_runway() {
    for seed in 0..100 {
        let mut r = Rng(seed * 7 + 1);
        let mut b = takeoff_pending();
        let ctx = format!("seed {seed}");
        for _ in 0..30 {
            match r.below(4) {
                0 => block(&mut b, "ZZAA", "27"),
                1 => {
                    let s = SENTENCES[r.below(SENTENCES.len())];
                    b.pilot(&format!("ZZ-DMO, {s}"));
                }
                _ => {
                    b.run(r.below(15) as f64);
                }
            }
            let outs = b.all.split_off(0);
            no_runway_on_occupied(&b, &outs, &ctx);
        }
    }
}

// --- 8. copilot ------------------------------------------------------------------------------

#[test]
fn each_copilot_level_does_only_what_it_may() {
    let mut b = Bench::new(0);
    let cfg = |level, reads_back| PmConfig {
        level,
        reads_back,
        autopilot_crew: false,
        seed: 0,
    };
    let mut pms: Vec<(PmConfig, Pm, BTreeMap<String, f64>)> = [
        cfg(0, false),
        cfg(0, true),
        cfg(1, false),
        cfg(1, true),
        cfg(2, false),
        cfg(3, false),
    ]
    .into_iter()
    .map(|c| (c, Pm::new(), BTreeMap::new()))
    .collect();
    while !b.engine.view().ended {
        assert!(b.now < 5000.0);
        let outs = b.step();
        for (c, pm, told) in &mut pms {
            for act in pm.on(&outs, &b.engine, &b.world(), c) {
                match act {
                    PmAct::Intercom(t) => {
                        if let Some(before) = told.insert(t.clone(), b.now) {
                            assert!(b.now - before >= 30.0, "{c:?}: {t} repeated");
                        }
                    }
                    PmAct::Transmit(t) => {
                        assert!(c.level >= 1 && c.reads_back, "{c:?} transmitted {t}");
                    }
                    PmAct::Propose(cmd) => assert!(c.level >= 2, "{c:?} proposed {cmd:?}"),
                }
            }
        }
    }
    let default = PmConfig::default();
    assert!(!default.autopilot_crew && !default.reads_back);
}

#[test]
fn orders_on_the_intercom_respect_the_level() {
    let mut b = manual();
    b.tune_role("ZZAA", Role::Ground);
    let orders = [
        PmOrder::Transmit(Intent::RequestTaxi),
        PmOrder::ReadBack,
        PmOrder::Tune,
        PmOrder::Squawk,
        PmOrder::Repeat,
        PmOrder::Stop,
        PmOrder::Unknown,
    ];
    for level in 0..=1 {
        let cfg = PmConfig {
            level,
            ..PmConfig::default()
        };
        let mut pm = Pm::new();
        for o in &orders {
            for act in pm.order(o.clone(), &b.engine, &b.world(), &cfg) {
                let ok = match act {
                    PmAct::Intercom(_) => true,
                    PmAct::Transmit(_) => level >= 1,
                    PmAct::Propose(_) => false,
                };
                assert!(ok, "level {level}: {o:?}");
            }
        }
    }
}
