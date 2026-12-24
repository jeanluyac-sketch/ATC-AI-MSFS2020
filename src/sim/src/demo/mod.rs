//! Built-in simulator: one simple aircraft between two fictitious airports. Simulated time only.

mod motion;
mod path;
mod world;

#[cfg(test)]
mod tests;

use atc_airport::synthetic;
use atc_contracts::atc::Role;
use atc_contracts::geo::{LatLon, distance_nm};
use atc_contracts::guard::{ApprovedCommand, SimCommand};
use atc_contracts::raw::RawAirport;
use atc_contracts::sim::{
    AircraftIdent, AircraftState, AirportRef, Environment, Hz, RadioState, Radios, SimEvent,
    SimLink, TrafficTarget,
};

use motion::Motion;
use world::World;

const STEP_S: f64 = 0.1;
/// One aircraft sample every 0.2 s.
const SAMPLE_STEPS: u64 = 2;
const TRAFFIC_STEPS: u64 = 10;
const TRAFFIC_RANGE_NM: f64 = 40.0;

/// What the crew does next. Altitudes are MSL, `Heading` is magnetic.
///
/// An order that makes no sense in the present state (`Taxi` in flight, an unknown runway, a value
/// that is not finite) is ignored. `Heading`, `Direct`, `Climb` and `Descend` given on the ground
/// apply after take-off.
#[derive(Clone, Debug, PartialEq)]
pub enum DemoOrder {
    /// `points` goes from the stand back to the taxiway.
    Pushback {
        facing_true: f64,
        points: Vec<LatLon>,
    },
    /// Stops short when the last point is a holding point.
    Taxi(Vec<LatLon>),
    LineUp {
        icao: String,
        runway: String,
    },
    /// Lines up first when needed.
    Takeoff {
        icao: String,
        runway: String,
    },
    Climb(f64),
    Descend(f64),
    Heading(f64),
    Direct(LatLon),
    Approach {
        icao: String,
        runway: String,
    },
    /// Without it the approach ends in a go-around at 200 ft.
    Land,
    GoAround {
        alt_ft: f64,
    },
    /// Stops on the ground, even in the take-off roll; `Continue` resumes the taxi.
    Hold,
    Continue,
    Shutdown,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    Disconnect,
    /// Repeats the initial sequence of events.
    Reconnect,
    /// On the ground when the altitude is not above the terrain.
    Teleport(LatLon, f64),
    /// An aircraft standing on (icao, runway end or id); `None` removes it.
    RunwayBlocked(Option<(String, String)>),
    /// Every COM stops working.
    RadioFailure,
    Squawk(u16),
    /// Flies this many feet off the assigned altitude until the next altitude order.
    AltitudeBust(f64),
}

pub struct DemoSim {
    raws: Vec<RawAirport>,
    motion: Motion,
    radios: Radios,
    /// Time of the first poll and steps done since.
    start: Option<f64>,
    steps: u64,
    linked: bool,
    greeted: bool,
    farewell: bool,
    requests: Vec<String>,
    sent_radios: Option<Radios>,
    blocked: Option<(String, String)>,
    traffic_sent: bool,
}

impl DemoSim {
    pub fn new(seed: u64) -> Self {
        let raws = vec![
            synthetic::alpha(),
            synthetic::bravo(),
            synthetic::uncontrolled(),
            synthetic::center_station_airport(),
        ];
        let motion = Motion::new(World::new(&raws, seed));
        let freq = |role| {
            let s = motion.world.airports.by_role("ZZAA", role);
            s.map_or(121_500_000, |s| s.freq)
        };
        let radios = Radios {
            com: vec![
                radio(1, freq(Role::Atis), freq(Role::Clearance)),
                radio(2, 121_500_000, freq(Role::Tower)),
            ],
            transmitter: Some(1),
            squawk: Some(2000),
        };
        Self {
            raws,
            motion,
            radios,
            start: None,
            steps: 0,
            linked: true,
            greeted: false,
            farewell: false,
            requests: vec![],
            sent_radios: None,
            blocked: None,
            traffic_sent: false,
        }
    }

    pub fn obey(&mut self, order: DemoOrder) {
        self.motion.obey(order);
    }

    pub fn inject(&mut self, fault: Fault) {
        match fault {
            Fault::Disconnect => {
                self.farewell |= self.linked && self.greeted;
                self.linked = false;
                self.greeted = false;
                self.requests.clear();
            }
            Fault::Reconnect => self.linked = true,
            Fault::Teleport(pos, alt_ft) => self.motion.teleport(pos, alt_ft),
            Fault::RunwayBlocked(runway) => self.blocked = runway,
            Fault::RadioFailure => {
                for r in &mut self.radios.com {
                    r.status_ok = false;
                    r.receiving = false;
                }
            }
            Fault::Squawk(code) => self.radios.squawk = Some(code),
            Fault::AltitudeBust(ft) => self.motion.bust(ft),
        }
    }

    fn greet(&mut self, t: f64, out: &mut Vec<SimEvent>) {
        self.greeted = true;
        out.push(SimEvent::Connected { sim: "Demo".into() });
        out.push(SimEvent::AirportList(
            self.raws
                .iter()
                .map(|r| AirportRef {
                    icao: r.icao.clone(),
                    pos: r.pos,
                    elev_ft: r.elev_m / 0.3048,
                })
                .collect(),
        ));
        out.push(SimEvent::Plan(synthetic::plan()));
        self.sent_radios = None;
        self.send_radios(out);
        out.push(self.aircraft(t));
    }

    fn send_radios(&mut self, out: &mut Vec<SimEvent>) {
        let (pos, alt) = (self.motion.pos, self.motion.alt_ft);
        let near = self.motion.world.airports.stations_in_range(pos, alt);
        for r in &mut self.radios.com {
            // The simulator identifies airport stations, never a Center.
            let found = near
                .iter()
                .filter(|s| s.freq == r.active && r.status_ok)
                .find_map(|s| Some((s.airport.clone(), sim_type(s.role)?.to_string())));
            (r.sim_ident, r.sim_type) = found.unzip();
        }
        if self.sent_radios.as_ref() != Some(&self.radios) {
            self.sent_radios = Some(self.radios.clone());
            out.push(SimEvent::Radios(self.radios.clone()));
        }
    }

    fn aircraft(&self, t: f64) -> SimEvent {
        let m = &self.motion;
        let air = m.world.weather(m.pos);
        SimEvent::Aircraft(Box::new(AircraftState {
            t,
            paused: false,
            on_ground: m.on_ground,
            pos: m.pos,
            alt_msl_ft: m.alt_ft,
            // The demo crew always has the local QNH set.
            alt_ind_ft: m.alt_ft,
            alt_agl_ft: (m.alt_ft - m.world.terrain_ft(m.pos)).max(0.0),
            gs_kt: m.gs_kt,
            ias_kt: m.ias_kt(),
            vs_fpm: m.vs_fpm,
            hdg_true: m.hdg,
            hdg_mag: m.world.to_mag(m.pos, m.hdg),
            track_true: m.track(),
            parking_brake: Some(m.parking_brake),
            engines_running: Some(m.engines),
            weight_lb: Some(5400.0),
            ident: AircraftIdent {
                title: "ATC-AI Demo Aircraft".into(),
                atc_id: "ZZ-DMO".into(),
                ..AircraftIdent::default()
            },
            env: Environment {
                wind_kt: Some(air.wind_kt()),
                wind_dir_true: Some(air.wind_from()),
                qnh_hpa: Some(air.qnh_hpa),
                temp_c: Some(air.temp_c - 0.00198 * (m.alt_ft - m.world.terrain_ft(m.pos))),
                visibility_m: Some(10_000.0),
                precipitation: Some(false),
            },
        }))
    }

    fn send_traffic(&mut self, out: &mut Vec<SimEvent>) {
        let mut targets = vec![self.motion.world.taxiing(self.steps as f64 * STEP_S)];
        targets.extend(
            self.blocked
                .as_ref()
                .and_then(|(icao, runway)| self.motion.world.parked_on(icao, runway)),
        );
        targets.retain(|t: &TrafficTarget| distance_nm(t.pos, self.motion.pos) < TRAFFIC_RANGE_NM);
        // An empty list only once, to clear the previous one.
        if !targets.is_empty() || self.traffic_sent {
            self.traffic_sent = !targets.is_empty();
            out.push(SimEvent::Traffic(targets));
        }
    }
}

impl SimLink for DemoSim {
    fn poll(&mut self, now: f64, out: &mut Vec<SimEvent>) {
        if !now.is_finite() {
            return;
        }
        let start = *self.start.get_or_insert(now);
        if std::mem::take(&mut self.farewell) {
            out.push(SimEvent::Disconnected {
                reason: "Demo fault".into(),
            });
        }
        if self.linked && !self.greeted {
            self.greet(start + self.steps as f64 * STEP_S, out);
        }
        loop {
            // Counted, not accumulated: the same instants whatever the polling rate.
            let t = start + (self.steps + 1) as f64 * STEP_S;
            if t > now + 1e-6 {
                break;
            }
            self.steps += 1;
            self.motion.step(STEP_S);
            if !self.linked {
                continue;
            }
            if self.steps.is_multiple_of(SAMPLE_STEPS) {
                out.push(self.aircraft(t));
                self.send_radios(out);
            }
            if self.steps.is_multiple_of(TRAFFIC_STEPS) {
                self.send_traffic(out);
            }
        }
        if !self.linked {
            return;
        }
        self.send_radios(out);
        for icao in std::mem::take(&mut self.requests) {
            out.push(match self.raws.iter().find(|r| r.icao == icao) {
                Some(r) => SimEvent::Airport(Box::new(r.clone())),
                None => SimEvent::AirportMissing(icao),
            });
        }
    }

    fn request_airport(&mut self, icao: &str) {
        if self.linked {
            self.requests.push(icao.into());
        }
    }

    fn execute(&mut self, cmd: &ApprovedCommand) -> Result<(), String> {
        if !self.linked {
            return Err("demo simulator disconnected".into());
        }
        let com = |radios: &mut Radios, index: u8, f: fn(&mut RadioState, Hz), hz: Hz| {
            let r = radios.com.iter_mut().find(|r| r.index == index);
            let r = r.ok_or_else(|| format!("no COM{index}"))?;
            if !r.status_ok {
                return Err(format!("COM{index} failed"));
            }
            f(r, hz);
            Ok(())
        };
        let radios = &mut self.radios;
        match cmd.cmd() {
            SimCommand::SetActive { com: i, hz } => com(radios, i, |r, hz| r.active = hz, hz),
            SimCommand::SetStandby { com: i, hz } => com(radios, i, |r, hz| r.standby = hz, hz),
            SimCommand::Swap { com: i } => com(
                radios,
                i,
                |r, _| std::mem::swap(&mut r.active, &mut r.standby),
                0,
            ),
            SimCommand::SelectTransmitter { com: i } => {
                com(radios, i, |_, _| (), 0)?;
                radios.transmitter = Some(i);
                Ok(())
            }
            SimCommand::SetSquawk { code } => {
                radios.squawk = Some(code);
                Ok(())
            }
            // Nothing readable changes in the simulator.
            SimCommand::Ident => Ok(()),
        }
    }
}

fn radio(index: u8, active: Hz, standby: Hz) -> RadioState {
    RadioState {
        index,
        available: true,
        status_ok: true,
        active,
        standby,
        receiving: true,
        spacing_833: false,
        sim_ident: None,
        sim_type: None,
        volume: Some(1.0),
    }
}

/// `COM ACTIVE FREQ TYPE`.
fn sim_type(role: Role) -> Option<&'static str> {
    Some(match role {
        Role::Atis => "ATIS",
        Role::Clearance => "CLR",
        Role::Ground => "GND",
        Role::Tower => "TWR",
        Role::Departure => "DEP",
        Role::Approach => "APPR",
        Role::Ctaf => "CTAF",
        _ => return None,
    })
}
