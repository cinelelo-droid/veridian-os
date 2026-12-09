//! Lane 8 Wave-3 (fresh verification of integrated tip `d964dba47`):
//! source-grep pins for the L3 sweep wiring and the L7 irqsave
//! completeness. Test-only: these pins observe production sources and
//! never change them.
//!
//! L3 (sweep wiring, `kernel/src/sched/scheduler.rs`):
//! * the delete funnel publishes `dying` first, then sweeps abandoned
//!   exit-waiters, then stamps the kill notice — sweep-before-stamp is
//!   load-bearing so a self-waited death stages `Unclaimed`;
//! * `sweep_abandoned_exit_waiter` captures its evidence under the TCB
//!   lock and only then takes `EXIT_NOTICES` (the `note_thread_exit`
//!   no-nested-holding pattern): the `THREADS` capture precedes the
//!   table lock in the function body, and the guarded sweep is the only
//!   production table sweep (the raw sweep has no production caller);
//! * `EXIT_NOTICES.lock()` has exactly five sites (note, register,
//!   claim, release, sweep) and the post-publication slot erase
//!   `*thread = None` has exactly one site, both in `scheduler.rs`.
//!
//! L7 (`BOUND_INTERRUPTS` irqsave completeness):
//! * exactly three `BOUND_INTERRUPTS.lock()` sites exist in the whole
//!   `kernel/src` tree (masked bind, masked release, lock-only IRQ
//!   trigger) — the Lane 7 pins count only `mod.rs`+`abi.rs`; this pin
//!   walks every file so a future holder anywhere fails the gate;
//! * `trigger_hardware_interrupt(` occurs exactly three times in the
//!   tree: its definition plus the IRQ-context callers in `idt.rs` and
//!   `timer.rs`. No thread-context caller may appear.

use std::path::PathBuf;

fn repo_root() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn read_kernel(rel: &str) -> String {
    let root = repo_root();
    std::fs::read_to_string(root.join(rel))
        .unwrap_or_else(|e| panic!("lane8w3 pin: cannot read {rel}: {e}"))
}

fn read_tree(rel_dir: &str) -> Vec<(String, String)> {
    let root = repo_root().join(rel_dir);
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("lane8w3 pin: cannot list {}: {e}", dir.display()));
        for entry in entries {
            let entry = entry.expect("lane8w3 pin: directory entry");
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                // Lossy on purpose: pattern counting is ASCII-only, and
                // the tree contains a UTF-16 `.rs` file (`src/test.rs`)
                // that must not fail the walk as a phantom violation.
                let bytes = std::fs::read(&path)
                    .unwrap_or_else(|e| panic!("lane8w3 pin: cannot read {}: {e}", path.display()));
                let text = String::from_utf8_lossy(&bytes).into_owned();
                out.push((path.display().to_string(), text));
            }
        }
    }
    out
}

fn scheduler() -> String {
    read_kernel("kernel/src/sched/scheduler.rs")
}

/// Source window of the delete funnel, from its signature to the
/// exit-notice helpers that follow it.
fn funnel_window() -> String {
    let src = scheduler();
    let start = src
        .find("fn delete_thread_identified_inner(")
        .expect("lane8w3 pin: delete funnel missing");
    let end = src[start..]
        .find("pub static EXIT_NOTICES")
        .map(|off| start + off)
        .expect("lane8w3 pin: EXIT_NOTICES declaration missing");
    src[start..end].to_string()
}

#[test]
fn l3_funnel_publishes_dying_then_sweeps_then_stamps() {
    let body = funnel_window();
    let dying = body
        .find("entry.tcb.dying = true")
        .expect("lane8w3 pin: funnel must publish dying in phase 1");
    let sweep = body
        .find("sweep_abandoned_exit_waiter(identity)")
        .expect("lane8w3 pin: funnel must sweep abandoned waiters");
    let stamp = body
        .find("note_thread_exit(")
        .expect("lane8w3 pin: funnel must stamp the kill notice");
    assert!(
        dying < sweep && sweep < stamp,
        "lane8w3 pin: funnel order must be dying publication < sweep < kill stamp"
    );
}

#[test]
fn l3_sweep_captures_tcb_evidence_before_table_lock() {
    let src = scheduler();
    let start = src
        .find("pub fn sweep_abandoned_exit_waiter(identity: TcbIdentity)")
        .expect("lane8w3 pin: sweep entry missing");
    let body = &src[start..(start + 1200).min(src.len())];
    let capture = body
        .find("THREADS.get(identity.index)")
        .expect("lane8w3 pin: sweep must capture evidence under the TCB lock");
    let table = body
        .find("EXIT_NOTICES.lock()")
        .expect("lane8w3 pin: sweep must take the EXIT_NOTICES lock");
    assert!(
        capture < table,
        "lane8w3 pin: TCB evidence capture must precede the EXIT_NOTICES lock (no nested holding)"
    );
    assert!(
        body.contains("sweep_abandoned_waiter_guarded("),
        "lane8w3 pin: production sweep must go through the guarded form"
    );
    assert_eq!(
        src.matches(".sweep_abandoned_waiter(").count(),
        0,
        "lane8w3 pin: the raw sweep must have no production caller in scheduler.rs"
    );
}

#[test]
fn l3_exit_notices_lock_and_slot_erase_site_counts() {
    let src = scheduler();
    assert_eq!(
        src.matches("EXIT_NOTICES.lock()").count(),
        5,
        "lane8w3 pin: EXIT_NOTICES.lock() must appear exactly five times \
         (note_thread_exit, register, claim, release, sweep)"
    );
    assert_eq!(
        src.matches("*thread = None").count(),
        1,
        "lane8w3 pin: the post-publication slot erase (*thread = None) \
         must have exactly one site (the delete-funnel phase 3)"
    );
}

#[test]
fn l7_bound_interrupts_lock_has_exactly_three_sites_in_whole_tree() {
    let mut sites = 0usize;
    for (path, text) in read_tree("kernel/src") {
        let n = text.matches("BOUND_INTERRUPTS.lock()").count();
        if n > 0 {
            sites += n;
            assert!(
                path.ends_with("syscall/mod.rs") || path.ends_with("syscall/abi.rs"),
                "lane8w3 pin: unexpected BOUND_INTERRUPTS lock holder in {path}"
            );
        }
    }
    assert_eq!(
        sites, 3,
        "lane8w3 pin: BOUND_INTERRUPTS.lock() must appear exactly three times \
         in all of kernel/src (masked bind + masked release + lock-only trigger)"
    );
}

#[test]
fn l7_trigger_callers_are_irq_context_only() {
    let mut occurrences = 0usize;
    for (_path, text) in read_tree("kernel/src") {
        occurrences += text.matches("trigger_hardware_interrupt(").count();
    }
    assert_eq!(
        occurrences, 3,
        "lane8w3 pin: trigger_hardware_interrupt( must appear exactly three times \
         (definition + idt.rs + timer.rs IRQ-context callers; no thread-context caller)"
    );
    let idt = read_kernel("kernel/src/arch/x86_64/idt.rs");
    assert!(
        idt.contains("crate::syscall::trigger_hardware_interrupt(irq)"),
        "lane8w3 pin: IDT hardware-IRQ caller missing"
    );
    let timer = read_kernel("kernel/src/arch/x86_64/timer.rs");
    assert!(
        timer.contains("crate::syscall::trigger_hardware_interrupt(1)"),
        "lane8w3 pin: timer-tick IRQ caller missing"
    );
}
