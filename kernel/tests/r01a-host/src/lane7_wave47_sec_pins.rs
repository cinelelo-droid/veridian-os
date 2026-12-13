//! Lane 7 Wave-47 (sec47): disposition of the wave46 zero-root
//! census (10 cspace-zero sites / 7 TCBs post-F1).
//!
//! GENUINE RISK (fixed here, F1 pattern): the two long-lived
//! `-> !` threads that inherited the full init cspace root and
//! are never deleted --
//!   * AI daemon: policy authority (SYS_TCB_MIGRATE +
//!     SYS_POLICY_INJECT via CPTR_POLICY_CAP) plus, by root
//!     inheritance, every other init cap (bootstrap untyped,
//!     endpoints, TCBs). Now dedicated root 87, local 1 =
//!     policy cap only.
//!   * Keyboard driver: untrusted hardware-input handler with
//!     IoPort/IRQ authority plus full init root. Now dedicated
//!     root 94, locals 1/2/3 = IRQ notif wait / IRQ ack /
//!     console notif signal only.
//! Exploit path pre-fix: any memory-safety or logic compromise
//! of either thread (KB parses device-controlled scancodes;
//! AI acts on telemetry/policy state) escalates to full init
//! authority -- retype from bootstrap untyped, mint/copy any
//! cap, configure/start/delete any TCB. Severity: high
//! (least-privilege / capability-isolation violation, same
//! class as pre-F1 VFS server); not a kernel bug.
//!
//! SAFE BY CONSTRUCTION (remaining 8 sites / 5 TCBs): all are
//! short-lived init-internal validation threads, deleted in
//! the same validate_* function, or (AUX_TCB_TEST) a configure
//! that must be refused on a running target and never takes
//! effect. None parses untrusted input, none outlives boot
//! validation. P8/P5 keep explicit vspace + zero cspace.
//! Test-only pins; TESTED only, never BOOTED.

use crate::source_pins;

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn window<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
    let s = src.find(start).expect("window start anchor");
    let e = src[s..].find(end).expect("window end anchor") + s;
    &src[s..e]
}

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("anchor: {needle}"))
}

#[test]
fn lane7_wave47_sec_ai_kb_dedicated_roots_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let runtime = source_pins::read_anchor("init/src/runtime.rs");

    for needle in [
        "pub(crate) const CPTR_AI_CSPACE_ROOT: u64 = 87;",
        "pub(crate) const AI_POLICY_SLOT: u64 = 1;",
        "pub(crate) const CPTR_KB_CSPACE_ROOT: u64 = 94;",
        "pub(crate) const KB_NOTIF_SLOT: u64 = 1;",
        "pub(crate) const KB_IRQ_SLOT: u64 = 2;",
        "pub(crate) const KB_CON_NOTIF_SLOT: u64 = 3;",
    ] {
        assert_eq!(
            count(&runtime, needle),
            1,
            "root/local const: {needle} (wave47)"
        );
    }

    // AI: retype root < copy policy cap to local < configure(root) < start.
    let ai = window(
        &main,
        "fn validate_ai_daemon_and_telemetry() -> bool {",
        "fn validate_iomem() -> bool {",
    );
    assert!(
        idx(ai, "retype_cnode_into(CPTR_AI_CSPACE_ROOT, 6)")
            < idx(
                ai,
                "cnode_copy(CPTR_POLICY_CAP, CPTR_AI_CSPACE_ROOT, AI_POLICY_SLOT)"
            )
    );
    assert!(
        idx(
            ai,
            "cnode_copy(CPTR_POLICY_CAP, CPTR_AI_CSPACE_ROOT, AI_POLICY_SLOT)"
        ) < idx(ai, "CPTR_AI_CSPACE_ROOT,\n    );")
    );
    assert!(idx(ai, "CPTR_AI_CSPACE_ROOT,\n    );") < idx(ai, "tcb_start(CPTR_AI_TCB)"));
    assert_eq!(
        count(
            &main,
            "tcb_configure(CPTR_AI_TCB, ai_daemon_entry as *const () as u64, 0, 0, 0)"
        ),
        0,
        "AI zero-root configure spelling gone (wave47)"
    );

    // AI entry authority is exactly the local policy slot.
    let ai_entry = window(
        &main,
        "extern \"C\" fn ai_daemon_entry() -> ! {",
        "fn validate_ai_daemon_and_telemetry() -> bool {",
    );
    assert_eq!(
        count(ai_entry, "AI_POLICY_SLOT,"),
        2,
        "AI entry policy uses are local (wave47)"
    );
    assert_eq!(
        count(ai_entry, "CPTR_POLICY_CAP"),
        0,
        "AI entry never names init policy slot (wave47)"
    );

    // KB: retype root < copy notif/irq locals < configure(root) < start.
    let kb = window(
        &main,
        "fn validate_keyboard_driver() -> bool {",
        "fn cleanup_shmem_resources(",
    );
    assert!(
        idx(kb, "retype_cnode_into(CPTR_KB_CSPACE_ROOT, 6)")
            < idx(
                kb,
                "cnode_copy(CPTR_KB_NOTIF, CPTR_KB_CSPACE_ROOT, KB_NOTIF_SLOT)"
            )
    );
    assert!(
        idx(
            kb,
            "cnode_copy(CPTR_KB_IRQ, CPTR_KB_CSPACE_ROOT, KB_IRQ_SLOT)"
        ) < idx(kb, "CPTR_KB_CSPACE_ROOT,\n    );")
    );
    assert!(idx(kb, "CPTR_KB_CSPACE_ROOT,\n    );") < idx(kb, "tcb_start(CPTR_KB_TCB)"));

    // KB entry authority is exactly locals 1/2 (+ dynamic local 3).
    let kb_entry = window(
        &main,
        "extern \"C\" fn keyboard_driver_thread_entry() -> ! {",
        "const CPTR_PAGER_ENDPOINT",
    );
    assert_eq!(
        count(kb_entry, "sys_wait(KB_NOTIF_SLOT)"),
        1,
        "KB wait local (wave47)"
    );
    assert_eq!(
        count(kb_entry, "syscall(SYS_IRQ_ACK, KB_IRQ_SLOT,"),
        1,
        "KB ack local (wave47)"
    );
    assert_eq!(
        count(kb_entry, "CPTR_KB_NOTIF"),
        0,
        "KB entry never names init notif slot (wave47)"
    );
    assert_eq!(
        count(kb_entry, "CPTR_KB_IRQ"),
        0,
        "KB entry never names init irq slot (wave47)"
    );

    // Console signal cap is copied into KB root and stored as local 3,
    // never as the init slot number.
    assert_eq!(
        count(
            &main,
            "cnode_copy(CPTR_CON_NOTIF, CPTR_KB_CSPACE_ROOT, KB_CON_NOTIF_SLOT)"
        ),
        1,
        "console notif copied into KB root (wave47)"
    );
    assert_eq!(
        count(&main, "KB_SIGNAL_NOTIF.store(KB_CON_NOTIF_SLOT,"),
        1,
        "KB signal store is KB-local (wave47)"
    );
    assert_eq!(
        count(&main, "KB_SIGNAL_NOTIF.store(CPTR_CON_NOTIF,"),
        0,
        "KB signal store never init slot (wave47)"
    );
}

#[test]
fn lane7_wave47_sec_remaining_zero_sites_disposition_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");

    // Remaining zero-cspace TCBs are validation threads deleted in
    // their own validate_* scope (safe by construction).
    for tcb in [
        "CPTR_AUX_TCB_MANAGED",
        "CPTR_P7_FAST_TCB",
        "CPTR_P8_TEST_TCB",
        "CPTR_P5_TEST_TCB",
    ] {
        assert!(
            count(&main, &format!("tcb_delete({tcb})")) >= 1,
            "remaining zero-root TCB is deleted: {tcb} (wave47)"
        );
    }
    // AUX_TCB_TEST zero configure is the expected-refusal probe on a
    // running target; it must never take effect.
    assert!(
        main.contains(
            "tcb_configure(CPTR_AUX_TCB_TEST, 0x400000, 0x7000_0000_0000, 0, 0) != u64::MAX"
        ),
        "AUX test configure is refusal probe (wave47)"
    );
    assert!(
        main.contains("[init-tx] tcb configure accepted running target"),
        "AUX test configure refusal wording (wave47)"
    );

    // Long-lived threads are never deleted -- that is precisely why
    // AI/KB needed dedicated roots and the validation threads do not.
    assert_eq!(
        count(&main, "tcb_delete(CPTR_AI_TCB)"),
        0,
        "AI daemon long-lived (wave47)"
    );
    assert_eq!(
        count(&main, "tcb_delete(CPTR_KB_TCB)"),
        0,
        "KB driver long-lived (wave47)"
    );
}
