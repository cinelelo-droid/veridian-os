//! # Scheduler Module
//!
//! Thread management and scheduling.
//!
//! ## Components
//!
//! - [`tcb`] — Thread Control Block
//! - [`sc`] — Scheduling Context (budget/period)
//! - [`scheduler`] — Priority-based preemptive scheduler

pub mod placement;
pub mod sc;
pub mod scheduler;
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
