//! Hostile acceptance tests: `MsfsLink` against a misbehaving fake DLL, broken `.PLN` files and
//! nonsense orders to the demo. Nothing here proves compatibility with the real simulator.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ffi::{CString, c_char};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use std::{env, fs, process};

use atc_contracts::geo::{LatLon, offset};
use atc_contracts::guard::{
    ApprovedCommand, CommandRequest, Decision, GroundedValues, Guard, RequestedBy, SimCommand,
};
use atc_contracts::raw::RawAirport;
use atc_contracts::sim::{AircraftState, SimEvent, SimLink};
use atc_sim::demo::{DemoOrder, DemoSim, Fault};
use atc_sim::simconnect::{MAX_PLN_BYTES, MsfsLink, parse_pln};
use libloading::Library;

// ---------------------------------------------------------------- memory of this thread

thread_local! {
    static LIVE: Cell<isize> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: everything is forwarded to the system allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = LIVE.try_with(|v| v.set(v.get() + l.size() as isize));
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let _ = LIVE.try_with(|v| v.set(v.get() - l.size() as isize));
        // SAFETY: same contract as the caller's.
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

// ---------------------------------------------------------------- the fake DLL

fn build() -> &'static Path {
    static DLL: OnceLock<PathBuf> = OnceLock::new();
    DLL.get_or_init(|| {
        let dll = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fake_simconnect_acceptance.dll");
        let status = Command::new(Path::new(env!("CARGO")).with_file_name("rustc"))
            .args(["--edition", "2024", "--crate-type", "cdylib", "-o"])
            .arg(&dll)
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fake-simconnect/src/lib.rs"
            ))
            .status();
        assert!(status.unwrap().success());
        dll
    })
}

fn scratch(test: &str) -> PathBuf {
    let dir = env::temp_dir().join(format!("atc-ai-acc-{}-{test}", process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A private copy of the DLL, so that each test has its own simulator.
struct Fake {
    lib: Option<Library>,
    dir: PathBuf,
}

impl Fake {
    fn new(test: &str) -> Fake {
        let built = build();
        let dir = scratch(test);
        let dll = dir.join("SimConnect.dll");
        fs::copy(built, &dll).unwrap();
        // SAFETY: the DLL was built from this repository and has no initialisation code.
        let lib = Some(unsafe { Library::new(&dll) }.unwrap());
        Fake { lib, dir }
    }

    fn run(&self, line: &str) {
        let line = CString::new(line).unwrap();
        // SAFETY: the type is the one of the export, and the string outlives the call.
        unsafe {
            let f = self
                .lib
                .as_ref()
                .unwrap()
                .get::<unsafe extern "system" fn(*const c_char)>(b"fake_command\0")
                .unwrap();
            f(line.as_ptr());
        }
    }

    fn raw(&self, packet: &[u8]) {
        self.run(&format!("raw {}", hex(packet)));
    }

    fn log(&self) -> String {
        let mut buf = vec![0; 1 << 20];
        // SAFETY: the type is the one of the export, and the capacity is that of the buffer.
        let n = unsafe {
            let f = self
                .lib
                .as_ref()
                .unwrap()
                .get::<unsafe extern "system" fn(*mut u8, usize) -> usize>(b"fake_log\0")
                .unwrap();
            f(buf.as_mut_ptr(), buf.len())
        };
        buf.truncate(n);
        String::from_utf8_lossy(&buf).into_owned()
    }

    fn lines(&self, start: &str) -> usize {
        self.log().lines().filter(|l| l.starts_with(start)).count()
    }

    fn link(&self) -> MsfsLink {
        MsfsLink::open(Some(&self.dir.join("SimConnect.dll"))).unwrap()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.lib = None;
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// A packet with a consistent size.
fn packet(id: u32, body: &[u8]) -> Vec<u8> {
    let mut p = Vec::with_capacity(12 + body.len());
    p.extend((12 + body.len() as u32).to_le_bytes());
    p.extend(4u32.to_le_bytes());
    p.extend(id.to_le_bytes());
    p.extend(body);
    p
}

fn words(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// The limit of the task; `poll` runs on the caller's thread.
const POLL_LIMIT: Duration = Duration::from_millis(100);

fn timed(link: &mut MsfsLink, now: f64) -> (Vec<SimEvent>, Duration) {
    let mut out = Vec::new();
    let start = Instant::now();
    link.poll(now, &mut out);
    (out, start.elapsed())
}

#[track_caller]
fn poll(link: &mut MsfsLink, now: f64) -> Vec<SimEvent> {
    let (out, took) = timed(link, now);
    // Generous, because other tests and compilers share this machine; `timing_*` is strict.
    assert!(took < POLL_LIMIT * 10, "poll took {took:?}");
    out
}

fn run(link: &mut MsfsLink, from: f64, to: f64, step: f64) -> Vec<SimEvent> {
    let mut all = Vec::new();
    let mut t = from;
    while t <= to {
        all.extend(poll(link, t));
        t += step;
    }
    all
}

fn connected(fake: &Fake) -> MsfsLink {
    let mut link = fake.link();
    let events = poll(&mut link, 0.0);
    assert!(matches!(events.first(), Some(SimEvent::Connected { .. })));
    poll(&mut link, 0.1);
    link
}

fn aircraft(events: &[SimEvent]) -> Vec<&AircraftState> {
    events
        .iter()
        .filter_map(|e| match e {
            SimEvent::Aircraft(a) => Some(&**a),
            _ => None,
        })
        .collect()
}

fn airports(events: &[SimEvent]) -> Vec<&RawAirport> {
    events
        .iter()
        .filter_map(|e| match e {
            SimEvent::Airport(a) => Some(&**a),
            _ => None,
        })
        .collect()
}

fn disconnects(events: &[SimEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, SimEvent::Disconnected { .. }))
        .count()
}

/// The link still delivers the aircraft after whatever happened.
#[track_caller]
fn still_alive(fake: &Fake, link: &mut MsfsLink, now: f64) {
    for event in ["Pause_EX1=0", "Sim=1"] {
        fake.run(&format!("event {event}"));
    }
    run(link, now, now + 1.0, 0.25);
    fake.run("set PLANE LATITUDE=-33");
    fake.run("tick");
    let events = run(link, now + 2.0, now + 3.0, 0.25);
    let last = aircraft(&events).last().map(|a| a.pos.lat);
    assert_eq!(last, Some(-33.0), "{events:?}");
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * (self.next() as f64 / u64::MAX as f64)
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len() as u64) as usize]
    }
}

// ---------------------------------------------------------------- hostile packets

/// One well formed packet of every kind the client reads, `QUIT` apart.
fn samples() -> Vec<Vec<u8>> {
    let mut all = vec![
        // An exception that is not VERSION_MISMATCH.
        packet(1, &words(&[1, 9, 1])),
        packet(2, &vec![b'A'; 296]),
        packet(4, &words(&[u32::MAX, 4, 0])),
        packet(6, &[words(&[u32::MAX, 7, 0]), vec![b'C'; 264]].concat()),
        packet(15, &[words(&[9, 1, 0]), vec![b'C'; 260]].concat()),
        packet(18, &[words(&[8, 1, 0, 1]), vec![b'Z'; 33]].concat()),
        packet(
            28,
            &[words(&[1000, 2, 0, 0, 1, 0, 1]), vec![1; 200]].concat(),
        ),
        packet(29, &words(&[1000])),
        packet(30, &words(&[1000])),
    ];
    for request in 1..=7u32 {
        all.push(packet(
            8,
            &[words(&[request, 1, request, 0, 1, 1, 0]), vec![1; 700]].concat(),
        ));
    }
    all
}

#[test]
fn truncated_and_lying_packets() {
    let fake = Fake::new("truncated");
    let mut link = connected(&fake);
    link.request_airport("ZZGG");
    fake.run("mute request_facility");
    let mut now = 1.0;
    poll(&mut link, now);
    for whole in samples() {
        for len in (0..whole.len()).step_by(3) {
            let mut cut = whole[..len].to_vec();
            if len >= 4 {
                cut[..4].copy_from_slice(&(len as u32).to_le_bytes());
            }
            fake.raw(&cut);
        }
        for lie in [0u32, 1, 11, 12, whole.len() as u32 + 1, u32::MAX] {
            let mut p = whole.clone();
            p[..4].copy_from_slice(&lie.to_le_bytes());
            fake.raw(&p);
        }
        for _ in 0..8 {
            now += 0.01;
            poll(&mut link, now);
        }
    }
    fake.run("heal");
    assert!(link.stats().discarded > 100);
    still_alive(&fake, &mut link, now + 1.0);
}

#[test]
fn random_packets_with_a_fixed_seed() {
    let fake = Fake::new("random");
    let mut link = connected(&fake);
    fake.run("mute request_facility");
    link.request_airport("ZZGG");
    let mut rng = Rng(0x5EED_1234_ABCD_0001);
    let samples = samples();
    let mut now = 1.0;
    for round in 0..3_000 {
        let mut p = if rng.below(2) == 0 {
            rng.pick(&samples).clone()
        } else {
            let id = rng.below(45) as u32;
            let n = rng.below(400) as usize;
            packet(id, &(0..n).map(|_| rng.next() as u8).collect::<Vec<_>>())
        };
        for _ in 0..rng.below(6) {
            let at = 12 + rng.below((p.len() - 11) as u64) as usize;
            if at + 4 <= p.len() {
                let v = *rng.pick(&[0, 1, 2, 8, 1000, 0x7FFF_FFFF, u32::MAX]);
                p[at..at + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        // QUIT and VERSION_MISMATCH end the connection on purpose.
        let id = u32::from_le_bytes(p[8..12].try_into().unwrap());
        if id == 3 || (id == 1 && p.get(12) == Some(&5)) {
            continue;
        }
        fake.raw(&p);
        if round % 20 == 0 {
            now += 0.05;
            assert_eq!(disconnects(&poll(&mut link, now)), 0, "round {round}");
        }
    }
    poll(&mut link, now + 0.1);
    fake.run("heal");
    still_alive(&fake, &mut link, now + 1.0);
}

#[test]
fn enormous_counts() {
    let fake = Fake::new("counts");
    let mut link = connected(&fake);
    // Airport list: rows, number of packets.
    for (rows, out_of) in [(u32::MAX, 1), (u32::MAX / 33 + 1, 1), (200_001, 1)] {
        fake.raw(&packet(18, &words(&[8, rows, 0, out_of])));
    }
    // Traffic answer that will never complete.
    fake.raw(&packet(
        9,
        &words(&[7, 5, 7, 0, u32::MAX, u32::MAX, u32::MAX]),
    ));
    poll(&mut link, 1.0);
    for code in ["N_TAXI_POINTS", "N_RUNWAYS", "N_APPROACHES", "N_TAXI_NAMES"] {
        fake.run(&format!("announce {code}={}", i32::MAX));
    }
    link.request_airport("ZZGG");
    let events = run(&mut link, 2.0, 40.0, 1.0);
    let a = airports(&events)[0];
    assert!(a.incomplete().contains(&"points"));
    assert_eq!(a.points.len(), 3);
    fake.run("heal");
    still_alive(&fake, &mut link, 50.0);
}

#[test]
fn a_newer_simulator_with_longer_packets() {
    let fake = Fake::new("newer");
    let mut link = connected(&fake);
    // Unknown packet kinds, and known ones with fields added at the end.
    for id in [5, 7, 10, 19, 31, 33, 39, 40, 1000, u32::MAX] {
        fake.raw(&packet(id, &[0xAB; 64]));
    }
    let mut p = packet(4, &words(&[u32::MAX, 4, 1, 99, 99]));
    p[4..8].copy_from_slice(&999u32.to_le_bytes());
    fake.raw(&p);
    let events = poll(&mut link, 1.0);
    assert!(aircraft(&events).last().is_some_and(|a| a.paused));
    assert_eq!(link.stats().discarded, 0);
    still_alive(&fake, &mut link, 2.0);
}

fn airport_row(ident: &str, pad: usize, lat: f64, lon: f64) -> Vec<u8> {
    // `ident[6]` + `region[3]` in MSFS 2020; MSFS 2024 documents `ident[9]`.
    let mut row = ident.as_bytes().to_vec();
    row.resize(6 + pad, 0);
    row.extend(b"ZZ\0");
    for v in [lat, lon, 100.0] {
        row.extend(f64::to_le_bytes(v));
    }
    row
}

#[test]
#[ignore = "BUG: the airport row size is assumed to be 33 bytes; longer rows give airports at garbage positions"]
fn a_longer_airport_row_is_read_or_refused() {
    let fake = Fake::new("row36");
    let mut link = fake.link();
    fake.run("mute request_list");
    poll(&mut link, 0.0);
    let rows: Vec<u8> = ["ZZAA", "ZZBB", "ZZCC"]
        .iter()
        .flat_map(|i| airport_row(i, 3, -30.0, -20.0))
        .collect();
    fake.raw(&packet(18, &[words(&[8, 3, 0, 1]), rows].concat()));
    for e in poll(&mut link, 1.0) {
        if let SimEvent::AirportList(list) = e {
            for a in list {
                assert_eq!((a.pos.lat, a.pos.lon), (-30.0, -20.0), "{}", a.icao);
            }
        }
    }
}

#[test]
fn packets_out_of_order_and_repeated() {
    let fake = Fake::new("order");
    let mut link = fake.link();
    // Everything before OPEN.
    fake.run("mute open");
    assert_eq!(poll(&mut link, 0.0), []);
    for p in samples() {
        if p[8] != 2 {
            fake.raw(&p);
        }
    }
    let early = poll(&mut link, 1.0);
    assert!(
        !early
            .iter()
            .any(|e| matches!(e, SimEvent::Connected { .. }))
    );
    // OPEN three times registers only once.
    let mut open = vec![0; 296];
    open[..4].copy_from_slice(b"Sim\0");
    for _ in 0..3 {
        fake.raw(&packet(2, &open));
    }
    let events = poll(&mut link, 2.0);
    let count = events
        .iter()
        .filter(|e| matches!(e, SimEvent::Connected { .. }))
        .count();
    assert_eq!(count, 1);
    assert_eq!(fake.lines("data 1 period=4"), 1);

    // END of a request that was never made, and data for it.
    link.request_airport("ZZAA");
    fake.run("mute request_facility");
    poll(&mut link, 3.0);
    for request in [0, 999, 5000, u32::MAX] {
        fake.raw(&packet(29, &words(&[request])));
        fake.raw(&packet(
            28,
            &[words(&[request, 2, 0, 0, 1, 0, 1]), vec![1; 200]].concat(),
        ));
    }
    let events = poll(&mut link, 4.0);
    assert!(airports(&events).is_empty());
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, SimEvent::AirportMissing(_)))
    );
    fake.run("heal");
    still_alive(&fake, &mut link, 5.0);
}

#[test]
#[ignore = "BUG: a repeated packet of the airport list counts as the missing one and the list is cut short"]
fn a_repeated_list_packet_does_not_cut_the_list() {
    let fake = Fake::new("repeat");
    let mut link = fake.link();
    fake.run("mute request_list");
    poll(&mut link, 0.0);
    let part = |n: u32, icao| {
        packet(
            18,
            &[words(&[8, 1, n, 2]), airport_row(icao, 0, -30.0, -20.0)].concat(),
        )
    };
    for p in [part(0, "ZZAA"), part(0, "ZZAA"), part(1, "ZZBB")] {
        fake.raw(&p);
    }
    let events = poll(&mut link, 1.0);
    let list = events.iter().find_map(|e| match e {
        SimEvent::AirportList(l) => Some(l),
        _ => None,
    });
    assert_eq!(list.map(Vec::len), Some(2));
}

// ---------------------------------------------------------------- refusals

const FUNCTIONS: [&str; 10] = [
    "add_datum",
    "add_facility",
    "map_event",
    "subscribe",
    "request_data",
    "request_state",
    "request_list",
    "request_around",
    "request_facility",
    "transmit",
];

fn approve(cmd: SimCommand) -> ApprovedCommand {
    let grounded = GroundedValues {
        transponder: true,
        ..GroundedValues::default()
    };
    let by = RequestedBy::User;
    let mut guard = Guard::new(0);
    match guard.request(CommandRequest { by, cmd }, &grounded, 0.0, &mut |_| true) {
        Decision::Approved(a) => a,
        other => panic!("{other:?}"),
    }
}

#[test]
fn exceptions_for_every_request() {
    for function in FUNCTIONS {
        for code in [1, 3, 7, 28, 1_000_000] {
            let fake = Fake::new(&format!("except-{function}-{code}"));
            fake.run(&format!("except {function}={code}"));
            let mut link = fake.link();
            link.request_airport("ZZAA");
            let mut events = run(&mut link, 0.0, 3.0, 0.5);
            let _ = link.execute(&approve(SimCommand::Ident));
            fake.run("tick");
            events.extend(run(&mut link, 4.0, 200.0, 4.0));
            assert_eq!(disconnects(&events), 0, "{function} {code}");
            assert!(link.stats().exceptions > 0, "{function} {code}");
            // Whatever was refused, the airport is answered one way or the other.
            let answered = events
                .iter()
                .any(|e| matches!(e, SimEvent::Airport(_) | SimEvent::AirportMissing(_)));
            assert!(answered, "{function} {code}");
        }
    }
}

#[test]
fn every_call_failing() {
    for function in FUNCTIONS {
        let fake = Fake::new(&format!("fail-{function}"));
        fake.run(&format!("fail {function}"));
        let mut link = fake.link();
        link.request_airport("ZZAA");
        run(&mut link, 0.0, 3.0, 0.5);
        let _ = link.execute(&approve(SimCommand::Ident));
        run(&mut link, 4.0, 60.0, 1.0);
        fake.run("heal");
        run(&mut link, 61.0, 90.0, 1.0);
        fake.run("tick");
        let events = run(&mut link, 91.0, 93.0, 0.5);
        assert!(!aircraft(&events).is_empty(), "{function}");
    }
}

#[test]
fn version_mismatch_and_msfs_2024_stop_for_good() {
    for script in ["except request_list=5", "text APP=53756e5269736500"] {
        let fake = Fake::new(&format!("fatal-{}", &script[..4]));
        fake.run(script);
        let mut link = fake.link();
        let events = run(&mut link, 0.0, 60.0, 1.0);
        assert_eq!(disconnects(&events), 1, "{script}");
        assert_eq!(fake.lines("open"), 1, "{script}");
        assert!(link.execute(&approve(SimCommand::Ident)).is_err());
    }
}

/// A refused command is only counted: `execute` cannot know, the exception comes later.
#[test]
fn a_command_refused_by_the_simulator_is_counted() {
    let fake = Fake::new("refused");
    let mut link = connected(&fake);
    fake.run("except transmit=7");
    assert_eq!(link.execute(&approve(SimCommand::Ident)), Ok(()));
    assert_eq!(disconnects(&poll(&mut link, 1.0)), 0);
    assert_eq!(link.stats().last_exception, Some((7, 1)));
    fake.run("heal");
    fake.run("fail transmit");
    assert!(link.execute(&approve(SimCommand::Ident)).is_err());
}

#[test]
#[ignore = "BUG: one unrecognised variable name silences its whole group, without any message"]
fn an_unknown_variable_does_not_silence_its_group() {
    let mut silent = Vec::new();
    for (i, name) in [
        "SIM ON GROUND",
        "GPS GROUND TRUE TRACK",
        "TOTAL WEIGHT",
        "COM VOLUME",
        "COM SPACING MODE:3",
    ]
    .iter()
    .enumerate()
    {
        let fake = Fake::new(&format!("reject{i}"));
        fake.run(&format!("reject {name}"));
        let mut link = fake.link();
        let mut events = run(&mut link, 0.0, 1.0, 0.25);
        fake.run("tick");
        events.extend(run(&mut link, 2.0, 3.0, 0.25));
        assert!(link.stats().exceptions > 0);
        let plane = !aircraft(&events).is_empty();
        let radios = events.iter().any(|e| matches!(e, SimEvent::Radios(_)));
        if !(plane && radios) {
            silent.push(format!("{name}: aircraft={plane} radios={radios}"));
        }
    }
    assert!(silent.is_empty(), "{silent:?}");
}

// ---------------------------------------------------------------- airports and texts

#[test]
fn airport_without_runway_or_frequency() {
    let fake = Fake::new("bare");
    let mut link = connected(&fake);
    for node in [
        "RUNWAY",
        "START",
        "FREQUENCY",
        "TAXI_POINT",
        "TAXI_PARKING",
        "TAXI_PATH",
        "TAXI_NAME",
        "APPROACH",
        "DEPARTURE",
        "ARRIVAL",
    ] {
        fake.run(&format!("rows {node}=0"));
    }
    link.request_airport("ZZGG");
    let events = run(&mut link, 1.0, 5.0, 0.5);
    let a = airports(&events)[0];
    assert!(a.runways.is_empty() && a.freqs.is_empty() && a.points.is_empty());
    assert!(a.incomplete().is_empty());
    assert_eq!(fake.lines("airport ZZGG"), 1);
}

#[test]
fn airport_with_5000_taxi_points() {
    let fake = Fake::new("big");
    let mut link = connected(&fake);
    for rows in ["TAXI_POINT=5000", "TAXI_PATH=5000", "TAXI_PARKING=600"] {
        fake.run(&format!("rows {rows}"));
    }
    link.request_airport("ZZGG");
    let (mut events, mut worst) = (Vec::new(), Duration::ZERO);
    for t in 1..200 {
        let (e, took) = timed(&mut link, f64::from(t) * 0.05);
        worst = worst.max(took);
        events.extend(e);
    }
    let a = airports(&events)[0];
    assert_eq!(
        (a.points.len(), a.paths.len(), a.parkings.len()),
        (5000, 5000, 600)
    );
    assert!(a.incomplete().is_empty());
    println!("worst poll with 5000 points: {worst:?}");
    assert!(worst < POLL_LIMIT * 5, "{worst:?}");
}

#[test]
fn more_rows_than_the_index_limit() {
    let fake = Fake::new("huge");
    let mut link = connected(&fake);
    fake.run("rows TAXI_POINT=25000");
    link.request_airport("ZZGG");
    let events = run(&mut link, 1.0, 30.0, 0.1);
    assert_eq!(airports(&events)[0].points.len(), 20_000);
}

#[test]
fn silent_facility_requests_time_out() {
    let fake = Fake::new("timeout");
    let mut link = connected(&fake);
    fake.run("mute request_facility");
    link.request_airport("ZZAA");
    link.request_airport("ZZBB");
    let events = run(&mut link, 1.0, 60.0, 1.0);
    let missing = events
        .iter()
        .filter(|e| matches!(e, SimEvent::AirportMissing(_)))
        .count();
    assert_eq!(missing, 2);
}

#[test]
fn texts_without_terminator_and_with_accents() {
    let fake = Fake::new("text");
    let mut link = fake.link();
    // 130 bytes without NUL; Latin-1 and UTF-8 accents; UTF-8 cut in the middle.
    fake.run(&format!("text TITLE={}", "41".repeat(130)));
    fake.run(&format!("text ATC ID={}", hex(&[b'S', 0xE3, b'o', 0])));
    fake.run(&format!(
        "text ATC AIRLINE={}",
        hex("São João\0".as_bytes())
    ));
    fake.run(&format!("text ATC FLIGHT NUMBER={}", "c3".repeat(32)));
    fake.run(&format!("text ATC MODEL={}", hex(b"AC_MODEL")));
    fake.run(&format!("text AIRPORT.NAME64={}", "e9".repeat(64)));
    fake.run(&format!(
        "text FREQUENCY.NAME={}",
        hex("Torre São\0".as_bytes())
    ));
    fake.run(&format!("text TAXI_NAME.NAME={}", "5a".repeat(40)));
    fake.run(&format!("text APP={}", "4b".repeat(256)));
    let mut events = run(&mut link, 0.0, 1.0, 0.25);
    fake.run("tick");
    events.extend(run(&mut link, 2.0, 3.0, 0.25));
    link.request_airport("ZZAA");
    link.request_airport("São");
    events.extend(run(&mut link, 4.0, 8.0, 0.25));

    let ident = &aircraft(&events).last().unwrap().ident;
    assert_eq!(ident.title, "A".repeat(128));
    assert_eq!(ident.atc_id, "São");
    assert_eq!(ident.airline, "São João");
    let a = airports(&events)[0];
    assert_eq!(a.name, "é".repeat(64));
    assert_eq!(a.freqs[0].name, "Torre São");
    assert_eq!(a.names[0], "Z".repeat(32));
    assert!(events.contains(&SimEvent::AirportMissing("São".into())));
}

#[test]
fn flight_plan_in_a_folder_with_accents() {
    let fake = Fake::new("accent-plan");
    let dir = fake.dir.join("Usuário João");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("São Paulo.PLN");
    fs::write(
        &file,
        "<FlightPlan.FlightPlan><DepartureID>ZZAA</DepartureID></FlightPlan.FlightPlan>",
    )
    .unwrap();
    fake.run(&format!("plan {}", file.display()));
    let mut link = fake.link();
    let events = run(&mut link, 0.0, 1.0, 0.5);
    let plan = events.iter().any(|e| matches!(e, SimEvent::Plan(_)));
    assert!(plan, "{:?}", link.stats().last_plan_error);
}

// ---------------------------------------------------------------- numbers

const VARIABLES: [&str; 33] = [
    "PLANE LATITUDE",
    "PLANE LONGITUDE",
    "PLANE ALT ABOVE GROUND",
    "GROUND VELOCITY",
    "PLANE HEADING DEGREES TRUE",
    "SIM ON GROUND",
    "PLANE ALTITUDE",
    "INDICATED ALTITUDE",
    "AIRSPEED INDICATED",
    "VERTICAL SPEED",
    "PLANE HEADING DEGREES MAGNETIC",
    "GPS GROUND TRUE TRACK",
    "BRAKE PARKING POSITION",
    "NUMBER OF ENGINES",
    "ENG COMBUSTION:1",
    "TOTAL WEIGHT",
    "AMBIENT WIND VELOCITY",
    "AMBIENT WIND DIRECTION",
    "SEA LEVEL PRESSURE",
    "AMBIENT TEMPERATURE",
    "AMBIENT VISIBILITY",
    "AMBIENT PRECIP STATE",
    "COM AVAILABLE:1",
    "COM STATUS:1",
    "COM ACTIVE FREQUENCY:1",
    "COM STANDBY FREQUENCY:1",
    "COM RECEIVE:1",
    "COM SPACING MODE:1",
    "PILOT TRANSMITTER TYPE",
    "COM VOLUME",
    "TRANSPONDER AVAILABLE",
    "TRANSPONDER CODE:1",
    "COM AVAILABLE:3",
];

fn assert_finite(events: &[SimEvent]) {
    for a in aircraft(events) {
        let n = [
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
        ];
        assert!(n.iter().all(|v| v.is_finite()), "{a:?}");
        assert!(a.pos.lat.abs() <= 90.0 && a.pos.lon.abs() <= 180.0);
        assert!(
            [a.hdg_true, a.hdg_mag, a.track_true]
                .iter()
                .all(|h| (0.0..360.0).contains(h))
        );
        let e = &a.env;
        let opt = [
            e.wind_kt,
            e.wind_dir_true,
            e.qnh_hpa,
            e.temp_c,
            e.visibility_m,
            a.weight_lb,
        ];
        assert!(opt.iter().flatten().all(|v| v.is_finite()), "{a:?}");
    }
    for e in events {
        match e {
            SimEvent::Radios(r) => {
                assert!(r.transmitter.is_none_or(|t| (1..=3).contains(&t)));
                assert!(
                    r.com
                        .iter()
                        .all(|c| c.volume.is_none_or(|v| (0.0..=1.0).contains(&v)))
                );
            }
            SimEvent::Traffic(t) => {
                assert!(
                    t.iter()
                        .all(|t| t.alt_ft.is_finite() && t.gs_kt.is_finite())
                );
            }
            _ => {}
        }
    }
}

#[test]
fn nan_and_absurd_values_in_every_variable() {
    let fake = Fake::new("numbers");
    let mut link = connected(&fake);
    let mut now = 1.0;
    for name in VARIABLES {
        for value in [
            "NaN", "inf", "-inf", "1e300", "-1e300", "-1", "65536", "5e-324",
        ] {
            // Panics today: see `an_absurd_transmitter_does_not_panic`.
            if name == "PILOT TRANSMITTER TYPE" && ["1e300", "65536", "inf"].contains(&value) {
                continue;
            }
            fake.run(&format!("set {name}={value}"));
            fake.run("tick");
            now += 4.0;
            assert_finite(&poll(&mut link, now));
        }
        // Back to something sensible.
        let ok = match name {
            "PLANE LATITUDE" => -30,
            "PLANE LONGITUDE" => -20,
            _ => 1,
        };
        fake.run(&format!("set {name}={ok}"));
    }
    assert_eq!(link.stats().exceptions, 0);
    still_alive(&fake, &mut link, now + 1.0);
}

#[test]
#[ignore = "BUG: PILOT TRANSMITTER TYPE of 255 or more overflows `as u8 + 1` (data.rs): panic in debug"]
fn an_absurd_transmitter_does_not_panic() {
    let fake = Fake::new("transmitter");
    let mut link = connected(&fake);
    fake.run("set PILOT TRANSMITTER TYPE=65536");
    fake.run("tick");
    poll(&mut link, 1.0);
}

#[test]
#[ignore = "BUG: absurd but finite altitudes, speeds and frequencies are passed on as real"]
fn absurd_numbers_are_not_passed_on() {
    let fake = Fake::new("absurd");
    let mut link = connected(&fake);
    for name in ["PLANE ALTITUDE", "GROUND VELOCITY", "VERTICAL SPEED"] {
        fake.run(&format!("set {name}=1e300"));
    }
    fake.run("set COM ACTIVE FREQUENCY:1=1e300");
    fake.run("tick");
    let events = run(&mut link, 1.0, 2.0, 0.5);
    for a in aircraft(&events) {
        assert!(a.alt_msl_ft.abs() < 1e6 && a.gs_kt.abs() < 1e5 && a.vs_fpm.abs() < 1e6);
    }
    for e in &events {
        if let SimEvent::Radios(r) = e {
            assert!(r.com[0].active < 200_000_000, "{}", r.com[0].active);
        }
    }
}

// ---------------------------------------------------------------- states

/// Brings a new link to the named state.
fn in_state(state: &str, fake: &Fake) -> (MsfsLink, Vec<SimEvent>) {
    fake.run("heal");
    match state {
        "no answer yet" => fake.run("mute open"),
        "list pending" => fake.run("mute request_list"),
        "reading an airport" => fake.run("mute request_facility"),
        _ => {}
    }
    let mut link = fake.link();
    let mut events = poll(&mut link, 0.0);
    match state {
        "paused" => fake.run("event Pause_EX1=1"),
        "active pause" => fake.run("event Pause_EX1=4"),
        "menu" => fake.run("event Sim=0"),
        "reading an airport" => link.request_airport("ZZAA"),
        "airborne" => {
            fake.run("set SIM ON GROUND=0");
            fake.run("set PLANE ALT ABOVE GROUND=9000");
            fake.run("tick");
        }
        _ => {}
    }
    events.extend(run(&mut link, 1.0, 2.0, 0.5));
    (link, events)
}

#[test]
fn losing_the_simulator_in_every_state() {
    const STATES: [&str; 8] = [
        "idle",
        "no answer yet",
        "list pending",
        "reading an airport",
        "paused",
        "active pause",
        "menu",
        "airborne",
    ];
    for (i, state) in STATES.iter().enumerate() {
        for (j, loss) in ["quit", "drop", "fail *"].iter().enumerate() {
            let fake = Fake::new(&format!("loss{i}{j}"));
            let (mut link, _) = in_state(state, &fake);
            fake.run(loss);
            // A failing pipe is only noticed by the probe, after 15 s of silence.
            let mut events = poll(&mut link, 3.0);
            if *loss != "fail *" {
                fake.run("heal");
            }
            events.extend(run(&mut link, 3.5, 30.0, 0.5));
            let want = usize::from(*state != "no answer yet");
            assert_eq!(disconnects(&events), want, "{state}, {loss}: {events:?}");
            // The simulator comes back.
            fake.run("heal");
            fake.run("set SIM ON GROUND=1");
            events.extend(run(&mut link, 40.0, 75.0, 0.5));
            fake.run("tick");
            events.extend(run(&mut link, 76.0, 90.0, 0.5));
            assert!(!aircraft(&events).is_empty(), "{state}, {loss}");
            assert!(!aircraft(&events).last().unwrap().paused, "{state}, {loss}");
            if *state == "reading an airport" && *loss != "fail *" {
                assert_eq!(airports(&events).len(), 1, "{state}, {loss}");
            }
        }
    }
}

#[test]
fn fifty_reconnections_do_not_leak() {
    let fake = Fake::new("leak");
    let mut link = fake.link();
    let mut now = 0.0;
    let mut cycle = |link: &mut MsfsLink, fake: &Fake| {
        link.request_airport("ZZAA");
        for _ in 0..12 {
            now += 0.5;
            fake.run("tick");
            drop(poll(link, now));
        }
        fake.run("quit");
        now += 0.5;
        assert_eq!(disconnects(&poll(link, now)), 1);
        now += 5.0;
    };
    for _ in 0..5 {
        cycle(&mut link, &fake);
    }
    let before = LIVE.with(Cell::get);
    for _ in 0..50 {
        cycle(&mut link, &fake);
    }
    let grown = LIVE.with(Cell::get) - before;
    println!("heap growth after 50 reconnections: {grown} bytes");
    assert!(grown < 64 * 1024, "{grown} bytes");
    let lines = |w: &str| fake.log().lines().filter(|l| *l == w).count();
    assert_eq!((lines("open"), lines("close")), (55, 55));
    drop(link);
}

#[test]
fn pause_menu_and_flight_changes() {
    let fake = Fake::new("flight");
    let mut link = connected(&fake);
    let mut now = 1.0;
    let mut rng = Rng(77);
    let events = [
        "Pause_EX1=1",
        "Pause_EX1=0",
        "Pause_EX1=4",
        "Pause_EX1=8",
        "Pause_EX1=4294967295",
        "Sim=0",
        "Sim=1",
        "SimStart=0",
        "SimStop=0",
        "1sec=0",
        "Crashed=0",
    ];
    for _ in 0..400 {
        match rng.below(14) {
            0 => fake.run("file FlightLoaded=C:\\x.flt"),
            1 => fake.run("file AircraftLoaded=C:\\x.air"),
            2 => fake.run("file FlightPlanActivated="),
            _ => fake.run(&format!("event {}", rng.pick(&events))),
        }
        now += 0.2;
        assert_eq!(disconnects(&poll(&mut link, now)), 0);
    }
    for (event, refused) in [("Pause_EX1=8", true), ("Sim=0", true)] {
        fake.run("event Pause_EX1=0");
        fake.run("event Sim=1");
        fake.run(&format!("event {event}"));
        now += 1.0;
        poll(&mut link, now);
        assert_eq!(link.execute(&approve(SimCommand::Ident)).is_err(), refused);
        let asked = fake.lines("around");
        run(&mut link, now + 1.0, now + 20.0, 1.0);
        assert_eq!(fake.lines("around"), asked, "no traffic while {event}");
        now += 21.0;
    }
    still_alive(&fake, &mut link, now + 1.0);
}

// ---------------------------------------------------------------- timing

#[test]
#[ignore = "BUG: a 2 MB plan keeps one poll over 100 ms (about 230 ms in release); run alone, --test-threads=1"]
fn timing_of_one_poll() {
    let fake = Fake::new("timing");
    let mut link = fake.link();
    let (_, open) = timed(&mut link, 0.0);
    let mut worst = vec![("connect", open)];
    // A flood of packets.
    for _ in 0..20_000 {
        fake.run("event 1sec=0");
    }
    worst.push(("flood", timed(&mut link, 1.0).1));
    // The whole world's airports.
    let fake = Fake::new("timing-list");
    fake.run("mute request_list");
    let mut link = connected(&fake);
    let rows: Vec<u8> = (0..20_000)
        .flat_map(|i| airport_row(&format!("A{i:04}"), 0, -30.0, -20.0))
        .collect();
    for n in 0..2 {
        fake.raw(&packet(
            18,
            &[words(&[8, 20_000, n, 2]), rows.clone()].concat(),
        ));
    }
    worst.push(("40000 airports", timed(&mut link, 2.0).1));
    // The largest plan accepted.
    let file = fake.dir.join("big.pln");
    let mut xml = String::from("<FlightPlan.FlightPlan>");
    while xml.len() < MAX_PLN_BYTES - 100 {
        xml.push_str("<ATCWaypoint id=\"a\"/>");
    }
    xml.push_str("</FlightPlan.FlightPlan>");
    fs::write(&file, xml).unwrap();
    fake.run(&format!("file FlightPlanActivated={}", file.display()));
    worst.push(("2 MB plan", timed(&mut link, 3.0).1));
    println!("{worst:?}");
    for (what, took) in worst {
        assert!(took < POLL_LIMIT, "{what}: {took:?}");
    }
}

// ---------------------------------------------------------------- the DLL itself

fn refused_dll(path: &Path) -> String {
    MsfsLink::open(Some(path)).err().expect("loaded")
}

#[test]
fn missing_corrupt_and_incomplete_dlls() {
    let dir = scratch("dlls");
    let good = fs::read(build()).unwrap();
    let file = dir.join("SimConnect.dll");

    // A folder is not the DLL.
    fs::create_dir_all(dir.join("folder").join("SimConnect.dll")).unwrap();
    for path in [
        dir.join("nothing.dll"),
        dir.join("folder").join("SimConnect.dll"),
    ] {
        // A developer machine may have the SDK installed.
        if env::var_os("MSFS_SDK").is_none() {
            assert!(refused_dll(&path).contains("não encontrada"));
        }
    }
    for bytes in [
        Vec::new(),
        b"MZ".to_vec(),
        vec![0xCC; 100_000],
        good[..1024].to_vec(),
        good[..good.len() / 2].to_vec(),
    ] {
        fs::write(&file, &bytes).unwrap();
        let e = refused_dll(&file);
        assert!(
            e.contains("não foi possível carregar"),
            "{}: {e}",
            bytes.len()
        );
    }
    // Without one of the functions.
    let name = b"SimConnect_TransmitClientEvent\0";
    let mut patched = good.clone();
    let mut found = 0;
    for i in 0..patched.len() - name.len() {
        if &patched[i..i + name.len()] == name {
            patched[i + name.len() - 2] = b'u';
            found += 1;
        }
    }
    assert!(found > 0);
    fs::write(&file, patched).unwrap();
    let e = refused_dll(&file);
    assert!(
        e.contains("não tem a função SimConnect_TransmitClientEvent"),
        "{e}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[cfg(all(windows, target_pointer_width = "64"))]
#[test]
fn a_32_bit_dll_is_explained() {
    let root = env::var_os("SystemRoot").unwrap();
    let dir = scratch("dll32");
    let file = dir.join("SimConnect.dll");
    fs::copy(Path::new(&root).join("SysWOW64").join("version.dll"), &file).unwrap();
    let e = refused_dll(&file);
    assert!(e.contains("não foi possível carregar"), "{e}");
    let _ = fs::remove_dir_all(dir);
}

// ---------------------------------------------------------------- .PLN files

fn plan(body: &str) -> String {
    format!("<FlightPlan.FlightPlan>{body}</FlightPlan.FlightPlan>")
}

#[test]
fn empty_truncated_and_huge_plans() {
    assert!(parse_pln(b"").is_err());
    assert!(parse_pln(&[0; 1000]).is_err());
    let good = plan(
        "<FPType>IFR</FPType><DepartureID>ZZAA</DepartureID>\
         <ATCWaypoint id=\"São\"><WorldPosition>S30° 0' 0\",W20° 0' 0\"</WorldPosition></ATCWaypoint>",
    );
    for end in 0..good.len() {
        assert!(parse_pln(&good.as_bytes()[..end]).is_err(), "{end}");
    }
    assert!(parse_pln(&vec![b'<'; 50 << 20]).is_err());

    // A 50 MB file named by the simulator does not hold the caller.
    let fake = Fake::new("plan50");
    let file = fake.dir.join("big.pln");
    let mut bytes = plan("").into_bytes();
    bytes.resize(50 << 20, b' ');
    fs::write(&file, bytes).unwrap();
    let mut link = connected(&fake);
    fake.run(&format!("file FlightPlanActivated={}", file.display()));
    let (events, took) = timed(&mut link, 1.0);
    println!("50 MB plan refused in {took:?}");
    assert!(took < POLL_LIMIT * 10);
    assert!(!events.iter().any(|e| matches!(e, SimEvent::Plan(_))));
    assert!(link.stats().last_plan_error.is_some());
}

#[test]
fn malicious_xml() {
    let laughs = "<?xml version=\"1.0\"?><!DOCTYPE l [<!ENTITY a \"aaaaaaaaaa\">\
        <!ENTITY b \"&a;&a;&a;&a;&a;&a;&a;&a;\"><!ENTITY x SYSTEM \"file:///c:/windows/win.ini\">]>";
    let text = laughs.to_owned()
        + &plan("<DepartureID>&x;</DepartureID><ATCWaypoint id=\"&b;\"></ATCWaypoint>");
    let p = parse_pln(text.as_bytes()).unwrap();
    assert_eq!(p.origin, None);
    assert_eq!(p.waypoints[0].id, "&b;");

    // Shapes that could make a scanner quadratic or recurse.
    for piece in [
        "<ATCWaypoint>",
        "<ATCWaypoint",
        "<ATCWaypointX ",
        "<ATCWaypoint/>",
        "<ATCWaypoint id=\"a\"/>",
        "<!--",
        "&amp;",
        "<DepartureID",
    ] {
        let text = plan(&piece.repeat(1_000_000 / piece.len()));
        let start = Instant::now();
        let r = parse_pln(text.as_bytes());
        let took = start.elapsed();
        assert!(took < Duration::from_secs(3), "{piece}: {took:?}");
        if let Ok(p) = r {
            assert!(p.waypoints.iter().all(|w| w.id.chars().count() <= 64));
        }
    }
    let long = plan(&format!(
        "<ATCWaypoint id=\"{}\"></ATCWaypoint>",
        "é".repeat(10_000)
    ));
    let p = parse_pln(long.as_bytes()).unwrap();
    assert_eq!(p.waypoints[0].id, "é".repeat(64));
}

fn position_of(text: &str) -> Option<LatLon> {
    let body = format!("<ATCWaypoint id=\"w\"><WorldPosition>{text}</WorldPosition></ATCWaypoint>");
    parse_pln(plan(&body).as_bytes()).unwrap().waypoints[0].pos
}

#[test]
fn every_coordinate_format() {
    let near = |text: &str, lat: f64, lon: f64| {
        let p = position_of(text).unwrap_or_else(|| panic!("{text}"));
        assert!(
            (p.lat - lat).abs() < 1e-4 && (p.lon - lon).abs() < 1e-4,
            "{text}: {p:?}"
        );
    };
    near(
        "N53° 53' 55.87\",W166° 32' 40.78\",+000000.00",
        53.89885,
        -166.544661,
    );
    near(
        "S23° 26' 6.00\",W46° 28' 23.00\",+002459.00",
        -23.435,
        -46.473056,
    );
    near("N0° 0' 0.00\",E0° 0' 0.00\"", 0.0, 0.0);
    near("N90° 0' 0.00\",E180° 0' 0.00\"", 90.0, 180.0);
    // Variations written by planners: other degree signs, decimals, entities, no seconds.
    near("N53* 30' 0\",E10* 15' 0\"", 53.5, 10.25);
    near("N53.5,E10.25", 53.5, 10.25);
    near("N53° 30.0',E10° 15.0'", 53.5, 10.25);
    near("N53 30 0, E10 15 0", 53.5, 10.25);
    near("N53° 30&apos; 0&quot;,E10° 15&apos; 0&quot;", 53.5, 10.25);
    near(" N53°30'0\" , E10°15'0\" ", 53.5, 10.25);
    for bad in [
        "",
        "N",
        "N,E",
        "53.5,10.25",
        "N91° 0' 0\",E0° 0' 0\"",
        "N0° 61' 0\",E0° 0' 0\"",
        "N0° 0' 0\",E181° 0' 0\"",
        "NaN,NaN",
        "N1.2.3,E0",
        "Ñ53° 0' 0\",E0° 0' 0\"",
    ] {
        assert_eq!(position_of(bad), None, "{bad}");
    }
    assert_eq!(position_of(&format!("N{},E0", "9".repeat(60))), None);
    // ANSI degree sign instead of UTF-8, as old tools write it.
    let mut bytes = plan("<ATCWaypoint id=\"w\"><WorldPosition>N53X 30' 0\",E10X 15' 0\"</WorldPosition></ATCWaypoint>").into_bytes();
    for b in &mut bytes {
        if *b == b'X' {
            *b = 0xB0;
        }
    }
    let p = parse_pln(&bytes).unwrap().waypoints[0].pos.unwrap();
    assert_eq!((p.lat, p.lon), (53.5, 10.25));
}

#[test]
fn plans_without_airports_and_with_accents() {
    let p = parse_pln(plan("<FPType>VFR</FPType><Title>São João</Title>").as_bytes()).unwrap();
    assert_eq!((p.origin, p.destination, p.cruise_ft), (None, None, None));
    assert!(p.waypoints.is_empty());
    let text = plan(
        "<DepartureID> zzaa </DepartureID><DestinationID>SÃO1</DestinationID>\
         <CruisingAlt>1e99</CruisingAlt><ATCWaypoint id=\"Praça da Sé\"></ATCWaypoint>",
    );
    let p = parse_pln(text.as_bytes()).unwrap();
    assert_eq!(p.origin.as_deref(), Some("ZZAA"));
    assert_eq!((p.destination, p.cruise_ft), (None, None));
    assert_eq!(p.waypoints[0].id, "Praça da Sé");
    for alt in ["NaN", "inf", "-5", "0", "", "35000ft"] {
        let p = parse_pln(plan(&format!("<CruisingAlt>{alt}</CruisingAlt>")).as_bytes()).unwrap();
        assert_eq!(p.cruise_ft, None, "{alt}");
    }
}

// ---------------------------------------------------------------- demonstration simulator

/// Lowest and highest field elevation of the demonstration, from its own airport list.
struct Demo {
    sim: DemoSim,
    now: f64,
    fields: Vec<(LatLon, f64)>,
    last: AircraftState,
    /// The next sample may be anywhere (teleport or reconnection).
    jumped: bool,
}

impl Demo {
    fn new(seed: u64) -> Demo {
        let mut sim = DemoSim::new(seed);
        let mut out = Vec::new();
        sim.poll(0.0, &mut out);
        let fields = out
            .iter()
            .find_map(|e| match e {
                SimEvent::AirportList(l) => Some(l.iter().map(|a| (a.pos, a.elev_ft)).collect()),
                _ => None,
            })
            .unwrap();
        let last = aircraft(&out)[0].clone();
        Demo {
            sim,
            now: 0.0,
            fields,
            last,
            jumped: false,
        }
    }

    #[track_caller]
    fn run(&mut self, seconds: f64, note: &str) {
        let end = self.now + seconds;
        while self.now < end {
            self.now += 0.2;
            let mut out = Vec::new();
            self.sim.poll(self.now, &mut out);
            for a in aircraft(&out) {
                self.check(a, note);
                self.last = a.clone();
            }
            assert_finite(&out);
        }
    }

    #[track_caller]
    fn check(&mut self, a: &AircraftState, note: &str) {
        let low = self.fields.iter().map(|f| f.1).fold(f64::MAX, f64::min);
        assert!(a.alt_msl_ft >= low - 1.0, "below the ground: {note} {a:?}");
        assert!(
            a.alt_agl_ft >= 0.0 && (0.0..400.0).contains(&a.gs_kt),
            "{note} {a:?}"
        );
        assert!(
            (0.0..400.0).contains(&a.ias_kt) && a.vs_fpm.abs() <= 3000.0,
            "{note} {a:?}"
        );
        if a.on_ground {
            assert!(a.alt_agl_ft < 1.0 && a.gs_kt < 200.0, "{note} {a:?}");
        }
        if !std::mem::take(&mut self.jumped) {
            let moved = atc_contracts::geo::distance_nm(self.last.pos, a.pos) * 1852.0;
            assert!(moved < 60.0, "jumped {moved} m: {note} {a:?}");
        }
    }

    fn obey(&mut self, order: DemoOrder) {
        self.sim.obey(order);
    }

    fn inject(&mut self, fault: Fault) {
        self.jumped |= matches!(fault, Fault::Teleport(..) | Fault::Reconnect);
        self.sim.inject(fault);
    }
}

fn faults(at: LatLon) -> Vec<Fault> {
    vec![
        Fault::Disconnect,
        Fault::Reconnect,
        Fault::Teleport(at, 3000.0),
        Fault::Teleport(at, -1e9),
        Fault::Teleport(
            LatLon {
                lat: f64::NAN,
                lon: f64::INFINITY,
            },
            f64::NAN,
        ),
        Fault::RunwayBlocked(Some(("ZZAA".into(), "09".into()))),
        Fault::RunwayBlocked(Some(("????".into(), "99Z".into()))),
        Fault::RunwayBlocked(None),
        Fault::RadioFailure,
        Fault::Squawk(u16::MAX),
        Fault::AltitudeBust(1500.0),
        Fault::AltitudeBust(f64::NAN),
    ]
}

fn runway_order(kind: u64, icao: &str, runway: &str) -> DemoOrder {
    let (icao, runway) = (icao.to_owned(), runway.to_owned());
    match kind {
        0 => DemoOrder::LineUp { icao, runway },
        1 => DemoOrder::Takeoff { icao, runway },
        _ => DemoOrder::Approach { icao, runway },
    }
}

/// Orders that bring a fresh demo to the phase.
fn to_phase(phase: &str, d: &mut Demo) {
    let home = d.fields[0].0;
    let away = d.fields[1].0;
    match phase {
        "parked" => {}
        "pushing" => d.obey(DemoOrder::Pushback {
            facing_true: 90.0,
            points: vec![offset(home, 180.0, 0.1)],
        }),
        "taxiing" => d.obey(DemoOrder::Taxi(vec![offset(home, 90.0, 0.5)])),
        "take-off roll" | "climbing" => {
            d.inject(Fault::Teleport(home, 0.0));
            for runway in ["09", "27"] {
                d.obey(runway_order(1, "ZZAA", runway));
            }
        }
        "cruise" => d.inject(Fault::Teleport(offset(home, 90.0, 10.0), 8000.0)),
        "approach" | "rollout" => {
            d.inject(Fault::Teleport(offset(away, 240.0, 9.0), 4000.0));
            d.obey(runway_order(2, "ZZBB", "15"));
            d.obey(runway_order(2, "ZZBB", "33"));
            d.obey(DemoOrder::Land);
        }
        _ => unreachable!(),
    }
    let seconds = match phase {
        "climbing" => 120.0,
        "approach" => 60.0,
        "rollout" => 900.0,
        _ => 6.0,
    };
    d.run(seconds, phase);
}

#[test]
fn every_fault_in_every_phase() {
    for phase in [
        "parked",
        "pushing",
        "taxiing",
        "take-off roll",
        "climbing",
        "cruise",
        "approach",
        "rollout",
    ] {
        let mut base = Demo::new(3);
        to_phase(phase, &mut base);
        let at = offset(base.fields[1].0, 0.0, 2.0);
        for fault in faults(at) {
            let mut d = Demo::new(3);
            to_phase(phase, &mut d);
            let note = format!("{phase}: {fault:?}");
            d.inject(fault);
            d.run(20.0, &note);
            d.obey(DemoOrder::Land);
            d.obey(DemoOrder::Continue);
            d.inject(Fault::Reconnect);
            d.run(20.0, &note);
        }
    }
}

fn random_order(rng: &mut Rng, fields: &[(LatLon, f64)]) -> DemoOrder {
    let number = |rng: &mut Rng| {
        *rng.pick(&[
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            0.0,
            -1000.0,
            500.0,
            3000.0,
            8000.0,
            45_000.0,
            1e300,
        ])
    };
    let point = |rng: &mut Rng| {
        if rng.below(10) == 0 {
            return LatLon {
                lat: f64::NAN,
                lon: 999.0,
            };
        }
        let field = fields[rng.below(2) as usize].0;
        let far = rng.below(5) == 0;
        let nm = rng.range(0.0, if far { 30.0 } else { 0.8 });
        offset(field, rng.range(0.0, 360.0), nm)
    };
    let points = |rng: &mut Rng| (0..rng.below(5)).map(|_| point(rng)).collect::<Vec<_>>();
    match rng.below(14) {
        0 => DemoOrder::Pushback {
            facing_true: number(rng),
            points: points(rng),
        },
        1 => DemoOrder::Taxi(points(rng)),
        2..=4 => {
            let kind = rng.below(3);
            let icao = *rng.pick(&["ZZAA", "ZZBB", "ZZCC", "", "ZZ"]);
            let runway = *rng.pick(&["09", "27", "15", "33", "", "99X"]);
            runway_order(kind, icao, runway)
        }
        5 => DemoOrder::Climb(number(rng)),
        6 => DemoOrder::Descend(number(rng)),
        7 => DemoOrder::Heading(number(rng)),
        8 => DemoOrder::Direct(point(rng)),
        9 => DemoOrder::Land,
        10 => DemoOrder::GoAround {
            alt_ft: number(rng),
        },
        11 => DemoOrder::Hold,
        12 => DemoOrder::Continue,
        _ => DemoOrder::Shutdown,
    }
}

/// Random orders and faults; `near_ground` keeps only the invariants that do not depend on height.
fn chaos(seed: u64, orders: u32, skip_approach_descent: bool) {
    let mut rng = Rng(seed * 0x9E37_79B9 + 1);
    let mut d = Demo::new(seed);
    let mut approaching = false;
    for n in 0..orders {
        let order = random_order(&mut rng, &d.fields);
        approaching |= matches!(order, DemoOrder::Approach { .. });
        let bad_on_approach =
            matches!(order, DemoOrder::Descend(ft) | DemoOrder::Climb(ft) if ft < 1500.0);
        if skip_approach_descent && approaching && bad_on_approach {
            continue;
        }
        let note = format!("seed {seed}, order {n}: {order:?}");
        d.obey(order);
        if rng.below(12) == 0 {
            let at = offset(
                d.fields[rng.below(2) as usize].0,
                rng.range(0.0, 360.0),
                3.0,
            );
            let mut all = faults(at);
            let fault = all.swap_remove(rng.below(all.len() as u64) as usize);
            if !(skip_approach_descent && matches!(fault, Fault::AltitudeBust(_))) {
                d.inject(fault);
                d.inject(Fault::Reconnect);
            }
        }
        d.run(rng.range(0.2, 30.0), &note);
    }
}

#[test]
fn random_orders_with_fixed_seeds() {
    for seed in 0..12 {
        chaos(seed, 250, true);
    }
}

#[test]
#[ignore = "BUG: an altitude order below the airport during an approach flies or lands the demo away from the runway"]
fn an_approach_never_lands_away_from_the_runway() {
    let mut d = Demo::new(3);
    let away = d.fields[1].0;
    d.inject(Fault::Teleport(offset(away, 240.0, 9.0), 4000.0));
    d.obey(runway_order(2, "ZZBB", "15"));
    d.obey(runway_order(2, "ZZBB", "33"));
    d.obey(DemoOrder::Land);
    d.run(30.0, "approach");
    d.obey(DemoOrder::Descend(-1000.0));
    let mut was_flying = !d.last.on_ground;
    for _ in 0..900 {
        d.run(1.0, "descent below the airport");
        if was_flying && d.last.on_ground {
            let nm = atc_contracts::geo::distance_nm(d.last.pos, away);
            assert!(nm < 1.5, "touched down {nm} NM from the airport");
        }
        was_flying = !d.last.on_ground;
        assert!(
            d.last.on_ground || d.last.alt_agl_ft > 0.0,
            "flying at ground level, {} NM out, {} ft MSL",
            atc_contracts::geo::distance_nm(d.last.pos, away),
            d.last.alt_msl_ft
        );
    }
}
