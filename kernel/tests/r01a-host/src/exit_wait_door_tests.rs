//! SYS_EXIT_WAIT door regressions (Lane 3, Wave 3).
//!
//! Host-side pin of the syscall-50 decision core in `crate::lifetime`: the
//! cap gate, the stale-tolerant target resolution, the park/wake/claim
//! rendezvous the door arm drives, the `u64::MAX`-on-unresolvable wire
//! contract, and the reaper-sweep recycling rule. The kernel arm feeds these
//! same pure functions with live cap-space/scheduler state.

use crate::lifetime::{
    admit_exit_wait_cap, exit_status_class, exit_status_code, exit_status_word,
    resolve_exit_wait_target, ExitDelivery, ExitNoticeError, ExitNoticeTable, ExitWaitDeny,
    ExitWaitResult, TcbIdentity, EXIT_CLASS_EXITED, EXIT_CLASS_FAULTED, EXIT_CLASS_KILLED,
    EXIT_NOTICE_SLOTS,
};

fn deceased() -> TcbIdentity {
    TcbIdentity::new(7, 1)
}

fn waiter() -> TcbIdentity {
    TcbIdentity::new(3, 9)
}

fn word() -> u64 {
    exit_status_word(EXIT_CLASS_EXITED, 5)
}

/// Register-before-exit: park, deliver on death, claim the word in RAX.
#[test]
fn park_then_wake_then_claim_returns_word_in_rax() {
    let mut table = ExitNoticeTable::new();
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    // A claim before the death is refused: nothing was notified yet.
    assert_eq!(
        table.claim_status(deceased(), waiter()),
        Err(ExitNoticeError::NotNotified)
    );
    // The terminal transition wakes exactly this waiter.
    assert_eq!(
        table.record_exit(deceased(), word()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    let result = ExitWaitResult::from(table.claim_status(deceased(), waiter()));
    assert_eq!(result, ExitWaitResult::Word(word()));
    assert_eq!(result.rax(), word());
}

/// Exit-before-register: a staged death delivers to the late waiter, inline.
#[test]
fn immediate_delivery_claims_staged_death() {
    let mut table = ExitNoticeTable::new();
    assert_eq!(
        table.record_exit(deceased(), word()),
        Ok(ExitDelivery::Pending)
    );
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    let result = ExitWaitResult::from(table.claim_status(deceased(), waiter()));
    assert_eq!(result.rax(), word());
}

/// A wake without a death (racing IPC delivery) leaves nothing to claim:
/// the door returns `u64::MAX`.
#[test]
fn spurious_wake_before_death_is_unresolvable_max() {
    let mut table = ExitNoticeTable::new();
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    let result = ExitWaitResult::from(table.claim_status(deceased(), waiter()));
    assert_eq!(result, ExitWaitResult::Unresolvable);
    assert_eq!(result.rax(), u64::MAX);
}

/// Reap-once holds at the door: the second claim is `u64::MAX`, and the
/// word is never re-readable.
#[test]
fn double_claim_is_unresolvable() {
    let mut table = ExitNoticeTable::new();
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(deceased(), word()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    assert_eq!(
        ExitWaitResult::from(table.claim_status(deceased(), waiter())).rax(),
        word()
    );
    assert_eq!(
        table.claim_status(deceased(), waiter()),
        Err(ExitNoticeError::AlreadyClaimed)
    );
    assert_eq!(
        ExitWaitResult::from(table.claim_status(deceased(), waiter())).rax(),
        u64::MAX
    );
}

/// Only the notified waiter consumes: strangers and stale generations get
/// `u64::MAX`, and the true waiter still consumes exactly once afterwards.
#[test]
fn wrong_and_stale_waiters_are_unresolvable() {
    let mut table = ExitNoticeTable::new();
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(deceased(), word()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    assert_eq!(
        ExitWaitResult::from(table.claim_status(deceased(), TcbIdentity::new(3, 10))).rax(),
        u64::MAX
    );
    assert_eq!(
        ExitWaitResult::from(table.claim_status(deceased(), TcbIdentity::new(3, 8))).rax(),
        u64::MAX
    );
    assert_eq!(
        ExitWaitResult::from(table.claim_status(deceased(), waiter())).rax(),
        word()
    );
}

/// Kill and fault classes ride the same rendezvous; a full table refuses
/// fail-closed and the door maps the refusal to `u64::MAX`.
#[test]
fn kill_and_fault_classes_share_the_rendezvous() {
    let mut table = ExitNoticeTable::new();
    let killed = TcbIdentity::new(1, 1);
    let faulted = TcbIdentity::new(2, 4);
    assert_eq!(
        table.register_waiter(killed, waiter()),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(killed, exit_status_word(EXIT_CLASS_KILLED, 0)),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    let result = ExitWaitResult::from(table.claim_status(killed, waiter()));
    assert_eq!(exit_status_class(result.rax()), EXIT_CLASS_KILLED);
    assert_eq!(exit_status_code(result.rax()), 0);

    assert_eq!(
        table.record_exit(faulted, exit_status_word(EXIT_CLASS_FAULTED, 0)),
        Ok(ExitDelivery::Pending)
    );
    assert_eq!(
        table.register_waiter(faulted, TcbIdentity::new(5, 5)),
        Ok(ExitDelivery::Delivered(TcbIdentity::new(5, 5)))
    );
    let result = ExitWaitResult::from(
        table.claim_status(faulted, TcbIdentity::new(5, 5)),
    );
    assert_eq!(exit_status_class(result.rax()), EXIT_CLASS_FAULTED);
}

/// A full table refuses fail-closed; the door maps the refusal to
/// `u64::MAX` and the death itself is never blocked.
#[test]
fn table_full_refuses_with_max() {
    let mut table = ExitNoticeTable::new();
    for i in 0..EXIT_NOTICE_SLOTS {
        let dead = TcbIdentity::new(100 + i, 1);
        assert_eq!(
            table.record_exit(dead, exit_status_word(EXIT_CLASS_EXITED, i as u64)),
            Ok(ExitDelivery::Pending)
        );
    }
    assert_eq!(
        table.register_waiter(TcbIdentity::new(999, 1), waiter()),
        Err(ExitNoticeError::TableFull)
    );
    assert_eq!(
        ExitWaitResult::from(table.register_waiter(TcbIdentity::new(999, 1), waiter()).map(
            |_| 0
        ))
        .rax(),
        u64::MAX
    );
    assert_eq!(
        table.record_exit(TcbIdentity::new(999, 1), word()),
        Err(ExitNoticeError::TableFull)
    );
}

/// Cap gate: the door needs a TCB object with READ. Anything else refuses
/// before the rendezvous table is touched.
#[test]
fn cap_gate_refuses_without_tcb_type_or_read() {
    assert_eq!(
        admit_exit_wait_cap(false, true),
        Err(ExitWaitDeny::NotTcb)
    );
    assert_eq!(
        admit_exit_wait_cap(false, false),
        Err(ExitWaitDeny::NotTcb)
    );
    assert_eq!(
        admit_exit_wait_cap(true, false),
        Err(ExitWaitDeny::NoReadRight)
    );
    assert_eq!(admit_exit_wait_cap(true, true), Ok(()));
}

/// Target resolution is stale-tolerant (a reaped incarnation's staged death
/// stays claimable) but rejects unbound objects as unresolvable.
#[test]
fn resolve_target_keeps_stale_binding_but_rejects_unbound() {
    // Live binding resolves.
    assert_eq!(
        resolve_exit_wait_target(Some(deceased())),
        Ok(deceased())
    );
    // Stale binding (slot recycled, new generation) still resolves to the
    // recorded incarnation: the generation barrier in the table rules out
    // ABA confusion with the new occupant.
    let stale = TcbIdentity::new(deceased().index, deceased().generation + 1);
    assert_eq!(resolve_exit_wait_target(Some(stale)), Ok(stale));
    // Unbound or invalid object: unresolvable, never a partial word.
    assert_eq!(
        resolve_exit_wait_target(None),
        Err(ExitNoticeError::NoRecord)
    );
    assert_eq!(
        ExitWaitResult::from(resolve_exit_wait_target(None).map(|_| 0)).rax(),
        u64::MAX
    );
}

/// Every door refusal maps to `u64::MAX`, and no status word can collide
/// with the sentinel: the class field always rides above the code.
#[test]
fn every_refusal_maps_to_max_and_no_word_collides() {
    for class in [EXIT_CLASS_EXITED, EXIT_CLASS_KILLED, EXIT_CLASS_FAULTED] {
        for code in [0u64, 1, 0xFFFF_FFFF] {
            assert_ne!(exit_status_word(class, code), u64::MAX);
        }
    }
    for err in [
        ExitNoticeError::NoRecord,
        ExitNoticeError::AlreadyRecorded,
        ExitNoticeError::AlreadyRegistered,
        ExitNoticeError::NotNotified,
        ExitNoticeError::AlreadyClaimed,
        ExitNoticeError::WrongWaiter,
        ExitNoticeError::TableFull,
    ] {
        assert_eq!(
            ExitWaitResult::from(Err::<u64, ExitNoticeError>(err)).rax(),
            u64::MAX
        );
    }
}

/// Reaper-sweep recycling: only a `Claimed` tombstone is recycled; a
/// staged, parked or undelivered rendezvous survives the sweep for a late
/// waiter.
#[test]
fn sweep_recycles_only_claimed_tombstones() {
    let mut table = ExitNoticeTable::new();
    // Nothing to recycle.
    assert!(!table.release_if_claimed(deceased()));
    // Staged death survives the sweep.
    assert_eq!(
        table.record_exit(deceased(), word()),
        Ok(ExitDelivery::Pending)
    );
    assert!(!table.release_if_claimed(deceased()));
    // Undelivered rendezvous survives the sweep.
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    assert!(!table.release_if_claimed(deceased()));
    // Consumed tombstone is recycled exactly once.
    assert_eq!(table.claim_status(deceased(), waiter()), Ok(word()));
    assert!(table.release_if_claimed(deceased()));
    assert!(!table.release_if_claimed(deceased()));
    assert_eq!(
        table.claim_status(deceased(), waiter()),
        Err(ExitNoticeError::NoRecord)
    );

    // A parked waiter (death not yet recorded) also survives the sweep.
    let mut parked = ExitNoticeTable::new();
    assert_eq!(
        parked.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    assert!(!parked.release_if_claimed(deceased()));
    assert_eq!(
        parked.record_exit(deceased(), word()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    assert_eq!(parked.claim_status(deceased(), waiter()), Ok(word()));
}
