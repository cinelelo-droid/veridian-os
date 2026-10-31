//! Lane 13 (`sec-remediation`) -- L13-8 resume-frame publication pins.
//!
//! Second member of the publication-order defect class b15b61f began:
//! `execute_switch` used to capture `&THREADS[new_idx].switch_ctx` as a
//! raw pointer *while the slot lock was held, then drop the guard*, and
//! read the incoming `SwitchContext` twice afterwards -- once in the
//! L13-7 validator (`(*new_ctx).rsp`) and once inside `switch_to`'s
//! `mov rsp, [rsi + 48]`.  Between capture and consume nothing guarded
//! the entry: a writer that can still reach the slot's `switch_ctx`
//! (remote `fault_reply_thread` / `configure_user_thread` on SMP, or any
//! future publication site) could move the frame under the validator and
//! hand `switch_to` an rsp that was never checked -- the torn consume
//! behind the storage-profile `[FATAL] unhandled page fault origin=
//! kernel` at RIP=0 landing on a stack window that had never carried a
//! frame.
//!
//! The fix makes check and use a single atomic step: the incoming
//! `SwitchContext` is copied out of the entry *while the THREADS lock is
//! still held*, and both the validator and `switch_to` consume the frozen
//! stack-local snapshot -- the checked value is by construction the
//! consumed value.  `switch_to` only *reads* `new` (the rsp word at
//! +48); the deferred callee-saved save still targets the real `old`
//! entry, so the snapshot changes no save semantics.
//!
//! These tests pin that contract structurally at the production sources
//! (the scheduler itself is not host-mountable): the snapshot capture
//! must exist, the borrowed-pointer capture must be gone, and the
//! consume sites must read through the snapshot pointer.  The b15b61f
//! writer-side ordering (frame payload before the rsp pointer that
//! exposes it) is pinned alongside so neither half of the publication
//! protocol can silently regress.

use std::fs;

const SCHEDULER_RS: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/sched/scheduler.rs");
const SYSCALL_RS: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/arch/x86_64/syscall.rs");

fn read(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"))
}

/// L13-8: `execute_switch` must copy the incoming `SwitchContext` out of
/// `THREADS[new_idx]` while the slot lock is held -- a snapshot, not a
/// borrowed pointer that outlives the guard.
#[test]
fn execute_switch_snapshots_incoming_switch_ctx_under_lock() {
    let src = read(SCHEDULER_RS);

    // The snapshot capture exists: a plain value copy taken inside the
    // locked block (SwitchContext is Copy).
    assert!(
        src.contains("let new_ctx_snapshot = {"),
        "execute_switch must take a lock-held `new_ctx_snapshot` copy of the          incoming switch_ctx -- the value consumed by validation and          switch_to must be frozen at read time"
    );

    // The old form -- a raw pointer borrowed out of the locked entry --
    // must not come back: that is the check/use gap itself.
    assert!(
        !src.contains(
            "&lock.as_ref().unwrap().switch_ctx as *const crate::arch::Context"
        ),
        "regression: borrowed `&entry.switch_ctx` pointer for the incoming          context reappeared in execute_switch -- the validator and          switch_to would again read a mutable slot through an unguarded          pointer"
    );

    // The pointer handed to switch_to must address the snapshot.
    assert!(
        src.contains("&new_ctx_snapshot as *const crate::arch::Context"),
        "execute_switch must hand switch_to the address of the frozen          snapshot, not a pointer into THREADS[new_idx]"
    );
}

/// L13-8: both consume sites go through the same frozen pointer -- the
/// L13-7 validator's `(*new_ctx).rsp` and the final
/// `Context::switch_to(old_ctx, new_ctx)` read identical bytes.
#[test]
fn validator_and_switch_to_consume_the_same_snapshot() {
    let src = read(SCHEDULER_RS);

    // Locate execute_switch's body region for a scoped check.
    let start = src
        .find("fn execute_switch(pending: PendingSwitch)")
        .expect("execute_switch must exist");
    let end = src[start..]
        .find("fn interrupts_enabled")
        .map(|i| start + i)
        .expect("interrupts_enabled follows execute_switch");
    let body = &src[start..end];

    // The validator still reads `(*new_ctx).rsp` -- now backed by the
    // snapshot rather than the live slot.
    assert!(
        body.contains("let new_rsp = unsafe { (*new_ctx).rsp };"),
        "the L13-7 validator must read `new_rsp` through the snapshot          pointer -- checking a different object than switch_to consumes          reopens the torn-resume class"
    );

    // The single switch_to consume site, on the same pointer.
    assert!(
        body.contains("crate::arch::Context::switch_to(old_ctx, new_ctx)"),
        "switch_to must be invoked on the snapshot pointer (new_ctx)"
    );

    // The deferred save still targets the real outgoing entry: old_ctx
    // remains a *mut into THREADS[old_idx] taken under its lock.
    assert!(
        body.contains("&mut lock.as_mut().unwrap().switch_ctx"),
        "the deferred callee-saved save must keep writing the real `old`          ThreadEntry -- only the consume side is snapshotted"
    );
}

/// b15b61f (writer half of the protocol, retained): every fastpath resume
/// publication writes the seven-word frame *before* storing the
/// `switch_ctx.rsp` that exposes it.  Pin the order at both publication
/// sites so a refactor cannot reintroduce the pointer-first window.
#[test]
fn fastpath_publish_frame_before_rsp_pointer() {
    let src = read(SYSCALL_RS);

    let mut pos = 0usize;
    let mut sites = 0usize;
    loop {
        let publish = src[pos..].find("publish_fastpath_resume_frame(frame_addr)");
        let store = src[pos..].find("current_entry.switch_ctx.rsp = frame_addr - 56;");
        let (Some(p), Some(s)) = (publish, store) else { break };
        assert!(
            p < s,
            "publication-order regression: `switch_ctx.rsp` must never be              stored before `publish_fastpath_resume_frame` has populated              the frame it names"
        );
        sites += 1;
        pos += s + 1;
    }
    assert_eq!(
        sites, 2,
        "expected both fastpath resume publications (CALL + REPLY_RECV          arms) to be pinned by this ordering check"
    );
}
