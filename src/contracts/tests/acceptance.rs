//! Acceptance attacks on the command guard (doc 15 §3.1) and the voice frames.

// Only to count allocations made while decoding hostile frames.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::io::{self, Read};

use atc_contracts::atc::Lang;
use atc_contracts::guard::*;
use atc_contracts::voice::*;

struct Peak;

thread_local! {
    static PEAK: Cell<usize> = const { Cell::new(0) };
}

fn note(size: usize) {
    let _ = PEAK.try_with(|p| p.set(p.get().max(size)));
}

unsafe impl GlobalAlloc for Peak {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        note(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        note(l.size());
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        note(n);
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static ALLOC: Peak = Peak;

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
}

// ---------------------------------------------------------------- guard

const TWR: u32 = 118_700_000;
const GND: u32 = 121_900_000;
const TUNE: SimCommand = SimCommand::SetActive { com: 1, hz: TWR };

fn values() -> GroundedValues {
    GroundedValues {
        freqs: [TWR, GND].into(),
        squawk: Some(4271),
        coms: [(
            1,
            ComRadio {
                standby: TWR,
                spacing_833: false,
            },
        )]
        .into(),
        transponder: true,
        paused: false,
    }
}

fn yes(_: &AuditRecord) -> bool {
    true
}

fn req(by: RequestedBy, cmd: SimCommand) -> CommandRequest {
    CommandRequest { by, cmd }
}

fn propose(g: &mut Guard, cmd: SimCommand, now: f64) -> u64 {
    match g.request(req(RequestedBy::Pm, cmd), &values(), now, &mut yes) {
        Decision::NeedsConfirmation { id, .. } => id,
        other => panic!("{other:?}"),
    }
}

fn is_approved(d: &Decision) -> bool {
    matches!(d, Decision::Approved(_))
}

#[test]
fn first_failing_rule_wins() {
    let bad = SimCommand::SetActive {
        com: 9,
        hz: 1_000_000,
    };
    let paused = GroundedValues {
        paused: true,
        ..values()
    };
    let ask =
        |g: &mut Guard, by, v: &GroundedValues, now| g.request(req(by, bad), v, now, &mut yes);
    let mut g = Guard::new(0);
    g.stop();
    assert_eq!(
        ask(&mut g, RequestedBy::Pm, &paused, 0.0),
        Decision::Denied(Deny::Stopped)
    );
    g.release();
    assert_eq!(
        ask(&mut g, RequestedBy::Pm, &paused, 0.0),
        Decision::Denied(Deny::OriginNotAllowed)
    );
    g.set_pm_level(2);
    assert_eq!(
        ask(&mut g, RequestedBy::Pm, &paused, 0.0),
        Decision::Denied(Deny::ValueNotGrounded)
    );
    assert!(is_approved(&g.request(
        req(RequestedBy::User, TUNE),
        &values(),
        0.0,
        &mut yes
    )));
    assert_eq!(
        ask(&mut g, RequestedBy::User, &paused, 1.0),
        Decision::Denied(Deny::RateLimited)
    );
    assert_eq!(
        ask(&mut g, RequestedBy::User, &paused, 5.0),
        Decision::Denied(Deny::SimPaused)
    );
    assert_eq!(
        ask(&mut g, RequestedBy::User, &values(), 5.0),
        Decision::Denied(Deny::InvalidArgument)
    );
}

#[test]
fn confirmation_is_single_use_expires_and_dies_with_stop() {
    let mut g = Guard::new(3);
    let id = propose(&mut g, TUNE, 0.0);
    assert!(is_approved(&g.confirm(id, &values(), 1.0, &mut yes)));
    assert_eq!(
        g.confirm(id, &values(), 10.0, &mut yes),
        Decision::Denied(Deny::UnknownRequest)
    );
    // The audit id of an approval is not a proposal.
    assert_eq!(
        g.confirm(id + 1, &values(), 10.0, &mut yes),
        Decision::Denied(Deny::UnknownRequest)
    );
    let id = propose(&mut g, TUNE, 100.0);
    assert_eq!(
        g.confirm(id, &values(), 1e12, &mut yes),
        Decision::Denied(Deny::ConfirmationTimeout)
    );
    let id = propose(&mut g, TUNE, 200.0);
    g.stop();
    g.release();
    assert_eq!(
        g.confirm(id, &values(), 201.0, &mut yes),
        Decision::Denied(Deny::UnknownRequest)
    );
}

#[test]
fn a_failing_audit_never_lets_a_command_out_nor_keeps_a_proposal() {
    let mut g = Guard::new(2);
    let mut no = |_: &AuditRecord| false;
    for by in [RequestedBy::User, RequestedBy::Pm] {
        assert_eq!(
            g.request(req(by, TUNE), &values(), 0.0, &mut no),
            Decision::Denied(Deny::AuditUnavailable)
        );
    }
    // Ids 1 and 2 were used by the refused records.
    for id in 1..=2 {
        assert!(!is_approved(&g.confirm(id, &values(), 1.0, &mut yes)));
    }
    let id = propose(&mut g, TUNE, 10.0);
    assert_eq!(
        g.confirm(id, &values(), 11.0, &mut no),
        Decision::Denied(Deny::AuditUnavailable)
    );
    assert!(!is_approved(&g.confirm(id, &values(), 11.0, &mut yes)));
}

#[test]
fn a_clock_running_backwards_does_not_bypass_the_rate_limit() {
    let mut g = Guard::new(2);
    let user = req(RequestedBy::User, TUNE);
    assert!(is_approved(&g.request(user, &values(), 100.0, &mut yes)));
    for now in [99.0, 0.0, -1e9, 101.9] {
        assert_eq!(
            g.request(user, &values(), now, &mut yes),
            Decision::Denied(Deny::RateLimited),
            "at {now}"
        );
    }
    assert!(is_approved(&g.request(user, &values(), 102.0, &mut yes)));
}

/// Random operations: the invariants of doc 15 must hold whatever the order.
#[test]
fn random_sequences_keep_the_invariants() {
    let cmds = [
        TUNE,
        SimCommand::SetStandby { com: 1, hz: GND },
        SimCommand::Swap { com: 1 },
        SimCommand::SetSquawk { code: 4271 },
        SimCommand::SetSquawk { code: 1200 },
        SimCommand::SetActive {
            com: 1,
            hz: 119_000_000,
        },
        SimCommand::Ident,
    ];
    for seed in 1..200 {
        let mut r = Rng(seed * 0x9E37_79B9);
        let mut g = Guard::new(2);
        let mut now = 0.0;
        let mut last_ok: Option<f64> = None;
        let mut proposals: Vec<(u64, f64)> = vec![];
        for _ in 0..300 {
            now += r.below(80) as f64 / 10.0;
            let audit_ok = r.below(8) != 0;
            let mut audit = |_: &AuditRecord| audit_ok;
            let mut proposed_at = None;
            let d = match r.below(8) {
                0 => {
                    g.stop();
                    proposals.clear();
                    continue;
                }
                1 => {
                    g.release();
                    continue;
                }
                2..=3 => {
                    let cmd = cmds[r.below(cmds.len() as u64) as usize];
                    g.request(req(RequestedBy::User, cmd), &values(), now, &mut audit)
                }
                4..=5 => {
                    let cmd = cmds[r.below(cmds.len() as u64) as usize];
                    g.request(req(RequestedBy::Pm, cmd), &values(), now, &mut audit)
                }
                _ if proposals.is_empty() => continue,
                _ => {
                    let (id, expires) = proposals[r.below(proposals.len() as u64) as usize];
                    proposed_at = Some(expires);
                    g.confirm(id, &values(), now, &mut audit)
                }
            };
            match d {
                Decision::Approved(_) => {
                    assert!(audit_ok && !g.stopped(), "seed {seed}");
                    assert!(
                        last_ok.is_none_or(|t| now - t >= MIN_INTERVAL_S),
                        "seed {seed}"
                    );
                    assert!(proposed_at.is_none_or(|e| now <= e), "seed {seed}");
                    last_ok = Some(now);
                }
                Decision::NeedsConfirmation { id, expires } => {
                    assert!(audit_ok && !g.stopped());
                    proposals.push((id, expires));
                }
                Decision::Denied(_) => {}
            }
        }
    }
}

#[test]
#[ignore = "BUG: a NaN clock confirms an expired proposal and switches the rate limit off"]
fn a_nan_clock_fails_closed() {
    let mut g = Guard::new(2);
    let id = propose(&mut g, TUNE, 0.0);
    let user = req(RequestedBy::User, TUNE);
    assert!(
        !is_approved(&g.confirm(id, &values(), f64::NAN, &mut yes)),
        "confirmed at an unknown time"
    );
    let _ = g.request(user, &values(), f64::NAN, &mut yes);
    assert!(
        !is_approved(&g.request(user, &values(), f64::NAN, &mut yes)),
        "two writes with no interval"
    );
}

#[test]
#[ignore = "BUG: a proposal is accepted at a time before it was made (clock went backwards)"]
fn a_confirmation_dated_before_the_proposal_is_refused() {
    let mut g = Guard::new(2);
    let id = propose(&mut g, TUNE, 1000.0);
    assert!(!is_approved(&g.confirm(id, &values(), 0.0, &mut yes)));
}

#[test]
#[ignore = "BUG: a confirmed swap activates whatever is in standby at confirm time, not what was proposed"]
fn a_confirmed_swap_activates_the_frequency_the_pilot_saw() {
    let mut g = Guard::new(2);
    let id = propose(&mut g, SimCommand::Swap { com: 1 }, 0.0);
    let mut later = values();
    later.coms.get_mut(&1).unwrap().standby = GND;
    assert!(!is_approved(&g.confirm(id, &later, 1.0, &mut yes)));
}

#[test]
#[ignore = "BUG: proposals dropped by emergency stop or level change leave no audit record"]
fn dropped_proposals_are_audited() {
    let mut log = vec![];
    let mut audit = |r: &AuditRecord| {
        log.push(r.clone());
        true
    };
    let mut g = Guard::new(2);
    g.request(req(RequestedBy::Pm, TUNE), &values(), 0.0, &mut audit);
    g.stop();
    g.expire(1000.0, &mut audit);
    assert!(log.iter().any(|r| r.proposal == Some(1)), "{log:?}");
}

// ---------------------------------------------------------------- voice

/// Gives at most `step` bytes per call and an interruption now and then.
struct Choppy<'a> {
    data: &'a [u8],
    rng: Rng,
}

impl Read for Choppy<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.rng.below(4) == 0 {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let n = (1 + self.rng.below(7) as usize)
            .min(buf.len())
            .min(self.data.len());
        buf[..n].copy_from_slice(&self.data[..n]);
        self.data = &self.data[n..];
        Ok(n)
    }
}

fn decode(bytes: &[u8]) {
    let mut a = bytes;
    while let Ok(Some(_)) = read_frame::<VoiceRequest>(&mut a) {}
    let mut b = bytes;
    while let Ok(Some(_)) = read_frame::<VoiceReply>(&mut b) {}
}

fn head(json: u32, binary: u32) -> Vec<u8> {
    let mut v = json.to_le_bytes().to_vec();
    v.extend(binary.to_le_bytes());
    v
}

#[test]
fn random_bytes_never_panic_nor_allocate_past_the_limit() {
    let mut r = Rng(0xC0FF_EE00_1234_5678);
    PEAK.set(0);
    for case in 0..20_000 {
        let len = r.below(200) as usize;
        let mut bytes: Vec<u8> = (0..len).map(|_| r.next() as u8).collect();
        // Half the cases get a plausible header so the body is parsed too.
        if case % 2 == 0 && len > 8 {
            let body = (len - 8) as u32;
            let json = r.below(u64::from(body) + 1) as u32;
            bytes[..8].copy_from_slice(&head(json, body - json));
        }
        decode(&bytes);
    }
    assert!(PEAK.get() <= MAX_BINARY, "{}", PEAK.get());
}

#[test]
fn hostile_headers_and_json_are_errors() {
    for (json, binary) in [
        (u32::MAX, u32::MAX),
        (u32::MAX, 0),
        (0, u32::MAX),
        (MAX_JSON as u32 + 1, 0),
        (0, MAX_BINARY as u32 + 1),
    ] {
        PEAK.set(0);
        let bytes = head(json, binary);
        assert!(read_frame::<VoiceRequest>(&mut &bytes[..]).is_err());
        assert!(
            PEAK.get() < 4096,
            "allocated {} before refusing",
            PEAK.get()
        );
    }
    // Largest accepted sizes with nothing behind them.
    PEAK.set(0);
    let bytes = head(MAX_JSON as u32, MAX_BINARY as u32);
    assert!(read_frame::<VoiceRequest>(&mut &bytes[..]).is_err());
    assert!(PEAK.get() <= MAX_BINARY);
    // Deep nesting that fills the whole JSON limit.
    let mut bytes = head(MAX_JSON as u32, 0);
    bytes.extend(std::iter::repeat_n(b'[', MAX_JSON));
    decode(&bytes);
    let mut bytes = head(0, 0);
    bytes.extend(head(4, 0));
    bytes.extend([0xff, 0xfe, 0x00, 0x80]);
    decode(&bytes);
}

#[test]
fn frames_survive_short_reads_and_mutations() {
    let msg = VoiceRequest::Transcribe {
        id: u64::MAX,
        lang: Lang::Pt,
        hints: vec!["pista 09".into(), "\u{0}\u{1f}".into()],
    };
    let audio: Vec<u8> = (0..5000).map(|i| i as u8).collect();
    let mut frame = vec![];
    write_frame(&mut frame, &msg, &audio).unwrap();
    for seed in 1..50 {
        let mut c = Choppy {
            data: &frame,
            rng: Rng(seed),
        };
        let got = read_frame::<VoiceRequest>(&mut c).unwrap();
        assert_eq!(got, Some((msg.clone(), audio.clone())));
    }
    let mut r = Rng(99);
    for _ in 0..5000 {
        let mut bad = frame[..200].to_vec();
        for _ in 0..1 + r.below(4) {
            let i = r.below(bad.len() as u64) as usize;
            bad[i] ^= r.next() as u8;
        }
        decode(&bad);
    }
}

#[test]
#[ignore = "BUG: write_frame accepts a non-finite speed that the other side cannot read"]
fn whatever_is_written_can_be_read() {
    let msg = VoiceRequest::Speak {
        id: 1,
        lang: Lang::En,
        voice: 0,
        speed: f32::NAN,
        text: "a".into(),
    };
    let mut frame = vec![];
    if write_frame(&mut frame, &msg, &[]).is_ok() {
        assert!(read_frame::<VoiceRequest>(&mut &frame[..]).is_ok());
    }
}
