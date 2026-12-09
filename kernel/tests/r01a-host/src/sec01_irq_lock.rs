//! Lane 7 Wave-9 (sec-fix): IRQ-vs-thread spinlock discipline for
//! `BOUND_INTERRUPTS` (source-grep gates, std-only — run on host only).
//!
//! Threat: `BOUND_INTERRUPTS` (`spin::Mutex`, `kernel/src/syscall/abi.rs`)
//! is locked in IRQ context by `trigger_hardware_interrupt`
//! (IDT vectors 33-47 via `interrupt_dispatch`, plus the timer tick for
//! IRQ 1) and was locked in thread context by the `SYS_INTERRUPT_BIND`
//! dispatch arm with interrupts enabled — a timer IRQ landing inside the
//! thread-context critical section wedges uniprocessor (spin forever).
//!
//! Fix contract pinned here:
//! * the thread-context bind arm runs its registry critical section under
//!   `interrupts::without_interrupts` (the kernel's existing mask
//!   primitive), with `configure_irq` still under the registry lock;
//! * the IRQ-context trigger path stays lock-only (it must never mask);
//! * exactly two `BOUND_INTERRUPTS.lock()` sites exist (bind + trigger).
//!   There is no delete-funnel release of registry entries in-tree; any
//!   future release path must take the same mask discipline and update
//!   these gates (one lock per wave).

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
fn registry_lock_has_exactly_two_sites_bind_and_trigger() {
    let syscall = read_kernel("kernel/src/syscall/mod.rs");
    let sites = syscall.matches("BOUND_INTERRUPTS.lock()").count();
    assert_eq!(
        sites, 2,
        "lane7w9: BOUND_INTERRUPTS.lock() must appear exactly twice \
         (masked bind arm + lock-only trigger); a new holder (e.g. a \
         delete-funnel release) needs its own masked wave, found {sites}"
    );
}

#[test]
fn registry_insert_has_single_site_and_no_release_path() {
    // No delete-funnel release of BOUND_INTERRUPTS entries exists in-tree:
    // entries are inserted at exactly one site and never cleared.
    let syscall = read_kernel("kernel/src/syscall/mod.rs");
    let inserts = syscall.matches("*slot = Some(BoundInterrupt").count();
    assert_eq!(
        inserts, 1,
        "lane7w9: exactly one registry insert site expected, found {inserts}"
    );
}
