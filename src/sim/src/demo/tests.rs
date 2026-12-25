use atc_airport::{
    Airport, Airports, TaxiEvent, TaxiMonitor, TaxiOrigin, TaxiRequest, TaxiRoute, TaxiTarget,
};
use atc_contracts::geo::{LatLon, Xy, bearing_true, diff180, distance_nm, offset};
use atc_contracts::guard::{
    ApprovedCommand, CommandRequest, Decision, GroundedValues, Guard, RequestedBy, SimCommand,
};
use atc_contracts::sim::{AircraftState, Radios, SimEvent, SimLink, TrafficTarget};

use super::{DemoOrder as Order, DemoSim, Fault};

/// Drives the simulator by orders alone, checking every sample on the way.
struct Flight {
    sim: DemoSim,
    now: f64,
    airports: Airports,
    monitor: TaxiMonitor,
    ac: AircraftState,
    radios: Radios,
    traffic: Vec<TrafficTarget>,
    events: Vec<TaxiEvent>,
    /// Expected discontinuity: skip the comparison with the previous sample once.
    jumped: bool,
}

impl Flight {
    fn new(seed: u64) -> Self {
        let mut sim = DemoSim::new(seed);
        sim.request_airport("ZZAA");
        sim.request_airport("ZZBB");
        let mut out = vec![];
        sim.poll(100.0, &mut out);
        let ac = out.iter().find_map(|e| match e {
            SimEvent::Aircraft(a) => Some((**a).clone()),
            _ => None,
        });
        let mut f = Self {
            sim,
            now: 100.0,
            airports: Airports::default(),
            monitor: TaxiMonitor::default(),
            ac: ac.unwrap(),
            radios: Radios::default(),
            traffic: vec![],
            events: vec![],
            jumped: true,
        };
        for e in out {
            f.take(e);
        }
        f
    }

    fn take(&mut self, e: SimEvent) {
        match e {
            SimEvent::Aircraft(ac) => {
                check_sample(&ac);
                if !std::mem::take(&mut self.jumped) {
                    check_step(&self.ac, &ac);
                }
                if let Some(a) = self.airports.containing(ac.pos) {
                    self.events.extend(self.monitor.update(a, &ac));
                }
                self.ac = *ac;
            }
            SimEvent::Radios(r) => self.radios = r,
            SimEvent::Traffic(t) => self.traffic = t,
            SimEvent::Airport(raw) => {
                let parked = self.ac.pos;
                self.airports.insert(Airport::build(&raw, None), parked);
            }
            _ => {}
        }
    }

    fn tick(&mut self) {
        self.now += 0.5;
        let mut out = vec![];
        self.sim.poll(self.now, &mut out);
        for e in out {
            self.take(e);
        }
    }

    fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds * 2.0) as u32 {
            self.tick();
        }
    }

    #[track_caller]
    fn until(&mut self, what: &str, limit_s: f64, done: impl Fn(&Self) -> bool) {
        let end = self.now + limit_s;
        while !done(self) {
            assert!(self.now < end, "{what}: {:?}\n{:?}", self.ac, self.events);
            self.tick();
        }
    }

    fn airport(&self, icao: &str) -> &Airport {
        self.airports.get(icao).unwrap()
    }

    /// Of these two ends, the one into the wind.
    fn end_facing_wind(&self, icao: &str, ends: [&'static str; 2]) -> &'static str {
        let wind = self.ac.env.wind_dir_true.unwrap();
        let a = self.airport(icao);
        ends.into_iter()
            .find(|e| diff180(a.end(e).unwrap().end.heading_true, wind).abs() < 90.0)
            .unwrap()
    }

    fn route(&self, icao: &str, to: TaxiTarget) -> TaxiRoute {
        let a = self.airport(icao);
        a.plan_taxi(&TaxiRequest {
            from: TaxiOrigin::Position(a.frame.to_local(self.ac.pos)),
            to,
            allow_crossings: vec![],
            weight_lb: None,
        })
        .unwrap()
    }

    fn taxi(&mut self, icao: &str, to: TaxiTarget) -> TaxiRoute {
        let route = self.route(icao, to);
        let points = to_latlon(self.airport(icao), &route.points);
        self.events.clear();
        self.monitor.activate(route.clone());
        self.sim.obey(Order::Taxi(points));
        route
    }

    fn pushback(&mut self) {
        let a = self.airport("ZZAA");
        let plan = a.pushback("1").unwrap();
        let points = to_latlon(a, &plan.points);
        self.sim.obey(Order::Pushback {
            facing_true: plan.facing_true,
            points,
        });
        self.run(2.0);
        assert_eq!(self.ac.engines_running, Some(true));
        assert!(diff180(self.ac.track_true, self.ac.hdg_true).abs() > 179.0);
        self.until("pushback", 120.0, |f| f.ac.parking_brake == Some(true));
        assert!(diff180(plan.facing_true, self.ac.hdg_true).abs() < 1.0);
    }

    /// From the stand to the holding point of the runway into the wind.
    fn taxi_out(&mut self) -> &'static str {
        self.pushback();
        let runway = self.end_facing_wind("ZZAA", ["09", "27"]);
        let route = self.taxi("ZZAA", TaxiTarget::Runway(runway.into()));
        self.until("holding point", 900.0, |f| {
            f.saw(&|e| matches!(e, TaxiEvent::HoldShortReached { .. }))
        });
        self.run(30.0);
        let hold = route.hold_short.unwrap().pos;
        let p = self.airport("ZZAA").frame.to_local(self.ac.pos);
        let left = (hold.x - p.x).hypot(hold.y - p.y);
        assert!((3.0..10.0).contains(&left), "{left} m from the line");
        assert!(
            !self
                .events
                .iter()
                .any(|e| matches!(e, TaxiEvent::HoldShortCrossed { .. } | TaxiEvent::OffRoute))
        );
        runway
    }

    fn take_off(&mut self) {
        let runway = self.taxi_out();
        self.monitor.clear_runway(runway);
        self.sim.obey(takeoff("ZZAA", runway));
        self.until("lift-off", 180.0, |f| !f.ac.on_ground);
    }

    /// In flight on a 12 NM final to the runway into the wind, cleared for the approach only.
    fn on_final(seed: u64) -> (Self, &'static str) {
        let mut f = Self::new(seed);
        let b = f.airport("ZZBB").pos;
        f.jumped = true;
        f.sim.inject(Fault::Teleport(offset(b, 240.0, 9.0), 4000.0));
        f.run(1.0);
        let runway = f.end_facing_wind("ZZBB", ["15", "33"]);
        f.sim.obey(approach("ZZBB", runway));
        f.until("glide path", 900.0, |f| f.ac.alt_agl_ft < 1000.0);
        (f, runway)
    }

    fn saw(&self, what: &dyn Fn(&TaxiEvent) -> bool) -> bool {
        self.events.iter().any(what)
    }
}

fn to_latlon(a: &Airport, points: &[Xy]) -> Vec<LatLon> {
    points.iter().map(|&p| a.frame.to_latlon(p)).collect()
}

fn takeoff(icao: &str, runway: &str) -> Order {
    Order::Takeoff {
        icao: icao.into(),
        runway: runway.into(),
    }
}

fn approach(icao: &str, runway: &str) -> Order {
    Order::Approach {
        icao: icao.into(),
        runway: runway.into(),
    }
}

fn check_sample(a: &AircraftState) {
    let numbers = [
        a.t,
        a.pos.lat,
        a.pos.lon,
        a.alt_msl_ft,
        a.alt_ind_ft,
        a.alt_agl_ft,
        a.gs_kt,
        a.ias_kt,
        a.vs_fpm,
        a.hdg_true,
        a.hdg_mag,
        a.track_true,
        a.env.wind_kt.unwrap(),
        a.env.wind_dir_true.unwrap(),
        a.env.qnh_hpa.unwrap(),
        a.env.temp_c.unwrap(),
    ];
    assert!(numbers.iter().all(|n| n.is_finite()), "{a:?}");
    for d in [a.hdg_true, a.hdg_mag, a.track_true] {
        assert!((0.0..360.0).contains(&d), "{a:?}");
    }
    let wind = a.env.wind_kt.unwrap();
    assert!((a.gs_kt - a.ias_kt).abs() <= wind + 0.5, "{a:?}");
}

fn check_step(a: &AircraftState, b: &AircraftState) {
    let dt = b.t - a.t;
    assert!(dt > 0.0 && dt <= 0.25, "{dt} s between samples");
    let moved = distance_nm(a.pos, b.pos) * 3600.0;
    let fastest = a.gs_kt.max(b.gs_kt);
    assert!(moved <= (fastest + 1.0) * dt * 1.01, "{a:?}\n{b:?}");
    assert!((b.gs_kt - a.gs_kt).abs() <= 6.0 * dt + 0.6, "{a:?}\n{b:?}");
    assert!((b.alt_msl_ft - a.alt_msl_ft).abs() <= 1900.0 / 60.0 * dt + 0.1);
    let turn = diff180(a.hdg_true, b.hdg_true).abs();
    let rate = if b.on_ground { 20.0 } else { 3.0 };
    assert!(turn <= rate * dt + 0.01, "{a:?}\n{b:?}");
}

/// Returns the simulated duration.
fn whole_flight(seed: u64) -> f64 {
    let mut f = Flight::new(seed);
    assert_eq!(f.ac.engines_running, Some(false));
    f.take_off();
    assert!(f.saw(&|e| matches!(e, TaxiEvent::HoldShortCrossed { cleared: true, .. })));
    assert!(f.saw(&|e| matches!(e, TaxiEvent::RunwayEntered { .. })));
    assert!(f.ac.ias_kt >= 89.0);

    let (a, b) = (f.airport("ZZAA").pos, f.airport("ZZBB").pos);
    let track = bearing_true(a, b);
    f.sim.obey(Order::Climb(9000.0));
    f.sim.obey(Order::Direct(offset(a, track, 85.0)));
    f.until("cruise", 600.0, |f| (f.ac.alt_msl_ft - 9000.0).abs() < 20.0);
    f.until("descent", 2400.0, |f| distance_nm(f.ac.pos, b) < 32.0);
    assert!((f.ac.ias_kt - 220.0).abs() < 1.0);
    f.sim.obey(Order::Descend(3200.0));
    f.until("terminal", 900.0, |f| distance_nm(f.ac.pos, b) < 18.0);
    let runway = f.end_facing_wind("ZZBB", ["15", "33"]);
    f.sim.obey(approach("ZZBB", runway));
    f.until("final", 1200.0, |f| f.ac.alt_agl_ft < 800.0);
    f.monitor.clear_runway(runway);
    f.events.clear();
    f.sim.obey(Order::Land);
    f.until("3 degree path", 300.0, |f| f.ac.alt_agl_ft < 100.0);
    let slope = (f.ac.vs_fpm / 101.269 / f.ac.gs_kt).atan().to_degrees();
    assert!((slope + 3.0).abs() < 0.3, "{slope}");
    f.until("touchdown", 120.0, |f| f.ac.on_ground);
    assert!((f.ac.ias_kt - 110.0).abs() < 5.0);
    f.until("runway vacated", 120.0, |f| {
        f.ac.gs_kt == 0.0 && f.saw(&|e| matches!(e, TaxiEvent::RunwayExited { .. }))
    });
    assert!(f.saw(&|e| matches!(e, TaxiEvent::RunwayEntered { .. })));
    f.run(30.0);
    assert!(!f.saw(&|e| matches!(e, TaxiEvent::Incursion { .. })));

    let here = f.airport("ZZBB").frame.to_local(f.ac.pos);
    let stand = f.airport("ZZBB").suggest_stand(here, &[]).unwrap();
    let stand = stand.name.clone();
    f.taxi("ZZBB", TaxiTarget::Stand(stand.clone()));
    f.until("stand", 900.0, |f| {
        f.saw(&|e| *e == TaxiEvent::DestinationReached)
    });
    assert!(!f.saw(&|e| matches!(e, TaxiEvent::OffRoute | TaxiEvent::RunwayEntered { .. })));
    f.run(10.0);
    f.sim.obey(Order::Shutdown);
    f.run(2.0);
    assert_eq!(f.ac.engines_running, Some(false));
    let zz = f.airport("ZZBB");
    assert_eq!(
        zz.stand_at(zz.frame.to_local(f.ac.pos)).unwrap().name,
        stand
    );
    f.now - 100.0
}

#[test]
fn whole_flight_by_orders_in_every_runway_direction() {
    for seed in 0..4 {
        let s = whole_flight(seed);
        println!("seed {seed}: {:.0} min simulated", s / 60.0);
    }
}

#[test]
fn starts_with_the_agreed_sequence_and_answers_airport_requests() {
    let mut sim = DemoSim::new(1);
    let mut out = vec![];
    sim.poll(5.0, &mut out);
    assert!(matches!(
        out.as_slice(),
        [
            SimEvent::Connected { .. },
            SimEvent::AirportList(_),
            SimEvent::Plan(_),
            SimEvent::Radios(_),
            SimEvent::Aircraft(_),
        ]
    ));
    let SimEvent::AirportList(list) = &out[1] else {
        unreachable!()
    };
    assert!(list.iter().all(|a| a.icao.starts_with("ZZ")));
    out.clear();
    sim.request_airport("ZZBB");
    sim.request_airport("XXXX");
    sim.poll(5.0, &mut out);
    assert!(
        matches!(&out[..], [SimEvent::Airport(a), SimEvent::AirportMissing(m)]
        if a.icao == "ZZBB" && m == "XXXX")
    );
}

#[test]
fn same_seed_and_orders_give_the_same_samples_at_any_polling_rate() {
    let fly = |seed, poll_s: f64| {
        let mut sim = DemoSim::new(seed);
        let mut out = vec![];
        sim.poll(0.0, &mut out);
        let fix = offset(atc_airport::synthetic::alpha().pos, 90.0, 30.0);
        sim.inject(Fault::Teleport(fix, 5000.0));
        for (from, order) in [
            (0, Order::Heading(200.0)),
            (60, Order::Climb(7000.0)),
            (120, approach("ZZAA", "27")),
        ] {
            sim.obey(order);
            let polls = (60.0 / poll_s) as u32;
            for i in 1..=polls {
                sim.poll(f64::from(from) + f64::from(i) * poll_s, &mut out);
            }
        }
        out
    };
    let a = fly(7, 0.5);
    assert_eq!(a, fly(7, 0.5));
    let samples = |events: Vec<SimEvent>| -> Vec<SimEvent> {
        let keep = |e: &SimEvent| matches!(e, SimEvent::Aircraft(_));
        events.into_iter().filter(keep).collect()
    };
    // One poll of 60 s gives every sample in between.
    assert_eq!(samples(a.clone()), samples(fly(7, 60.0)));
    assert_ne!(samples(a), samples(fly(8, 0.5)));
}

fn approved(cmd: SimCommand, radios: &Radios) -> ApprovedCommand {
    let grounded = GroundedValues {
        coms: radios
            .com
            .iter()
            .map(|r| {
                let com = atc_contracts::guard::ComRadio {
                    standby: r.standby,
                    spacing_833: r.spacing_833,
                };
                (r.index, com)
            })
            .collect(),
        transponder: true,
        ..GroundedValues::default()
    };
    let req = CommandRequest {
        by: RequestedBy::User,
        cmd,
    };
    match Guard::new(0).request(req, &grounded, 0.0, &mut |_| true) {
        Decision::Approved(a) => a,
        d => panic!("{d:?}"),
    }
}

#[test]
fn radios_obey_the_guard_and_identify_stations_like_the_simulator() {
    let mut f = Flight::new(1);
    let ident = |r: &Radios| {
        let c = &r.com[0];
        (c.sim_ident.clone(), c.sim_type.clone())
    };
    let station = |kind: &str| (Some("ZZAA".to_string()), Some(kind.to_string()));
    assert_eq!(ident(&f.radios), station("ATIS"));
    let send = |f: &mut Flight, cmd| {
        f.sim.execute(&approved(cmd, &f.radios)).unwrap();
        f.tick();
    };
    send(&mut f, SimCommand::Swap { com: 1 });
    assert_eq!(ident(&f.radios), station("CLR"));
    assert_eq!(f.radios.com[0].standby, 127_850_000);
    for (hz, kind) in [
        (121_900_000, "GND"),
        (118_700_000, "TWR"),
        (119_100_000, "DEP"),
        (120_250_000, "APPR"),
    ] {
        send(&mut f, SimCommand::SetActive { com: 1, hz });
        assert_eq!(ident(&f.radios), station(kind));
    }
    // A Center, then nobody.
    for hz in [132_450_000, 123_000_000] {
        send(&mut f, SimCommand::SetActive { com: 1, hz });
        assert_eq!(ident(&f.radios), (None, None));
    }
    let hz = 118_700_000;
    send(&mut f, SimCommand::SetStandby { com: 2, hz });
    send(&mut f, SimCommand::SelectTransmitter { com: 2 });
    send(&mut f, SimCommand::SetSquawk { code: 4271 });
    send(&mut f, SimCommand::Ident);
    assert_eq!(f.radios.com[1].standby, hz);
    assert_eq!(f.radios.transmitter, Some(2));
    assert_eq!(f.radios.squawk, Some(4271));

    let cmd = approved(SimCommand::Swap { com: 1 }, &f.radios);
    f.sim.inject(Fault::RadioFailure);
    f.tick();
    assert!(f.radios.com.iter().all(|r| !r.status_ok && !r.receiving));
    assert!(f.sim.execute(&cmd).is_err());
    f.sim.inject(Fault::Squawk(7600));
    f.tick();
    assert_eq!(f.radios.squawk, Some(7600));
}

#[test]
fn disconnect_silences_and_reconnect_greets_again() {
    let mut sim = DemoSim::new(1);
    let mut out = vec![];
    sim.poll(0.0, &mut out);
    out.clear();
    sim.inject(Fault::Disconnect);
    sim.request_airport("ZZAA");
    sim.poll(1.0, &mut out);
    sim.poll(20.0, &mut out);
    assert!(matches!(&out[..], [SimEvent::Disconnected { .. }]));
    out.clear();
    sim.inject(Fault::Reconnect);
    sim.poll(20.0, &mut out);
    assert!(matches!(out[0], SimEvent::Connected { .. }));
    assert!(matches!(&out[4], SimEvent::Aircraft(a) if a.t == 20.0));
}

#[test]
fn approach_without_landing_clearance_goes_around_at_200_ft() {
    let (mut f, runway) = Flight::on_final(2);
    f.until("go-around", 300.0, |f| f.ac.vs_fpm > 500.0);
    assert!((120.0..260.0).contains(&f.ac.alt_agl_ft), "{:?}", f.ac);
    f.until("level", 300.0, |f| (f.ac.alt_msl_ft - 4200.0).abs() < 10.0);
    // And lands from the second approach.
    f.sim.obey(approach("ZZBB", runway));
    f.sim.obey(Order::Land);
    f.until("landing", 1500.0, |f| f.ac.on_ground);
}

#[test]
fn a_go_around_climbs_from_anywhere_on_the_approach() {
    // From before the glide path to a few feet above the runway.
    for agl in [
        2900.0, 2000.0, 1400.0, 700.0, 300.0, 190.0, 100.0, 40.0, 10.0, 3.0,
    ] {
        let (mut f, _) = Flight::on_final(0);
        f.sim.obey(Order::Land);
        f.until("height", 600.0, |f| f.ac.alt_agl_ft <= agl);
        assert!(!f.ac.on_ground, "{agl} ft");
        let from = f.ac.alt_msl_ft;
        f.sim.obey(Order::GoAround { alt_ft: 6000.0 });
        f.run(15.0);
        assert!(
            !f.ac.on_ground && f.ac.vs_fpm > 1000.0,
            "{agl} ft: {:?}",
            f.ac
        );
        f.run(45.0);
        assert!(f.ac.alt_msl_ft > from + 1000.0, "{agl} ft: {:?}", f.ac);
        f.run(180.0);
        assert!(
            (f.ac.alt_msl_ft - 6000.0).abs() < 10.0,
            "{agl} ft: {:?}",
            f.ac
        );
    }
}

#[test]
fn ordered_go_around_climbs_to_the_given_altitude() {
    let (mut f, _) = Flight::on_final(0);
    f.sim.obey(Order::Land);
    f.sim.obey(Order::GoAround { alt_ft: 5000.0 });
    f.run(240.0);
    assert!((f.ac.alt_msl_ft - 5000.0).abs() < 10.0, "{:?}", f.ac);
}

#[test]
fn headings_are_magnetic_and_altitude_busts_last_until_the_next_order() {
    let mut f = Flight::new(3);
    let b = f.airport("ZZBB").pos;
    f.jumped = true;
    f.sim
        .inject(Fault::Teleport(offset(b, 240.0, 10.0), 6000.0));
    f.sim.obey(Order::Heading(320.0));
    f.run(90.0);
    assert!(diff180(320.0, f.ac.hdg_mag).abs() < 0.1);
    let hdg_true = f.airport("ZZBB").to_true(320.0);
    assert!(diff180(hdg_true, f.ac.hdg_true).abs() < 0.1);
    f.sim.inject(Fault::AltitudeBust(400.0));
    f.run(60.0);
    assert!((f.ac.alt_msl_ft - 6400.0).abs() < 5.0);
    f.sim.obey(Order::Climb(6000.0));
    f.run(60.0);
    assert!((f.ac.alt_msl_ft - 6000.0).abs() < 5.0);
    assert_eq!(f.ac.alt_ind_ft, f.ac.alt_msl_ft);
}

#[test]
fn traffic_stays_off_the_runways_until_one_is_blocked() {
    let mut f = Flight::new(4);
    let runway_under = |f: &Flight, id: u32| {
        let a = f.airport("ZZAA");
        let t = f.traffic.iter().find(|t| t.id == id)?;
        let r = a.on_runway(a.frame.to_local(t.pos), 0.0)?;
        Some(r.id.clone())
    };
    let mut fastest: f64 = 0.0;
    for _ in 0..300 {
        f.tick();
        assert_eq!(runway_under(&f, 1), None);
        fastest = fastest.max(f.traffic.first().map_or(0.0, |t| t.gs_kt));
    }
    assert!((5.0..=10.0).contains(&fastest));
    let blocked = ("ZZAA".to_string(), "27".to_string());
    f.sim.inject(Fault::RunwayBlocked(Some(blocked)));
    f.run(2.0);
    assert_eq!(runway_under(&f, 2).as_deref(), Some("09/27"));
    f.sim.inject(Fault::RunwayBlocked(None));
    f.run(2.0);
    assert_eq!(f.traffic.len(), 1);
}

#[test]
fn hold_stops_the_taxi_and_the_takeoff_roll() {
    let mut f = Flight::new(1);
    f.pushback();
    f.taxi("ZZAA", TaxiTarget::Runway("09".into()));
    f.run(30.0);
    assert!(f.ac.gs_kt > 5.0);
    f.sim.obey(Order::Hold);
    f.run(15.0);
    let held = f.ac.pos;
    f.run(10.0);
    assert_eq!((f.ac.gs_kt, f.ac.pos), (0.0, held));
    f.sim.obey(Order::Continue);
    f.until("holding point", 900.0, |f| {
        f.saw(&|e| matches!(e, TaxiEvent::HoldShortReached { .. }))
    });
    f.monitor.clear_runway("09");
    f.sim.obey(Order::LineUp {
        icao: "ZZAA".into(),
        runway: "09".into(),
    });
    f.run(90.0);
    assert_eq!(f.ac.gs_kt, 0.0);
    assert!(diff180(90.0, f.ac.hdg_true).abs() < 1.0);
    f.sim.obey(takeoff("ZZAA", "09"));
    f.until("roll", 60.0, |f| f.ac.gs_kt > 50.0);
    f.sim.obey(Order::Hold);
    f.run(40.0);
    assert!(f.ac.on_ground && f.ac.gs_kt == 0.0);
    f.sim.obey(takeoff("ZZAA", "09"));
    f.until("lift-off", 120.0, |f| !f.ac.on_ground);
}

#[test]
fn senseless_orders_are_ignored() {
    let mut f = Flight::new(1);
    let start = f.ac.pos;
    let nan = LatLon {
        lat: f64::NAN,
        lon: 0.0,
    };
    for order in [
        Order::Taxi(vec![]),
        Order::Taxi(vec![nan, nan]),
        takeoff("ZZAA", "27"),
        takeoff("ZZAA", "99"),
        takeoff("XXXX", "27"),
        approach("ZZBB", "15"),
        Order::GoAround { alt_ft: 3000.0 },
        Order::Direct(nan),
        Order::Climb(f64::NAN),
        Order::Land,
    ] {
        f.sim.obey(order);
        f.run(1.0);
    }
    f.sim.inject(Fault::Teleport(nan, 0.0));
    f.run(1.0);
    assert_eq!((f.ac.pos, f.ac.engines_running), (start, Some(false)));
}

#[test]
fn lands_on_every_runway_of_the_origin_and_vacates() {
    for runway in ["09", "27", "04", "22"] {
        let mut f = Flight::new(1);
        let a = f.airport("ZZAA").pos;
        f.jumped = true;
        f.sim.inject(Fault::Teleport(offset(a, 60.0, 15.0), 3300.0));
        f.run(1.0);
        f.sim.obey(approach("ZZAA", runway));
        f.sim.obey(Order::Land);
        f.monitor.clear_runway(runway);
        f.until("touchdown", 1500.0, |f| f.ac.on_ground);
        let zz = f.airport("ZZAA");
        let on = zz.on_runway(zz.frame.to_local(f.ac.pos), 0.0);
        assert!(on.unwrap().is(runway));
        f.until("runway vacated", 120.0, |f| {
            f.ac.gs_kt == 0.0 && f.saw(&|e| matches!(e, TaxiEvent::RunwayExited { .. }))
        });
        let zz = f.airport("ZZAA");
        let p = zz.frame.to_local(f.ac.pos);
        assert!(zz.on_runway(p, 5.0).is_none(), "{runway}: {p:?}");
        assert!(!f.saw(&|e| matches!(e, TaxiEvent::Incursion { .. })));
    }
}

#[test]
fn taxi_stops_before_a_runway_and_crosses_it_when_told() {
    let mut f = Flight::new(1);
    let a = f.airport("ZZAA");
    let stand = a.stands.iter().find(|s| s.name == "5").unwrap().pos;
    let route = a
        .plan_taxi(&TaxiRequest {
            from: TaxiOrigin::Position(stand),
            to: TaxiTarget::Runway("09".into()),
            allow_crossings: vec!["04/22".into()],
            weight_lb: None,
        })
        .unwrap();
    assert_eq!(route.crossings.len(), 1);
    let hold = route.crossings[0].hold.as_ref().unwrap().pos;
    let cut = route.points.iter().position(|p| *p == hold).unwrap();
    let points = to_latlon(a, &route.points);
    let start = points[0];
    f.jumped = true;
    f.sim.inject(Fault::Teleport(start, 0.0));
    f.run(1.0);
    f.events.clear();
    f.monitor.activate(route);

    f.sim.obey(Order::Taxi(points[..=cut].to_vec()));
    f.until("crossing hold", 300.0, |f| {
        f.saw(&|e| matches!(e, TaxiEvent::HoldShortReached { runway } if runway == "04/22"))
    });
    f.run(30.0);
    assert!(!f.saw(&|e| matches!(e, TaxiEvent::HoldShortCrossed { .. })));

    f.monitor.clear_runway("04/22");
    f.sim.obey(Order::Taxi(points));
    f.until("runway 09", 900.0, |f| {
        f.saw(&|e| matches!(e, TaxiEvent::HoldShortReached { runway } if runway == "09/27"))
    });
    assert!(f.saw(&|e| matches!(e, TaxiEvent::HoldShortCrossed { cleared: true, .. })));
    assert!(f.saw(&|e| matches!(e, TaxiEvent::RunwayExited { runway } if runway == "04/22")));
    assert!(!f.saw(&|e| matches!(e, TaxiEvent::Incursion { .. } | TaxiEvent::OffRoute)));
}
