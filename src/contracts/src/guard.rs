//! Command permission layer (doc 15 §3.1): the only way to write to the simulator.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::sim::Hz;

/// Seconds the pilot has to confirm a proposal.
pub const CONFIRM_WINDOW_S: f64 = 30.0;
/// Minimum seconds between two approved commands.
pub const MIN_INTERVAL_S: f64 = 2.0;

/// Closed catalogue of writes (doc 03 §3.12); `com` is 1 to 3 and `code` reads as decimal digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SimCommand {
    SetActive { com: u8, hz: Hz },
    SetStandby { com: u8, hz: Hz },
    Swap { com: u8 },
    SelectTransmitter { com: u8 },
    SetSquawk { code: u16 },
    Ident,
}

/// `User` is a click in the window: already confirmed, still validated, rate limited and audited.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RequestedBy {
    User,
    Pm,
}

/// What someone wants written to the simulator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CommandRequest {
    pub by: RequestedBy,
    pub cmd: SimCommand,
}

/// Values and equipment a command may refer to; the empty default denies everything.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundedValues {
    /// Frequencies in the engine state or the station directory.
    pub freqs: BTreeSet<Hz>,
    /// Assigned squawk.
    pub squawk: Option<u16>,
    /// Usable COM radios (available and status OK), by index.
    pub coms: BTreeMap<u8, ComRadio>,
    /// The aircraft has a readable transponder.
    pub transponder: bool,
    /// Commands are refused while the simulator is paused.
    pub paused: bool,
}

/// State of a usable COM radio that matters to validation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComRadio {
    pub standby: Hz,
    pub spacing_833: bool,
}

/// A command that passed every rule; only [`Guard`] builds one.
///
/// It is readable from outside:
/// ```
/// use atc_contracts::guard::{ApprovedCommand, SimCommand};
/// fn read(a: &ApprovedCommand) -> (SimCommand, u64) { (a.cmd(), a.audit_id()) }
/// ```
/// but cannot be built, copied or deserialised there:
/// ```compile_fail,E0451
/// use atc_contracts::guard::{ApprovedCommand, SimCommand};
/// let a = ApprovedCommand { cmd: SimCommand::Ident, audit_id: 1 };
/// ```
/// ```compile_fail,E0277
/// use atc_contracts::guard::ApprovedCommand;
/// let a: ApprovedCommand = serde_json::from_str("{}").unwrap();
/// ```
/// ```compile_fail,E0599
/// use atc_contracts::guard::ApprovedCommand;
/// fn twice(a: ApprovedCommand) -> [ApprovedCommand; 2] { [a.clone(), a] }
/// ```
// No Clone, Default or Deserialize: each would be a way around Guard.
#[derive(Debug, PartialEq, Eq)]
pub struct ApprovedCommand {
    cmd: SimCommand,
    audit_id: u64,
}

impl ApprovedCommand {
    pub fn cmd(&self) -> SimCommand {
        self.cmd
    }

    pub fn audit_id(&self) -> u64 {
        self.audit_id
    }
}

#[derive(Debug, PartialEq)]
pub enum Decision {
    Approved(ApprovedCommand),
    NeedsConfirmation { id: u64, expires: f64 },
    Denied(Deny),
}

/// Why a command was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Deny {
    Stopped,
    OriginNotAllowed,
    ValueNotGrounded,
    ConfirmationTimeout,
    RejectedByPilot,
    UnknownRequest,
    RateLimited,
    InvalidArgument,
    SimPaused,
    /// Time not finite, or earlier than the proposal.
    InvalidClock,
    /// The autonomy level changed while the proposal was pending.
    LevelChanged,
    AuditUnavailable,
}

impl Deny {
    /// Stable code for logs (doc 15 §3.10; `SIM_PAUSED` from doc 03 §3.12).
    pub fn code(self) -> &'static str {
        match self {
            Deny::Stopped => "SEC_STOPPED",
            Deny::OriginNotAllowed => "SEC_ORIGIN_NOT_ALLOWED",
            Deny::ValueNotGrounded => "SEC_VALUE_NOT_GROUNDED",
            Deny::ConfirmationTimeout => "SEC_CONFIRMATION_TIMEOUT",
            Deny::RejectedByPilot => "SEC_REJECTED_BY_PILOT",
            Deny::UnknownRequest => "SEC_UNKNOWN_REQUEST",
            Deny::RateLimited => "SEC_RATE_LIMITED",
            Deny::InvalidArgument => "SEC_INVALID_ARGUMENT",
            Deny::SimPaused => "SIM_PAUSED",
            Deny::InvalidClock => "SEC_INVALID_CLOCK",
            Deny::LevelChanged => "SEC_LEVEL_CHANGED",
            Deny::AuditUnavailable => "SEC_AUDIT_UNAVAILABLE",
        }
    }
}

/// One decision, as written to the audit trail.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuditRecord {
    pub id: u64,
    /// `None` when the clock was not finite, so the record stays readable as JSON.
    pub t: Option<f64>,
    /// Proposal this decision answers; its id is the audit id of the proposal record.
    pub proposal: Option<u64>,
    /// `None` when the answered proposal no longer exists.
    pub request: Option<CommandRequest>,
    pub pm_level: u8,
    pub outcome: AuditOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuditOutcome {
    Approved,
    Proposed,
    Denied(Deny),
}

#[derive(Clone, Copy, Debug)]
struct Pending {
    req: CommandRequest,
    /// Standby frequency the pilot saw when a swap was proposed.
    standby: Option<Hz>,
    made: f64,
    expires: f64,
}

/// Owns the emergency stop, autonomy level, rate limit and pending confirmations.
#[derive(Debug)]
pub struct Guard {
    pm_level: u8,
    stopped: bool,
    last_id: u64,
    last_approved: Option<f64>,
    pending: BTreeMap<u64, Pending>,
}

type Audit<'a> = &'a mut dyn FnMut(&AuditRecord) -> bool;

impl Guard {
    pub fn new(pm_level: u8) -> Self {
        Self {
            pm_level,
            stopped: false,
            last_id: 0,
            last_approved: None,
            pending: BTreeMap::new(),
        }
    }

    /// Pending proposals were made under the old level, so they are dropped and audited.
    pub fn set_pm_level(&mut self, level: u8, now: f64, audit: Audit) {
        self.drop_pending(Deny::LevelChanged, now, audit);
        self.pm_level = level;
    }

    pub fn request(
        &mut self,
        req: CommandRequest,
        grounded: &GroundedValues,
        now: f64,
        audit: Audit,
    ) -> Decision {
        let pm = req.by == RequestedBy::Pm;
        let denial = if self.stopped {
            Some(Deny::Stopped)
        } else if !now.is_finite() {
            Some(Deny::InvalidClock)
        } else if pm && self.pm_level < 2 {
            Some(Deny::OriginNotAllowed)
        } else if pm && !is_grounded(req.cmd, grounded) {
            Some(Deny::ValueNotGrounded)
        } else if !pm && self.rate_limited(now) {
            Some(Deny::RateLimited)
        } else {
            // Checked before asking, so the pilot never confirms something that would be refused.
            validate(req.cmd, grounded).err()
        };
        if let Some(why) = denial {
            return self.deny(why, None, Some(req), now, audit);
        }
        if !pm {
            return self.approve(req, None, now, audit);
        }
        if !self.record(None, Some(req), AuditOutcome::Proposed, now, audit) {
            return Decision::Denied(Deny::AuditUnavailable);
        }
        let (id, expires) = (self.last_id, now + CONFIRM_WINDOW_S);
        self.pending.insert(
            id,
            Pending {
                req,
                standby: swap_standby(req.cmd, grounded),
                made: now,
                expires,
            },
        );
        Decision::NeedsConfirmation { id, expires }
    }

    /// The pilot accepted proposal `id`, checked again against the values of this moment.
    ///
    /// When rate limited or paused it stays pending and can be confirmed again.
    pub fn confirm(
        &mut self,
        id: u64,
        grounded: &GroundedValues,
        now: f64,
        audit: Audit,
    ) -> Decision {
        let Some(&Pending {
            req,
            standby,
            made,
            expires,
        }) = self.pending.get(&id)
        else {
            let why = if self.stopped {
                Deny::Stopped
            } else {
                Deny::UnknownRequest
            };
            return self.deny(why, Some(id), None, now, audit);
        };
        let denial = if !now.is_finite() || now < made {
            Some(Deny::InvalidClock)
        } else if now > expires {
            Some(Deny::ConfirmationTimeout)
        } else if !is_grounded(req.cmd, grounded) || swap_standby(req.cmd, grounded) != standby {
            Some(Deny::ValueNotGrounded)
        } else if self.rate_limited(now) {
            Some(Deny::RateLimited)
        } else {
            validate(req.cmd, grounded).err()
        };
        if !matches!(denial, Some(Deny::RateLimited | Deny::SimPaused)) {
            self.pending.remove(&id);
        }
        if let Some(why) = denial {
            return self.deny(why, Some(id), Some(req), now, audit);
        }
        self.approve(req, Some(id), now, audit)
    }

    /// The pilot refused proposal `id`.
    pub fn reject(&mut self, id: u64, now: f64, audit: Audit) {
        if let Some(p) = self.pending.remove(&id) {
            self.deny(Deny::RejectedByPilot, Some(id), Some(p.req), now, audit);
        }
    }

    /// Drops and audits proposals nobody answered; returns their ids.
    pub fn expire(&mut self, now: f64, audit: Audit) -> Vec<u64> {
        let expired: Vec<(u64, Pending)> = self
            .pending
            .iter()
            .filter(|(_, p)| now > p.expires)
            .map(|(&id, &p)| (id, p))
            .collect();
        for (id, p) in &expired {
            self.pending.remove(id);
            self.deny(
                Deny::ConfirmationTimeout,
                Some(*id),
                Some(p.req),
                now,
                audit,
            );
        }
        expired.into_iter().map(|(id, _)| id).collect()
    }

    /// Emergency stop: refuses everything, then drops and audits pending proposals.
    ///
    /// It takes effect even if the clock or the audit trail fails.
    pub fn stop(&mut self, now: f64, audit: Audit) {
        self.stopped = true;
        self.drop_pending(Deny::Stopped, now, audit);
    }

    pub fn release(&mut self) {
        self.stopped = false;
    }

    pub fn stopped(&self) -> bool {
        self.stopped
    }

    fn drop_pending(&mut self, why: Deny, now: f64, audit: Audit) {
        for (id, p) in std::mem::take(&mut self.pending) {
            self.deny(why, Some(id), Some(p.req), now, audit);
        }
    }

    fn rate_limited(&self, now: f64) -> bool {
        self.last_approved.is_some_and(|t| now - t < MIN_INTERVAL_S)
    }

    fn approve(
        &mut self,
        req: CommandRequest,
        proposal: Option<u64>,
        now: f64,
        audit: Audit,
    ) -> Decision {
        // Fail closed: no audit trail, no command.
        if !self.record(proposal, Some(req), AuditOutcome::Approved, now, audit) {
            return Decision::Denied(Deny::AuditUnavailable);
        }
        self.last_approved = Some(now);
        Decision::Approved(ApprovedCommand {
            cmd: req.cmd,
            audit_id: self.last_id,
        })
    }

    fn deny(
        &mut self,
        why: Deny,
        proposal: Option<u64>,
        request: Option<CommandRequest>,
        now: f64,
        audit: Audit,
    ) -> Decision {
        // Already refused, so a failed audit changes nothing here.
        self.record(proposal, request, AuditOutcome::Denied(why), now, audit);
        Decision::Denied(why)
    }

    fn record(
        &mut self,
        proposal: Option<u64>,
        request: Option<CommandRequest>,
        outcome: AuditOutcome,
        now: f64,
        audit: Audit,
    ) -> bool {
        self.last_id += 1;
        audit(&AuditRecord {
            id: self.last_id,
            t: now.is_finite().then_some(now),
            proposal,
            request,
            pm_level: self.pm_level,
            outcome,
        })
    }
}

/// Rule 4: the value must come from the engine or the station directory.
fn is_grounded(cmd: SimCommand, g: &GroundedValues) -> bool {
    match cmd {
        SimCommand::SetActive { hz, .. } | SimCommand::SetStandby { hz, .. } => {
            g.freqs.contains(&hz)
        }
        // A swap activates the standby frequency, so that is the value to trace.
        SimCommand::Swap { com } => g
            .coms
            .get(&com)
            .is_none_or(|r| g.freqs.contains(&r.standby)),
        SimCommand::SetSquawk { code } => g.squawk == Some(code),
        SimCommand::SelectTransmitter { .. } | SimCommand::Ident => true,
    }
}

/// Frequency a swap would activate; `None` for any other command.
fn swap_standby(cmd: SimCommand, g: &GroundedValues) -> Option<Hz> {
    match cmd {
        SimCommand::Swap { com } => g.coms.get(&com).map(|r| r.standby),
        _ => None,
    }
}

/// Rule 7: equipment, range and format (doc 03 §3.12).
fn validate(cmd: SimCommand, g: &GroundedValues) -> Result<(), Deny> {
    if g.paused {
        return Err(Deny::SimPaused);
    }
    let ok = match cmd {
        SimCommand::SetActive { com, hz } | SimCommand::SetStandby { com, hz } => g
            .coms
            .get(&com)
            .is_some_and(|r| valid_com_hz(hz, r.spacing_833)),
        SimCommand::Swap { com } | SimCommand::SelectTransmitter { com } => {
            g.coms.contains_key(&com)
        }
        SimCommand::SetSquawk { code } => g.transponder && valid_squawk(code),
        SimCommand::Ident => g.transponder,
    };
    if ok {
        Ok(())
    } else {
        Err(Deny::InvalidArgument)
    }
}

fn valid_com_hz(hz: Hz, spacing_833: bool) -> bool {
    // 8.33 kHz channel names step by 5 kHz and never end in 20, 45, 70 or 95.
    // Whether MSFS expects the channel name or the true carrier is still unverified (V06-01).
    let on_grid = if spacing_833 {
        hz.is_multiple_of(5_000) && hz % 25_000 != 20_000
    } else {
        hz.is_multiple_of(25_000)
    };
    (118_000_000..=136_975_000).contains(&hz) && on_grid
}

fn valid_squawk(code: u16) -> bool {
    code <= 7777 && [1, 10, 100, 1000].iter().all(|d| code / d % 10 <= 7)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWR: Hz = 118_700_000;

    fn grounded() -> GroundedValues {
        let radio = |standby, spacing_833| ComRadio {
            standby,
            spacing_833,
        };
        GroundedValues {
            freqs: [TWR, 121_900_000].into(),
            squawk: Some(4271),
            coms: [(1, radio(TWR, false)), (2, radio(122_800_000, true))].into(),
            transponder: true,
            paused: false,
        }
    }

    fn ask(g: &mut Guard, by: RequestedBy, cmd: SimCommand, now: f64) -> Decision {
        g.request(CommandRequest { by, cmd }, &grounded(), now, &mut |_| true)
    }

    fn user(cmd: SimCommand) -> Decision {
        ask(&mut Guard::new(0), RequestedBy::User, cmd, 0.0)
    }

    fn pm(level: u8, cmd: SimCommand) -> Decision {
        ask(&mut Guard::new(level), RequestedBy::Pm, cmd, 0.0)
    }

    fn propose(g: &mut Guard, now: f64) -> u64 {
        match ask(g, RequestedBy::Pm, TUNE, now) {
            Decision::NeedsConfirmation { id, expires } => {
                assert_eq!(expires, now + CONFIRM_WINDOW_S);
                id
            }
            other => panic!("{other:?}"),
        }
    }

    const TUNE: SimCommand = SimCommand::SetActive { com: 1, hz: TWR };

    fn denied(d: Decision, why: Deny) {
        assert_eq!(d, Decision::Denied(why));
    }

    fn approved(d: Decision, cmd: SimCommand) {
        assert!(
            matches!(&d, Decision::Approved(a) if a.cmd() == cmd),
            "{d:?}"
        );
    }

    #[test]
    fn rule_1_emergency_stop() {
        let mut g = Guard::new(2);
        let id = propose(&mut g, 0.0);
        g.stop(1.0, &mut |_| false);
        assert!(g.stopped());
        denied(ask(&mut g, RequestedBy::User, TUNE, 1.0), Deny::Stopped);
        denied(
            g.confirm(id, &grounded(), 1.0, &mut |_| true),
            Deny::Stopped,
        );
        g.release();
        denied(
            g.confirm(id, &grounded(), 1.0, &mut |_| true),
            Deny::UnknownRequest,
        );
        approved(ask(&mut g, RequestedBy::User, TUNE, 1.0), TUNE);
    }

    #[test]
    fn rule_3_pm_needs_level_2() {
        denied(pm(1, TUNE), Deny::OriginNotAllowed);
        for level in [2, 3] {
            assert!(matches!(
                pm(level, TUNE),
                Decision::NeedsConfirmation { .. }
            ));
        }
        let mut g = Guard::new(2);
        let id = propose(&mut g, 0.0);
        g.set_pm_level(1, 0.5, &mut |_| true);
        denied(
            g.confirm(id, &grounded(), 1.0, &mut |_| true),
            Deny::UnknownRequest,
        );
    }

    #[test]
    fn rule_4_pm_values_are_grounded() {
        for cmd in [
            SimCommand::SetStandby {
                com: 1,
                hz: 119_000_000,
            },
            SimCommand::Swap { com: 2 },
            SimCommand::SetSquawk { code: 1200 },
        ] {
            denied(pm(2, cmd), Deny::ValueNotGrounded);
            approved(user(cmd), cmd);
        }
        for cmd in [
            SimCommand::SetStandby { com: 1, hz: TWR },
            SimCommand::Swap { com: 1 },
            SimCommand::SetSquawk { code: 4271 },
        ] {
            assert!(matches!(pm(2, cmd), Decision::NeedsConfirmation { .. }));
        }
    }

    #[test]
    fn rule_5_confirmation() {
        let mut g = Guard::new(2);
        let id = propose(&mut g, 0.0);
        approved(g.confirm(id, &grounded(), 30.0, &mut |_| true), TUNE);
        denied(
            g.confirm(id, &grounded(), 40.0, &mut |_| true),
            Deny::UnknownRequest,
        );

        let id = propose(&mut g, 100.0);
        denied(
            g.confirm(id, &grounded(), 130.1, &mut |_| true),
            Deny::ConfirmationTimeout,
        );

        let id = propose(&mut g, 200.0);
        g.reject(id, 201.0, &mut |_| true);
        denied(
            g.confirm(id, &grounded(), 202.0, &mut |_| true),
            Deny::UnknownRequest,
        );

        let id = propose(&mut g, 300.0);
        assert!(g.expire(330.0, &mut |_| true).is_empty());
        assert_eq!(g.expire(330.1, &mut |_| true), [id]);
    }

    #[test]
    fn confirmation_uses_current_values() {
        let mut g = Guard::new(2);
        let mut confirm_with = |v: GroundedValues| {
            let id = propose(&mut g, 0.0);
            let first = g.confirm(id, &v, 1.0, &mut |_| true);
            (first, g.confirm(id, &grounded(), 1.0, &mut |_| true))
        };

        let (first, retry) = confirm_with(GroundedValues {
            freqs: BTreeSet::new(),
            ..grounded()
        });
        denied(first, Deny::ValueNotGrounded);
        denied(retry, Deny::UnknownRequest);

        let (first, retry) = confirm_with(GroundedValues {
            coms: BTreeMap::new(),
            ..grounded()
        });
        denied(first, Deny::InvalidArgument);
        denied(retry, Deny::UnknownRequest);

        let (first, retry) = confirm_with(GroundedValues {
            paused: true,
            ..grounded()
        });
        denied(first, Deny::SimPaused);
        approved(retry, TUNE);
    }

    #[test]
    fn rule_6_rate_limit() {
        let mut g = Guard::new(2);
        let id = propose(&mut g, 0.0);
        approved(ask(&mut g, RequestedBy::User, TUNE, 1.0), TUNE);
        denied(ask(&mut g, RequestedBy::User, TUNE, 2.9), Deny::RateLimited);
        denied(
            g.confirm(id, &grounded(), 2.9, &mut |_| true),
            Deny::RateLimited,
        );
        approved(g.confirm(id, &grounded(), 3.0, &mut |_| true), TUNE);
    }

    #[test]
    fn rule_7_validation() {
        let set = |com, hz| SimCommand::SetActive { com, hz };
        for cmd in [
            set(1, 117_975_000),
            set(1, 137_000_000),
            set(1, 118_705_000),
            set(2, 118_720_000),
            set(2, 118_701_000),
            set(3, TWR),
            SimCommand::Swap { com: 3 },
            SimCommand::SelectTransmitter { com: 0 },
            SimCommand::SetSquawk { code: 4281 },
            SimCommand::SetSquawk { code: 10_000 },
        ] {
            denied(user(cmd), Deny::InvalidArgument);
        }
        for cmd in [
            set(1, 118_000_000),
            set(1, 136_975_000),
            set(2, 118_705_000),
            SimCommand::SelectTransmitter { com: 2 },
            SimCommand::SetSquawk { code: 7777 },
            SimCommand::SetSquawk { code: 12 },
            SimCommand::Ident,
        ] {
            approved(user(cmd), cmd);
        }
        let req = CommandRequest {
            by: RequestedBy::User,
            cmd: SimCommand::Ident,
        };
        let paused = GroundedValues {
            paused: true,
            ..grounded()
        };
        let mut g = Guard::new(0);
        denied(g.request(req, &paused, 0.0, &mut |_| true), Deny::SimPaused);
        denied(
            g.request(req, &GroundedValues::default(), 0.0, &mut |_| true),
            Deny::InvalidArgument,
        );
    }

    #[test]
    fn rule_8_audit_fails_closed() {
        let mut g = Guard::new(2);
        let req = |by| CommandRequest { by, cmd: TUNE };
        for by in [RequestedBy::User, RequestedBy::Pm] {
            denied(
                g.request(req(by), &grounded(), 0.0, &mut |_| false),
                Deny::AuditUnavailable,
            );
        }
        let id = propose(&mut g, 0.0);
        denied(
            g.confirm(id, &grounded(), 1.0, &mut |_| false),
            Deny::AuditUnavailable,
        );
        // A command that never ran does not consume the rate limit.
        approved(ask(&mut g, RequestedBy::User, TUNE, 1.0), TUNE);
    }

    #[test]
    fn every_decision_is_audited() {
        let mut log = Vec::new();
        let mut audit = |r: &AuditRecord| {
            log.push((r.id, r.proposal, r.outcome));
            true
        };
        let mut g = Guard::new(2);
        let req = CommandRequest {
            by: RequestedBy::Pm,
            cmd: TUNE,
        };
        let v = grounded();
        g.request(req, &v, 0.0, &mut audit);
        let Decision::Approved(a) = g.confirm(1, &v, 1.0, &mut audit) else {
            panic!("not approved")
        };
        assert_eq!(a.audit_id(), 2);
        g.request(req, &v, 2.0, &mut audit);
        g.reject(3, 2.5, &mut audit);
        g.request(req, &v, 2.6, &mut audit);
        g.set_pm_level(3, 2.7, &mut audit);
        g.request(req, &v, 2.8, &mut audit);
        g.stop(f64::NAN, &mut audit);
        g.request(req, &v, 3.0, &mut audit);
        assert_eq!(
            log,
            [
                (1, None, AuditOutcome::Proposed),
                (2, Some(1), AuditOutcome::Approved),
                (3, None, AuditOutcome::Proposed),
                (4, Some(3), AuditOutcome::Denied(Deny::RejectedByPilot)),
                (5, None, AuditOutcome::Proposed),
                (6, Some(5), AuditOutcome::Denied(Deny::LevelChanged)),
                (7, None, AuditOutcome::Proposed),
                (8, Some(7), AuditOutcome::Denied(Deny::Stopped)),
                (9, None, AuditOutcome::Denied(Deny::Stopped)),
            ]
        );
    }
}
