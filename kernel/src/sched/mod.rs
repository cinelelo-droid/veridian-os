//! # Scheduler Module
//!
//! Thread management and scheduling.
//!
//! ## Components
//!
//! - [`tcb`] — Thread Control Block
//! - [`sc`] — Scheduling Context (budget/period)
//! - [`scheduler`] — Priority-based preemptive scheduler

#[cfg(feature = "pi-inheritance")]
pub mod pi;
#[cfg(all(feature = "pi-inheritance", feature = "bringup-self-tests"))]
mod pi_selftest;
pub mod placement;
pub mod sc;
pub mod scheduler;
pub mod tcb;
pub mod timer_rearm;

use crate::mm::address::PhysAddr;
use tcb::{Tcb, ThreadState};

/// Initialize the scheduler subsystem.
pub fn init() {
    crate::serial_println!("[SCHED] Initializing scheduler...");

    scheduler::init();

    crate::serial_println!("[SCHED] Scheduler initialized with boot/idle thread");
}

/// Run self-tests for the scheduler subsystem.
pub fn self_test() {
    crate::serial_println!("[SCHED] Running self-tests...");

    test_tcb_creation();
    test_sched_context();
    test_slot_reservation_sequential();
    test_delete_switchout_refusal();
    test_ipc_timeout_stale_event();
    test_ipc_commit_window_recheck();
    test_ipc_deposit_commit_atomicity();
    #[cfg(feature = "r01s-alloc-storm")]
    test_slot_reservation_storm();
    #[cfg(feature = "pi-inheritance")]
    pi_selftest::run();

    crate::serial_println!("[SCHED] All self-tests passed ✓");
}

/// Test basic TCB creation.
fn test_tcb_creation() {
    let tcb = Tcb::new("test_thread");
    assert_eq!(tcb.name(), "test_thread");
    assert_eq!(tcb.state, ThreadState::Inactive);
    assert_eq!(tcb.priority, 128);

    let mut tcb2 = Tcb::new("kernel_worker");
    let cr3: u64;
    // SAFETY: `mov {}, cr3` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
    }
    let vspace = PhysAddr::new(cr3 & 0x000F_FFFF_FFFF_F000);
    tcb2.configure_kernel(0xFFFF_FFFF_8000_0000, 0xFFFF_FFFF_8010_0000, vspace);
    assert_eq!(tcb2.state, ThreadState::Ready);
    assert_eq!(tcb2.context.cs, 0x08);

    crate::serial_println!("[SCHED]   ✓ TCB creation + kernel configure OK");
}

/// Test scheduling context budget/period.
fn test_sched_context() {
    use sc::SchedContext;

    let mut sc = SchedContext::new(5, 10);
    assert!(sc.has_budget());

    // Consume 5 ticks
    for i in 0..4 {
        assert!(!sc.tick(), "shouldn't exhaust at tick {}", i);
    }
    assert!(sc.tick(), "should exhaust at tick 4");
    assert!(!sc.has_budget());

    // Replenish
    sc.replenish(100);
    assert!(sc.has_budget());
    assert_eq!(sc.remaining, 5);

    crate::serial_println!("[SCHED]   ✓ SchedContext budget/period OK");
}

/// T1: single-CPU sequential proof that alloc_slot returns distinct slots
/// and never returns the same slot twice. Multi-AP storm is deferred to the
/// architect's QEMU bringup phase.
fn test_slot_reservation_sequential() {
    const CLAIMS: usize = 8;
    let mut slots = [0usize; CLAIMS];

    for i in 0..CLAIMS {
        let slot =
            scheduler::alloc_slot().expect("alloc_slot should succeed in bringup self-test");
        assert!(slot >= 4, "reserved idle range 0-3 must not be returned");
        assert!(slot < scheduler::MAX_THREADS, "slot index must be in bounds");
        for j in 0..i {
            assert_ne!(
                slots[j], slot,
                "alloc_slot returned the same slot ({}) twice",
                slot
            );
        }
        slots[i] = slot;
    }

    crate::serial_println!(
        "[SCHED]   ✓ alloc_slot {} sequential claims are distinct and in bounds",
        CLAIMS
    );
}

/// AUD-055 (PLAN-PHASE8 8.3): a thread whose register save is still deferred
/// (mid switch-out) must not be deletable, and the refusal must leave the
/// thread fully functional (no leftover dying poison). Once the save is
/// complete (flag cleared), the same thread must delete cleanly.
fn test_delete_switchout_refusal() {
    let slot = scheduler::alloc_slot().expect("alloc_slot in AUD-055 self-test");
    {
        let mut entry = scheduler::THREADS[slot].lock();
        *entry = Some(scheduler::ThreadEntry {
            tcb: Tcb::new("aud055_probe"),
            switch_ctx: crate::arch::Context::zero(),
            sched_ctx: sc::SchedContext::default(),
        });
    }

    // Mid switch-out: deletion refuses, thread survives, no dying poison.
    scheduler::THREADS[slot].lock().as_mut().unwrap().tcb.switch_out_pending = Some(0);
    assert!(
        scheduler::delete_thread(slot, None).is_err(),
        "mid switch-out delete must refuse"
    );
    {
        let entry = scheduler::THREADS[slot].lock();
        assert!(entry.is_some(), "refused delete must keep the thread");
        assert!(
            !entry.as_ref().unwrap().tcb.dying,
            "refused delete must not poison the dying mark"
        );
    }

    // Save complete: the same thread deletes cleanly and frees the slot.
    scheduler::THREADS[slot].lock().as_mut().unwrap().tcb.switch_out_pending = None;
    assert!(
        scheduler::delete_thread(slot, None).is_ok(),
        "post-save delete must succeed"
    );
    assert!(
        scheduler::THREADS[slot].lock().is_none(),
        "successful delete must free the slot"
    );

    // Loop-gate branch (q.current): deleting the thread that owns the core's
    // current slot refuses and undoes the dying mark. Exercised on the BSP
    // idle thread, which must survive the attempt untouched.
    assert!(
        scheduler::delete_thread(0, None).is_err(),
        "current-thread delete must refuse"
    );
    {
        let entry = scheduler::THREADS[0].lock();
        let e = entry.as_ref().unwrap();
        assert!(!e.tcb.dying, "current-thread refusal must undo the dying mark");
        assert!(matches!(e.tcb.state, ThreadState::Running));
    }

    crate::serial_println!("[A055] delete switch-out refusal: PASS refused unpoisoned cleaned");
}

/// F-20-1 (Phase 20.6b): a stale TimerEvent — armed for an IPC wait that
/// was DELIVERED before the deadline — must not re-arm the ready queue
/// for a thread that is no longer IPC-blocked. Pre-fix the expired loop
/// pushed unconditionally → ghost queue membership (SCHED-002) +
/// stealable cross-CPU linkage. Post-fix the push is gated on the
/// Blocked→Ready transition the event itself performed.
fn test_ipc_timeout_stale_event() {
    let cpu = crate::mm::tlb::current_cpu_index();
    let slot = scheduler::alloc_slot().expect("alloc_slot in F-20-1 self-test");
    {
        let mut entry = scheduler::THREADS[slot].lock();
        *entry = Some(scheduler::ThreadEntry {
            tcb: Tcb::new("f20_1_probe"),
            switch_ctx: crate::arch::Context::zero(),
            sched_ctx: sc::SchedContext::default(),
        });
    }
    // corr-w25-timer-genkey (F-ISWR-2): the events carry the probe's
    // own generation so each scenario's rejection still isolates the
    // state/seq-tag discrimination it names.
    let probe_gen = scheduler::THREADS[slot]
        .lock()
        .as_ref()
        .unwrap()
        .tcb
        .generation;

    // sch-r1-corr (F-SCH-REV-1-6): the collect tuple carries the wait
    // instance (`ipc_block_seq`) alongside the object binding.
    let mut ipc_timeouts = [(0usize, None, 0u64); 8];
    let mut ipc_timeout_count = 0usize;

    // Scenario A — stale event: the wait was delivered before the
    // deadline, so the thread is Running when the event expires. The
    // drain must leave ready_count untouched and collect nothing.
    {
        let mut e = scheduler::THREADS[slot].lock();
        e.as_mut().unwrap().tcb.state = ThreadState::Running;
    }
    {
        let mut q = scheduler::CORE_QUEUES[cpu].lock();
        let expired_deadline = q.local_ticks;
        scheduler::push_timer_event(
            &mut q,
            scheduler::TimerEvent {
                deadline: expired_deadline,
                thread_idx: slot,
                wait_seq: 7,
                generation: probe_gen,
            },
        )
        .expect("timer queue has room");
        let before = q.ready_count;
        scheduler::drain_expired_timer_events(&mut q, &mut ipc_timeouts, &mut ipc_timeout_count);
        assert_eq!(
            q.ready_count, before,
            "stale TimerEvent must not ghost-enqueue (SCHED-002)"
        );
        assert_eq!(ipc_timeout_count, 0, "stale event is not an IPC timeout");
        assert!(q.timer_queue.is_empty(), "expired event was drained");
    }

    // Scenario A' — a stale event landing on a thread blocked in a
    // LATER wait that happens to carry the SAME deadline must not fire:
    // `local_ticks` is frozen between ticks, so an armed call that
    // completed and a live wait armed in the same window share the
    // deadline value — only the wait sequence tag tells them apart.
    // (28.4: same-deadline leftovers must not poison a serving thread's
    // next armed call — the r28-4 iter4 evidence.)
    let expired_deadline = scheduler::CORE_QUEUES[cpu].lock().local_ticks;
    {
        let mut e = scheduler::THREADS[slot].lock();
        let t = &mut e.as_mut().unwrap().tcb;
        t.state = ThreadState::BlockedOnReceive;
        t.ipc_deadline = expired_deadline;
        t.ipc_wait_seq = 9;
    }
    {
        let mut q = scheduler::CORE_QUEUES[cpu].lock();
        scheduler::push_timer_event(
            &mut q,
            scheduler::TimerEvent {
                deadline: expired_deadline,
                thread_idx: slot,
                wait_seq: 4,
                generation: probe_gen,
            },
        )
        .expect("timer queue has room");
        let before = q.ready_count;
        scheduler::drain_expired_timer_events(&mut q, &mut ipc_timeouts, &mut ipc_timeout_count);
        assert_eq!(
            q.ready_count, before,
            "stale TimerEvent must not wake a differently-armed block"
        );
        assert_eq!(ipc_timeout_count, 0, "stale event is not an IPC timeout");
        assert!(q.timer_queue.is_empty(), "expired event was drained");
        assert_eq!(
            scheduler::THREADS[slot].lock().as_ref().unwrap().tcb.state,
            ThreadState::BlockedOnReceive,
            "the live block survives a stale event"
        );
    }

    // Scenario B — real timeout: still IPC-blocked on the SAME armed
    // wait (deadline + sequence tag) at expiry → marked timed-out,
    // Ready, enqueued once, collected for the post-lock purge.
    {
        let mut e = scheduler::THREADS[slot].lock();
        let t = &mut e.as_mut().unwrap().tcb;
        t.state = ThreadState::BlockedOnReceive;
        t.ipc_deadline = expired_deadline;
        t.ipc_wait_seq = 9;
    }
    {
        let mut q = scheduler::CORE_QUEUES[cpu].lock();
        scheduler::push_timer_event(
            &mut q,
            scheduler::TimerEvent {
                deadline: expired_deadline,
                thread_idx: slot,
                wait_seq: 9,
                generation: probe_gen,
            },
        )
        .expect("timer queue has room");
        let before = q.ready_count;
        scheduler::drain_expired_timer_events(&mut q, &mut ipc_timeouts, &mut ipc_timeout_count);
        assert_eq!(
            q.ready_count,
            before + 1,
            "real IPC timeout must enqueue exactly once"
        );
        assert_eq!(ipc_timeout_count, 1);
        assert_eq!(ipc_timeouts[0].0, slot);
    }
    {
        let e = scheduler::THREADS[slot].lock();
        let t = &e.as_ref().unwrap().tcb;
        assert!(t.ipc_timed_out, "timeout flag must be set");
        assert_eq!(t.ipc_deadline, 0, "deadline consumed");
        assert!(matches!(t.state, ThreadState::Ready));
    }

    // Cleanup: purge from queues, then delete the probe thread.
    {
        let mut q = scheduler::CORE_QUEUES[cpu].lock();
        scheduler::remove_from_ready_queues_inner(&mut q, slot);
    }
    scheduler::THREADS[slot].lock().as_mut().unwrap().tcb.ipc_timed_out = false;
    assert!(scheduler::delete_thread(slot, None).is_ok(), "probe cleanup");

    crate::serial_println!("[F201] stale timer event: PASS no-ghost + real-timeout-unchanged");
}

/// F-20-8 (Phase 20.6f): the IPC commit must revalidate the peer under
/// the SAME hold that installs the payload — a peer that expired inside
/// the revalidate→commit window refuses the commit (no ghost
/// pending_ipc, no dangling reply_thread). And `take_ipc_timeout` must
/// consume-and-clear a stale pending_ipc + reply link so a timed-out
/// thread's NEXT recv can never consume leftovers.
fn test_ipc_commit_window_recheck() {
    let slot = scheduler::alloc_slot().expect("alloc_slot in F-20-8 self-test");
    {
        let mut entry = scheduler::THREADS[slot].lock();
        *entry = Some(scheduler::ThreadEntry {
            tcb: Tcb::new("f20_8_probe"),
            switch_ctx: crate::arch::Context::zero(),
            sched_ctx: sc::SchedContext::default(),
        });
    }
    let probe_gen = scheduler::THREADS[slot]
        .lock()
        .as_ref()
        .unwrap()
        .tcb
        .generation;
    let pending = tcb::PendingIpc {
        sender_idx: 0,
        is_call: false,
        sender_tid: u64::MAX,
        sender_gen: 0,
        message: crate::ipc::message::MessageRegisters::empty(),
        cap_slots: [0; 3],
        cap_count: 0,
    };

    // Case 1 — live blocked waiter: commit succeeds, payload stored.
    scheduler::THREADS[slot].lock().as_mut().unwrap().tcb.state =
        ThreadState::BlockedOnReceive;
    assert!(
        scheduler::commit_pending_ipc(
            slot,
            probe_gen,
            ThreadState::BlockedOnReceive,
            pending.clone(),
        ),
        "commit to a live blocked waiter must succeed"
    );
    assert!(
        scheduler::THREADS[slot]
            .lock()
            .as_ref()
            .unwrap()
            .tcb
            .pending_ipc
            .is_some(),
        "payload must be stored"
    );

    // Case 2 — expired inside the window (state Ready + timed-out flag,
    // the shape drain_expired_timer_events leaves): commit refused and
    // nothing stale is installed.
    scheduler::THREADS[slot].lock().as_mut().unwrap().tcb.state = ThreadState::Ready;
    scheduler::THREADS[slot]
        .lock()
        .as_mut()
        .unwrap()
        .tcb
        .ipc_timed_out = true;
    assert!(
        !scheduler::commit_pending_ipc(
            slot,
            probe_gen,
            ThreadState::BlockedOnReceive,
            pending.clone(),
        ),
        "expired peer must refuse the commit"
    );
    assert!(
        !scheduler::commit_reply_link(
            slot,
            probe_gen,
            ThreadState::BlockedOnSend,
            0,
            Some(ThreadState::BlockedOnReceive),
        ),
        "expired peer must refuse the reply-link commit"
    );

    // Case 3 — wrong generation (slot recycled): refused.
    scheduler::THREADS[slot].lock().as_mut().unwrap().tcb.state =
        ThreadState::BlockedOnReceive;
    scheduler::THREADS[slot]
        .lock()
        .as_mut()
        .unwrap()
        .tcb
        .ipc_timed_out = false;
    assert!(
        !scheduler::commit_pending_ipc(slot, probe_gen.wrapping_add(1),
            ThreadState::BlockedOnReceive, pending.clone()),
        "stale generation must refuse the commit"
    );

    // Case 4 — timeout resume consumes leftovers: seed pending_ipc +
    // reply_thread + ipc_timed_out on the CURRENT thread, then run the
    // real take_ipc_timeout path.
    let me = scheduler::current_thread_idx().expect("self-test runs on a thread");
    scheduler::with_tcb_mut(me, |t| {
        t.ipc_timed_out = true;
        t.pending_ipc = Some(pending);
        t.reply_thread = Some(slot);
        t.reply_owed = Some(slot);
        t.reply_owed_gen = probe_gen;
        t.pending_send_error = Some(u64::MAX);
    });
    assert!(scheduler::take_ipc_timeout(), "seeded timeout must report");
    scheduler::with_tcb_mut(me, |t| {
        assert!(t.pending_ipc.is_none(), "timeout clears pending_ipc");
        assert!(t.reply_thread.is_none(), "timeout clears reply_thread");
        assert!(
            t.reply_owed == Some(slot),
            "the owed reply link survives a timeout of the thread's own wait"
        );
        assert!(t.pending_send_error.is_none(), "timeout clears send error");
    });
    scheduler::with_tcb_mut(me, |t| {
        t.reply_owed = None;
    });

    assert!(scheduler::delete_thread(slot, None).is_ok(), "probe cleanup");
    crate::serial_println!(
        "[F208] commit-window recheck: PASS expired-refused + timeout-cleared"
    );
}

/// NF-C1-1 (Phase 20.8): the cap-deposit → IPC-commit window is closed by
/// construction — recheck, deposit, and commit run inside ONE combined
/// hold (CAP_SPACE → THREADS[peer]). An expired peer is refused before a
/// single destination slot is written; a failed deposit never runs the
/// commit; the happy path installs caps + pending_ipc atomically.
fn test_ipc_deposit_commit_atomicity() {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::DepositCommitError;

    let me = scheduler::current_thread_idx().expect("self-test runs on a thread");
    // The sched self-test thread has no CSpace of its own — mint a real
    // minimal root cspace so the deposit has a live target.
    let own_root = crate::cap::space::create_minimal_root_cspace()
        .expect("minimal root cspace for NF-C1-1 self-test");
    let own_root_handle = own_root.object_handle();

    let occupied_slots = |space: &crate::cap::space::CapabilitySpace| -> usize {
        space
            .cnode(own_root_handle.id)
            .map(|cn| (0..cn.num_slots()).filter(|s| !cn.is_empty(*s)).count())
            .unwrap_or(0)
    };

    let slot = scheduler::alloc_slot().expect("alloc_slot in NF-C1-1 self-test");
    {
        let mut entry = scheduler::THREADS[slot].lock();
        *entry = Some(scheduler::ThreadEntry {
            tcb: Tcb::new("nf_c1_1_probe"),
            switch_ctx: crate::arch::Context::zero(),
            sched_ctx: sc::SchedContext::default(),
        });
    }
    let probe_gen = scheduler::THREADS[slot]
        .lock()
        .as_ref()
        .unwrap()
        .tcb
        .generation;
    let me_gen = scheduler::THREADS[me]
        .lock()
        .as_ref()
        .unwrap()
        .tcb
        .generation;
    // The probe deposits into its own CSpace root — wire it at the
    // self-test thread's live root so the deposit has a real target.
    {
        let mut entry = scheduler::THREADS[slot].lock();
        let tcb = &mut entry.as_mut().unwrap().tcb;
        // a-class-rrc-corr (R-CLASS-REV-CORR-1-5): funnel through
        // set_cspace so a root change clears stale IoPort ranges.
        tcb.set_cspace(own_root);
        tcb.state = ThreadState::BlockedOnReceive;
    }
    // n-U-2 / wave4-r2-corr (W4CR-1): the probe's root swap is a
    // live-thread IoPort-range write — re-poll the UART claim
    // invariant post-hold (no THREADS slot lock held here).
    crate::serial::uart_claim_poll();

    // A real, GRANT-bearing cap naming the live root CNode.
    let src = Capability::for_object(
        CapType::CNode,
        CapRights::READ | CapRights::GRANT,
        own_root_handle,
    );

    // Case 1 — happy path: deposit + pending_ipc commit in one hold.
    let mut committed = false;
    let before = occupied_slots(&crate::cap::space::CAP_SPACE.lock());
    let res = crate::cap::space::CAP_SPACE.lock().ipc_deposit_and_commit(
        slot,
        probe_gen,
        ThreadState::BlockedOnReceive,
        None,
        |_| Ok(([Some(src.clone()), None, None], 1)),
        |tcb, cap_slots, cap_count| {
            committed = true;
            tcb.reply_owed = Some(me);
            tcb.reply_owed_gen = me_gen;
            tcb.set_pending_ipc(tcb::PendingIpc {
                sender_idx: me,
                is_call: false,
                sender_tid: u64::MAX,
                sender_gen: 0,
                message: crate::ipc::message::MessageRegisters::empty(),
                cap_slots,
                cap_count,
            });
        },
    );
    let (slots, count, ()) = res.expect("live peer deposit+commit");
    assert_eq!(count, 1, "one cap must be deposited");
    assert!(committed, "commit must run in the same hold");
    {
        let entry = scheduler::THREADS[slot].lock();
        let tcb = &entry.as_ref().unwrap().tcb;
        assert!(tcb.pending_ipc.is_some(), "pending_ipc installed");
        assert_eq!(tcb.reply_owed, Some(me), "reply link installed");
    }
    assert_eq!(
        occupied_slots(&crate::cap::space::CAP_SPACE.lock()),
        before + 1,
        "exactly one derived cap installed"
    );

    // Case 2 — expired peer: refused before any slot is written; the
    // commit closure never runs.
    {
        let mut entry = scheduler::THREADS[slot].lock();
        let tcb = &mut entry.as_mut().unwrap().tcb;
        tcb.state = ThreadState::Ready;
        tcb.ipc_timed_out = true;
    }
    let mut commit_ran = false;
    let res = crate::cap::space::CAP_SPACE.lock().ipc_deposit_and_commit(
        slot,
        probe_gen,
        ThreadState::BlockedOnReceive,
        None,
        |_| Ok(([Some(src.clone()), None, None], 1)),
        |tcb, cap_slots, cap_count| {
            commit_ran = true;
            tcb.set_pending_ipc(tcb::PendingIpc {
                sender_idx: me,
                is_call: false,
                sender_tid: u64::MAX,
                sender_gen: 0,
                message: crate::ipc::message::MessageRegisters::empty(),
                cap_slots,
                cap_count,
            });
        },
    );
    assert!(
        matches!(res, Err(DepositCommitError::PeerGone(_))),
        "expired peer must refuse the transaction"
    );
    assert!(!commit_ran, "commit must not run after refusal");
    assert_eq!(
        occupied_slots(&crate::cap::space::CAP_SPACE.lock()),
        before + 1,
        "refused transaction installs no additional cap"
    );

    // Case 3 — deposit failure (non-GRANT source) inside the hold:
    // nothing is installed and the commit never runs.
    scheduler::THREADS[slot].lock().as_mut().unwrap().tcb.state =
        ThreadState::BlockedOnReceive;
    scheduler::THREADS[slot]
        .lock()
        .as_mut()
        .unwrap()
        .tcb
        .ipc_timed_out = false;
    let bad_src = Capability::for_object(CapType::CNode, CapRights::READ, own_root_handle);
    let res = crate::cap::space::CAP_SPACE.lock().ipc_deposit_and_commit(
        slot,
        probe_gen,
        ThreadState::BlockedOnReceive,
        None,
        |_| Ok(([Some(bad_src.clone()), None, None], 1)),
        |tcb, cap_slots, cap_count| {
            commit_ran = true;
            tcb.set_pending_ipc(tcb::PendingIpc {
                sender_idx: me,
                is_call: false,
                sender_tid: u64::MAX,
                sender_gen: 0,
                message: crate::ipc::message::MessageRegisters::empty(),
                cap_slots,
                cap_count,
            });
        },
    );
    assert!(
        matches!(res, Err(DepositCommitError::Deposit(_))),
        "non-GRANT cap must fail the deposit"
    );
    assert!(!commit_ran, "commit must not run after a failed deposit");
    assert_eq!(
        occupied_slots(&crate::cap::space::CAP_SPACE.lock()),
        before + 1,
        "failed deposit installs nothing"
    );

    // Cleanup: revoke the deposited slot so the runner's CSpace is
    // unchanged, clear the pending the happy path left, then delete.
    let _ = crate::cap::space::CAP_SPACE
        .lock()
        .revoke_cap_in_slot(own_root_handle.id, slots[0]);
    scheduler::with_tcb_mut(slot, |t| {
        t.pending_ipc = None;
        t.reply_thread = None;
        t.reply_owed = None;
    });
    assert!(scheduler::delete_thread(slot, None).is_ok(), "probe cleanup");
    crate::serial_println!(
        "[C1-1] deposit+commit atomicity: PASS happy + expired-refused + deposit-fail"
    );
}

/// T1 deferred proof: every CPU claims slots concurrently through the
/// reservation path (BSP here, APs from their idle loops). The last claimant
/// verifies distinctness, releases the slots, and prints the verdict — no
/// CPU blocks on another, so AP bringup ordering is irrelevant.
#[cfg(feature = "r01s-alloc-storm")]
fn test_slot_reservation_storm() {
    scheduler::alloc_storm::participate(0);
    crate::serial_println!(
        "[R01S] alloc storm armed: BSP claimed (total={}); verdict prints when all {} CPUs have claimed ({} expected)",
        scheduler::alloc_storm::total(),
        scheduler::alloc_storm::STORM_CPUS,
        scheduler::alloc_storm::EXPECTED
    );
}

/// orch4-smprace: a SYS_CALL that delivered straight to a waiting
/// receiver wakes it BEFORE the caller's own reply-wait is published
/// (the door then sets `reply_thread` and parks). On one CPU the woken
/// server cannot run inside that window; with the server on another CPU
/// it can, and it can REPLY inside it -- `reply_leg` then finds the
/// caller still Running, discards the reply, and the caller parks in a
/// reply-wait nobody will ever answer (observed: init's fastpath-latency
/// CALL stranded forever under `--smp 4` placement).
///
/// Called by `scheduler::unblock_thread_if_generation` before the wake:
/// publish the reply-wait (`BlockedOnReceive` + `reply_thread`) on the
/// caller first -- the exact state the door installs a few instructions
/// later (and that `pair_pending_call` installs from the server side on
/// the pending arm), only ordered before the wake. Identified narrowly
/// (`placement::call_reply_wait_publishable`): the woken thread owes a
/// reply to the thread executing this wake (`reply_owed` + generation,
/// stamped by this CALL's commit), and that thread is inside SYS_CALL
/// (live `syscall_frame`, cleared at every syscall exit) and unqueued
/// Running. Every failure arm of the door after this point
/// (refused/lapsed arm) runs `take_ipc_timeout`, which reverts a
/// BlockedOn* residue to Running.
pub(crate) fn publish_call_reply_wait_before_wake(server_idx: usize) {
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        let Some(caller_idx) = scheduler::current_thread_idx() else {
            return;
        };
        if caller_idx == server_idx {
            return;
        }
        let owed = scheduler::with_tcb_mut(server_idx, |tcb| {
            tcb.reply_owed.map(|idx| (idx, tcb.reply_owed_gen))
        })
        .flatten();
        let Some((owed_idx, owed_gen)) = owed else {
            return;
        };
        if owed_idx != caller_idx {
            return;
        }
        let _ = scheduler::with_tcb_mut(caller_idx, |tcb| {
            let in_call = tcb.syscall_frame != 0 && {
                // SAFETY: a non-zero `syscall_frame` names this running
                // thread's own live frame on its kernel stack (armed at
                // dispatch entry, cleared at syscall exit); read under
                // its own THREADS hold.
                let f = unsafe { &*(tcb.syscall_frame as *const crate::syscall::SyscallFrame) };
                f.rax == crate::syscall::SYS_CALL
            };
            if crate::sched::placement::call_reply_wait_publishable(
                tcb.generation == owed_gen,
                in_call,
                tcb.state == ThreadState::Running
                    && tcb.prev_blocked.is_none()
                    && tcb.next_blocked.is_none(),
                tcb.reply_thread.map_or(true, |r| r == server_idx),
            ) {
                tcb.state = ThreadState::BlockedOnReceive;
                tcb.reply_thread = Some(server_idx);
            }
        });
    });
}
