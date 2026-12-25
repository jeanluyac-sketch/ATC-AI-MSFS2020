//! `MsfsLink` against the scripted DLL. This does not prove compatibility with the real simulator.
#![allow(unsafe_code)]

use std::ffi::{CString, c_char};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::{env, fs, process};

use atc_contracts::guard::{
    ApprovedCommand, ComRadio, CommandRequest, Decision, GroundedValues, Guard, RequestedBy,
    SimCommand,
};
use atc_contracts::raw::{ProcKind, RawAirport};
use atc_contracts::sim::{AircraftState, FlightRules, Radios, SimEvent, SimLink};
use atc_sim::simconnect::{MsfsLink, report};
use libloading::Library;

/// `cargo test` does not build a cdylib next to the tests. The DLL has no dependencies, so rustc is
/// enough; a nested cargo would wait for the lock of any other build.
fn build() -> &'static Path {
    static DLL: OnceLock<PathBuf> = OnceLock::new();
    DLL.get_or_init(|| {
        let dll = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fake_simconnect.dll");
        let status = Command::new(Path::new(env!("CARGO")).with_file_name("rustc"))
            .args(["--edition", "2024", "--crate-type", "cdylib", "-o"])
            .arg(&dll)
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/src/lib.rs"))
            .status();
        assert!(status.unwrap().success());
        dll
    })
}

/// A private copy of the DLL, so that each test has its own simulator.
struct Fake {
    lib: Option<Library>,
    dir: PathBuf,
}

impl Fake {
    fn new(test: &str) -> Fake {
        let built = build();
        let dir = env::temp_dir().join(format!("atc-ai-{}-{test}", process::id()));
        fs::create_dir_all(&dir).unwrap();
        let dll = dir.join("SimConnect.dll");
        fs::copy(built, &dll).unwrap();
        // SAFETY: the DLL was built from this package and has no initialisation code.
        let lib = Some(unsafe { Library::new(&dll) }.unwrap());
        Fake { lib, dir }
    }

    fn dll(&self) -> PathBuf {
        self.dir.join("SimConnect.dll")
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

    fn log(&self) -> String {
        let mut buf = vec![0; 1 << 16];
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
        String::from_utf8(buf).unwrap()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        // Windows only deletes the file once it is unloaded.
        self.lib = None;
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn poll(link: &mut MsfsLink, now: f64) -> Vec<SimEvent> {
    let mut out = Vec::new();
    link.poll(now, &mut out);
    out
}

/// A link that already received its first data.
fn connected(fake: &Fake) -> (MsfsLink, Vec<SimEvent>) {
    let mut link = MsfsLink::open(Some(&fake.dll())).unwrap();
    let events = poll(&mut link, 0.0);
    assert!(matches!(&events[0], SimEvent::Connected { sim } if sim == "KittyHawk 11.0.62651.3"));
    (link, events)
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

fn airport(events: Vec<SimEvent>) -> Option<RawAirport> {
    events.into_iter().find_map(|e| match e {
        SimEvent::Airport(a) => Some(*a),
        _ => None,
    })
}

#[test]
fn aircraft_radios_list_and_traffic() {
    let fake = Fake::new("state");
    let (mut link, mut events) = connected(&fake);
    fake.run("tick");
    events.extend(poll(&mut link, 1.0));

    let all = aircraft(&events);
    let a = all.last().unwrap();
    assert_eq!((a.t, a.paused, a.on_ground), (1.0, false, true));
    assert_eq!((a.pos.lat, a.pos.lon), (-30.0, -20.0));
    assert_eq!(
        (a.alt_msl_ft, a.alt_ind_ft, a.alt_agl_ft),
        (300.0, 310.0, 5.0)
    );
    assert_eq!((a.gs_kt, a.ias_kt, a.vs_fpm), (12.0, 14.0, -60.0));
    assert_eq!((a.hdg_true, a.hdg_mag, a.track_true), (90.0, 110.0, 91.0));
    assert_eq!(
        (a.parking_brake, a.engines_running, a.weight_lb),
        (Some(false), Some(true), Some(2500.0))
    );
    assert_eq!(
        (a.env.wind_kt, a.env.wind_dir_true),
        (Some(8.0), Some(120.0))
    );
    assert_eq!((a.env.qnh_hpa, a.env.temp_c), (Some(1018.0), Some(21.0)));
    assert_eq!(
        (a.env.visibility_m, a.env.precipitation),
        (Some(9999.0), Some(true))
    );
    assert_eq!(a.ident.title, "Aeronave de Teste");
    assert_eq!((&*a.ident.atc_id, &*a.ident.model), ("ZZ-TST", "C172"));
    assert_eq!(a.ident.flight_number, "123");

    let radios = events
        .iter()
        .find_map(|e| match e {
            SimEvent::Radios(r) => Some(r),
            _ => None,
        })
        .unwrap();
    assert_eq!((radios.transmitter, radios.squawk), (Some(1), Some(4271)));
    let [c1, c2, c3] = &radios.com[..] else {
        panic!("three radios")
    };
    assert_eq!((c1.active, c1.standby), (118_700_000, 121_900_000));
    assert_eq!(
        (c1.sim_ident.as_deref(), c1.sim_type.as_deref()),
        (Some("ZZAA"), Some("TWR"))
    );
    assert!(c1.available && c1.status_ok && c1.receiving && !c1.spacing_833);
    assert_eq!((c2.active, c2.spacing_833), (120_805_000, true));
    assert_eq!((c2.sim_ident.as_deref(), c2.volume), (None, Some(0.5)));
    assert!(!c3.available && !c3.status_ok);

    // Two packets with a repeated entry become one list, delivered once.
    let lists: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            SimEvent::AirportList(l) => Some(l),
            _ => None,
        })
        .collect();
    assert_eq!(lists.len(), 1);
    let icaos: Vec<_> = lists[0].iter().map(|a| &*a.icao).collect();
    assert_eq!(icaos, ["ZZAA", "ZZBB"]);
    assert!((lists[0][0].elev_ft - 1000.0).abs() < 1e-6);

    // The user's own aircraft is not traffic.
    let traffic = events
        .iter()
        .find_map(|e| match e {
            SimEvent::Traffic(t) => Some(t),
            _ => None,
        })
        .unwrap();
    assert_eq!(traffic.len(), 1);
    assert_eq!((traffic[0].id, &*traffic[0].kind), (77, "C172"));
    assert_eq!(traffic[0].pos.lat, -30.05);

    assert_eq!(link.stats().discarded, 0);
    assert_eq!(link.stats().exceptions, 0);
}

#[test]
fn position_rate_follows_the_phase_and_pause_is_reported() {
    let fake = Fake::new("rate");
    let (mut link, _) = connected(&fake);
    poll(&mut link, 0.1);
    assert!(fake.log().contains("data 1 period=3 interval=4"));

    fake.run("set PLANE ALT ABOVE GROUND=5000");
    fake.run("set SIM ON GROUND=0");
    fake.run("tick");
    poll(&mut link, 1.0);
    let log = fake.log();
    let last = log.lines().rfind(|l| l.starts_with("data 1 ")).unwrap();
    assert_eq!(last, "data 1 period=4 interval=0");

    fake.run("event Pause_EX1=4");
    let events = poll(&mut link, 2.0);
    assert!(aircraft(&events).last().unwrap().paused);
    fake.run("event Pause_EX1=0");
    let events = poll(&mut link, 3.0);
    assert!(!aircraft(&events).last().unwrap().paused);

    // In the menus only the change is reported.
    fake.run("event SimStop=0");
    fake.run("tick");
    let events = poll(&mut link, 4.0);
    assert_eq!(aircraft(&events).len(), 1);
    assert!(aircraft(&events)[0].paused);
}

#[test]
fn system_events() {
    let fake = Fake::new("events");
    let (mut link, _) = connected(&fake);
    poll(&mut link, 0.1);
    fake.run("event Crashed=0");
    fake.run("file FlightLoaded=C:\\teste.flt");
    fake.run("file AircraftLoaded=C:\\teste.air");
    let mut events = poll(&mut link, 1.0);
    events.extend(poll(&mut link, 1.1));
    let count = |e: SimEvent| events.iter().filter(|x| **x == e).count();
    assert_eq!(count(SimEvent::Crashed), 1);
    assert_eq!(count(SimEvent::FlightLoaded), 1);
    assert_eq!(count(SimEvent::AircraftSwitched), 1);
}

#[test]
fn whole_airport() {
    let fake = Fake::new("airport");
    let (mut link, _) = connected(&fake);
    link.request_airport("zzaa");
    link.request_airport("ZZAA");
    let mut events = poll(&mut link, 1.0);
    events.extend(poll(&mut link, 2.0));
    events.extend(poll(&mut link, 3.0));
    for t in 4..12 {
        events.extend(poll(&mut link, t.into()));
    }
    assert_eq!(fake.log().matches("airport ZZAA").count(), 6);
    let a = airport(events).unwrap();
    assert_eq!(a.incomplete(), [""; 0]);
    assert_eq!(
        (&*a.icao, &*a.region, &*a.name),
        ("ZZAA", "ZZ", "Aeroporto de Teste")
    );
    assert_eq!((a.elev_m, a.magvar), (91.44, -20.0));
    assert_eq!(a.tower.unwrap().lat, -30.001);
    assert_eq!(a.sim_build, "KittyHawk 11.0.62651.3");
    assert!(a.read_at.ends_with('Z'));

    let r = &a.runways[0];
    assert_eq!((r.heading, r.length_m, r.width_m), (90.0, 2000.0, 45.0));
    assert_eq!(
        (r.primary_number, r.secondary_number, r.surface),
        (9, 27, 4)
    );
    assert_eq!(
        (r.primary_ils, r.secondary_ils, r.pattern_alt_m),
        (true, false, None)
    );
    assert_eq!((a.starts[1].number, a.starts[1].heading), (27, 270.0));
    assert_eq!((a.freqs[1].kind, a.freqs[1].hz), (6, 118_700_000));
    assert_eq!((a.points[2].bias_x, a.points[2].bias_z), (20.0, -5.0));
    assert_eq!((a.parkings[1].number, a.parkings[1].radius_m), (2, 18.0));
    let p = &a.paths[2];
    assert_eq!((p.start, p.end, p.name_index, p.width_m), (2, 0, 1, 23.0));
    assert_eq!(p.weight_lb, 100_000);
    assert_eq!(a.names, ["", "A"]);

    assert_eq!(a.procedures.len(), 3);
    for p in &a.procedures {
        let name = match p.kind {
            ProcKind::Sid => "TSTE1A",
            ProcKind::Star => "TSTE2B",
            ProcKind::Approach => "ILS Z 09",
        };
        assert_eq!(p.name, name);
        assert_eq!(p.runways, [(9, 0)]);
        assert_eq!(p.first_fix.as_deref(), Some("FIXAA"));
        assert_eq!(p.last_fix.as_deref(), Some("FIXBB"));
        if p.kind == ProcKind::Approach {
            assert_eq!(p.approach_type, Some(4));
            assert!((p.faf_alt_ft.unwrap() - 2000.0).abs() < 0.01);
        }
    }
    assert_eq!(link.stats().discarded, 0);
}

#[test]
fn incomplete_and_missing_airports() {
    let fake = Fake::new("missing");
    let (mut link, _) = connected(&fake);
    link.request_airport("ZZPP");
    link.request_airport("ZZXX");
    link.request_airport("../x");
    let mut events = Vec::new();
    for t in 1..20 {
        events.extend(poll(&mut link, t.into()));
    }
    let missing: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            SimEvent::AirportMissing(i) => Some(&**i),
            _ => None,
        })
        .collect();
    assert_eq!(missing, ["ZZXX", "../x"]);
    assert_eq!(airport(events).unwrap().incomplete(), ["points"]);
    assert_eq!(link.stats().exceptions, 1);
}

#[test]
fn flight_plan_from_the_simulator() {
    let fake = Fake::new("plan");
    let file = fake.dir.join("voo.pln");
    let xml = "<FlightPlan.FlightPlan><FPType>IFR</FPType><DepartureID>ZZAA</DepartureID><DestinationID>ZZBB</DestinationID></FlightPlan.FlightPlan>";
    fs::write(&file, xml).unwrap();
    fake.run(&format!("plan {}", file.display()));
    let (mut link, mut events) = connected(&fake);
    events.extend(poll(&mut link, 0.1));
    fake.run(&format!("file FlightPlanActivated={}", file.display()));
    events.extend(poll(&mut link, 1.0));
    let plans: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            SimEvent::Plan(p) => Some(p),
            _ => None,
        })
        .collect();
    // The same plan is not repeated.
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].rules, Some(FlightRules::Ifr));
    assert_eq!(plans[0].destination.as_deref(), Some("ZZBB"));

    fake.run("file FlightPlanActivated=C:\\nao-existe.pln");
    poll(&mut link, 2.0);
    assert!(link.stats().last_plan_error.is_some());
}

#[test]
fn malformed_packets_are_counted_and_skipped() {
    let fake = Fake::new("bad");
    let (mut link, _) = connected(&fake);
    poll(&mut link, 0.1);
    fake.run("bad");
    fake.run("set PLANE LATITUDE=NaN");
    fake.run("tick");
    fake.run("set PLANE LATITUDE=-31");
    fake.run("tick");
    let events = poll(&mut link, 1.0);
    // The list is over by then, so its bad packet has no owner and is not counted.
    assert_eq!(link.stats().discarded, 6);
    assert_eq!(aircraft(&events).last().unwrap().pos.lat, -31.0);
}

#[test]
fn waits_for_the_simulator_and_reconnects() {
    let fake = Fake::new("reconnect");
    fake.run("down");
    let mut link = MsfsLink::open(Some(&fake.dll())).unwrap();
    let opens = || fake.log().matches("open").count();
    for t in [0.0, 1.0, 4.9] {
        assert_eq!(poll(&mut link, t), []);
    }
    assert_eq!(opens(), 1);
    fake.run("up");
    assert!(matches!(
        poll(&mut link, 5.0)[0],
        SimEvent::Connected { .. }
    ));

    for (at, loss) in [(10.0, "quit"), (30.0, "drop")] {
        link.request_airport("ZZAA");
        poll(&mut link, at);
        fake.run(loss);
        let events = poll(&mut link, at + 0.1);
        assert!(
            matches!(events.last(), Some(SimEvent::Disconnected { reason }) if !reason.is_empty()),
            "{loss}"
        );
        let before = opens();
        assert_eq!(poll(&mut link, at + 5.0), []);
        assert_eq!(opens(), before);
        let mut events = poll(&mut link, at + 5.2);
        assert!(matches!(events[0], SimEvent::Connected { .. }));
        fake.run("tick");
        for i in 1..12 {
            events.extend(poll(&mut link, at + 5.2 + f64::from(i) * 0.1));
        }
        // Everything is registered again, and the interrupted airport arrives.
        assert!(!aircraft(&events).is_empty());
        assert!(airport(events).unwrap().incomplete().is_empty());
    }
}

#[test]
fn a_mute_simulator_is_a_lost_connection() {
    let fake = Fake::new("mute");
    let (mut link, _) = connected(&fake);
    poll(&mut link, 0.1);
    for _ in 0..30 {
        fake.run("event 1sec=0");
    }
    let events = poll(&mut link, 30.0);
    assert!(matches!(events.last(), Some(SimEvent::Disconnected { .. })));
}

fn approve(cmd: SimCommand, now: f64, guard: &mut Guard) -> ApprovedCommand {
    let radio = ComRadio {
        standby: 121_900_000,
        spacing_833: true,
    };
    let grounded = GroundedValues {
        coms: [(1, radio), (2, radio)].into(),
        transponder: true,
        ..GroundedValues::default()
    };
    let by = RequestedBy::User;
    match guard.request(CommandRequest { by, cmd }, &grounded, now, &mut |_| true) {
        Decision::Approved(a) => a,
        other => panic!("{other:?}"),
    }
}

/// `execute` takes only `ApprovedCommand`, which only `Guard` can build.
#[test]
fn approved_commands_reach_the_simulator() {
    let fake = Fake::new("commands");
    let mut guard = Guard::new(0);
    let mut link = MsfsLink::open(Some(&fake.dll())).unwrap();
    let ident = approve(SimCommand::Ident, 0.0, &mut guard);
    assert!(link.execute(&ident).unwrap_err().contains("sem conexão"));
    poll(&mut link, 0.0);

    let hz = 118_705_000;
    let cases = [
        (
            SimCommand::SetActive { com: 2, hz },
            "COM2_RADIO_SET_HZ 118705000",
        ),
        (
            SimCommand::SetStandby { com: 1, hz },
            "COM_STBY_RADIO_SET_HZ 118705000",
        ),
        (SimCommand::Swap { com: 1 }, "COM1_RADIO_SWAP 0"),
        (
            SimCommand::SelectTransmitter { com: 2 },
            "PILOT_TRANSMITTER_SET 1",
        ),
        (SimCommand::SetSquawk { code: 4271 }, "XPNDR_SET 17009"),
        (SimCommand::Ident, "XPNDR_IDENT_ON 0"),
    ];
    for (i, (cmd, _)) in cases.iter().enumerate() {
        let a = approve(*cmd, 10.0 * (i + 1) as f64, &mut guard);
        assert_eq!(link.execute(&a), Ok(()));
    }
    let log = fake.log();
    let sent: Vec<_> = log.lines().filter(|l| l.starts_with("transmit")).collect();
    assert_eq!(sent.len(), cases.len());
    for (line, (_, want)) in sent.iter().zip(cases) {
        assert_eq!(*line, format!("transmit {want} object=0 group=1 flags=16"));
    }

    fake.run("event Pause_EX1=1");
    poll(&mut link, 100.0);
    assert!(link.execute(&ident).unwrap_err().contains("pausa"));
}

#[test]
fn a_file_that_is_not_a_dll_is_explained_in_portuguese() {
    let dir = env::temp_dir().join(format!("atc-ai-{}-nodll", process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("SimConnect.dll");
    fs::write(&file, "x").unwrap();
    let error = |p: &Path| MsfsLink::open(Some(p)).err().unwrap();
    assert!(error(&file).contains("não foi possível carregar"));
    fs::remove_dir_all(&dir).unwrap();
}

fn radios(events: &[SimEvent]) -> Option<&Radios> {
    events.iter().rev().find_map(|e| match e {
        SimEvent::Radios(r) => Some(r),
        _ => None,
    })
}

#[test]
fn a_refused_variable_is_replaced_and_explained_once() {
    let fake = Fake::new("refused");
    fake.run("reject SIM ON GROUND");
    fake.run("reject PLANE ALTITUDE");
    fake.run("reject COM VOLUME");
    let (mut link, mut events) = connected(&fake);
    events.extend(poll(&mut link, 0.5));
    let a = aircraft(&events).pop().unwrap().clone();
    // 5 ft and 12 kt; the altimeter stands in for the altitude.
    assert!(a.on_ground);
    assert_eq!(
        (a.alt_msl_ft, a.hdg_mag, a.track_true),
        (310.0, 110.0, 91.0)
    );
    assert_eq!(radios(&events).unwrap().com[0].volume, None);
    assert_eq!(radios(&events).unwrap().squawk, Some(4271));

    fake.run("set PLANE ALT ABOVE GROUND=800");
    fake.run("set GROUND VELOCITY=120");
    fake.run("tick");
    let events = poll(&mut link, 1.0);
    assert!(!aircraft(&events).last().unwrap().on_ground);

    let warnings = link.warnings();
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    assert!(warnings.iter().any(|w| w.contains("SIM ON GROUND")));
    assert!(link.warnings().is_empty());
    // The same refusals on the next connection are not news.
    fake.run("quit");
    poll(&mut link, 2.0);
    poll(&mut link, 8.0);
    poll(&mut link, 8.5);
    // Two of the three are also asked about the traffic.
    assert_eq!(link.stats().exceptions, 10);
    assert!(link.warnings().is_empty());
}

#[test]
fn frequencies_arrive_in_any_unit() {
    let fake = Fake::new("units");
    let (mut link, _) = connected(&fake);
    for (i, (value, hz)) in [
        ("118700000", 118_700_000),
        ("118700", 118_700_000),
        ("118.7", 118_700_000),
        // 0x1870
        ("6256", 118_700_000),
        ("1e300", 0),
        ("110300000", 0),
    ]
    .iter()
    .enumerate()
    {
        fake.run(&format!("set COM ACTIVE FREQUENCY:1={value}"));
        fake.run("tick");
        let events = poll(&mut link, 1.0 + i as f64);
        assert_eq!(radios(&events).unwrap().com[0].active, *hz, "{value}");
    }
    let warnings = link.warnings();
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("COM ACTIVE FREQUENCY:1"))
    );
}

#[test]
fn one_off_requests_never_reuse_a_number() {
    let fake = Fake::new("once");
    let (mut link, _) = connected(&fake);
    for t in 1..4 {
        fake.run("file AircraftLoaded=C:\\teste.air");
        poll(&mut link, t.into());
    }
    let log = fake.log();
    let once: Vec<_> = log.lines().filter(|l| l.contains("period=1 ")).collect();
    let mut unique = once.clone();
    unique.sort();
    unique.dedup();
    assert_eq!((once.len(), unique.len()), (4, 4), "{log}");
}

#[test]
fn a_command_refused_later_becomes_a_warning() {
    let fake = Fake::new("late");
    let (mut link, _) = connected(&fake);
    let mut guard = Guard::new(0);
    fake.run("except transmit=7");
    let ident = approve(SimCommand::Ident, 0.0, &mut guard);
    assert_eq!(link.execute(&ident), Ok(()));
    poll(&mut link, 1.0);
    let warnings = link.warnings();
    assert!(warnings.iter().any(|w| w.contains("IDENT")), "{warnings:?}");
}

#[test]
fn silence_is_reported_and_ends_by_itself() {
    let fake = Fake::new("silence");
    let (mut link, _) = connected(&fake);
    poll(&mut link, 0.1);
    fake.run("mute request_data");
    for t in 1..=9 {
        poll(&mut link, t.into());
    }
    assert!(link.warnings().is_empty());
    let asked = || fake.log().matches("data 1 ").count();
    let before = asked();
    poll(&mut link, 11.0);
    assert_eq!(asked(), before + 1);
    let warnings = link.warnings();
    assert!(warnings.iter().any(|w| w.contains("10 segundos")));
    fake.run("heal");
    poll(&mut link, 22.0);
    let events = poll(&mut link, 22.5);
    assert!(!aircraft(&events).is_empty());
    // A pause is not silence.
    fake.run("event Pause_EX1=1");
    poll(&mut link, 23.0);
    let before = asked();
    poll(&mut link, 60.0);
    assert_eq!(asked(), before);
}

#[test]
fn an_airport_list_of_unknown_format_is_refused_with_a_warning() {
    let fake = Fake::new("list");
    fake.run("mute request_list");
    let (mut link, _) = connected(&fake);
    // One airport in a row of 40 bytes.
    let mut p: Vec<u8> = [68u32, 4, 18, 8, 1, 0, 1]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    p.resize(68, 0);
    let hex: String = p.iter().map(|b| format!("{b:02x}")).collect();
    fake.run(&format!("raw {hex}"));
    let events = poll(&mut link, 1.0);
    assert!(!events.iter().any(|e| matches!(e, SimEvent::AirportList(_))));
    let warnings = link.warnings();
    assert!(warnings.iter().any(|w| w.contains("lista de aeroportos")));
}

#[test]
fn the_report_tells_what_came_and_nothing_personal() {
    let fake = Fake::new("report");
    fake.run("reject COM VOLUME");
    fake.run("set PLANE LATITUDE=-30.4321");
    fake.run("set VERTICAL SPEED=1e300");
    fake.run(&format!("plan {}", fake.dir.join("nome.pln").display()));
    let mut steps = Vec::new();
    let text = report(Some(&fake.dll()), 3, &mut |s| steps.push(s.to_owned()));
    println!("{text}");
    for want in [
        "Simulador: KittyHawk 11.0.62651.3",
        "SimConnect: 11.0.62651.3",
        "COM VOLUME: recusada",
        "VERTICAL SPEED: sem valor; 1e300; impossível",
        "PLANE LATITUDE: ok; -30; -30 graus",
        "SIM ON GROUND: ok; 1; sim",
        "COM ACTIVE FREQUENCY:1: ok; 118700000; 118.700 MHz, recebido em Hz",
        "TRANSPONDER CODE:1: ok; 17009; 4271",
        "ATC ID: ok; preenchido (omitido)",
        "28, dado 0: 6, de ",
        "29, fim: 6, de 16 a 16",
        "3 linhas de 33 bytes",
        "pistas: 1 de 1",
        "posições de estacionamento: 2 de 2",
        "frequências: 2 de 2",
        "orientação: ",
        "NAME_UNRECOGNIZED 7 (variável COM VOLUME)",
        "- O simulador não reconheceu a variável COM VOLUME",
    ] {
        assert!(text.contains(want), "{want}");
    }
    let folder = fake.dir.display().to_string();
    for private in ["ZZ-TST", "30.4", "ZZAA", "nome.pln", &folder] {
        assert!(!text.contains(private), "{private}");
    }
    assert!(steps.len() >= 3);
    assert!(!fake.log().contains("transmit"));

    // Nobody answers.
    fake.run("quit");
    fake.run("down");
    let text = report(Some(&fake.dll()), 1, &mut |_| {});
    assert!(text.contains("não conseguiu falar com o simulador"));
    // Not a DLL.
    let bad = fake.dir.join("ruim.dll");
    fs::write(&bad, "x").unwrap();
    let text = report(Some(&bad), 1, &mut |_| {});
    assert!(text.contains("Não foi possível começar"), "{text}");
    assert!(!text.contains(&folder), "{text}");
}
