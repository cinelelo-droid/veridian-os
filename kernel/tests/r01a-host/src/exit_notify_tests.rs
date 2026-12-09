//! Exit-notification channel regressions (Lane 3, Wave 2).
//!
//! Every test is a deterministic walk over the `ExitNoticeTable`
//! linearization points in `crate::lifetime`: the death notice plus
//! reap-once status word a waiter retrieves through the existing
//! TCB-cap/reply-target identity machinery.

use crate::lifetime::{
    exit_status_class, exit_status_code, exit_status_word, ExitDelivery, ExitNoticeError,
    ExitNoticeTable, TcbIdentity, EXIT_CLASS_EXITED, EXIT_CLASS_FAULTED, EXIT_CLASS_KILLED,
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

/// Register-before-exit: park, deliver on death, consume exactly once.
#[test]
fn register_then_exit_notifies_and_claims() {
    let mut table = ExitNoticeTable::new();
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(deceased(), word()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    assert_eq!(table.claim_status(deceased(), waiter()), Ok(word()));
}

/// Exit-before-register: a staged death still delivers to the late waiter.
#[test]
fn exit_before_register_still_delivers() {
    let mut table = ExitNoticeTable::new();
    assert_eq!(
        table.record_exit(deceased(), word()),
        Ok(ExitDelivery::Pending)
    );
    // A claim with no waiter parked is refused: nothing was notified.
    assert_eq!(
        table.claim_status(deceased(), waiter()),
        Err(ExitNoticeError::NotNotified)
    );
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    assert_eq!(table.claim_status(deceased(), waiter()), Ok(word()));
}

/// Reap-once: the second claim is refused and the word is not re-readable.
#[test]
fn double_claim_is_refused() {
    let mut table = ExitNoticeTable::new();
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(deceased(), word()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    assert_eq!(table.claim_status(deceased(), waiter()), Ok(word()));
    assert_eq!(
        table.claim_status(deceased(), waiter()),
        Err(ExitNoticeError::AlreadyClaimed)
    );
    // A late waiter after the claim observes the tombstone, never the death.
    assert_eq!(
        table.register_waiter(deceased(), TcbIdentity::new(4, 1)),
        Err(ExitNoticeError::AlreadyClaimed)
    );
}

/// Claims that race the rendezvous are refused with the precise cause.
#[test]
fn premature_and_unknown_claims_are_refused() {
    let mut table = ExitNoticeTable::new();
    // No record at all.
    assert_eq!(
        table.claim_status(deceased(), waiter()),
        Err(ExitNoticeError::NoRecord)
    );
    // Waiter parked, death not yet recorded.
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.claim_status(deceased(), waiter()),
        Err(ExitNoticeError::NotNotified)
    );
}

/// Only the notified waiter consumes: strangers and stale generations fail.
#[test]
fn wrong_and_stale_waiters_are_refused() {
    let mut table = ExitNoticeTable::new();
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(deceased(), word()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    // Foreign waiter.
    assert_eq!(
        table.claim_status(deceased(), TcbIdentity::new(3, 10)),
        Err(ExitNoticeError::WrongWaiter)
    );
    // Stale generation of the right slot: the ABA barrier holds.
    assert_eq!(
        table.claim_status(deceased(), TcbIdentity::new(3, 8)),
        Err(ExitNoticeError::WrongWaiter)
    );
    // The true waiter still consumes exactly once afterwards.
    assert_eq!(table.claim_status(deceased(), waiter()), Ok(word()));
}

/// First-terminal-wins: duplicate deaths never overwrite; duplicate parks
/// never displace the waiter.
#[test]
fn duplicate_records_and_registrations_are_refused() {
    let mut table = ExitNoticeTable::new();
    assert_eq!(
        table.record_exit(deceased(), word()),
        Ok(ExitDelivery::Pending)
    );
    assert_eq!(
        table.record_exit(deceased(), exit_status_word(EXIT_CLASS_KILLED, 0)),
        Err(ExitNoticeError::AlreadyRecorded)
    );
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    assert_eq!(
        table.register_waiter(deceased(), TcbIdentity::new(4, 1)),
        Err(ExitNoticeError::AlreadyRegistered)
    );
    // The first word survived both duplicates.
    assert_eq!(table.claim_status(deceased(), waiter()), Ok(word()));
}

/// Fail-closed when full; explicit `release` recycles the slot for the next
/// incarnation without ABA confusion.
#[test]
fn table_full_refuses_and_release_recycles() {
    let mut table = ExitNoticeTable::new();
    for i in 0..EXIT_NOTICE_SLOTS {
        let dead = TcbIdentity::new(100 + i, 1);
        assert_eq!(
            table.record_exit(dead, exit_status_word(EXIT_CLASS_EXITED, i as u64)),
            Ok(ExitDelivery::Pending)
        );
    }
    assert_eq!(
        table.record_exit(TcbIdentity::new(999, 1), word()),
        Err(ExitNoticeError::TableFull)
    );
    assert_eq!(
        table.register_waiter(TcbIdentity::new(999, 1), waiter()),
        Err(ExitNoticeError::TableFull)
    );

    // Drain one slot through the full lifecycle, then recycle it.
    let first = TcbIdentity::new(100, 1);
    assert_eq!(
        table.register_waiter(first, waiter()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    assert_eq!(
        table.claim_status(first, waiter()),
        Ok(exit_status_word(EXIT_CLASS_EXITED, 0))
    );
    assert!(table.release(first));
    assert!(!table.release(first));

    // The recycled slot serves a new generation; the old identity is gone.
    let next = TcbIdentity::new(100, 2);
    assert_eq!(
        table.record_exit(next, word()),
        Ok(ExitDelivery::Pending)
    );
    assert_eq!(
        table.claim_status(first, waiter()),
        Err(ExitNoticeError::NoRecord)
    );
    assert_eq!(
        table.register_waiter(next, waiter()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    assert_eq!(table.claim_status(next, waiter()), Ok(word()));
}

/// Status-word encoding round-trips class and code; the code keeps only the
/// low 32 bits while the class rides above them.
#[test]
fn status_word_encoding_round_trips() {
    let w = exit_status_word(EXIT_CLASS_FAULTED, 0x00AB_CDEF);
    assert_eq!(exit_status_class(w), EXIT_CLASS_FAULTED);
    assert_eq!(exit_status_code(w), 0x00AB_CDEF);
    assert_eq!(exit_status_class(exit_status_word(EXIT_CLASS_KILLED, 1)), 2);
    assert_eq!(
        exit_status_code(exit_status_word(EXIT_CLASS_EXITED, 0x1_FFFF_FFFF)),
        0xFFFF_FFFF
    );
}
