//! The session as the window uses it: demo simulator, invented voice, sound and AI. No internet.

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use atc_app::ai::AiError;
use atc_app::session::{Deps, Session};
use atc_app::store::Store;
use atc_contracts::atc::{Lang, Profile, Speaker};
use atc_contracts::guard::ApprovedCommand;
use atc_contracts::sim::{SimEvent, SimLink};
use atc_contracts::ui::{AiStatus, ApiKey, Conn, PttKind, Settings, UiCommand, VoiceStatus};
use atc_sim::demo::{DemoSim, Fault};
use common::*;

fn fly(seed: u64, profile: Profile) -> String {
    let settings = Settings {
        profile,
        ..Settings::default()
    };
    let mut b = Bench::demo(seed, Deps::default(), settings);
    b.s.command(UiCommand::SetTimeScale(60.0));
    while b.s.parked_at().is_none() {
        assert!(b.s.now() < 5000.0, "never parked\n{}", b.text());
        b.run(0.5);
    }
    assert_eq!(b.s.parked_at().as_deref(), Some("ZZBB"));
    b.text()
}

#[test]
fn whole_flight_with_every_seed() {
    let first = fly(0, Profile::IcaoEn);
    for seed in 1..4 {
        fly(seed, Profile::IcaoEn);
    }
    assert_eq!(
        fly(0, Profile::IcaoEn),
        first,
        "the same flight twice is the same"
    );
}

#[test]
fn whole_flight_in_the_other_profiles() {
    fly(0, Profile::FaaEn);
    fly(0, Profile::DeceaPt);
}

#[test]
fn stations_have_one_portuguese_name_everywhere() {
    let settings = Settings {
        profile: Profile::DeceaPt,
        ..Settings::default()
    };
    let mut b = Bench::demo(0, Deps::default(), settings);
    b.until(200.0, |b| b.s.model().strips.len() > 1);
    let m = b.s.model();
    let active = m.active.unwrap().name;
    assert_eq!(active, "Solo Aurora");
    assert_eq!(m.radios[0].station.as_ref(), Some(&active));
    assert!(m.strips.iter().any(|s| s.station == active));
    assert!(b.count(&Speaker::Atc { station: active }) > 0);
    for english in ["Aurora Ground", "Aurora Clearance", "Aurora Tower"] {
        assert!(!b.text().contains(english), "{}", b.text());
        assert!(!format!("{:?}{:?}", m.strips, m.radios).contains(english));
    }
}

/// The person talks and accepts what the copilot proposes; the aircraft obeys all the same.
#[test]
fn a_person_flies_it_with_the_cue_cards() {
    let mut b = Bench::demo(0, Deps::default(), Settings::default());
    b.run(2.0);
    b.s.command(UiCommand::SetPmLevel(2));
    b.run(15.0);
    b.s.command(UiCommand::Swap { com: 1 });
    b.s.command(UiCommand::SetTimeScale(20.0));
    let mut last = (String::new(), 0.0);
    while b.s.parked_at().is_none() {
        assert!(b.s.now() < 5000.0, "never parked\n{}", b.text());
        b.run(0.3);
        let m = b.s.model();
        if let Some(p) = m.proposals.first() {
            b.s.command(UiCommand::Approve(p.id));
        } else if let Some(c) = m.cues.iter().find(|c| c.primary)
            && (c.say != last.0 || m.now - last.1 > 30.0)
        {
            last = (c.say.clone(), m.now);
            b.radio(&c.say);
        }
    }
    assert_eq!(b.s.parked_at().as_deref(), Some("ZZBB"));
}

/// Level 2 on the ground, cleared, with Ground proposed.
fn with_proposal(deps: Deps) -> Bench {
    let mut b = Bench::demo(0, deps, Settings::default());
    b.run(2.0);
    b.s.command(UiCommand::SetPmLevel(2));
    b.run(1.0);
    b.s.command(UiCommand::Swap { com: 1 });
    b.run(1.0);
    for _ in 0..2 {
        let cue = b.s.model().cues[0].say.clone();
        b.radio(&cue);
        b.run(12.0);
    }
    b.until(60.0, |b| !b.s.model().proposals.is_empty());
    b
}

#[test]
fn proposals_are_accepted_refused_and_expire() {
    let folder = Folder::new("proposals");
    let mut b = with_proposal(Deps {
        store: Some(Store::open(folder.0.clone())),
        ..Deps::default()
    });
    let m = b.s.model();
    let p = m.proposals[0].clone();
    assert!(p.expires > m.now);
    b.s.command(UiCommand::Reject(p.id));
    assert!(b.s.model().proposals.is_empty());

    b.until(60.0, |b| !b.s.model().proposals.is_empty());
    let id = b.s.model().proposals[0].id;
    assert_ne!(id, p.id);
    b.until(40.0, |b| b.has("Ninguém respondeu"));
    b.s.command(UiCommand::Approve(id));
    b.until(1.0, |b| b.has("já não vale"));

    b.until(60.0, |b| !b.s.model().proposals.is_empty());
    let before = b.s.model();
    b.s.command(UiCommand::Approve(before.proposals[0].id));
    b.run(1.0);
    let after = b.s.model();
    let panel = |m: &atc_contracts::ui::UiModel| {
        (
            m.radios[0].active,
            m.aircraft.as_ref().and_then(|a| a.squawk),
        )
    };
    assert_ne!(panel(&before), panel(&after));

    let audit = std::fs::read_to_string(folder.0.join("audit.jsonl")).unwrap();
    for word in [
        "Proposed",
        "RejectedByPilot",
        "ConfirmationTimeout",
        "Approved",
    ] {
        assert!(audit.contains(word), "{word}");
    }
    // The level of a demonstration is never saved.
    assert!(!folder.0.join("settings.json").exists());
}

#[test]
fn yes_on_the_intercom_accepts_the_proposal() {
    let mut b = with_proposal(Deps::default());
    b.intercom("sim");
    assert!(b.s.model().proposals.is_empty());
    b.intercom("sim");
    assert!(b.has("Não há nada para confirmar"));
}

#[test]
fn without_an_audit_trail_no_command_goes_out() {
    let folder = Folder::new("audit");
    std::fs::create_dir(folder.0.join("audit.jsonl")).unwrap();
    let store = Store::open(folder.0.clone());
    let deps = Deps {
        store: Some(store),
        ..Deps::default()
    };
    let link = Box::new(DemoSim::new(0));
    let mut b = Bench::sim(link, deps, Settings::default());
    b.run(2.0);
    let before = b.s.model().radios;
    b.s.command(UiCommand::Swap { com: 1 });
    b.run(1.0);
    assert_eq!(b.s.model().radios, before);
    assert!(b.has("registro de segurança"));
    // It stays on the screen why nothing is sent.
    b.run(60.0);
    assert!(b.s.model().alerts[0].starts_with("Só ouvindo"));
}

#[test]
fn stop_silences_and_blocks_in_the_same_step() {
    let fakes = Fakes::new();
    let mut b = with_proposal(fakes.deps());
    b.s.command(UiCommand::Repeat);
    b.until(5.0, |_| fakes.sound.borrow().playing);
    let before = b.s.model();
    b.s.command(UiCommand::Stop);
    let m = b.s.model();
    assert!(m.stopped && m.proposals.is_empty());
    assert!(!fakes.sound.borrow().playing);
    b.s.command(UiCommand::SetSquawk(1234));
    b.s.command(UiCommand::PttDown(PttKind::Radio));
    b.run(40.0);
    let m = b.s.model();
    assert_eq!(m.radios, before.radios);
    assert!(m.proposals.is_empty() && !fakes.sound.borrow().playing);
    assert_eq!(fakes.sound.borrow().begun, 0);
    assert!(b.has("Está tudo parado"));

    b.s.command(UiCommand::Resume);
    b.run(3.0);
    b.s.command(UiCommand::SetSquawk(1234));
    b.run(1.0);
    assert_eq!(b.s.model().aircraft.unwrap().squawk, Some(1234));
}

/// The demo aircraft behind another door: it accepts commands and ignores them.
struct Deaf(DemoSim, Vec<String>);

impl SimLink for Deaf {
    fn poll(&mut self, now: f64, out: &mut Vec<SimEvent>) {
        self.0.poll(now, out);
    }
    fn request_airport(&mut self, icao: &str) {
        self.0.request_airport(icao);
    }
    fn execute(&mut self, _: &ApprovedCommand) -> Result<(), String> {
        Ok(())
    }
    fn warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.1)
    }
}

#[test]
fn a_radio_that_does_not_change_is_reported_after_three_seconds() {
    let link = Box::new(Deaf(DemoSim::new(0), vec!["Aviso do simulador.".into()]));
    let mut b = Bench::sim(link, Deps::default(), Settings::default());
    b.run(2.0);
    let m = b.s.model();
    assert!(!m.demo && m.time_scale == 1.0 && m.pm_level == 1);
    b.s.command(UiCommand::SetTimeScale(30.0));
    assert_eq!(b.s.model().time_scale, 1.0);
    b.s.command(UiCommand::Swap { com: 1 });
    b.run(2.5);
    assert!(!b.has("não confirmou"));
    b.run(1.0);
    assert!(b.has("O simulador não confirmou"), "{}", b.text());
    let alerts = |b: &Bench| {
        b.s.model()
            .alerts
            .contains(&"Aviso do simulador.".to_string())
    };
    b.run(15.0);
    assert!(alerts(&b));
    b.run(15.0);
    assert!(!alerts(&b) && b.has("Aviso do simulador."));
}

#[test]
fn a_failed_radio_refuses_the_command() {
    let mut b = Bench::demo(0, Deps::default(), Settings::default());
    b.run(2.0);
    b.s.command(UiCommand::SetPmLevel(1));
    b.s.demo_sim().unwrap().inject(Fault::RadioFailure);
    b.s.command(UiCommand::Swap { com: 1 });
    assert!(b.has("O simulador recusou"), "{}", b.text());
}

#[test]
fn the_flight_survives_a_lost_connection() {
    let mut b = Bench::demo(0, Deps::default(), Settings::default());
    b.s.command(UiCommand::SetTimeScale(20.0));
    b.until(30.0, |b| b.s.model().assigned_squawk.is_some());
    let before = b.s.model();
    b.s.demo_sim().unwrap().inject(Fault::Disconnect);
    b.run(1.0);
    assert!(matches!(b.s.model().conn, Conn::Lost { .. }));
    b.run(3.0);
    b.s.demo_sim().unwrap().inject(Fault::Reconnect);
    b.run(1.0);
    let after = b.s.model();
    assert!(matches!(after.conn, Conn::Connected { .. }));
    assert_eq!(after.assigned_squawk, before.assigned_squawk);
    assert!(after.strips.len() >= before.strips.len());
    b.s.command(UiCommand::SetTimeScale(60.0));
    b.until(200.0, |b| b.s.parked_at().is_some());
}

#[test]
fn speech_goes_in_and_out_through_the_voice() {
    let fakes = Fakes::new();
    let mut b = Bench::demo(0, fakes.deps(), Settings::default());
    b.run(2.0);
    b.s.command(UiCommand::SetPmLevel(1));
    b.run(20.0);
    b.s.command(UiCommand::Swap { com: 1 });
    b.run(3.0);
    assert!(fakes.voice.borrow().warmed > 0);

    // The button opens the microphone, and nothing sounds until the pilot was understood.
    b.s.command(UiCommand::PttDown(PttKind::Radio));
    assert_eq!(b.s.model().voice, VoiceStatus::Loading);
    fakes.sound.borrow_mut().recording = true;
    assert_eq!(b.s.model().voice, VoiceStatus::Listening);
    b.run(1.0);
    assert!(!fakes.sound.borrow().playing);
    let say = b.s.model().cues[0].say.clone();
    fakes.voice.borrow_mut().hears.push(say.clone());
    b.s.command(UiCommand::PttUp(PttKind::Radio));
    b.run(0.5);
    assert!(!fakes.voice.borrow().hints.is_empty());
    assert!(
        b.lines()
            .iter()
            .any(|l| l.speaker == Speaker::Pilot && l.text == say)
    );
    b.until(5.0, |_| fakes.sound.borrow().playing);
    let spoken = fakes.voice.borrow().spoken.clone();
    let (voice, speed, text) = spoken.last().unwrap();
    assert!(*voice < 10 && (0.5..2.0).contains(speed));
    assert!(!text.contains("ZZ-DMO"), "{text}");
    let clip = fakes.sound.borrow().clips.last().cloned().unwrap();
    assert!(clip.effect.is_some(), "a station has the radio effect");

    // Silence, and noise that means nothing, are not transmitted.
    for heard in ["", "banana window tomorrow"] {
        fakes.voice.borrow_mut().hears.push(heard.into());
        let pilots = b.count(&Speaker::Pilot);
        b.s.command(UiCommand::PttDown(PttKind::Radio));
        b.run(1.0);
        b.s.command(UiCommand::PttUp(PttKind::Radio));
        b.run(1.0);
        assert_eq!(b.count(&Speaker::Pilot), pilots);
        assert!(b.lines().last().unwrap().text.contains("Pode repetir?"));
        b.until(5.0, |_| fakes.sound.borrow().playing);
        let clip = fakes.sound.borrow().clips.last().cloned().unwrap();
        assert!(clip.effect.is_none(), "the intercom is clean");
    }
}

#[test]
fn above_twice_the_speed_there_is_only_text() {
    let fakes = Fakes::new();
    let mut b = Bench::demo(0, fakes.deps(), Settings::default());
    b.until(5.0, |_| fakes.sound.borrow().playing);
    b.s.command(UiCommand::SetTimeScale(10.0));
    assert!(!fakes.sound.borrow().playing);
    let spoken = fakes.voice.borrow().spoken.len();
    b.run(10.0);
    b.s.command(UiCommand::SetTimeScale(20.0));
    assert_eq!(fakes.voice.borrow().spoken.len(), spoken);
    let told = b.lines();
    let told = told.iter().filter(|l| l.text.contains("Acima de 2"));
    assert_eq!(told.count(), 1);
}

#[test]
fn a_voice_that_dies_leaves_the_flight_in_text() {
    let fakes = Fakes::new();
    let mut b = Bench::demo(0, fakes.deps(), Settings::default());
    b.until(5.0, |_| !fakes.voice.borrow().spoken.is_empty());
    fakes.voice.borrow_mut().dead = true;
    b.until(120.0, |b| b.s.model().assigned_squawk.is_some());
    assert!(matches!(b.s.model().voice, VoiceStatus::Unavailable(_)));
    assert!(b.has("A voz falhou"), "{}", b.text());
    b.s.command(UiCommand::PttDown(PttKind::Radio));
    assert!(b.has("Escreva a mensagem"));
    assert_eq!(fakes.sound.borrow().begun, 0);
}

#[test]
fn installing_the_voice_shows_the_progress() {
    let fakes = Fakes::new();
    fakes.voice.borrow_mut().missing = true;
    let mut b = Bench::new(Session::idle(fakes.deps(), Settings::default()));
    b.run(1.0);
    assert_eq!(b.s.model().conn, Conn::Idle);
    assert_eq!(b.s.model().voice, VoiceStatus::NotInstalled);
    b.s.command(UiCommand::InstallVoice(Lang::En));
    b.run(0.2);
    assert_eq!(b.s.model().voice, VoiceStatus::Downloading(40));
    fakes.voice.borrow_mut().missing = false;
    b.run(0.2);
    assert_eq!(b.s.model().voice, VoiceStatus::Ready);
    assert!(b.has("Voz instalada"));
}

fn ai_settings() -> Settings {
    Settings {
        ai_enabled: true,
        ..Settings::default()
    }
}

/// On the clearance frequency, with the person talking and the AI on.
fn with_ai(net: &Arc<Net>) -> Bench {
    let deps = Deps {
        ai: Some(net.deps()),
        ..Deps::default()
    };
    let mut b = Bench::demo(0, deps, ai_settings());
    b.run(2.0);
    b.s.command(UiCommand::SetPmLevel(1));
    b.run(1.0);
    b.s.command(UiCommand::Swap { com: 1 });
    b.run(1.0);
    assert_eq!(b.s.model().ai, AiStatus::Ready);
    b
}

fn answered(b: &Bench) -> bool {
    b.lines()
        .iter()
        .any(|l| matches!(l.speaker, Speaker::Atc { .. }) && l.text.contains("squawk"))
}

fn ask(b: &mut Bench) {
    let cue = b.s.model().cues[0].say.clone();
    b.radio(&cue);
}

#[test]
fn the_ai_rewords_within_the_rules() {
    let net = Net::new(Reply::Greeting);
    let mut b = with_ai(&net);
    ask(&mut b);
    assert_eq!(b.s.model().ai, AiStatus::Thinking);
    b.wait(|b| b.s.model().ai == AiStatus::Ready);
    let text = b.text();
    assert!(text.contains("good evening"), "{text}");
}

#[test]
fn a_bad_ai_never_changes_the_flight() {
    for reply in [Reply::Fail, Reply::Forbidden] {
        let net = Net::new(reply);
        let mut b = with_ai(&net);
        ask(&mut b);
        b.wait(answered);
        assert!(!b.has("cleared to land"), "{}", b.text());
        assert!(net.calls() > 0);
    }
}

#[test]
fn a_slow_ai_does_not_hold_the_step_and_loses_its_turn() {
    let net = Net::new(Reply::Slow(Duration::from_secs(3)));
    let mut b = with_ai(&net);
    ask(&mut b);
    let start = Instant::now();
    b.run(4.0);
    assert!(!answered(&b));
    b.run(1.0);
    assert!(answered(&b), "{}", b.text());
    assert!(start.elapsed() < Duration::from_secs(3), "it waited");
    // STOP also takes the turn away from it.
    ask(&mut b);
    b.s.command(UiCommand::Stop);
    assert_ne!(b.s.model().ai, AiStatus::Thinking);
}

#[test]
fn the_ai_chats_only_when_the_order_is_unknown() {
    let net = Net::new(Reply::Chat("Estamos no pátio, comandante."));
    let mut b = with_ai(&net);
    b.intercom("repete");
    assert_eq!(net.calls(), 0);
    b.intercom("que dia bonito hoje");
    b.wait(|b| b.has("Estamos no pátio"));
}

#[test]
fn the_key_is_never_shown_nor_written() {
    let folder = Folder::new("key");
    let net = Net::new(Reply::Fail);
    net.forget_key();
    let deps = Deps {
        ai: Some(net.deps()),
        store: Some(Store::open(folder.0.clone())),
        ..Deps::default()
    };
    let mut b = Bench::demo(0, deps, ai_settings());
    assert!(!b.s.model().has_api_key);
    assert!(matches!(b.s.model().ai, AiStatus::Unavailable(_)));
    b.s.command(UiCommand::SetApiKey(ApiKey(KEY.into())));
    b.s.command(UiCommand::SaveSettings(Box::new(ai_settings())));
    b.run(1.0);
    assert!(b.s.model().has_api_key);
    assert!(!format!("{:?}", b.s.model()).contains(KEY));
    for file in folder.files() {
        let bytes = std::fs::read(&file).unwrap();
        assert!(
            !String::from_utf8_lossy(&bytes).contains(KEY),
            "{file:?} has the key"
        );
    }
    b.s.command(UiCommand::ClearApiKey);
    assert!(!b.s.model().has_api_key);
}

#[test]
fn a_corrupt_settings_file_is_told_and_ignored() {
    let folder = Folder::new("corrupt");
    let mut store = Store::open(folder.0.clone());
    std::fs::write(folder.0.join("settings.json"), "{{{").unwrap();
    let settings = store.settings();
    assert_eq!(settings, Settings::default());
    let deps = Deps {
        store: Some(store),
        ..Deps::default()
    };
    let b = Bench::demo(0, deps, settings);
    assert!(b.has("estavam com defeito"));
}

#[test]
fn ai_errors_are_worded_for_the_window() {
    assert!(AiError::BadKey.to_string().contains("Chave"));
}

#[test]
fn from_the_demonstration_to_msfs_and_back() {
    let folder = Folder::new("switch");
    let dll = fake_simconnect(&folder.0);
    let store = Store::open(folder.0.join("data"));
    let deps = Deps {
        store: Some(store),
        ..Deps::default()
    };
    let missing = folder.0.join("nada.dll");
    let mut settings = Settings {
        simconnect_path: Some(missing.to_string_lossy().into()),
        ..Settings::default()
    };
    let mut b = Bench::demo(0, deps, settings.clone());
    b.s.command(UiCommand::SetTimeScale(20.0));
    b.run(3.0);
    assert!(b.s.model().demo);

    settings.simconnect_path = Some(dll.to_string_lossy().into());
    b.s.command(UiCommand::SaveSettings(Box::new(settings)));
    assert_eq!(b.s.model().pm_level, 3, "saving something else keeps it");
    b.s.command(UiCommand::UseMsfs);
    b.run(5.0);
    let m = b.s.model();
    assert!(!m.demo && m.time_scale == 1.0 && m.pm_level == 1);
    assert!(matches!(m.conn, Conn::Connected { .. }), "{:?}", m.conn);
    assert_eq!(m.aircraft.unwrap().title, "Aeronave de Teste");
    assert!(m.strips.is_empty());
    let saved = std::fs::read_to_string(folder.0.join("data/settings.json")).unwrap();
    assert!(saved.contains("\"pm_level\": 1"), "{saved}");
    // Only airports read from MSFS are kept.
    assert!(folder.0.join("data/airports/ZZAA.json").exists());

    b.s.command(UiCommand::StartDemo);
    b.run(3.0);
    let m = b.s.model();
    assert!(m.demo && m.pm_level == 3);
    assert!(matches!(m.conn, Conn::Connected { .. }));
    assert_eq!(m.airport.as_deref(), Some("ZZAA"));
}

/// Flying at 20x on the clearance frequency, with a person talking.
fn fast(deps: Deps, settings: Settings) -> Bench {
    let mut b = Bench::demo(0, deps, settings);
    b.run(2.0);
    b.s.command(UiCommand::SetPmLevel(1));
    b.run(20.0);
    b.s.command(UiCommand::Swap { com: 1 });
    b.run(3.0);
    b.s.command(UiCommand::SetTimeScale(20.0));
    b
}

fn passes(b: &mut Bench, real_s: f64) -> f64 {
    let before = b.s.now();
    b.run(real_s);
    b.s.now() - before
}

/// What the button of the next step in the window sends; false with nothing to do.
fn next_step(b: &mut Bench) -> bool {
    let m = b.s.model();
    let com = m.transmitter.unwrap();
    let radio = m.radios.iter().find(|r| r.index == com).unwrap();
    let squawk = m.assigned_squawk;
    if let Some(p) = m.proposals.first() {
        b.s.command(UiCommand::Approve(p.id));
    } else if let Some(c) = m.cues.iter().find(|c| c.primary) {
        b.radio(&c.say);
    } else if let Some(code) = squawk
        && squawk != m.aircraft.unwrap().squawk
    {
        b.s.command(UiCommand::SetSquawk(code));
    } else if let Some(s) = m.expected.filter(|s| s.freq != radio.active) {
        b.s.command(UiCommand::Tune {
            com,
            hz: s.freq,
            active: true,
        });
    } else {
        return false;
    }
    true
}

#[test]
fn the_fast_clock_waits_for_the_person() {
    let mut b = fast(Deps::default(), Settings::default());
    // It is up to the person to ask for the clearance, and nobody hurries.
    assert!(passes(&mut b, 60.0) < 61.0);
    assert!(b.s.model().clock_held);

    // Two answers: the clearance, and the change of frequency. Writing, nobody insists.
    ask(&mut b);
    b.run(1.0);
    b.s.command(UiCommand::Typing(true));
    b.run(1.0);
    let said = b.lines().len();
    b.run(90.0);
    assert_eq!(b.lines().len(), said, "{}", b.text());
    b.s.command(UiCommand::Typing(false));

    // What the copilot proposes waits for the answer too.
    b.s.command(UiCommand::SetPmLevel(2));
    for _ in 0..2 {
        ask(&mut b);
        b.run(1.0);
    }
    b.until(10.0, |b| !b.s.model().proposals.is_empty());
    assert!(b.s.model().clock_held);
    b.s.command(UiCommand::SetPmLevel(1));

    let mut left = 30;
    while b.s.model().clock_held {
        assert!(left > 0 && next_step(&mut b), "{}", b.text());
        b.run(3.0);
        left -= 1;
    }
    assert!(passes(&mut b, 1.0) > 15.0, "{}", b.text());

    // Saying a ready answer leaves what is half written in the field.
    b.s.command(UiCommand::Typing(true));
    b.radio("say again");
    assert!(passes(&mut b, 2.0) < 3.0);
    let m = b.s.model();
    assert!(m.clock_held && m.time_scale == 20.0);

    // With the copilot doing everything there is nobody to wait for.
    b.s.command(UiCommand::SetPmLevel(3));
    assert!(passes(&mut b, 2.0) > 38.0);
}

#[test]
fn a_slow_person_is_not_lost_at_a_fast_pace() {
    for level in 0..3 {
        let mut b = fast(Deps::default(), Settings::default());
        b.s.command(UiCommand::SetPmLevel(level));
        b.s.command(UiCommand::SetTimeScale(15.0));
        let mut real_s = 0.0;
        while b.s.parked_at().is_none() {
            assert!(real_s < 1500.0, "never parked\n{}", b.text());
            b.run(0.5);
            real_s += 0.5;
            if b.s.model().clock_held {
                // Reading and finding the button.
                b.run(8.0);
                real_s += 8.0;
                next_step(&mut b);
            }
        }
        assert_eq!(b.s.parked_at().as_deref(), Some("ZZBB"));
        assert!(!b.has("Perdemos contato"), "{}", b.text());
        assert!(b.s.now() > 1.5 * real_s, "{real_s}");
        assert!(!b.s.model().clock_held);
    }
}

#[test]
fn a_computer_that_slept_goes_on_from_where_it_was() {
    let mut b = Bench::demo(0, Deps::default(), Settings::default());
    b.s.command(UiCommand::SetTimeScale(60.0));
    b.run(20.0);
    let (now, before) = (b.s.now(), b.s.model().aircraft.unwrap());
    b.sleep(3.0 * 3600.0);
    b.run(0.05);
    assert!(b.s.now() - now < 4.0);
    let after = b.s.model().aircraft.unwrap();
    assert!((after.alt_ft - before.alt_ft).abs() < 500.0);
    let from = b.s.now();
    b.run(1.0);
    assert!((b.s.now() - from - 60.0).abs() < 1.0);
    b.until(120.0, |b| b.s.parked_at().is_some());
    assert_eq!(b.s.parked_at().as_deref(), Some("ZZBB"));
}

#[test]
fn flying_again_leaves_nothing_of_the_last_flight() {
    // Without a folder the audit stays in memory.
    let mut b = Bench::demo(0, Deps::default(), Settings::default());
    b.run(1.0);
    let first = b.s.model();
    b.s.command(UiCommand::SetTimeScale(60.0));
    b.until(200.0, |b| b.s.parked_at().is_some());
    let end = b.s.model();
    assert!(!end.strips.is_empty() && end.assigned_squawk.is_some());

    b.s.command(UiCommand::StartDemo);
    b.run(1.0);
    let m = b.s.model();
    assert!(m.strips.is_empty() && m.proposals.is_empty() && m.assigned_squawk.is_none());
    assert_eq!(m.log.len(), first.log.len(), "{:?}", m.log);
    assert!(m.now < 2.0 && m.log.iter().all(|l| l.t <= m.now));
    assert_eq!((m.time_scale, m.pm_level), (1.0, 3));
    assert_eq!(m.airport.as_deref(), Some("ZZAA"));
    assert_eq!(m.aircraft.unwrap().squawk, first.aircraft.unwrap().squawk);
    b.s.command(UiCommand::SetTimeScale(60.0));
    b.until(200.0, |b| b.s.parked_at().is_some());
    // Another seed.
    assert_ne!(b.s.model().assigned_squawk, end.assigned_squawk);
}

#[test]
fn the_fast_clock_waits_for_the_button_and_for_the_voice() {
    let fakes = Fakes::new();
    let mut b = fast(fakes.deps(), Settings::default());
    b.s.command(UiCommand::PttDown(PttKind::Radio));
    assert!(passes(&mut b, 2.0) < 3.0);
    let say = b.s.model().cues[0].say.clone();
    fakes.voice.borrow_mut().hears.push(say);
    b.s.command(UiCommand::PttUp(PttKind::Radio));
    // The clearance is heard, although the chosen speed is too fast for voices.
    b.until(5.0, |_| fakes.sound.borrow().playing);
    assert!(b.s.model().clock_held);
}

#[test]
fn the_level_of_the_demonstration_stays_there() {
    let folder = Folder::new("level");
    let deps = Deps {
        store: Some(Store::open(folder.0.join("data"))),
        ..Deps::default()
    };
    let settings = Settings {
        simconnect_path: Some(fake_simconnect(&folder.0).to_string_lossy().into()),
        ..Settings::default()
    };
    let mut b = Bench::demo(0, deps, settings.clone());
    // What the window does when the level is changed there.
    b.s.command(UiCommand::SetPmLevel(2));
    let with_level = Settings {
        pm_level: 2,
        ..settings
    };
    b.s.command(UiCommand::SaveSettings(Box::new(with_level.clone())));
    b.run(1.0);
    assert_eq!(b.s.model().pm_level, 2);
    b.s.command(UiCommand::UseMsfs);
    b.run(1.0);
    assert_eq!(b.s.model().pm_level, 1);
    b.s.command(UiCommand::SaveSettings(Box::new(with_level)));
    assert_eq!(b.s.model().pm_level, 1);
    let mut saved = Store::open(folder.0.join("data"));
    assert_eq!(saved.settings().pm_level, 1);
    b.s.command(UiCommand::SetPmLevel(0));
    assert_eq!(saved.settings().pm_level, 0);
}

#[test]
fn the_conversation_is_kept_only_when_asked() {
    let folder = Folder::new("history");
    let flights = || std::fs::read_dir(folder.0.join("flights")).unwrap().count();
    let deps = Deps {
        store: Some(Store::open(folder.0.clone())),
        ..Deps::default()
    };
    let mut b = Bench::demo(0, deps, Settings::default());
    b.run(2.0);
    b.s.command(UiCommand::SetPmLevel(1));
    b.radio("canary one, request taxi");
    b.intercom("canary two");
    assert_eq!(flights(), 0);
    let keep = Settings {
        save_history: true,
        ..Settings::default()
    };
    b.s.command(UiCommand::SaveSettings(Box::new(keep)));
    b.intercom("canary three");
    assert_eq!(flights(), 1);
    for file in folder.files() {
        let text = std::fs::read_to_string(&file).unwrap();
        let conversation = file.parent().unwrap().ends_with("flights");
        assert_eq!(text.contains("canary"), conversation, "{file:?}");
        assert!(!text.contains("canary one") && !text.contains("canary two"));
    }
    std::fs::write(folder.0.join("flights/old.jsonl"), "{}").unwrap();
    b.s.command(UiCommand::ClearHistory);
    assert!(b.has("apagado"));
    // The one of the current flight starts again.
    assert_eq!(flights(), 1);
    assert!(folder.0.join("audit.jsonl").exists() && folder.0.join("settings.json").exists());
}

#[test]
fn a_missing_microphone_is_told_once() {
    let fakes = Fakes::new();
    fakes.sound.borrow_mut().no_microphone = true;
    let mut b = Bench::demo(0, fakes.deps(), Settings::default());
    b.run(1.0);
    b.s.command(UiCommand::PttDown(PttKind::Radio));
    b.run(1.0);
    b.s.command(UiCommand::PttUp(PttKind::Radio));
    b.run(7.0);
    let told = b.lines();
    let told = told.iter().filter(|l| l.text.contains("microfone"));
    assert_eq!(told.count(), 1);
    assert!(!b.has("Não entendi"), "{}", b.text());
}

#[test]
fn a_missing_simconnect_is_explained_step_by_step() {
    let (short, steps) = atc_app::session::explain("SimConnect.dll não encontrada: x");
    // The window looks for these words.
    assert!(short.starts_with("Falta a SimConnect.dll") && short.lines().count() == 2);
    let why = format!("{short} {steps}");
    for part in ["gratuita", "docs.flightsimulator.com", "README", "1)", "3)"] {
        assert!(why.contains(part), "{part}");
    }
}

#[test]
fn msfs_can_be_opened_again_after_a_flight() {
    let folder = Folder::new("again");
    let settings = Settings {
        simconnect_path: Some(fake_simconnect(&folder.0).to_string_lossy().into()),
        ..Settings::default()
    };
    let mut b = Bench::new(Session::idle(Deps::default(), settings));
    for _ in 0..3 {
        b.s.command(UiCommand::UseMsfs);
        b.run(5.0);
        let m = b.s.model();
        assert!(matches!(m.conn, Conn::Connected { .. }), "{:?}", m.conn);
        assert!(m.now < 6.0 && m.strips.is_empty());
    }
}
