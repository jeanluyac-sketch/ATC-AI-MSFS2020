//! Taxi graph, derived holding points and quality report (doc 07 §§3.3, 3.4).

use std::collections::{BTreeMap, BTreeSet};

use atc_contracts::geo::Xy;
use atc_contracts::raw::{RawAirport, RawPath};

use crate::calibration::{Calibration, CalibrationStatus, apply};
use crate::geom::{along, dist, sub};
use crate::model::{Runway, Stand, near_reference, stand_name};

/// Longest believable path between a stand and its taxi point.
const MAX_PARKING_PATH_M: f64 = 150.0;
pub(crate) const DEFAULT_CORRIDOR_M: f64 = 15.0;

/// `TAXI_PATH.TYPE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    None,
    Taxi,
    Runway,
    Parking,
    Path,
    Closed,
    Vehicle,
    Road,
    PaintedLine,
}

impl PathKind {
    pub(crate) fn from_raw(kind: i32) -> Self {
        match kind {
            1 => Self::Taxi,
            2 => Self::Runway,
            3 => Self::Parking,
            4 => Self::Path,
            5 => Self::Closed,
            6 => Self::Vehicle,
            7 => Self::Road,
            8 => Self::PaintedLine,
            _ => Self::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    Point,
    /// Holding point of any runway, derivable or not.
    Hold,
    /// Index in `Airport::stands`.
    Stand(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub pos: Xy,
    pub kind: NodeKind,
}

/// One `TAXI_PATH` row; `None` means the simulator gave no usable value.
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub a: usize,
    pub b: usize,
    pub kind: PathKind,
    pub width_m: Option<f64>,
    pub weight_lb: Option<u32>,
    pub name: Option<String>,
    pub length_m: f64,
    pub routable: bool,
    /// Runways it runs on or enters; each one needs a clearance.
    pub runways: Vec<usize>,
}

impl Edge {
    pub fn other(&self, node: usize) -> usize {
        if node == self.a { self.b } else { self.a }
    }

    /// Half width within which an aircraft is on this path.
    pub fn corridor_m(&self) -> f64 {
        self.width_m
            .map_or(DEFAULT_CORRIDOR_M, |w| (w / 2.0).max(8.0) + 5.0)
    }
}

/// Holding point tied to exactly one runway. Derived by the application, not simulator data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    pub node: usize,
    /// Index in `Airport::runways`.
    pub runway: usize,
    /// Path that leads to the runway.
    pub edge: usize,
    /// Unit vector towards the runway.
    pub dir: Xy,
    pub half_width_m: f64,
}

/// Levels that block every route; the others depend on the request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GraphLevel {
    Ok,
    #[default]
    NoGraph,
    /// The coordinate frame was not approved.
    Uncertain,
}

#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub level: GraphLevel,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub holds: Vec<Hold>,
    /// Edge indices per node.
    pub adjacent: Vec<Vec<usize>>,
}

/// What the simulator data lacks or contradicts. Classifies, never repairs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QualityReport {
    pub incomplete_sections: Vec<&'static str>,
    /// Connected groups of routable paths.
    pub components: usize,
    /// Rows with a position that is not finite or lies over 20 km from the reference point.
    pub discarded_points: usize,
    pub discarded_stands: usize,
    pub discarded_runways: usize,
    pub dropped_paths: usize,
    pub swapped_paths: usize,
    pub suspect_widths: usize,
    pub unnamed_taxi_paths: usize,
    pub unmatched_runway_paths: usize,
    pub unknown_point_types: usize,
    pub holds_without_runway: usize,
    pub ambiguous_holds: usize,
    pub runways_without_hold: Vec<String>,
    pub orphan_stands: Vec<String>,
    pub duplicate_stands: Vec<String>,
}

/// Index of the runway that has this end.
pub(crate) fn match_runway(number: i32, designator: i32, runways: &[Runway]) -> Option<usize> {
    runways.iter().position(|r| {
        r.ends
            .iter()
            .any(|e| (e.number, e.designator) == (number, designator))
    })
}

impl Graph {
    pub fn ends(&self, e: &Edge) -> (Xy, Xy) {
        (self.nodes[e.a].pos, self.nodes[e.b].pos)
    }

    pub fn hold_at(&self, node: usize) -> Option<&Hold> {
        self.holds.iter().find(|h| h.node == node)
    }

    pub(crate) fn build(
        raw: &RawAirport,
        runways: &[Runway],
        calibration: &Calibration,
    ) -> (Graph, Vec<Stand>, QualityReport) {
        let mut report = QualityReport {
            incomplete_sections: raw.incomplete(),
            ..QualityReport::default()
        };
        let Some(h) = calibration.hypothesis else {
            let level = match calibration.status {
                CalibrationStatus::NotRun => GraphLevel::NoGraph,
                _ => GraphLevel::Uncertain,
            };
            let graph = Graph {
                level,
                ..Graph::default()
            };
            return (graph, vec![], report);
        };

        let mut nodes = Vec::with_capacity(raw.points.len() + raw.parkings.len());
        // Raw row to node; rows without a believable position get none.
        let mut point_node = Vec::with_capacity(raw.points.len());
        for p in &raw.points {
            let pos = apply(h, p.bias_x, p.bias_z);
            if !near_reference(pos) {
                point_node.push(None);
                report.discarded_points += 1;
                continue;
            }
            let kind = match p.kind {
                2 | 4 | 5 | 6 => NodeKind::Hold,
                0 | 1 => NodeKind::Point,
                _ => {
                    report.unknown_point_types += 1;
                    NodeKind::Point
                }
            };
            point_node.push(Some(nodes.len()));
            nodes.push(Node { pos, kind });
        }
        let mut count = BTreeMap::new();
        for k in &raw.parkings {
            *count
                .entry(stand_name(k.name, k.suffix, k.number))
                .or_insert(0) += 1;
        }
        let mut stands = Vec::with_capacity(raw.parkings.len());
        let mut stand_node = Vec::with_capacity(raw.parkings.len());
        for k in &raw.parkings {
            let name = stand_name(k.name, k.suffix, k.number);
            let pos = apply(h, k.bias_x, k.bias_z);
            if !near_reference(pos) {
                stand_node.push(None);
                report.discarded_stands += 1;
                continue;
            }
            stand_node.push(Some(nodes.len()));
            nodes.push(Node {
                pos,
                kind: NodeKind::Stand(stands.len()),
            });
            stands.push(Stand {
                unique: count[&name] == 1,
                name,
                pos,
                heading_true: k.heading,
                radius_m: k.radius_m,
                kind: k.kind,
                node: nodes.len() - 1,
                linked: false,
            });
        }
        report.duplicate_stands = count
            .into_iter()
            .filter(|(_, n)| *n > 1)
            .map(|(name, _)| name)
            .collect();

        let mut graph = Graph {
            level: GraphLevel::Ok,
            adjacent: vec![vec![]; nodes.len()],
            nodes,
            ..Graph::default()
        };
        for path in &raw.paths {
            graph.add_edge(raw, path, runways, (&point_node, &stand_node), &mut report);
        }
        for s in &mut stands {
            s.linked = graph.adjacent[s.node]
                .iter()
                .any(|&e| graph.edges[e].routable);
            if !s.linked {
                report.orphan_stands.push(s.name.clone());
            }
        }
        graph.derive_holds(&mut report);
        for (i, r) in runways.iter().enumerate() {
            if !graph.holds.iter().any(|h| h.runway == i) {
                report.runways_without_hold.push(r.id.clone());
            }
        }
        report.components = graph.components();
        if !graph.edges.iter().any(|e| e.routable) {
            graph.level = GraphLevel::NoGraph;
        }
        (graph, stands, report)
    }

    fn add_edge(
        &mut self,
        raw: &RawAirport,
        path: &RawPath,
        runways: &[Runway],
        node_of: (&[Option<usize>], &[Option<usize>]),
        report: &mut QualityReport,
    ) {
        let kind = PathKind::from_raw(path.kind);
        let lookup = |list: &[Option<usize>], i: u32| list.get(i as usize).copied().flatten();
        let point = |i: u32| lookup(node_of.0, i);
        let ends = if kind == PathKind::Parking {
            let stand = |i: u32| lookup(node_of.1, i);
            let near = |&(a, b): &(usize, usize)| {
                dist(self.nodes[a].pos, self.nodes[b].pos) <= MAX_PARKING_PATH_M
            };
            point(path.start)
                .zip(stand(path.end))
                .filter(near)
                .or_else(|| {
                    let swapped = stand(path.start).zip(point(path.end)).filter(near);
                    report.swapped_paths += usize::from(swapped.is_some());
                    swapped
                })
        } else {
            point(path.start).zip(point(path.end))
        };
        let Some((a, b)) = ends.filter(|(a, b)| a != b) else {
            report.dropped_paths += 1;
            return;
        };
        let (pa, pb) = (self.nodes[a].pos, self.nodes[b].pos);

        let suspect = path.width_m != 0.0 && !(path.width_m > 1.0 && path.width_m < 305.0);
        report.suspect_widths += usize::from(suspect);
        let name = raw
            .names
            .get(path.name_index as usize)
            .map(|n| n.trim())
            .filter(|n| !n.is_empty())
            .map(str::to_string);
        let on = if kind == PathKind::Runway {
            let on = match_runway(path.runway_number, path.runway_designator, runways);
            report.unmatched_runway_paths += usize::from(on.is_none());
            on
        } else {
            None
        };
        let crossed: BTreeSet<usize> = runways
            .iter()
            .enumerate()
            .filter(|(i, r)| on == Some(*i) || r.touches(pa, pb))
            .map(|(i, _)| i)
            .collect();
        if kind == PathKind::Taxi && name.is_none() {
            report.unnamed_taxi_paths += 1;
        }
        let routable = !suspect
            && match kind {
                PathKind::Taxi | PathKind::Parking => true,
                PathKind::Runway => on.is_some(),
                _ => false,
            };
        let index = self.edges.len();
        self.adjacent[a].push(index);
        self.adjacent[b].push(index);
        self.edges.push(Edge {
            a,
            b,
            kind,
            width_m: (!suspect && path.width_m != 0.0).then_some(path.width_m),
            weight_lb: (path.weight_lb != 0).then_some(path.weight_lb),
            name: name.filter(|_| kind != PathKind::Runway),
            length_m: dist(pa, pb),
            routable,
            runways: crossed.into_iter().collect(),
        });
    }

    /// A holding point belongs to the only runway one path away from it (D07-01).
    fn derive_holds(&mut self, report: &mut QualityReport) {
        for node in 0..self.nodes.len() {
            if self.nodes[node].kind != NodeKind::Hold {
                continue;
            }
            let mut found: BTreeMap<usize, usize> = BTreeMap::new();
            for &e in &self.adjacent[node] {
                let edge = &self.edges[e];
                if matches!(edge.kind, PathKind::Runway | PathKind::Closed) {
                    continue;
                }
                for &r in &self.adjacent[edge.other(node)] {
                    if self.edges[r].kind == PathKind::Runway && self.edges[r].routable {
                        for &runway in &self.edges[r].runways {
                            found.entry(runway).or_insert(e);
                        }
                    }
                }
            }
            let mut it = found.into_iter();
            match (it.next(), it.next()) {
                (Some((runway, edge)), None) => {
                    let e = &self.edges[edge];
                    let (from, to) = (self.nodes[node].pos, self.nodes[e.other(node)].pos);
                    let len = dist(from, to).max(f64::MIN_POSITIVE);
                    self.holds.push(Hold {
                        node,
                        runway,
                        edge,
                        dir: along(Xy { x: 0.0, y: 0.0 }, sub(to, from), 1.0 / len),
                        half_width_m: e.corridor_m(),
                    });
                }
                (Some(_), Some(_)) => report.ambiguous_holds += 1,
                (None, _) => report.holds_without_runway += 1,
            }
        }
    }

    fn components(&self) -> usize {
        let mut seen = vec![false; self.nodes.len()];
        let mut count = 0;
        for start in 0..self.nodes.len() {
            let mut stack = vec![start];
            let mut linked = false;
            while let Some(n) = stack.pop() {
                if std::mem::replace(&mut seen[n], true) {
                    continue;
                }
                for &e in self.adjacent[n].iter().filter(|&&e| self.edges[e].routable) {
                    linked = true;
                    stack.push(self.edges[e].other(n));
                }
            }
            count += usize::from(linked);
        }
        count
    }
}
