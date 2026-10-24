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
#[cfg(feature = "r3-probe")]
pub mod r3probe;
pub mod sc;
pub mod scheduler;
pub mod tcb;

// LANE-09 live timer-queue exhaustion boundary probe — saturates the
// per-core bounded deadline book (the kernel's heap-allocation analogue)
// with stale events through the real push path, proves the arm's
// purge+retry keeps live events and lands the wait anyway, and prints an
// ordered `[LANE09] timer-queue:` marker chain for the QEMU gate.
// Feature `lane09-timer-queue-probe`, default OFF.
#[cfg(feature = "lane09-timer-queue-probe")]
pub mod timer_queue_probe;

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
    #[cfg(feature = "r01s-alloc-storm")]
    test_slot_reservation_storm();
    // The PI bringup suite is declared under
    // `all(pi-inheritance, bringup-self-tests)` (see pi_selftest.rs header);
    // the call site must carry the same conjunction or the bare
    // `pi-inheritance` profile fails to resolve the module (E0433).
    #[cfg(all(feature = "pi-inheritance", feature = "bringup-self-tests"))]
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
        scheduler::delete_thread(slot).is_err(),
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
        scheduler::delete_thread(slot).is_ok(),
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
        scheduler::delete_thread(0).is_err(),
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
