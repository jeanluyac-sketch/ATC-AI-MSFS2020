//! Diagnosis of the first run against the real simulator, written for someone who will only send it back.

use std::fmt::Write as _;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use atc_airport::{Airport, CalibrationStatus, HeadingRef};
use atc_contracts::geo::distance_nm;
use atc_contracts::raw::RawAirport;
use atc_contracts::sim::{AirportRef, SimEvent, SimLink};

use super::MsfsLink;
use super::data::{Sample, Value, frequency, from_bcd};
use super::session::{Group, dotted, group_name};

const POLL_EVERY: Duration = Duration::from_millis(50);
const PROGRESS_EVERY_S: u64 = 10;

/// SIMCONNECT_EXCEPTION, in the order of its page.
const EXCEPTIONS: [&str; 44] = [
    "NONE",
    "ERROR",
    "SIZE_MISMATCH",
    "UNRECOGNIZED_ID",
    "UNOPENED",
    "VERSION_MISMATCH",
    "TOO_MANY_GROUPS",
    "NAME_UNRECOGNIZED",
    "TOO_MANY_EVENT_NAMES",
    "EVENT_ID_DUPLICATE",
    "TOO_MANY_MAPS",
    "TOO_MANY_OBJECTS",
    "TOO_MANY_REQUESTS",
    "WEATHER_INVALID_PORT",
    "WEATHER_INVALID_METAR",
    "WEATHER_UNABLE_TO_GET_OBSERVATION",
    "WEATHER_UNABLE_TO_CREATE_STATION",
    "WEATHER_UNABLE_TO_REMOVE_STATION",
    "INVALID_DATA_TYPE",
    "INVALID_DATA_SIZE",
    "DATA_ERROR",
    "INVALID_ARRAY",
    "CREATE_OBJECT_FAILED",
    "LOAD_FLIGHTPLAN_FAILED",
    "OPERATION_INVALID_FOR_OBJECT_TYPE",
    "ILLEGAL_OPERATION",
    "ALREADY_SUBSCRIBED",
    "INVALID_ENUM",
    "DEFINITION_ERROR",
    "DUPLICATE_ID",
    "DATUM_ID",
    "OUT_OF_BOUNDS",
    "ALREADY_CREATED",
    "OBJECT_OUTSIDE_REALITY_BUBBLE",
    "OBJECT_CONTAINER",
    "OBJECT_AI",
    "OBJECT_ATC",
    "OBJECT_SCHEDULE",
    "JETWAY_DATA",
    "ACTION_NOT_FOUND",
    "NOT_AN_ACTION",
    "INCORRECT_ACTION_PARAMS",
    "GET_INPUT_EVENT_FAILED",
    "SET_INPUT_EVENT_FAILED",
];

/// What the simulator answered while the report listened.
#[derive(Default)]
struct Heard {
    sim: Option<String>,
    lost: Vec<String>,
    list: Option<Vec<AirportRef>>,
    asked: bool,
    airport: Option<Box<RawAirport>>,
    missing: bool,
    warnings: Vec<String>,
}

/// Listens to the simulator for `seconds` and describes in Portuguese what came. Sends no command to the
/// aircraft, and leaves out registration, flight number, file paths and the exact position.
pub fn report(path: Option<&Path>, seconds: u32, progress: &mut dyn FnMut(&str)) -> String {
    let mut text = String::from("RELATÓRIO DE DIAGNÓSTICO DO MSFS 2020\n");
    let opened = MsfsLink::find(path).and_then(|dll| {
        let size = dll.metadata().map_or(0, |m| m.len());
        let link = MsfsLink::load(&dll)
            // The folder may have the name of the user.
            .map_err(|e| e.replace(&dll.display().to_string(), "a SimConnect.dll"))?;
        Ok((link, size))
    });
    let (mut link, dll_size) = match opened {
        Ok(v) => v,
        Err(e) => {
            let _ = writeln!(text, "\nNão foi possível começar: {e}");
            return text;
        }
    };
    let heard = listen(&mut link, seconds, progress);
    progress("Pronto.");
    write_all(&mut text, &link, &heard, dll_size, seconds);
    text
}

fn listen(link: &mut MsfsLink, seconds: u32, progress: &mut dyn FnMut(&str)) -> Heard {
    let mut heard = Heard::default();
    let mut events = Vec::new();
    let start = Instant::now();
    let total = u64::from(seconds);
    let mut next = PROGRESS_EVERY_S;
    progress("Procurando o simulador. Deixe o MSFS aberto, dentro de um voo.");
    while start.elapsed().as_secs() < total {
        link.poll(start.elapsed().as_secs_f64(), &mut events);
        heard.warnings.append(&mut link.warnings());
        for e in events.drain(..) {
            match e {
                SimEvent::Connected { sim } => {
                    progress("Conectado. Lendo os dados do avião e a lista de aeroportos.");
                    heard.sim = Some(sim);
                }
                SimEvent::Disconnected { reason } => {
                    progress("A ligação com o simulador caiu.");
                    heard.lost.push(reason);
                }
                SimEvent::AirportList(l) => heard.list = Some(l),
                SimEvent::Airport(a) => {
                    progress("Aeroporto lido.");
                    heard.airport = Some(a);
                }
                SimEvent::AirportMissing(_) => heard.missing = true,
                _ => {}
            }
        }
        let here = link.session.as_ref().and_then(|s| s.position());
        if let (false, Some(here), Some(list)) = (heard.asked, here, &heard.list)
            && let Some(near) = list
                .iter()
                .min_by(|a, b| distance_nm(a.pos, here).total_cmp(&distance_nm(b.pos, here)))
        {
            progress("Lendo o aeroporto mais próximo.");
            link.request_airport(&near.icao);
            heard.asked = true;
        }
        let passed = start.elapsed().as_secs();
        if passed >= next && passed < total {
            next = passed + PROGRESS_EVERY_S;
            progress(&format!("Faltam {} segundos.", total - passed));
        }
        sleep(POLL_EVERY);
    }
    heard
}

fn write_all(text: &mut String, link: &MsfsLink, heard: &Heard, dll_size: u64, seconds: u32) {
    // Writing to a String cannot fail.
    macro_rules! line {
        ($($t:tt)*) => { let _ = writeln!(text, $($t)*); };
    }
    let session = link.session.as_ref();
    let diary = session.map_or(&link.diary, |s| &s.diary);

    line!("Programa: {}", env!("CARGO_PKG_VERSION"));
    line!("Tempo de escuta: {seconds} s");
    line!(
        "Simulador: {}",
        heard.sim.as_deref().unwrap_or("não respondeu")
    );
    line!(
        "SimConnect: {}; arquivo SimConnect.dll com {dll_size} bytes",
        diary
            .simconnect
            .map_or("versão não informada".into(), dotted)
    );
    for reason in &heard.lost {
        line!("Ligação perdida: {reason}");
    }
    if heard.sim.is_none() {
        line!(
            "\nO programa não conseguiu falar com o simulador. Abra o MSFS 2020, entre num voo e repita."
        );
    }

    line!("\nVARIÁVEIS (nome: situação; valor bruto; valor interpretado)");
    line!(
        "A posição está arredondada para 1 grau; matrícula, número de voo e nome do aeroporto foram omitidos."
    );
    match session {
        Some(s) => {
            for (i, g) in s.groups.iter().enumerate() {
                line!("[{}]", group_name(i as u32 + 1));
                write_group(text, g);
            }
        }
        None => {
            line!("sem ligação no fim da escuta");
        }
    }

    line!("\nPACOTES DE AEROPORTO (número do pacote, tipo do dado: quantidade, tamanho em bytes)");
    for ((recv, kind), (count, min, max)) in &diary.facilities {
        let kind = kind.map_or("fim".into(), |k| format!("dado {k}"));
        line!("{recv}, {kind}: {count}, de {min} a {max}");
    }
    if diary.facilities.is_empty() {
        line!("nenhum");
    }

    line!("\nLISTA DE AEROPORTOS");
    for (size, rows) in &diary.list_rows {
        line!("{rows} linhas de {size} bytes");
    }
    match &heard.list {
        Some(l) => {
            line!("{} aeroportos aproveitados", l.len());
        }
        None => {
            line!("não recebida");
        }
    }

    line!("\nAEROPORTO MAIS PRÓXIMO");
    match &heard.airport {
        Some(raw) => write_airport(text, raw),
        None => {
            line!(
                "{}",
                match (heard.missing, heard.asked) {
                    (true, _) => "o simulador não mandou os dados",
                    (_, true) => "a leitura não terminou a tempo; repita com mais tempo",
                    _ => "não foi pedido: faltou a posição ou a lista",
                }
            );
        }
    }

    line!("\nERROS INFORMADOS PELO SIMULADOR");
    for e in &diary.exceptions {
        let code = e.split(' ').next().and_then(|c| c.parse::<usize>().ok());
        let name = code.and_then(|c| EXCEPTIONS.get(c)).unwrap_or(&"?");
        line!("{name} {e}");
    }
    let stats = link.stats();
    line!(
        "total: {}; pacotes descartados: {}",
        stats.exceptions,
        stats.discarded
    );

    line!("\nAVISOS");
    for w in &heard.warnings {
        line!("- {w}");
    }
    if heard.warnings.is_empty() {
        line!("nenhum");
    }
}

fn write_group(text: &mut String, g: &Group) {
    let impossible = g.last.as_ref().map(Sample::impossible).unwrap_or_default();
    for (d, refused) in g.fields.iter().zip(&g.refused) {
        let raw = g.last.as_ref().and_then(|s| s.raw(d.name));
        let shown = match raw {
            _ if *refused => "recusada".into(),
            None => "sem valor".into(),
            Some(Value::Num(v)) if impossible.contains(&d.name) => {
                format!(
                    "sem valor; {}; impossível, ignorado",
                    raw_number(d.name, *v)
                )
            }
            Some(Value::Num(v)) => format!(
                "ok; {}; {}",
                raw_number(d.name, *v),
                interpreted(d.name, d.unit.unwrap_or(""), *v)
            ),
            Some(Value::Text(s)) if s.is_empty() => "ok; vazio".into(),
            Some(Value::Text(_)) if private_text(d.name) => "ok; preenchido (omitido)".into(),
            Some(Value::Text(s)) => format!("ok; \"{s}\""),
        };
        let _ = writeln!(text, "{}: {shown}", d.name);
    }
}

fn private_text(name: &str) -> bool {
    // The station identifier would tell which airport it is.
    matches!(name, "ATC ID" | "ATC FLIGHT NUMBER") || name.starts_with("COM ACTIVE FREQ IDENT")
}

fn is_place(name: &str) -> bool {
    matches!(name, "PLANE LATITUDE" | "PLANE LONGITUDE")
}

fn raw_number(name: &str, v: f64) -> String {
    match name {
        _ if is_place(name) => format!("{v:.0}"),
        // Readable even for 1e300.
        _ if v.abs() >= 1e12 => format!("{v:e}"),
        _ => format!("{v}"),
    }
}

fn interpreted(name: &str, unit: &str, v: f64) -> String {
    if name.contains(" FREQUENCY:") {
        return frequency(v).map_or("fora da faixa aeronáutica".into(), |(hz, unit)| {
            format!("{:.3} MHz, recebido em {unit}", f64::from(hz) / 1e6)
        });
    }
    if name.starts_with("TRANSPONDER CODE") {
        return from_bcd(v).map_or("código inválido".into(), |c| format!("{c:04}"));
    }
    match unit {
        "Bool" => if v == 0.0 { "não" } else { "sim" }.into(),
        _ if is_place(name) => format!("{v:.0} graus"),
        _ => format!("{v:.1} {unit}"),
    }
}

fn write_airport(text: &mut String, raw: &RawAirport) {
    let a = Airport::build(raw, None);
    let c = &a.calibration;
    let orientation = match (c.status, c.hypothesis) {
        (CalibrationStatus::Approved, Some(h)) => format!("hipótese {h} aprovada"),
        (CalibrationStatus::Ambiguous, _) => "ambígua: mais de uma hipótese serve".into(),
        (CalibrationStatus::NotRun, _) => "não calculada: sem dados de taxiamento".into(),
        _ => "nenhuma hipótese serviu".into(),
    };
    let residual = c
        .residual_m
        .map_or(String::new(), |m| format!(", erro de {m:.1} m"));
    let heading = match c.heading_ref {
        HeadingRef::True => "verdadeiras",
        HeadingRef::Magnetic => "magnéticas",
        HeadingRef::Unverified => "não verificadas",
    };
    let incomplete = raw.incomplete();
    let e = &raw.expected;
    let _ = write!(
        text,
        "pistas: {} de {}\nvias: {} trechos de {}, {} pontos de {}, {} nomes de {}\n\
         posições de estacionamento: {} de {}\nfrequências: {} de {}\nprocedimentos: {} de {}\n\
         orientação: {orientation}{residual}; proas das pistas {heading}\nseções incompletas: {}\n",
        raw.runways.len(),
        e.runways,
        raw.paths.len(),
        e.paths,
        raw.points.len(),
        e.points,
        raw.names.len(),
        e.names,
        raw.parkings.len(),
        e.parkings,
        raw.freqs.len(),
        e.freqs,
        raw.procedures.len(),
        u64::from(e.sids) + u64::from(e.stars) + u64::from(e.approaches),
        if incomplete.is_empty() {
            "nenhuma".into()
        } else {
            incomplete.join(", ")
        },
    );
}
