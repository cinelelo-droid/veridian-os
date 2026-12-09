//! Lane 7 Wave-6 (SEC-01 follow-up): IRQ-binding lifecycle.
//!
//! Residual note from Wave-5: IRQ bindings are never freed on thread death,
//! so `BOUND_INTERRUPTS` can fill with stale entries and `SYS_INTERRUPT_BIND`
//! then fails closed (safe, but a leak and a minor local-DoS vector via
//! registry exhaustion).
//!
//! These tests pin the fix: every binding records its owning (binder) thread,
//! and thread teardown (`delete_thread_identified_inner`, the single funnel
//! for `SYS_TCB_DELETE`, `SYS_PROCESS_EXIT` sibling/self teardown and the
//! post-switch reaper) releases exactly that thread's bindings.
//!
//! Test map:
//! - `stale_bindings_without_release_exhaust_registry`: defect-mechanism demo.
//!   Models the pre-fix teardown (bind, owner dies, nothing released) with the
//!   production `bind_slot` and shows the registry fills and stays full —
//!   rebind of a dead owner's IRQ is refused and a full registry refuses new
//!   IRQs. Passes before and after; it documents WHY the hook is needed.
//! - `dead_owner_release_frees_only_its_slots`: the regression core. Uses the
//!   production `release_for_thread` (the function the teardown hook calls).
//!   Fails before the fix (no such function / hook), passes after.
//! - `teardown_hook_wiring_*`: structural gates over the kernel sources proving
//!   the hook is actually wired into the death funnel and the bind path
//!   records an owner — without touching mask/unmask/rebind semantics
//!   (F-IRQ-11 stays healed: no unbind syscall, no rebind path).

#[path = "../../../src/syscall/irq_registry.rs"]
mod production;

use production::{bind_slot, release_for_thread, BoundInterrupt, IRQ_REGISTRY_SLOTS};

fn empty() -> [Option<BoundInterrupt>; IRQ_REGISTRY_SLOTS] {
    [None; IRQ_REGISTRY_SLOTS]
}

fn bound_count(registry: &[Option<BoundInterrupt>; IRQ_REGISTRY_SLOTS]) -> usize {
    registry.iter().filter(|slot| slot.is_some()).count()
}

#[test]
fn stale_bindings_without_release_exhaust_registry() {
    // Pre-fix teardown model: 16 threads each bind a distinct IRQ and die
    // with no release (the tip's `delete_thread_identified_inner` never
    // touches `BOUND_INTERRUPTS`).
    let mut registry = empty();
    for owner in 0..IRQ_REGISTRY_SLOTS {
        let irq = owner as u8;
        bind_slot(
            &mut registry,
            irq,
            1000 + owner as u64,
            0,
            Some(owner),
            owner as u64,
        )
        .expect("distinct IRQ must bind");
        // Thread `owner` dies here; pre-fix teardown releases nothing.
    }
    assert_eq!(
        bound_count(&registry),
        IRQ_REGISTRY_SLOTS,
        "all slots are stale-held after 16 dead owners"
    );
    // A new live thread can bind nothing: full registry fails closed ...
    assert_eq!(
        bind_slot(&mut registry, 100, 9999, 0, Some(1000), 1),
        Err(production::BindError::Full)
    );
    // ... and a dead owner's IRQ cannot even be rebound by its replacement.
    assert_eq!(
        bind_slot(&mut registry, 0, 2000, 0, Some(2000), 1),
        Err(production::BindError::AlreadyBound)
    );
}

#[test]
fn dead_owner_release_frees_only_its_slots() {
    let mut registry = empty();
    bind_slot(&mut registry, 3, 101, 0xaaa, Some(7), 42).unwrap();
    bind_slot(&mut registry, 4, 102, 0xbbb, Some(7), 42).unwrap();
    bind_slot(&mut registry, 5, 103, 0xccc, Some(9), 3).unwrap();
    bind_slot(&mut registry, 6, 104, 0xddd, None, 0).unwrap();

    // Owner (7, gen 42) dies: exactly its two slots free.
    assert_eq!(release_for_thread(&mut registry, 7, 42), 2);
    assert_eq!(bound_count(&registry), 2);

    // Survivors: other owner, and the context-free (unowned) binding.
    let irqs: Vec<u8> = registry.iter().flatten().map(|b| b.irq).collect();
    assert_eq!(irqs, vec![5, 6]);

    // A stale generation at a reused index frees nothing.
    assert_eq!(release_for_thread(&mut registry, 7, 43), 0);
    assert_eq!(release_for_thread(&mut registry, 9, 999), 0);

    // The freed IRQs are bindable again by new owners.
    bind_slot(&mut registry, 3, 201, 0xeee, Some(11), 1).expect("freed IRQ must rebind");
    assert_eq!(bound_count(&registry), 3);
}

#[test]
fn duplicate_irq_still_fails_closed_for_live_owners() {
    let mut registry = empty();
    bind_slot(&mut registry, 9, 101, 1, Some(1), 1).unwrap();
    // Same IRQ, different live owner: refused (F-IRQ-11 rebind guard intact).
    assert_eq!(
        bind_slot(&mut registry, 9, 102, 2, Some(2), 1),
        Err(production::BindError::AlreadyBound)
    );
    assert_eq!(bound_count(&registry), 1);
}

fn kernel_src() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src")
}

fn read_src(rel: &str) -> String {
    std::fs::read_to_string(kernel_src().join(rel)).unwrap()
}

#[test]
fn teardown_hook_wiring_releases_on_thread_death() {
    let scheduler = read_src("sched/scheduler.rs");
    let delete_body = scheduler
        .split("fn delete_thread_identified_inner(")
        .nth(1)
        .expect("death funnel must exist");
    let delete_body = delete_body
        .split("fn fastpath_switch(")
        .next()
        .expect("funnel body must end before fastpath_switch");
    assert!(
        delete_body.contains("release_interrupts_for_thread"),
        "delete_thread_identified_inner must release the dead thread's IRQ bindings"
    );
    // The release runs only on the success path, next to the other teardown
    // unbind: after the slot erase, never on the busy/active early-returns.
    let erase = delete_body
        .find("*thread = None;")
        .expect("slot erase must exist");
    let release = delete_body
        .find("release_interrupts_for_thread")
        .expect("hook call must exist");
    assert!(
        release > erase,
        "release must run after the TCB slot is erased (success path only)"
    );
    assert!(
        delete_body.contains("unbind_tcb_objects_for"),
        "existing cap teardown unbind must stay"
    );
}

#[test]
fn teardown_hook_wiring_bind_records_owner() {
    let registry = read_src("syscall/irq_registry.rs");
    assert!(
        registry.contains("owner_idx"),
        "BoundInterrupt must record its owning thread"
    );
    let abi = read_src("syscall/abi.rs");
    assert!(
        abi.contains("release_interrupts_for_thread"),
        "abi must expose the teardown-only release entry point"
    );
    let syscall = read_src("syscall/mod.rs");
    let bind_arm = syscall
        .split("SYS_INTERRUPT_BIND => {")
        .nth(1)
        .expect("bind arm must exist")
        .split("SYS_CALL => {")
        .next()
        .expect("bind arm must end before SYS_CALL");
    assert!(
        bind_arm.contains("bind_slot"),
        "bind path must go through the owning registry helper"
    );
    assert!(
        bind_arm.contains("current_idx") || bind_arm.contains("current_thread_idx"),
        "bind path must capture the binder thread as owner"
    );
}

#[test]
fn teardown_hook_wiring_preserves_f_irq_11_mask_semantics() {
    // F-IRQ-11 stays healed: no unbind syscall, no rebind path, no new
    // mask/unmask traffic introduced by the lifecycle fix.
    let abi = read_src("syscall/abi.rs");
    assert!(
        !abi.contains("SYS_INTERRUPT_UNBIND"),
        "no unbind syscall may exist (release is teardown-only)"
    );
    let syscall = read_src("syscall/mod.rs");
    assert!(
        !syscall.contains("SYS_INTERRUPT_UNBIND"),
        "no unbind syscall may be dispatched"
    );
    assert!(
        !syscall.contains("release_interrupts_for_thread"),
        "syscall dispatch itself must not release (teardown-only hook)"
    );
    let registry = read_src("syscall/irq_registry.rs");
    for token in [
        "ioapic",
        "configure_irq",
        "IRQ_BASE",
        "pic::",
        "mask_irq",
        "unmask(",
    ] {
        assert!(
            !registry.contains(token),
            "registry lifecycle must not touch IOAPIC mask state (found {token:?})"
        );
    }
}
