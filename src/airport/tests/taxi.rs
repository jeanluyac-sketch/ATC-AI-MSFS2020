//! Routes, exits, monitor and runway in use over the fictitious airports.

use atc_airport::*;
use atc_contracts::geo::{Xy, diff180};
use atc_contracts::sim::{AircraftIdent, AircraftState, Environment};

fn alpha() -> Airport {
    Airport::build(&synthetic::alpha(), None)
}

fn request(from: &str, to: TaxiTarget, allow: &[&str]) -> TaxiRequest {
    TaxiRequest {
        from: TaxiOrigin::Stand(from.into()),
        to,
        allow_crossings: allow.iter().map(|s| s.to_string()).collect(),
        weight_lb: None,
    }
}

fn runway(name: &str) -> TaxiTarget {
    TaxiTarget::Runway(name.into())
}

fn stand(name: &str) -> TaxiTarget {
    TaxiTarget::Stand(name.into())
}

fn dist(a: Xy, b: Xy) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn state(a: &Airport, t: f64, p: Xy, gs_kt: f64, hdg: f64) -> AircraftState {
    AircraftState {
        t,
        paused: false,
        on_ground: true,
        pos: a.frame.to_latlon(p),
        alt_msl_ft: a.elev_ft,
        alt_ind_ft: a.elev_ft,
        alt_agl_ft: 0.0,
        gs_kt,
        ias_kt: 0.0,
        vs_fpm: 0.0,
        hdg_true: hdg,
        hdg_mag: hdg,
        track_true: hdg,
        parking_brake: None,
        engines_running: None,
        weight_lb: None,
        ident: AircraftIdent::default(),
        env: Environment::default(),
    }
}

/// Drives along `points` at 15 kt, sampling at 4 Hz, then stops for `stop_s`.
struct Drive {
    t: f64,
    events: Vec<TaxiEvent>,
}

impl Drive {
    fn go(&mut self, m: &mut TaxiMonitor, a: &Airport, points: &[Xy]) {
        for w in points.windows(2) {
            let len = dist(w[0], w[1]);
            let hdg = (w[1].x - w[0].x)
                .atan2(w[1].y - w[0].y)
                .to_degrees()
                .rem_euclid(360.0);
            let n = (len / 1.93).ceil().max(1.0) as usize;
            for i in 1..=n {
                let k = i as f64 / n as f64;
                let p = Xy {
                    x: w[0].x + (w[1].x - w[0].x) * k,
                    y: w[0].y + (w[1].y - w[0].y) * k,
                };
                self.t += 0.25;
                self.events
                    .extend(m.update(a, &state(a, self.t, p, 15.0, hdg)));
            }
        }
    }

    fn stop(&mut self, m: &mut TaxiMonitor, a: &Airport, p: Xy, hdg: f64, seconds: f64) {
        let until = self.t + seconds;
        while self.t < until {
            self.t += 0.25;
            self.events
                .extend(m.update(a, &state(a, self.t, p, 0.0, hdg)));
        }
    }
}

fn drive() -> Drive {
    Drive {
        t: 0.0,
        events: vec![],
    }
}

#[test]
fn common_routes_speak_only_names_from_the_data() {
    let a = alpha();
    let r = a.plan_taxi(&request("1", runway("27"), &[])).unwrap();
    assert_eq!(r.vias, ["B", "E", "A"]);
    assert!(r.crossings.is_empty() && !r.degraded);
    let h = r.hold_short.unwrap();
    assert_eq!((h.runway.as_str(), h.end.as_deref()), ("09/27", Some("27")));
    assert!((h.along_m - 60.0).abs() < 0.1);
    assert!((h.pos.y - 525.0).abs() < 0.1);

    // The 50 m between B and A have no name: left out, not invented, and not a degraded route.
    let r = a.plan_taxi(&request("1", runway("09"), &[])).unwrap();
    assert!(
        r.legs
            .iter()
            .any(|l| l.kind == LegKind::Taxi && l.name.is_none())
    );
    assert_eq!(r.vias, ["B", "A"]);
    assert!(!r.degraded);
}

#[test]
fn long_unnamed_stretch_degrades_the_route() {
    let mut raw = synthetic::alpha();
    let e = raw.names.iter().position(|n| n == "E").unwrap();
    raw.names[e] = "  ".into();
    let a = Airport::build(&raw, None);
    let r = a.plan_taxi(&request("1", runway("22"), &[])).unwrap();
    assert_eq!(r.vias, ["B"]);
    assert!(r.degraded);
}

#[test]
fn crossing_needs_permission_and_the_closed_way_is_never_used() {
    let a = alpha();
    let refused = a.plan_taxi(&request("5", runway("27"), &[]));
    assert_eq!(
        refused,
        Err(TaxiError::CrossingRequired(vec!["04/22".into()]))
    );
    let r = a.plan_taxi(&request("5", runway("27"), &["04"])).unwrap();
    assert_eq!(r.vias, ["D", "E", "A"]);
    assert_eq!(r.crossings.len(), 1);
    let c = &r.crossings[0];
    assert_eq!((c.runway.as_str(), c.along), ("04/22", false));
    assert_eq!(c.hold.as_ref().unwrap().end, None);
    for w in r.nodes.windows(2) {
        assert!(a.graph.edges.iter().any(|e| {
            e.kind != PathKind::Closed && ((e.a, e.b) == (w[0], w[1]) || (e.b, e.a) == (w[0], w[1]))
        }));
    }
}

#[test]
fn closed_link_leaves_no_route() {
    let mut raw = synthetic::alpha();
    let d = raw.names.iter().position(|n| n == "D").unwrap() as u32;
    for p in raw.paths.iter_mut().filter(|p| p.name_index == d) {
        p.kind = 5;
    }
    let a = Airport::build(&raw, None);
    let r = a.plan_taxi(&request("5", runway("27"), &["04/22"]));
    assert_eq!(r, Err(TaxiError::NoRoute));
}

#[test]
fn unusable_requests() {
    let a = alpha();
    let plan = |from: &str, to| a.plan_taxi(&request(from, to, &[]));
    assert_eq!(plan("7", runway("27")), Err(TaxiError::StandAmbiguous));
    assert_eq!(plan("1", stand("7")), Err(TaxiError::StandAmbiguous));
    assert_eq!(plan("1", stand("99")), Err(TaxiError::TargetNotFound));
    assert_eq!(plan("1", runway("18")), Err(TaxiError::TargetNotFound));
    let far = TaxiRequest {
        from: TaxiOrigin::Position(Xy { x: 0.0, y: -900.0 }),
        ..request("1", runway("27"), &[])
    };
    assert_eq!(a.plan_taxi(&far), Err(TaxiError::OriginNotOnGraph));
    let c = Airport::build(&synthetic::uncontrolled(), None);
    assert_eq!(
        c.plan_taxi(&request("1", runway("18"), &[])),
        Err(TaxiError::NoGraph)
    );
}

#[test]
fn weight_limit_closes_a_path() {
    let mut raw = synthetic::alpha();
    let e = raw.names.iter().position(|n| n == "E").unwrap() as u32;
    for p in raw.paths.iter_mut().filter(|p| p.name_index == e) {
        p.weight_lb = 10_000;
    }
    let a = Airport::build(&raw, None);
    let mut req = request("1", runway("27"), &[]);
    req.weight_lb = Some(9_000.0);
    assert_eq!(a.plan_taxi(&req).unwrap().vias, ["B", "E", "A"]);
    req.weight_lb = Some(50_000.0);
    assert_eq!(a.plan_taxi(&req).unwrap().vias, ["B", "A"]);
}

#[test]
fn runway_without_holding_point_gives_a_degraded_route() {
    let mut raw = synthetic::bravo();
    for p in &mut raw.points {
        p.kind = 1;
    }
    let a = Airport::build(&raw, None);
    assert_eq!(a.report.runways_without_hold, ["15/33"]);
    let r = a.plan_taxi(&request("1", runway("15"), &[])).unwrap();
    assert!(r.degraded && r.hold_short.is_none() && r.crossings.is_empty());
}

#[test]
fn exits_and_taxi_in_work_in_both_directions() {
    let b = Airport::build(&synthetic::bravo(), None);
    for (ap, ends) in [(alpha(), ["09", "27"]), (b, ["15", "33"])] {
        for end in ends {
            let exits = ap.runway_exits(end);
            assert_eq!(exits.len(), 4);
            assert!(exits.windows(2).all(|w| w[0].along_m < w[1].along_m));
            assert!(exits.iter().any(|x| (900.0..2200.0).contains(&x.along_m)));
            let hdg = ap.end(end).unwrap().end.heading_true;
            for x in &exits {
                assert!(x.via.is_some());
                let clear = *x.points.last().unwrap();
                assert!(ap.on_runway(clear, 40.0).is_none());
                let s = ap.suggest_stand(clear, &[]).unwrap().name.clone();
                let r = ap.plan_taxi(&TaxiRequest {
                    from: TaxiOrigin::Position(clear),
                    ..request("", stand(&s), &[])
                });
                assert_eq!(r.unwrap().stand, Some(s));

                let line = ap.lineup_path(&x.hold, end).unwrap();
                let last = (line[1], line[2]);
                let h = (last.1.x - last.0.x)
                    .atan2(last.1.y - last.0.y)
                    .to_degrees();
                assert!(diff180(h, hdg).abs() < 0.01);
            }
        }
    }
}

#[test]
fn leaving_the_runway_is_not_a_crossing_and_occupied_stands_are_skipped() {
    let a = alpha();
    let on_runway = Xy {
        x: -500.0,
        y: 600.0,
    };
    let r = a
        .plan_taxi(&TaxiRequest {
            from: TaxiOrigin::Position(on_runway),
            ..request("", stand("4"), &[])
        })
        .unwrap();
    assert!(r.crossings.is_empty());
    let near = a.suggest_stand(on_runway, &[]).unwrap();
    assert_eq!(near.name, "4");
    assert_eq!(a.suggest_stand(on_runway, &[near.pos]).unwrap().name, "3");
}

#[test]
fn pushback_faces_along_the_taxiway() {
    let a = alpha();
    let p = a.pushback("1").unwrap();
    assert!((p.facing_true - 90.0).abs() < 0.1 && (p.distance_m - 60.0).abs() < 0.1);
    assert_eq!(p.via.as_deref(), Some("B"));
    assert_eq!(a.pushback("7"), None);
}

#[test]
fn location_on_the_surface() {
    let a = alpha();
    let at = |x, y, hdg| a.locate(&state(&a, 0.0, Xy { x, y }, 0.0, hdg));
    assert_eq!(at(-1000.0, 40.0, 180.0).stand.as_deref(), Some("1"));
    let dup = at(-200.0, 40.0, 180.0);
    assert_eq!((dup.element, dup.stand), (Element::Stand, None));
    let taxi = at(0.0, 400.0, 90.0);
    assert_eq!(
        (taxi.element, taxi.via.as_deref()),
        (Element::Taxiway, Some("A"))
    );
    assert_eq!(at(-500.0, 375.0, 0.0).element, Element::Unnamed);
    let lined = at(1440.0, 600.0, 270.0);
    assert_eq!(lined.runway.as_deref(), Some("09/27"));
    assert_eq!(lined.at_threshold.as_deref(), Some("27"));
    assert_eq!(at(1440.0, 600.0, 180.0).at_threshold, None);
    assert_eq!(at(0.0, -900.0, 0.0).element, Element::OffGraph);
}

#[test]
fn monitor_reaches_the_holding_point_then_enters_with_clearance() {
    let a = alpha();
    let r = a.plan_taxi(&request("1", runway("27"), &[])).unwrap();
    let hold = r.hold_short.clone().unwrap();
    let mut m = TaxiMonitor::default();
    m.activate(r.clone());
    let mut d = drive();
    d.go(&mut m, &a, &r.points);
    d.stop(&mut m, &a, hold.pos, 0.0, 40.0);
    let id = || "09/27".to_string();
    assert_eq!(
        d.events,
        [
            TaxiEvent::HoldShortApproached,
            TaxiEvent::HoldShortReached { runway: id() },
            TaxiEvent::DestinationReached,
        ]
    );
    assert!((m.progress_m() - r.length_m).abs() < 1.0);

    d.events.clear();
    m.clear_runway("27");
    d.go(&mut m, &a, &a.lineup_path(&hold, "27").unwrap());
    d.stop(
        &mut m,
        &a,
        Xy {
            x: 1390.0,
            y: 600.0,
        },
        270.0,
        30.0,
    );
    assert_eq!(
        d.events,
        [
            TaxiEvent::HoldShortCrossed {
                runway: id(),
                cleared: true
            },
            TaxiEvent::RunwayEntered { runway: id() },
        ]
    );
}

#[test]
fn crossing_without_clearance_is_an_incursion() {
    let a = alpha();
    let r = a
        .plan_taxi(&request("5", runway("27"), &["04/22"]))
        .unwrap();
    let id = || "04/22".to_string();
    for cleared in [false, true] {
        let mut m = TaxiMonitor::default();
        m.activate(r.clone());
        if cleared {
            m.clear_runway("04");
        }
        let mut d = drive();
        d.go(&mut m, &a, &r.points);
        let crossed = TaxiEvent::HoldShortCrossed {
            runway: id(),
            cleared,
        };
        assert!(d.events.contains(&crossed));
        assert!(d.events.contains(&TaxiEvent::RunwayExited { runway: id() }));
        let incursion = TaxiEvent::Incursion { runway: id() };
        assert_eq!(d.events.contains(&incursion), !cleared);
        assert!(!d.events.contains(&TaxiEvent::OffRoute));
    }
}

#[test]
fn line_crossed_between_two_distant_samples() {
    let a = alpha();
    let r = a.plan_taxi(&request("1", runway("27"), &[])).unwrap();
    let mut m = TaxiMonitor::default();
    m.activate(r);
    let at = |y| Xy { x: 1440.0, y };
    m.update(&a, &state(&a, 0.0, at(450.0), 30.0, 0.0));
    let events = m.update(&a, &state(&a, 4.0, at(560.0), 30.0, 0.0));
    let crossed = TaxiEvent::HoldShortCrossed {
        runway: "09/27".into(),
        cleared: false,
    };
    assert_eq!(events, [crossed]);
}

#[test]
fn deviation_is_reported_once() {
    let a = alpha();
    let r = a.plan_taxi(&request("1", runway("09"), &[])).unwrap();
    let mut m = TaxiMonitor::default();
    m.activate(r);
    let mut d = drive();
    let p = |x, y| Xy { x, y };
    // Misses the turn at x = -500 and goes on along B.
    d.go(
        &mut m,
        &a,
        &[p(-1000.0, 40.0), p(-1000.0, 100.0), p(-250.0, 100.0)],
    );
    assert_eq!(d.events, [TaxiEvent::OffRoute]);
}

#[test]
fn stopping_on_a_taxiway_is_reported_once() {
    let a = alpha();
    let r = a.plan_taxi(&request("1", runway("09"), &[])).unwrap();
    let mut m = TaxiMonitor::default();
    m.activate(r);
    let mut d = drive();
    let p = |x, y| Xy { x, y };
    d.stop(&mut m, &a, p(-1000.0, 40.0), 180.0, 60.0);
    d.go(
        &mut m,
        &a,
        &[p(-1000.0, 40.0), p(-1000.0, 100.0), p(-850.0, 100.0)],
    );
    d.stop(&mut m, &a, p(-850.0, 100.0), 90.0, 60.0);
    assert_eq!(d.events, [TaxiEvent::Stopped]);
}

#[test]
fn teleport_and_pause_raise_no_alarm() {
    let a = alpha();
    let r = a.plan_taxi(&request("1", runway("27"), &[])).unwrap();
    let mut m = TaxiMonitor::default();
    m.activate(r);
    m.update(
        &a,
        &state(
            &a,
            0.0,
            Xy {
                x: -1000.0,
                y: 40.0,
            },
            0.0,
            180.0,
        ),
    );
    let events = m.update(
        &a,
        &state(
            &a,
            0.25,
            Xy {
                x: 1000.0,
                y: 400.0,
            },
            10.0,
            90.0,
        ),
    );
    assert_eq!(events, [TaxiEvent::Relocalized]);
    let mut paused = state(
        &a,
        0.5,
        Xy {
            x: 1002.0,
            y: 400.0,
        },
        10.0,
        90.0,
    );
    paused.paused = true;
    assert!(m.update(&a, &paused).is_empty());
    let events = m.update(
        &a,
        &state(
            &a,
            0.75,
            Xy {
                x: 1004.0,
                y: 400.0,
            },
            10.0,
            90.0,
        ),
    );
    assert_eq!(events, [TaxiEvent::Relocalized]);
}

#[test]
fn arrival_at_the_stand_from_the_runway() {
    let a = alpha();
    let exit = &a.runway_exits("09")[2];
    let from = *exit.points.last().unwrap();
    let r = a
        .plan_taxi(&TaxiRequest {
            from: TaxiOrigin::Position(from),
            ..request("", stand("4"), &[])
        })
        .unwrap();
    let mut m = TaxiMonitor::default();
    m.clear_runway("09");
    let mut d = drive();
    d.go(&mut m, &a, &[Xy { x: 0.0, y: 600.0 }, exit.points[0]]);
    d.go(&mut m, &a, &exit.points);
    m.activate(r.clone());
    d.go(&mut m, &a, &r.points);
    d.stop(&mut m, &a, *r.points.last().unwrap(), 180.0, 30.0);
    let id = || "09/27".to_string();
    assert_eq!(
        d.events,
        [
            TaxiEvent::RunwayEntered { runway: id() },
            TaxiEvent::RunwayExited { runway: id() },
            TaxiEvent::DestinationReached,
        ]
    );
}

#[test]
fn runway_in_use_changes_only_after_ten_minutes() {
    let a = alpha();
    let wind = |kt, dir| Environment {
        wind_kt: Some(kt),
        wind_dir_true: Some(dir),
        ..Environment::default()
    };
    let mut mem = RunwayMemory::default();
    let mut at = |env: Option<Environment>, now| {
        let d = a.runway_in_use(env.as_ref(), &mut mem, now).unwrap();
        (d.end, d.reason)
    };
    use RunwayReason::*;
    let west = Some(wind(12.0, 270.0));
    let east = Some(wind(12.0, 90.0));
    assert_eq!(at(west, 0.0), ("27".into(), Headwind));
    assert_eq!(at(east, 100.0), ("27".into(), Held));
    assert_eq!(at(west, 400.0), ("27".into(), Headwind));
    assert_eq!(at(east, 500.0), ("27".into(), Held));
    assert_eq!(at(east, 1099.0), ("27".into(), Held));
    assert_eq!(at(east, 1100.0), ("09".into(), Headwind));

    let calm = a.runway_in_use(Some(&wind(3.0, 220.0)), &mut RunwayMemory::default(), 0.0);
    let calm = calm.unwrap();
    assert_eq!((calm.end.as_str(), calm.reason), ("09", LowestNumber));
    let none = a
        .runway_in_use(None, &mut RunwayMemory::default(), 0.0)
        .unwrap();
    assert_eq!((none.end.as_str(), none.headwind_kt), ("09", None));
}

#[test]
fn waiting_for_the_crossing_is_not_a_stop() {
    let a = alpha();
    let r = a
        .plan_taxi(&request("5", runway("27"), &["04/22"]))
        .unwrap();
    let hold = r.crossings[0].hold.clone().unwrap();
    let i = r.points.iter().position(|p| *p == hold.pos).unwrap();
    let mut m = TaxiMonitor::default();
    m.activate(r.clone());
    let mut d = drive();
    d.go(&mut m, &a, &r.points[..=i]);
    d.stop(&mut m, &a, hold.pos, 310.0, 60.0);
    m.clear_runway("04/22");
    d.stop(&mut m, &a, hold.pos, 310.0, 10.0);
    assert!(!d.events.contains(&TaxiEvent::Stopped));
    d.stop(&mut m, &a, hold.pos, 310.0, 15.0);
    assert_eq!(d.events.last(), Some(&TaxiEvent::Stopped));
}

/// ZZBB has 8 degrees of variation: 15 is 150 magnetic and 158 true.
#[test]
fn headings_and_wind_are_true() {
    let b = Airport::build(&synthetic::bravo(), None);
    let close = |x: f64, y: f64| assert!(diff180(x, y).abs() < 0.01, "{x} != {y}");
    close(b.end("15").unwrap().end.heading_true, 158.0);
    close(b.end("33").unwrap().end.heading_true, 338.0);
    close(b.to_mag(158.0), 150.0);
    close(b.to_true(355.0), 3.0);
    close(b.pushback("1").unwrap().facing_true, 158.0);

    // 244 true is 86 degrees off 15; read against the magnetic 150 it would favour 33.
    let decide = |dir| {
        let env = Environment {
            wind_kt: Some(20.0),
            wind_dir_true: Some(dir),
            ..Environment::default()
        };
        b.runway_in_use(Some(&env), &mut RunwayMemory::default(), 0.0)
            .unwrap()
    };
    assert_eq!(decide(244.0).end, "15");
    let straight = decide(158.0);
    assert!((straight.headwind_kt.unwrap() - 20.0).abs() < 0.01);
    assert!(straight.crosswind_kt.unwrap().abs() < 0.01);

    let threshold = b.end("15").unwrap().end.threshold;
    let lined = |hdg_true: f64| {
        let ac = AircraftState {
            hdg_mag: b.to_mag(hdg_true),
            ..state(&b, 0.0, threshold, 0.0, hdg_true)
        };
        // Just inside the threshold, whatever the rounding.
        let u = b.end("15").unwrap().end.heading_true.to_radians();
        let p = Xy {
            x: threshold.x + 10.0 * u.sin(),
            y: threshold.y + 10.0 * u.cos(),
        };
        let pos = b.frame.to_latlon(p);
        b.locate(&AircraftState { pos, ..ac }).at_threshold
    };
    assert_eq!(lined(176.0).as_deref(), Some("15"));
    assert_eq!(lined(134.0), None);
}
