//! Snapshot for the window.

use std::sync::Arc;

use atc_airport::{Resolution, TaxiRoute};
use atc_contracts::atc::Station;
use atc_contracts::geo::{bearing_true, diff180, distance_nm, norm360};
use atc_contracts::ui::{
    AircraftSummary, MapModel, MapOverlay, Proposal, UiModel, UiRadio, UiStation,
};
use atc_engine::{PilotTx, TxFrom};
use atc_phrase::station_name;

use super::{Link, NOTHING_KEPT, ONLY_LISTENING, Session};

impl Session {
    pub fn model(&self) -> UiModel {
        let view = self.engine.view();
        let named = |s| self.named(s);
        let mut strips = view.strips;
        for s in &mut strips {
            s.station = self.local(&s.station);
        }
        let world = self.scene.world();
        let near = self.scene.near();
        let map = near.map(|a| {
            let mut kept = self.map.borrow_mut();
            let same = |m: &&Arc<MapModel>| m.icao == a.icao;
            let map = kept.as_ref().filter(same).cloned();
            let map = map.unwrap_or_else(|| Arc::new(a.map()));
            *kept = Some(map.clone());
            map
        });
        UiModel {
            conn: self.conn.clone(),
            demo: self.is_demo(),
            time_scale: self.scale,
            clock_held: self.clock_held(),
            aircraft: self.aircraft(),
            airport: near.map(|a| a.icao.clone()),
            radios: self.radios(),
            transmitter: self.scene.radios.transmitter,
            cues: world.map_or(vec![], |w| self.engine.cues(&w)),
            log: self.log.clone(),
            map,
            overlay: self.overlay(view.route.as_ref()),
            proposals: self.shown_proposals(),
            alerts: self.shown_alerts(),
            voice: self.voice_status(),
            ai: self.ai_status(),
            pm_level: self.pm_level,
            stopped: self.guard.stopped(),
            plan: self.scene.plan.clone(),
            now: self.scene.now - self.began,
            assigned_squawk: view.assigned.squawk,
            inputs: self.devices.inputs.clone(),
            outputs: self.devices.outputs.clone(),
            captured: self.captured,
            has_api_key: self.has_key,
            memory: self.memory,
            callsign: view.callsign,
            phase: view.phase,
            active: view.active.map(named),
            expected: view.expected.map(named),
            strips,
        }
    }

    fn shown_proposals(&self) -> Vec<Proposal> {
        let mut all = self.proposals.clone();
        all.iter_mut().for_each(|p| p.expires -= self.began);
        all
    }

    fn shown_alerts(&self) -> Vec<String> {
        let lasting = match self.link {
            _ if self.audits() => None,
            Link::None => None,
            Link::Demo(_) => Some(NOTHING_KEPT),
            Link::Sim(_) => Some(ONLY_LISTENING),
        };
        let brief = self.alerts.iter().map(|a| a.0.as_str());
        let brief = brief.filter(|a| Some(*a) != lasting);
        lasting.into_iter().chain(brief).map(String::from).collect()
    }

    /// The window compares names, so everything in the model uses this form.
    fn named(&self, s: Station) -> Station {
        let name = station_name(&s, self.profile);
        Station { name, ..s }
    }

    pub(super) fn list_devices(&mut self) {
        self.listing = self.deps.audio.as_ref().map(|a| a.devices());
    }

    fn aircraft(&self) -> Option<AircraftSummary> {
        let a = self.scene.ac.as_ref()?;
        let airports = &self.scene.airports;
        let dest = self.scene.plan.destination.as_ref().and_then(|d| {
            let loaded = airports.get(d).map(|a| a.pos);
            loaded.or_else(|| airports.reference(d).map(|r| r.pos))
        });
        let variation = diff180(a.hdg_mag, a.hdg_true);
        Some(AircraftSummary {
            title: a.ident.title.clone(),
            on_ground: a.on_ground,
            alt_ft: a.alt_ind_ft,
            gs_kt: a.gs_kt,
            vs_fpm: a.vs_fpm,
            hdg_mag: a.hdg_mag,
            squawk: self.scene.radios.squawk,
            dest_nm: dest.map(|d| distance_nm(a.pos, d)),
            dest_bearing_mag: dest.map(|d| norm360(bearing_true(a.pos, d) - variation)),
        })
    }

    fn radios(&self) -> Vec<UiRadio> {
        let resolve = |com: u8| {
            let tx = PilotTx {
                text: String::new(),
                from: TxFrom::Pilot,
                com,
                low_confidence: false,
            };
            let w = self.scene.world()?;
            Some(self.engine.plan_turn(&w, &tx).resolution)
        };
        let coms = self.scene.radios.com.iter();
        coms.map(|r| {
            let (station, status) = match resolve(r.index) {
                _ if !(r.available && r.status_ok) => (None, UiStation::Off),
                Some(Resolution::Resolved { station, .. }) => {
                    (Some(self.named(station).name), UiStation::Resolved)
                }
                Some(Resolution::Ambiguous(who)) => {
                    let who = who.into_iter().map(|s| self.named(s));
                    (None, UiStation::Ambiguous(who.collect()))
                }
                Some(Resolution::Unknown(_)) | None => (None, UiStation::Unknown),
            };
            UiRadio {
                index: r.index,
                active: r.active,
                standby: r.standby,
                station,
                status,
            }
        })
        .collect()
    }

    fn overlay(&self, route: Option<&TaxiRoute>) -> MapOverlay {
        let (Some(at), Some(ac)) = (self.scene.near(), &self.scene.ac) else {
            return MapOverlay::default();
        };
        let local = |p| at.frame.to_local(p);
        let traffic = self.scene.traffic.iter();
        // A taxi route exists only on the ground, at this same airport.
        let route = route.filter(|_| ac.on_ground);
        MapOverlay {
            aircraft: Some((local(ac.pos), ac.hdg_true)),
            route: route.map_or(vec![], |r| r.points.clone()),
            traffic: traffic
                .filter(|t| distance_nm(t.pos, at.pos) < 5.0)
                .map(|t| (local(t.pos), t.hdg_true))
                .collect(),
            hold: route.and_then(|r| r.hold_short.as_ref()).map(|h| h.pos),
        }
    }
}
