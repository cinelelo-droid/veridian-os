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
// ─── GuestExec: the `guest exec` scripted-session driver ─────────────
//
// The pure half of `GUEST_RUN_OP_EXEC`: script construction, the
// prompt gate, the `$?` marker scan, and the exec-aware disposition.
// What the tests pin is exactly what the SVM backend drives —
// `state.exec.pump(feed)` pushes into the same COM2 transport ring an
// operator's keystrokes reach, and `feed_tx` sees every guest TX byte.

/// Arming builds the injected script (`<cmd>` + newline + marker echo)
/// and the fresh-boot gate holds it until the shell prompt signature
/// appears on guest TX.
#[test]
fn exec_arm_builds_script_and_gates_on_prompt() {
    let mut ex = GuestExec::new();
    assert!(ex.arm(b"echo hi", true));
    assert!(ex.armed());
    assert!(!ex.is_done());
    assert_eq!(ex.pending(), 8 + GUEST_EXEC_SCRIPT_SUFFIX.len());
    let mut pushed = Vec::new();
    // No shell session armed yet → nothing injects (queued bytes would
    // be dropped by the guest's own ttyS1 FCR reset).
    assert_eq!(ex.pump(false, |b| { pushed.push(b); true }), 0);
    // Shell session armed but no prompt seen yet → still gated.
    assert_eq!(ex.pump(true, |b| { pushed.push(b); true }), 0);
    // Boot noise containing "# " without the cursor-query ESC must not
    // open the gate (only the real `~ # `+ESC signature counts).
    for &b in b"boot [ok] # text
" {
        ex.feed_tx(b);
    }
    assert_eq!(ex.pump(true, |b| { pushed.push(b); true }), 0);
    // The busybox prompt signature unlocks injection.
    for &b in b"~ # [6n" {
        ex.feed_tx(b);
    }
    let n = ex.pump(true, |b| { pushed.push(b); true });
    assert!(n > 0);
    assert!(pushed.starts_with(b"echo hi
"));
}

/// A resumed post-shell session skips the prompt gate — the shell is
/// provably already reading, so the script types in immediately like
/// operator type-ahead.
#[test]
fn exec_armed_resumed_session_injects_immediately() {
    let mut ex = GuestExec::new();
    assert!(ex.arm(b"uname -a", false));
    let mut pushed = Vec::new();
    let n = ex.pump(true, |b| { pushed.push(b); true });
    assert_eq!(n as usize, 8 + GUEST_EXEC_SCRIPT_SUFFIX.len());
    assert_eq!(pushed, b"uname -a
echo __VGX_$?__
");
    assert_eq!(ex.pending(), 0);
    // A second pump pushes nothing — the script is fully out.
    assert_eq!(ex.pump(true, |b| { pushed.push(b); true }), 0);
}

/// Argument hygiene mirrors the syscall-layer `SYS_ERR_GUEST_ARG`
/// refusal: empty, over-cap, or CR/LF-bearing lines never arm. A line
/// exactly at the cap does.
#[test]
fn exec_arm_rejects_bad_lines() {
    let mut ex = GuestExec::new();
    assert!(!ex.arm(b"", true));
    assert!(!ex.arm(&vec![b'x'; GUEST_EXEC_CMD_MAX + 1], true));
    // A newline would split the injection into two guest command lines
    // and detach the marker's `$?` from the first command's status.
    assert!(!ex.arm(b"echo a
echo b", true));
    assert!(!ex.arm(b"echo a", true));
    assert!(!ex.armed());
    assert!(ex.arm(&vec![b'x'; GUEST_EXEC_CMD_MAX], true));
    assert_eq!(ex.pending(), GUEST_EXEC_SCRIPT_MAX);
}

/// The completion marker must come back with real digits — the tty
/// echo of `echo __VGX_$?__` carries the LITERAL `$?` text, and a
/// scanner that completed on it would report a result for a command
/// that never ran.
#[test]
fn exec_marker_scan_rejects_own_echo() {
    let mut ex = GuestExec::new();
    assert!(ex.arm(b"true", false));
    let mut pushed = Vec::new();
    ex.pump(true, |b| { pushed.push(b); true });
    // The guest tty echoes the whole injected script verbatim —
    // `__VGX_$?__` text included. Feeding the echo must not finish.
    let echo = pushed.clone();
    for &b in &echo {
        ex.feed_tx(b);
    }
    assert!(!ex.is_done(), "echo of the marker line must not complete");
}

/// A real marker completes the run and carries the guest's `$?` — the
/// full transcript shape: command echo, command output, the literal
/// marker-line echo, then the shell's real `__VGX_<status>__`.
#[test]
fn exec_marker_scan_decodes_status() {
    let mut ex = GuestExec::new();
    assert!(ex.arm(b"false", false));
    let mut pushed = Vec::new();
    ex.pump(true, |b| { pushed.push(b); true });
    let mut tx = pushed.clone(); // tty echo of the whole script
    tx.extend_from_slice(b"command not found
");
    tx.extend_from_slice(b"__VGX_$?__
"); // marker-echo text again
    tx.extend_from_slice(b"__VGX_127__
"); // the real marker
    for &b in &tx {
        ex.feed_tx(b);
    }
    assert!(ex.is_done());
    assert_eq!(ex.exit_code(), 127);
}

/// A marker prefix with zero digits (`__VGX___`) is not a marker —
/// only `<digits>` between the underscores completes.
#[test]
fn exec_marker_requires_at_least_one_digit() {
    let mut ex = GuestExec::new();
    assert!(ex.arm(b"true", false));
    let mut pushed = Vec::new();
    ex.pump(true, |b| { pushed.push(b); true });
    for &b in b"noise __VGX___ more
" {
        ex.feed_tx(b);
    }
    assert!(!ex.is_done());
    for &b in b"__VGX_7__" {
        ex.feed_tx(b);
    }
    assert!(ex.is_done());
    assert_eq!(ex.exit_code(), 7);
}

/// Marker bytes arriving before the script is fully injected are
/// ignored — at that point the only `__VGX_` in the stream is the tail
/// echo of the marker line still queued to send.
#[test]
fn exec_marker_ignored_until_script_fully_injected() {
    let mut ex = GuestExec::new();
    assert!(ex.arm(b"echo hi", false));
    let mut pushed = Vec::new();
    // Push only the first 5 script bytes — a full ring mid-script.
    ex.pump(true, |b| {
        if pushed.len() < 5 {
            pushed.push(b);
            true
        } else {
            false
        }
    });
    assert_eq!(pushed.len(), 5);
    for &b in b"__VGX_0__" {
        ex.feed_tx(b);
    }
    assert!(!ex.is_done(), "pre-inject marker echo must not complete");
    // Finish injecting, then the real marker completes.
    ex.pump(true, |b| {
        pushed.push(b);
        true
    });
    for &b in b"__VGX_0__" {
        ex.feed_tx(b);
    }
    assert!(ex.is_done());
    assert_eq!(ex.exit_code(), 0);
}

/// `$?` is a byte by shell semantics — a multi-digit status saturates
/// rather than wrapping.
#[test]
fn exec_marker_status_saturates_u8() {
    let mut ex = GuestExec::new();
    assert!(ex.arm(b"true", false));
    let mut pushed = Vec::new();
    ex.pump(true, |b| { pushed.push(b); true });
    for &b in b"__VGX_999__" {
        ex.feed_tx(b);
    }
    assert!(ex.is_done());
    assert_eq!(ex.exit_code(), 255);
}

/// The push bound per pump call matches the host drains' 64-byte
/// budget — a max-length script takes several pumps, never one giant
/// write that could starve the exit loop.
#[test]
fn exec_pump_respects_push_budget() {
    let mut ex = GuestExec::new();
    assert!(ex.arm(&vec![b'x'; GUEST_EXEC_CMD_MAX], false));
    let mut pushed = Vec::new();
    let n = ex.pump(true, |b| { pushed.push(b); true });
    assert_eq!(n, GUEST_EXEC_PUSH_BUDGET);
    assert_eq!(pushed.len(), GUEST_EXEC_PUSH_BUDGET as usize);
    // Drain the rest — the full script lands byte-exact.
    while ex.pending() > 0 {
        ex.pump(true, |b| { pushed.push(b); true });
    }
    assert_eq!(pushed.len(), GUEST_EXEC_SCRIPT_MAX);
    assert!(pushed.ends_with(GUEST_EXEC_SCRIPT_SUFFIX));
}

/// `disarm` freezes the driver mid-stream: nothing else pushes, and a
/// marker byte stream can't complete it — a stale script must never
/// splice into a later run.
#[test]
fn exec_disarm_freezes_driver() {
    let mut ex = GuestExec::new();
    assert!(ex.arm(b"echo hi", false));
    let mut pushed = Vec::new();
    ex.pump(true, |b| { pushed.push(b); pushed.len() < 5 });
    ex.disarm();
    assert!(!ex.armed());
    assert_eq!(ex.pump(true, |b| { pushed.push(b); true }), 0);
    for &b in b"__VGX_0__" {
        ex.feed_tx(b);
    }
    assert!(!ex.is_done());
}

/// `pack_report` repurposes bits [8:31] on an EXEC end: [8:15] = guest
/// exit status, [16:31] = COM2 TX saturated at 0xFFFF.
#[test]
fn pack_report_exec_splits_tx_field() {
    let outcome = GuestConsoleOutcome {
        end_reason: GUEST_RUN_END_EXEC,
        detached: false,
        resumed: true,
        parked: true,
        session_id: 7,
        com2_tx: 0x1234_5678,
        com2_rx_guest: 0x42,
        com2_dropped: 0,
        exec_exit_code: 42,
    };
    let r = pack_report(&outcome);
    assert_eq!(r & 0x7, GUEST_RUN_END_EXEC);
    assert_eq!((r >> 4) & 1, 0);
    assert_eq!((r >> 5) & 1, 1);
    assert_eq!((r >> 6) & 1, 1);
    assert_eq!((r >> 8) & 0xFF, 42, "guest exit status at bits[8:15]");
    assert_eq!((r >> 16) & 0xFFFF, 0xFFFF, "tx field saturates at 0xFFFF");
    assert_eq!((r >> 32) & 0x00FF_FFFF, 0x42);
    assert_eq!((r >> 56) & 0xFF, 7);
}

/// A non-EXEC end keeps the whole 24-bit TX counter — the status byte
/// must not carve out of it.
#[test]
fn pack_report_non_exec_keeps_full_tx_field() {
    let outcome = GuestConsoleOutcome {
        end_reason: GUEST_RUN_END_DETACH,
        detached: true,
        resumed: false,
        parked: true,
        session_id: 3,
        com2_tx: 0x0001_2345,
        com2_rx_guest: 9,
        com2_dropped: 0,
        exec_exit_code: 0xEE, // stale — must not leak into a non-EXEC pack
    };
    let r = pack_report(&outcome);
    assert_eq!((r >> 8) & 0x00FF_FFFF, 0x0001_2345);
}

/// Exec-aware disposition: armed execs park on every end that left a
/// live resumable shell; unarmed runs keep the exact
/// `session_disposition` semantics.
#[test]
fn disposition_exec_parks_completed_and_abortable_runs() {
    use SessionDisposition::*;
    for reason in [
        GUEST_RUN_END_DETACH,
        GUEST_RUN_END_POWEROFF,
        GUEST_RUN_END_QUIET,
        GUEST_RUN_END_CAP,
        GUEST_RUN_END_FAULT,
        GUEST_RUN_END_EXEC,
    ] {
        assert_eq!(
            session_disposition_exec(false, false, reason, true),
            session_disposition(false, reason),
            "unarmed exec must not widen disposition for reason {reason}"
        );
    }
    // Armed exec: completion parks; quiet/cap park iff the shell armed;
    // poweroff/fault always tear down.
    assert_eq!(
        session_disposition_exec(true, false, GUEST_RUN_END_EXEC, true),
        Park
    );
    assert_eq!(
        session_disposition_exec(true, false, GUEST_RUN_END_EXEC, false),
        Park
    );
    assert_eq!(
        session_disposition_exec(true, false, GUEST_RUN_END_QUIET, true),
        Park
    );
    assert_eq!(
        session_disposition_exec(true, false, GUEST_RUN_END_CAP, true),
        Park
    );
    assert_eq!(
        session_disposition_exec(true, false, GUEST_RUN_END_QUIET, false),
        Teardown,
        "a quiet exec that never reached the shell has nothing to park"
    );
    assert_eq!(
        session_disposition_exec(true, false, GUEST_RUN_END_POWEROFF, true),
        Teardown
    );
    assert_eq!(
        session_disposition_exec(true, false, GUEST_RUN_END_FAULT, true),
        Teardown
    );
    // A `~.` abort mid-exec parks regardless (the shell may still be
    // running the command — the marker can even land on reattach).
    assert_eq!(
        session_disposition_exec(true, true, GUEST_RUN_END_DETACH, false),
        Park
    );
}

/// The EXEC op/end/arg values slot into the published numbering —
/// pinned so the op table can never drift.
#[test]
fn guest_exec_abi_values_are_stable() {
    assert_eq!(GUEST_RUN_OP_EXEC, 3);
    assert_eq!(GUEST_RUN_END_EXEC, 5);
    assert_eq!(GUEST_EXEC_CMD_MAX, 240);
    assert_eq!(GUEST_EXEC_MARKER, b"__VGX_");
}

