//! F-GC-2 remote leg: host regressions for the D1-prime disarm protocol.
//!
//! Every test is a deterministic walk over `RemoteDisarm` in
//! `kernel/src/sched/remote_disarm.rs`: request -> kick outstanding ->
//! ACK / timeout / expiry / supersede -> quarantine -> release. ACKs and
//! timeouts echo the kick generation; stale generations are refused. No
//! IPI/APIC/scheduler code is involved; the SMP follow-up wave validates
//! the real kick wiring on a `-smp 4` KVM boot (see the module header).

use crate::remote_disarm::{
    DisarmError, Generation, KickAction, NO_GENERATION, RemoteDisarm, RemoteDisarmState,
};

const TARGET: u32 = 1;

fn idle() -> RemoteDisarm {
    RemoteDisarm::new(TARGET)
}

fn kick_gen(action: KickAction) -> Generation {
    match action {
        KickAction::SendKick(_, g) => g,
    }
}

fn outstanding() -> RemoteDisarm {
    let mut d = idle();
    let action = d.request().expect("request from idle");
    assert_eq!(kick_gen(action), d.generation());
    assert_ne!(d.generation(), NO_GENERATION);
    d
}

/// Request opens the kick: Idle -> KickOutstanding with one kick to target.
#[test]
fn request_from_idle_sends_one_kick_to_the_target() {
    let mut d = idle();
    assert_eq!(d.state(), RemoteDisarmState::Idle);
    assert_eq!(d.target_cpu(), TARGET);
    assert_eq!(d.generation(), NO_GENERATION);
    assert_eq!(d.deadline(), None);
    match d.request() {
        Ok(KickAction::SendKick(target, generation)) => {
            assert_eq!(target, TARGET);
            assert_eq!(generation, d.generation());
            assert_ne!(generation, NO_GENERATION);
        }
        other => panic!("expected SendKick, got {other:?}"),
    }
    assert_eq!(d.state(), RemoteDisarmState::KickOutstanding);
    assert!(!d.remote_authority_void());
}

/// Duplicate requests do not re-kick: no IPI storms from revoke-heavy callers.
#[test]
fn duplicate_request_while_outstanding_sends_no_second_kick() {
    let mut d = outstanding();
    let generation = d.generation();
    assert_eq!(d.request(), Err(DisarmError::AlreadyPending));
    assert_eq!(d.request(), Err(DisarmError::AlreadyPending));
    assert_eq!(d.generation(), generation);
    assert_eq!(d.state(), RemoteDisarmState::KickOutstanding);
}

/// Happy path: ACK after the kick completes the disarm.
#[test]
fn ack_after_kick_acknowledges() {
    let mut d = outstanding();
    let generation = d.generation();
    assert_eq!(d.on_ack(generation), Ok(()));
    assert_eq!(d.state(), RemoteDisarmState::Acknowledged);
    assert!(!d.remote_authority_void());
    assert_eq!(d.deadline(), None);
}

/// Completions with nothing outstanding are refused, never applied.
#[test]
fn ack_and_timeout_with_no_request_are_refused() {
    let mut d = idle();
    assert_eq!(d.on_ack(1), Err(DisarmError::NoRequest));
    assert_eq!(d.on_timeout(1), Err(DisarmError::NoRequest));
    assert_eq!(d.state(), RemoteDisarmState::Idle);
}

/// A completed disarm cannot complete twice.
#[test]
fn ack_after_acknowledged_is_refused() {
    let mut d = outstanding();
    let generation = d.generation();
    assert_eq!(d.on_ack(generation), Ok(()));
    assert_eq!(d.on_ack(generation), Err(DisarmError::NoRequest));
    assert_eq!(d.on_timeout(generation), Err(DisarmError::NoRequest));
    assert_eq!(d.state(), RemoteDisarmState::Acknowledged);
}

/// Wedge-target path: the deadline fires, the revoker does not hang, and
/// the victim's authority is treated as void.
#[test]
fn timeout_after_kick_quarantines_and_voids_authority() {
    let mut d = outstanding();
    let generation = d.generation();
    assert_eq!(d.on_timeout(generation), Ok(()));
    assert_eq!(d.state(), RemoteDisarmState::Quarantined);
    assert!(d.remote_authority_void());
}

/// Quarantine is sticky: a second timeout changes nothing further.
#[test]
fn second_timeout_while_quarantined_changes_nothing() {
    let mut d = outstanding();
    let generation = d.generation();
    assert_eq!(d.on_timeout(generation), Ok(()));
    assert_eq!(d.on_timeout(generation), Err(DisarmError::NothingToRelease));
    assert_eq!(d.state(), RemoteDisarmState::Quarantined);
    assert!(d.remote_authority_void());
}

/// Fail-closed: a late ACK from a CPU already judged wedged does not lift
/// quarantine; only an explicit release re-admits the target.
#[test]
fn late_ack_while_quarantined_does_not_lift_quarantine() {
    let mut d = outstanding();
    let generation = d.generation();
    assert_eq!(d.on_timeout(generation), Ok(()));
    assert_eq!(
        d.on_ack(generation),
        Err(DisarmError::LateAckWhileQuarantined)
    );
    assert_eq!(d.state(), RemoteDisarmState::Quarantined);
    assert!(d.remote_authority_void());
}

/// Release after ACK returns the tracker to Idle for the next revocation.
#[test]
fn release_after_ack_returns_to_idle() {
    let mut d = outstanding();
    let generation = d.generation();
    assert_eq!(d.on_ack(generation), Ok(()));
    assert_eq!(d.release(), Ok(()));
    assert_eq!(d.state(), RemoteDisarmState::Idle);
    assert!(!d.remote_authority_void());
}

/// Release after quarantine re-admits the target once it is
/// offlined, rebooted, or re-verified out of band.
#[test]
fn release_after_quarantine_returns_to_idle() {
    let mut d = outstanding();
    let generation = d.generation();
    assert_eq!(d.on_timeout(generation), Ok(()));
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
    let generation = acked.generation();
    assert_eq!(acked.on_ack(generation), Ok(()));
    assert_eq!(acked.release(), Ok(()));
    assert_eq!(acked.release(), Err(DisarmError::NothingToRelease));
}

/// A terminal tracker is not reusable until released.
#[test]
fn terminal_states_require_release_before_reuse() {
    let mut d = outstanding();
    let generation = d.generation();
    assert_eq!(d.on_ack(generation), Ok(()));
    assert_eq!(d.request(), Err(DisarmError::NotReleased));

    let mut w = outstanding();
    let wgen = w.generation();
    assert_eq!(w.on_timeout(wgen), Ok(()));
    assert_eq!(w.request(), Err(DisarmError::NotReleased));
}

/// Full cycles: the same tracker serves consecutive revocations, and
/// authority is void only while quarantined.
#[test]
fn tracker_serves_consecutive_revocations_with_void_only_in_quarantine() {
    let mut d = idle();
    for _ in 0..2 {
        assert!(!d.remote_authority_void());
        let action = d.request().expect("request");
        assert_eq!(kick_gen(action), d.generation());
        assert!(!d.remote_authority_void());
        let generation = d.generation();
        assert_eq!(d.on_ack(generation), Ok(()));
        assert!(!d.remote_authority_void());
        assert_eq!(d.release(), Ok(()));
    }
    // Wedge cycle: void exactly across quarantine.
    assert!(!d.remote_authority_void());
    let action = d.request().expect("request");
    assert_eq!(kick_gen(action), d.generation());
    assert!(!d.remote_authority_void());
    let generation = d.generation();
    assert_eq!(d.on_timeout(generation), Ok(()));
    assert!(d.remote_authority_void());
    assert_eq!(d.release(), Ok(()));
    assert!(!d.remote_authority_void());
}

/// Supersede race: a second revoke replaces the outstanding kick. The
/// superseded generation's ACK is stale and changes nothing; only the
/// fresh generation acknowledges.
#[test]
fn superseded_kick_stale_ack_refused_new_ack_accepted() {
    let mut d = outstanding();
    let stale = d.generation();
    let action = d.supersede().expect("supersede outstanding");
    let fresh = kick_gen(action);
    assert_eq!(fresh, d.generation());
    assert_ne!(fresh, stale);
    assert_eq!(d.state(), RemoteDisarmState::KickOutstanding);
    assert_eq!(d.on_ack(stale), Err(DisarmError::StaleGeneration));
    assert_eq!(d.state(), RemoteDisarmState::KickOutstanding);
    assert!(!d.remote_authority_void());
    assert_eq!(d.on_ack(fresh), Ok(()));
    assert_eq!(d.state(), RemoteDisarmState::Acknowledged);
}

/// Supersede race, timeout side: the superseded kick's timeout cannot
/// quarantine its successor; the fresh generation's timeout can.
#[test]
fn superseded_kick_stale_timeout_refused() {
    let mut d = outstanding();
    let stale = d.generation();
    d.supersede().expect("supersede outstanding");
    let fresh = d.generation();
    assert_eq!(d.on_timeout(stale), Err(DisarmError::StaleGeneration));
    assert_eq!(d.state(), RemoteDisarmState::KickOutstanding);
    assert!(!d.remote_authority_void());
    assert_eq!(d.on_timeout(fresh), Ok(()));
    assert_eq!(d.state(), RemoteDisarmState::Quarantined);
    assert!(d.remote_authority_void());
}

/// An ACK echoing a generation never issued for the current cycle is
/// stale, even while a kick is outstanding.
#[test]
fn ack_with_never_issued_generation_refused() {
    let mut d = outstanding();
    let generation = d.generation();
    assert_eq!(d.on_ack(generation + 1), Err(DisarmError::StaleGeneration));
    assert_eq!(d.on_ack(NO_GENERATION), Err(DisarmError::StaleGeneration));
    assert_eq!(d.state(), RemoteDisarmState::KickOutstanding);
    assert_eq!(d.on_ack(generation), Ok(()));
}

/// Supersede exists only for an outstanding kick; every other state
/// refuses it without changing anything.
#[test]
fn supersede_refused_outside_outstanding() {
    let mut d = idle();
    assert_eq!(d.supersede(), Err(DisarmError::NoRequest));
    assert_eq!(d.state(), RemoteDisarmState::Idle);

    let mut acked = outstanding();
    let generation = acked.generation();
    assert_eq!(acked.on_ack(generation), Ok(()));
    assert_eq!(acked.supersede(), Err(DisarmError::NotReleased));
    assert_eq!(acked.state(), RemoteDisarmState::Acknowledged);

    let mut wedged = outstanding();
    let wgen = wedged.generation();
    assert_eq!(wedged.on_timeout(wgen), Ok(()));
    assert_eq!(wedged.supersede(), Err(DisarmError::NotReleased));
    assert_eq!(wedged.state(), RemoteDisarmState::Quarantined);
}

/// Plain `request()` after a supersede is still the no-storm duplicate:
/// only the explicit `supersede()` re-kicks.
#[test]
fn duplicate_request_still_refused_after_supersede() {
    let mut d = outstanding();
    d.supersede().expect("supersede outstanding");
    let generation = d.generation();
    assert_eq!(d.request(), Err(DisarmError::AlreadyPending));
    assert_eq!(d.generation(), generation);
    assert_eq!(d.state(), RemoteDisarmState::KickOutstanding);
}

/// Expiry boundary: valid before the deadline tick, expired at it.
/// `expire` before the deadline changes nothing.
#[test]
fn expiry_fires_at_deadline_not_before() {
    let mut d = idle();
    d.request_with_deadline(100).expect("request with deadline");
    assert_eq!(d.deadline(), Some(100));
    assert!(!d.is_expired(99));
    assert!(!d.expire(99));
    assert_eq!(d.state(), RemoteDisarmState::KickOutstanding);
    assert!(d.is_expired(100));
    assert!(d.expire(100));
    assert_eq!(d.state(), RemoteDisarmState::Quarantined);
    assert!(d.remote_authority_void());
    assert_eq!(d.deadline(), None);
    // Idempotent: a second poll does not re-fire.
    assert!(!d.expire(200));
    assert_eq!(d.state(), RemoteDisarmState::Quarantined);
}

/// ACK-vs-expiry race, ACK first: the ACK wins and a later expiry poll
/// is a no-op (first-landing-wins).
#[test]
fn ack_before_expiry_wins_expire_after_ack_is_noop() {
    let mut d = idle();
    d.request_with_deadline(100).expect("request with deadline");
    let generation = d.generation();
    assert_eq!(d.on_ack(generation), Ok(()));
    assert!(!d.is_expired(u64::MAX));
    assert!(!d.expire(u64::MAX));
    assert_eq!(d.state(), RemoteDisarmState::Acknowledged);
    assert!(!d.remote_authority_void());
}

/// ACK-vs-expiry race, expiry first: quarantine sticks and the losing
/// ACK (same generation) is the late-ACK refusal, never an auto-release.
#[test]
fn expiry_before_ack_quarantines_and_late_ack_refused() {
    let mut d = idle();
    d.request_with_deadline(100).expect("request with deadline");
    let generation = d.generation();
    assert!(d.expire(100));
    assert_eq!(
        d.on_ack(generation),
        Err(DisarmError::LateAckWhileQuarantined)
    );
    assert_eq!(d.state(), RemoteDisarmState::Quarantined);
    assert!(d.remote_authority_void());
}

/// Cross-cycle staleness: after release and a fresh request, the previous
/// cycle's ACK cannot complete the new kick.
#[test]
fn stale_ack_after_release_and_rerequest_refused() {
    let mut d = outstanding();
    let stale = d.generation();
    assert_eq!(d.on_ack(stale), Ok(()));
    assert_eq!(d.release(), Ok(()));
    let action = d.request().expect("second cycle request");
    let fresh = kick_gen(action);
    assert_ne!(fresh, stale);
    assert_eq!(d.on_ack(stale), Err(DisarmError::StaleGeneration));
    assert_eq!(d.on_timeout(stale), Err(DisarmError::StaleGeneration));
    assert_eq!(d.state(), RemoteDisarmState::KickOutstanding);
    assert_eq!(d.on_ack(fresh), Ok(()));
}

/// Supersede with a deadline replaces both the generation and the expiry
/// tick: the old deadline no longer fires.
#[test]
fn supersede_with_deadline_replaces_deadline_and_gen() {
    let mut d = idle();
    d.request_with_deadline(100).expect("request with deadline");
    let stale = d.generation();
    let action = d.supersede_with_deadline(200).expect("supersede");
    let fresh = kick_gen(action);
    assert_ne!(fresh, stale);
    assert_eq!(d.deadline(), Some(200));
    assert_eq!(d.on_ack(stale), Err(DisarmError::StaleGeneration));
    assert!(!d.expire(150));
    assert_eq!(d.state(), RemoteDisarmState::KickOutstanding);
    assert!(d.expire(200));
    assert_eq!(d.state(), RemoteDisarmState::Quarantined);
}

/// `request()` without a deadline never expires by poll; only an explicit
/// generation-matched timeout quarantines it.
#[test]
fn plain_request_has_no_practical_expiry() {
    let mut d = outstanding();
    assert_eq!(d.deadline(), Some(u64::MAX));
    assert!(!d.is_expired(0));
    assert!(!d.expire(1_000_000));
    assert_eq!(d.state(), RemoteDisarmState::KickOutstanding);
    let generation = d.generation();
    assert_eq!(d.on_timeout(generation), Ok(()));
    assert_eq!(d.state(), RemoteDisarmState::Quarantined);
}

/// Generations advance monotonically across cycles and supersedes, so a
/// tag from any earlier cycle is always stale.
#[test]
fn generation_advances_across_cycles() {
    let mut d = idle();
    let mut prev = d.generation();
    for _ in 0..3 {
        d.request().expect("request");
        let generation = d.generation();
        assert!(
            generation > prev,
            "generation must advance: {generation} > {prev}"
        );
        prev = generation;
        assert_eq!(d.on_ack(generation), Ok(()));
        assert_eq!(d.release(), Ok(()));
    }
    d.request().expect("request");
    let first = d.generation();
    d.supersede().expect("supersede");
    assert!(d.generation() > first);
}
