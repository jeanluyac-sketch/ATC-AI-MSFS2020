//! Loaded airports, zones and frequency resolution.

use atc_airport::*;
use atc_contracts::atc::{Phase, Role, Zone};
use atc_contracts::geo::{LatLon, distance_nm, offset};
use atc_contracts::sim::{Hz, RadioState};

fn airports() -> Airports {
    let mut all = Airports::default();
    for raw in [
        synthetic::alpha(),
        synthetic::bravo(),
        synthetic::uncontrolled(),
    ] {
        let a = Airport::build(&raw, None);
        all.insert(a, synthetic::alpha().pos);
    }
    all
}

fn radio(active: Hz, ident: Option<&str>, kind: Option<&str>) -> RadioState {
    RadioState {
        index: 1,
        available: true,
        status_ok: true,
        active,
        standby: active,
        receiving: true,
        spacing_833: false,
        sim_ident: ident.map(str::to_string),
        sim_type: kind.map(str::to_string),
        volume: None,
    }
}

fn ctx(pos: LatLon, alt_msl_ft: f64, phase: Phase) -> ResolveCtx<'static> {
    ResolveCtx {
        pos,
        alt_msl_ft,
        on_ground: alt_msl_ft < 1300.0,
        phase,
        expected: None,
        choice: None,
    }
}

fn id(r: &Resolution) -> Option<&str> {
    match r {
        Resolution::Resolved { station, .. } => Some(&station.id),
        _ => None,
    }
}

#[test]
fn single_station_confirmed_by_the_simulator() {
    let all = airports();
    let here = ctx(synthetic::alpha().pos, 300.0, Phase::Parked);
    let r = all.resolve(&radio(121_900_000, Some("ZZAA"), Some("GND")), &here);
    assert_eq!(id(&r), Some("ZZAA:GROUND:121900000"));
    // Without the simulator's word the evidence is short of the document's threshold.
    let r = all.resolve(&radio(121_900_000, None, None), &here);
    assert!(matches!(&r, Resolution::Ambiguous(c) if c.len() == 1));
    let picked = ResolveCtx {
        choice: Some("ZZAA:GROUND:121900000"),
        ..here
    };
    let r = all.resolve(&radio(121_900_000, None, None), &picked);
    assert!(matches!(
        r,
        Resolution::Resolved {
            confidence: Confidence::User,
            ..
        }
    ));
}

#[test]
fn shared_frequency() {
    let mut raw = synthetic::bravo();
    for f in raw.freqs.iter_mut().filter(|f| f.kind == 6) {
        f.hz = 118_700_000;
    }
    raw.pos = offset(synthetic::alpha().pos, 60.0, 20.0);
    let mut all = airports();
    all.insert(Airport::build(&raw, None), raw.pos);
    let mid = offset(synthetic::alpha().pos, 60.0, 10.0);
    let here = ctx(mid, 5000.0, Phase::Final);
    let r = all.resolve(&radio(118_700_000, None, Some("TWR")), &here);
    assert!(matches!(&r, Resolution::Ambiguous(c) if c.len() == 2));
    let r = all.resolve(&radio(118_700_000, Some("ZZBB"), Some("TWR")), &here);
    assert_eq!(id(&r), Some("ZZBB:TOWER:118700000"));
}

#[test]
fn nobody_answers() {
    let all = airports();
    let far = ctx(
        offset(synthetic::alpha().pos, 240.0, 50.0),
        9000.0,
        Phase::Enroute,
    );
    let tower = radio(118_700_000, Some("ZZAA"), Some("TWR"));
    let unknown = |r, why| assert_eq!(r, Resolution::Unknown(why));
    unknown(all.resolve(&tower, &far), UnknownReason::NoStationInRange);
    unknown(
        all.resolve(&radio(117_000_000, None, None), &far),
        UnknownReason::FrequencyInvalid,
    );
    let deaf = RadioState {
        receiving: false,
        ..tower.clone()
    };
    unknown(all.resolve(&deaf, &far), UnknownReason::RadioNotReceiving);
    unknown(
        Airports::default().resolve(&tower, &far),
        UnknownReason::NoData,
    );
}

#[test]
fn center_answers_in_its_sector_en_route_or_when_expected() {
    let all = airports();
    let start = synthetic::alpha().pos;
    let center = radio(132_450_000, None, None);
    let name = "ZZAA:CENTER:132450000";
    let cruise = ctx(offset(start, 60.0, 48.0), 9000.0, Phase::Enroute);
    assert_eq!(id(&all.resolve(&center, &cruise)), Some(name));
    // Inside the terminal zone only if the engine expects it.
    let climbing = ctx(offset(start, 60.0, 30.0), 9000.0, Phase::Enroute);
    assert_eq!(id(&all.resolve(&center, &climbing)), None);
    let expected = ResolveCtx {
        expected: Some(name),
        ..climbing
    };
    assert_eq!(id(&all.resolve(&center, &expected)), Some(name));
    // The other sector stays silent; past the middle the current one lasts 10 NM more.
    let other = radio(134_125_000, None, None);
    assert_eq!(id(&all.resolve(&other, &cruise)), None);
    let past = offset(start, 60.0, 58.0);
    let sector = |current| all.center(past, 9000.0, current).unwrap().airport.clone();
    assert_eq!(sector(Some(name)), "ZZAA");
    assert_eq!(sector(None), "ZZBB");
}

#[test]
fn zones_of_the_demonstration_flight() {
    let all = airports();
    let start = synthetic::alpha().pos;
    let zone = |nm, alt, ground| {
        let z = all.zone(offset(start, 60.0, nm), alt, ground);
        (z.zone, z.airport.unwrap_or_default())
    };
    assert_eq!(zone(0.0, 300.0, false).0, Zone::Aerodrome);
    assert_eq!(zone(20.0, 6000.0, false), (Zone::Terminal, "ZZAA".into()));
    assert_eq!(zone(55.0, 9000.0, false), (Zone::Enroute, String::new()));
    assert_eq!(zone(80.0, 9000.0, false), (Zone::Terminal, "ZZBB".into()));
    assert_eq!(zone(80.0, 11_000.0, false).0, Zone::Enroute);
    let a = all.get("ZZAA").unwrap();
    let parked = a.frame.to_latlon(a.stands[0].pos);
    assert_eq!(all.zone(parked, 300.0, true).zone, Zone::Surface);
    assert_eq!(all.containing(parked).unwrap().icao, "ZZAA");
}

#[test]
fn at_most_four_airports_and_the_farthest_unpinned_leaves() {
    let mut all = airports();
    all.pin(vec!["ZZBB".into()]);
    let here = synthetic::alpha().pos;
    all.insert(
        Airport::build(&synthetic::center_station_airport(), None),
        here,
    );
    let mut raw = synthetic::uncontrolled();
    raw.icao = "ZZEE".into();
    all.insert(Airport::build(&raw, None), here);
    assert_eq!(all.loaded().len(), 4);
    assert!(all.get("ZZBB").is_some() && all.get("ZZEE").is_some());
    assert!(all.get("ZZDD").is_none());
}

/// Channels of the fixtures: valid grid, never shared, and the legs the plan promises.
#[test]
fn fixtures_are_consistent() {
    let mut all = airports();
    all.insert(
        Airport::build(&synthetic::center_station_airport(), None),
        synthetic::alpha().pos,
    );
    let mut seen = std::collections::BTreeSet::new();
    for s in all.loaded().iter().flat_map(|a| &a.stations) {
        assert!((118_000_000..=136_975_000).contains(&s.freq) && s.freq % 25_000 == 0);
        assert!(seen.insert(s.freq));
    }
    assert!(all.by_role("ZZBB", Role::Clearance).is_none());
    assert!(all.by_role("ZZBB", Role::Departure).is_none());
    let (a, b) = (synthetic::alpha().pos, synthetic::bravo().pos);
    assert!((distance_nm(a, b) - 110.0).abs() < 0.1);
}
