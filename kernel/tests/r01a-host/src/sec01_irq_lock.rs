//! Lane 7 Wave-9 (adapted from preserved WIP beed3cce3): IRQ-vs-thread
//! spinlock discipline for `BOUND_INTERRUPTS` (source-grep gates, std-only).
//!
//! Threat: `BOUND_INTERRUPTS` (`spin::Mutex`, `kernel/src/syscall/abi.rs`)
//! is locked in IRQ context by `trigger_hardware_interrupt`
//! (IDT vectors 33-47 via `interrupt_dispatch`, plus the timer tick for
//! IRQ 1) and in thread context by the `SYS_INTERRUPT_BIND` dispatch arm
//! and by the teardown release (`release_interrupts_for_thread`, sole
//! caller: the thread-death funnel) — both with interrupts enabled. A
//! timer IRQ landing inside a thread-context critical section wedges
//! uniprocessor (spin forever on the same CPU's lock).
//!
//! Fix contract pinned here:
//! * both thread-context holders run their registry section under
//!   `interrupts::without_interrupts` (the kernel's existing mask
//!   primitive, which save/restores IF and nests safely);
//! * `configure_irq` stays under the registry lock in the bind arm;
//! * the IRQ-context trigger path stays lock-only (it must never mask);
//! * exactly three `BOUND_INTERRUPTS.lock()` sites exist in the syscall
//!   module (masked bind + masked release + lock-only trigger). The WIP
//!   draft counted only `mod.rs` and missed the Wave-6 release in
//!   `abi.rs`; these gates count both files.
//! * the registry insert lives at exactly one site (`irq_registry.rs`).

use std::path::PathBuf;

fn repo_root() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn read_kernel(rel: &str) -> String {
    let root = repo_root();
    std::fs::read_to_string(root.join(rel))
        .unwrap_or_else(|e| panic!("lane7w9 gate: cannot read {rel}: {e}"))
}

/// Source of the `SYS_INTERRUPT_BIND` dispatch arm (up to the next arm).
fn bind_arm() -> String {
    let syscall = read_kernel("kernel/src/syscall/mod.rs");
    syscall
        .split("SYS_INTERRUPT_BIND => {")
        .nth(1)
        .expect("lane7w9 gate: SYS_INTERRUPT_BIND arm missing")
        .split("\n        SYS_CALL => {")
        .next()
        .expect("lane7w9 gate: SYS_CALL arm boundary missing")
        .to_string()
}

/// Source of `trigger_hardware_interrupt` (up to the next item).
fn trigger_fn() -> String {
    let syscall = read_kernel("kernel/src/syscall/mod.rs");
    syscall
        .split("pub fn trigger_hardware_interrupt(irq: u8) {")
        .nth(1)
        .expect("lane7w9 gate: trigger_hardware_interrupt missing")
        .split("\nfn sys_policy_inject(")
        .next()
        .expect("lane7w9 gate: trigger fn boundary missing")
        .to_string()
}

/// Source window of `release_interrupts_for_thread` in abi.rs.
fn release_fn() -> String {
    let abi = read_kernel("kernel/src/syscall/abi.rs");
    let start = abi
        .find("pub fn release_interrupts_for_thread")
        .expect("lane7w9 gate: release_interrupts_for_thread missing");
    abi[start..(start + 800).min(abi.len())].to_string()
}

#[test]
fn bind_arm_runs_registry_critical_section_under_mask() {
    let arm = bind_arm();
    let mask = arm
        .find("without_interrupts(|| {")
        .expect("lane7w9: bind arm must mask interrupts around the registry section");
    let lock = arm
        .find("BOUND_INTERRUPTS.lock()")
        .expect("lane7w9: bind arm must lock BOUND_INTERRUPTS");
    assert!(
        mask < lock,
        "lane7w9: without_interrupts must open before BOUND_INTERRUPTS.lock()"
    );
    // configure_irq stays under the registry lock, exactly as before.
    let configure = arm
        .find("configure_irq(irq, vector, 0, true)")
        .expect("lane7w9: bind arm must still program the IOAPIC entry");
    assert!(
        lock < configure,
        "lane7w9: configure_irq must stay under the registry lock"
    );
    // The duplicate-bind refusal stays inside the masked section.
    let dup = arm
        .find("is already bound")
        .expect("lane7w9: duplicate-bind refusal missing");
    assert!(
        mask < dup,
        "lane7w9: duplicate refusal must stay inside the masked section"
    );
}

#[test]
fn trigger_path_stays_lock_only_and_never_masks() {
    let body = trigger_fn();
    assert!(
        body.contains("BOUND_INTERRUPTS.lock()"),
        "lane7w9: trigger path must still take the registry lock briefly"
    );
    for banned in [
        "without_interrupts",
        "disable_interrupts",
        "restore_interrupts",
        r#"asm!("cli""#,
    ] {
        assert!(
            !body.contains(banned),
            "lane7w9: IRQ-context trigger path must never mask interrupts ({banned})"
        );
    }
}

#[test]
fn release_path_runs_under_mask() {
    let body = release_fn();
    let mask = body
        .find("without_interrupts(|| {")
        .expect("lane7w9: release path must mask interrupts around the registry section");
    let lock = body
        .find("BOUND_INTERRUPTS.lock()")
        .expect("lane7w9: release path must lock BOUND_INTERRUPTS");
    assert!(
        mask < lock,
        "lane7w9: without_interrupts must open before BOUND_INTERRUPTS.lock() in release"
    );
}

#[test]
fn registry_lock_has_exactly_three_sites_bind_release_trigger() {
    let syscall = read_kernel("kernel/src/syscall/mod.rs");
    let abi = read_kernel("kernel/src/syscall/abi.rs");
    let sites = syscall.matches("BOUND_INTERRUPTS.lock()").count()
        + abi.matches("BOUND_INTERRUPTS.lock()").count();
    assert_eq!(
        sites, 3,
        "lane7w9: BOUND_INTERRUPTS.lock() must appear exactly three times \
         (masked bind arm + masked release + lock-only trigger), found {sites}"
    );
}

#[test]
fn registry_insert_has_single_site_in_irq_registry() {
    // Entries are inserted at exactly one site: irq_registry::bind_slot.
    let registry = read_kernel("kernel/src/syscall/irq_registry.rs");
    let inserts = registry.matches("*slot = Some(BoundInterrupt").count();
    assert_eq!(
        inserts, 1,
        "lane7w9: exactly one registry insert site expected, found {inserts}"
    );
}
