//! One airport through the Facilities API, one section at a time (doc 03 §3.11.5).
//! Fields and types: docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference/Facilities/SimConnect_AddToFacilityDefinition.htm

use std::collections::BTreeMap;

use atc_contracts::geo::LatLon;
use atc_contracts::raw::{
    Counts, ProcKind, RawAirport, RawFreq, RawParking, RawPath, RawPoint, RawProcedure, RawRunway,
    RawStart,
};

use super::data::Fields;
use super::data::Kind::{self, F32, F64, I32, Str};
use super::ffi::{RecvFacilityData, facility_payload, read};

const M_TO_FT: f64 = 1.0 / 0.3048;
/// The documented index limit is 3999; more rows than this is garbage.
const MAX_INDEX: u32 = 20_000;

/// One structure of the facility tree; `code` is its SIMCONNECT_FACILITY_DATA_TYPE.
// UNCONFIRMED: the page lists the types in this order without numbers.
struct Node {
    code: u32,
    name: &'static str,
    fields: &'static [(&'static str, Kind)],
    children: &'static [&'static Node],
}

const HEADER: Node = Node {
    code: 0,
    name: "AIRPORT",
    fields: &[
        ("LATITUDE", F64),
        ("LONGITUDE", F64),
        ("ALTITUDE", F64),
        ("MAGVAR", F32),
        ("NAME64", Str(64)),
        ("ICAO", Str(8)),
        ("REGION", Str(8)),
        ("TOWER_LATITUDE", F64),
        ("TOWER_LONGITUDE", F64),
        ("N_RUNWAYS", I32),
        ("N_STARTS", I32),
        ("N_FREQUENCIES", I32),
        ("N_TAXI_POINTS", I32),
        ("N_TAXI_PARKINGS", I32),
        ("N_TAXI_PATHS", I32),
        ("N_TAXI_NAMES", I32),
        ("N_DEPARTURES", I32),
        ("N_ARRIVALS", I32),
        ("N_APPROACHES", I32),
    ],
    children: &[],
};

const RUNWAY: Node = Node {
    code: 1,
    name: "RUNWAY",
    fields: &[
        ("LATITUDE", F64),
        ("LONGITUDE", F64),
        ("HEADING", F32),
        ("LENGTH", F32),
        ("WIDTH", F32),
        ("PATTERN_ALTITUDE", F32),
        ("SURFACE", I32),
        ("PRIMARY_NUMBER", I32),
        ("PRIMARY_DESIGNATOR", I32),
        ("PRIMARY_ILS_ICAO", Str(8)),
        ("SECONDARY_NUMBER", I32),
        ("SECONDARY_DESIGNATOR", I32),
        ("SECONDARY_ILS_ICAO", Str(8)),
    ],
    children: &[],
};

const START: Node = Node {
    code: 2,
    name: "START",
    fields: &[
        ("LATITUDE", F64),
        ("LONGITUDE", F64),
        ("HEADING", F32),
        ("NUMBER", I32),
        ("DESIGNATOR", I32),
        ("TYPE", I32),
    ],
    children: &[],
};

const FREQUENCY: Node = Node {
    code: 3,
    name: "FREQUENCY",
    fields: &[("TYPE", I32), ("FREQUENCY", I32), ("NAME", Str(64))],
    children: &[],
};

const TAXI_POINT: Node = Node {
    code: 14,
    name: "TAXI_POINT",
    fields: &[
        ("TYPE", I32),
        ("ORIENTATION", I32),
        ("BIAS_X", F32),
        ("BIAS_Z", F32),
    ],
    children: &[],
};

const TAXI_PARKING: Node = Node {
    code: 15,
    name: "TAXI_PARKING",
    fields: &[
        ("TYPE", I32),
        ("NAME", I32),
        ("SUFFIX", I32),
        ("NUMBER", I32),
        ("HEADING", F32),
        ("RADIUS", F32),
        ("BIAS_X", F32),
        ("BIAS_Z", F32),
    ],
    children: &[],
};

const TAXI_PATH: Node = Node {
    code: 16,
    name: "TAXI_PATH",
    fields: &[
        ("TYPE", I32),
        ("WIDTH", F32),
        ("WEIGHT", I32),
        ("RUNWAY_NUMBER", I32),
        ("RUNWAY_DESIGNATOR", I32),
        ("START", I32),
        ("END", I32),
        ("NAME_INDEX", I32),
    ],
    children: &[],
};

const TAXI_NAME: Node = Node {
    code: 17,
    name: "TAXI_NAME",
    fields: &[("NAME", Str(32))],
    children: &[],
};

const APPROACH: Node = Node {
    code: 5,
    name: "APPROACH",
    fields: &[
        ("TYPE", I32),
        ("SUFFIX", I32),
        ("RUNWAY_NUMBER", I32),
        ("RUNWAY_DESIGNATOR", I32),
        ("FAF_ALTITUDE", F32),
    ],
    children: &[&FINAL_LEG],
};

const LEG_FIELDS: &[(&str, Kind)] = &[("FIX_ICAO", Str(8))];

const LEG: Node = Node {
    code: 7,
    name: "APPROACH_LEG",
    fields: LEG_FIELDS,
    children: &[],
};

const FINAL_LEG: Node = Node {
    code: 8,
    name: "FINAL_APPROACH_LEG",
    fields: LEG_FIELDS,
    children: &[],
};

const DEPARTURE: Node = Node {
    code: 10,
    name: "DEPARTURE",
    fields: &[("NAME", Str(8))],
    children: &[&LEG, &RUNWAY_TRANSITION],
};

const ARRIVAL: Node = Node {
    code: 11,
    name: "ARRIVAL",
    fields: &[("NAME", Str(8))],
    children: &[&LEG, &RUNWAY_TRANSITION],
};

const RUNWAY_TRANSITION: Node = Node {
    code: 12,
    name: "RUNWAY_TRANSITION",
    fields: &[("RUNWAY_NUMBER", I32), ("RUNWAY_DESIGNATOR", I32)],
    children: &[&LEG],
};

/// Airport structure of the sections after the first, which already has the airport fields.
const PARENT: Node = Node {
    code: 0,
    name: "AIRPORT",
    fields: &[("ICAO", Str(8))],
    children: &[],
};

/// Children of AIRPORT in each request; the first request is the header.
const SECTIONS: [&[&Node]; 6] = [
    &[],
    &[&RUNWAY],
    &[&START],
    &[&FREQUENCY],
    &[&TAXI_POINT, &TAXI_PARKING, &TAXI_PATH, &TAXI_NAME],
    &[&APPROACH, &DEPARTURE, &ARRIVAL],
];
pub const SECTION_COUNT: usize = SECTIONS.len();

/// Lines for `AddToFacilityDefinition`, in order.
pub fn definition(section: usize) -> Vec<String> {
    fn add(node: &Node, children: &[&Node], out: &mut Vec<String>) {
        out.push(format!("OPEN {}", node.name));
        out.extend(node.fields.iter().map(|(name, _)| (*name).to_owned()));
        for child in children {
            add(child, child.children, out);
        }
        out.push(format!("CLOSE {}", node.name));
    }
    let mut out = Vec::new();
    let root = if section == 0 { &HEADER } else { &PARENT };
    add(root, SECTIONS[section], &mut out);
    out
}

fn find<'a>(nodes: &[&'a Node], code: u32) -> Option<&'a Node> {
    nodes.iter().find_map(|n| {
        (n.code == code)
            .then_some(*n)
            .or_else(|| find(n.children, code))
    })
}

/// Order of the procedures in the result: kind, then index in the simulator's list.
type ProcKey = (ProcKind, u32);

#[derive(Default)]
struct Proc {
    raw: Option<RawProcedure>,
    fixes: Vec<String>,
    transition_fixes: Vec<String>,
}

/// Collects one airport.
pub struct Reader {
    pub icao: String,
    pub section: usize,
    header: Option<RawAirport>,
    runways: BTreeMap<u32, RawRunway>,
    starts: BTreeMap<u32, RawStart>,
    freqs: BTreeMap<u32, RawFreq>,
    points: BTreeMap<u32, RawPoint>,
    parkings: BTreeMap<u32, RawParking>,
    paths: BTreeMap<u32, RawPath>,
    names: BTreeMap<u32, String>,
    procs: BTreeMap<ProcKey, Proc>,
    /// Procedure each parent id belongs to, and whether it is a runway transition.
    parents: BTreeMap<u32, (ProcKey, bool)>,
}

impl Reader {
    pub fn new(icao: String) -> Self {
        Self {
            icao,
            section: 0,
            header: None,
            runways: BTreeMap::new(),
            starts: BTreeMap::new(),
            freqs: BTreeMap::new(),
            points: BTreeMap::new(),
            parkings: BTreeMap::new(),
            paths: BTreeMap::new(),
            names: BTreeMap::new(),
            procs: BTreeMap::new(),
            parents: BTreeMap::new(),
        }
    }

    /// Takes a SIMCONNECT_RECV_FACILITY_DATA packet; `None` when it is not valid.
    pub fn packet(&mut self, packet: &[u8]) -> Option<()> {
        // `kind` sits at the same place in both header layouts.
        let code = read::<u32>(packet, 24)?;
        let node = match (code, self.section) {
            (0, 0) => &HEADER,
            // Only there to hold the children.
            (0, _) => return Some(()),
            _ => find(SECTIONS[self.section], code)?,
        };
        let size = node.fields.iter().map(|(_, k)| k.size()).sum();
        let (head, data) = facility_payload(packet, size)?;
        self.row(node.code, &head, &mut Fields::new(data))
    }

    fn row(&mut self, code: u32, head: &RecvFacilityData, f: &mut Fields) -> Option<()> {
        // Outside a list there is no index, so arrival order is used.
        let index = |len: usize| {
            let i = if head.is_list_item != 0 {
                head.item_index
            } else {
                u32::try_from(len).ok()?
            };
            (i < MAX_INDEX).then_some(i)
        };
        let parent_id = head.parent_unique_request_id;
        let parent = self.parents.get(&parent_id).copied();
        match code {
            0 => self.header = Some(header(f)?),
            1 => {
                let i = index(self.runways.len())?;
                self.runways.insert(i, runway(f)?);
            }
            2 => {
                let i = index(self.starts.len())?;
                let row = RawStart {
                    pos: f.latlon()?,
                    heading: f.f32()?,
                    number: f.i32()?,
                    designator: f.i32()?,
                    kind: f.i32()?,
                };
                self.starts.insert(i, row);
            }
            3 => {
                let i = index(self.freqs.len())?;
                let row = RawFreq {
                    kind: f.i32()?,
                    hz: u32::try_from(f.i32()?).ok()?,
                    name: f.str(64)?,
                };
                self.freqs.insert(i, row);
            }
            14 => {
                let i = index(self.points.len())?;
                let row = RawPoint {
                    kind: f.i32()?,
                    orientation: f.i32()?,
                    bias_x: f.f32()?,
                    bias_z: f.f32()?,
                };
                self.points.insert(i, row);
            }
            15 => {
                let i = index(self.parkings.len())?;
                let row = RawParking {
                    kind: f.i32()?,
                    name: f.i32()?,
                    suffix: f.i32()?,
                    number: f.i32()? as u32,
                    heading: f.f32()?,
                    radius_m: f.f32()?,
                    bias_x: f.f32()?,
                    bias_z: f.f32()?,
                };
                self.parkings.insert(i, row);
            }
            16 => {
                let i = index(self.paths.len())?;
                let row = RawPath {
                    kind: f.i32()?,
                    width_m: f.f32()?,
                    weight_lb: f.i32()? as u32,
                    runway_number: f.i32()?,
                    runway_designator: f.i32()?,
                    start: u32::try_from(f.i32()?).ok()?,
                    end: u32::try_from(f.i32()?).ok()?,
                    name_index: f.i32()? as u32,
                };
                self.paths.insert(i, row);
            }
            17 => {
                let i = index(self.names.len())?;
                self.names.insert(i, f.str(32)?);
            }
            5 | 10 | 11 => {
                let raw = if code == 5 {
                    approach(f)?
                } else {
                    procedure(code, f)?
                };
                let key = (raw.kind, index(self.procs.len())?);
                self.parents.insert(head.unique_request_id, (key, false));
                self.procs.entry(key).or_default().raw = Some(raw);
            }
            12 => {
                let end = (f.i32()?, f.i32()?);
                let (key, _) = parent?;
                self.parents.insert(head.unique_request_id, (key, true));
                let raw = self.procs.get_mut(&key)?.raw.as_mut()?;
                if !raw.runways.contains(&end) {
                    raw.runways.push(end);
                }
            }
            7 | 8 => {
                let fix = f.str(8)?;
                let (key, transition) = parent?;
                let p = self.procs.get_mut(&key)?;
                // Legs to an altitude or a heading have no fix.
                if !fix.is_empty() {
                    let list = if transition {
                        &mut p.transition_fixes
                    } else {
                        &mut p.fixes
                    };
                    list.push(fix);
                }
            }
            _ => return None,
        }
        Some(())
    }

    /// Moves to the next section that has rows; `false` when there is none, or no airport.
    pub fn advance(&mut self) -> bool {
        let Some(h) = &self.header else { return false };
        let e = &h.expected;
        let rows = [
            0,
            e.runways,
            e.starts,
            e.freqs,
            e.points.max(e.parkings).max(e.paths).max(e.names),
            e.approaches.max(e.sids).max(e.stars),
        ];
        match (self.section + 1..SECTION_COUNT).find(|&s| rows[s] > 0) {
            Some(s) => {
                self.section = s;
                true
            }
            None => false,
        }
    }

    /// The airport with whatever arrived; `RawAirport::incomplete` tells what did not. `None` without a header.
    pub fn finish(self, sim_build: &str, read_at: String) -> Option<RawAirport> {
        let mut a = self.header?;
        let e = a.expected;
        a.runways = self.runways.into_values().collect();
        a.starts = self.starts.into_values().collect();
        a.freqs = self.freqs.into_values().collect();
        a.points = indexed(self.points, e.points);
        a.parkings = indexed(self.parkings, e.parkings);
        a.names = indexed(self.names, e.names);
        a.paths = self.paths.into_values().collect();
        a.procedures = self.procs.into_values().filter_map(Proc::finish).collect();
        a.icao = self.icao;
        a.sim_build = sim_build.to_owned();
        a.read_at = read_at;
        Some(a)
    }
}

impl Proc {
    fn finish(self) -> Option<RawProcedure> {
        let mut raw = self.raw?;
        // Without a common segment the runway transitions are all there is.
        let mut fixes = if self.fixes.is_empty() {
            self.transition_fixes
        } else {
            self.fixes
        };
        raw.last_fix = fixes.pop();
        raw.first_fix = fixes.into_iter().next().or_else(|| raw.last_fix.clone());
        Some(raw)
    }
}

/// Paths refer to these rows by position, so the list stops at the first gap instead of shifting.
fn indexed<T>(rows: BTreeMap<u32, T>, expected: u32) -> Vec<T> {
    let base = rows.keys().next().copied().unwrap_or(0);
    // UNCONFIRMED: whether ItemIndex starts at 0; a complete list that starts at 1 is accepted.
    if base > 1 || (base == 1 && rows.len() < expected as usize) {
        return Vec::new();
    }
    rows.into_iter()
        .zip(base..)
        .take_while(|((i, _), want)| i == want)
        .map(|((_, row), _)| row)
        .collect()
}

fn header(f: &mut Fields) -> Option<RawAirport> {
    let pos = f.latlon()?;
    let elev_m = f.f64()?;
    let magvar = f.f32()?;
    let name = f.str(64)?;
    let icao = f.str(8)?;
    let region = f.str(8)?;
    let tower = LatLon {
        lat: f.f64()?,
        lon: f.f64()?,
    };
    let has_tower = (tower.lat != 0.0 || tower.lon != 0.0)
        && tower.lat.abs() <= 90.0
        && tower.lon.abs() <= 180.0;
    let mut n = || f.i32().map(|v| v.max(0) as u32);
    Some(RawAirport {
        icao,
        region,
        name,
        pos,
        elev_m,
        magvar,
        tower: has_tower.then_some(tower),
        runways: vec![],
        starts: vec![],
        freqs: vec![],
        points: vec![],
        parkings: vec![],
        paths: vec![],
        names: vec![],
        procedures: vec![],
        expected: Counts {
            runways: n()?,
            starts: n()?,
            freqs: n()?,
            points: n()?,
            parkings: n()?,
            paths: n()?,
            names: n()?,
            sids: n()?,
            stars: n()?,
            approaches: n()?,
        },
        sim_build: String::new(),
        read_at: String::new(),
    })
}

fn runway(f: &mut Fields) -> Option<RawRunway> {
    Some(RawRunway {
        pos: f.latlon()?,
        heading: f.f32()?,
        length_m: f.f32()?,
        width_m: f.f32()?,
        pattern_alt_m: Some(f.f32()?).filter(|a| *a > 0.0),
        surface: f.i32()?,
        primary_number: f.i32()?,
        primary_designator: f.i32()?,
        primary_ils: !f.str(8)?.is_empty(),
        secondary_number: f.i32()?,
        secondary_designator: f.i32()?,
        secondary_ils: !f.str(8)?.is_empty(),
    })
}

fn procedure(code: u32, f: &mut Fields) -> Option<RawProcedure> {
    Some(RawProcedure {
        kind: if code == DEPARTURE.code {
            ProcKind::Sid
        } else {
            ProcKind::Star
        },
        name: f.str(8)?,
        runways: vec![],
        first_fix: None,
        last_fix: None,
        approach_type: None,
        faf_alt_ft: None,
    })
}

fn approach(f: &mut Fields) -> Option<RawProcedure> {
    const TYPES: [&str; 12] = [
        "APP", "GPS", "VOR", "NDB", "ILS", "LOC", "SDF", "LDA", "VOR/DME", "NDB/DME", "RNAV",
        "LOC BC",
    ];
    let (kind, suffix, number, designator) = (f.i32()?, f.i32()?, f.i32()?, f.i32()?);
    let mut name = usize::try_from(kind)
        .ok()
        .and_then(|k| TYPES.get(k))
        .map_or("APP", |t| *t)
        .to_owned();
    let suffix = u8::try_from(suffix).ok().filter(u8::is_ascii_alphanumeric);
    // '0' stands for no suffix.
    if let Some(s) = suffix.filter(|s| *s != b'0') {
        name.push_str(&format!(" {}", s as char));
    }
    if (1..=36).contains(&number) {
        let side = match designator {
            1 => "L",
            2 => "R",
            3 => "C",
            _ => "",
        };
        name.push_str(&format!(" {number:02}{side}"));
    }
    Some(RawProcedure {
        kind: ProcKind::Approach,
        name,
        runways: if number > 0 {
            vec![(number, designator)]
        } else {
            vec![]
        },
        first_fix: None,
        last_fix: None,
        approach_type: Some(kind),
        faf_alt_ft: f.f32().filter(|a| *a > 0.0).map(|m| m * M_TO_FT),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definitions_are_balanced() {
        for section in 0..SECTION_COUNT {
            let mut open = Vec::new();
            for line in definition(section) {
                if let Some(name) = line.strip_prefix("OPEN ") {
                    open.push(name.to_owned());
                } else if let Some(name) = line.strip_prefix("CLOSE ") {
                    assert_eq!(open.pop().as_deref(), Some(name));
                } else {
                    assert!(!open.is_empty());
                }
            }
            assert!(open.is_empty());
        }
        assert_eq!(
            definition(2).join(","),
            "OPEN AIRPORT,ICAO,OPEN START,LATITUDE,LONGITUDE,HEADING,NUMBER,DESIGNATOR,TYPE,CLOSE START,CLOSE AIRPORT"
        );
    }

    #[test]
    fn a_gap_never_shifts_indices() {
        let rows = |keys: &[u32]| keys.iter().map(|&k| (k, k)).collect::<BTreeMap<_, _>>();
        assert_eq!(indexed(rows(&[0, 1, 2]), 3), [0, 1, 2]);
        assert_eq!(indexed(rows(&[0, 1, 3]), 4), [0, 1]);
        assert_eq!(indexed(rows(&[1, 2, 3]), 3), [1, 2, 3]);
        assert!(indexed(rows(&[1, 2, 3]), 4).is_empty());
        assert!(indexed(rows(&[2]), 1).is_empty());
        assert!(indexed(rows(&[]), 1).is_empty());
    }
}
