//! F-GC-2 remote leg: host regressions for the D1-prime disarm protocol.
//!
//! Every test is a deterministic walk over `RemoteDisarm` in
//! `kernel/src/sched/remote_disarm.rs`: request -> kick outstanding ->
//! ACK / timeout -> quarantine -> release. No IPI/APIC/scheduler code is
//! involved; the SMP follow-up wave validates the real kick wiring on a
//! `-smp 4` KVM boot (see the module header).

use crate::remote_disarm::{DisarmError, KickAction, RemoteDisarm, RemoteDisarmState};

const TARGET: u32 = 1;

fn idle() -> RemoteDisarm {
    RemoteDisarm::new(TARGET)
}

fn outstanding() -> RemoteDisarm {
    let mut d = idle();
    assert_eq!(d.request(), Ok(KickAction::SendKick(TARGET)));
    d
}

/// Request opens the kick: Idle -> KickOutstanding with one kick to target.
#[test]
fn request_from_idle_sends_one_kick_to_the_target() {
    let mut d = idle();
    assert_eq!(d.state(), RemoteDisarmState::Idle);
    assert_eq!(d.target_cpu(), TARGET);
    assert_eq!(d.request(), Ok(KickAction::SendKick(TARGET)));
    assert_eq!(d.state(), RemoteDisarmState::KickOutstanding);
    assert!(!d.remote_authority_void());
}

/// Duplicate requests do not re-kick: no IPI storms from revoke-heavy callers.
#[test]
fn duplicate_request_while_outstanding_sends_no_second_kick() {
    let mut d = outstanding();
    assert_eq!(d.request(), Err(DisarmError::AlreadyPending));
    assert_eq!(d.request(), Err(DisarmError::AlreadyPending));
    assert_eq!(d.state(), RemoteDisarmState::KickOutstanding);
}

/// Happy path: ACK after the kick completes the disarm.
#[test]
fn ack_after_kick_acknowledges() {
    let mut d = outstanding();
    assert_eq!(d.on_ack(), Ok(()));
    assert_eq!(d.state(), RemoteDisarmState::Acknowledged);
    assert!(!d.remote_authority_void());
}

/// Completions with nothing outstanding are refused, never applied.
#[test]
fn ack_and_timeout_with_no_request_are_refused() {
    let mut d = idle();
    assert_eq!(d.on_ack(), Err(DisarmError::NoRequest));
    assert_eq!(d.on_timeout(), Err(DisarmError::NoRequest));
    assert_eq!(d.state(), RemoteDisarmState::Idle);
}

/// A completed disarm cannot complete twice.
#[test]
fn ack_after_acknowledged_is_refused() {
    let mut d = outstanding();
    assert_eq!(d.on_ack(), Ok(()));
    assert_eq!(d.on_ack(), Err(DisarmError::NoRequest));
    assert_eq!(d.on_timeout(), Err(DisarmError::NoRequest));
    assert_eq!(d.state(), RemoteDisarmState::Acknowledged);
}

/// Wedge-target path: the deadline fires, the revoker does not hang, and
/// the victim's authority is treated as void.
#[test]
fn timeout_after_kick_quarantines_and_voids_authority() {
    let mut d = outstanding();
    assert_eq!(d.on_timeout(), Ok(()));
    assert_eq!(d.state(), RemoteDisarmState::Quarantined);
    assert!(d.remote_authority_void());
}

/// Quarantine is sticky: a second timeout changes nothing further.
#[test]
fn second_timeout_while_quarantined_changes_nothing() {
    let mut d = outstanding();
    assert_eq!(d.on_timeout(), Ok(()));
    assert_eq!(d.on_timeout(), Err(DisarmError::NothingToRelease));
    assert_eq!(d.state(), RemoteDisarmState::Quarantined);
    assert!(d.remote_authority_void());
}

/// Fail-closed: a late ACK from a CPU already judged wedged does not lift
/// quarantine; only an explicit release re-admits the target.
#[test]
fn late_ack_while_quarantined_does_not_lift_quarantine() {
    let mut d = outstanding();
    assert_eq!(d.on_timeout(), Ok(()));
    assert_eq!(d.on_ack(), Err(DisarmError::LateAckWhileQuarantined));
    assert_eq!(d.state(), RemoteDisarmState::Quarantined);
    assert!(d.remote_authority_void());
}

/// Release after ACK returns the tracker to Idle for the next revocation.
#[test]
fn release_after_ack_returns_to_idle() {
    let mut d = outstanding();
    assert_eq!(d.on_ack(), Ok(()));
    assert_eq!(d.release(), Ok(()));
    assert_eq!(d.state(), RemoteDisarmState::Idle);
    assert!(!d.remote_authority_void());
}

/// Release after quarantine re-admits the target once it is
/// offlined, rebooted, or re-verified out of band.
#[test]
fn release_after_quarantine_returns_to_idle() {
    let mut d = outstanding();
    assert_eq!(d.on_timeout(), Ok(()));
    assert_eq!(d.release(), Ok(()));
    assert_eq!(d.state(), RemoteDisarmState::Idle);
    assert!(!d.remote_authority_void());
}

/// Release is refused while idle or in flight: an outstanding kick can
/// never be dropped silently, and terminal states need no release twice.
#[test]
fn release_while_idle_or_in_flight_is_refused() {
    let mut idle_d = idle();
    assert_eq!(idle_d.release(), Err(DisarmError::NothingToRelease));

    let mut flying = outstanding();
    assert_eq!(flying.release(), Err(DisarmError::NothingToRelease));
    assert_eq!(flying.state(), RemoteDisarmState::KickOutstanding);

    let mut acked = outstanding();
    assert_eq!(acked.on_ack(), Ok(()));
    assert_eq!(acked.release(), Ok(()));
    assert_eq!(acked.release(), Err(DisarmError::NothingToRelease));
}

/// A terminal tracker is not reusable until released.
#[test]
fn terminal_states_require_release_before_reuse() {
    let mut d = outstanding();
    assert_eq!(d.on_ack(), Ok(()));
    assert_eq!(d.request(), Err(DisarmError::NotReleased));

    let mut w = outstanding();
    assert_eq!(w.on_timeout(), Ok(()));
    assert_eq!(w.request(), Err(DisarmError::NotReleased));
}

/// Full cycles: the same tracker serves consecutive revocations, and
/// authority is void only while quarantined.
#[test]
fn tracker_serves_consecutive_revocations_with_void_only_in_quarantine() {
    let mut d = idle();
    for _ in 0..2 {
        assert!(!d.remote_authority_void());
        assert_eq!(d.request(), Ok(KickAction::SendKick(TARGET)));
        assert!(!d.remote_authority_void());
        assert_eq!(d.on_ack(), Ok(()));
        assert!(!d.remote_authority_void());
        assert_eq!(d.release(), Ok(()));
    }
    // Wedge cycle: void exactly across quarantine.
    assert!(!d.remote_authority_void());
    assert_eq!(d.request(), Ok(KickAction::SendKick(TARGET)));
    assert!(!d.remote_authority_void());
    assert_eq!(d.on_timeout(), Ok(()));
    assert!(d.remote_authority_void());
    assert_eq!(d.release(), Ok(()));
    assert!(!d.remote_authority_void());
}
