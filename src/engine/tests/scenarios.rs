//! Pilots who do not follow the script, and failures (doc 05 §§14, 17).

mod common;

use atc_airport::{Airport, synthetic};
use atc_contracts::atc::{Action, Phase, Role, UnableReason};
use atc_contracts::geo::{LatLon, Xy, norm360, offset};
use atc_contracts::guard::SimCommand;
use atc_contracts::sim::{FlightRules, SimLink, TrafficTarget};
use atc_contracts::ui::{ItemCheck, Strip, StripState};
use atc_engine::{Alert, EngineConfig, Output, PilotTx, PmAct, SilentReason, TxFrom, World};
use atc_phrase::{Intent, PmOrder};
use atc_sim::demo::{DemoOrder, Fault};
use common::{Bench, alerts, said};

fn manual() -> Bench {
    Bench::with(0, EngineConfig::default(), false)
}

/// Cleared, pushed, taxied and holding short, on the Tower frequency.
fn at_the_hold() -> Bench {
    let mut b = Bench::new(0);
    b.run_until(900.0, |b| b.phase() == Phase::HoldingShort);
    b.run_until(60.0, |b| {
        b.engine.view().active.is_none() && b.engine.view().handoff.is_some()
    });
    b.pm_cfg.autopilot_crew = false;
    b.pm_cfg.reads_back = false;
    b.pm_cfg.level = 1;
    b.step();
    b
}

/// Level with Approach, 30 NM or so before ZZBB, crew still active.
fn inbound() -> Bench {
    let mut b = Bench::new(0);
    b.run_until(3000.0, |b| b.phase() == Phase::Approach);
    b.run_until(200.0, |b| {
        b.engine
            .view()
            .active
            .is_some_and(|a| a.role == Role::Approach)
    });
    b
}

fn stand(b: &Bench, icao: &str, name: &str) -> LatLon {
    let a = b.airports.get(icao).unwrap();
    let s = a.stands.iter().find(|s| s.name == name).unwrap();
    a.frame.to_latlon(s.pos)
}

/// `nm` before the threshold of `end`, on the glide path.
fn on_final(b: &Bench, icao: &str, end: &str, nm: f64) -> TrafficTarget {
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

fn pending(b: &Bench) -> Option<Action> {
    b.engine.view().pending
}

fn clearance(b: &mut Bench) {
    b.tune_role("ZZAA", Role::Clearance);
    let outs = b.say_cue("Pedir autorização");
    assert_eq!(said(&outs), ["IfrClearance"], "{}", b.text());
}

// --- readbacks -------------------------------------------------------------------------------

#[test]
fn a_wrong_value_is_corrected_and_then_confirmed() {
    let mut b = manual();
    clearance(&mut b);
    let Some(Action::IfrClearance { squawk, .. }) = pending(&b) else {
        panic!("{}", b.text())
    };
    let right = b.engine.cues(&b.world())[0].say.clone();
    assert_eq!(b.engine.cues(&b.world())[0].title, "Cotejar");
    let wrong = right.replace("5000 ft", "7000 ft");
    assert_ne!(right, wrong, "{right}");
    let outs = b.pilot(&wrong);
    assert_eq!(said(&outs), ["CorrectReadback"], "{}", b.text());
    let strip = b.engine.view().strips.last().unwrap().clone();
    let of = |label: &str| strip.items.iter().find(|i| i.label == label).unwrap().check;
    assert_eq!(of("Altitude"), ItemCheck::Wrong);
    assert_eq!(of("Transponder"), ItemCheck::Ok);
    assert_eq!(b.engine.view().assigned.squawk, None);
    let outs = b.pilot("Climb to 5000 ft, ZZ-DMO");
    assert_eq!(said(&outs), ["ReadbackCorrect", "Handoff"], "{}", b.text());
    assert_eq!(b.engine.view().assigned.squawk, Some(squawk));
    assert_eq!(b.engine.view().strips[0].state, StripState::Done);
}

#[test]
fn missing_items_are_asked_for_and_then_only_they_are_confirmed() {
    let mut b = manual();
    clearance(&mut b);
    let outs = b.pilot("Cleared to Boreal airport, runway 27, ZZ-DMO");
    assert_eq!(said(&outs), ["RequestReadback"], "{}", b.text());
    let outs = b.pilot("Roger, ZZ-DMO");
    assert!(alerts(&outs).contains(&&Alert::ReadbackFailed));
    let text = words(&outs, "RequestReadback");
    assert!(
        text.starts_with("ZZ-DMO, confirm") && text.contains("5000 ft") && text.contains("squawk"),
        "{text}"
    );
    assert!(!text.contains("Boreal"), "{text}");
    // The cue card has the same items, and they are enough.
    let cue = b.engine.cues(&b.world())[0].say.clone();
    assert!(!cue.contains("Boreal"), "{cue}");
    let outs = b.pilot(&cue);
    assert!(said(&outs).contains(&"Handoff"), "{}", b.text());
}

#[test]
fn another_callsign_changes_nothing() {
    let mut b = manual();
    clearance(&mut b);
    let right = b.engine.cues(&b.world())[0].say.clone();
    let text = format!(
        "Zulu zulu alfa bravo charlie, {}",
        right.replace(", ZZ-DMO", "")
    );
    let outs = b.pilot(&text);
    assert_eq!(said(&outs), ["SayAgain"], "{}", b.text());
    assert!(pending(&b).is_some());
}

#[test]
fn an_unanswered_instruction_is_repeated_twice_and_no_more() {
    let mut b = manual();
    clearance(&mut b);
    let outs = b.run(300.0);
    let again = said(&outs).iter().filter(|n| **n == "IfrClearance").count();
    assert_eq!(again, 2, "{}", b.text());
    assert!(alerts(&outs).contains(&&Alert::LostComm));
    // And the pilot who comes back is served.
    let outs = b.pilot("Aurora Clearance, ZZ-DMO, say again");
    assert_eq!(said(&outs), ["RepeatLast", "IfrClearance"], "{}", b.text());
}

// --- frequencies -----------------------------------------------------------------------------

#[test]
fn staying_on_the_old_frequency_brings_a_reminder() {
    let mut b = manual();
    b.pm_cfg.level = 1;
    clearance(&mut b);
    b.say_cue("Cotejar");
    b.step();
    b.say_cue("Cotejar");
    let outs = b.run(70.0);
    assert_eq!(said(&outs), ["Handoff"], "{}", b.text());
}

#[test]
fn a_station_that_is_not_the_next_one_redirects_without_taking_over() {
    let mut b = manual();
    clearance(&mut b);
    b.say_cue("Cotejar");
    b.step();
    b.say_cue("Cotejar");
    b.tune_role("ZZAA", Role::Tower);
    let outs = b.pilot("Aurora Tower, ZZ-DMO, request taxi");
    assert_eq!(said(&outs), ["RedirectTo"], "{}", b.text());
    let v = b.engine.view();
    assert_eq!(v.expected.unwrap().role, Role::Ground);
    b.tune_role("ZZAA", Role::Ground);
    let outs = b.pilot("Aurora Ground, ZZ-DMO, request taxi");
    assert_eq!(said(&outs), ["Taxi"], "{}", b.text());
}

#[test]
fn an_unknown_frequency_is_silent_with_a_warning() {
    let mut b = manual();
    b.tune(123_450_000);
    let outs = b.pilot("Aurora Ground, ZZ-DMO, request taxi");
    assert!(said(&outs).is_empty());
    assert!(matches!(
        outs[..],
        [Output::Silent(SilentReason::Unresolved(_))]
    ));
}

#[test]
fn a_centre_out_of_turn_sends_the_pilot_to_the_right_station() {
    let mut b = manual();
    b.tune_role("ZZAA", Role::Center);
    let outs = b.pilot("Aurora Center, ZZ-DMO, request taxi");
    assert_eq!(said(&outs), ["RedirectTo"], "{}", b.text());
}

#[test]
fn leaving_the_frequency_for_long_loses_contact_and_calling_back_recovers_it() {
    let mut b = Bench::new(0);
    b.run_until(2000.0, |b| b.phase() == Phase::Enroute);
    b.run(60.0);
    b.pm_cfg.autopilot_crew = false;
    b.pm_cfg.reads_back = false;
    let active = b.engine.view().active.unwrap();
    b.tune(123_450_000);
    let outs = b.run(130.0);
    assert!(alerts(&outs).contains(&&Alert::LostComm), "{}", b.text());
    assert!(b.engine.view().active.is_none());
    b.tune(active.freq);
    let outs = b.pilot(&format!("{}, ZZ-DMO, with you, 9000 ft", active.name));
    assert_eq!(said(&outs)[0], "RadarContact", "{}", b.text());
    assert!(!b.engine.view().lost_comm);
}

// --- ground and runway -----------------------------------------------------------------------

#[test]
fn taxi_without_a_clearance_is_served_by_ground() {
    let mut b = manual();
    b.tune_role("ZZAA", Role::Ground);
    let outs = b.pilot("Aurora Ground, ZZ-DMO, request taxi");
    assert_eq!(said(&outs), ["Taxi"], "{}", b.text());
}

#[test]
fn a_runway_is_crossed_only_after_its_own_clearance() {
    let mut b = manual();
    let pos = stand(&b, "ZZAA", "5");
    b.sim.inject(Fault::Teleport(pos, 0.0));
    b.run(2.0);
    b.tune_role("ZZAA", Role::Ground);
    let first = b.pilot("Aurora Ground, ZZ-DMO, request taxi");
    let Some(Output::Say {
        action: Action::Taxi { hold_short, .. },
        ..
    }) = first.iter().find(|o| matches!(o, Output::Say { .. }))
    else {
        panic!("{}", b.text())
    };
    let hold = hold_short.clone().unwrap();
    assert!(hold == "04" || hold == "22", "{}", b.text());
    b.say_cue("Cotejar");
    let outs = b.run_until(400.0, |b| {
        matches!(pending(b), Some(Action::CrossRunway { .. }))
    });
    assert!(b.world().ac.gs_kt < 1.0, "it waits before the runway");
    assert!(
        !alerts(&outs)
            .iter()
            .any(|a| matches!(a, Alert::Incursion { .. }))
    );
    b.say_cue("Cotejar");
    b.run_until(30.0, |b| matches!(pending(b), Some(Action::Taxi { .. })));
    b.say_cue("Cotejar");
    let outs = b.run_until(900.0, |b| b.phase() == Phase::HoldingShort);
    assert!(
        !alerts(&outs)
            .iter()
            .any(|a| matches!(a, Alert::Incursion { .. })),
        "{}",
        b.text()
    );
}

#[test]
fn an_occupied_runway_blocks_the_departure_until_it_is_free() {
    let mut b = at_the_hold();
    b.sim
        .inject(Fault::RunwayBlocked(Some(("ZZAA".into(), "27".into()))));
    b.run(2.0);
    let outs = b.say_cue("Pronto para decolar");
    assert_eq!(said(&outs), ["HoldPosition"], "{}", b.text());
    b.say_cue("Cotejar");
    assert!(said(&b.run(60.0)).is_empty(), "{}", b.text());
    b.sim.inject(Fault::RunwayBlocked(None));
    let outs = b.run(10.0);
    assert_eq!(said(&outs), ["Takeoff"], "{}", b.text());
}

#[test]
fn traffic_on_final_makes_the_departure_wait_or_line_up() {
    let mut b = at_the_hold();
    b.extra = vec![on_final(&b, "ZZAA", "27", 2.0)];
    b.run(1.0);
    let outs = b.say_cue("Pronto para decolar");
    assert_eq!(said(&outs), ["HoldPosition"], "{}", b.text());
    b.say_cue("Cotejar");
    b.extra = vec![on_final(&b, "ZZAA", "27", 5.0)];
    let outs = b.run(8.0);
    assert_eq!(said(&outs), ["LineUp"], "{}", b.text());
    b.say_cue("Cotejar");
    let outs = b.run_until(90.0, |b| matches!(pending(b), Some(Action::Takeoff { .. })));
    assert_eq!(b.phase(), Phase::LinedUp);
    assert_eq!(said(&outs), ["Takeoff"], "{}", b.text());
}

#[test]
fn taking_off_without_a_word_warns_and_the_flight_goes_on() {
    let mut b = at_the_hold();
    b.obeys = false;
    b.order(DemoOrder::Takeoff {
        icao: "ZZAA".into(),
        runway: "27".into(),
    });
    let outs = b.run_until(120.0, |b| b.phase() == Phase::InitialClimb);
    let incursions = alerts(&outs)
        .iter()
        .filter(|a| matches!(a, Alert::Incursion { .. }))
        .count();
    assert!(incursions >= 1, "{}", b.text());
    assert!(!said(&outs).contains(&"Takeoff"));
    b.run(40.0);
    b.tune_role("ZZAA", Role::Departure);
    let outs = b.pilot("Aurora Departure, ZZ-DMO, passing 2000 ft");
    assert_eq!(said(&outs)[0], "RadarContact", "{}", b.text());
}

#[test]
fn an_aborted_takeoff_goes_back_to_the_ground_phases() {
    let mut b = at_the_hold();
    b.say_cue("Pronto para decolar");
    b.say_cue("Cotejar");
    b.run_until(120.0, |b| {
        b.phase() == Phase::TakeoffRoll && b.world().ac.gs_kt > 50.0
    });
    b.order(DemoOrder::Hold);
    b.run_until(30.0, |b| b.phase() == Phase::RejectedTakeoff);
}

#[test]
fn a_blocked_runway_on_final_ends_in_a_go_around_and_a_second_approach() {
    let mut b = inbound();
    b.run_until(1500.0, |b| b.phase() == Phase::Final);
    b.sim
        .inject(Fault::RunwayBlocked(Some(("ZZBB".into(), "15".into()))));
    let outs = b.run_until(400.0, |b| b.phase() == Phase::GoAround);
    assert!(!said(&outs).contains(&"Land"), "{}", b.text());
    assert!(said(&outs).contains(&"GoAround"), "{}", b.text());
    b.sim.inject(Fault::RunwayBlocked(None));
    b.run_until(3000.0, |b| b.engine.view().ended);
    let at = b.airports.containing(b.world().ac.pos).unwrap();
    assert_eq!(at.icao, "ZZBB");
}

// --- in flight -------------------------------------------------------------------------------

#[test]
fn an_altitude_bust_is_noticed_once_a_minute() {
    let mut b = Bench::new(0);
    b.run_until(2000.0, |b| b.phase() == Phase::Enroute);
    b.run(60.0);
    b.sim.inject(Fault::AltitudeBust(600.0));
    let outs = b.run(70.0);
    let checks = said(&outs)
        .iter()
        .filter(|n| **n == "CheckAltitude")
        .count();
    assert_eq!(checks, 1, "{}", b.text());
    let warned = |a: &&Alert| {
        matches!(
            a,
            Alert::AltitudeDeviation {
                assigned_ft: 9000,
                ..
            }
        )
    };
    assert!(alerts(&outs).iter().any(warned));
}

#[test]
fn an_early_descent_is_given_and_one_below_the_floor_is_not() {
    let mut b = inbound();
    b.run(30.0);
    let outs = b.pilot("ZZ-DMO, request descent 1000 ft");
    let refused = Action::Unable {
        reason: UnableReason::NotNow,
    };
    assert!(
        outs.iter()
            .any(|o| matches!(o, Output::Say { action, .. } if *action == refused)),
        "{}",
        b.text()
    );
    let outs = b.pilot("ZZ-DMO, request descent 6000 ft");
    assert_eq!(said(&outs), ["Descend"], "{}", b.text());
}

#[test]
fn a_mayday_is_answered_and_the_aircraft_keeps_its_controller() {
    let mut b = inbound();
    b.run(20.0);
    let before = b.engine.view().active;
    let outs = b.pilot("Mayday, mayday, mayday, Boreal Approach, ZZ-DMO, engine failure");
    assert_eq!(said(&outs), ["AckEmergency"], "{}", b.text());
    assert_eq!(b.engine.view().active, before);
}

#[test]
fn emergency_codes_are_seen() {
    let mut b = Bench::new(0);
    b.run_until(2000.0, |b| b.phase() == Phase::Enroute);
    b.run(60.0);
    b.sim.inject(Fault::Squawk(7700));
    let outs = b.run(2.0);
    assert_eq!(said(&outs), ["AckEmergency"], "{}", b.text());
    b.sim.inject(Fault::Squawk(7600));
    assert!(alerts(&b.run(2.0)).contains(&&Alert::LostComm));
    b.sim.inject(Fault::Squawk(7500));
    let outs = b.run(2.0);
    assert!(alerts(&outs).contains(&&Alert::UnlawfulInterference));
    assert!(said(&outs).is_empty());
}

#[test]
fn without_an_approach_procedure_the_aircraft_is_vectored_to_final() {
    let mut b = Bench::new(0);
    let mut raw = synthetic::bravo();
    raw.procedures.clear();
    b.run_until(2000.0, |b| b.phase() == Phase::Enroute);
    let airport = Airport::build(&raw, b.airports.convention());
    let pos = b.world().ac.pos;
    b.airports.insert(airport, pos);
    let outs = b.run_until(2500.0, |b| b.phase() == Phase::Final);
    let names = said(&outs);
    assert!(!names.contains(&"ClearApproach"));
    let turns = names.iter().filter(|n| **n == "Heading").count();
    assert!((2..=10).contains(&turns), "{turns} vectors\n{}", b.text());
}

// --- VFR and airports without a tower ----------------------------------------------------------

fn vfr() -> Bench {
    let mut b = manual();
    b.plan.rules = Some(FlightRules::Vfr);
    b.plan.destination = None;
    b.plan.waypoints.clear();
    b.step();
    b
}

#[test]
fn a_vfr_circuit_leaves_and_lands_at_the_same_airport() {
    let mut b = vfr();
    b.tune_role("ZZAA", Role::Ground);
    let outs = b.say_cue("Pedir saída VFR");
    assert_eq!(said(&outs), ["Taxi"], "{}", b.text());
    b.say_cue("Cotejar");
    b.run_until(900.0, |b| b.phase() == Phase::HoldingShort);
    b.run(5.0);
    b.say_cue("Cotejar");
    b.tune_role("ZZAA", Role::Tower);
    let outs = b.say_cue("Pronto para decolar");
    assert_eq!(said(&outs), ["VfrTakeoff"], "{}", b.text());
    b.say_cue("Cotejar");
    b.run_until(200.0, |b| b.phase() == Phase::Pattern);
    let outs = b.pilot("Aurora Tower, ZZ-DMO, request landing");
    assert_eq!(said(&outs), ["Circuit"], "{}", b.text());
    b.say_cue("Cotejar");
    // The demo has no circuit of its own: it is flown with an approach.
    b.order(DemoOrder::Climb(1500.0));
    b.order(DemoOrder::Approach {
        icao: "ZZAA".into(),
        runway: "27".into(),
    });
    b.run_until(1500.0, |b| matches!(pending(b), Some(Action::Land { .. })));
    b.say_cue("Cotejar");
    b.run_until(400.0, |b| b.phase() == Phase::TaxiIn);
    let here = b.airports.containing(b.world().ac.pos).unwrap();
    assert_eq!(here.icao, "ZZAA");
}

#[test]
fn an_airport_without_a_tower_never_clears_anybody() {
    let mut b = vfr();
    let field = b.airports.get("ZZCC").unwrap();
    let edge = field.frame.to_latlon(Xy { x: 80.0, y: 0.0 });
    b.sim.inject(Fault::Teleport(edge, 0.0));
    b.run(3.0);
    b.tune_role("ZZCC", Role::Ctaf);
    for text in [
        "Campo Traffic, ZZ-DMO, request taxi",
        "Campo Traffic, ZZ-DMO, ready for departure, runway 18",
        "Campo Traffic, ZZ-DMO, request landing",
    ] {
        let outs = b.pilot(text);
        assert_eq!(outs, [Output::Silent(SilentReason::Uncontrolled)]);
    }
    assert!(said(&b.run(120.0)).is_empty(), "{}", b.text());
    assert!(b.text().contains("Aqui não há controle"), "{}", b.text());
}

// --- delegation ------------------------------------------------------------------------------

fn alpha_without(b: &mut Bench, gone: &[&str]) {
    let mut raw = synthetic::alpha();
    raw.freqs
        .retain(|f| !gone.iter().any(|g| f.name.contains(g)));
    let airport = Airport::build(&raw, b.airports.convention());
    let pos = b.world().ac.pos;
    b.airports.insert(airport, pos);
    b.step();
}

#[test]
fn ground_gives_the_clearance_where_there_is_no_clearance_position() {
    let mut b = manual();
    alpha_without(&mut b, &["Clearance"]);
    b.tune_role("ZZAA", Role::Ground);
    let outs = b.say_cue("Pedir autorização");
    assert_eq!(said(&outs), ["IfrClearance"], "{}", b.text());
    let delegated = |a: &&Alert| matches!(a, Alert::Delegated { role: Role::Clearance, by } if by.role == Role::Ground);
    assert!(alerts(&outs).iter().any(delegated), "{}", b.text());
    let outs = b.say_cue("Cotejar");
    assert_eq!(said(&outs), ["ReadbackCorrect"], "{}", b.text());
}

#[test]
fn the_flight_goes_on_with_fewer_positions() {
    for gone in [
        &["Clearance", "Ground"][..],
        &["Departure"],
        &["Departure", "Approach"],
        &["Information"],
    ] {
        let mut b = Bench::new(0);
        alpha_without(&mut b, gone);
        b.run_until(2500.0, |b| b.phase() == Phase::Approach);
        let desync =
            |o: &Output| matches!(o, Output::Alert(Alert::Desync { .. } | Alert::LostComm));
        assert!(!b.all.iter().any(desync), "{gone:?}\n{}", b.text());
    }
}

#[test]
fn a_clearance_names_only_procedures_in_the_data() {
    let mut b = manual();
    clearance(&mut b);
    assert!(matches!(pending(&b), Some(Action::IfrClearance { sid: Some(s), .. }) if s == "AUR1A"));
    let mut b = manual();
    let mut raw = synthetic::alpha();
    raw.procedures.clear();
    let airport = Airport::build(&raw, b.airports.convention());
    let pos = b.world().ac.pos;
    b.airports.insert(airport, pos);
    clearance(&mut b);
    assert!(matches!(
        pending(&b),
        Some(Action::IfrClearance { sid: None, .. })
    ));
}

// --- failures --------------------------------------------------------------------------------

#[test]
fn a_lost_connection_freezes_everything() {
    let mut b = manual();
    clearance(&mut b);
    b.sim.inject(Fault::Disconnect);
    let outs = b.run(200.0);
    assert!(said(&outs).is_empty(), "{}", b.text());
    let outs = b.pilot("Aurora Clearance, ZZ-DMO, say again");
    assert_eq!(outs, [Output::Silent(SilentReason::Disconnected)]);
    b.sim.inject(Fault::Reconnect);
    let outs = b.run(5.0);
    assert!(alerts(&outs).is_empty(), "{}", b.text());
    assert!(pending(&b).is_some());
}

#[test]
fn a_jump_drops_every_clearance() {
    let mut b = manual();
    clearance(&mut b);
    b.say_cue("Cotejar");
    let pos = stand(&b, "ZZBB", "2");
    b.sim.inject(Fault::Teleport(pos, 0.0));
    let outs = b.run(3.0);
    assert!(alerts(&outs).contains(&&Alert::SessionReset));
    let v = b.engine.view();
    assert_eq!(v.assigned, Default::default());
    assert!(v.active.is_none() && v.pending.is_none());
    assert_eq!(v.phase, Phase::Parked);
}

#[test]
fn a_dead_radio_is_silent() {
    let mut b = manual();
    b.tune_role("ZZAA", Role::Ground);
    b.sim.inject(Fault::RadioFailure);
    b.run(1.0);
    let outs = b.pilot("Aurora Ground, ZZ-DMO, request taxi");
    assert!(said(&outs).is_empty(), "{}", b.text());
}

// --- turns -----------------------------------------------------------------------------------

#[test]
fn planning_a_turn_is_pure_and_repeatable() {
    let mut b = manual();
    b.tune_role("ZZAA", Role::Ground);
    let text = "Aurora Ground, ZZ-DMO, request taxi";
    let first = b.plan_text(text, TxFrom::Pilot);
    for _ in 0..1000 {
        assert_eq!(b.plan_text(text, TxFrom::Pilot), first);
    }
}

#[test]
fn a_stale_plan_is_decided_again() {
    let mut b = at_the_hold();
    let text = "Aurora Tower, ZZ-DMO, ready for departure, runway 27";
    let plan = b.plan_text(text, TxFrom::Pilot);
    assert_eq!(plan.options[plan.default].action.name(), "Takeoff");
    b.sim
        .inject(Fault::RunwayBlocked(Some(("ZZAA".into(), "27".into()))));
    b.run(2.0);
    let mut e = b.engine.clone();
    let outs = e.apply(&b.world(), &plan, plan.default, None);
    assert_eq!(said(&outs), ["HoldPosition"]);
}

#[test]
fn words_from_outside_are_used_only_with_the_same_content() {
    let b = at_the_hold();
    let text = "Aurora Tower, ZZ-DMO, ready for departure, runway 27";
    let plan = b.plan_text(text, TxFrom::Pilot);
    let good = &plan.options[plan.default].rendered;
    let spoken = |t: String| {
        let mut e = b.engine.clone();
        let outs = e.apply(&b.world(), &plan, plan.default, Some(t));
        outs.into_iter()
            .find_map(|o| match o {
                Output::Say { rendered, .. } => Some(rendered.spoken),
                _ => None,
            })
            .unwrap()
    };
    let bad = "ZZ-DMO, runway 09, cleared for takeoff";
    assert_eq!(spoken(bad.into()), good.spoken);
    assert_eq!(spoken(good.spoken.clone()), good.spoken);
}

#[test]
fn low_confidence_asks_again_and_changes_nothing() {
    let mut b = manual();
    clearance(&mut b);
    let tx = PilotTx {
        text: b.engine.cues(&b.world())[0].say.clone(),
        from: TxFrom::Pilot,
        com: 1,
        low_confidence: true,
    };
    let plan = b.engine.plan_turn(&b.world(), &tx);
    let mut e = b.engine.clone();
    let outs = e.apply(&b.world(), &plan, plan.default, None);
    assert_eq!(said(&outs), ["SayAgain"]);
    assert!(e.view().pending.is_some());
}

/// What each role must never say (doc 05 §4.2), over a whole flight and over every phase of it.
#[test]
fn roles_stay_within_their_work() {
    let mut b = Bench::new(0);
    let asks = [
        "request IFR clearance",
        "request pushback",
        "request taxi",
        "ready for departure",
        "request descent 5000 ft",
        "request ILS approach",
        "request landing",
        "runway vacated",
    ];
    let mut step = 0;
    while !b.engine.view().ended {
        assert!(b.now < 4000.0);
        b.step();
        step += 1;
        if step % 60 != 0 {
            continue;
        }
        let w = b.world();
        let reachable = b.airports.stations_in_range(w.ac.pos, w.ac.alt_msl_ft);
        for s in reachable {
            let mut radios = b.radios.clone();
            radios.com[0].active = s.freq;
            (radios.com[0].sim_ident, radios.com[0].sim_type) = (None, None);
            let w = atc_engine::World {
                radios: &radios,
                ..w
            };
            for ask in asks {
                let tx = PilotTx {
                    text: format!("{}, ZZ-DMO, {ask}", s.name),
                    from: TxFrom::Pilot,
                    com: 1,
                    low_confidence: false,
                };
                let plan = b.engine.plan_turn(&w, &tx);
                let Some(by) = plan.station else { continue };
                for o in &plan.options {
                    let name = o.action.name();
                    let ok = match o.action {
                        Action::IfrClearance { .. } => {
                            matches!(
                                by.role,
                                Role::Clearance | Role::Departure | Role::Approach | Role::Center
                            )
                        }
                        Action::Pushback { .. }
                        | Action::Taxi { .. }
                        | Action::CrossRunway { .. } => by.role == Role::Ground,
                        Action::LineUp { .. }
                        | Action::Takeoff { .. }
                        | Action::Land { .. }
                        | Action::GoAround { .. } => by.role == Role::Tower,
                        Action::Climb { .. }
                        | Action::Descend { .. }
                        | Action::Heading { .. }
                        | Action::ClearApproach { .. }
                        | Action::RadarContact { .. } => {
                            matches!(by.role, Role::Departure | Role::Approach | Role::Center)
                        }
                        _ => true,
                    };
                    assert!(ok, "{:?} said {name} in {:?}", by.role, b.phase());
                }
            }
        }
    }
}

// --- ATIS, PM and commands ---------------------------------------------------------------------

#[test]
fn atis_repeats_only_while_tuned_and_changes_its_letter_with_the_weather() {
    let mut b = manual();
    let outs = b.run(140.0);
    assert_eq!(said(&outs).len(), 3, "{}", b.text());
    let mut ac = b.ac.clone().unwrap();
    ac.env.qnh_hpa = ac.env.qnh_hpa.map(|q| q + 4.0);
    ac.env.visibility_m = None;
    let mut e = b.engine.clone();
    let w = atc_engine::World {
        ac: &ac,
        now: b.now + 0.5,
        ..b.world()
    };
    let outs = e.tick(&w);
    let info = outs.iter().find_map(|o| match o {
        Output::Say {
            action: Action::Atis(i),
            rendered,
            ..
        } => Some((i.letter, rendered.written.clone())),
        _ => None,
    });
    let (letter, text) = info.expect("a new broadcast at once");
    assert_eq!(letter, 'B');
    assert!(!text.contains("visibility"), "{text}");
    b.tune_role("ZZAA", Role::Ground);
    assert!(said(&b.run(100.0)).is_empty(), "{}", b.text());
}

#[test]
fn the_pm_speaks_only_as_its_level_allows() {
    let mut b = manual();
    b.tune_role("ZZAA", Role::Ground);
    let mut pm = b.pm.clone();
    let ask = PmOrder::Transmit(Intent::RequestTaxi);
    let mut cfg = b.pm_cfg;
    let acts = pm.order(ask.clone(), &b.engine, &b.world(), &cfg);
    assert!(
        matches!(&acts[..], [PmAct::Transmit(t)] if t.contains("taxi")),
        "{acts:?}"
    );
    cfg.level = 0;
    let acts = pm.order(ask.clone(), &b.engine, &b.world(), &cfg);
    assert!(matches!(&acts[..], [PmAct::Intercom(_)]));
    let none = pm.order(PmOrder::ReadBack, &b.engine, &b.world(), &b.pm_cfg);
    assert!(matches!(&none[..], [PmAct::Intercom(_)]));
}

#[test]
fn the_pm_does_not_repeat_a_warning_within_half_a_minute() {
    let mut b = manual();
    let mut pm = b.pm.clone();
    let out = [Output::Alert(Alert::OffTaxiRoute)];
    let mut told = vec![];
    for _ in 0..140 {
        b.now += 0.5;
        let acts = pm.on(&out, &b.engine, &b.world(), &b.pm_cfg);
        if acts.iter().any(|a| matches!(a, PmAct::Intercom(_))) {
            told.push(b.now);
        }
    }
    assert!(told.len() >= 2);
    assert!(told.windows(2).all(|p| p[1] - p[0] >= 30.0), "{told:?}");
}

#[test]
fn an_advising_pm_proposes_the_handoff_and_the_squawk_but_never_calls() {
    let mut b = manual();
    clearance(&mut b);
    b.say_cue("Cotejar");
    b.step();
    b.say_cue("Cotejar");
    b.run(90.0);
    let ground = b.station("ZZAA", Role::Ground).freq;
    assert_eq!(b.radios.com[0].active, ground, "{}", b.text());
    assert_eq!(b.radios.squawk, b.engine.view().assigned.squawk);
    assert!(!b.log.iter().any(|l| l.contains("  PM: ")), "{}", b.text());
}

#[test]
fn commands_are_grounded_in_the_state() {
    let mut b = manual();
    let g = b.engine.grounded(&b.world());
    assert!(g.freqs.contains(&121_900_000));
    assert_eq!(g.squawk, None);
    assert_eq!(g.coms.len(), 2);
    assert!(g.transponder && !g.paused);
    b.sim.inject(Fault::Disconnect);
    b.run(1.0);
    assert!(b.engine.grounded(&b.world()).paused);
}

#[test]
fn cues_are_at_most_four_and_all_of_them_are_understood() {
    let mut b = Bench::new(2);
    while !b.engine.view().ended {
        b.step();
        let cues = b.engine.cues(&b.world());
        assert!(cues.len() <= 4);
        if pending(&b).is_some() && !cues.is_empty() {
            assert_eq!(cues[0].title, "Cotejar");
        }
        for c in cues {
            let plan = b.plan_text(&c.say, TxFrom::Pilot);
            assert_ne!(plan.parsed.intent, Intent::Unknown, "{}", c.say);
        }
    }
}

/// `SimCommand` and `SimLink` are what the PM and the bench share with the application.
#[test]
fn a_swap_reaches_the_simulator() {
    let mut b = Bench::new(0);
    b.run_until(60.0, |b| b.radios.com[0].active == 121_700_000);
    assert!(
        b.text()
            .contains(&format!("{:?}", SimCommand::Swap { com: 1 }))
    );
    b.sim.request_airport("ZZAA");
}

#[test]
fn squawks_are_repeatable_and_never_reserved() {
    let code = |seed| {
        let mut b = Bench::with(seed, EngineConfig::default(), false);
        clearance(&mut b);
        match pending(&b) {
            Some(Action::IfrClearance { squawk, .. }) => squawk,
            other => panic!("{other:?}"),
        }
    };
    let codes: Vec<u16> = (0..30).map(code).collect();
    assert_eq!(codes[7], code(7));
    assert!(codes.iter().any(|c| *c != codes[0]));
    for c in codes {
        let digits = [c / 1000, c / 100 % 10, c / 10 % 10, c % 10];
        assert!(digits.iter().all(|d| *d < 8), "{c}");
        assert!((1..7).contains(&digits[0]) && c % 100 != 0, "{c}");
    }
}

#[test]
fn without_a_centre_the_route_is_silent_and_approach_takes_over() {
    let mut b = Bench::new(0);
    let all = [
        synthetic::alpha(),
        synthetic::bravo(),
        synthetic::center_station_airport(),
    ];
    for mut raw in all {
        raw.freqs.retain(|f| !f.name.contains("Center"));
        let airport = Airport::build(&raw, b.airports.convention());
        let pos = b.world().ac.pos;
        b.airports.insert(airport, pos);
    }
    let outs = b.run_until(2500.0, |b| b.phase() == Phase::Enroute);
    let warned = alerts(&outs)
        .iter()
        .filter(|a| matches!(a, Alert::NoService(Role::Center)))
        .count();
    let later = b.run(60.0);
    let more = alerts(&later).contains(&&Alert::NoService(Role::Center));
    assert_eq!(warned + usize::from(more), 1, "{}", b.text());
    assert!(b.engine.view().active.is_none());
    b.run_until(3500.0, |b| b.engine.view().ended);
    let at = b.airports.containing(b.world().ac.pos).unwrap();
    assert_eq!(at.icao, "ZZBB", "{}", b.text());
}

// --- the life of a runway clearance -----------------------------------------------------------

fn cleared_for_takeoff() -> Bench {
    let mut b = at_the_hold();
    let outs = b.say_cue("Pronto para decolar");
    assert_eq!(said(&outs), ["Takeoff"], "{}", b.text());
    b
}

fn words(outs: &[Output], name: &str) -> String {
    let find = |o: &Output| match o {
        Output::Say {
            action, rendered, ..
        } if action.name() == name => Some(rendered.written.clone()),
        _ => None,
    };
    outs.iter().find_map(find).unwrap_or_default()
}

fn incursion(outs: &[Output]) -> bool {
    alerts(outs)
        .iter()
        .any(|a| matches!(a, Alert::Incursion { .. }))
}

#[test]
fn a_blocked_runway_stops_the_takeoff_before_and_during_the_roll() {
    let blocked = || Fault::RunwayBlocked(Some(("ZZAA".into(), "27".into())));
    let mut b = cleared_for_takeoff();
    b.obeys = false;
    b.say_cue("Cotejar");
    b.sim.inject(blocked());
    let outs = b.run(2.0);
    assert_eq!(
        words(&outs, "HoldPosition"),
        "ZZ-DMO, hold position, cancel takeoff, I say again, cancel takeoff, traffic on the runway"
    );
    b.say_cue("Cotejar");
    assert!(said(&b.run(60.0)).is_empty(), "{}", b.text());
    // Free again: cleared anew, without another request.
    b.sim.inject(Fault::RunwayBlocked(None));
    assert_eq!(said(&b.run(10.0)), ["Takeoff"], "{}", b.text());

    let mut b = cleared_for_takeoff();
    b.say_cue("Cotejar");
    b.run_until(120.0, |b| b.phase() == Phase::TakeoffRoll);
    b.sim.inject(blocked());
    let outs = b.run(2.0);
    assert_eq!(
        words(&outs, "HoldPosition"),
        "ZZ-DMO, stop immediately, I say again, stop immediately, traffic on the runway"
    );
    assert!(!incursion(&b.run(60.0)), "{}", b.text());
}

#[test]
fn a_wind_change_cancels_the_takeoff_and_sends_the_aircraft_to_the_other_end() {
    let mut b = cleared_for_takeoff();
    b.obeys = false;
    b.say_cue("Cotejar");
    b.wind = Some((20.0, 90.0));
    let outs = b.run_until(1200.0, |b| b.phase() != Phase::HoldingShort);
    assert_eq!(b.phase(), Phase::TaxiOut, "{}", b.text());
    assert!(
        words(&outs, "HoldPosition").contains("cancel takeoff, runway change"),
        "{}",
        b.text()
    );
    b.say_cue("Cotejar");
    let outs = b.run(14.0);
    assert_eq!(said(&outs), ["Handoff"], "{}", b.text());
    b.say_cue("Cotejar");
    b.tune_role("ZZAA", Role::Ground);
    b.run(1.0);
    let outs = b.pilot("Aurora Ground, ZZ-DMO, request taxi");
    assert!(words(&outs, "Taxi").contains("runway 09"), "{}", b.text());
}

#[test]
fn lining_up_on_another_runway_ends_the_clearance() {
    let mut b = cleared_for_takeoff();
    b.obeys = false;
    b.say_cue("Cotejar");
    let a = b.airports.get("ZZAA").unwrap();
    let end = a.end("04").unwrap().end;
    let start = a.frame.to_latlon(end.threshold);
    let along = |nm| offset(start, end.heading_true, nm);
    b.order(DemoOrder::Taxi(vec![
        b.world().ac.pos,
        along(0.05),
        along(0.3),
    ]));
    let outs = b.run_until(600.0, |b| b.phase() == Phase::LinedUp);
    let mut all = outs;
    all.extend(b.run(5.0));
    assert!(incursion(&all), "{}", b.text());
    assert!(
        words(&all, "HoldPosition").contains("wrong runway"),
        "{}",
        b.text()
    );
    let outs = b.pilot("Aurora Tower, ZZ-DMO, ready for departure, runway 04");
    assert_eq!(said(&outs), ["HoldPosition"], "{}", b.text());
}

#[test]
fn a_touch_and_go_is_one_clearance_for_landing_and_leaving() {
    let mut b = vfr();
    b.tune_role("ZZAA", Role::Ground);
    b.say_cue("Pedir saída VFR");
    b.say_cue("Cotejar");
    b.run_until(900.0, |b| b.phase() == Phase::HoldingShort);
    b.run(5.0);
    b.say_cue("Cotejar");
    b.tune_role("ZZAA", Role::Tower);
    b.say_cue("Pronto para decolar");
    b.say_cue("Cotejar");
    b.run_until(200.0, |b| b.phase() == Phase::Pattern);
    b.pilot("Aurora Tower, ZZ-DMO, request touch and go");
    b.say_cue("Cotejar");
    b.order(DemoOrder::Climb(1500.0));
    b.order(DemoOrder::Approach {
        icao: "ZZAA".into(),
        runway: "27".into(),
    });
    b.run_until(1500.0, |b| {
        matches!(pending(b), Some(Action::TouchAndGo { .. }))
    });
    b.say_cue("Cotejar");
    let mut outs = b.run_until(400.0, |b| b.phase() == Phase::Landing);
    // The demo cannot leave again before it stops, so the climb is made here.
    let mut ac = b.world().ac.clone();
    ac.on_ground = false;
    ac.vs_fpm = 900.0;
    let mut e = b.engine.clone();
    let mut now = b.now;
    for _ in 0..40 {
        now += 0.5;
        ac.alt_agl_ft += 7.5;
        ac.alt_msl_ft += 7.5;
        let w = World {
            now,
            ac: &ac,
            ..b.world()
        };
        outs.extend(e.tick(&w));
    }
    assert_eq!(e.view().phase, Phase::InitialClimb, "{}", b.text());
    assert!(!incursion(&outs), "{}", b.text());
    // Used up: it does not come back.
    let w = World {
        now,
        ac: &ac,
        ..b.world()
    };
    let tx = PilotTx {
        text: "Aurora Tower, ZZ-DMO, say again".into(),
        from: TxFrom::Pilot,
        com: 1,
        low_confidence: false,
    };
    let plan = e.plan_turn(&w, &tx);
    let outs = e.apply(&w, &plan, plan.default, None);
    assert!(!said(&outs).is_empty());
    assert!(!said(&outs).contains(&"TouchAndGo"), "{:?}", said(&outs));
}

#[test]
fn an_aircraft_stopped_on_the_runway_is_told_once_to_leave_it() {
    let mut b = inbound();
    b.run_until(3000.0, |b| b.phase() == Phase::RunwayExit);
    b.obeys = false;
    b.order(DemoOrder::Hold);
    let outs = b.run(90.0);
    let told = said(&outs).iter().filter(|n| **n == "ExitRunway").count();
    assert_eq!(told, 1, "{}", b.text());
}

#[test]
fn leaving_the_taxi_route_brings_a_new_one() {
    let mut b = Bench::new(0);
    b.run_until(400.0, |b| b.phase() == Phase::TaxiOut);
    b.run(20.0);
    b.obeys = false;
    let ac = b.world().ac;
    let aside = offset(ac.pos, norm360(ac.hdg_true + 60.0), 0.3);
    b.order(DemoOrder::Taxi(vec![ac.pos, aside]));
    let outs = b.run_until(120.0, |b| {
        matches!(pending(b), Some(Action::TaxiCorrection { .. }))
    });
    assert!(
        alerts(&outs).contains(&&Alert::OffTaxiRoute),
        "{}",
        b.text()
    );
    let outs = b.run_until(60.0, |b| pending(b).is_none());
    assert!(
        outs.iter().any(|o| matches!(o, Output::Route(Some(_)))),
        "{}",
        b.text()
    );
}

#[test]
fn with_a_runway_missing_from_the_map_the_taxi_has_no_route() {
    let mut b = manual();
    let mut raw = synthetic::alpha();
    let mut bad = raw.runways[0].clone();
    bad.length_m = -1.0;
    raw.runways.push(bad);
    let airport = Airport::build(&raw, b.airports.convention());
    assert!(airport.report.discarded_runways > 0);
    let pos = b.world().ac.pos;
    b.airports.insert(airport, pos);
    b.tune_role("ZZAA", Role::Ground);
    let outs = b.pilot("Aurora Ground, ZZ-DMO, request taxi");
    assert_eq!(
        words(&outs, "Taxi"),
        "ZZ-DMO, Aurora Ground, taxi to holding point runway 27, at your discretion, QNH 1012"
    );
    let outs = b.say_cue("Cotejar");
    assert!(alerts(&outs).contains(&&Alert::NoTaxiGuidance));
}

#[test]
fn after_a_mayday_on_the_ground_only_a_new_request_moves_the_aircraft() {
    let mut b = cleared_for_takeoff();
    b.say_cue("Cotejar");
    let outs = b.pilot("Mayday, mayday, mayday, Aurora Tower, ZZ-DMO, engine fire");
    assert_eq!(
        words(&outs, "AckEmergency"),
        "ZZ-DMO, roger mayday, hold position, say assistance required"
    );
    b.obeys = false;
    b.order(DemoOrder::Hold);
    assert!(said(&b.run(60.0)).is_empty(), "{}", b.text());
    let outs = b.pilot("Aurora Tower, ZZ-DMO, ready for departure, runway 27");
    assert_eq!(said(&outs), ["Takeoff"], "{}", b.text());
}

#[test]
fn the_expected_approach_owes_only_the_altimeter_setting() {
    let mut b = Bench::new(0);
    b.run_until(4000.0, |b| {
        matches!(pending(b), Some(Action::ExpectApproach { .. }))
    });
    let Some(Action::ExpectApproach {
        runway,
        altimeter: Some(q),
        ..
    }) = pending(&b)
    else {
        panic!("{}", b.text())
    };
    let answer = |text: String| {
        let mut e = b.engine.clone();
        let tx = PilotTx {
            text,
            from: TxFrom::Pilot,
            com: 1,
            low_confidence: false,
        };
        let plan = e.plan_turn(&b.world(), &tx);
        let outs = e.apply(&b.world(), &plan, plan.default, None);
        let said: Vec<String> = said(&outs).iter().map(|s| s.to_string()).collect();
        (said, e.view().pending.is_some())
    };
    let qnh = q.hpa;
    assert_eq!(answer(format!("QNH {qnh}, ZZ-DMO")), (vec![], false));
    let full = format!("QNH {qnh}, expect ILS approach runway {runway}, ZZ-DMO");
    assert_eq!(answer(full), (vec![], false));
    let wrong = ["CorrectReadback".to_string()].to_vec();
    let other = format!("QNH {qnh}, expect ILS approach runway 09, ZZ-DMO");
    assert_eq!(answer(other), (wrong.clone(), true));
    assert_eq!(answer(format!("QNH {}, ZZ-DMO", qnh - 10)), (wrong, true));
    let missing = ["RequestReadback".to_string()].to_vec();
    assert_eq!(answer("Roger, ZZ-DMO".into()), (missing, true));
}

// --- what is still owed ----------------------------------------------------------------------

fn crew_stops(b: &mut Bench) {
    b.pm_cfg.autopilot_crew = false;
    b.pm_cfg.reads_back = false;
    b.pm_cfg.level = 1;
}

/// Flies with the crew until `want` is waiting for its answer, then leaves the radio to the test.
fn owing(want: fn(&Action) -> bool) -> Bench {
    let mut b = Bench::new(0);
    b.run_until(4000.0, |b| pending(b).as_ref().is_some_and(want));
    crew_stops(&mut b);
    b
}

fn last_strip(b: &Bench) -> (String, StripState) {
    let s = b.engine.view().strips.last().unwrap().clone();
    (s.title, s.state)
}

#[test]
fn a_mangled_readback_is_still_a_readback() {
    for text in [
        "Clear to Boreal airport, runway 27, climb and maintain 7000 ft, squawk 1111, frequency 119.1, ZZ-DMO",
        "ZZ-DMO, runway 27 vacated, squawk 1111",
        "ZZ-DMO, climbing 7000 ft",
    ] {
        let mut b = manual();
        clearance(&mut b);
        let outs = b.pilot(text);
        assert_eq!(said(&outs), ["CorrectReadback"], "{}", b.text());
        assert!(pending(&b).is_some());
        assert_eq!(last_strip(&b).1, StripState::Pending);
    }
}

#[test]
fn a_new_request_waits_for_the_readback() {
    let mut b = manual();
    clearance(&mut b);
    for text in ["request pushback", "request taxi"] {
        let outs = b.pilot(&format!("ZZ-DMO, {text}"));
        assert_eq!(said(&outs), ["RequestReadback"], "{}", b.text());
        assert!(matches!(pending(&b), Some(Action::IfrClearance { .. })));
    }
}

#[test]
fn an_altimeter_nobody_understands_does_not_hold_the_flight() {
    let mut b = owing(|a| matches!(a, Action::ExpectApproach { .. }));
    let bad = "QNH 101, expect ILS approach runway 15, ZZ-DMO";
    let count = |outs: &[Output]| said(outs).len();
    assert_eq!(said(&b.pilot(bad)).len(), 1, "{}", b.text());
    let text = words(&b.pilot(bad), "RequestReadback");
    assert!(text.starts_with("ZZ-DMO, confirm QNH 1"), "{text}");
    let cue = b.engine.cues(&b.world())[0].say.clone();
    assert!(cue.starts_with("QNH 1") && !cue.contains("ILS"), "{cue}");
    assert_eq!(count(&b.pilot(bad)), 0, "{}", b.text());
    assert_eq!(count(&b.run(28.0)), 0, "{}", b.text());
    let mut outs = vec![];
    while said(&outs).is_empty() {
        outs = b.step();
        assert!(b.now < 2100.0, "{}", b.text());
    }
    assert_eq!(said(&outs), ["RequestReadback"], "{}", b.text());
    let text = words(&b.pilot(bad), "RequestReadback");
    assert!(text.starts_with("ZZ-DMO, QNH 1"), "{text}");
    assert!(pending(&b).is_none());
    let expected = ("Aproximação prevista".to_string(), StripState::Unconfirmed);
    assert_eq!(last_strip(&b), expected);
    let outs = b.run(400.0);
    assert!(said(&outs).contains(&"Descend"), "{}", b.text());
}

#[test]
fn a_clearance_never_read_back_right_is_never_in_force() {
    let mut b = owing(|a| matches!(a, Action::Descend { .. }));
    let before = b.engine.view().assigned.alt_ft;
    let mut times = vec![];
    for _ in 0..5 {
        b.pilot("ZZ-DMO, descending 7700 ft");
        let from = b.now;
        while said(&b.step()).is_empty() {
            assert!(b.now - from < 70.0, "{}", b.text());
        }
        times.push(b.now - from);
        assert!(matches!(pending(&b), Some(Action::Descend { .. })));
        assert_eq!(b.engine.view().assigned.alt_ft, before);
    }
    // 25 s, 30 s and then once a minute, for as long as it takes, plus the words themselves.
    for (got, want) in times.iter().zip([25.0, 25.0, 30.0, 60.0, 60.0]) {
        assert!((want - 1.0..want + 13.0).contains(got), "{times:?}");
    }
    let outs = b.run(400.0);
    assert!(said(&outs).len() >= 5 && !alerts(&outs).contains(&&Alert::LostComm));
    b.say_cue("Cotejar");
    let v = b.engine.view();
    assert_ne!(v.assigned.alt_ft, before, "{}", b.text());
    let done = |s: &Strip| s.title == "Descer" && s.state == StripState::Done;
    assert!(v.strips.iter().any(done), "{:?}", v.strips);
}

#[test]
fn a_reminder_to_change_frequency_owes_nothing() {
    let mut b = owing(|a| matches!(a, Action::Handoff { .. }));
    b.say_cue("Cotejar");
    let outs = b.run(70.0);
    assert_eq!(said(&outs), ["Handoff"], "{}", b.text());
    assert!(pending(&b).is_none());
    let cues = b.engine.cues(&b.world());
    assert!(cues.iter().all(|c| c.title != "Cotejar"), "{cues:?}");
}

#[test]
fn a_direct_and_a_stand_are_ticked_only_after_an_answer() {
    let direct: fn(&Action) -> bool = |a| matches!(a, Action::Direct { .. });
    let stand: fn(&Action) -> bool = |a| matches!(a, Action::Taxi { runway: None, .. });
    for (want, wrong) in [
        (direct, "Direct BOREA, ZZ-DMO"),
        (stand, "Taxi to stand 9, ZZ-DMO"),
    ] {
        let mut b = owing(want);
        assert_eq!(last_strip(&b).1, StripState::Pending);
        let mut other = b.engine.clone();
        let cue = b.engine.cues(&b.world())[0].clone();
        assert_eq!(cue.title, "Cotejar");
        let wrong = match pending(&b) {
            Some(Action::Direct { fix }) => {
                let plan = &b.world().plan.waypoints;
                let ends = ["ZZAA", "ZZBB"];
                let next = plan
                    .iter()
                    .find(|p| p.id != fix && !ends.contains(&p.id.as_str()));
                format!("Direct {}, ZZ-DMO", next.unwrap().id)
            }
            _ => wrong.to_string(),
        };
        let outs = b.pilot(&wrong);
        let text = words(&outs, "CorrectReadback");
        assert!(text.contains("negative, "), "{text}\n{}", b.text());
        assert_eq!(last_strip(&b).1, StripState::Pending);
        b.pilot(&cue.say);
        assert_eq!(last_strip(&b).1, StripState::Done, "{}", b.text());
        // "Roger" is an answer too.
        let tx = PilotTx {
            text: "Roger, ZZ-DMO".into(),
            from: TxFrom::Pilot,
            com: 1,
            low_confidence: false,
        };
        let plan = other.plan_turn(&b.world(), &tx);
        other.apply(&b.world(), &plan, plan.default, None);
        assert!(other.view().pending.is_none());
    }
}

#[test]
fn a_request_already_served_is_not_offered() {
    let mut b = owing(|a| matches!(a, Action::Descend { .. }));
    b.say_cue("Cotejar");
    let cues = b.engine.cues(&b.world());
    assert!(cues.iter().all(|c| c.title != "Pedir descida"), "{cues:?}");
}

#[test]
fn nobody_wishes_a_good_flight_to_an_arrival() {
    for seed in 0..3 {
        let cfg = EngineConfig {
            profile: atc_contracts::atc::Profile::DeceaPt,
            ..EngineConfig::default()
        };
        let mut b = Bench::with(seed, cfg, true);
        b.run_until(4000.0, |b| b.phase() == Phase::Approach);
        let from = b.log.len();
        b.run_until(3000.0, |b| b.engine.view().ended);
        let late = b.log[from..].join("\n");
        assert!(!late.contains("bom voo"), "{late}");
    }
}

// --- another aircraft, another place ---------------------------------------------------------

#[test]
fn another_aircraft_in_flight_keeps_the_plan_and_loses_the_clearances() {
    let mut b = owing(|a| matches!(a, Action::Descend { .. }));
    let squawk = b.engine.view().assigned.squawk;
    let swapped = |b: &Bench| {
        let mut ac = b.world().ac.clone();
        ac.ident.title = "Another aircraft".into();
        ac.ident.atc_id = "ZZ-NEW".into();
        ac
    };
    let mut e = b.engine.clone();
    let ac = swapped(&b);
    let now = b.now + 0.5;
    let outs = e.tick(&World {
        now,
        ac: &ac,
        ..b.world()
    });
    assert!(alerts(&outs).contains(&&Alert::AircraftChanged));
    let v = e.view();
    assert_eq!((v.pending, v.assigned.alt_ft), (None, None));
    assert_eq!(v.assigned.squawk, squawk);
    assert_eq!(v.callsign, "ZZ-NEW");
    assert_eq!(v.strips.last().unwrap().state, StripState::Unconfirmed);
    // The flight goes on: the descent is given again, to the new call sign.
    let mut spoken = vec![];
    for _ in 0..60 {
        b.step();
        let ac = swapped(&b);
        spoken.extend(e.tick(&World {
            ac: &ac,
            ..b.world()
        }));
    }
    assert!(
        words(&spoken, "Descend").starts_with("ZZ-NEW"),
        "{spoken:?}"
    );
    // On the ground, the runway is no longer cleared either.
    let mut b = cleared_for_takeoff();
    let mut ac = b.world().ac.clone();
    ac.ident.title = "Another aircraft".into();
    let mut e = b.engine.clone();
    let now = b.now + 0.5;
    e.tick(&World {
        now,
        ac: &ac,
        ..b.world()
    });
    let tx = PilotTx {
        text: "Aurora Tower, say again".into(),
        from: TxFrom::Pilot,
        com: 1,
        low_confidence: false,
    };
    let w = World {
        now,
        ac: &ac,
        ..b.world()
    };
    let plan = e.plan_turn(&w, &tx);
    let outs = e.apply(&w, &plan, plan.default, None);
    assert!(!said(&outs).contains(&"Takeoff"), "{:?}", said(&outs));
    b.step();
}

#[test]
fn an_aircraft_found_in_the_air_is_followed_from_there() {
    // The engine believes it is still at the stand, with a clearance to read back.
    let mut b = manual();
    clearance(&mut b);
    let mut ac = b.world().ac.clone();
    ac.on_ground = false;
    ac.gs_kt = 180.0;
    ac.ias_kt = 180.0;
    ac.alt_agl_ft = 4000.0;
    ac.alt_msl_ft += 4000.0;
    ac.alt_ind_ft += 4000.0;
    let mut e = b.engine.clone();
    let mut outs = vec![];
    for i in 1..=20 {
        outs.extend(e.tick(&World {
            now: b.now + 0.5 * f64::from(i),
            ac: &ac,
            ..b.world()
        }));
    }
    let from = Phase::Parked;
    let desync = |o: &&Alert| matches!(o, Alert::Desync { from: f, .. } if *f == from);
    assert_eq!(alerts(&outs).iter().filter(|a| desync(a)).count(), 1);
    let v = e.view();
    assert!(v.pending.is_none() && !v.ended);
    assert_eq!(v.assigned.squawk, None, "nothing unread came into force");
    assert_eq!(v.strips.last().unwrap().state, StripState::Unconfirmed);
    assert!(
        said(&outs).iter().all(|n| *n == "Atis"),
        "{:?}",
        said(&outs)
    );
    assert_eq!(v.expected.map(|s| s.role), Some(Role::Departure));
}

#[test]
fn the_short_cue_closes_every_instruction_in_every_profile() {
    use atc_contracts::atc::Profile;
    for profile in [Profile::IcaoEn, Profile::FaaEn, Profile::DeceaPt] {
        let cfg = EngineConfig {
            profile,
            ..EngineConfig::default()
        };
        let mut b = Bench::with(0, cfg, true);
        let mut last = None;
        let mut asked = vec![];
        while !b.engine.view().ended {
            assert!(b.now < 4000.0, "{}", b.text());
            b.step();
            let now = pending(&b);
            if now == last {
                continue;
            }
            last = now;
            let Some(action) = &last else { continue };
            let mut e = b.engine.clone();
            let say = |e: &mut atc_engine::Engine, text: String| {
                let tx = PilotTx {
                    text,
                    from: TxFrom::Pilot,
                    com: 1,
                    low_confidence: false,
                };
                let plan = e.plan_turn(&b.world(), &tx);
                e.apply(&b.world(), &plan, plan.default, None)
            };
            say(&mut e, "Roger, ZZ-DMO".into());
            if e.view().pending.is_none() {
                continue; // no item is mandatory
            }
            let outs = say(&mut e, "Roger, ZZ-DMO".into());
            asked.push(words(&outs, "RequestReadback"));
            let cue = e.cues(&b.world())[0].say.clone();
            say(&mut e, cue.clone());
            let left = e.view().pending;
            assert!(
                left.as_ref() != Some(action),
                "{profile:?} {action:?}: {cue}"
            );
        }
        let word = if profile == Profile::DeceaPt {
            "confirme "
        } else {
            "confirm "
        };
        assert!(asked.len() > 8, "{asked:?}");
        assert!(asked.iter().all(|t| t.contains(word)), "{asked:#?}");
    }
}
