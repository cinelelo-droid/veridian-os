//! Lane 04 (linux-boot): host tests for the interactive guest-console
//! session machinery — the `~.` escape parser, the session-end
//! classifier, and the `SYS_GUEST_RUN` report pack. All three live in
//! `kernel/src/arch/x86_64/uart16550_com2.rs` (mounted by path in
//! `lib.rs`) deliberately: the backends (SVM `drain_console_com1`,
//! VMX `drain_console_com1_locked`) feed the parser byte-for-byte, so
//! what the tests prove about the state machine is what the operator's
//! keystrokes experience on real hardware.
//!
//! Coverage:
//!
//! * `GuestEscape::feed` — BOL tracking, the one-byte tilde lookahead,
//!   literal-tilde resolution, detach on `~.` only at line start, and
//!   the bounded emit contract (never more than 2 bytes out per feed).
//! * `classify_end_reason` — the shared SVM/VMX precedence:
//!   detach > poweroff > quiet > cap > fault.
//! * `pack_report` — the u64 wire layout the init `guest` verb decodes.
//! * An end-to-end parser→`Com2Uart` drive: escape bytes never reach
//!   the guest's RBR, real bytes do, and the drop counter accounts for
//!   a full ring.

use crate::uart16550_com2::*;

// ─── GuestEscape: sequence parsing ───────────────────────────────────

/// `~.` at beginning-of-line (initial state) detaches, emitting nothing.
#[test]
fn escape_tilde_dot_at_bol_detaches() {
    let mut esc = GuestEscape::new();
    let d1 = esc.feed(b'~');
    assert_eq!(d1.emit_len, 0);
    assert!(!d1.detach);
    let d2 = esc.feed(b'.');
    assert_eq!(d2.emit_len, 0);
    assert!(d2.detach);
}

/// `~.` mid-line is literal — only BOL tildes arm the escape.
#[test]
fn escape_tilde_dot_midline_is_literal() {
    let mut esc = GuestEscape::new();
    assert_eq!(esc.feed(b'x').emit_len, 1);
    let d1 = esc.feed(b'~');
    assert_eq!(&d1.emit[..d1.emit_len], b"~");
    let d2 = esc.feed(b'.');
    assert_eq!(&d2.emit[..d2.emit_len], b".");
    assert!(!d2.detach);
}

/// A pending `~` followed by a non-`.` byte emits the literal tilde
/// ahead of that byte (the escape is a 1-byte lookahead only).
#[test]
fn escape_pending_tilde_resolves_literal() {
    let mut esc = GuestEscape::new();
    esc.feed(b'~');
    let d = esc.feed(b'a');
    assert_eq!(&d.emit[..d.emit_len], b"~a");
    assert!(!d.detach);
}

/// `~~.` never detaches: the second tilde resolves the first as
/// literal, lands NOT at BOL, and the `.` is plain text. Guest sees
/// the verbatim bytes `~~.`.
#[test]
fn escape_double_tilde_is_literal() {
    let mut esc = GuestEscape::new();
    esc.feed(b'~');
    let d1 = esc.feed(b'~');
    assert_eq!(&d1.emit[..d1.emit_len], b"~~");
    let d2 = esc.feed(b'.');
    assert_eq!(&d2.emit[..d2.emit_len], b".");
    assert!(!d1.detach && !d2.detach);
}

/// A newline re-arms BOL, so `~\n~.` still detaches — the `~\n` first
/// forwards literally (tilde + byte), then the fresh-line `~.` bites.
#[test]
fn escape_rearms_after_newline() {
    let mut esc = GuestEscape::new();
    esc.feed(b'~');
    let d1 = esc.feed(b'\n');
    assert_eq!(&d1.emit[..d1.emit_len], b"~\n");
    esc.feed(b'~');
    let d2 = esc.feed(b'.');
    assert!(d2.detach);
}

/// `\r` is a line boundary too — terminals that CR-only still let the
/// operator detach on the next line.
#[test]
fn escape_rearms_after_carriage_return() {
    let mut esc = GuestEscape::new();
    esc.feed(b'x');
    esc.feed(b'\r');
    esc.feed(b'~');
    assert!(esc.feed(b'.').detach);
}

/// `.` alone at BOL is just a byte — the escape needs BOTH halves.
#[test]
fn escape_dot_alone_is_literal() {
    let mut esc = GuestEscape::new();
    let d = esc.feed(b'.');
    assert_eq!(&d.emit[..d.emit_len], b".");
    assert!(!d.detach);
}

/// A pending `~` held at end-of-input emits nothing until the next
/// feed resolves it — bounded lookahead, never speculation.
#[test]
fn escape_pending_tilde_is_bounded_lookahead() {
    let mut esc = GuestEscape::new();
    esc.feed(b'e');
    esc.feed(b'\n');
    let d = esc.feed(b'~');
    assert_eq!(d.emit_len, 0);
    assert!(!d.detach);
    // The pending tilde survives across an arbitrary gap and still
    // resolves on the next byte.
    let resolved = esc.feed(b'q');
    assert_eq!(&resolved.emit[..resolved.emit_len], b"~q");
}

/// Emit contract: no feed ever produces more than two bytes, and every
/// byte that *isn't* part of the `~.` escape reaches the guest —
/// counting through a full command round-trip.
#[test]
fn escape_emit_bound_and_stream_accounting() {
    let mut esc = GuestEscape::new();
    let input: &[u8] = b"echo hi\nuname -a\n~.\nmore";
    let mut forwarded = 0usize;
    let mut detached = false;
    for &b in input {
        let d = esc.feed(b);
        assert!(d.emit_len <= 2, "emit bound exceeded on byte {:#x}", b);
        forwarded += d.emit_len;
        detached |= d.detach;
    }
    assert!(detached);
    // `~.` consumed 2 input bytes and emitted 0; everything else is
    // verbatim (24 of the 26 bytes — `~.` itself is the only loss).
    assert_eq!(forwarded, input.len() - 2);
}

/// A fresh parser (what each launch constructs — the flag belongs to
/// the run state, the parser is a per-run object) starts at BOL, so
/// `~.` detaches even as the very first keystrokes of a session.
#[test]
fn escape_fresh_parser_starts_at_bol() {
    let mut esc = GuestEscape::default();
    esc.feed(b'~');
    assert!(esc.feed(b'.').detach);
}

// ─── classify_end_reason: SVM/VMX-shared precedence ─────────────────

/// Detach wins over everything — an operator `~.` is reported as
/// detach even if a bound also expired at the same boundary.
#[test]
fn classify_detach_wins() {
    assert_eq!(
        classify_end_reason(true, true, true, true, true),
        GUEST_RUN_END_DETACH
    );
}

/// Payload-done beats the bounds — a guest that powered off cleanly is
/// reported as poweroff even when its session cap also tripped.
#[test]
fn classify_poweroff_beats_bounds() {
    assert_eq!(
        classify_end_reason(false, true, true, true, true),
        GUEST_RUN_END_POWEROFF
    );
}

/// The quiet bound requires an armed session — an unarmed run that
/// stopped early is a fault, not a quiet exit.
#[test]
fn classify_quiet_requires_session() {
    assert_eq!(
        classify_end_reason(false, false, true, true, false),
        GUEST_RUN_END_QUIET
    );
    assert_eq!(
        classify_end_reason(false, false, false, true, false),
        GUEST_RUN_END_FAULT
    );
}

/// Cap and fault round out the order; nothing-left is the catch-all.
#[test]
fn classify_cap_then_fault() {
    assert_eq!(
        classify_end_reason(false, false, true, false, true),
        GUEST_RUN_END_CAP
    );
    assert_eq!(
        classify_end_reason(false, false, false, false, false),
        GUEST_RUN_END_FAULT
    );
}

// ─── pack_report: the u64 wire layout init decodes ───────────────────

/// Bit layout: reason[0:3] | detach[4] | resumed[5] | parked[6] |
/// tx[8:31] | rx_guest[32:55] | session_id[56:63].
#[test]
fn pack_report_bit_layout() {
    let report = pack_report(&GuestConsoleOutcome {
        end_reason: GUEST_RUN_END_CAP,
        detached: true,
        resumed: false,
        parked: false,
        session_id: 0,
        com2_tx: 0x12345,
        com2_rx_guest: 0x23456,
        com2_dropped: 7, // not packed — serial line carries it
    });
    assert_eq!(report & 0x7, GUEST_RUN_END_CAP);
    assert_ne!(report & 0x10, 0);
    assert_eq!((report >> 8) & 0x00FF_FFFF, 0x12345);
    assert_eq!((report >> 32) & 0x00FF_FFFF, 0x23456);
    // session_id 0 + drop counter do not leak into the pack.
    assert_eq!(report & (0xFF << 56), 0);
}

/// The lifecycle bits init reads to tell "resumed a park" from "fresh
/// boot" and "detached, parked" from "detached, stopped" — the whole
/// persistent-session UX hangs off these three bits.
#[test]
fn pack_report_lifecycle_bits() {
    // A resume that ended in a `~.` detach, re-parked: bits 4+5+6.
    let report = pack_report(&GuestConsoleOutcome {
        end_reason: GUEST_RUN_END_DETACH,
        detached: true,
        resumed: true,
        parked: true,
        session_id: 3,
        com2_tx: 0,
        com2_rx_guest: 0,
        com2_dropped: 0,
    });
    assert_eq!(report & 0x7, GUEST_RUN_END_DETACH);
    assert_ne!(report & 0x10, 0, "bit4 detached");
    assert_ne!(report & 0x20, 0, "bit5 resumed");
    assert_ne!(report & 0x40, 0, "bit6 parked");
    assert_eq!(report >> 56, 3, "session ordinal rides bits[56:63]");

    // A VMX `~.` detach: bit4 without bit6 — init must NOT promise a
    // resume ("detached — guest stopped").
    let report = pack_report(&GuestConsoleOutcome {
        end_reason: GUEST_RUN_END_DETACH,
        detached: true,
        resumed: false,
        parked: false,
        session_id: 2,
        com2_tx: 0,
        com2_rx_guest: 0,
        com2_dropped: 0,
    });
    assert_ne!(report & 0x10, 0);
    assert_eq!(report & 0x60, 0, "no resumed/parked on a dead guest");
    assert_eq!(report >> 56, 2);

    // session_id packs mod 256 — the byte field saturates, never
    // bleeds into rx.
    let report = pack_report(&GuestConsoleOutcome {
        session_id: 0x1FF,
        ..GuestConsoleOutcome::default()
    });
    assert_eq!(report >> 56, 0xFF);
    assert_eq!((report >> 32) & 0x00FF_FFFF, 0);
}

/// Counters saturate at the field width instead of wrapping — a long
/// session reports "at least 0xFF_FFFF" honestly.
#[test]
fn pack_report_saturates() {
    let report = pack_report(&GuestConsoleOutcome {
        end_reason: GUEST_RUN_END_DETACH,
        detached: true,
        resumed: false,
        parked: false,
        session_id: 0,
        com2_tx: u64::MAX,
        com2_rx_guest: u64::MAX,
        com2_dropped: 0,
    });
    assert_eq!((report >> 8) & 0x00FF_FFFF, 0x00FF_FFFF);
    assert_eq!((report >> 32) & 0x00FF_FFFF, 0x00FF_FFFF);
}

/// A zeroed outcome packs to a clean detach report — the early-return
/// paths (payload missing / entry fail) never fabricate counters.
#[test]
fn pack_report_default_is_detach() {
    let report = pack_report(&GuestConsoleOutcome::default());
    assert_eq!(report & 0x7, GUEST_RUN_END_DETACH);
    assert_eq!(report & 0x10, 0);
}

// ─── session_disposition: the SVM park/teardown decision ─────────────

/// `~.` detach is the ONLY end that parks — every other end state has
/// no live shell to return to, so it takes the §9.5 teardown.
#[test]
fn disposition_parks_only_on_detach() {
    assert_eq!(
        session_disposition(true, GUEST_RUN_END_DETACH),
        SessionDisposition::Park
    );
    // The belt-and-braces pair: a detach flag on a non-detach reason
    // can never park (a torn flag must not smuggle a park through).
    assert_eq!(
        session_disposition(true, GUEST_RUN_END_POWEROFF),
        SessionDisposition::Teardown
    );
    for reason in [
        GUEST_RUN_END_POWEROFF,
        GUEST_RUN_END_QUIET,
        GUEST_RUN_END_CAP,
        GUEST_RUN_END_FAULT,
    ] {
        assert_eq!(
            session_disposition(false, reason),
            SessionDisposition::Teardown,
            "reason {reason} must tear down"
        );
    }
}

// ─── attach_decision: what an ATTACH/FRESH op does with a park ───────

/// Resume wins over fresh boot iff a park exists and the op allows
/// it; FRESH always boots new and reports whether it must first
/// retire a live park.
#[test]
fn attach_decision_resume_vs_fresh() {
    // ATTACH + parked → resume, nothing to retire first.
    assert_eq!(
        attach_decision(GUEST_RUN_OP_ATTACH, true),
        (AttachDecision::Resume, false)
    );
    // ATTACH + no park → fresh boot.
    assert_eq!(
        attach_decision(GUEST_RUN_OP_ATTACH, false),
        (AttachDecision::FreshBoot, false)
    );
    // FRESH + parked → fresh boot AFTER tearing the park down.
    assert_eq!(
        attach_decision(GUEST_RUN_OP_FRESH, true),
        (AttachDecision::FreshBoot, true)
    );
    // FRESH + no park → plain fresh boot.
    assert_eq!(
        attach_decision(GUEST_RUN_OP_FRESH, false),
        (AttachDecision::FreshBoot, false)
    );
}

// ─── kill_outcome_code: the GUEST_KILL_* wire codes ──────────────────

/// The op=KILL return codes match the `GUEST_KILL_*` ABI constants —
/// they are NOT a session report and must never alias one: a kill
/// code ≤ 2 could decode as a bogus end-reason, so the verb's decode
/// path stays op-aware.
#[test]
fn kill_outcome_codes_match_abi() {
    assert_eq!(kill_outcome_code(GuestKillOutcome::NoParked), GUEST_KILL_NONE);
    assert_eq!(
        kill_outcome_code(GuestKillOutcome::TornDown),
        GUEST_KILL_TORN_DOWN
    );
    assert_eq!(
        kill_outcome_code(GuestKillOutcome::Quarantined),
        GUEST_KILL_QUARANTINED
    );
}

/// The op selectors the dispatch validates — pinned so the kernel's
/// RDI decode and init's verb mapping can never drift.
#[test]
fn guest_run_op_selectors_are_stable() {
    assert_eq!(GUEST_RUN_OP_ATTACH, 0);
    assert_eq!(GUEST_RUN_OP_KILL, 1);
    assert_eq!(GUEST_RUN_OP_FRESH, 2);
}

// ─── End-to-end: parser output → Com2Uart transport ring ─────────────

/// The session the backends implement: escape-parsed host bytes land in
/// the guest's transport ring; `~.` ends the feed and never reaches the
/// guest; the RBR consumption counter tallies real guest reads only.
#[test]
fn parser_feeds_com2_ring_guest_never_sees_escape() {
    let mut esc = GuestEscape::new();
    let mut uart = Com2Uart::new();
    let typed: &[u8] = b"echo hello\n~.";
    let mut detach = false;
    for &b in typed {
        let d = esc.feed(b);
        for &e in &d.emit[..d.emit_len] {
            uart.push_rx(e);
        }
        detach |= d.detach;
    }
    assert!(detach);
    // The guest consumed "echo hello\n" — `~.` never entered the ring.
    let mut got = Vec::new();
    while uart.read(5) & 0x01 != 0 {
        got.push(uart.read(0));
    }
    assert_eq!(got, b"echo hello\n");
    assert_eq!(uart.rx_bytes_guest, 11);
}

/// A full transport ring drops instead of corrupting — `push_rx`
/// refuses and `rx_dropped` accounts, which `GuestConsoleOutcome` then
/// reports in `com2_dropped`.
#[test]
fn com2_ring_full_drops_are_counted() {
    let mut uart = Com2Uart::new();
    let mut accepted = 0usize;
    // Capacity minus one fits (ring-full is head+1 == tail).
    for _ in 0..UART2_RX_CAPACITY + 16 {
        if uart.push_rx(b'x') {
            accepted += 1;
        }
    }
    assert_eq!(accepted, UART2_RX_CAPACITY - 1);
    assert_eq!(uart.rx_dropped, 17);
}

/// Register-file sanity the console path leans on: queued host bytes
/// set LSR.DR for the guest's read path, and a guest THR write reports
/// the byte for the backend's mirror.
#[test]
fn com2_register_semantics_for_console() {
    let mut uart = Com2Uart::new();
    uart.push_rx(b'a');
    assert_ne!(uart.read(5) & 0x01, 0, "LSR.DR must reflect the ring");
    let effect = uart.write(0, b'Z');
    assert_eq!(effect.tx_byte, Some(b'Z'));
}
