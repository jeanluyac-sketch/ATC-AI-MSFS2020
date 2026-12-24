//! Acceptance attacks on the airport engine (docs 06, 07 and 15) over airports built by code.

use std::collections::{BTreeSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Instant;

use atc_airport::*;
use atc_contracts::atc::{Phase, Role};
use atc_contracts::geo::{LatLon, LocalFrame, Xy, diff180, offset};
use atc_contracts::raw::*;
use atc_contracts::sim::{AircraftIdent, AircraftState, Environment, RadioState};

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
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

fn xy(x: f64, y: f64) -> Xy {
    Xy { x, y }
}

fn dist(a: Xy, b: Xy) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn lerp(a: Xy, b: Xy, k: f64) -> Xy {
    xy(a.x + (b.x - a.x) * k, a.y + (b.y - a.y) * k)
}

fn polar(c: Xy, heading: f64, d: f64) -> Xy {
    let (s, co) = heading.to_radians().sin_cos();
    xy(c.x + s * d, c.y + co * d)
}

// ---------------------------------------------------------------- building raw airports

/// (axes swapped, sign of east, sign of north), doc 07 §3.2.2.
const H: [(bool, f64, f64); 8] = [
    (false, 1.0, 1.0),
    (false, 1.0, -1.0),
    (false, -1.0, 1.0),
    (false, -1.0, -1.0),
    (true, 1.0, 1.0),
    (true, 1.0, -1.0),
    (true, -1.0, 1.0),
    (true, -1.0, -1.0),
];

fn to_local(h: u8, x: f64, z: f64) -> Xy {
    let (swap, e, n) = H[h as usize - 1];
    let (a, b) = if swap { (z, x) } else { (x, z) };
    xy(a * e, b * n)
}

fn to_bias(h: u8, p: Xy) -> (f64, f64) {
    let (swap, e, n) = H[h as usize - 1];
    let (a, b) = (p.x * e, p.y * n);
    if swap { (b, a) } else { (a, b) }
}

/// The same airport with its BIAS written under another convention.
fn rewrite(mut raw: RawAirport, from: u8, to: u8) -> RawAirport {
    for p in &mut raw.points {
        (p.bias_x, p.bias_z) = to_bias(to, to_local(from, p.bias_x, p.bias_z));
    }
    for p in &mut raw.parkings {
        (p.bias_x, p.bias_z) = to_bias(to, to_local(from, p.bias_x, p.bias_z));
    }
    raw
}

struct Mini {
    raw: RawAirport,
    h: u8,
}

impl Mini {
    fn new(h: u8) -> Self {
        let mut raw = synthetic::center_station_airport();
        raw.icao = "ZZTT".into();
        raw.pos = LatLon {
            lat: -35.0,
            lon: -15.0,
        };
        raw.freqs.clear();
        raw.names = vec![String::new()];
        raw.expected = Counts::default();
        Self { raw, h }
    }

    fn runway(&mut self, center: Xy, heading: f64, number: i32, length_m: f64, width_m: f64) {
        let frame = LocalFrame::new(self.raw.pos);
        self.raw.runways.push(RawRunway {
            pos: frame.to_latlon(center),
            heading,
            length_m,
            width_m,
            pattern_alt_m: None,
            surface: 0,
            primary_number: number,
            secondary_number: number + 18,
            primary_designator: 0,
            secondary_designator: 0,
            primary_ils: false,
            secondary_ils: false,
        });
    }

    fn point(&mut self, kind: i32, p: Xy) -> u32 {
        let (bias_x, bias_z) = to_bias(self.h, p);
        self.raw.points.push(RawPoint {
            kind,
            orientation: 0,
            bias_x,
            bias_z,
        });
        self.raw.points.len() as u32 - 1
    }

    fn path(&mut self, kind: i32, start: u32, end: u32, name: &str) {
        let names = &mut self.raw.names;
        let name_index = names.iter().position(|n| n == name).unwrap_or_else(|| {
            names.push(name.into());
            names.len() - 1
        }) as u32;
        self.raw.paths.push(RawPath {
            kind,
            start,
            end,
            name_index,
            width_m: 18.0,
            weight_lb: 0,
            runway_number: 0,
            runway_designator: 0,
        });
    }

    fn on_runway(&mut self, start: u32, end: u32, number: i32) {
        self.path(2, start, end, "");
        self.raw.paths.last_mut().unwrap().runway_number = number;
    }

    fn stand(&mut self, number: u32, from: u32, p: Xy) {
        let (bias_x, bias_z) = to_bias(self.h, p);
        self.raw.parkings.push(RawParking {
            kind: 4,
            name: 1,
            suffix: 0,
            number,
            heading: 0.0,
            radius_m: 20.0,
            bias_x,
            bias_z,
        });
        let end = self.raw.parkings.len() as u32 - 1;
        self.path(3, from, end, "");
    }
}

// ---------------------------------------------------------------- aircraft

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

fn request(from: TaxiOrigin, to: TaxiTarget, allow: &[&str]) -> TaxiRequest {
    TaxiRequest {
        from,
        to,
        allow_crossings: allow.iter().map(|s| s.to_string()).collect(),
        weight_lb: None,
    }
}

fn from_stand(name: &str) -> TaxiOrigin {
    TaxiOrigin::Stand(name.into())
}

// ---------------------------------------------------------------- 1. calibration

fn check_hypotheses(raw: RawAirport, base: u8) {
    let truth = Airport::build(&raw, None);
    for h in 1..=8 {
        let a = Airport::build(&rewrite(raw.clone(), base, h), None);
        assert_eq!(a.calibration.status, CalibrationStatus::Approved, "H{h}");
        assert_eq!(a.calibration.hypothesis, Some(h));
        for (s, t) in a.stands.iter().zip(&truth.stands) {
            assert!(dist(s.pos, t.pos) < 0.01, "H{h} stand {}", s.name);
        }
    }
}

#[test]
fn every_hypothesis_is_recovered() {
    check_hypotheses(synthetic::alpha(), 1);
    check_hypotheses(synthetic::bravo(), 6);
}

/// One runway through the reference point, one stand off its axis.
fn through_reference(h: u8, heading: f64) -> (Mini, Xy) {
    let mut m = Mini::new(h);
    m.runway(xy(0.0, 0.0), heading, 9, 2000.0, 45.0);
    let ends =
        [-1000.0, -300.0, 500.0, 1000.0].map(|d| m.point(1, polar(xy(0.0, 0.0), heading, d)));
    for w in ends.windows(2) {
        m.on_runway(w[0], w[1], 9);
    }
    let side = polar(polar(xy(0.0, 0.0), heading, 500.0), heading + 90.0, 100.0);
    let n = m.point(1, side);
    m.path(1, ends[2], n, "A");
    let stand = polar(side, heading + 90.0, 60.0);
    m.stand(1, n, stand);
    (m, stand)
}

#[test]
fn a_runway_through_the_reference_is_ambiguous_or_right_never_wrong() {
    for h in 1..=8u8 {
        for heading in [0.0, 37.0, 45.0, 90.0, 135.0, 180.0, 271.0] {
            let (m, _) = through_reference(h, heading);
            for prior in [None, Some(h)] {
                let c = Airport::build(&m.raw, prior).calibration;
                match c.status {
                    CalibrationStatus::Approved => {
                        assert_eq!(c.hypothesis, Some(h), "H{h} heading {heading}")
                    }
                    CalibrationStatus::Ambiguous => assert_eq!(c.hypothesis, None),
                    other => panic!("H{h} heading {heading}: {other:?}"),
                }
            }
        }
    }
}

#[test]
fn a_convention_from_elsewhere_settles_only_a_tie_it_belongs_to() {
    let (m, _) = through_reference(1, 90.0);
    let with = |raw: &RawAirport, prior| Airport::build(raw, prior).calibration;
    let c = with(&m.raw, Some(1));
    assert_eq!((c.hypothesis, c.from_prior), (Some(1), true));
    // An east-west runway excludes the swapped axes.
    for other in [5, 6, 7, 8, 0, 99] {
        assert_eq!(
            with(&m.raw, Some(other)).status,
            CalibrationStatus::Ambiguous
        );
    }
    // A clear result stands.
    let c = with(&synthetic::bravo(), Some(1));
    assert_eq!((c.hypothesis, c.from_prior), (Some(6), false));
}

/// The simulator gives runway and start headings as magnetic numbers.
fn magnetic(mut raw: RawAirport, magvar: f64) -> RawAirport {
    raw.magvar = magvar;
    for r in &mut raw.runways {
        r.heading = (r.heading - magvar).rem_euclid(360.0);
    }
    raw
}

#[test]
fn magnetic_runway_headings_are_recognised() {
    for magvar in [-25.0, -12.0, -3.0, 3.0, 12.0, 25.0] {
        for h in 1..=8 {
            let truth = synthetic::alpha();
            let a = Airport::build(&magnetic(rewrite(truth.clone(), 1, h), magvar), None);
            assert_eq!(a.calibration.hypothesis, Some(h), "magvar {magvar} H{h}");
            assert_eq!(a.calibration.heading_ref, HeadingRef::Magnetic);
            for (r, t) in a.runways.iter().zip(&truth.runways) {
                assert!(diff180(r.heading_true, t.heading).abs() < 1e-6);
            }
        }
    }
}

#[test]
fn magnetic_heading_never_approves_a_mirrored_airport() {
    // True 005, variation 10 east, runway due north of the reference: the raw 355 is its mirror image.
    let mut m = Mini::new(1);
    let c = xy(0.0, 800.0);
    m.runway(c, 5.0, 9, 2000.0, 45.0);
    let ends = [-1000.0, -300.0, 500.0, 1000.0].map(|d| m.point(1, polar(c, 5.0, d)));
    for w in ends.windows(2) {
        m.on_runway(w[0], w[1], 9);
    }
    let c = Airport::build(&magnetic(m.raw, 10.0), None).calibration;
    assert!(
        c.hypothesis.is_none_or(|h| h == 1),
        "approved H{:?} as {:?}",
        c.hypothesis,
        c.heading_ref
    );
}

// ---------------------------------------------------------------- 2. router properties

const COLS: usize = 10;
const ROWS: usize = 6;

/// Grid of taxiways with runway 09/27 through the middle, 18/36 to the east and random defects.
fn random_airport(seed: u64) -> (RawAirport, u8) {
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let h = 1 + r.below(8) as u8;
    let mut m = Mini::new(h);
    m.runway(xy(350.0, 250.0), 90.0, 9, 880.0, 45.0);
    m.runway(xy(1300.0, 200.0), 180.0, 18, 600.0, 45.0);

    let grid: Vec<Vec<u32>> = (0..ROWS)
        .map(|y| {
            (0..COLS)
                .map(|x| m.point(1, xy(x as f64 * 100.0, y as f64 * 100.0)))
                .collect()
        })
        .collect();
    let axis: Vec<u32> = (0..8)
        .map(|x| m.point(1, xy(x as f64 * 100.0, 250.0)))
        .collect();
    let threshold = m.point(1, xy(-90.0, 250.0));
    m.on_runway(threshold, axis[0], 9);
    for w in axis.windows(2) {
        m.on_runway(w[0], w[1], 9);
    }
    let east = [-300.0, 0.0, 300.0].map(|d| m.point(1, xy(1300.0, 200.0 + d)));
    m.on_runway(east[0], east[1], 18);
    m.on_runway(east[1], east[2], 18);

    let names = ["A", "B", "C", " D ", "", "  "];
    let kind = |r: &mut Rng| match r.below(20) {
        0 => 5, // closed
        1 => 4, // path
        2 => 6, // vehicle
        3 => 7, // road
        _ => 1,
    };
    for y in 0..ROWS {
        for x in 0..COLS {
            let name = names[r.below(names.len())];
            if x + 1 < COLS && r.chance(80) {
                let k = kind(&mut r);
                m.path(k, grid[y][x], grid[y][x + 1], name);
            }
            if y + 1 < ROWS && r.chance(75) {
                let k = kind(&mut r);
                // Between rows 2 and 3 lies runway 09/27.
                if y == 2 && x < 8 && r.chance(50) {
                    let hs = m.point(2, xy(x as f64 * 100.0, 175.0));
                    let hn = m.point(2, xy(x as f64 * 100.0, 325.0));
                    for (a, b) in [
                        (grid[y][x], hs),
                        (hs, axis[x]),
                        (axis[x], hn),
                        (hn, grid[3][x]),
                    ] {
                        m.path(k, a, b, name);
                    }
                } else {
                    m.path(k, grid[y][x], grid[y + 1][x], name);
                }
            }
            if x + 1 < COLS && y + 1 < ROWS && r.chance(8) {
                m.path(1, grid[y][x], grid[y + 1][x + 1], name);
            }
        }
    }
    for i in 0..4 {
        let (bottom, top) = (r.below(COLS), r.below(COLS));
        m.stand(1 + i, grid[0][bottom], xy(bottom as f64 * 100.0, -60.0));
        m.stand(11 + i, grid[ROWS - 1][top], xy(top as f64 * 100.0, 560.0));
    }
    (m.raw, h)
}

fn inside(r: &Runway, p: Xy, shrink: f64) -> bool {
    let (s, c) = r.heading_true.to_radians().sin_cos();
    let d = xy(p.x - r.center.x, p.y - r.center.y);
    let (along, side) = (d.x * s + d.y * c, d.x * c - d.y * s);
    along.abs() < r.length_m / 2.0 - shrink && side.abs() < r.width_m / 2.0 - shrink
}

/// Runways whose rectangle the segment enters, found by walking it.
fn entered(a: &Airport, from: Xy, to: Xy) -> BTreeSet<usize> {
    let n = (dist(from, to) * 4.0).ceil().max(1.0) as usize;
    let mut out = BTreeSet::new();
    for i in 0..=n {
        let p = lerp(from, to, i as f64 / n as f64);
        for (k, r) in a.runways.iter().enumerate() {
            if inside(r, p, 0.3) {
                out.insert(k);
            }
        }
    }
    out
}

/// Breadth first over routable paths without turning back; stands are never passed through.
fn reachable(a: &Airport, from: usize, to: usize, allowed: &[bool]) -> bool {
    let g = &a.graph;
    let mut seen = BTreeSet::new();
    let mut queue = VecDeque::from([(from, usize::MAX)]);
    while let Some((n, came)) = queue.pop_front() {
        if n == to {
            return true;
        }
        if came != usize::MAX && matches!(g.nodes[n].kind, NodeKind::Stand(_)) {
            continue;
        }
        for &e in &g.adjacent[n] {
            let edge = &g.edges[e];
            let (p, q) = g.ends(edge);
            if e == came || !edge.routable || entered(a, p, q).iter().any(|&r| !allowed[r]) {
                continue;
            }
            if seen.insert((edge.other(n), e)) {
                queue.push_back((edge.other(n), e));
            }
        }
    }
    false
}

fn check_route(a: &Airport, raw: &RawAirport, route: &TaxiRoute, allow: &[&str], ctx: &str) {
    let g = &a.graph;
    for w in route.nodes.windows(2) {
        assert!(
            g.edges.iter().any(|e| {
                e.routable
                    && matches!(
                        e.kind,
                        PathKind::Taxi | PathKind::Runway | PathKind::Parking
                    )
                    && ((e.a, e.b) == (w[0], w[1]) || (e.b, e.a) == (w[0], w[1]))
            }),
            "{ctx}: nodes {w:?} not joined by a usable path"
        );
    }
    for w in route.points.windows(2) {
        for r in entered(a, w[0], w[1]) {
            let runway = &a.runways[r];
            assert!(
                allow.iter().any(|n| runway.is(n)),
                "{ctx}: enters {} without permission, {w:?}",
                runway.id
            );
            assert!(
                route.crossings.iter().any(|c| c.runway == runway.id),
                "{ctx}: enters {} without listing it",
                runway.id
            );
        }
    }
    for c in &route.crossings {
        assert!(
            allow
                .iter()
                .any(|n| a.runways.iter().any(|r| r.id == c.runway && r.is(n))),
            "{ctx}: lists {} without permission",
            c.runway
        );
    }
    let known: BTreeSet<&str> = raw.names.iter().map(|n| n.trim()).collect();
    for via in &route.vias {
        assert!(
            !via.is_empty() && known.contains(via.as_str()),
            "{ctx}: via {via:?}"
        );
    }
    let length: f64 = route.points.windows(2).map(|w| dist(w[0], w[1])).sum();
    assert!((length - route.length_m).abs() < 1e-6, "{ctx}: length");
}

#[test]
fn random_routes_keep_every_property() {
    let (mut ok, mut crossing, mut none) = (0, 0, 0);
    for seed in 1..=150 {
        let (raw, h) = random_airport(seed);
        let a = Airport::build(&raw, None);
        assert_eq!(a.calibration.hypothesis, Some(h), "seed {seed}");
        let again = Airport::build(&raw, None);
        let mut r = Rng(seed);
        let lists: [&[&str]; 4] = [&[], &["09/27"], &["36"], &["27", "18"]];
        for _ in 0..40 {
            let stands: Vec<&Stand> = a.stands.iter().filter(|s| s.unique && s.linked).collect();
            if stands.len() < 2 {
                break;
            }
            let from = stands[r.below(stands.len())];
            let to = stands[r.below(stands.len())];
            let target = match r.below(3) {
                0 => TaxiTarget::Runway(["09", "27", "18", "36"][r.below(4)].into()),
                _ => TaxiTarget::Stand(to.name.clone()),
            };
            let allow = lists[r.below(lists.len())];
            let req = request(from_stand(&from.name), target.clone(), allow);
            let ctx = format!("seed {seed} {req:?}");
            let got = a.plan_taxi(&req);
            assert_eq!(got, a.plan_taxi(&req), "{ctx}: not repeatable");
            assert_eq!(got, again.plan_taxi(&req), "{ctx}: differs after rebuild");
            let allowed: Vec<bool> = a
                .runways
                .iter()
                .map(|x| allow.iter().any(|n| x.is(n)))
                .collect();
            match got {
                Ok(route) => {
                    ok += 1;
                    check_route(&a, &raw, &route, allow, &ctx);
                }
                Err(TaxiError::CrossingRequired(ids)) => {
                    crossing += 1;
                    assert!(!ids.is_empty(), "{ctx}: nothing to authorise");
                    if let TaxiTarget::Stand(_) = target {
                        assert!(!reachable(&a, from.node, to.node, &allowed), "{ctx}");
                    }
                    let mut more = allow.to_vec();
                    more.extend(ids.iter().map(String::as_str));
                    let route = a
                        .plan_taxi(&request(from_stand(&from.name), target, &more))
                        .unwrap_or_else(|e| panic!("{ctx}: still {e:?} with {more:?}"));
                    check_route(&a, &raw, &route, &more, &ctx);
                }
                Err(TaxiError::NoRoute) => {
                    none += 1;
                    if let TaxiTarget::Stand(_) = target {
                        assert!(!reachable(&a, from.node, to.node, &[true, true]), "{ctx}");
                    }
                }
                Err(e) => panic!("{ctx}: {e:?}"),
            }
        }
    }
    println!("routes: {ok} ok, {crossing} need crossing, {none} no route");
    assert!(ok > 500 && crossing > 50 && none > 20);
}

#[test]
fn leaving_a_runway_does_not_allow_crossing_it_again() {
    let mut m = Mini::new(1);
    m.runway(xy(800.0, 200.0), 90.0, 9, 1000.0, 45.0);
    let r: Vec<u32> = [300.0, 700.0, 1300.0]
        .map(|x| m.point(1, xy(x, 200.0)))
        .to_vec();
    m.on_runway(r[0], r[1], 9);
    m.on_runway(r[1], r[2], 9);
    let n1 = m.point(1, xy(700.0, 300.0));
    let n2 = m.point(1, xy(1000.0, 300.0));
    let s = m.point(1, xy(1000.0, 100.0));
    m.path(1, r[1], n1, "A");
    m.path(1, n1, n2, "A");
    m.path(1, n2, s, "B");
    m.stand(1, s, xy(1000.0, 40.0));
    let a = Airport::build(&m.raw, None);
    assert_eq!(a.calibration.hypothesis, Some(1));
    let got = a.plan_taxi(&request(
        TaxiOrigin::Position(xy(600.0, 200.0)),
        TaxiTarget::Stand("1".into()),
        &[],
    ));
    assert_eq!(got, Err(TaxiError::CrossingRequired(vec!["09/27".into()])));
}

#[test]
fn joining_the_graph_never_crosses_a_runway() {
    let mut m = Mini::new(1);
    m.runway(xy(800.0, 200.0), 90.0, 9, 1000.0, 18.0);
    // Runway paths only near the west end.
    let w = m.point(1, xy(300.0, 200.0));
    let v = m.point(1, xy(500.0, 200.0));
    m.on_runway(w, v, 9);
    let a1 = m.point(1, xy(700.0, 186.0));
    let a2 = m.point(1, xy(1000.0, 186.0));
    m.path(1, a1, a2, "A");
    m.stand(1, a2, xy(1000.0, 120.0));
    let a = Airport::build(&m.raw, None);
    assert_eq!(a.calibration.hypothesis, Some(1));
    // North of the runway, 39 m from the taxiway on the south side.
    let got = a.plan_taxi(&request(
        TaxiOrigin::Position(xy(800.0, 225.0)),
        TaxiTarget::Stand("1".into()),
        &[],
    ));
    if let Ok(route) = got {
        check_route(&a, &m.raw, &route, &[], "narrow runway");
    }
}

#[test]
fn crossing_through_the_runway_end_node_needs_permission() {
    let mut unchecked = vec![];
    for (length, beyond) in [(1000.0, 0.0), (1234.5, 0.0), (2000.0, 0.0), (1000.0, 1.0)] {
        let mut m = Mini::new(1);
        m.runway(xy(length / 2.0, 200.0), 90.0, 9, length, 45.0);
        // The runway path ends here, on the threshold or a metre past it as data often has it.
        let end = m.point(1, xy(-beyond, 200.0));
        let far = m.point(1, xy(length, 200.0));
        m.on_runway(end, far, 9);
        let north = m.point(1, xy(-beyond, 300.0));
        let south = m.point(1, xy(-beyond, 100.0));
        m.path(1, north, end, "A");
        m.path(1, end, south, "A");
        m.stand(1, north, xy(-beyond, 360.0));
        m.stand(2, south, xy(-beyond, 40.0));
        let a = Airport::build(&m.raw, None);
        assert_eq!(a.calibration.hypothesis, Some(1), "{length}");
        let got = a.plan_taxi(&request(
            from_stand("1"),
            TaxiTarget::Stand("2".into()),
            &[],
        ));
        if got.is_ok() {
            unchecked.push((length, beyond));
        }
    }
    assert!(
        unchecked.is_empty(),
        "crossed freely (length, metres past): {unchecked:?}"
    );
}

#[test]
fn routes_from_loose_positions_off_the_runways_keep_every_property() {
    let raw = synthetic::alpha();
    let a = Airport::build(&raw, None);
    let mut r = Rng(5);
    let mut ok = 0;
    for _ in 0..3000 {
        let e = &a.graph.edges[r.below(a.graph.edges.len())];
        let (p, q) = a.graph.ends(e);
        let mut at = lerp(p, q, r.below(1000) as f64 / 1000.0);
        at.x += r.below(30) as f64 - 15.0;
        at.y += r.below(30) as f64 - 15.0;
        if a.on_runway(at, 0.0).is_some() {
            continue;
        }
        let allow: &[&str] = if r.chance(50) { &["04/22"] } else { &[] };
        let target = TaxiTarget::Stand(["1", "4", "5", "6"][r.below(4)].into());
        if let Ok(route) = a.plan_taxi(&request(TaxiOrigin::Position(at), target, allow)) {
            ok += 1;
            check_route(&a, &raw, &route, allow, &format!("from {at:?}"));
        }
    }
    assert!(ok > 500, "{ok}");
}

// ---------------------------------------------------------------- 3. bad data

/// Calls every public query; only a panic fails.
fn exercise(raw: &RawAirport) {
    let a = Airport::build(raw, Some(1));
    let _ = a.map();
    let mut memory = RunwayMemory::default();
    let env = Environment {
        wind_kt: Some(12.0),
        wind_dir_true: Some(200.0),
        ..Environment::default()
    };
    let _ = a.runway_in_use(Some(&env), &mut memory, 0.0);
    let stands: Vec<String> = a.stands.iter().take(8).map(|s| s.name.clone()).collect();
    let ends: Vec<String> = a
        .runways
        .iter()
        .flat_map(|r| r.ends.iter().filter_map(|e| e.name.clone()))
        .collect();
    let mut monitor = TaxiMonitor::default();
    let mut t = 0.0;
    for from in &stands {
        let _ = a.pushback(from);
        let targets = stands
            .iter()
            .map(|s| TaxiTarget::Stand(s.clone()))
            .chain(ends.iter().map(|e| TaxiTarget::Runway(e.clone())));
        for to in targets {
            for allow in [&[][..], &["09/27", "04/22"][..]] {
                if let Ok(route) = a.plan_taxi(&request(from_stand(from), to.clone(), allow)) {
                    let points = route.points.clone();
                    if let (Some(h), Some(end)) = (&route.hold_short, &route.hold_short) {
                        let _ = a.lineup_path(h, end.end.as_deref().unwrap_or(""));
                    }
                    monitor.activate(route);
                    for p in points {
                        t += 1.0;
                        monitor.update(&a, &state(&a, t, p, 10.0, 0.0));
                    }
                }
            }
        }
    }
    for e in &ends {
        let _ = a.runway_exits(e);
    }
    for p in [xy(0.0, 0.0), xy(-500.0, 400.0), xy(f64::NAN, f64::INFINITY)] {
        let _ = a.locate(&state(&a, 0.0, p, 0.0, f64::NAN));
        let _ = a.suggest_stand(p, &[p]);
        let _ = a.plan_taxi(&request(
            TaxiOrigin::Position(p),
            TaxiTarget::Stand("1".into()),
            &[],
        ));
        monitor.update(&a, &state(&a, f64::NAN, p, f64::NAN, 0.0));
        monitor.update(&a, &state(&a, t + 1.0, p, f64::INFINITY, 0.0));
    }
    let pos = a.pos;
    let mut all = Airports::default();
    all.insert(a, pos);
    let _ = all.stations_in_range(pos, f64::NAN);
    let _ = all.zone(pos, f64::INFINITY, true);
    let _ = all.center(pos, 0.0, None);
    for hz in [0, 121_900_000, u32::MAX] {
        let _ = all.resolve(&radio(hz), &ctx(pos, None));
    }
}

type Damage = (&'static str, fn(&mut RawAirport));

#[test]
fn damaged_airports_never_panic() {
    const DAMAGE: &[Damage] = &[
        ("indices out of range", |r| {
            for (i, p) in r.paths.iter_mut().enumerate().step_by(3) {
                p.start = u32::MAX - i as u32;
                p.name_index = u32::MAX;
            }
            for p in r.paths.iter_mut().skip(1).step_by(3) {
                p.end = 100_000;
                p.runway_number = i32::MIN;
                p.runway_designator = i32::MAX;
            }
        }),
        ("empty names", |r| {
            r.icao.clear();
            r.name.clear();
            r.names.iter_mut().for_each(String::clear);
            r.freqs.iter_mut().for_each(|f| f.name.clear());
        }),
        ("no names table", |r| r.names.clear()),
        ("zero widths", |r| {
            r.paths.iter_mut().for_each(|p| p.width_m = 0.0);
            r.runways.iter_mut().for_each(|p| p.width_m = 0.0);
        }),
        ("absurd widths", |r| {
            let w = [-1.0, f64::NAN, f64::INFINITY, 1e12, 1.0];
            for (i, p) in r.paths.iter_mut().enumerate() {
                p.width_m = w[i % w.len()];
            }
        }),
        ("absurd runways", |r| {
            r.runways[0].width_m = f64::INFINITY;
            r.runways[0].length_m = -3000.0;
            r.runways[1].length_m = f64::NAN;
            r.runways[1].heading = f64::INFINITY;
        }),
        ("runway numbers", |r| {
            r.runways[0].primary_number = i32::MIN;
            r.runways[0].secondary_number = 99;
            r.runways[1].primary_designator = 77;
        }),
        ("no runway", |r| r.runways.clear()),
        ("no taxi", |r| {
            r.paths.clear();
            r.points.clear();
        }),
        ("no paths", |r| r.paths.clear()),
        ("no points", |r| r.points.clear()),
        ("no parkings", |r| r.parkings.clear()),
        ("no frequency", |r| r.freqs.clear()),
        ("nan reference", |r| r.pos.lat = f64::NAN),
        ("infinite reference", |r| r.pos.lon = f64::INFINITY),
        ("polar reference", |r| r.pos.lat = 90.0),
        ("nan magvar and elevation", |r| {
            r.magvar = f64::NAN;
            r.elev_m = f64::NAN;
        }),
        ("nan bias", |r| {
            r.points
                .iter_mut()
                .step_by(4)
                .for_each(|p| p.bias_x = f64::NAN);
            r.parkings
                .iter_mut()
                .step_by(2)
                .for_each(|p| p.bias_z = f64::NAN);
        }),
        ("all bias nan", |r| {
            r.points.iter_mut().for_each(|p| p.bias_x = f64::NAN)
        }),
        ("odd parking", |r| {
            for p in &mut r.parkings {
                p.name = i32::MAX;
                p.suffix = i32::MIN;
                p.number = u32::MAX;
                p.radius_m = f64::NAN;
                p.heading = f64::INFINITY;
                p.kind = -1;
            }
        }),
        ("odd kinds", |r| {
            r.points
                .iter_mut()
                .step_by(2)
                .for_each(|p| p.kind = i32::MAX);
            r.paths
                .iter_mut()
                .step_by(5)
                .for_each(|p| p.kind = i32::MIN);
            r.freqs.iter_mut().for_each(|f| f.kind = 9999);
            r.starts.iter_mut().for_each(|s| s.heading = f64::NAN);
        }),
        ("self loops", |r| {
            r.paths.iter_mut().for_each(|p| p.end = p.start)
        }),
        ("heavy paths", |r| {
            r.paths.iter_mut().for_each(|p| p.weight_lb = u32::MAX)
        }),
    ];
    let mut failed = vec![];
    for (what, damage) in DAMAGE {
        let mut raw = synthetic::alpha();
        damage(&mut raw);
        if catch_unwind(AssertUnwindSafe(|| exercise(&raw))).is_err() {
            failed.push(*what);
        }
    }
    assert!(failed.is_empty(), "panicked: {failed:?}");
}

#[test]
fn random_field_damage_never_panics() {
    let mut r = Rng(0xBAD_DA7A);
    let odd = [0.0, -1.0, 1.0, 1e6, -1e6, f64::NAN];
    for case in 0..300 {
        let mut raw = synthetic::alpha();
        for _ in 0..1 + r.below(6) {
            let v = odd[r.below(odd.len())];
            match r.below(8) {
                0 => {
                    let i = r.below(raw.points.len());
                    raw.points[i].bias_x = v;
                }
                1 => {
                    let i = r.below(raw.paths.len());
                    raw.paths[i].start = r.next() as u32 % 80;
                }
                2 => {
                    let i = r.below(raw.paths.len());
                    raw.paths[i].end = r.next() as u32 % 80;
                }
                3 => {
                    let i = r.below(raw.paths.len());
                    raw.paths[i].kind = r.below(10) as i32;
                }
                4 => {
                    let i = r.below(raw.runways.len());
                    raw.runways[i].length_m = v;
                }
                5 => {
                    let i = r.below(raw.parkings.len());
                    raw.parkings[i].radius_m = v;
                }
                6 => raw.magvar = v,
                _ => {
                    let i = r.below(raw.paths.len());
                    raw.paths[i].width_m = v;
                }
            }
        }
        let result = catch_unwind(AssertUnwindSafe(|| exercise(&raw)));
        assert!(result.is_ok(), "case {case}");
    }
}

/// Alpha with one more taxi point, joined to the lane in front of stands 1 and 2.
fn with_stray_point(x: f64) -> Airport {
    let mut raw = synthetic::alpha();
    let lane = raw
        .points
        .iter()
        .position(|p| (p.bias_x, p.bias_z) == (-900.0, 100.0))
        .unwrap() as u32;
    let stray = raw.points.len() as u32;
    raw.points.push(RawPoint {
        kind: 1,
        orientation: 0,
        bias_x: x,
        bias_z: 0.0,
    });
    let mut path = raw.paths.iter().find(|p| p.kind == 1).unwrap().clone();
    (path.start, path.end) = (lane, stray);
    raw.paths.push(path);
    Airport::build(&raw, None)
}

#[test]
fn an_infinite_point_does_not_panic_the_router() {
    for x in [f64::INFINITY, 1e300, 1e17] {
        let a = with_stray_point(x);
        let _ = a.plan_taxi(&request(
            from_stand("1"),
            TaxiTarget::Runway("27".into()),
            &["04/22"],
        ));
    }
}

#[test]
fn a_nan_point_never_enters_a_route() {
    let mut raw = synthetic::alpha();
    let at = |raw: &RawAirport, x: f64, y: f64| {
        raw.points
            .iter()
            .position(|p| (p.bias_x, p.bias_z) == (x, y))
            .unwrap() as u32
    };
    // A shortcut from the apron lane to taxiway A through a point without position.
    let (from, to) = (at(&raw, -1000.0, 100.0), at(&raw, -1440.0, 400.0));
    let stray = raw.points.len() as u32;
    raw.points.push(RawPoint {
        kind: 1,
        orientation: 0,
        bias_x: f64::NAN,
        bias_z: f64::NAN,
    });
    let base = raw.paths.iter().find(|p| p.kind == 1).unwrap().clone();
    for (start, end) in [(from, stray), (stray, to)] {
        raw.paths.push(RawPath {
            start,
            end,
            ..base.clone()
        });
    }
    let a = Airport::build(&raw, None);
    let route = a
        .plan_taxi(&request(
            from_stand("1"),
            TaxiTarget::Runway("09".into()),
            &["09/27", "04/22"],
        ))
        .unwrap();
    assert!(
        route.length_m.is_finite(),
        "length {} points {:?}",
        route.length_m,
        route.points
    );
}

#[test]
fn thousands_of_points_build_and_route_in_time() {
    let n = 80;
    let mut m = Mini::new(3);
    m.runway(xy(1000.0, -200.0), 90.0, 9, 2100.0, 45.0);
    let w = m.point(1, xy(0.0, -200.0));
    let e = m.point(1, xy(2000.0, -200.0));
    m.on_runway(w, e, 9);
    let mut ids = vec![0; n * n];
    for y in 0..n {
        for x in 0..n {
            ids[y * n + x] = m.point(
                if x % 7 == 3 { 2 } else { 1 },
                xy(x as f64 * 30.0, y as f64 * 30.0),
            );
            if x > 0 {
                m.path(1, ids[y * n + x - 1], ids[y * n + x], "A");
            }
            if y > 0 {
                m.path(1, ids[(y - 1) * n + x], ids[y * n + x], "B");
            }
        }
    }
    m.path(1, w, ids[0], "C");
    for i in 0..200 {
        m.stand(
            i + 1,
            ids[n * (n - 1) + i as usize % n],
            xy((i % 80) as f64 * 30.0, 2420.0),
        );
    }
    let start = Instant::now();
    let a = Airport::build(&m.raw, None);
    let built = start.elapsed();
    println!(
        "{:?} {:?} holds {} orphan {} comps {}",
        a.calibration,
        a.graph.level,
        a.graph.holds.len(),
        a.report.orphan_stands.len(),
        a.report.components
    );
    for allow in [&[][..], &["09/27"][..]] {
        println!(
            "{:?}",
            a.plan_taxi(&request(
                from_stand("80"),
                TaxiTarget::Runway("09".into()),
                allow
            ))
            .map(|r| r.length_m)
        );
    }
    let route = a
        .plan_taxi(&request(
            from_stand("80"),
            TaxiTarget::Runway("09".into()),
            &[],
        ))
        .unwrap();
    let routed = start.elapsed() - built;
    assert!(a.suggest_stand(xy(0.0, 0.0), &[]).is_some());
    let _ = a.map();
    println!(
        "{} points: build {built:?}, route {routed:?} ({} m), total {:?}",
        m.raw.points.len(),
        route.length_m,
        start.elapsed()
    );
    assert!(start.elapsed().as_secs() < 30);
}

// ---------------------------------------------------------------- 4. taxi monitor

const KT: f64 = 0.514_444;

/// Feeds the monitor while moving along `points` at `kt`, one sample every `1 / hz` seconds.
struct Run<'a> {
    a: &'a Airport,
    m: TaxiMonitor,
    t: f64,
    events: Vec<TaxiEvent>,
}

impl<'a> Run<'a> {
    fn new(a: &'a Airport) -> Self {
        Self {
            a,
            m: TaxiMonitor::default(),
            t: 0.0,
            events: vec![],
        }
    }

    fn at(&mut self, dt: f64, p: Xy, kt: f64, hdg: f64) {
        self.t += dt;
        let s = state(self.a, self.t, p, kt, hdg);
        self.events.extend(self.m.update(self.a, &s));
    }

    /// `phase` in [0, 1) shifts where the samples fall.
    fn drive(&mut self, points: &[Xy], kt: f64, hz: f64, phase: f64) {
        let total: f64 = points.windows(2).map(|w| dist(w[0], w[1])).sum();
        let step = kt * KT / hz;
        let mut s = phase * step;
        while s < total + step {
            let mut left = s.min(total);
            for w in points.windows(2) {
                let len = dist(w[0], w[1]);
                if left <= len && len > 0.0 {
                    let hdg = (w[1].x - w[0].x)
                        .atan2(w[1].y - w[0].y)
                        .to_degrees()
                        .rem_euclid(360.0);
                    self.at(1.0 / hz, lerp(w[0], w[1], left / len), kt, hdg);
                    break;
                }
                left -= len;
            }
            s += step;
        }
    }

    fn stay(&mut self, p: Xy, seconds: f64) {
        for _ in 0..(seconds * 4.0) as usize {
            self.at(0.25, p, 0.0, 0.0);
        }
    }

    fn count(&self, f: impl Fn(&TaxiEvent) -> bool) -> usize {
        self.events.iter().filter(|e| f(e)).count()
    }
}

fn crossing_route(a: &Airport) -> TaxiRoute {
    a.plan_taxi(&request(
        from_stand("5"),
        TaxiTarget::Runway("27".into()),
        &["04/22"],
    ))
    .unwrap()
}

#[test]
fn taxi_events_do_not_depend_on_the_sample_rate() {
    let a = Airport::build(&synthetic::alpha(), None);
    let route = crossing_route(&a);
    let mut path = route.points.clone();
    let last = *path.last().unwrap();
    let dir = route.hold_short.as_ref().unwrap().dir;
    // Past the last holding point onto 09/27.
    path.push(xy(last.x + dir.x * 80.0, last.y + dir.y * 80.0));
    for cleared in [false, true] {
        for kt in [5.0, 15.0, 25.0] {
            let mut seen: Option<Vec<TaxiEvent>> = None;
            for hz in [1.0, 4.0, 10.0] {
                for phase in [0.0, 0.33, 0.77] {
                    let mut run = Run::new(&a);
                    run.m.activate(route.clone());
                    if cleared {
                        run.m.clear_runway("04");
                        run.m.clear_runway("27");
                    }
                    run.drive(&path, kt, hz, phase);
                    let end = *path.last().unwrap();
                    run.stay(end, 3.0);
                    match &seen {
                        None => seen = Some(run.events),
                        Some(first) => assert_eq!(
                            &run.events, first,
                            "cleared {cleared} {kt} kt {hz} Hz phase {phase}"
                        ),
                    }
                }
            }
            let events = seen.unwrap();
            let incursion = events
                .iter()
                .any(|e| matches!(e, TaxiEvent::Incursion { .. }));
            assert_eq!(incursion, !cleared, "{events:?}");
            assert!(!events.contains(&TaxiEvent::OffRoute), "{events:?}");
        }
    }
}

#[test]
fn stopping_on_the_line_is_not_crossing_and_creeping_over_it_is() {
    let a = Airport::build(&synthetic::alpha(), None);
    let route = crossing_route(&a);
    let h = route.crossings[0].hold.clone().unwrap();
    let at = |d: f64| xy(h.pos.x + h.dir.x * d, h.pos.y + h.dir.y * d);
    let crossed = |e: &TaxiEvent| matches!(e, TaxiEvent::HoldShortCrossed { .. });
    let mut run = Run::new(&a);
    run.m.activate(route.clone());
    run.stay(at(-10.0), 1.0);
    for i in 0..=100 {
        run.at(0.1, at(-10.0 + 0.1 * i as f64), 1.9, 0.0);
    }
    run.stay(at(0.0), 60.0);
    run.stay(at(0.9), 30.0);
    assert_eq!(run.count(crossed), 0, "{:?}", run.events);
    assert_eq!(
        run.count(|e| matches!(e, TaxiEvent::HoldShortReached { .. })),
        1
    );
    assert_eq!(run.count(|e| *e == TaxiEvent::Stopped), 0);
    for i in 0..=30 {
        run.at(0.1, at(0.9 + 0.1 * i as f64), 1.9, 0.0);
    }
    assert_eq!(run.count(crossed), 1, "{:?}", run.events);
}

#[test]
fn incursion_needs_no_route_and_revocation_raises_it_once() {
    let a = Airport::build(&synthetic::alpha(), None);
    let on = xy(0.0, 600.0);
    let incursion = |e: &TaxiEvent| matches!(e, TaxiEvent::Incursion { .. });
    let mut run = Run::new(&a);
    run.stay(on, 10.0);
    assert_eq!(run.count(incursion), 1);

    let mut run = Run::new(&a);
    run.m.clear_runway("27");
    run.stay(on, 10.0);
    assert_eq!(run.count(incursion), 0);
    run.m.revoke_runway("09/27");
    run.stay(on, 10.0);
    assert_eq!(run.count(incursion), 1);
}

#[test]
fn a_teleport_relocalises_without_a_crossing_alarm() {
    let a = Airport::build(&synthetic::alpha(), None);
    let route = crossing_route(&a);
    let mut run = Run::new(&a);
    run.m.activate(route);
    run.stay(a.stands.iter().find(|s| s.name == "5").unwrap().pos, 2.0);
    run.at(0.25, xy(0.0, 600.0), 0.0, 0.0);
    assert_eq!(run.events, [TaxiEvent::Relocalized]);
    run.stay(xy(0.0, 600.0), 5.0);
    assert_eq!(
        run.count(|e| matches!(e, TaxiEvent::Incursion { .. })),
        1,
        "still on an uncleared runway"
    );
    // Time going backwards is a relocation too.
    run.t -= 500.0;
    run.events.clear();
    run.at(0.25, xy(100.0, 600.0), 0.0, 0.0);
    assert_eq!(run.events, [TaxiEvent::Relocalized]);
}

#[test]
fn a_pause_does_not_repeat_runway_events() {
    let a = Airport::build(&synthetic::alpha(), None);
    let on = xy(0.0, 600.0);
    let mut run = Run::new(&a);
    run.stay(on, 5.0);
    let before = run.events.clone();
    let mut paused = state(&a, run.t + 1.0, on, 0.0, 0.0);
    paused.paused = true;
    assert!(run.m.update(&a, &paused).is_empty());
    run.t += 1.0;
    run.events.clear();
    run.stay(on, 5.0);
    assert!(
        run.events.iter().all(|e| !before.contains(e)),
        "before {before:?}, again {:?}",
        run.events
    );
}

#[test]
fn a_fast_crossing_is_seen_at_every_sample_rate() {
    let a = Airport::build(&synthetic::alpha(), None);
    let path = [xy(0.0, 500.0), xy(0.0, 700.0)];
    let mut missed = vec![];
    for hz in [1.0, 4.0, 10.0] {
        for i in 0..10 {
            let mut run = Run::new(&a);
            run.drive(&path, 45.0, hz, i as f64 / 10.0);
            if run.count(|e| matches!(e, TaxiEvent::Incursion { .. })) == 0 {
                missed.push((hz, i));
            }
        }
    }
    assert!(
        missed.is_empty(),
        "no incursion at (Hz, phase/10) {missed:?}"
    );
}

#[test]
fn reversing_behind_the_line_arms_it_again() {
    let a = Airport::build(&synthetic::alpha(), None);
    let route = crossing_route(&a);
    let h = route.crossings[0].hold.clone().unwrap();
    let at = |d: f64| xy(h.pos.x + h.dir.x * d, h.pos.y + h.dir.y * d);
    let mut run = Run::new(&a);
    run.m.activate(route);
    run.drive(&[at(-20.0), at(10.0)], 5.0, 4.0, 0.0);
    run.drive(&[at(10.0), at(-20.0)], 3.0, 4.0, 0.0);
    run.drive(&[at(-20.0), at(10.0)], 5.0, 4.0, 0.0);
    assert_eq!(
        run.count(|e| matches!(e, TaxiEvent::HoldShortCrossed { .. })),
        2
    );
}

#[test]
fn a_teleport_off_the_runway_uses_up_the_clearance() {
    let a = Airport::build(&synthetic::alpha(), None);
    let mut run = Run::new(&a);
    run.m.clear_runway("27");
    run.stay(xy(0.0, 600.0), 5.0);
    run.stay(xy(-500.0, 100.0), 5.0);
    run.events.clear();
    run.stay(xy(0.0, 600.0), 5.0);
    assert!(
        run.count(|e| matches!(e, TaxiEvent::Incursion { .. })) == 1,
        "{:?}",
        run.events
    );
}

// ---------------------------------------------------------------- 5. station resolution

fn radio(hz: u32) -> RadioState {
    RadioState {
        index: 1,
        available: true,
        status_ok: true,
        active: hz,
        standby: 122_000_000,
        receiving: true,
        spacing_833: false,
        sim_ident: None,
        sim_type: None,
        volume: None,
    }
}

fn ctx(pos: LatLon, expected: Option<&str>) -> ResolveCtx<'_> {
    ResolveCtx {
        pos,
        alt_msl_ft: 3000.0,
        on_ground: false,
        phase: Phase::Final,
        expected,
        choice: None,
    }
}

const HZ: u32 = 119_500_000;

fn origin() -> LatLon {
    LatLon {
        lat: -35.0,
        lon: -15.0,
    }
}

/// An airport with a single frequency at `nm` east of `origin`.
fn single(icao: &str, kind: i32, nm: f64) -> Airport {
    let mut raw = synthetic::center_station_airport();
    raw.icao = icao.into();
    raw.pos = offset(origin(), 90.0, nm);
    raw.elev_m = 0.0;
    raw.freqs = vec![RawFreq {
        kind,
        hz: HZ,
        name: format!("{icao} Radio"),
    }];
    Airport::build(&raw, None)
}

fn world(airports: Vec<Airport>) -> Airports {
    let mut w = Airports::default();
    for a in airports {
        w.insert(a, origin());
    }
    w
}

fn tuned(ident: Option<&str>, kind: Option<&str>) -> RadioState {
    RadioState {
        sim_ident: ident.map(Into::into),
        sim_type: kind.map(Into::into),
        ..radio(HZ)
    }
}

fn who(r: &Resolution) -> Option<&str> {
    match r {
        Resolution::Resolved { station, .. } => Some(&station.airport),
        _ => None,
    }
}

#[test]
fn a_shared_frequency_is_never_picked_silently() {
    let w = world(vec![single("ZZXA", 6, 0.0), single("ZZXB", 6, 10.0)]);
    let idents = [None, Some("ZZXA"), Some("ZZXB"), Some("Radio"), Some(" ")];
    for i in 0..=100 {
        let pos = offset(origin(), 90.0, i as f64 / 10.0);
        for ident in idents {
            for kind in [None, Some("TWR")] {
                let got = w.resolve(&tuned(ident, kind), &ctx(pos, None));
                match who(&got) {
                    Some(icao) => assert_eq!(Some(icao), ident, "at {i}: {got:?}"),
                    None => assert!(
                        matches!(&got, Resolution::Ambiguous(v) if v.len() == 2),
                        "at {i}: {got:?}"
                    ),
                }
            }
        }
    }
    let middle = offset(origin(), 90.0, 5.0);
    let both = tuned(Some("Radio"), Some("TWR"));
    assert_eq!(who(&w.resolve(&both, &ctx(middle, None))), None);
    let id = format!("ZZXB:TOWER:{HZ}");
    assert_eq!(
        who(&w.resolve(&both, &ctx(middle, Some(&id)))),
        Some("ZZXB")
    );
}

#[test]
fn the_user_choice_holds_only_while_the_station_is_a_candidate() {
    let w = world(vec![single("ZZXA", 6, 0.0), single("ZZXB", 6, 10.0)]);
    let id = format!("ZZXB:TOWER:{HZ}");
    let pick = |hz: u32, pos| {
        w.resolve(
            &radio(hz),
            &ResolveCtx {
                choice: Some(&id),
                ..ctx(pos, None)
            },
        )
    };
    let got = pick(HZ, origin());
    assert!(
        matches!(
            &got,
            Resolution::Resolved {
                confidence: Confidence::User,
                ..
            }
        ),
        "{got:?}"
    );
    assert_eq!(who(&got), Some("ZZXB"));
    assert_eq!(who(&pick(121_000_000, origin())), None);
    // West of ZZXA, ZZXB is out of reach.
    // and ZZXA is then the only one left.
    assert_eq!(who(&pick(HZ, offset(origin(), 270.0, 25.0))), Some("ZZXA"));
}

#[test]
fn radio_off_range_limits_and_band() {
    for (kind, cap) in [(5, 15.0), (6, 30.0), (1, 60.0), (8, 80.0)] {
        let w = world(vec![single("ZZXA", kind, 0.0)]);
        let at = |nm| {
            w.resolve(
                &radio(HZ),
                &ResolveCtx {
                    alt_msl_ft: 30_000.0,
                    ..ctx(offset(origin(), 0.0, nm), None)
                },
            )
        };
        assert_eq!(who(&at(cap - 0.05)), Some("ZZXA"), "{kind}");
        assert_eq!(
            at(cap + 0.05),
            Resolution::Unknown(UnknownReason::NoStationInRange),
            "{kind}"
        );
    }
    // Radio horizon: 1.23 * (sqrt(100) + sqrt(50)) = 21.0 NM.
    let w = world(vec![single("ZZXA", 6, 0.0)]);
    let low = |nm| {
        w.resolve(
            &radio(HZ),
            &ResolveCtx {
                alt_msl_ft: 100.0,
                ..ctx(offset(origin(), 0.0, nm), None)
            },
        )
    };
    assert_eq!(who(&low(20.9)), Some("ZZXA"));
    assert_eq!(
        low(21.1),
        Resolution::Unknown(UnknownReason::NoStationInRange)
    );
    let off: [fn(&mut RadioState); 3] = [
        |r| r.available = false,
        |r| r.status_ok = false,
        |r| r.receiving = false,
    ];
    for turn_off in off {
        let mut r = tuned(Some("ZZXA"), Some("TWR"));
        turn_off(&mut r);
        assert_eq!(
            w.resolve(&r, &ctx(origin(), None)),
            Resolution::Unknown(UnknownReason::RadioNotReceiving)
        );
    }
    for hz in [0, 117_999_999, 137_000_000, u32::MAX] {
        assert_eq!(
            w.resolve(&radio(hz), &ctx(origin(), None)),
            Resolution::Unknown(UnknownReason::FrequencyInvalid)
        );
    }
    assert_eq!(
        Airports::default().resolve(&radio(HZ), &ctx(origin(), None)),
        Resolution::Unknown(UnknownReason::NoData)
    );
}

#[test]
fn a_center_answers_only_in_its_sector() {
    let w = world(vec![single("ZZXA", 10, 0.0), single("ZZXB", 10, 100.0)]);
    let at = |nm| {
        let c = ResolveCtx {
            alt_msl_ft: 30_000.0,
            phase: Phase::Enroute,
            ..ctx(offset(origin(), 90.0, nm), None)
        };
        w.resolve(&radio(HZ), &c)
    };
    assert_eq!(who(&at(10.0)), Some("ZZXA"));
    assert_eq!(who(&at(90.0)), Some("ZZXB"));
    assert_eq!(
        w.center(origin(), 30_000.0, None).unwrap().role,
        Role::Center
    );
}

#[test]
fn two_centres_about_as_far_are_ambiguous() {
    let w = world(vec![single("ZZXA", 10, 0.0), single("ZZXB", 10, 100.0)]);
    let c = ResolveCtx {
        alt_msl_ft: 30_000.0,
        phase: Phase::Enroute,
        ..ctx(offset(origin(), 90.0, 49.9), None)
    };
    let got = w.resolve(&radio(HZ), &c);
    assert!(matches!(got, Resolution::Ambiguous(_)), "{got:?}");
}

// ---------------------------------------------------------------- 6. runway in use

fn wind(from: f64, kt: f64) -> Environment {
    Environment {
        wind_kt: Some(kt),
        wind_dir_true: Some(from),
        ..Environment::default()
    }
}

fn in_use(a: &Airport, m: &mut RunwayMemory, env: Option<Environment>, t: f64) -> String {
    a.runway_in_use(env.as_ref(), m, t).unwrap().end
}

#[test]
fn the_runway_changes_after_exactly_ten_minutes() {
    let a = Airport::build(&synthetic::alpha(), None);
    let mut m = RunwayMemory::default();
    let (east, west) = (Some(wind(90.0, 12.0)), Some(wind(270.0, 12.0)));
    assert_eq!(in_use(&a, &mut m, east, 0.0), "09");
    assert_eq!(in_use(&a, &mut m, west, 100.0), "09");
    assert_eq!(in_use(&a, &mut m, west, 699.999), "09");
    assert_eq!(in_use(&a, &mut m, west, 700.0), "27");
}

#[test]
fn a_zigzag_wind_never_flips_the_runway() {
    let a = Airport::build(&synthetic::alpha(), None);
    let mut m = RunwayMemory::default();
    assert_eq!(in_use(&a, &mut m, Some(wind(90.0, 12.0)), 0.0), "09");
    for i in 1..2000 {
        let t = f64::from(i);
        let from = if (i / 599) % 2 == 0 { 90.0 } else { 270.0 };
        assert_eq!(
            in_use(&a, &mut m, Some(wind(from, 12.0)), t),
            "09",
            "at {t}"
        );
    }
}

#[test]
fn calm_and_missing_wind_use_length_ils_and_number() {
    let a = Airport::build(&synthetic::alpha(), None);
    for env in [None, Some(wind(270.0, 0.0)), Some(wind(270.0, 4.99))] {
        let mut m = RunwayMemory::default();
        assert_eq!(in_use(&a, &mut m, env, 0.0), "09", "{env:?}");
    }
    let mut m = RunwayMemory::default();
    let d = a.runway_in_use(None, &mut m, 0.0).unwrap();
    assert_eq!((d.headwind_kt, d.crosswind_kt), (None, None));
    // Losing the data is a change of condition like any other: 10 minutes.
    let mut m = RunwayMemory::default();
    assert_eq!(in_use(&a, &mut m, Some(wind(270.0, 12.0)), 0.0), "27");
    assert_eq!(in_use(&a, &mut m, None, 1.0), "27");
    assert_eq!(in_use(&a, &mut m, None, 600.0), "27");
    assert_eq!(in_use(&a, &mut m, None, 601.0), "09");
}

#[test]
fn a_tailwind_runway_is_left_even_if_the_best_end_alternates() {
    let a = Airport::build(&synthetic::alpha(), None);
    let mut m = RunwayMemory::default();
    assert_eq!(in_use(&a, &mut m, Some(wind(90.0, 15.0)), 0.0), "09");
    let mut end = String::new();
    for minute in 1..60 {
        let from = if (minute / 5) % 2 == 0 { 270.0 } else { 225.0 };
        end = in_use(&a, &mut m, Some(wind(from, 15.0)), f64::from(minute) * 60.0);
    }
    assert_ne!(end, "09");
}

// ---------------------------------------------------------------- 7. rules settled after the attacks

#[test]
fn an_uncontested_station_answers_unless_the_simulator_names_another() {
    let w = world(vec![single("ZZXA", 6, 0.0)]);
    let here = ctx(origin(), None);
    let medium = |ident, kind| {
        matches!(
            w.resolve(&tuned(ident, kind), &here),
            Resolution::Resolved {
                confidence: Confidence::Medium,
                ..
            }
        )
    };
    assert!(medium(None, None));
    assert!(medium(Some("ZZXA"), None));
    assert!(medium(Some(" "), Some("???")));
    for (ident, kind) in [
        (Some("ZZXB"), None),
        (Some("ZZXB"), Some("TWR")),
        (None, Some("GND")),
        (Some("ZZXA"), Some("GND")),
    ] {
        assert_eq!(
            w.resolve(&tuned(ident, kind), &here),
            Resolution::Unknown(UnknownReason::NoStationInRange),
            "{ident:?} {kind:?}"
        );
    }
}

#[test]
fn the_expected_centre_wins_over_one_about_as_far() {
    let w = world(vec![single("ZZXA", 10, 0.0), single("ZZXB", 10, 100.0)]);
    for icao in ["ZZXA", "ZZXB"] {
        let id = format!("{icao}:CENTER:{HZ}");
        let c = ResolveCtx {
            alt_msl_ft: 30_000.0,
            phase: Phase::Enroute,
            ..ctx(offset(origin(), 90.0, 49.9), Some(&id))
        };
        assert_eq!(who(&w.resolve(&radio(HZ), &c)), Some(icao));
    }
}

#[test]
fn a_connector_that_ends_on_the_threshold_still_reaches_the_runway() {
    for from in [xy(0.0, 300.0), xy(-100.0, 200.0)] {
        let mut m = Mini::new(1);
        m.runway(xy(500.0, 200.0), 90.0, 9, 1000.0, 45.0);
        let (west, east) = (m.point(1, xy(0.0, 200.0)), m.point(1, xy(1000.0, 200.0)));
        m.on_runway(west, east, 9);
        let n = m.point(1, from);
        m.path(1, n, west, "A");
        // Away from the runway.
        let apron = m.point(1, xy(from.x, 400.0));
        m.path(1, apron, n, "B");
        m.stand(1, apron, xy(from.x, 460.0));
        let a = Airport::build(&m.raw, None);
        let r = a
            .plan_taxi(&request(
                from_stand("1"),
                TaxiTarget::Runway("09".into()),
                &[],
            ))
            .unwrap();
        assert_eq!(*r.points.last().unwrap(), from);
        assert!(r.crossings.is_empty() && r.degraded);
    }
}

#[test]
fn rows_without_a_believable_position_are_counted_and_left_out() {
    let mut raw = synthetic::alpha();
    raw.points[7].bias_x = f64::NAN;
    raw.points[20].bias_z = 20_001.0;
    raw.parkings[1].bias_x = f64::INFINITY;
    raw.runways[1].pos.lat = f64::NAN;
    // 09/27 alone is symmetric, hence the prior.
    let a = Airport::build(&raw, Some(1));
    let r = &a.report;
    assert_eq!(
        (r.discarded_points, r.discarded_stands, r.discarded_runways),
        (2, 1, 1)
    );
    assert_eq!((a.runways.len(), a.stands.len()), (1, 7));
    for (i, s) in a.stands.iter().enumerate() {
        assert_eq!(a.graph.nodes[s.node].kind, NodeKind::Stand(i));
        assert_eq!(a.graph.nodes[s.node].pos, s.pos);
    }
}

#[test]
fn a_convention_is_shared_only_when_the_airports_agree() {
    let alpha = Airport::build(&synthetic::alpha(), None);
    let pos = alpha.pos;
    let mut all = Airports::default();
    assert_eq!(all.convention(), None);
    all.insert(alpha, pos);
    assert_eq!(all.convention(), Some(1));
    all.insert(Airport::build(&synthetic::bravo(), None), pos);
    assert_eq!(all.convention(), None);
}
