//! Reader of `.PLN` flight plans.
//! Format: docs.flightsimulator.com/html/Content_Configuration/Flights_And_Missions/Flight_Plan_Definitions.htm

use std::io::Read;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use atc_contracts::atc::Origin;
use atc_contracts::geo::LatLon;
use atc_contracts::sim::{FlightPlan, FlightRules, Waypoint};

pub const MAX_PLN_BYTES: usize = 4 << 20;
pub const MAX_WAYPOINTS: usize = 500;
/// A plan is usually read within this time, so it arrives with the poll that asked for it.
const WAIT: Duration = Duration::from_millis(30);
/// After this long the file is slow, and polls stop waiting for it.
const WAIT_FOR_S: f64 = 2.0;

const TOO_BIG: &str = "o plano de voo tem mais de 4 MB";

/// Reads plans in a thread of its own: the file may be big, or in a folder that answers slowly.
pub(super) struct PlanReader {
    ask: Sender<String>,
    answers: Receiver<Result<FlightPlan, String>>,
    /// When the file being read was asked for.
    since: Option<f64>,
    /// File to read next; only the newest matters.
    next: Option<String>,
}

impl PlanReader {
    /// Waits for the thread to start, which a DLL being loaded elsewhere can delay.
    pub fn start() -> Self {
        let (ask, asked) = mpsc::channel::<String>();
        let (answer, answers) = mpsc::channel();
        let (ready, started) = mpsc::channel();
        thread::spawn(move || {
            let _ = ready.send(());
            // Ends when the link is dropped.
            for path in asked {
                if answer.send(load(&path)).is_err() {
                    break;
                }
            }
        });
        let _ = started.recv();
        PlanReader {
            ask,
            answers,
            since: None,
            next: None,
        }
    }

    pub fn want(&mut self, path: String) {
        if !path.is_empty() {
            self.next = Some(path);
        }
    }

    /// The plan, when it is ready; waits a moment for a file that was just asked for.
    pub fn poll(&mut self, now: f64) -> Option<Result<FlightPlan, String>> {
        if self.since.is_none() {
            // A dead thread shows up as a disconnected answer below.
            let _ = self.ask.send(self.next.take()?);
            self.since = Some(now);
        }
        let young = self.since.is_some_and(|t| now - t < WAIT_FOR_S);
        let wait = if young { WAIT } else { Duration::ZERO };
        let result = match self.answers.recv_timeout(wait) {
            Err(RecvTimeoutError::Timeout) => return None,
            Err(RecvTimeoutError::Disconnected) => Err("a leitura do arquivo falhou".into()),
            Ok(r) => r,
        };
        self.since = None;
        Some(result)
    }
}

/// Reads the file the simulator named; only an absolute `.pln` path is opened.
pub(super) fn load(path: &str) -> Result<FlightPlan, String> {
    let p = Path::new(path);
    if !p.is_absolute() || !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pln")) {
        return Err("o simulador não informou o caminho completo de um arquivo .PLN".into());
    }
    let failed = |e| format!("não foi possível ler o plano de voo: {e}");
    // Refused before reading; `take` covers a file that grows meanwhile.
    if std::fs::metadata(p).map_err(failed)?.len() > MAX_PLN_BYTES as u64 {
        return Err(TOO_BIG.into());
    }
    let file = std::fs::File::open(p).map_err(failed)?;
    let mut bytes = Vec::new();
    file.take(MAX_PLN_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    parse_pln(&bytes)
}

/// Fields that are missing or malformed become `None`; only a file that is not a flight plan is an error.
pub fn parse_pln(bytes: &[u8]) -> Result<FlightPlan, String> {
    if bytes.len() > MAX_PLN_BYTES {
        return Err(TOO_BIG.into());
    }
    let doc = without_comments(&String::from_utf8_lossy(bytes));
    let plan = element(&doc, "FlightPlan.FlightPlan")
        .ok_or("o arquivo não é um plano de voo do MSFS")?
        .1;

    let mut waypoints = Vec::new();
    let mut rest = plan;
    while let Some((attrs, body, after)) = split_element(rest, "ATCWaypoint") {
        let ident = value(body, "ICAOIdent").or_else(|| attribute(attrs, "id"));
        if let Some(id) = ident {
            if waypoints.len() == MAX_WAYPOINTS {
                return Err("o plano de voo tem mais de 500 pontos".into());
            }
            let pos = value(body, "WorldPosition").and_then(|v| position(&v));
            waypoints.push(Waypoint { id, pos });
        }
        rest = after;
    }

    Ok(FlightPlan {
        rules: value(plan, "FPType").and_then(|v| match v.as_str() {
            "IFR" => Some(FlightRules::Ifr),
            "VFR" => Some(FlightRules::Vfr),
            _ => None,
        }),
        origin: value(plan, "DepartureID").and_then(airport),
        destination: value(plan, "DestinationID").and_then(airport),
        cruise_ft: value(plan, "CruisingAlt")
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|ft| (1.0..=100_000.0).contains(ft))
            .map(|ft| ft.round() as i32),
        waypoints,
        source: Origin::Simulator,
    })
}

fn without_comments(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((before, after)) = rest.split_once("<!--") {
        out.push_str(before);
        rest = after.split_once("-->").map_or("", |(_, r)| r);
    }
    out + rest
}

/// First `<name ...>...</name>`: attributes and content.
fn element<'a>(s: &'a str, name: &str) -> Option<(&'a str, &'a str)> {
    split_element(s, name).map(|(attrs, body, _)| (attrs, body))
}

/// Same, plus the text after the element. Elements of the same name never nest in a plan.
fn split_element<'a>(s: &'a str, name: &str) -> Option<(&'a str, &'a str, &'a str)> {
    let open = format!("<{name}");
    let mut from = 0;
    loop {
        let start = from + s[from..].find(&open)? + open.len();
        let tail = &s[start..];
        // "<ATCWaypointType>" also starts with "<ATCWaypoint".
        if !tail.starts_with(|c: char| c == '>' || c == '/' || c.is_whitespace()) {
            from = start;
            continue;
        }
        let (attrs, after) = tail.split_once('>')?;
        if let Some(attrs) = attrs.strip_suffix('/') {
            return Some((attrs, "", after));
        }
        let (body, after) = after.split_once(&format!("</{name}>"))?;
        return Some((attrs, body, after));
    }
}

fn value(s: &str, name: &str) -> Option<String> {
    clean(element(s, name)?.1)
}

fn attribute(attrs: &str, name: &str) -> Option<String> {
    let after = attrs.split_once(&format!("{name}=\""))?.1;
    clean(after.split_once('"')?.0)
}

/// Decodes entities, drops control characters and limits the length.
fn clean(s: &str) -> Option<String> {
    let s = s
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&");
    let s: String = s
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    (!s.is_empty()).then_some(s)
}

fn airport(id: String) -> Option<String> {
    super::valid_icao(&id)
}

/// `N53° 53' 55.87",W166° 32' 40.78",+000000.00`
fn position(s: &str) -> Option<LatLon> {
    let mut parts = s.split(',');
    Some(LatLon {
        lat: angle(parts.next()?, 'N', 'S', 90.0)?,
        lon: angle(parts.next()?, 'E', 'W', 180.0)?,
    })
}

fn angle(s: &str, positive: char, negative: char, limit: f64) -> Option<f64> {
    let s = s.trim();
    let sign = if s.starts_with(positive) {
        1.0
    } else if s.starts_with(negative) {
        -1.0
    } else {
        return None;
    };
    let mut n = s[1..]
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter(|p| !p.is_empty())
        .map(str::parse::<f64>);
    let mut next = || n.next().transpose().ok();
    let degrees = next()??;
    let (min, sec) = (next()?.unwrap_or(0.0), next()?.unwrap_or(0.0));
    let v = degrees + min / 60.0 + sec / 3600.0;
    (min < 60.0 && sec <= 60.0 && v <= limit).then_some(sign * v)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<SimBase.Document Type="AceXML" version="1,0">
  <Descr>AceXML Document</Descr>
  <FlightPlan.FlightPlan>
    <Title>ZZAA to ZZBB</Title>
    <!-- <FPType>VFR</FPType> -->
    <FPType>IFR</FPType>
    <CruisingAlt>9000.000</CruisingAlt>
    <DepartureID>ZZAA</DepartureID>
    <DestinationID>ZZBB</DestinationID>
    <ATCWaypoint id="ZZAA">
      <ATCWaypointType>Airport</ATCWaypointType>
      <WorldPosition>S30° 0' 0.00",W20° 30' 36.00",+000300.00</WorldPosition>
      <ICAO><ICAOIdent>ZZAA</ICAOIdent></ICAO>
    </ATCWaypoint>
    <ATCWaypoint id="A &amp; B">
      <ATCWaypointType>User</ATCWaypointType>
      <WorldPosition>quebrado</WorldPosition>
    </ATCWaypoint>
  </FlightPlan.FlightPlan>
</SimBase.Document>"#;

    #[test]
    fn reads_a_plan() {
        let p = parse_pln(PLAN.as_bytes()).unwrap();
        assert_eq!(p.rules, Some(FlightRules::Ifr));
        assert_eq!(p.origin.as_deref(), Some("ZZAA"));
        assert_eq!(p.destination.as_deref(), Some("ZZBB"));
        assert_eq!(p.cruise_ft, Some(9000));
        assert_eq!(p.source, Origin::Simulator);
        assert_eq!(p.waypoints.len(), 2);
        let pos = p.waypoints[0].pos.unwrap();
        assert!((pos.lat + 30.0).abs() < 1e-9 && (pos.lon + 20.51).abs() < 1e-9);
        assert_eq!(p.waypoints[1].id, "A & B");
        assert_eq!(p.waypoints[1].pos, None);
    }

    #[test]
    fn missing_fields_are_none_and_garbage_is_an_error() {
        let p = parse_pln(b"<FlightPlan.FlightPlan><FPType>NONE</FPType><DepartureID/><CruisingAlt>x</CruisingAlt></FlightPlan.FlightPlan>").unwrap();
        assert_eq!(
            (p.rules, p.origin, p.destination, p.cruise_ft),
            (None, None, None, None)
        );
        for bad in ["", "<FlightPlan.FlightPlan>", "<a>b</a>", "<!-- <"] {
            assert!(parse_pln(bad.as_bytes()).is_err(), "{bad}");
        }
        assert!(parse_pln(&vec![b' '; MAX_PLN_BYTES + 1]).is_err());
        let many = |n| {
            let points = "<ATCWaypoint id=\"A\"/>".repeat(n);
            format!("<FlightPlan.FlightPlan>{points}</FlightPlan.FlightPlan>")
        };
        assert!(parse_pln(many(MAX_WAYPOINTS).as_bytes()).is_ok());
        assert!(parse_pln(many(MAX_WAYPOINTS + 1).as_bytes()).is_err());
        // Any cut of a valid file must be handled without a panic.
        for end in 0..PLAN.len() {
            let _ = parse_pln(&PLAN.as_bytes()[..end]);
        }
        assert!(load("plano.pln").is_err());
        assert!(load("C:\\plano.txt").is_err());
    }
}
