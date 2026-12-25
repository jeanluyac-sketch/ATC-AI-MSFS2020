//! Taxi routes and other paths over the graph (doc 07 §§3.5, 3.6, 3.9.2, 3.9.3).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use atc_contracts::atc::Side;
use atc_contracts::geo::{Xy, diff180};

use crate::geom::{along, closest, dist, dot, heading, sub, unit};
use crate::graph::{Edge, GraphLevel, Hold, NodeKind, PathKind};
use crate::model::{Airport, Stand};

const SNAP_M: f64 = 40.0;
const TURN_COST_M: f64 = 15.0;
const RENAME_COST_M: f64 = 60.0;
const UNNAMED_COST_M: f64 = 40.0;
const CROSSING_COST_M: f64 = 2000.0;
/// An unnamed stretch from this length on makes the instruction incomplete.
const UNNAMED_LIMIT_M: f64 = 60.0;
/// Holding points this close to each other along the runway serve the same entry.
const SAME_ENTRY_M: f64 = 150.0;
/// How far past the holding point an exit path goes.
const CLEAR_OF_HOLD_M: f64 = 40.0;
const FUEL: i32 = 12;
const VEHICLE: i32 = 13;

#[derive(Clone, Debug, PartialEq)]
pub enum TaxiOrigin {
    Position(Xy),
    Stand(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaxiTarget {
    /// End name, "27".
    Runway(String),
    Stand(String),
}

/// `allow_crossings` takes runway ids ("04/22") or end names ("04").
#[derive(Clone, Debug, PartialEq)]
pub struct TaxiRequest {
    pub from: TaxiOrigin,
    pub to: TaxiTarget,
    pub allow_crossings: Vec<String>,
    pub weight_lb: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaxiError {
    NoGraph,
    /// The coordinate frame was not approved.
    Uncertain,
    OriginNotOnGraph,
    TargetNotFound,
    StandAmbiguous,
    /// Runway ids the route needs and the request does not allow.
    CrossingRequired(Vec<String>),
    NoRoute,
}

/// `points[0]` is the origin; `nodes` are the graph nodes in order, without a mid-path origin.
#[derive(Clone, Debug, PartialEq)]
pub struct TaxiRoute {
    pub points: Vec<Xy>,
    pub nodes: Vec<usize>,
    pub legs: Vec<Leg>,
    /// Names to speak, in order; only names found in the simulator data.
    pub vias: Vec<String>,
    pub crossings: Vec<Crossing>,
    /// Absent when the destination is a stand or the runway has no derivable holding point.
    pub hold_short: Option<HoldPoint>,
    pub stand: Option<String>,
    pub length_m: f64,
    /// The vias alone do not describe the route.
    pub degraded: bool,
    /// Half width of the taxiway along each segment of `points`.
    pub corridor_m: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegKind {
    Taxi,
    Runway,
    Stand,
}

/// Consecutive paths with the same name.
#[derive(Clone, Debug, PartialEq)]
pub struct Leg {
    pub kind: LegKind,
    pub name: Option<String>,
    pub length_m: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Crossing {
    /// Runway id, "04/22".
    pub runway: String,
    /// Rolls along the runway instead of only crossing it.
    pub along: bool,
    /// Holding point before it, when the data has one.
    pub hold: Option<HoldPoint>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HoldPoint {
    pub node: usize,
    pub pos: Xy,
    /// Runway id, "09/27".
    pub runway: String,
    /// Requested end, "27"; `None` for a crossing.
    pub end: Option<String>,
    /// Unit vector towards the runway.
    pub dir: Xy,
    pub half_width_m: f64,
    /// Distance along the runway from the threshold of `end` (primary end for a crossing).
    pub along_m: f64,
}

/// From the runway axis, past the holding point, off the runway.
#[derive(Clone, Debug, PartialEq)]
pub struct ExitPath {
    pub runway: String,
    pub via: Option<String>,
    /// Distance from the landing threshold to `points[0]`.
    pub along_m: f64,
    pub side: Side,
    pub points: Vec<Xy>,
    pub hold: HoldPoint,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PushbackPlan {
    /// Heading of the nose at the end.
    pub facing_true: f64,
    /// From the stand back to the first taxi point.
    pub distance_m: f64,
    pub points: Vec<Xy>,
    pub via: Option<String>,
}

/// Reached `node` over `edge` (`None` at a stand origin).
#[derive(Clone, Copy)]
struct Start {
    node: usize,
    edge: Option<usize>,
    from: Xy,
}

struct Origin {
    pos: Xy,
    starts: Vec<Start>,
    /// Runway the aircraft is already on: leaving it is not a crossing.
    on: Option<usize>,
}

struct Found {
    node: usize,
    /// Edges after the start, in order.
    edges: Vec<usize>,
    start: Start,
}

impl Airport {
    pub fn plan_taxi(&self, req: &TaxiRequest) -> Result<TaxiRoute, TaxiError> {
        match self.graph.level {
            GraphLevel::Ok => {}
            GraphLevel::NoGraph => return Err(TaxiError::NoGraph),
            GraphLevel::Uncertain => return Err(TaxiError::Uncertain),
        }
        let origin = match &req.from {
            TaxiOrigin::Position(p) => self.snap(*p).ok_or(TaxiError::OriginNotOnGraph)?,
            TaxiOrigin::Stand(name) => {
                let s = self.stand(name)?;
                if !s.linked {
                    return Err(TaxiError::OriginNotOnGraph);
                }
                self.stand_origin(s)
            }
        };
        let groups = self.targets(&req.to)?;
        let allowed: Vec<bool> = self
            .runways
            .iter()
            .map(|r| req.allow_crossings.iter().any(|n| r.is(n)))
            .collect();
        let any = vec![true; self.runways.len()];
        for group in &groups {
            if let Some(found) =
                self.search(&origin, &allowed, req.weight_lb, |n| group.contains(&n))
            {
                return Ok(self.route(&origin, &found, &req.to));
            }
            if let Some(found) = self.search(&origin, &any, req.weight_lb, |n| group.contains(&n)) {
                let needed = self.route(&origin, &found, &req.to).crossings;
                let mut ids: Vec<String> = Vec::new();
                for c in needed {
                    if !ids.contains(&c.runway) {
                        ids.push(c.runway);
                    }
                }
                return Err(TaxiError::CrossingRequired(ids));
            }
        }
        Err(TaxiError::NoRoute)
    }

    fn stand(&self, name: &str) -> Result<&Stand, TaxiError> {
        let s = self
            .stands
            .iter()
            .find(|s| s.name == name)
            .ok_or(TaxiError::TargetNotFound)?;
        s.unique.then_some(s).ok_or(TaxiError::StandAmbiguous)
    }

    /// Target nodes in order of preference; the next group only counts if the previous is unreachable.
    fn targets(&self, to: &TaxiTarget) -> Result<Vec<Vec<usize>>, TaxiError> {
        let name = match to {
            TaxiTarget::Stand(name) => return Ok(vec![vec![self.stand(name)?.node]]),
            TaxiTarget::Runway(name) => name,
        };
        let end = self.end(name).ok_or(TaxiError::TargetNotFound)?;
        let runway = self.runways.iter().position(|r| r.id == end.runway.id);
        let along = |node: usize| {
            dot(
                sub(self.graph.nodes[node].pos, end.end.threshold),
                unit(end.end.heading_true),
            )
        };
        let mut nodes: Vec<usize> = self
            .graph
            .holds
            .iter()
            .filter(|h| Some(h.runway) == runway)
            .map(|h| h.node)
            .collect();
        if nodes.is_empty() {
            // No holding point in the data: the last nodes before the runway paths.
            for e in self.graph.edges.iter().filter(|e| {
                e.routable
                    && e.kind != PathKind::Runway
                    && runway.is_some_and(|r| e.runways.contains(&r))
            }) {
                nodes.extend([e.a, e.b].into_iter().filter(|&n| {
                    let p = self.graph.nodes[n].pos;
                    !end.runway.touches(p, p)
                }));
            }
            nodes.sort_unstable();
            nodes.dedup();
        }
        // Full length first: the cheapest holding point may leave no runway ahead.
        nodes.sort_by(|&a, &b| along(a).total_cmp(&along(b)));
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for n in nodes {
            match groups.last_mut() {
                Some(g) if along(n) - along(g[0]) <= SAME_ENTRY_M => g.push(n),
                _ => groups.push(vec![n]),
            }
        }
        if groups.is_empty() {
            return Err(TaxiError::NoRoute);
        }
        Ok(groups)
    }

    fn stand_origin(&self, s: &Stand) -> Origin {
        Origin {
            pos: s.pos,
            starts: vec![Start {
                node: s.node,
                edge: None,
                from: s.pos,
            }],
            on: None,
        }
    }

    /// Ties a loose position to the graph: the stand it is on, else the closest path within reach.
    fn snap(&self, p: Xy) -> Option<Origin> {
        let on = self.runways.iter().position(|r| r.contains(p, 0.0));
        // The way to the graph may not touch a runway the aircraft is not on.
        let free = |q: Xy| {
            self.runways
                .iter()
                .enumerate()
                .all(|(i, r)| on == Some(i) || r.clip(p, q, 0.0, 0.0).is_none())
        };
        if let Some(s) = self.stand_at(p).filter(|s| s.linked && free(s.pos)) {
            return Some(Origin {
                pos: p,
                ..self.stand_origin(s)
            });
        }
        let (i, q, _) = self
            .graph
            .edges
            .iter()
            .enumerate()
            .filter(|(_, e)| e.routable)
            .map(|(i, e)| {
                let (a, b) = self.graph.ends(e);
                let q = closest(p, a, b).0;
                (i, q, dist(p, q))
            })
            .filter(|&(_, q, d)| d <= SNAP_M && free(q))
            .min_by(|a, b| a.2.total_cmp(&b.2))?;
        let e = &self.graph.edges[i];
        Some(Origin {
            pos: p,
            starts: [e.a, e.b]
                .map(|node| Start {
                    node,
                    edge: Some(i),
                    from: q,
                })
                .to_vec(),
            on,
        })
    }

    /// Runways that must be cleared to roll from `from` over the start's half path.
    fn start_runways(&self, s: &Start) -> Vec<usize> {
        let Some(e) = s.edge.map(|e| &self.graph.edges[e]) else {
            return vec![];
        };
        let to = self.graph.nodes[s.node].pos;
        e.runways
            .iter()
            .copied()
            .filter(|&r| {
                e.kind == PathKind::Runway || self.runways[r].clip(s.from, to, 0.0, 0.0).is_some()
            })
            .collect()
    }

    /// Dijkstra over (node, arrival edge) to the cheapest accepted node; costs in millimetres so
    /// that ties are exact.
    fn search(
        &self,
        origin: &Origin,
        allowed: &[bool],
        weight: Option<f64>,
        is_target: impl Fn(usize) -> bool,
    ) -> Option<Found> {
        let g = &self.graph;
        // The runway the aircraft starts on is free until it first leaves it.
        let on_it = |runways: &[usize]| origin.on.is_some_and(|r| runways.contains(&r));
        let ok = |runways: &[usize], leaving: bool| {
            runways
                .iter()
                .all(|&r| allowed[r] || (leaving && origin.on == Some(r)))
        };
        // State: edge * 4 + (arrived at b) * 2 + (still on the starting runway); then the starts.
        let base = g.edges.len() * 4;
        let mut cost = vec![u64::MAX; base + origin.starts.len()];
        let mut prev = vec![usize::MAX; base + origin.starts.len()];
        let mut heap = BinaryHeap::new();
        for (i, s) in origin.starts.iter().enumerate() {
            let runways = self.start_runways(s);
            if ok(&runways, on_it(&runways)) {
                let c = mm(dist(s.from, g.nodes[s.node].pos));
                cost[base + i] = c;
                heap.push(Reverse((c, base + i)));
            }
        }
        while let Some(Reverse((c, state))) = heap.pop() {
            if c > cost[state] {
                continue;
            }
            let (node, came, dir_from, leaving) = if state >= base {
                let s = origin.starts[state - base];
                (s.node, s.edge, s.from, on_it(&self.start_runways(&s)))
            } else {
                let e = &g.edges[state / 4];
                let node = if state & 2 != 0 { e.b } else { e.a };
                let from = g.nodes[e.other(node)].pos;
                (node, Some(state / 4), from, state & 1 != 0)
            };
            if is_target(node) {
                let (mut edges, mut at) = (vec![], state);
                while at < base {
                    edges.push(at / 4);
                    at = prev[at];
                }
                edges.reverse();
                return Some(Found {
                    node,
                    edges,
                    start: origin.starts[at - base],
                });
            }
            // Stands are only the first or the last node.
            if matches!(g.nodes[node].kind, NodeKind::Stand(_)) && state < base {
                continue;
            }
            for &next in &g.adjacent[node] {
                let e = &g.edges[next];
                let heavy = weight
                    .zip(e.weight_lb)
                    .is_some_and(|(w, max)| w > f64::from(max));
                if !e.routable || heavy || Some(next) == came || !ok(&e.runways, leaving) {
                    continue;
                }
                let to = e.other(node);
                let came_edge = came.map(|i| &g.edges[i]);
                let turn = came_edge.map_or(0.0, |_| {
                    diff180(
                        heading(dir_from, g.nodes[node].pos),
                        heading(g.nodes[node].pos, g.nodes[to].pos),
                    )
                    .abs()
                });
                let total = c + mm(edge_cost(e, came_edge, turn));
                let still = leaving && origin.on.is_some_and(|r| e.runways.contains(&r));
                let s = next * 4 + usize::from(to == e.b) * 2 + usize::from(still);
                if total < cost[s] {
                    cost[s] = total;
                    prev[s] = state;
                    heap.push(Reverse((total, s)));
                }
            }
        }
        None
    }

    fn hold_point(&self, h: &Hold, end: Option<&str>) -> HoldPoint {
        let r = &self.runways[h.runway];
        let pos = self.graph.nodes[h.node].pos;
        let from = r
            .ends
            .iter()
            .find(|e| end.is_some() && e.name.as_deref() == end)
            .unwrap_or(&r.ends[0]);
        HoldPoint {
            node: h.node,
            pos,
            runway: r.id.clone(),
            end: end.map(str::to_string),
            dir: h.dir,
            half_width_m: h.half_width_m,
            along_m: dot(sub(pos, from.threshold), unit(from.heading_true)),
        }
    }

    fn route(&self, origin: &Origin, found: &Found, to: &TaxiTarget) -> TaxiRoute {
        let g = &self.graph;
        // (path, length used, runways it needs, node at its end)
        let mut steps: Vec<(&Edge, f64, Vec<usize>, usize)> = Vec::new();
        let start = &found.start;
        let mut points = vec![origin.pos];
        let mut corridor_m = Vec::new();
        if let Some(e) = start.edge.map(|i| &g.edges[i]) {
            if dist(origin.pos, start.from) > 1.0 {
                points.push(start.from);
                corridor_m.push(e.corridor_m());
            }
            let len = dist(start.from, g.nodes[start.node].pos);
            steps.push((e, len, self.start_runways(start), start.node));
        } else if dist(origin.pos, start.from) > 1.0 {
            points.push(start.from);
            corridor_m.push(crate::graph::DEFAULT_CORRIDOR_M);
        }
        let mut node = start.node;
        for &i in &found.edges {
            let e = &g.edges[i];
            node = e.other(node);
            steps.push((e, e.length_m, e.runways.clone(), node));
        }
        let mut nodes = vec![start.node];
        let mut legs: Vec<Leg> = Vec::new();
        let mut crossings: Vec<Crossing> = Vec::new();
        let mut before: Vec<usize> = Vec::new();
        let mut leaving = origin.on;
        for (k, (e, len, runways, end)) in steps.iter().enumerate() {
            let first = k == 0 && start.edge.is_some();
            points.push(g.nodes[*end].pos);
            corridor_m.push(e.corridor_m());
            if !first {
                nodes.push(*end);
            }
            let kind = match e.kind {
                PathKind::Runway => LegKind::Runway,
                PathKind::Parking => LegKind::Stand,
                _ => LegKind::Taxi,
            };
            match legs.last_mut() {
                Some(l) if l.kind == kind && l.name == e.name => l.length_m += len,
                _ => legs.push(Leg {
                    kind,
                    name: e.name.clone(),
                    length_m: *len,
                }),
            }
            if leaving.is_some_and(|r| !runways.contains(&r)) {
                leaving = None;
            }
            for &r in runways.iter().filter(|&&r| leaving != Some(r)) {
                let along = e.kind == PathKind::Runway;
                if before.contains(&r) {
                    if let Some(c) = crossings
                        .iter_mut()
                        .rev()
                        .find(|c| c.runway == self.runways[r].id)
                    {
                        c.along |= along;
                    }
                    continue;
                }
                let passed = &nodes[..nodes.len() - 1];
                let hold = passed
                    .iter()
                    .rev()
                    .find_map(|&n| g.hold_at(n).filter(|h| h.runway == r));
                crossings.push(Crossing {
                    runway: self.runways[r].id.clone(),
                    along,
                    hold: hold.map(|h| self.hold_point(h, None)),
                });
            }
            before.clone_from(runways);
        }
        // A holding point used by an earlier crossing of the same runway is behind the aircraft.
        let mut seen = Vec::new();
        for c in &mut crossings {
            if let Some(n) = c.hold.as_ref().map(|h| h.node) {
                if seen.contains(&n) {
                    c.hold = None;
                }
                seen.push(n);
            }
        }

        let (hold_short, stand) = match to {
            TaxiTarget::Runway(end) => (
                g.hold_at(found.node).map(|h| self.hold_point(h, Some(end))),
                None,
            ),
            TaxiTarget::Stand(s) => (None, Some(s.clone())),
        };
        let mut vias: Vec<String> = legs
            .iter()
            .filter(|l| l.kind == LegKind::Taxi)
            .filter_map(|l| l.name.clone())
            .collect();
        vias.dedup();
        let unnamed = legs
            .iter()
            .any(|l| l.kind == LegKind::Taxi && l.name.is_none() && l.length_m >= UNNAMED_LIMIT_M);
        TaxiRoute {
            length_m: points.windows(2).map(|w| dist(w[0], w[1])).sum(),
            degraded: unnamed || (hold_short.is_none() && stand.is_none()),
            points,
            nodes,
            legs,
            vias,
            crossings,
            hold_short,
            stand,
            corridor_m,
        }
    }

    /// Closest free stand by taxi distance; `occupied` holds the positions of other aircraft.
    pub fn suggest_stand(&self, from: Xy, occupied: &[Xy]) -> Option<&Stand> {
        let origin = self.snap(from)?;
        let free = |s: &Stand| {
            s.unique
                && s.linked
                && s.kind != FUEL
                && s.kind != VEHICLE
                && !occupied.iter().any(|&o| dist(o, s.pos) <= s.radius_m)
        };
        let stand = |n: usize| match self.graph.nodes[n].kind {
            NodeKind::Stand(i) => Some(&self.stands[i]).filter(|s| free(s)),
            _ => None,
        };
        // Crossings cost 2 km each, so a stand on this side of the runway wins.
        let any = vec![true; self.runways.len()];
        let found = self.search(&origin, &any, None, |n| stand(n).is_some())?;
        stand(found.node)
    }

    /// Direction only: the simulator gives no pushback point (doc 07 §3.9.3).
    pub fn pushback(&self, stand: &str) -> Option<PushbackPlan> {
        let s = self.stand(stand).ok()?;
        let g = &self.graph;
        let first = g.adjacent[s.node]
            .iter()
            .map(|&e| &g.edges[e])
            .find(|e| e.routable)?
            .other(s.node);
        let pos = g.nodes[first].pos;
        // Of the ways out, the one that needs the smallest turn from the parked heading.
        let (e, facing_true) = g.adjacent[first]
            .iter()
            .map(|&e| &g.edges[e])
            .filter(|e| e.routable && e.kind == PathKind::Taxi)
            .map(|e| (e, heading(pos, g.nodes[e.other(first)].pos)))
            .min_by(|a, b| {
                let turn = |h: f64| diff180(s.heading_true, h).abs().round();
                turn(a.1).total_cmp(&turn(b.1))
            })?;
        Some(PushbackPlan {
            facing_true,
            distance_m: dist(s.pos, pos),
            points: vec![s.pos, pos],
            via: e.name.clone(),
        })
    }

    /// Ways off the runway for a landing on `end`, by distance from its threshold.
    pub fn runway_exits(&self, end: &str) -> Vec<ExitPath> {
        let Some(re) = self.end(end) else {
            return vec![];
        };
        let g = &self.graph;
        let u = unit(re.end.heading_true);
        let mut exits: Vec<ExitPath> = g
            .holds
            .iter()
            .filter(|h| self.runways[h.runway].id == re.runway.id)
            .filter_map(|h| {
                let pos = g.nodes[h.node].pos;
                let axis = g.nodes[g.edges[h.edge].other(h.node)].pos;
                // Straight on past the holding point, never onto another runway.
                let away = |e: &Edge| -dot(sub(g.nodes[e.other(h.node)].pos, pos), h.dir);
                let next = g.adjacent[h.node]
                    .iter()
                    .filter(|&&e| e != h.edge)
                    .map(|&e| &g.edges[e])
                    .filter(|e| e.routable && e.runways.is_empty())
                    .max_by(|a, b| (away(a) / a.length_m).total_cmp(&(away(b) / b.length_m)))?;
                let beyond = g.nodes[next.other(h.node)].pos;
                let k = (CLEAR_OF_HOLD_M / next.length_m).min(1.0);
                let r = crate::geom::right(u);
                Some(ExitPath {
                    runway: re.runway.id.clone(),
                    via: g.edges[h.edge].name.clone(),
                    along_m: dot(sub(axis, re.end.threshold), u),
                    side: if dot(sub(pos, axis), r) > 0.0 {
                        Side::Right
                    } else {
                        Side::Left
                    },
                    points: vec![axis, pos, along(pos, sub(beyond, pos), k)],
                    hold: self.hold_point(h, Some(end)),
                })
            })
            .collect();
        exits.sort_by(|a, b| a.along_m.total_cmp(&b.along_m));
        exits
    }

    /// From the holding point to the axis, then 50 m along the take-off direction of `end`.
    pub fn lineup_path(&self, hold: &HoldPoint, end: &str) -> Option<Vec<Xy>> {
        let re = self.end(end)?;
        let h = self.graph.hold_at(hold.node)?;
        if self.runways[h.runway].id != re.runway.id {
            return None;
        }
        let axis = self.graph.nodes[self.graph.edges[h.edge].other(h.node)].pos;
        Some(vec![
            hold.pos,
            axis,
            along(axis, unit(re.end.heading_true), 50.0),
        ])
    }
}

fn mm(metres: f64) -> u64 {
    (metres * 1000.0).round() as u64
}

/// Doc 07 §3.5.2; `came` is `None` when leaving a stand.
fn edge_cost(e: &Edge, came: Option<&Edge>, turn_deg: f64) -> f64 {
    let mut c = e.length_m + TURN_COST_M * ((turn_deg - 30.0) / 60.0).max(0.0);
    if came.is_some_and(|f| f.name != e.name) {
        c += RENAME_COST_M;
    }
    if e.kind == PathKind::Taxi && e.name.is_none() {
        c += UNNAMED_COST_M + 0.5 * e.length_m;
    }
    // Once per runway entered, not once per path on it.
    let entered = e
        .runways
        .iter()
        .filter(|r| !came.is_some_and(|f| f.runways.contains(r)))
        .count();
    c + CROSSING_COST_M * entered as f64
}
