//! Files on disk, in a temporary folder.

use std::fs;
use std::path::PathBuf;

use atc_app::store::Store;
use atc_contracts::atc::{LogLine, Speaker};
use atc_contracts::guard::{AuditOutcome, AuditRecord};
use atc_contracts::ui::Settings;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("atc-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Self(dir)
    }

    fn names(&self, sub: &str) -> Vec<String> {
        fs::read_dir(self.0.join(sub))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn settings_and_airports_come_back() {
    let dir = Folder::new("ok");
    let mut s = Store::open(dir.0.clone());
    assert_eq!(s.settings(), Settings::default());
    let new = Settings {
        pm_level: 2,
        ..Settings::default()
    };
    s.save_settings(&new).unwrap();
    s.save_settings(&new).unwrap();
    let raw = atc_airport::synthetic::alpha();
    s.save_airport(&raw);
    let mut again = Store::open(dir.0.clone());
    assert_eq!(again.settings(), new);
    // Decimals may move by the last bit.
    let back = again.airport("ZZAA").unwrap();
    assert_eq!(
        (&back.freqs, back.paths.len()),
        (&raw.freqs, raw.paths.len())
    );
    assert_eq!(again.airport("ZZBB"), None);
    assert_eq!(again.take_warnings(), Vec::<String>::new());
    // No temporary file is left.
    assert_eq!(dir.names("airports"), ["ZZAA.json"]);
}

#[test]
fn corrupt_files_are_set_aside_with_a_warning() {
    let dir = Folder::new("corrupt");
    let mut s = Store::open(dir.0.clone());
    fs::write(dir.0.join("settings.json"), "{\"pm_level\": 2, ").unwrap();
    fs::write(dir.0.join("airports/ZZAA.json"), [0xFF, 0, 1]).unwrap();
    assert_eq!(s.settings(), Settings::default());
    assert_eq!(s.airport("ZZAA"), None);
    assert_eq!(s.take_warnings().len(), 2);
    let kept = |names: Vec<String>| names.iter().any(|n| n.ends_with(".corrompido"));
    assert!(kept(dir.names("")) && kept(dir.names("airports")));
    s.save_settings(&Settings::default()).unwrap();
    assert_eq!(s.settings(), Settings::default());
    assert!(s.take_warnings().is_empty());
}

#[test]
fn odd_values_and_names_are_refused() {
    let dir = Folder::new("odd");
    let mut s = Store::open(dir.0.clone());
    let text = r#"{"pm_level":9,"ui_scale":0,"volume":7,"voice_idle_s":0,"ptt_radio":{"Key":1}}"#;
    fs::write(dir.0.join("settings.json"), text).unwrap();
    let got = s.settings();
    assert_eq!(
        (got.pm_level, got.volume, got.voice_idle_s),
        (1, 0.8, 90),
        "{got:?}"
    );
    // Each one by the name it has on the screen.
    let told = s.take_warnings();
    assert_eq!(told.len(), 5, "{told:?}");
    for name in ["Copiloto", "Tamanho do texto", "Volume", "Falar no rádio"] {
        let quoted = format!("\"{name}\"");
        assert_eq!(
            told.iter().filter(|t| t.contains(&quoted)).count(),
            1,
            "{told:?}"
        );
    }
    assert_eq!(got.ptt_radio, Settings::default().ptt_radio);
    for icao in ["../x", "", "CON", "COM1", "a", "TOOLONGCODE"] {
        let mut raw = atc_airport::synthetic::alpha();
        raw.icao = icao.into();
        s.save_airport(&raw);
        assert_eq!(s.airport(icao), None);
    }
    assert!(dir.names("airports").is_empty());
}

#[test]
fn audit_and_flight_are_lines_and_audit_failure_is_reported() {
    let dir = Folder::new("lines");
    let mut s = Store::open(dir.0.clone());
    let record = AuditRecord {
        id: 1,
        t: Some(2.0),
        proposal: None,
        request: None,
        pm_level: 1,
        outcome: AuditOutcome::Proposed,
    };
    assert!(s.audit(&record) && s.audit(&record));
    let audit = fs::read_to_string(dir.0.join("audit.jsonl")).unwrap();
    assert_eq!(audit.lines().count(), 2);
    s.start_flight(true);
    s.log(&LogLine {
        t: 1.0,
        speaker: Speaker::Pilot,
        freq: None,
        text: "olá".into(),
    });
    let flights = dir.names("flights");
    assert_eq!(flights.len(), 1);
    let text = fs::read_to_string(dir.0.join("flights").join(&flights[0])).unwrap();
    assert!(text.contains("olá") && text.ends_with('\n'));

    // Another copy has its own audit, and every run its own mark.
    let mut other = Store::open(dir.0.clone());
    assert!(other.audit(&record));
    let theirs = fs::read_to_string(dir.0.join("audit-2.jsonl")).unwrap();
    let run = |text: &str| {
        let line: serde_json::Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
        line["run"].as_str().unwrap().to_string()
    };
    assert_ne!(run(&audit), run(&theirs));
    drop((s, other));

    // The audit cannot be written over a folder.
    fs::remove_file(dir.0.join("audit.jsonl")).unwrap();
    fs::create_dir(dir.0.join("audit.jsonl")).unwrap();
    let mut s = Store::open(dir.0.clone());
    assert!(!s.audits() && !s.audit(&record));
    assert_eq!(s.take_warnings().len(), 1);
    let mut nowhere = Store::nowhere();
    assert!(!nowhere.audit(&record));
    assert!(nowhere.save_settings(&Settings::default()).is_err());
}

#[test]
fn only_the_newest_flights_are_kept() {
    let dir = Folder::new("many");
    fs::create_dir_all(dir.0.join("flights")).unwrap();
    for i in 0..60 {
        fs::write(dir.0.join(format!("flights/{i:03}.jsonl")), "").unwrap();
    }
    fs::write(dir.0.join("flights/a.corrompido"), "").unwrap();
    Store::open(dir.0.clone());
    assert_eq!(dir.names("flights").len(), 51);
}
