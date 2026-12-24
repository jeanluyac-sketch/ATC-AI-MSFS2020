//! Airport model, calibration and graph over the fictitious airports.

use atc_airport::{Airport, CalibrationStatus, GraphLevel, HeadingRef, synthetic};

#[test]
fn calibration_finds_each_convention() {
    let a = Airport::build(&synthetic::alpha(), None);
    let b = Airport::build(&synthetic::bravo(), None);
    assert_eq!(a.calibration.hypothesis, Some(1));
    assert_eq!(b.calibration.hypothesis, Some(6));
    for ap in [&a, &b] {
        assert_eq!(ap.calibration.status, CalibrationStatus::Approved);
        assert!(ap.calibration.residual_m.unwrap() < 0.01);
        assert_eq!(ap.graph.level, GraphLevel::Ok);
        assert_eq!(ap.report.components, 1);
        assert_eq!(ap.report.dropped_paths, 0);
        assert_eq!(
            ap.report.holds_without_runway + ap.report.ambiguous_holds,
            0
        );
        assert!(ap.report.runways_without_hold.is_empty());
        assert!(ap.report.orphan_stands.is_empty());
        assert!(ap.report.incomplete_sections.is_empty());
    }
    assert_eq!(a.graph.holds.len(), 8);
    assert_eq!(a.stands.len(), 8);
    assert_eq!(a.report.duplicate_stands, ["7"]);
    assert_eq!(a.map().stands.len(), 8);
}

/// A runway through the reference point and along an axis looks the same in several conventions.
#[test]
fn symmetric_runway_is_ambiguous_until_a_stand_settles_it() {
    let mut raw = synthetic::alpha();
    raw.runways.truncate(1);
    raw.starts.clear();
    raw.runways[0].pos = raw.pos;
    raw.paths.retain(|p| p.kind != 2 || p.runway_number == 9);
    for p in &mut raw.points {
        p.bias_z -= 600.0;
    }
    for p in &mut raw.parkings {
        p.bias_z -= 600.0;
    }
    let a = Airport::build(&raw, None);
    assert_eq!(a.calibration.status, CalibrationStatus::Ambiguous);
    assert_eq!(a.graph.level, GraphLevel::Uncertain);
    assert!(a.stands.is_empty() && a.graph.nodes.is_empty());

    let k = &raw.parkings[0];
    let stand = a.frame.to_latlon(atc_contracts::geo::Xy {
        x: k.bias_x,
        y: k.bias_z,
    });
    let a = Airport::build(&raw, Some(stand));
    assert_eq!(a.calibration.hypothesis, Some(1));
}

#[test]
fn wrong_runway_position_fails_calibration() {
    let mut raw = synthetic::bravo();
    raw.runways[0].pos.lat += 0.01;
    let a = Airport::build(&raw, None);
    assert_eq!(a.calibration.status, CalibrationStatus::Failed);
    assert_eq!(a.graph.level, GraphLevel::Uncertain);
}

#[test]
fn heading_of_the_secondary_end_is_corrected_by_the_start_row() {
    let mut raw = synthetic::alpha();
    raw.runways[0].heading = 270.0;
    let a = Airport::build(&raw, None);
    let end = a.end("09").unwrap();
    assert!((end.end.heading_true - 90.0).abs() < 1e-9);
    assert!(end.end.threshold.x < -1400.0 && end.opposite.threshold.x > 1400.0);
}

#[test]
fn no_taxi_data_is_no_graph() {
    let a = Airport::build(&synthetic::uncontrolled(), None);
    assert_eq!(a.graph.level, GraphLevel::NoGraph);
    assert_eq!(a.runways[0].id, "18/36");
    assert!(a.contains(a.pos));
    let c = Airport::build(&synthetic::center_station_airport(), None);
    assert_eq!(c.stations.len(), 1);
}

#[test]
fn magnetic_runway_heading_is_recognised_and_corrected() {
    let heading = |raw: &atc_contracts::raw::RawAirport| {
        let a = Airport::build(raw, None);
        let end = a.end("15").unwrap().end.heading_true;
        (a.calibration.status, a.calibration.heading_ref, end.round())
    };
    let mut raw = synthetic::bravo();
    let approved = CalibrationStatus::Approved;
    assert_eq!(heading(&raw), (approved, HeadingRef::True, 158.0));
    raw.runways[0].heading = 150.0;
    assert_eq!(heading(&raw), (approved, HeadingRef::Magnetic, 158.0));
    let a = Airport::build(&raw, None);
    assert_eq!(a.calibration.hypothesis, Some(6));
    assert!(a.on_runway(a.graph.nodes[1].pos, 0.0).is_some());
    // The correction only goes one way.
    raw.runways[0].heading = 166.0;
    let failed = CalibrationStatus::Failed;
    assert_eq!(heading(&raw), (failed, HeadingRef::Unverified, 166.0));
}

#[test]
fn true_wins_when_both_readings_fit() {
    let mut raw = synthetic::bravo();
    raw.magvar = 0.1;
    raw.runways[0].heading = 157.9;
    let a = Airport::build(&raw, None);
    assert_eq!(a.calibration.heading_ref, HeadingRef::True);
    assert_eq!(a.runways[0].heading_true, 157.9);
}
