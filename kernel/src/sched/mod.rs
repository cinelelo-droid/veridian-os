//! # Scheduler Module
//!
//! Thread management and scheduling.
//!
//! ## Components
//!
//! - [`tcb`] — Thread Control Block
//! - [`sc`] — Scheduling Context (budget/period)
//! - [`scheduler`] — Priority-based preemptive scheduler
//! - [`spawn`] — Spawn-time admission validation (entry, args, init caps)

pub mod lifetime;
pub mod placement;
pub mod remote_disarm;
pub mod sc;
pub mod scheduler;
pub mod spawn;
pub mod tcb;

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
    #[cfg(feature = "r01s-alloc-storm")]
    test_slot_reservation_storm();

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
