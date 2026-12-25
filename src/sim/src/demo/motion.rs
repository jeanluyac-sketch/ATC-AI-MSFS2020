//! The aircraft: ground and air motion, one fixed step at a time.

use atc_contracts::geo::{LatLon, LocalFrame, Xy, bearing_true, diff180, distance_nm, norm360};

use super::DemoOrder;
use super::path::{Kind, MPS, Path, SHORT_OF_HOLD_M, add, dist, dot, heading, unit};
use super::world::{End, World};

const ROTATE_KT: f64 = 90.0;
const FINAL_KT: f64 = 110.0;
const CLIMB_KT: f64 = 160.0;
const CRUISE_KT: f64 = 220.0;
const CLIMB_FPM: f64 = 1800.0;
const DESCENT_FPM: f64 = 1500.0;
/// Turns, degrees per second.
const TURN_DPS: f64 = 3.0;
/// Turns wait for this height after take-off and go-around.
const TURN_FT: f64 = 400.0;
const DECISION_FT: f64 = 200.0;
/// Where the glide path meets the runway, from the threshold.
const AIM_M: f64 = 300.0;
/// Start of the final when the aircraft comes from elsewhere.
const GATE_NM: f64 = 10.0;
/// Height above the airport to fly the approach before the glide path.
const GATE_FT: f64 = 3000.0;
/// Lowest height above the airport to wait for the glide path.
const INTERCEPT_FT: f64 = 1500.0;
const NM: f64 = 1852.0;
const FT: f64 = 0.3048;

#[derive(Clone, Debug)]
enum Lateral {
    /// Magnetic heading, drifting with the wind.
    Heading(f64),
    /// True track.
    Track(f64),
    Direct(LatLon),
    Approach(Approach),
}

#[derive(Clone, Debug)]
struct Approach {
    end: End,
    cleared: bool,
    /// On the final course, not on the way to its start.
    established: bool,
}

pub(super) struct Motion {
    pub world: World,
    pub pos: LatLon,
    pub alt_ft: f64,
    pub hdg: f64,
    pub gs_kt: f64,
    pub vs_fpm: f64,
    pub on_ground: bool,
    pub engines: bool,
    pub parking_brake: bool,
    /// shortcut: true airspeed too; add the altitude correction if a rule ever depends on it.
    tas_kt: f64,
    /// Direction of motion in flight.
    course: f64,
    path: Option<Path>,
    /// Ordered while the aircraft was still leaving the stand or the runway.
    next: Option<Vec<LatLon>>,
    halted: bool,
    shutdown: bool,
    /// Runway of the current line-up.
    lined: Option<End>,
    takeoff: bool,
    rolling: bool,
    lateral: Option<Lateral>,
    /// Runway track to keep until `TURN_FT`.
    climbout: Option<f64>,
    target_ft: Option<f64>,
    bust_ft: f64,
}

impl Motion {
    /// Parked at stand 1 of the origin.
    pub fn new(world: World) -> Self {
        let a = world.airport(0);
        let stand = a.stands.iter().find(|s| s.name == "1");
        let (pos, hdg) = stand.map_or((a.pos, 0.0), |s| (a.frame.to_latlon(s.pos), s.heading_true));
        Self {
            pos,
            alt_ft: world.terrain_ft(pos),
            world,
            hdg,
            gs_kt: 0.0,
            vs_fpm: 0.0,
            on_ground: true,
            engines: false,
            parking_brake: true,
            tas_kt: 0.0,
            course: hdg,
            path: None,
            next: None,
            halted: false,
            shutdown: false,
            lined: None,
            takeoff: false,
            rolling: false,
            lateral: None,
            climbout: None,
            target_ft: None,
            bust_ft: 0.0,
        }
    }

    pub fn track(&self) -> f64 {
        let back = matches!(&self.path, Some(p) if matches!(p.kind, Kind::Push(_)));
        match (self.on_ground, back) {
            (false, _) => self.course,
            (true, true) => norm360(self.hdg + 180.0),
            (true, false) => self.hdg,
        }
    }

    pub fn ias_kt(&self) -> f64 {
        if !self.on_ground {
            return self.tas_kt;
        }
        let wind = self.world.weather(self.pos).wind;
        let forward = self.gs_kt * diff180(self.hdg, self.track()).to_radians().cos();
        (forward - dot(wind, unit(self.hdg))).max(0.0)
    }

    pub fn bust(&mut self, ft: f64) {
        if ft.is_finite() {
            self.bust_ft = ft;
        }
    }

    pub fn teleport(&mut self, pos: LatLon, alt_ft: f64) {
        if !(finite(pos) && alt_ft.is_finite()) {
            return;
        }
        self.stay();
        self.pos = pos;
        let terrain = self.world.terrain_ft(pos);
        self.on_ground = alt_ft <= terrain;
        self.alt_ft = alt_ft.max(terrain);
        self.vs_fpm = 0.0;
        self.climbout = None;
        self.bust_ft = 0.0;
        if self.on_ground {
            (self.gs_kt, self.tas_kt) = (0.0, 0.0);
            (self.lateral, self.target_ft) = (None, None);
        } else {
            self.start_engines();
            self.tas_kt = self.tas_kt.max(CLIMB_KT);
            self.lateral = Some(Lateral::Track(self.hdg));
            self.target_ft = Some(alt_ft);
        }
    }

    /// Forgets everything about moving on the ground.
    fn stay(&mut self) {
        self.path = None;
        self.next = None;
        self.halted = false;
        self.shutdown = false;
        self.lined = None;
        self.takeoff = false;
        self.rolling = false;
    }

    fn start_engines(&mut self) {
        self.engines = true;
        self.parking_brake = false;
    }

    pub fn obey(&mut self, order: DemoOrder) {
        match order {
            DemoOrder::Pushback {
                facing_true,
                points,
            } => {
                if self.on_ground && self.gs_kt == 0.0 && facing_true.is_finite() {
                    let from = self.local(self.pos);
                    let back = points.iter().filter(|p| finite(**p));
                    let back: Vec<Xy> = back.map(|&p| self.local(p)).collect();
                    let points = [from].into_iter().chain(back);
                    if let Some(p) = Path::new(Kind::Push(norm360(facing_true)), points) {
                        self.stay();
                        self.go(p);
                    }
                }
            }
            DemoOrder::Taxi(points) => self.taxi(points),
            DemoOrder::LineUp { icao, runway } => {
                if let Some(end) = self.world.end(&icao, &runway) {
                    self.line_up(end);
                }
            }
            DemoOrder::Takeoff { icao, runway } => {
                if let Some(end) = self.world.end(&icao, &runway)
                    && self.line_up(end)
                {
                    self.takeoff = true;
                }
            }
            DemoOrder::Climb(ft) | DemoOrder::Descend(ft) => {
                if ft.is_finite() {
                    self.target_ft = Some(ft);
                    self.bust_ft = 0.0;
                }
            }
            DemoOrder::Heading(mag) => {
                if mag.is_finite() {
                    self.lateral = Some(Lateral::Heading(norm360(mag)));
                }
            }
            DemoOrder::Direct(fix) => {
                if finite(fix) {
                    self.lateral = Some(Lateral::Direct(fix));
                }
            }
            DemoOrder::Approach { icao, runway } => {
                let end = self.world.end(&icao, &runway);
                if let Some(end) = end.filter(|_| !self.on_ground) {
                    let same = matches!(&self.lateral, Some(Lateral::Approach(a)) if a.end == end);
                    if !same {
                        self.bust_ft = 0.0;
                        self.lateral = Some(Lateral::Approach(Approach {
                            end,
                            cleared: false,
                            established: false,
                        }));
                    }
                }
            }
            DemoOrder::Land => {
                if let Some(Lateral::Approach(a)) = &mut self.lateral {
                    a.cleared = true;
                }
            }
            DemoOrder::GoAround { alt_ft } => {
                if !self.on_ground && alt_ft.is_finite() {
                    self.go_around(alt_ft);
                }
            }
            DemoOrder::Hold => {
                self.halted = self.on_ground;
                self.takeoff = false;
                self.rolling = false;
            }
            DemoOrder::Continue => self.halted = false,
            DemoOrder::Shutdown => {
                if self.on_ground {
                    self.stay();
                    self.shutdown = true;
                }
            }
        }
    }

    fn local(&self, p: LatLon) -> Xy {
        self.frame().to_local(p)
    }

    fn frame(&self) -> LocalFrame {
        self.world.airport(self.world.field(self.pos)).frame
    }

    fn go(&mut self, path: Path) {
        self.path = Some(path);
        self.halted = false;
        self.shutdown = false;
        self.start_engines();
    }

    fn taxi(&mut self, points: Vec<LatLon>) {
        if !self.on_ground || self.rolling || !points.iter().all(|p| finite(*p)) {
            return;
        }
        // First finish the pushback or get clear of the runway.
        if let Some(p) = &self.path
            && matches!(p.kind, Kind::Push(_) | Kind::Exit)
        {
            self.next = Some(points);
            return;
        }
        let route: Vec<Xy> = points.iter().map(|&p| self.local(p)).collect();
        let Some(mut path) = Path::join(self.local(self.pos), &route) else {
            return;
        };
        let graph = &self.world.airport(self.world.field(self.pos)).graph;
        let ahead = unit(path.last_heading());
        let at_hold = graph
            .holds
            .iter()
            .any(|h| dist(graph.nodes[h.node].pos, path.last()) < 3.0 && dot(h.dir, ahead) > 0.0);
        if at_hold {
            path.stop = (path.stop - SHORT_OF_HOLD_M).max(0.0);
        }
        self.stay();
        self.go(path);
    }

    /// False when the runway cannot be entered from here.
    fn line_up(&mut self, end: End) -> bool {
        if !self.on_ground || self.rolling || self.world.field(self.pos) != end.field {
            return false;
        }
        let here = self.local(self.pos);
        if self.lined.as_ref() == Some(&end) {
            let (_, aside) = end.axis(here);
            let aligned = aside.abs() < 5.0 && diff180(self.hdg, end.hdg).abs() < 5.0;
            if self.path.is_some() || aligned {
                self.halted = false;
                return true;
            }
        }
        // Still taxiing: goes on through the holding point.
        let mut points = vec![here];
        match &self.path {
            Some(p) if p.kind == Kind::Taxi => points.extend(p.rest()),
            Some(_) => return false,
            None => {}
        }
        let from = points[points.len() - 1];
        let airport = self.world.airport(end.field);
        let (along, aside) = end.axis(from);
        if aside.abs() < 30.0 && (0.0..end.length_m).contains(&along) {
            points.push(end.at(along + 50.0));
        } else {
            let g = &airport.graph;
            let entry = g
                .holds
                .iter()
                .filter(|h| airport.runways[h.runway].is(&end.name))
                .map(|h| (g.nodes[h.node].pos, g.edges[h.edge].other(h.node)))
                .min_by(|a, b| dist(a.0, from).total_cmp(&dist(b.0, from)))
                .filter(|h| dist(h.0, from) < 150.0);
            let Some((hold, axis)) = entry else {
                return false;
            };
            let axis = g.nodes[axis].pos;
            points.extend([hold, axis, add(axis, unit(end.hdg), 50.0)]);
        }
        let Some(path) = Path::new(Kind::LineUp, points) else {
            return false;
        };
        self.stay();
        self.go(path);
        self.lined = Some(end);
        true
    }

    fn go_around(&mut self, alt_ft: f64) {
        let track = match &self.lateral {
            Some(Lateral::Approach(a)) if a.established => a.end.hdg,
            _ => self.course,
        };
        self.lateral = Some(Lateral::Track(track));
        self.climbout = Some(track);
        self.target_ft = Some(alt_ft);
        self.bust_ft = 0.0;
    }

    pub fn step(&mut self, dt: f64) {
        if self.on_ground {
            self.step_ground(dt);
        } else {
            self.step_air(dt);
        }
    }

    fn step_ground(&mut self, dt: f64) {
        if self.takeoff && self.path.is_none() && !self.rolling {
            self.rolling = true;
        }
        if self.rolling {
            self.gs_kt += 2.2 / MPS * dt;
            self.turn(self.lined.as_ref().map_or(self.hdg, |e| e.hdg), 5.0 * dt);
            self.shift(add(ZERO, unit(self.hdg), self.gs_kt * MPS * dt));
            if self.ias_kt() >= ROTATE_KT {
                self.lift_off();
            }
            return;
        }
        let Some(mut path) = self.path.take() else {
            // Whatever speed is left after an aborted take-off or an engine shutdown.
            self.gs_kt = (self.gs_kt - 2.0 / MPS * dt).max(0.0);
            self.shift(add(ZERO, unit(self.hdg), self.gs_kt * MPS * dt));
            if self.shutdown && self.gs_kt == 0.0 {
                self.engines = false;
                self.parking_brake = true;
            }
            return;
        };
        let wanted = path.heading();
        let push = matches!(path.kind, Kind::Push(_));
        let mut limit = if self.halted { 0.0 } else { path.limit_kt() };
        // Slow while the nose is far from the way ahead, as in a turn from a standstill.
        if !push && diff180(self.hdg, wanted).abs() > 30.0 {
            limit = limit.min(5.0);
        }
        let brake = if path.kind == Kind::Exit { 2.0 } else { 1.5 };
        self.gs_kt = limit
            .min(self.gs_kt + 0.6 / MPS * dt)
            .max(self.gs_kt - brake / MPS * dt);
        path.s += self.gs_kt * MPS * dt;
        if path.s >= path.stop - 1e-3 {
            path.s = path.stop;
            self.gs_kt = 0.0;
        }
        if push || self.gs_kt > 0.0 {
            self.turn(wanted, if push { 4.0 } else { 20.0 } * dt);
        }
        self.pos = self.frame().to_latlon(path.at(path.s));
        let turned = !push || diff180(self.hdg, wanted).abs() < 0.5;
        if path.s < path.stop || !turned {
            self.path = Some(path);
        } else if push {
            self.parking_brake = true;
        }
        if self.path.is_none()
            && let Some(points) = self.next.take()
        {
            self.taxi(points);
        }
    }

    fn lift_off(&mut self) {
        let end = self.lined.take();
        self.stay();
        self.tas_kt = self.ias_kt();
        self.on_ground = false;
        self.course = self.hdg;
        let track = end.map_or(self.hdg, |e| e.hdg);
        self.climbout = Some(track);
        self.lateral.get_or_insert(Lateral::Track(track));
        let level = ((self.alt_ft + GATE_FT) / 100.0).round() * 100.0;
        self.target_ft.get_or_insert(level);
    }

    fn step_air(&mut self, dt: f64) {
        let wind = self.world.weather(self.pos).wind;
        let terrain = self.world.terrain_ft(self.pos);
        let agl = self.alt_ft - terrain;
        if agl >= TURN_FT {
            self.climbout = None;
        }

        let mut target = self.target_ft.unwrap_or(self.alt_ft) + self.bust_ft;
        let mut speed = CRUISE_KT;
        if agl < GATE_FT || target - self.alt_ft > 300.0 {
            speed = CLIMB_KT;
        }
        let mut glide = f64::INFINITY;
        // Taken out so the guidance can change it.
        let mut lateral = self.lateral.take().unwrap_or(Lateral::Track(self.course));
        let wanted = match &mut lateral {
            Lateral::Heading(mag) => self.world.to_true(self.pos, *mag),
            Lateral::Track(t) => self.crab(*t, wind),
            Lateral::Direct(fix) => {
                let fix = *fix;
                let to = bearing_true(self.pos, fix);
                // Wider than the turning circle, so it never orbits the fix.
                if distance_nm(self.pos, fix) < 1.3 {
                    lateral = Lateral::Track(self.course);
                }
                self.crab(to, wind)
            }
            Lateral::Approach(a) => {
                speed = CLIMB_KT;
                // Below this only the glide path takes it down, whatever was ordered.
                let floor = (a.end.elev_ft + INTERCEPT_FT).max(terrain + 500.0);
                target = target
                    .min(a.end.elev_ft + GATE_FT + self.bust_ft)
                    .max(floor);
                let track = self.approach(a, &mut speed, &mut glide);
                self.crab(track, wind)
            }
        };
        self.lateral = Some(lateral);
        let on_approach = matches!(self.lateral, Some(Lateral::Approach(_)));
        if !on_approach {
            target = target.max(terrain + 500.0);
        }

        let wanted = self.climbout.map_or(wanted, |t| self.crab(t, wind));
        self.turn(wanted, TURN_DPS * dt);
        let change = 1.5 * dt;
        self.tas_kt += (speed - self.tas_kt).clamp(-change, change);

        let level = ((target - self.alt_ft) * 8.0).clamp(-DESCENT_FPM, CLIMB_FPM);
        let vs = level.min(glide);
        self.vs_fpm += (vs - self.vs_fpm).clamp(-400.0 * dt, 400.0 * dt);
        self.alt_ft += self.vs_fpm / 60.0 * dt;

        let v = add(wind, unit(self.hdg), self.tas_kt);
        self.gs_kt = v.x.hypot(v.y);
        self.course = heading(ZERO, v);
        self.shift(add(ZERO, v, MPS * dt));

        let mut landing = false;
        if let Some(Lateral::Approach(a)) = &self.lateral {
            let (end, cleared) = (a.end.clone(), a.cleared);
            let (along, aside) = end.axis(self.end_local(&end));
            let height = self.alt_ft - end.elev_ft;
            let over_runway = (0.0..end.length_m).contains(&along) && aside.abs() < 30.0;
            landing = a.established && over_runway;
            let missed = !cleared || aside.abs() > 60.0 || along > end.length_m / 2.0;
            if landing && height <= 0.0 {
                self.touch_down(&end);
            } else if a.established && missed && height <= DECISION_FT {
                self.go_around(((end.elev_ft + GATE_FT) / 100.0).round() * 100.0);
            }
        }
        // The only ground reached from the air is a runway.
        let lowest = self.world.terrain_ft(self.pos) + 1.0;
        if !self.on_ground && !landing && self.alt_ft < lowest {
            self.alt_ft = lowest;
            self.vs_fpm = self.vs_fpm.max(0.0);
        }
    }

    fn end_local(&self, end: &End) -> Xy {
        self.world.airport(end.field).frame.to_local(self.pos)
    }

    /// Track to fly; sets the speed and the vertical speed of the glide path.
    fn approach(&self, a: &mut Approach, speed: &mut f64, glide: &mut f64) -> f64 {
        let (along, aside) = a.end.axis(self.end_local(&a.end));
        let to_go = AIM_M - along;
        let height = self.alt_ft - a.end.elev_ft;
        let slope = 3f64.to_radians().tan();
        let above = height - to_go * slope / FT;
        if !a.established {
            let gate = a.end.at(AIM_M - GATE_NM * NM);
            let gate = self.world.airport(a.end.field).frame.to_latlon(gate);
            let intercept = aside.abs() < 2.5 * NM
                && to_go > 4.0 * NM + 1.5 * aside.abs()
                && to_go < 25.0 * NM
                && diff180(self.course, a.end.hdg).abs() < 120.0;
            a.established = above < 500.0 && (intercept || distance_nm(self.pos, gate) < 1.5);
            if !a.established {
                return bearing_true(self.pos, gate);
            }
        }
        if to_go < 5.0 * NM {
            *speed = FINAL_KT;
        }
        *glide = if height < 20.0 {
            -(100.0 + height.max(0.0) * 24.0)
        } else {
            (-self.gs_kt * MPS * 60.0 / FT * slope - above * 10.0).max(-DESCENT_FPM)
        };
        a.end.hdg - (aside / NM * 60.0).clamp(-45.0, 45.0)
    }

    fn touch_down(&mut self, end: &End) {
        self.on_ground = true;
        self.alt_ft = end.elev_ft;
        self.vs_fpm = 0.0;
        self.lateral = None;
        self.climbout = None;
        self.target_ft = None;
        self.bust_ft = 0.0;
        self.stay();
        let here = self.end_local(end);
        let (along, _) = end.axis(here);
        let v = self.gs_kt * MPS;
        let braking = v * v / (2.0 * 1.5) + 50.0;
        let exits = self.world.airport(end.field).runway_exits(&end.name);
        let exit = exits.iter().find(|e| e.along_m > along + braking);
        // Without an exit it stops on the runway and waits.
        let ahead = exit.map_or_else(
            || vec![end.at((along + braking).max(end.length_m - 60.0))],
            |e| e.points.clone(),
        );
        self.path = Path::new(Kind::Exit, [here].into_iter().chain(ahead));
    }

    /// Heading that keeps `track` in this wind.
    fn crab(&self, track: f64, wind: Xy) -> f64 {
        let cross = dot(wind, unit(track + 90.0));
        let sin = (cross / self.tas_kt.max(1.0)).clamp(-0.5, 0.5);
        norm360(track - sin.asin().to_degrees())
    }

    fn turn(&mut self, to: f64, max: f64) {
        self.hdg = norm360(self.hdg + diff180(self.hdg, to).clamp(-max, max));
    }

    fn shift(&mut self, metres: Xy) {
        self.pos = LocalFrame::new(self.pos).to_latlon(metres);
    }
}

const ZERO: Xy = Xy { x: 0.0, y: 0.0 };

fn finite(p: LatLon) -> bool {
    p.lat.abs() <= 90.0 && p.lon.abs() <= 180.0
}
