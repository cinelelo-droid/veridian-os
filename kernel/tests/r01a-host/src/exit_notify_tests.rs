//! Exit-notification channel regressions (Lane 3, Wave 2).
//!
//! Every test is a deterministic walk over the `ExitNoticeTable`
//! linearization points in `crate::lifetime`: the death notice plus
//! reap-once status word a waiter retrieves through the existing
//! TCB-cap/reply-target identity machinery.

use crate::lifetime::{
    deleted_waiter_sweep_admissible, exit_status_class, exit_status_code, exit_status_word,
    ExitDelivery, ExitNoticeError, ExitNoticeTable, LifecycleModel, TcbIdentity,
    EXIT_CLASS_EXITED, EXIT_CLASS_FAULTED, EXIT_CLASS_KILLED, EXIT_NOTICE_SLOTS,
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

/// Waiter-abandon sweep (Lane 3, Wave 4): killing a parked waiter frees its
/// rendezvous slot for reuse; the other parks still meet their deaths.
#[test]
fn abandoned_park_is_swept_and_slot_reused() {
    let mut table = ExitNoticeTable::new();
    for i in 0..EXIT_NOTICE_SLOTS {
        let dead = TcbIdentity::new(200 + i, 1);
        let parked = TcbIdentity::new(300 + i, 1);
        assert_eq!(
            table.register_waiter(dead, parked),
            Ok(ExitDelivery::Parked)
        );
    }
    // Full of abandoned parks: one more park is refused.
    assert_eq!(
        table.register_waiter(TcbIdentity::new(999, 1), waiter()),
        Err(ExitNoticeError::TableFull)
    );

    // Delete the thread parked on deceased 200: exactly its slot is freed.
    assert_eq!(table.sweep_abandoned_waiter(TcbIdentity::new(300, 1)), 1);

    // The swept park is gone: the old deceased stages a fresh death now.
    assert_eq!(
        table.record_exit(TcbIdentity::new(200, 1), word()),
        Ok(ExitDelivery::Pending)
    );
    // Recycle that staged death, and the freed slot serves a fresh park.
    assert!(table.release(TcbIdentity::new(200, 1)));
    let fresh_dead = TcbIdentity::new(999, 1);
    assert_eq!(
        table.register_waiter(fresh_dead, waiter()),
        Ok(ExitDelivery::Parked)
    );
    // Every surviving park still meets its death.
    assert_eq!(
        table.record_exit(TcbIdentity::new(201, 1), word()),
        Ok(ExitDelivery::Delivered(TcbIdentity::new(301, 1)))
    );
    assert_eq!(
        table.claim_status(TcbIdentity::new(201, 1), TcbIdentity::new(301, 1)),
        Ok(word())
    );
}

/// The sweep never touches a live rendezvous: a death notice owed to a
/// living waiter still delivers and claims after an unrelated sweep.
#[test]
fn sweep_leaves_live_death_notice_claimable() {
    let mut table = ExitNoticeTable::new();
    let live_dead = TcbIdentity::new(10, 1);
    let live_waiter = TcbIdentity::new(11, 1);
    let other_dead = TcbIdentity::new(12, 1);
    let other_waiter = TcbIdentity::new(13, 1);
    assert_eq!(
        table.register_waiter(live_dead, live_waiter),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.register_waiter(other_dead, other_waiter),
        Ok(ExitDelivery::Parked)
    );

    // Sweeping a stranger frees nothing.
    assert_eq!(table.sweep_abandoned_waiter(TcbIdentity::new(99, 1)), 0);
    // Deleting the *other* waiter frees only its own park.
    assert_eq!(table.sweep_abandoned_waiter(other_waiter), 1);

    // The live waiter's death notice is unaffected end to end.
    assert_eq!(
        table.record_exit(live_dead, word()),
        Ok(ExitDelivery::Delivered(live_waiter))
    );
    assert_eq!(table.claim_status(live_dead, live_waiter), Ok(word()));
}

/// The sweep is a no-op without abandoned waiter records: a staged
/// (`Unclaimed`) death has no waiter to name, and a consumed (`Claimed`)
/// tombstone stays for the reaper sweep even when the sweep names its own
/// waiter — so a deleted *deceased* never loses its notice here. (A met
/// (`Notified`) record naming the swept waiter IS freed since Wave 8; that
/// case is pinned by `notified_death_of_deleted_waiter_is_swept` below, so
/// this test sweeps only strangers and the consumed waiter.)
#[test]
fn sweep_touches_nothing_without_abandoned_parks() {
    let mut table = ExitNoticeTable::new();
    // Staged death, no waiter.
    let staged = TcbIdentity::new(20, 1);
    assert_eq!(
        table.record_exit(staged, word()),
        Ok(ExitDelivery::Pending)
    );
    // Met death: park then exit.
    let met = TcbIdentity::new(21, 1);
    let met_waiter = TcbIdentity::new(22, 1);
    assert_eq!(
        table.register_waiter(met, met_waiter),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(met, word()),
        Ok(ExitDelivery::Delivered(met_waiter))
    );
    // Consumed death: park, exit, claim.
    let consumed = TcbIdentity::new(23, 1);
    let consumed_waiter = TcbIdentity::new(24, 1);
    assert_eq!(
        table.register_waiter(consumed, consumed_waiter),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(consumed, word()),
        Ok(ExitDelivery::Delivered(consumed_waiter))
    );
    assert_eq!(table.claim_status(consumed, consumed_waiter), Ok(word()));

    // Naming a stranger frees nothing (no record names it); naming the
    // consumed waiter frees nothing either (Claimed stays for the reaper).
    // NOTE (Wave 8): sweeping `met_waiter` would now free its Notified
    // record, so this test deliberately does not sweep it.
    assert_eq!(table.sweep_abandoned_waiter(TcbIdentity::new(99, 9)), 0);
    assert_eq!(table.sweep_abandoned_waiter(consumed_waiter), 0);

    // All three deaths are still exactly where they were.
    assert_eq!(
        table.register_waiter(staged, waiter()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    assert_eq!(table.claim_status(staged, waiter()), Ok(word()));
    assert_eq!(table.claim_status(met, met_waiter), Ok(word()));
    assert_eq!(
        table.claim_status(consumed, consumed_waiter),
        Err(ExitNoticeError::AlreadyClaimed)
    );
}

/// Re-wait after a racing-IPC abandon (Lane 3, Wave 6): a waiter parked on
/// a live rendezvous, woken away by a message, may re-register on the same
/// deceased — an idempotent re-park that keeps exactly one waiter — and
/// still meets the death and claims exactly once. After the claim, even the
/// same waiter observes the tombstone.
#[test]
fn same_waiter_repark_after_abandon_meets_death_and_claims_once() {
    let mut table = ExitNoticeTable::new();
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    // The racing IPC wake steals the waiter; the claim is refused because
    // the death has not happened yet — the park slot stays behind.
    assert_eq!(
        table.claim_status(deceased(), waiter()),
        Err(ExitNoticeError::NotNotified)
    );
    // Re-wait refreshes the waiter's own park instead of wedging.
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    // A different waiter — including a stale generation of the same slot —
    // still cannot displace the refreshed park.
    assert_eq!(
        table.register_waiter(deceased(), TcbIdentity::new(3, 10)),
        Err(ExitNoticeError::AlreadyRegistered)
    );
    assert_eq!(
        table.register_waiter(deceased(), TcbIdentity::new(3, 8)),
        Err(ExitNoticeError::AlreadyRegistered)
    );
    assert_eq!(
        table.record_exit(deceased(), word()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    assert_eq!(table.claim_status(deceased(), waiter()), Ok(word()));
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Err(ExitNoticeError::AlreadyClaimed)
    );
}

/// Re-wait on a met rendezvous re-owes the notice to the same waiter only:
/// a waiter that missed its death wake (racing IPC) gets the notice again,
/// strangers still cannot steal it, and exactly-once claim still holds.
#[test]
fn notified_rewait_redelivers_to_same_waiter_only() {
    let mut table = ExitNoticeTable::new();
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(deceased(), word()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    // Idempotent re-delivery: the notice is still owed to this waiter.
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    assert_eq!(
        table.register_waiter(deceased(), TcbIdentity::new(4, 1)),
        Err(ExitNoticeError::AlreadyRegistered)
    );
    // Re-delivery changed nothing observable: one claim, then the tombstone.
    assert_eq!(table.claim_status(deceased(), waiter()), Ok(word()));
    assert_eq!(
        table.claim_status(deceased(), waiter()),
        Err(ExitNoticeError::AlreadyClaimed)
    );
}

/// A full table still refuses fail-closed — even for a waiter already
/// parked elsewhere — while refreshing the waiter's own live park allocates
/// nothing and still succeeds.
#[test]
fn full_table_refuses_new_parks_but_repark_needs_no_slot() {
    let mut table = ExitNoticeTable::new();
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    for i in 0..(EXIT_NOTICE_SLOTS - 1) {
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
        table.register_waiter(TcbIdentity::new(999, 1), TcbIdentity::new(4, 1)),
        Err(ExitNoticeError::TableFull)
    );
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.register_waiter(deceased(), TcbIdentity::new(4, 1)),
        Err(ExitNoticeError::AlreadyRegistered)
    );
}

/// Notify-then-kill sweep (Lane 3, Wave 8): a met (`Notified`) death whose
/// waiter is deleted is unreachable garbage — `claim_status` demands
/// full-identity waiter equality, so no live thread can ever claim it and
/// the Claimed-only reaper never recycles it. The sweep frees it and the
/// slot serves a fresh park afterward instead of leaking toward TableFull.
#[test]
fn notified_death_of_deleted_waiter_is_swept_and_slot_reused() {
    let mut table = ExitNoticeTable::new();
    let dead = TcbIdentity::new(30, 1);
    let gone_waiter = TcbIdentity::new(31, 1);
    assert_eq!(
        table.register_waiter(dead, gone_waiter),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(dead, word()),
        Ok(ExitDelivery::Delivered(gone_waiter))
    );

    // Kill-after-notify: the sweep frees exactly the abandoned met death.
    assert_eq!(table.sweep_abandoned_waiter(gone_waiter), 1);
    // The death notice is gone with the record: nothing left to claim.
    assert_eq!(
        table.claim_status(dead, gone_waiter),
        Err(ExitNoticeError::NoRecord)
    );

    // The freed slot serves a fresh park afterward.
    let fresh_dead = TcbIdentity::new(32, 1);
    let fresh_waiter = TcbIdentity::new(33, 1);
    assert_eq!(
        table.register_waiter(fresh_dead, fresh_waiter),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(fresh_dead, word()),
        Ok(ExitDelivery::Delivered(fresh_waiter))
    );
    assert_eq!(table.claim_status(fresh_dead, fresh_waiter), Ok(word()));
}

/// A live waiter's met (`Notified`) death survives a sweep that names a
/// DIFFERENT (deleted) waiter: only records naming the swept waiter are
/// freed. Sweeping a live waiter would lose its death unrecoverably, so the
/// caller contract forbids it — this test pins the scoped blast radius.
#[test]
fn sweep_frees_only_records_naming_the_swept_waiter() {
    let mut table = ExitNoticeTable::new();
    let live_dead = TcbIdentity::new(40, 1);
    let live_waiter = TcbIdentity::new(41, 1);
    let gone_dead = TcbIdentity::new(42, 1);
    let gone_waiter = TcbIdentity::new(43, 1);
    for (dead, waiter) in [(live_dead, live_waiter), (gone_dead, gone_waiter)] {
        assert_eq!(
            table.register_waiter(dead, waiter),
            Ok(ExitDelivery::Parked)
        );
        assert_eq!(
            table.record_exit(dead, word()),
            Ok(ExitDelivery::Delivered(waiter))
        );
    }

    // Deleting the *other* waiter frees only its own met death.
    assert_eq!(table.sweep_abandoned_waiter(gone_waiter), 1);
    assert_eq!(
        table.claim_status(gone_dead, gone_waiter),
        Err(ExitNoticeError::NoRecord)
    );

    // The live waiter's met death is untouched and still claims exactly once.
    assert_eq!(table.claim_status(live_dead, live_waiter), Ok(word()));
    assert_eq!(
        table.claim_status(live_dead, live_waiter),
        Err(ExitNoticeError::AlreadyClaimed)
    );
}

/// Sweep-then-re-wait recovery (Lane 3, combined Wave 4+6+8): freeing an
/// abandoned park does not lose the death — the death stages `Unclaimed`
/// and the same waiter's re-register still delivers and claims once.
#[test]
fn swept_park_recovers_via_rewait_then_claims_once() {
    let mut table = ExitNoticeTable::new();
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    // Waiter deleted: its abandoned park is swept.
    assert_eq!(table.sweep_abandoned_waiter(waiter()), 1);
    // The death is recorded with no waiter parked: it stages `Unclaimed`.
    assert_eq!(
        table.record_exit(deceased(), word()),
        Ok(ExitDelivery::Pending)
    );
    // Re-wait by the same identity meets the staged death...
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    // ...and claims exactly once.
    assert_eq!(table.claim_status(deceased(), waiter()), Ok(word()));
    assert_eq!(
        table.claim_status(deceased(), waiter()),
        Err(ExitNoticeError::AlreadyClaimed)
    );
}

/// Sweeping a met death loses THAT death (Wave 8 caller contract): the
/// same waiter's re-wait only parks on the NEXT death, never redelivers
/// the swept one.
#[test]
fn swept_met_death_rewait_parks_on_next_death_only() {
    let mut table = ExitNoticeTable::new();
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(deceased(), word()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    // Delete-after-notify sweep frees the met record...
    assert_eq!(table.sweep_abandoned_waiter(waiter()), 1);
    // ...so re-waiting the same identity finds no record and parks fresh.
    assert_eq!(
        table.register_waiter(deceased(), waiter()),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.claim_status(deceased(), waiter()),
        Err(ExitNoticeError::NotNotified)
    );
    // The next death of the identity delivers and claims exactly once.
    assert_eq!(
        table.record_exit(deceased(), word()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    assert_eq!(table.claim_status(deceased(), waiter()), Ok(word()));
}

/// Guarded sweep refuses a LIVE waiter in every non-deleted evidence
/// shape (Lane 3, Wave 9): not dying, generation mismatch (recycled
/// slot), and absent slot all free nothing, and a live waiter's parked
/// and met rendezvous both survive to claim exactly once.
#[test]
fn guarded_sweep_never_frees_live_waiter_records() {
    let mut table = ExitNoticeTable::new();
    let live_waiter = TcbIdentity::new(41, 1);
    let met_dead = TcbIdentity::new(40, 1);
    let parked_dead = TcbIdentity::new(42, 1);
    // Met death owed to the live waiter.
    assert_eq!(
        table.register_waiter(met_dead, live_waiter),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(met_dead, word()),
        Ok(ExitDelivery::Delivered(live_waiter))
    );
    // Parked rendezvous of the same live waiter.
    assert_eq!(
        table.register_waiter(parked_dead, live_waiter),
        Ok(ExitDelivery::Parked)
    );

    for (slot_present, generation_matches, dying) in [
        (true, true, false),
        (true, false, true),
        (false, false, false),
        (false, true, true),
    ] {
        assert!(!deleted_waiter_sweep_admissible(
            slot_present,
            generation_matches,
            dying
        ));
        assert_eq!(
            table.sweep_abandoned_waiter_guarded(
                live_waiter,
                slot_present,
                generation_matches,
                dying
            ),
            0
        );
    }

    // Both rendezvous survive: the met death claims, the park still
    // meets its death, and each claim is exactly-once.
    assert_eq!(table.claim_status(met_dead, live_waiter), Ok(word()));
    assert_eq!(
        table.record_exit(parked_dead, word()),
        Ok(ExitDelivery::Delivered(live_waiter))
    );
    assert_eq!(table.claim_status(parked_dead, live_waiter), Ok(word()));
    assert_eq!(
        table.claim_status(met_dead, live_waiter),
        Err(ExitNoticeError::AlreadyClaimed)
    );
}

/// Guarded sweep admits exactly the phase-1 deletion evidence
/// (Lane 3, Wave 9): a `LifecycleModel` waiter is refused before
/// `begin_delete` (the same linearization the production delete path
/// publishes under the TCB lock) and admitted after it.
#[test]
fn guarded_sweep_admits_exactly_the_phase1_deleted_evidence() {
    let mut table = ExitNoticeTable::new();
    let mut model = LifecycleModel::new(60, 1, 0);
    let gone_waiter = model.current_identity();
    let dead = TcbIdentity::new(61, 1);
    assert_eq!(
        table.register_waiter(dead, gone_waiter),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(dead, word()),
        Ok(ExitDelivery::Delivered(gone_waiter))
    );

    // Pre-deletion evidence: live slot, generation matches, not dying.
    assert!(!deleted_waiter_sweep_admissible(
        model.live,
        gone_waiter.matches(model.identity.index, model.reused_generation),
        model.dying,
    ));
    assert_eq!(
        table.sweep_abandoned_waiter_guarded(
            gone_waiter,
            model.live,
            gone_waiter.matches(model.identity.index, model.reused_generation),
            model.dying,
        ),
        0
    );

    // Phase-1 publication: dying is set, the identity is no longer
    // current, and the guarded sweep now frees the met death.
    model.begin_delete().expect("phase-1 delete publishes");
    assert!(model.dying);
    assert!(deleted_waiter_sweep_admissible(
        model.live,
        gone_waiter.matches(model.identity.index, model.reused_generation),
        model.dying,
    ));
    assert_eq!(
        table.sweep_abandoned_waiter_guarded(
            gone_waiter,
            model.live,
            gone_waiter.matches(model.identity.index, model.reused_generation),
            model.dying,
        ),
        1
    );
    assert_eq!(
        table.claim_status(dead, gone_waiter),
        Err(ExitNoticeError::NoRecord)
    );
}

/// Deleted-waiter sweep frees BOTH abandoned shapes (Lane 3, Wave 9):
/// one `AwaitingExit` park and one `Notified` met death naming the
/// deleted waiter are freed (2 slots), while a live waiter's park and
/// met death on other records survive untouched.
#[test]
fn guarded_sweep_frees_awaiting_and_notified_of_deleted_waiter_only() {
    let mut table = ExitNoticeTable::new();
    let gone_waiter = TcbIdentity::new(43, 1);
    let live_waiter = TcbIdentity::new(41, 1);
    let gone_parked_dead = TcbIdentity::new(44, 1);
    let gone_met_dead = TcbIdentity::new(42, 1);
    let live_met_dead = TcbIdentity::new(40, 1);
    let live_parked_dead = TcbIdentity::new(45, 1);

    assert_eq!(
        table.register_waiter(gone_parked_dead, gone_waiter),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.register_waiter(gone_met_dead, gone_waiter),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(gone_met_dead, word()),
        Ok(ExitDelivery::Delivered(gone_waiter))
    );
    assert_eq!(
        table.register_waiter(live_met_dead, live_waiter),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(live_met_dead, word()),
        Ok(ExitDelivery::Delivered(live_waiter))
    );
    assert_eq!(
        table.register_waiter(live_parked_dead, live_waiter),
        Ok(ExitDelivery::Parked)
    );

    // Phase-1 evidence for the deleted waiter frees exactly its two
    // abandoned records.
    assert_eq!(
        table.sweep_abandoned_waiter_guarded(gone_waiter, true, true, true),
        2
    );
    // The met death is gone with its record...
    assert_eq!(
        table.claim_status(gone_met_dead, gone_waiter),
        Err(ExitNoticeError::NoRecord)
    );
    // ...and the abandoned park stages a fresh `Unclaimed` death.
    assert_eq!(
        table.record_exit(gone_parked_dead, word()),
        Ok(ExitDelivery::Pending)
    );

    // The live waiter's rendezvous are untouched end to end.
    assert_eq!(table.claim_status(live_met_dead, live_waiter), Ok(word()));
    assert_eq!(
        table.record_exit(live_parked_dead, word()),
        Ok(ExitDelivery::Delivered(live_waiter))
    );
    assert_eq!(table.claim_status(live_parked_dead, live_waiter), Ok(word()));
}

/// The guarded sweep is idempotent across delete retries (Lane 3,
/// Wave 9) and preserves the records it must never touch: a staged
/// `Unclaimed` death stays claimable by a future waiter and a
/// `Claimed` tombstone stays for the reaper sweep.
#[test]
fn guarded_sweep_is_idempotent_and_preserves_staged_and_claimed() {
    let mut table = ExitNoticeTable::new();
    let gone_waiter = TcbIdentity::new(71, 1);
    let met_dead = TcbIdentity::new(70, 1);
    let staged_dead = TcbIdentity::new(72, 1);
    let claimed_dead = TcbIdentity::new(73, 1);
    let claimed_waiter = TcbIdentity::new(74, 1);
    assert_eq!(
        table.register_waiter(met_dead, gone_waiter),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(met_dead, word()),
        Ok(ExitDelivery::Delivered(gone_waiter))
    );
    assert_eq!(
        table.record_exit(staged_dead, word()),
        Ok(ExitDelivery::Pending)
    );
    assert_eq!(
        table.register_waiter(claimed_dead, claimed_waiter),
        Ok(ExitDelivery::Parked)
    );
    assert_eq!(
        table.record_exit(claimed_dead, word()),
        Ok(ExitDelivery::Delivered(claimed_waiter))
    );
    assert_eq!(table.claim_status(claimed_dead, claimed_waiter), Ok(word()));

    assert_eq!(
        table.sweep_abandoned_waiter_guarded(gone_waiter, true, true, true),
        1
    );
    // Delete-retry replay: nothing left naming the deleted waiter.
    assert_eq!(
        table.sweep_abandoned_waiter_guarded(gone_waiter, true, true, true),
        0
    );

    // Staged death still delivers to a future waiter; tombstone stays.
    assert_eq!(
        table.register_waiter(staged_dead, waiter()),
        Ok(ExitDelivery::Delivered(waiter()))
    );
    assert_eq!(table.claim_status(staged_dead, waiter()), Ok(word()));
    assert_eq!(
        table.claim_status(claimed_dead, claimed_waiter),
        Err(ExitNoticeError::AlreadyClaimed)
    );
}

/// Production ordering pin (Lane 3, Wave 9): the delete path sweeps
/// the deleted waiter BEFORE its kill stamp records the death. A
/// self-waited thread therefore loses only its park; the kill stamp
/// stages `Unclaimed` and a future waiter still claims the death.
#[test]
fn guarded_sweep_before_kill_stamp_stages_self_waited_death() {
    let mut table = ExitNoticeTable::new();
    let self_waiter = TcbIdentity::new(50, 1);
    assert_eq!(
        table.register_waiter(self_waiter, self_waiter),
        Ok(ExitDelivery::Parked)
    );

    // Delete-path order: guarded sweep of the deleted identity first...
    assert_eq!(
        table.sweep_abandoned_waiter_guarded(self_waiter, true, true, true),
        1
    );
    // ...then the kill stamp stages the death with no waiter.
    let killed = exit_status_word(EXIT_CLASS_KILLED, 0);
    assert_eq!(
        table.record_exit(self_waiter, killed),
        Ok(ExitDelivery::Pending)
    );

    let future_waiter = TcbIdentity::new(51, 1);
    assert_eq!(
        table.register_waiter(self_waiter, future_waiter),
        Ok(ExitDelivery::Delivered(future_waiter))
    );
    assert_eq!(table.claim_status(self_waiter, future_waiter), Ok(killed));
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
