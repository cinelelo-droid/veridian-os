//! Lane 1 Wave-4 host regression tests: shell line-editing + history model.
//!
//! The shared model in `init/src/shell_lineedit.rs` is exercised here by
//! path, so the future guest reader and these tests pin the same keystroke
//! semantics: every key in the contract, escape-sequence framing (whole,
//! split and partial CSI), cursor invariants after every byte, history
//! boundaries (exact capacity + overflow), and one scripted session.

use super::init_shell_lineedit::{HISTORY_CAP, KeyEvent, KeyRoute, LINE_MAX, LineEditor};

const UP: &[u8] = b"\x1b[A";
const DOWN: &[u8] = b"\x1b[B";
const RIGHT: &[u8] = b"\x1b[C";
const LEFT: &[u8] = b"\x1b[D";

fn typed(ed: &mut LineEditor, s: &[u8]) {
    let ev = ed.feed(s);
    assert!(!ev.submitted && !ev.aborted && !ev.clear_screen);
    assert!(ed.check_invariant());
}

fn submit(ed: &mut LineEditor) -> Vec<u8> {
    let ev = ed.feed(b"\n");
    assert!(ev.submitted);
    assert!(ed.check_invariant());
    ed.submitted().unwrap_or(&[]).to_vec()
}

#[test]
fn printable_appends_and_echoes_bytes() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"echo hi");
    assert_eq!(ed.line(), b"echo hi");
    assert_eq!(ed.cursor(), 7);
}

#[test]
fn backspace_deletes_before_cursor_and_empty_is_safe() {
    let mut ed = LineEditor::new();
    // Empty-safe: no-op, no flags.
    let ev = ed.feed_byte(0x08);
    assert!(!ev.line_changed && !ev.submitted && !ev.aborted);
    assert_eq!(ed.line(), b"");
    let ev = ed.feed_byte(0x7F);
    assert!(!ev.line_changed);
    typed(&mut ed, b"abc");
    let ev = ed.feed_byte(0x08);
    assert!(ev.line_changed);
    assert_eq!(ed.line(), b"ab");
    assert_eq!(ed.cursor(), 2);
    // Backspace mid-line deletes before cursor.
    ed.feed(LEFT);
    ed.feed_byte(0x08);
    assert_eq!(ed.line(), b"b");
    assert_eq!(ed.cursor(), 0);
    assert!(ed.check_invariant());
}

#[test]
fn ctrl_c_clears_line_and_reports_abort_without_history() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"half-typed");
    let ev = ed.feed_byte(0x03);
    assert!(ev.aborted);
    assert_eq!(ed.line(), b"");
    assert_eq!(ed.cursor(), 0);
    // Abort never commits: history stays empty.
    assert_eq!(ed.history_len(), 0);
    // Abort on an empty line still reports the flag.
    let ev = ed.feed_byte(0x03);
    assert!(ev.aborted);
    assert!(ed.check_invariant());
}

#[test]
fn ctrl_l_reports_clear_screen_and_preserves_line() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"keep me");
    let ev = ed.feed_byte(0x0C);
    assert!(ev.clear_screen);
    assert!(!ev.submitted && !ev.aborted);
    assert_eq!(ed.line(), b"keep me");
    assert_eq!(ed.cursor(), 7);
    assert!(ed.check_invariant());
}

#[test]
fn ctrl_a_and_ctrl_e_jump_to_start_and_end() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"abcdef");
    let ev = ed.feed_byte(0x01);
    assert!(ev.line_changed);
    assert_eq!(ed.cursor(), 0);
    // Typing at start inserts (not just appends).
    ed.feed_byte(b'X');
    assert_eq!(ed.line(), b"Xabcdef");
    let ev = ed.feed_byte(0x05);
    assert!(ev.line_changed);
    assert_eq!(ed.cursor(), ed.len());
    ed.feed_byte(b'Y');
    assert_eq!(ed.line(), b"XabcdefY");
    assert!(ed.check_invariant());
}

#[test]
fn arrows_move_cursor_and_clamp_at_ends() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"ab");
    // Right at end: no-op.
    let ev = ed.feed(RIGHT);
    assert!(!ev.line_changed);
    assert_eq!(ed.cursor(), 2);
    ed.feed(LEFT);
    ed.feed(LEFT);
    assert_eq!(ed.cursor(), 0);
    // Left at 0: no-op.
    let ev = ed.feed(LEFT);
    assert!(!ev.line_changed);
    assert_eq!(ed.cursor(), 0);
    // Insert mid-line.
    ed.feed(RIGHT);
    ed.feed_byte(b'X');
    assert_eq!(ed.line(), b"aXb");
    assert!(ed.check_invariant());
}

#[test]
fn csi_with_numeric_params_still_dispatches() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"ab");
    // `ESC [ 1 D` is Left with an explicit parameter.
    let ev = ed.feed(b"\x1b[1D");
    assert!(ev.line_changed);
    assert_eq!(ed.cursor(), 1);
    assert_eq!(ed.line(), b"ab");
    assert!(ed.check_invariant());
}

#[test]
fn unknown_csi_final_is_ignored_without_buffer_pollution() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"ab");
    let ev = ed.feed(b"\x1b[Z");
    assert!(!ev.line_changed && !ev.submitted);
    assert_eq!(ed.line(), b"ab");
    assert_eq!(ed.cursor(), 2);
    assert!(!ed.has_pending_escape());
}

#[test]
fn lone_esc_plus_plain_byte_drops_esc_and_takes_byte() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"a");
    let ev = ed.feed(b"\x1bx");
    assert!(ev.line_changed);
    assert_eq!(ed.line(), b"ax");
    assert!(!ed.has_pending_escape());
    assert!(ed.check_invariant());
}

#[test]
fn csi_split_across_feeds_dispatches_once_with_no_partial_bytes() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"abcd");
    // Feed ESC [ D one byte at a time: nothing leaks into the buffer.
    let ev = ed.feed_byte(0x1B);
    assert!(!ev.line_changed);
    assert!(ed.has_pending_escape());
    assert_eq!(ed.line(), b"abcd");
    let ev = ed.feed_byte(b'[');
    assert!(!ev.line_changed);
    assert!(ed.has_pending_escape());
    assert_eq!(ed.line(), b"abcd");
    // No 0x1B / 0x5B framing bytes ever appear in the buffer.
    assert_eq!(ed.line(), b"abcd");
    assert!(!ed.line().contains(&0x1B));
    let ev = ed.feed_byte(b'D');
    assert!(ev.line_changed);
    assert!(!ed.has_pending_escape());
    assert_eq!(ed.line(), b"abcd");
    assert_eq!(ed.cursor(), 3);
    assert!(ed.check_invariant());
}

#[test]
fn partial_csi_then_ctrl_c_aborts_sequence_and_clears() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"abc");
    ed.feed_byte(0x1B);
    ed.feed_byte(b'[');
    assert!(ed.has_pending_escape());
    // A control byte aborts the pending CSI and is processed fresh.
    let ev = ed.feed_byte(0x03);
    assert!(ev.aborted);
    assert!(!ed.has_pending_escape());
    assert_eq!(ed.line(), b"");
    assert!(ed.check_invariant());
}

#[test]
fn csi_high_byte_aborts_sequence_without_trapping_editor() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"ab");
    // A stray high byte inside a CSI aborts the sequence (swallowed,
    // like DEL) instead of leaving the editor stuck in CSI state.
    let ev = ed.feed(b"\x1b[\x80");
    assert!(!ev.line_changed);
    assert!(!ed.has_pending_escape());
    assert_eq!(ed.line(), b"ab");
    // The next printable byte is ordinary input, not a CSI final byte.
    typed(&mut ed, b"X");
    assert_eq!(ed.line(), b"abX");
    assert!(ed.check_invariant());
}

#[test]
fn csi_high_byte_then_arrow_byte_is_not_spurious_history_recall() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"old");
    assert_eq!(submit(&mut ed), b"old");
    typed(&mut ed, b"ab");
    // ESC [ 0xFF 'A': the high byte aborts, so 'A' inserts literally
    // instead of dispatching Up and recalling "old".
    let ev = ed.feed(b"\x1b[\xffA");
    assert!(ev.line_changed);
    assert_eq!(ed.line(), b"abA");
    assert!(!ed.has_pending_escape());
    assert!(ed.check_invariant());
}

#[test]
fn cursor_invariant_holds_after_every_key_of_a_mixed_stream() {
    let mut ed = LineEditor::new();
    // Mixed stream: printables, controls, arrows, history, partial CSI.
    let stream: &[u8] = b"hello\x1b[D\x1b[D\x08XY\x01\x05\x03abc\x1b[A\x1b[B\x0c\n";
    for &b in stream {
        ed.feed_byte(b);
        assert!(
            ed.check_invariant(),
            "invariant after byte 0x{b:02x}: cursor={} len={}",
            ed.cursor(),
            ed.len()
        );
        assert!(!ed.line().contains(&0x1B));
    }
    // The trailing Enter submitted "abc" (Ctrl-C cleared "helloXY" first).
    assert_eq!(ed.submitted().unwrap_or(&[]), b"abc");
}

#[test]
fn empty_history_up_down_are_noops() {
    let mut ed = LineEditor::new();
    let ev = ed.feed(UP);
    assert!(!ev.line_changed);
    assert_eq!(ed.line(), b"");
    let ev = ed.feed(DOWN);
    assert!(!ev.line_changed);
    assert_eq!(ed.line(), b"");
    // Also from a non-empty uncommitted line.
    typed(&mut ed, b"draft");
    let ev = ed.feed(UP);
    assert!(!ev.line_changed);
    assert_eq!(ed.line(), b"draft");
}

#[test]
fn up_down_recall_and_down_past_newest_restores_draft() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"first");
    submit(&mut ed);
    typed(&mut ed, b"second");
    submit(&mut ed);
    assert_eq!(ed.history_len(), 2);
    // Recall newest, then older.
    let ev = ed.feed(UP);
    assert!(ev.line_changed);
    assert_eq!(ed.line(), b"second");
    ed.feed(UP);
    assert_eq!(ed.line(), b"first");
    // Up at oldest: no-op, stays.
    let ev = ed.feed(UP);
    assert!(!ev.line_changed);
    assert_eq!(ed.line(), b"first");
    // Down walks forward, then past newest restores the empty draft.
    ed.feed(DOWN);
    assert_eq!(ed.line(), b"second");
    let ev = ed.feed(DOWN);
    assert!(ev.line_changed);
    assert_eq!(ed.line(), b"");
    // Down while not browsing: no-op.
    let ev = ed.feed(DOWN);
    assert!(!ev.line_changed);
    // Draft text is restored, not lost.
    typed(&mut ed, b"draft");
    ed.feed(UP);
    assert_eq!(ed.line(), b"second");
    ed.feed(DOWN);
    assert_eq!(ed.line(), b"draft");
    assert!(ed.check_invariant());
}

#[test]
fn recall_then_edit_commits_edited_line_and_preserves_original() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"original");
    submit(&mut ed);
    ed.feed(UP);
    assert_eq!(ed.line(), b"original");
    assert!(ed.is_browsing());
    // Edit the recalled line: "!": detached, original untouched.
    ed.feed_byte(b'!');
    assert!(!ed.is_browsing());
    assert_eq!(ed.line(), b"original!");
    let out = submit(&mut ed);
    assert_eq!(out, b"original!");
    assert_eq!(ed.history_len(), 2);
    assert_eq!(ed.history_entry(0).unwrap(), b"original");
    assert_eq!(ed.history_entry(1).unwrap(), b"original!");
}

#[test]
fn history_holds_exactly_capacity_then_overflow_drops_oldest() {
    let mut ed = LineEditor::new();
    for i in 0..HISTORY_CAP {
        let cmd = format!("cmd{i:02}");
        typed(&mut ed, cmd.as_bytes());
        let out = submit(&mut ed);
        assert_eq!(out, cmd.as_bytes());
    }
    assert_eq!(ed.history_len(), HISTORY_CAP);
    assert_eq!(ed.history_entry(0).unwrap(), b"cmd00");
    assert_eq!(ed.history_entry(HISTORY_CAP - 1).unwrap(), b"cmd15");
    // One more submit overflows: oldest ("cmd00") drops.
    typed(&mut ed, b"cmd16");
    submit(&mut ed);
    assert_eq!(ed.history_len(), HISTORY_CAP);
    assert_eq!(ed.history_entry(0).unwrap(), b"cmd01");
    assert_eq!(ed.history_entry(HISTORY_CAP - 1).unwrap(), b"cmd16");
    // Full walk-back reaches exactly the surviving entries.
    for expect in (1..=16).rev() {
        let want = format!("cmd{expect:02}");
        let ev = ed.feed(UP);
        assert!(ev.line_changed);
        assert_eq!(ed.line(), want.as_bytes());
    }
    let ev = ed.feed(UP);
    assert!(!ev.line_changed);
    assert!(ed.check_invariant());
}

#[test]
fn empty_submit_and_abort_never_enter_history() {
    let mut ed = LineEditor::new();
    let ev = ed.feed(b"\n");
    assert!(ev.submitted);
    assert_eq!(ed.history_len(), 0);
    typed(&mut ed, b"nope");
    ed.feed_byte(0x03);
    assert_eq!(ed.history_len(), 0);
    typed(&mut ed, b"kept");
    submit(&mut ed);
    assert_eq!(ed.history_len(), 1);
    assert_eq!(ed.history_entry(0).unwrap(), b"kept");
}

#[test]
fn line_caps_at_128_bytes_and_backspace_recovers() {
    let mut ed = LineEditor::new();
    for _ in 0..LINE_MAX + 20 {
        ed.feed_byte(b'a');
        assert!(ed.check_invariant());
    }
    assert_eq!(ed.len(), LINE_MAX);
    // Extra input is a no-op.
    let ev = ed.feed_byte(b'b');
    assert!(!ev.line_changed);
    assert_eq!(ed.len(), LINE_MAX);
    ed.feed_byte(0x08);
    assert_eq!(ed.len(), LINE_MAX - 1);
    ed.feed_byte(b'b');
    assert_eq!(ed.len(), LINE_MAX);
    assert_eq!(&ed.line()[LINE_MAX - 1..], b"b");
}

#[test]
fn scripted_session_type_edit_recall_submit_yields_exact_bytes() {
    let mut ed = LineEditor::new();
    // Type "helo", fix with Left + Backspace + "l" -> "helo" => "hello".
    typed(&mut ed, b"helo");
    ed.feed(LEFT);
    ed.feed(LEFT);
    ed.feed_byte(0x08);
    assert_eq!(ed.line(), b"hlo");
    ed.feed_byte(b'e');
    // Cursor was mid-line: insert yields "hello"? trace: "helo", left,left
    // -> cursor 2 ("he|lo"), backspace deletes 'e' -> "hlo" cursor 1,
    // insert 'e' -> "helo" cursor 2. Re-home to end and finish the word.
    assert_eq!(ed.line(), b"helo");
    ed.feed_byte(0x05); // Ctrl-E to end
    typed(&mut ed, b" world");
    assert_eq!(ed.line(), b"helo world");
    // Fix the typo: Home, Right x2... simpler: recall path instead —
    // submit as-is, then recall, repair to "hello world", resubmit.
    let out = submit(&mut ed);
    assert_eq!(out, b"helo world");
    ed.feed(UP);
    assert_eq!(ed.line(), b"helo world");
    // Navigate: Ctrl-A, Right x3 (after "hel"), insert 'l' => "hello world".
    ed.feed_byte(0x01);
    ed.feed(RIGHT);
    ed.feed(RIGHT);
    ed.feed(RIGHT);
    ed.feed_byte(b'l');
    assert_eq!(ed.line(), b"hello world");
    let out = submit(&mut ed);
    assert_eq!(out, b"hello world");
    // Original preserved alongside the edited commit.
    assert_eq!(ed.history_len(), 2);
    assert_eq!(ed.history_entry(0).unwrap(), b"helo world");
    assert_eq!(ed.history_entry(1).unwrap(), b"hello world");
}

// --- Guest wiring: `route_byte` is the exact code `shell_main` calls. ---

fn routed_typed(ed: &mut LineEditor, s: &[u8]) {
    for &b in s {
        match ed.route_byte(b) {
            KeyRoute::Editor(ev) => {
                assert!(!ev.submitted && !ev.aborted && !ev.clear_screen);
            }
            other => panic!("byte 0x{b:02x} routed to {other:?}, want Editor"),
        }
        assert!(ed.check_invariant());
    }
}

fn routed_submit(ed: &mut LineEditor) -> Vec<u8> {
    match ed.route_byte(b'\n') {
        KeyRoute::Editor(KeyEvent {
            submitted: true, ..
        }) => {}
        other => panic!("Enter routed to {other:?}, want Editor(submitted)"),
    }
    assert!(ed.check_invariant());
    ed.submitted().unwrap_or(&[]).to_vec()
}

#[test]
fn routed_keys_recall_history_and_resubmit() {
    let mut ed = LineEditor::new();
    routed_typed(&mut ed, b"first");
    assert_eq!(routed_submit(&mut ed), b"first");
    routed_typed(&mut ed, b"second");
    assert_eq!(routed_submit(&mut ed), b"second");
    // Up arrow through the wiring recalls the newest entry.
    for &b in UP {
        assert!(matches!(ed.route_byte(b), KeyRoute::Editor(_)));
    }
    assert_eq!(ed.line(), b"second");
    assert!(ed.is_browsing());
    // Down past newest restores the (empty) draft, still editor-owned.
    for &b in DOWN {
        assert!(matches!(ed.route_byte(b), KeyRoute::Editor(_)));
    }
    assert_eq!(ed.line(), b"");
    assert_eq!(routed_submit(&mut ed), b"");
    assert_eq!(ed.history_len(), 2);
}

#[test]
fn routed_fallback_appends_ground_declined_bytes_like_legacy() {
    let mut ed = LineEditor::new();
    routed_typed(&mut ed, b"ab");
    // Tab (0x09) and a ground high byte are declined by the model; the
    // pre-editor guest stored and echoed them. Cursor does not move.
    assert_eq!(ed.route_byte(0x09), KeyRoute::FallbackAppended);
    assert_eq!(ed.line(), b"ab\t");
    assert_eq!(ed.cursor(), 2);
    assert_eq!(ed.route_byte(0x80), KeyRoute::FallbackAppended);
    assert_eq!(ed.line(), b"ab\t\x80");
    assert_eq!(ed.cursor(), 2);
    // Fallback bytes are part of the submitted line, as legacy stored them.
    assert_eq!(routed_submit(&mut ed), b"ab\t\x80");
    assert!(ed.check_invariant());
}

#[test]
fn routed_fallback_full_line_drops_declined_byte() {
    let mut ed = LineEditor::new();
    for _ in 0..LINE_MAX {
        ed.feed_byte(b'a');
    }
    assert_eq!(ed.len(), LINE_MAX);
    // Declined byte at full line: legacy dropped it (no store, no echo).
    assert_eq!(ed.route_byte(0x09), KeyRoute::FallbackFull);
    assert_eq!(ed.len(), LINE_MAX);
    // A printable at full line is editor-owned (handled), not fallback.
    assert!(matches!(ed.route_byte(b'b'), KeyRoute::Editor(_)));
    assert_eq!(ed.len(), LINE_MAX);
    assert!(ed.check_invariant());
}

#[test]
fn routed_csi_high_byte_abort_never_falls_back_wave3() {
    let mut ed = LineEditor::new();
    routed_typed(&mut ed, b"old");
    assert_eq!(routed_submit(&mut ed), b"old");
    routed_typed(&mut ed, b"ab");
    // ESC [ 0xFF 'A' through the wiring: every byte is editor-owned, the
    // high byte aborts the CSI, and 'A' inserts literally instead of
    // dispatching Up (which would recall "old").
    for &b in b"\x1b[\xffA" {
        assert!(
            matches!(ed.route_byte(b), KeyRoute::Editor(_)),
            "byte 0x{b:02x} must not fall back"
        );
    }
    assert_eq!(ed.line(), b"abA");
    assert!(!ed.line().contains(&0xFF));
    assert!(!ed.has_pending_escape());
    assert!(ed.check_invariant());
}

#[test]
fn routed_partial_csi_bytes_are_editor_owned_not_fallback() {
    let mut ed = LineEditor::new();
    routed_typed(&mut ed, b"abcd");
    // ESC, '[', and a numeric parameter byte: no flags, no fallback, no
    // bytes leaked into the line; the final 'D' moves the cursor.
    for &b in b"\x1b[1" {
        match ed.route_byte(b) {
            KeyRoute::Editor(ev) => assert!(!ev.line_changed && !ev.submitted),
            other => panic!("partial CSI byte 0x{b:02x} routed to {other:?}"),
        }
        assert!(ed.has_pending_escape());
        assert_eq!(ed.line(), b"abcd");
    }
    assert!(matches!(ed.route_byte(b'D'), KeyRoute::Editor(_)));
    assert_eq!(ed.cursor(), 3);
    assert_eq!(ed.line(), b"abcd");
}

#[test]
fn routed_boundary_noops_are_editor_owned_not_legacy_fallback() {
    let mut ed = LineEditor::new();
    routed_typed(&mut ed, b"ab");
    // Ctrl-A home, then backspace at cursor 0: editor no-op. The legacy
    // reader would have popped the tail byte; the wiring must not.
    assert!(matches!(
        ed.route_byte(0x01),
        KeyRoute::Editor(KeyEvent {
            line_changed: true,
            ..
        })
    ));
    assert_eq!(
        ed.route_byte(0x08),
        KeyRoute::Editor(KeyEvent {
            line_changed: false,
            submitted: false,
            aborted: false,
            clear_screen: false,
        })
    );
    assert_eq!(ed.line(), b"ab");
    // Ctrl-E at end is likewise editor-owned with no event.
    ed.route_byte(0x05);
    assert!(matches!(ed.route_byte(0x05), KeyRoute::Editor(_)));
    assert_eq!(ed.line(), b"ab");
    assert!(ed.check_invariant());
}

#[test]
fn routed_ctrl_c_mid_csi_aborts_through_wiring() {
    let mut ed = LineEditor::new();
    routed_typed(&mut ed, b"abc");
    assert!(matches!(ed.route_byte(0x1B), KeyRoute::Editor(_)));
    assert!(matches!(ed.route_byte(b'['), KeyRoute::Editor(_)));
    assert!(ed.has_pending_escape());
    match ed.route_byte(0x03) {
        KeyRoute::Editor(KeyEvent { aborted: true, .. }) => {}
        other => panic!("Ctrl-C mid-CSI routed to {other:?}, want aborted"),
    }
    assert!(!ed.has_pending_escape());
    assert_eq!(ed.line(), b"");
    assert_eq!(ed.history_len(), 0);
    assert!(ed.check_invariant());
}

// --- Wave-23 input-handling audit pins (Lane 1, shell21). ---

#[test]
fn routed_empty_line_backspace_and_del_are_editor_noops_wave23() {
    let mut ed = LineEditor::new();
    // Both erase keys on an empty line are editor-owned no-ops; the legacy
    // fallback must not append the control byte itself to the line.
    for b in [0x08u8, 0x7F] {
        assert_eq!(
            ed.route_byte(b),
            KeyRoute::Editor(KeyEvent {
                line_changed: false,
                submitted: false,
                aborted: false,
                clear_screen: false,
            })
        );
        assert!(ed.line().is_empty());
        assert_eq!(ed.cursor(), 0);
    }
    assert!(ed.check_invariant());
}

#[test]
fn feed_backspace_at_cursor_zero_nonempty_line_is_noop_wave23() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"ab");
    ed.feed_byte(0x01); // Ctrl-A: cursor 0, line intact.
    assert_eq!(ed.cursor(), 0);
    for b in [0x08u8, 0x7F] {
        let ev = ed.feed_byte(b);
        assert!(!ev.line_changed && !ev.submitted && !ev.aborted && !ev.clear_screen);
        assert_eq!(ed.line(), b"ab");
        assert_eq!(ed.cursor(), 0);
    }
    assert!(ed.check_invariant());
}

#[test]
fn feed_slice_boundary_split_escape_dispatches_once_wave23() {
    let mut ed = LineEditor::new();
    // ESC at the end of one feed() slice, the rest in later slices: held,
    // never leaked, dispatched exactly once by the final byte. (feed()
    // ORs per-byte flags, so this first slice reports the 'a'/'b' inserts;
    // the held ESC itself contributes nothing.)
    let ev = ed.feed(b"ab\x1b");
    assert!(ev.line_changed && !ev.submitted && !ev.aborted);
    assert!(ed.has_pending_escape());
    assert_eq!(ed.line(), b"ab");
    let ev = ed.feed(b"[");
    assert!(!ev.line_changed && !ev.submitted);
    assert!(ed.has_pending_escape());
    assert_eq!(ed.line(), b"ab");
    let ev = ed.feed(b"D");
    assert!(ev.line_changed);
    assert!(!ed.has_pending_escape());
    assert_eq!(ed.line(), b"ab");
    assert_eq!(ed.cursor(), 1);
    assert!(!ed.line().contains(&0x1B) && !ed.line().contains(&0x5B));
    // A numeric parameter split across slices still belongs to the CSI.
    let ev = ed.feed(b"\x1b[1");
    assert!(!ev.line_changed);
    assert!(ed.has_pending_escape());
    assert_eq!(ed.line(), b"ab");
    let ev = ed.feed(b"C");
    assert!(ev.line_changed);
    assert_eq!(ed.cursor(), 2);
    assert!(ed.check_invariant());
}

#[test]
fn ss3_arrows_move_and_recall_wave23() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"ab");
    // SS3 forms (ESC O C/D/A/B) dispatch like their CSI aliases.
    let ev = ed.feed(b"\x1bOD");
    assert!(ev.line_changed);
    assert_eq!(ed.cursor(), 1);
    assert_eq!(ed.line(), b"ab");
    assert!(!ed.has_pending_escape());
    let ev = ed.feed(b"\x1bOC");
    assert!(ev.line_changed);
    assert_eq!(ed.cursor(), 2);
    assert_eq!(submit(&mut ed), b"ab");
    let ev = ed.feed(b"\x1bOA");
    assert!(ev.line_changed);
    assert_eq!(ed.line(), b"ab");
    let ev = ed.feed(b"\x1bOB");
    assert!(ev.line_changed);
    assert_eq!(ed.line(), b""); // past newest: empty draft restored.
    assert!(ed.check_invariant());
}

#[test]
fn routed_ss3_split_across_bytes_wave23() {
    let mut ed = LineEditor::new();
    routed_typed(&mut ed, b"ab");
    // ESC and 'O' are held editor traffic; only the final dispatch moves.
    for &b in b"\x1bO" {
        match ed.route_byte(b) {
            KeyRoute::Editor(ev) => assert!(!ev.line_changed && !ev.submitted),
            other => panic!("partial SS3 byte 0x{b:02x} routed to {other:?}"),
        }
        assert!(ed.has_pending_escape());
        assert_eq!(ed.line(), b"ab");
        assert_eq!(ed.cursor(), 2);
    }
    assert!(matches!(
        ed.route_byte(b'D'),
        KeyRoute::Editor(KeyEvent {
            line_changed: true,
            ..
        })
    ));
    assert_eq!(ed.cursor(), 1);
    assert_eq!(ed.line(), b"ab");
    assert!(!ed.has_pending_escape());
    assert!(ed.check_invariant());
}

#[test]
fn incomplete_escape_held_at_buffer_end_then_discard_wave23() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"ab");
    // A lone ESC at buffer end reports nothing and changes nothing.
    let ev = ed.feed_byte(0x1B);
    assert!(!ev.line_changed && !ev.submitted && !ev.aborted && !ev.clear_screen);
    assert!(ed.has_pending_escape());
    assert_eq!(ed.line(), b"ab");
    assert_eq!(ed.cursor(), 2);
    // Discarding restores ground: the next byte is ordinary input.
    ed.discard_pending_escape();
    assert!(!ed.has_pending_escape());
    ed.feed_byte(b'X');
    assert_eq!(ed.line(), b"abX");
    // Same for an unterminated CSI carrying a parameter byte.
    let ev = ed.feed(b"\x1b[1");
    assert!(!ev.line_changed);
    assert!(ed.has_pending_escape());
    assert_eq!(ed.line(), b"abX");
    ed.discard_pending_escape();
    assert!(!ed.has_pending_escape());
    ed.feed_byte(b'D'); // ground printable now, not a CSI final.
    assert_eq!(ed.line(), b"abXD");
    assert!(ed.check_invariant());
}

#[test]
fn double_escape_restarts_sequence_wave23() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"ab");
    // ESC ESC [ D: the second ESC restarts framing, Left still dispatches.
    let ev = ed.feed(b"\x1b\x1b[D");
    assert!(ev.line_changed);
    assert_eq!(ed.cursor(), 1);
    assert_eq!(ed.line(), b"ab");
    assert!(!ed.has_pending_escape());
    // ESC [ ESC [ C: ESC inside a CSI restarts framing the same way.
    let ev = ed.feed(b"\x1b[\x1b[C");
    assert!(ev.line_changed);
    assert_eq!(ed.cursor(), 2);
    assert_eq!(ed.line(), b"ab");
    assert!(!ed.has_pending_escape());
    assert!(ed.check_invariant());
}

#[test]
fn csi_del_byte_aborts_without_deleting_or_polluting_wave23() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"old");
    assert_eq!(submit(&mut ed), b"old");
    typed(&mut ed, b"ab");
    // ESC [ DEL 'A': DEL aborts and is swallowed (not reprocessed as
    // backspace), so 'A' inserts literally instead of recalling "old".
    let ev = ed.feed(b"\x1b[\x7fA");
    assert!(ev.line_changed);
    assert!(!ev.aborted && !ev.submitted);
    assert_eq!(ed.line(), b"abA");
    assert!(!ed.line().contains(&0x7F));
    assert!(!ed.has_pending_escape());
    assert!(ed.check_invariant());
}

#[test]
fn ss3_unknown_final_dropped_without_leak_wave23() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"ab");
    // ESC O P (F1-style final) and ESC O <high>: sequence and byte dropped.
    let ev = ed.feed(b"\x1bOP");
    assert!(!ev.line_changed && !ev.submitted && !ev.aborted);
    assert_eq!(ed.line(), b"ab");
    assert!(!ed.has_pending_escape());
    let ev = ed.feed(b"\x1bO\x80");
    assert!(!ev.line_changed && !ev.submitted && !ev.aborted);
    assert_eq!(ed.line(), b"ab");
    assert!(!ed.has_pending_escape());
    typed(&mut ed, b"X");
    assert_eq!(ed.line(), b"abX");
    assert!(ed.check_invariant());
}

#[test]
fn routed_esc_high_and_esc_tab_never_fall_back_wave23() {
    let mut ed = LineEditor::new();
    routed_typed(&mut ed, b"ab");
    // ESC then a high byte: escape traffic is editor-owned and swallowed.
    assert!(matches!(ed.route_byte(0x1B), KeyRoute::Editor(_)));
    assert!(ed.has_pending_escape());
    match ed.route_byte(0x80) {
        KeyRoute::Editor(ev) => assert!(!ev.line_changed && !ev.submitted && !ev.aborted),
        other => panic!("ESC+high byte routed to {other:?}, want Editor"),
    }
    assert!(!ed.has_pending_escape());
    assert_eq!(ed.line(), b"ab");
    // ESC then Tab: likewise editor-owned, not a legacy fallback append.
    assert!(matches!(ed.route_byte(0x1B), KeyRoute::Editor(_)));
    match ed.route_byte(0x09) {
        KeyRoute::Editor(ev) => assert!(!ev.line_changed && !ev.submitted && !ev.aborted),
        other => panic!("ESC+Tab routed to {other:?}, want Editor"),
    }
    assert!(!ed.has_pending_escape());
    assert_eq!(ed.line(), b"ab");
    assert!(ed.check_invariant());
}

#[test]
fn ground_ignored_controls_and_high_bytes_never_enter_line_wave23() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"ab");
    // Model level (feed_byte): C0 controls outside the handled set and
    // every high byte are ignored — never stored, so a repaint of the
    // line can never echo them raw. (route_byte fallback storage of
    // ground-declined bytes is the separate documented legacy path,
    // pinned by routed_fallback_appends_ground_declined_bytes_like_legacy.)
    for b in [
        0x00u8, 0x02, 0x04, 0x06, 0x07, 0x09, 0x0B, 0x0E, 0x0F, 0x10, 0x15, 0x1A, 0x1C, 0x1F,
    ] {
        let ev = ed.feed_byte(b);
        assert_eq!(
            ev,
            KeyEvent {
                line_changed: false,
                submitted: false,
                aborted: false,
                clear_screen: false,
            },
            "byte 0x{b:02x} must be ignored at ground"
        );
        assert_eq!(ed.line(), b"ab");
        assert_eq!(ed.cursor(), 2);
    }
    for b in 0x80u8..=0xFF {
        let ev = ed.feed_byte(b);
        assert!(!ev.line_changed && !ev.submitted && !ev.aborted && !ev.clear_screen);
        assert_eq!(ed.line(), b"ab");
    }
    assert!(ed.check_invariant());
}

// --- Wave-24 guest repaint terminal-injection audit (Lane 1, shell22). ---
//
// `route_byte` fallback-appends ground-declined bytes (other C0 controls
// such as Tab, and 0x80..=0xFF) into the stored line per the legacy
// contract pinned above, and guest `shell_repaint_line`
// (init/src/main.rs) reprints the stored line. The pins below first
// classify exactly which bytes can reach the stored line, then pin the
// repaint emission contract: non-printable stored bytes must render as
// the visible placeholder '?' (the refused-byte form already used by
// `console_draw_glyph` in init/src/main.rs), never raw. The fix is
// display-only: stored line and routing stay byte-identical.

/// Mirror of the stored-line emission segment of guest
/// `shell_repaint_line` (init/src/main.rs): the bytes written for
/// `editor.line()` between the two prompt writes. Guest code is not
/// host-importable, so this mirror tracks that function by hand; the
/// source pin below binds the mirror to the production text.
fn repaint_emitted_line(line: &[u8]) -> Vec<u8> {
    // Fixed guest behavior: per-byte display sanitize in
    // `shell_repaint_line` (printable 0x20..=0x7E passes, else '?').
    // Before the fix this mirror was the raw bulk write and the
    // wave24 pins failed, demonstrating the injection.
    line.iter()
        .map(|&c| if c >= 0x20 && c <= 0x7E { c } else { b'?' })
        .collect()
}

#[test]
fn wave24_fallback_storage_classification_exhaustive() {
    // Every byte value, routed into a fresh editor: ground-declined
    // bytes (other C0 controls + 0x80..=0xFF) fall back and are stored;
    // handled controls, ESC, Enter and printables are editor-owned.
    for b in 0u8..=0xFF {
        let mut ed = LineEditor::new();
        let declined = !matches!(
            b,
            0x01 | 0x03 | 0x05 | 0x08 | 0x0C | 0x7F | b'\n' | b'\r' | 0x1B
        ) && !(0x20..=0x7E).contains(&b);
        match ed.route_byte(b) {
            KeyRoute::FallbackAppended => {
                assert!(declined, "byte 0x{b:02x} fell back but is handled/printable/ESC");
                assert_eq!(ed.line(), &[b], "fallback byte 0x{b:02x} stored verbatim");
                assert_eq!(ed.cursor(), 0, "fallback leaves cursor unchanged");
            }
            KeyRoute::Editor(_) => {
                assert!(!declined, "byte 0x{b:02x} declined at ground but editor-routed");
            }
            KeyRoute::FallbackFull => {
                panic!("byte 0x{b:02x} on an empty line cannot be FallbackFull");
            }
        }
        assert!(ed.check_invariant(), "invariant after routing 0x{b:02x}");
        assert!(!ed.line().contains(&0x1B), "ESC stored after routing 0x{b:02x}");
    }
    // Fallback appends at END of line even with the cursor mid-line,
    // cursor unmoved (legacy storage contract; display fix must not
    // disturb it).
    let mut ed = LineEditor::new();
    routed_typed(&mut ed, b"ab");
    ed.feed(LEFT);
    assert_eq!(ed.cursor(), 1);
    assert_eq!(ed.route_byte(0x09), KeyRoute::FallbackAppended);
    assert_eq!(ed.line(), b"ab\t");
    assert_eq!(ed.cursor(), 1);
    assert!(ed.check_invariant());
}

#[test]
fn wave24_stored_line_never_contains_esc() {
    // ESC itself can never be stored (handled at ground; escape framing
    // is consumed by the parser), through any feed/route/recall path.
    // The repaint sanitize still maps ESC defensively (see mirror pin).
    let mut ed = LineEditor::new();
    routed_typed(&mut ed, b"ab");
    for seq in [
        UP, DOWN, LEFT, RIGHT, b"\x1bOD" as &[u8], b"\x1bOC", b"\x1b\x1b[D",
        b"\x1b[\x80A", b"\x1b[2J", b"\x1bx",
    ] {
        for &b in seq {
            ed.route_byte(b);
            assert!(!ed.line().contains(&0x1B), "ESC stored via {seq:02x?}");
            assert!(ed.check_invariant());
        }
    }
    // Fallback bytes survive submit + recall verbatim (storage), still
    // with no ESC; only the display layer may change how they render.
    let mut ed = LineEditor::new();
    routed_typed(&mut ed, b"a");
    assert_eq!(ed.route_byte(0x09), KeyRoute::FallbackAppended);
    assert_eq!(ed.route_byte(0x80), KeyRoute::FallbackAppended);
    assert_eq!(routed_submit(&mut ed), b"a\t\x80");
    for &b in UP {
        assert!(matches!(ed.route_byte(b), KeyRoute::Editor(_)));
    }
    assert_eq!(ed.line(), b"a\t\x80");
    assert!(!ed.line().contains(&0x1B));
    assert!(ed.check_invariant());
}

#[test]
fn wave24_repaint_emits_no_raw_controls() {
    // Stored line built through the real guest wiring, holding Tab, a
    // NUL-class C0 byte and high bytes from the fallback path.
    let mut ed = LineEditor::new();
    routed_typed(&mut ed, b"ab");
    for b in [0x09u8, 0x00, 0x80, 0xFF] {
        assert_eq!(ed.route_byte(b), KeyRoute::FallbackAppended);
    }
    assert_eq!(ed.line(), b"ab\t\x00\x80\xff");
    // Repaint contract: printables pass through, every other stored
    // byte renders as '?' (console_draw_glyph's refused-byte form),
    // 1 byte : 1 column so repaint cursor math stays exact.
    let emitted = repaint_emitted_line(ed.line());
    assert_eq!(emitted, b"ab????");
    assert_eq!(emitted.len(), ed.line().len());
    assert!(
        emitted.iter().all(|&c| (0x20..=0x7E).contains(&c)),
        "repaint emitted a raw control/high byte: {emitted:02x?}"
    );
    // Display-only: the stored line is byte-identical after repaint.
    assert_eq!(ed.line(), b"ab\t\x00\x80\xff");
    assert!(ed.check_invariant());
    // Recalled history (same stored bytes) sanitizes identically.
    assert_eq!(routed_submit(&mut ed), b"ab\t\x00\x80\xff");
    for &b in UP {
        ed.route_byte(b);
    }
    assert_eq!(repaint_emitted_line(ed.line()), b"ab????");
    // ESC cannot be stored (pinned above), but the display layer maps
    // it too, so no stored byte can ever inject a sequence.
    let emitted = repaint_emitted_line(b"a\x1b[2Jb");
    assert_eq!(emitted, b"a?[2Jb");
    assert!(!emitted.contains(&0x1B));
    // A pure printable line repaints byte-identically (no overreach).
    assert_eq!(repaint_emitted_line(b"echo hi ~!"), b"echo hi ~!");
}

#[test]
fn wave24_repaint_source_sanitizes_stored_line() {
    // Bind the mirror to production: guest `shell_repaint_line` must
    // sanitize per byte instead of bulk-writing the stored line raw.
    let src = crate::source_pins::read_anchor("init/src/main.rs");
    let start = src
        .find("fn shell_repaint_line")
        .expect("shell_repaint_line present in init/src/main.rs");
    let body = &src[start..];
    let body = match body.find("\nfn ") {
        Some(end) => &body[..end],
        None => body,
    };
    assert!(
        body.contains("b'?'"),
        "shell_repaint_line must render refused bytes as '?' placeholder"
    );
    assert!(
        body.contains("0x20") && body.contains("0x7E"),
        "shell_repaint_line must gate emission on the printable range 0x20..=0x7E"
    );
    assert!(
        !body.contains("shell_write_str(shell_shmem, line.as_ptr(), line.len())"),
        "shell_repaint_line must not bulk-write the stored line raw"
    );
    // Rationale anchor: '?' is the form the surrounding console echo
    // path (console_draw_glyph) already uses for refused bytes.
    assert!(
        src.contains("(b'?' - 32)"),
        "console_draw_glyph '?' refused-byte form anchor missing"
    );
}

// --- Wave-25 submit-path audit (Lane 1, shell23). ---
//
// Wave-24 sanitized repaint DISPLAY only; the stored line (Tab/other
// C0/high bytes appended via the `route_byte` fallback, or recalled
// from history) is still submitted verbatim to guest `execute_command`
// (init/src/main.rs). These pins classify what that parser does with
// such a line — Tab/other C0/high bytes inside a command token, as a
// path argument, and alone — and pin the submit-path emission
// contract: bytes echoed back by `execute_command` (the `echo`
// payload and the Unknown-command line) must render non-printables
// as '?' exactly like repaint, never raw. Dispatch/tokenization and
// the stored-line routing contract stay byte-identical.

use super::init_shell_filecmds::{FileCmdError, parse_cat, parse_ls};

/// Route every byte of `raw` through the guest wiring (printables and
/// fallback bytes alike), then submit; returns the submitted bytes.
fn routed_line_submit(ed: &mut LineEditor, raw: &[u8]) -> Vec<u8> {
    for &b in raw {
        ed.route_byte(b);
        assert!(ed.check_invariant(), "invariant after routing 0x{b:02x}");
    }
    routed_submit(ed)
}

/// Mirror of guest `execute_command` dispatch (init/src/main.rs):
/// exact `raw_eq` matches and `raw_starts_with` prefixes, in order.
/// Only 0x20 separates; Tab/other C0/high bytes are ordinary token
/// bytes. Bound to production by the source pin below.
fn dispatch_outcome(line: &[u8]) -> &'static str {
    if line == b"help" {
        "help"
    } else if line.starts_with(b"echo ") {
        "echo-msg"
    } else if line == b"echo" {
        "echo-bare"
    } else if line == b"mem" {
        "mem"
    } else if line == b"ps" {
        "ps"
    } else if line == b"cap" {
        "cap"
    } else if line == b"ls" || line.starts_with(b"ls ") {
        "ls"
    } else if line == b"cat" || line.starts_with(b"cat ") {
        "cat"
    } else {
        "unknown"
    }
}

/// Mirror of the submit-path echo emission segment of guest
/// `execute_command` (the `echo` payload loop and the Unknown-command
/// loop): the bytes written for a stored byte run. Guest code is not
/// host-importable, so this mirror tracks that function by hand; the
/// source pin below binds the mirror to the production text.
fn submit_emitted_bytes(stored: &[u8]) -> Vec<u8> {
    // Fixed guest behavior: `shell_write_display_byte` in
    // `execute_command` (printable 0x20..=0x7E passes, else '?'),
    // matching the wave-24 repaint sanitize. Before the fix this
    // mirror was the raw per-byte echo and the wave25 pins failed.
    stored
        .iter()
        .map(|&c| if c >= 0x20 && c <= 0x7E { c } else { b'?' })
        .collect()
}

#[test]
fn wave25_tab_inside_token_is_unknown_not_separator() {
    // Typing "echo<TAB>foo": the fallback appends Tab at END of line
    // (cursor unmoved), so the following printables insert before it
    // and the submitted token is "echofoo<TAB>". Still one token, no
    // 0x20 separator. Dispatch: not the "echo " prefix (0x09 != 0x20),
    // not bare "echo" — falls to Unknown. No panic/hang/mis-dispatch.
    let mut ed = LineEditor::new();
    let line = routed_line_submit(&mut ed, b"echo\tfoo");
    assert_eq!(line, b"echofoo\t");
    assert_eq!(dispatch_outcome(&line), "unknown");
    // Tab typed as the would-be separator: fallback appends at end,
    // printables insert before it; still no 0x20, still Unknown.
    for (stream, submitted) in [
        (b"ls\t/foo" as &[u8], b"ls/foo\t" as &[u8]),
        (b"cat\t/f", b"cat/f\t"),
    ] {
        let mut ed = LineEditor::new();
        let line = routed_line_submit(&mut ed, stream);
        assert_eq!(line, submitted, "stream {stream:02x?}");
        assert_eq!(dispatch_outcome(&line), "unknown");
    }
    // Same shape for the other verbs, trailing fallback byte.
    for raw in [
        b"help\t" as &[u8],
        b"mem\x80",
        b"ps\x00",
        b"cap\x0b",
        b"echo\t",
        b"ls\x09",
    ] {
        let mut ed = LineEditor::new();
        let line = routed_line_submit(&mut ed, raw);
        assert_eq!(line, raw, "submitted bytes verbatim for {raw:02x?}");
        assert_eq!(
            dispatch_outcome(&line),
            "unknown",
            "{raw:02x?} must not dispatch to a real command"
        );
    }
    // Clean forms still dispatch (no overreach).
    assert_eq!(dispatch_outcome(b"echo"), "echo-bare");
    assert_eq!(dispatch_outcome(b"ls"), "ls");
    assert_eq!(dispatch_outcome(b"cat"), "cat");
}

#[test]
fn wave25_fallback_bytes_in_path_arg_parse_verbatim() {
    // Space-separated path args reach parse_ls/parse_cat verbatim;
    // NUL and other control bytes (< 0x20, wave47, mirroring the VFS
    // server) are rejected as InvalidPath; high bytes parse.
    // Fallback appends at end (see above), so the stored path arg
    // carries the fallback byte in its tail, still inside the token.
    let mut ed = LineEditor::new();
    let line = routed_line_submit(&mut ed, b"ls /a\tb");
    assert_eq!(line, b"ls /ab\t");
    assert_eq!(dispatch_outcome(&line), "ls");
    assert_eq!(parse_ls(&line), Err(FileCmdError::InvalidPath));
    let mut ed = LineEditor::new();
    let line = routed_line_submit(&mut ed, b"cat /a\x80b");
    assert_eq!(line, b"cat /ab\x80");
    assert_eq!(dispatch_outcome(&line), "cat");
    assert_eq!(parse_cat(&line), Ok(b"/ab\x80".as_slice()));
    let mut ed = LineEditor::new();
    let line = routed_line_submit(&mut ed, b"cat /a\x00b");
    assert_eq!(line, b"cat /ab\x00");
    assert_eq!(dispatch_outcome(&line), "cat");
    assert_eq!(parse_cat(&line), Err(FileCmdError::InvalidPath));
    // Extra space-separated tokens still usage-error, even with a
    // fallback byte in the first token.
    assert_eq!(parse_ls(b"ls /a\tb c"), Err(FileCmdError::Usage));
    assert_eq!(parse_cat(b"cat"), Err(FileCmdError::MissingPath));
}

#[test]
fn wave25_lone_fallback_bytes_submit_as_unknown() {
    // A line consisting of one fallback byte (Tab, other C0, high):
    // stored, submitted verbatim, dispatches Unknown.
    for raw in [b"\t" as &[u8], b"\x0e", b"\x00", b"\x80", b"\xff", b"\x07"] {
        let mut ed = LineEditor::new();
        let line = routed_line_submit(&mut ed, raw);
        assert_eq!(line, raw);
        assert_eq!(dispatch_outcome(&line), "unknown", "{raw:02x?}");
        // Submit-path emission (Unknown-command echo of the line):
        // sanitized, all printable, 1 byte : 1 column.
        let emitted = submit_emitted_bytes(&line);
        assert_eq!(emitted, b"?", "lone {raw:02x?} emission");
        assert!(
            emitted.iter().all(|&c| (0x20..=0x7E).contains(&c)),
            "submit echo emitted raw byte for {raw:02x?}"
        );
    }
}

#[test]
fn wave25_submit_echo_paths_emit_no_raw_controls() {
    // Unknown-command echo of a token holding Tab/C0/high bytes.
    let mut ed = LineEditor::new();
    let line = routed_line_submit(&mut ed, b"he\x07lp\x80");
    assert_eq!(line, b"help\x07\x80");
    assert_eq!(dispatch_outcome(&line), "unknown");
    assert_eq!(submit_emitted_bytes(&line), b"help??");
    // Echo-payload echo: printables pass, the rest render '?'.
    let mut ed = LineEditor::new();
    let line = routed_line_submit(&mut ed, b"echo a\tb\x07c\x80d");
    assert_eq!(line, b"echo abcd\t\x07\x80");
    assert_eq!(dispatch_outcome(&line), "echo-msg");
    let payload = &line[5..];
    assert_eq!(submit_emitted_bytes(payload), b"abcd???");
    // Exhaustive over the fallback-storable set (declined at ground:
    // other C0 + 0x80..=0xFF), alone and as echo payload: emission is
    // the single '?' placeholder, never the raw stored byte.
    for b in 0u8..=0xFF {
        let declined = !matches!(
            b,
            0x01 | 0x03 | 0x05 | 0x08 | 0x0C | 0x7F | b'\n' | b'\r' | 0x1B
        ) && !(0x20..=0x7E).contains(&b);
        if !declined {
            continue;
        }
        assert_eq!(submit_emitted_bytes(&[b]), b"?", "byte 0x{b:02x}");
    }
    // Pure printable payloads echo byte-identically (no overreach).
    assert_eq!(submit_emitted_bytes(b"hello ~!"), b"hello ~!");
}

#[test]
fn wave25_recalled_history_resubmits_fallback_bytes_verbatim() {
    // Submit a fallback-bearing line, recall it, resubmit: stored
    // bytes are byte-identical at every step (storage untouched);
    // only submit-path emission sanitizes.
    let mut ed = LineEditor::new();
    let line = routed_line_submit(&mut ed, b"echo a\tb");
    assert_eq!(line, b"echo ab\t");
    for &b in UP {
        assert!(matches!(ed.route_byte(b), KeyRoute::Editor(_)));
    }
    assert_eq!(ed.line(), b"echo ab\t");
    let recalled = routed_submit(&mut ed);
    assert_eq!(recalled, b"echo ab\t");
    assert_eq!(dispatch_outcome(&recalled), "echo-msg");
    assert_eq!(submit_emitted_bytes(&recalled[5..]), b"ab?");
    assert!(ed.check_invariant());
}

#[test]
fn wave25_submit_source_sanitizes_echo_paths() {
    // Bind the mirrors to production: guest `execute_command` must
    // sanitize both submit-path echo loops (echo payload and
    // Unknown-command line) per byte, dispatch must stay exact-byte,
    // and the stored-line routing contract must be untouched.
    let src = crate::source_pins::read_anchor("init/src/main.rs");
    let start = src
        .find("fn execute_command")
        .expect("execute_command present in init/src/main.rs");
    let body = &src[start..];
    let body = match body.find("\nfn ") {
        Some(end) => &body[..end],
        None => body,
    };
    // Dispatch literals (exact-match / 0x20-prefix contract).
    for lit in ["help", "echo ", "ls ", "cat ", "Unknown command"] {
        assert!(
            body.contains(lit),
            "execute_command dispatch literal {lit:?} missing"
        );
    }
    // Both submit echo loops sanitize via the display-byte helper.
    let uses = body.matches("shell_write_display_byte").count();
    assert!(
        uses >= 2,
        "execute_command must sanitize echo + unknown echoes (found {uses} uses)"
    );
    // The helper gates on the printable range and renders '?'.
    let hstart = src
        .find("fn shell_write_display_byte")
        .expect("shell_write_display_byte helper present in init/src/main.rs");
    let helper = &src[hstart..];
    let helper = match helper.find("\nfn ") {
        Some(end) => &helper[..end],
        None => helper,
    };
    assert!(
        helper.contains("0x20") && helper.contains("0x7E") && helper.contains("b'?'"),
        "shell_write_display_byte must gate on 0x20..=0x7E and render '?'"
    );
}

// --- Wave-26 cat/ls data-path emission audit (Lane 1, shell24). ---
//
// Waves 24-25 sanitized terminal-generated text (repaint, submit-path
// echo payload, Unknown-command line). This section audits the file
// data paths in the shared writers (init/src/shell_filecmds.rs) and
// their guest callers in execute_command (init/src/main.rs):
//
// (a) DATA-faithful: run_cat streams stored file bytes verbatim. That
//     is the point of cat, so it stays byte-exact for ESC/C0/high
//     bytes; the pins below lock that in so a future cleanup does not
//     sanitize file data by mistake.
// (b) MESSAGE text embedding stored/typed values: write_ls_entry
//     (stored entry name), write_error (cmd and path) and
//     write_conditional (cmd). These render as terminal lines, so a
//     hostile stored name or path must emit display-sanitized bytes
//     (printable 0x20..=0x7E passes, else '?', the same pattern as
//     shell_write_display_byte), never raw controls. Constant parts
//     (reason strings, usage lines, CRLF, the directory slash) stay
//     byte-exact.
//
// Guest execute_command passes only literal cmd values ("ls"/"cat")
// and an empty path into these writers today, so the reachable guest
// defect is in the shared layer reserved for the future VFS binding;
// the writers are host-importable here, so these pins call the real
// functions (no mirrors).

use super::init_shell_filecmds::{
    CatBackend, DirEntry, LsBackend, run_cat, run_ls, write_conditional, write_error,
    write_ls_entry,
};

/// Collect everything one writer/orchestration call emits.
fn fc_collect(f: impl FnOnce(&mut dyn FnMut(&[u8]))) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut emit = |chunk: &[u8]| out.extend_from_slice(chunk);
        f(&mut emit);
    }
    out
}

/// Every emitted byte is printable or a CR/LF line ending (the
/// constant line structure); no raw control or high byte may appear.
fn fc_message_is_clean(out: &[u8]) -> bool {
    out.iter()
        .all(|&c| (0x20..=0x7E).contains(&c) || c == b'\r' || c == b'\n')
}

struct CatSource26 {
    data: Vec<u8>,
    pos: usize,
    closed: usize,
}

impl CatBackend for CatSource26 {
    fn open_file(&mut self, _path: &[u8]) -> Result<(), FileCmdError> {
        Ok(())
    }
    fn read_chunk(&mut self, buf: &mut [u8]) -> Result<Option<usize>, FileCmdError> {
        if self.pos >= self.data.len() {
            return Ok(None);
        }
        let n = (self.data.len() - self.pos).min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(Some(n))
    }
    fn close(&mut self) {
        self.closed += 1;
    }
}

#[test]
fn wave26_cat_emits_file_bytes_verbatim() {
    // (a) Data-faithful: ESC sequences, C0 controls, NUL, DEL and high
    // bytes in stored file content pass through run_cat byte-exact.
    // Sanitizing here would corrupt the data cat exists to show.
    let data: Vec<u8> = b"A\x1b[2JB\x07C\x00D\tE\x80F\xffG\x7fH\x01I\r\nJ".to_vec();
    let mut backend = CatSource26 {
        data: data.clone(),
        pos: 0,
        closed: 0,
    };
    let out = fc_collect(|emit| {
        assert_eq!(run_cat(&mut backend, b"/f", emit), Ok(()));
    });
    assert_eq!(out, data, "cat must emit stored file bytes byte-exact");
    assert_eq!(backend.closed, 1);
    // Multi-chunk span (past the 128-byte chunk size) stays exact too.
    let big: Vec<u8> = (0..300u32).map(|i| i as u8).collect();
    let mut backend = CatSource26 {
        data: big.clone(),
        pos: 0,
        closed: 0,
    };
    let out = fc_collect(|emit| {
        assert_eq!(run_cat(&mut backend, b"/big", emit), Ok(()));
    });
    assert_eq!(out, big, "cat multi-chunk output must stay byte-exact");
    assert_eq!(backend.closed, 1);
}

#[test]
fn wave26_ls_entry_sanitizes_hostile_name() {
    // (b) Message: a stored entry name holding ESC/C0/DEL/high bytes
    // renders display-sanitized; the slash suffix and CRLF stay exact.
    let out = fc_collect(|emit| {
        write_ls_entry(emit, b"a\x1b[2Jb\x07c\x80d\xff\x7fe", false);
    });
    assert_eq!(out, b"a?[2Jb?c?d??e\r\n");
    assert!(
        fc_message_is_clean(&out),
        "ls entry emitted raw controls: {out:02x?}"
    );
    let out = fc_collect(|emit| {
        write_ls_entry(emit, b"d\x1b\x80", true);
    });
    assert_eq!(out, b"d??/\r\n");
    // Exhaustive: every byte value as a one-byte name emits itself when
    // printable and '?' otherwise, always exactly one column.
    for b in 0u8..=0xFF {
        let out = fc_collect(|emit| write_ls_entry(emit, &[b], false));
        let want = if (0x20..=0x7E).contains(&b) { b } else { b'?' };
        assert_eq!(out, [want, b'\r', b'\n'], "name byte 0x{b:02x}");
    }
    // Pure printable names list byte-identically (no overreach).
    let out = fc_collect(|emit| {
        write_ls_entry(emit, b"file.txt", false);
        write_ls_entry(emit, b"docs", true);
    });
    assert_eq!(out, b"file.txt\r\ndocs/\r\n");
}

struct LsSource26 {
    entries: Vec<DirEntry>,
    pos: usize,
    closed: usize,
}

impl LsSource26 {
    fn entry(name: &[u8], is_dir: bool) -> DirEntry {
        let mut entry = DirEntry {
            name: [0u8; super::init_shell_filecmds::MAX_ENTRY_NAME],
            name_len: name.len() as u8,
            is_dir,
        };
        entry.name[..name.len()].copy_from_slice(name);
        entry
    }
}

impl LsBackend for LsSource26 {
    fn open_dir(&mut self, _path: &[u8]) -> Result<(), FileCmdError> {
        Ok(())
    }
    fn next_entry(&mut self) -> Result<Option<DirEntry>, FileCmdError> {
        let entry = self.entries.get(self.pos).copied();
        if entry.is_some() {
            self.pos += 1;
        }
        Ok(entry)
    }
    fn close(&mut self) {
        self.closed += 1;
    }
}

#[test]
fn wave26_run_ls_sanitizes_stored_entry_names() {
    // End to end through run_ls: hostile stored names sanitize at
    // emission; the stored entry bytes themselves are untouched
    // (display only), and the backend still closes exactly once.
    let hostile: &[u8] = b"x\x1b[31mRED\x07\x80";
    let mut backend = LsSource26 {
        entries: vec![
            LsSource26::entry(hostile, false),
            LsSource26::entry(b"ok", true),
        ],
        pos: 0,
        closed: 0,
    };
    let out = fc_collect(|emit| {
        assert_eq!(run_ls(&mut backend, b"/", emit), Ok(()));
    });
    assert_eq!(out, b"x?[31mRED??\r\nok/\r\n");
    assert!(
        fc_message_is_clean(&out),
        "run_ls emitted raw controls: {out:02x?}"
    );
    assert_eq!(backend.entries[0].name_bytes(), hostile);
    assert_eq!(backend.closed, 1);
}

#[test]
fn wave26_write_error_sanitizes_cmd_and_path() {
    // (b) Message: cmd and path embedded in an error line render
    // display-sanitized; the constant reason tail stays byte-exact.
    let out = fc_collect(|emit| {
        write_error(emit, b"ls", b"/a\x1b[2Jb\x07\x80c", FileCmdError::NotFound);
    });
    assert_eq!(out, b"ls: /a?[2Jb??c: No such file or directory\r\n");
    assert!(
        fc_message_is_clean(&out),
        "error line emitted raw controls: {out:02x?}"
    );
    let out = fc_collect(|emit| {
        write_error(emit, b"c\x1bat", b"/d\x00\xff", FileCmdError::IsDirectory);
    });
    assert_eq!(out, b"c?at: /d??: Is a directory\r\n");
    // MissingPath echoes cmd only; a hostile cmd sanitizes there too.
    let out = fc_collect(|emit| {
        write_error(emit, b"ca\x80t", b"", FileCmdError::MissingPath);
    });
    assert_eq!(out, b"ca?t: missing path. Usage: cat <path>\r\n");
    // Usage emits only the constant usage line: no cmd/path echo at all.
    let out = fc_collect(|emit| {
        write_error(emit, b"\x1bls", b"/x\x07", FileCmdError::Usage);
    });
    assert_eq!(out, b"Usage: ls [path]\r\n");
    let out = fc_collect(|emit| {
        write_error(emit, b"cat", b"/x", FileCmdError::Usage);
    });
    assert_eq!(out, b"Usage: cat <path>\r\n");
    // Every path-bearing reason keeps its exact constant tail, with a
    // hostile path sanitized the same way in each shape.
    for (err, reason) in [
        (
            FileCmdError::NotFound,
            &b": No such file or directory\r\n"[..],
        ),
        (FileCmdError::NotDirectory, &b": Not a directory\r\n"[..]),
        (FileCmdError::IsDirectory, &b": Is a directory\r\n"[..]),
        (FileCmdError::Denied, &b": Permission denied\r\n"[..]),
        (FileCmdError::InvalidPath, &b": Invalid path\r\n"[..]),
        (FileCmdError::Io, &b": I/O error\r\n"[..]),
    ] {
        let out = fc_collect(|emit| write_error(emit, b"ls", b"/p\x1b\x80c", err));
        let mut want = b"ls: /p??c".to_vec();
        want.extend_from_slice(reason);
        assert_eq!(out, want, "error variant {err:?}");
    }
    // Printable cmd/path shapes are unchanged (no overreach).
    let out = fc_collect(|emit| {
        write_error(emit, b"ls", b"/nope", FileCmdError::NotFound);
    });
    assert_eq!(out, b"ls: /nope: No such file or directory\r\n");
}

#[test]
fn wave26_write_conditional_sanitizes_cmd() {
    // (b) Message: the conditional notice echoes cmd; sanitize it the
    // same way, constant suffix byte-exact.
    let out = fc_collect(|emit| write_conditional(emit, b"l\x1bs"));
    assert_eq!(
        out,
        b"l?s: VFS unavailable in this build (guest end-to-end is conditional).\r\n"
    );
    assert!(
        fc_message_is_clean(&out),
        "conditional emitted raw controls: {out:02x?}"
    );
    // The literals the guest passes today render identically.
    for cmd in [b"ls" as &[u8], b"cat"] {
        let out = fc_collect(|emit| write_conditional(emit, cmd));
        let mut want = cmd.to_vec();
        want.extend_from_slice(
            b": VFS unavailable in this build (guest end-to-end is conditional).\r\n",
        );
        assert_eq!(out, want, "cmd {cmd:?}");
    }
}

/// Slice one function body out of a source file by searching a needle,
/// ending at the next top-level item. Used to bind the pins above to
/// the production writers and to the data/message split.
fn fc_fn_segment<'a>(src: &'a str, needle: &str) -> &'a str {
    let start = src
        .find(needle)
        .unwrap_or_else(|| panic!("{needle} missing from source"));
    let rest = &src[start + needle.len()..];
    let mut end = rest.len();
    for pat in ["\npub fn ", "\nfn ", "\n#[cfg(test)]"] {
        if let Some(i) = rest.find(pat) {
            end = end.min(i);
        }
    }
    &src[start..start + needle.len() + end]
}

#[test]
fn wave26_filecmd_source_pins_data_vs_message() {
    // Bind the behavioral pins to production: message writers sanitize
    // their variable bytes via the display helper, run_cat keeps
    // emitting file chunks verbatim, and the guest ls/cat branches in
    // execute_command pass literal cmd values plus the typed arg token
    // (wave-30), which write_error display-sanitizes before the raw
    // guest emit closure writes it.
    let src = crate::source_pins::read_anchor("init/src/shell_filecmds.rs");
    let helper = fc_fn_segment(&src, "fn emit_display");
    assert!(
        helper.contains("0x20")
            && helper.contains("0x7E")
            && (helper.contains("b'?'") || helper.contains("b\"?\"")),
        "emit_display must gate on the printable range 0x20..=0x7E and render '?'"
    );
    for writer in [
        "pub fn write_ls_entry",
        "pub fn write_conditional",
        "pub fn write_error",
    ] {
        let body = fc_fn_segment(&src, writer);
        assert!(
            body.contains("emit_display"),
            "{writer} must emit its variable bytes display-sanitized"
        );
    }
    // (a) Data path: run_cat streams chunks verbatim, no display helper.
    let cat = fc_fn_segment(&src, "pub fn run_cat");
    assert!(
        cat.contains("emit(&buf[..n])"),
        "run_cat must emit stored file chunks verbatim"
    );
    assert!(
        !cat.contains("emit_display"),
        "run_cat file data must never pass the display sanitizer"
    );
    assert!(
        src.contains("stream chunks verbatim"),
        "run_cat verbatim doc anchor missing"
    );
    // run_ls routes every entry through the sanitizing writer.
    let ls = fc_fn_segment(&src, "pub fn run_ls");
    assert!(
        ls.contains("write_ls_entry"),
        "run_ls must emit entries through write_ls_entry"
    );
    // Guest callers: literal cmd values, sanitized arg token, conditional.
    let main_src = crate::source_pins::read_anchor("init/src/main.rs");
    let exec = fc_fn_segment(&main_src, "fn execute_command");
    for lit in [
        "write_conditional(&mut emit, b\"ls\")",
        "write_error(&mut emit, b\"ls\", shown, e)",
        "write_conditional(&mut emit, b\"cat\")",
        "write_error(&mut emit, b\"cat\", shown, e)",
    ] {
        assert!(
            exec.contains(lit),
            "execute_command ls/cat branch must keep literal call {lit}"
        );
    }
}

// --- Wave-27 LINE_MAX boundary audit (Lane 1, shell25). ---
//
// Editor capacity (LINE_MAX = 128 in init/src/shell_lineedit.rs), the
// guest submit copy into the 128-byte cmd_buf (init/src/main.rs
// shell_main) and the repaint tail-erase/cursor math
// (shell_repaint_line) must agree exactly at 126/127/128 typed bytes,
// with the 129th byte dropped cleanly, for cursor at end and in the
// middle, and for fallback-stored non-printable (multibyte) bytes
// that repaint renders one column per byte. These pins drive the real
// editor through route_byte (the guest wiring) and mirror only the
// two guest segments that are not host-importable; the source pin at
// the end of this section binds both mirrors to production text.

fn wave27_pattern(n: usize) -> Vec<u8> {
    (0..n).map(|i| 0x21u8 + (i % 90) as u8).collect()
}

fn wave27_fill(ed: &mut LineEditor, n: usize) {
    let pat = wave27_pattern(n);
    for &b in &pat {
        match ed.route_byte(b) {
            KeyRoute::Editor(ev) => assert!(ev.line_changed, "fill byte 0x{b:02x} must insert"),
            other => panic!("fill byte 0x{b:02x} routed to {other:?}, want Editor"),
        }
        assert!(ed.check_invariant());
    }
    assert_eq!(ed.line(), pat.as_slice());
    assert_eq!(ed.cursor(), n);
}

/// Mirror of the guest submit copy in shell_main: submitted bytes are
/// copied into the fixed 128-byte cmd_buf and execute_command runs
/// with the copied length. Bound to production by the source pin.
fn wave27_guest_submit_copy(submitted: &[u8]) -> ([u8; LINE_MAX], usize) {
    assert!(submitted.len() <= LINE_MAX, "editor submitted over capacity");
    let mut buf = [0u8; LINE_MAX];
    let mut i = 0usize;
    while i < submitted.len() {
        buf[i] = submitted[i];
        i += 1;
    }
    (buf, i)
}

/// Mirror of the tail-erase segment of guest shell_repaint_line:
/// spaces written past the emitted line until prev_len is covered.
/// The count is exact terminal columns because the display sanitize
/// is one byte to one column.
fn wave27_tail_spaces(prev_len: usize, len: usize) -> usize {
    let mut tail = len;
    while tail < prev_len {
        tail += 1;
    }
    tail - len
}

#[test]
fn wave27_printable_boundary_126_127_128_129_at_end() {
    let pat128 = wave27_pattern(LINE_MAX);
    let mut ed = LineEditor::new();
    wave27_fill(&mut ed, 126);
    assert_eq!(ed.len(), 126);
    // 127th and 128th bytes land exactly; nothing wraps or is lost.
    for (want_len, b) in [(127usize, pat128[126]), (128, pat128[127])] {
        let ev = ed.feed_byte(b);
        assert!(ev.line_changed);
        assert_eq!(ed.len(), want_len);
        assert_eq!(ed.cursor(), want_len);
        assert_eq!(ed.line(), &pat128[..want_len]);
        assert!(ed.check_invariant());
    }
    // 129th printable (and beyond): editor-owned no-op, line intact.
    for b in [b'Z', b'Y'] {
        let ev = ed.feed_byte(b);
        assert_eq!(
            ev,
            KeyEvent {
                line_changed: false,
                submitted: false,
                aborted: false,
                clear_screen: false,
            }
        );
        assert_eq!(ed.len(), LINE_MAX);
        assert_eq!(ed.cursor(), LINE_MAX);
        assert_eq!(ed.line(), pat128.as_slice());
        assert!(ed.check_invariant());
    }
    // Submit at exactly capacity copies byte-exact through the guest
    // cmd_buf mirror; dropped over-capacity bytes never dispatch.
    let out = routed_submit(&mut ed);
    assert_eq!(out, pat128);
    let (buf, copied) = wave27_guest_submit_copy(&out);
    assert_eq!(copied, LINE_MAX);
    assert_eq!(buf.as_slice(), pat128.as_slice());
}

#[test]
fn wave27_insert_middle_boundary_127_to_128_then_full_drop() {
    // 127 bytes, cursor near end (126): insert fills the last slot and
    // the shifted tail byte lands at index 127 exactly.
    let mut ed = LineEditor::new();
    wave27_fill(&mut ed, 127);
    let pat127 = wave27_pattern(127);
    ed.feed(LEFT);
    assert_eq!(ed.cursor(), 126);
    let ev = ed.feed_byte(b'Z');
    assert!(ev.line_changed);
    assert_eq!(ed.len(), LINE_MAX);
    assert_eq!(ed.cursor(), 127);
    let mut want = pat127.clone();
    want.insert(126, b'Z');
    assert_eq!(ed.line(), want.as_slice());
    assert!(ed.check_invariant());
    // Full line: mid-line insert is dropped, bytes and cursor unmoved.
    let ev = ed.feed_byte(b'Y');
    assert!(!ev.line_changed && !ev.submitted && !ev.aborted);
    assert_eq!(ed.line(), want.as_slice());
    assert_eq!(ed.cursor(), 127);
    // Ctrl-E to end at capacity: insert still dropped.
    ed.feed_byte(0x05);
    assert_eq!(ed.cursor(), LINE_MAX);
    let ev = ed.feed_byte(b'Q');
    assert!(!ev.line_changed);
    assert_eq!(ed.line(), want.as_slice());
    // Backspace at the end frees exactly one slot; refill lands there.
    ed.feed_byte(0x08);
    assert_eq!(ed.len(), 127);
    assert_eq!(ed.cursor(), 127);
    assert_eq!(ed.line(), &want[..127]);
    ed.feed_byte(b'Q');
    assert_eq!(ed.len(), LINE_MAX);
    assert_eq!(ed.cursor(), LINE_MAX);
    assert_eq!(&ed.line()[..127], &want[..127]);
    assert_eq!(ed.line()[127], b'Q');
    assert!(ed.check_invariant());
}

#[test]
fn wave27_fallback_multibyte_boundary_and_sanitized_repaint_width() {
    let mut ed = LineEditor::new();
    wave27_fill(&mut ed, 126);
    let pat126 = wave27_pattern(126);
    // UTF-8 for e-acute is C3 A9: each byte falls back appended at end
    // (cursor unmoved at 126), filling bytes 127 and 128 exactly.
    assert_eq!(ed.route_byte(0xC3), KeyRoute::FallbackAppended);
    assert_eq!(ed.len(), 127);
    assert_eq!(ed.cursor(), 126);
    assert_eq!(ed.route_byte(0xA9), KeyRoute::FallbackAppended);
    assert_eq!(ed.len(), LINE_MAX);
    assert_eq!(ed.cursor(), 126);
    // 129th typed byte is a fallback byte at a full line: dropped.
    assert_eq!(ed.route_byte(0x80), KeyRoute::FallbackFull);
    assert_eq!(ed.len(), LINE_MAX);
    assert_eq!(ed.cursor(), 126);
    // A printable at the full line is editor-owned and dropped too.
    assert!(matches!(
        ed.route_byte(b'x'),
        KeyRoute::Editor(KeyEvent {
            line_changed: false,
            ..
        })
    ));
    assert!(ed.check_invariant());
    // Repaint width: sanitized emission is 1 column per stored byte at
    // capacity; the multibyte pair renders as two question columns.
    let emitted = repaint_emitted_line(ed.line());
    assert_eq!(emitted.len(), LINE_MAX);
    assert_eq!(&emitted[..126], pat126.as_slice());
    assert_eq!(&emitted[126..], b"??");
    assert!(emitted.iter().all(|&c| (0x20..=0x7E).contains(&c)));
    // Stored bytes stay verbatim through submit (capacity copy exact).
    let out = routed_submit(&mut ed);
    assert_eq!(out.len(), LINE_MAX);
    assert_eq!(&out[..126], pat126.as_slice());
    assert_eq!(&out[126..], [0xC3, 0xA9]);
    let (buf, copied) = wave27_guest_submit_copy(&out);
    assert_eq!(copied, LINE_MAX);
    assert_eq!(&buf[126..], [0xC3, 0xA9]);
    // Model-level contrast: feed_byte alone drops high bytes (no store),
    // so the same byte at 127 via the model never fills the last slot.
    let mut ed2 = LineEditor::new();
    wave27_fill(&mut ed2, 127);
    let ev = ed2.feed_byte(0xC3);
    assert!(!ev.line_changed);
    assert_eq!(ed2.len(), 127);
    assert!(ed2.check_invariant());
}

#[test]
fn wave27_repaint_tail_erase_and_cursor_math_at_boundary() {
    // Drive the guest sequence: prev_len is captured before each routed
    // byte. Whenever the guest would repaint (line_changed Editor event
    // or FallbackAppended), emitted columns plus tail spaces must cover
    // prev_len exactly, and the cursor reposition count (cursor spaces
    // after the prompt) must equal the editor cursor, never over 128.
    let mut ed = LineEditor::new();
    let pat = wave27_pattern(LINE_MAX + 2);
    for (idx, &b) in pat.iter().enumerate() {
        let prev_len = ed.len();
        let route = ed.route_byte(b);
        let repainted = match route {
            KeyRoute::Editor(ev) => ev.line_changed || ev.aborted || ev.clear_screen,
            KeyRoute::FallbackAppended => true,
            KeyRoute::FallbackFull => false,
        };
        if repainted {
            let emitted = repaint_emitted_line(ed.line());
            assert_eq!(emitted.len(), ed.len(), "byte {idx}: emit width");
            let tail = wave27_tail_spaces(prev_len, ed.len());
            assert_eq!(
                ed.len() + tail,
                prev_len.max(ed.len()),
                "byte {idx}: tail erase covers prev_len exactly"
            );
            assert!(ed.cursor() <= LINE_MAX, "byte {idx}: cursor over capacity");
        } else {
            // Only over-capacity bytes skip repaint: the guest screen
            // still shows the intact 128-byte line (no wrap, no erase).
            assert!(idx >= LINE_MAX, "byte {idx} skipped repaint under capacity");
            assert_eq!(ed.len(), LINE_MAX);
            assert_eq!(ed.cursor(), LINE_MAX);
        }
        assert!(ed.check_invariant());
    }
    // Grow transitions at the boundary erase nothing.
    assert_eq!(wave27_tail_spaces(126, 127), 0);
    assert_eq!(wave27_tail_spaces(127, 128), 0);
    assert_eq!(wave27_tail_spaces(128, 128), 0);
    // Backspace at capacity erases exactly one column, cursor at end.
    let prev_len = ed.len();
    ed.feed_byte(0x08);
    assert_eq!(ed.len(), 127);
    assert_eq!(wave27_tail_spaces(prev_len, ed.len()), 1);
    assert_eq!(ed.cursor(), 127);
    // Cursor reposition at capacity, end and middle: spaces == cursor.
    ed.feed_byte(b'Z');
    assert_eq!(ed.cursor(), LINE_MAX);
    ed.feed(LEFT);
    assert_eq!(ed.cursor(), 127);
    assert_eq!(wave27_tail_spaces(LINE_MAX, ed.len()), 0);
    ed.feed_byte(0x01);
    assert_eq!(ed.cursor(), 0);
    ed.feed_byte(0x05);
    assert_eq!(ed.cursor(), LINE_MAX);
    // Ctrl-C from a full line erases all 128 columns, cursor home.
    let prev_len = ed.len();
    let ev = ed.feed_byte(0x03);
    assert!(ev.aborted);
    assert_eq!(ed.len(), 0);
    assert_eq!(ed.cursor(), 0);
    assert_eq!(wave27_tail_spaces(prev_len, ed.len()), LINE_MAX);
    assert!(ed.check_invariant());
}

#[test]
fn wave27_submit_history_recall_at_exactly_128() {
    // Each boundary length submits byte-exact, copies exactly into the
    // 128-byte guest buffer mirror, and recalls with cursor at end.
    for n in [126usize, 127, 128] {
        let mut ed = LineEditor::new();
        wave27_fill(&mut ed, n);
        let pat = wave27_pattern(n);
        let out = routed_submit(&mut ed);
        assert_eq!(out, pat, "submit len {n}");
        let (buf, copied) = wave27_guest_submit_copy(&out);
        assert_eq!(copied, n, "guest copy len {n}");
        assert_eq!(&buf[..n], pat.as_slice());
        assert_eq!(ed.history_entry(0).unwrap(), pat.as_slice());
        for &b in UP {
            assert!(matches!(ed.route_byte(b), KeyRoute::Editor(_)));
        }
        assert_eq!(ed.line(), pat.as_slice());
        assert_eq!(ed.cursor(), n);
        assert!(ed.check_invariant());
    }
    // A 128-byte history entry survives the overflow shift region: once
    // HISTORY_CAP newer submits push it out, the survivors stay exact.
    let mut ed = LineEditor::new();
    wave27_fill(&mut ed, LINE_MAX);
    assert_eq!(routed_submit(&mut ed), wave27_pattern(LINE_MAX));
    for i in 0..HISTORY_CAP {
        let cmd = format!("s{i}");
        routed_typed(&mut ed, cmd.as_bytes());
        assert_eq!(routed_submit(&mut ed), cmd.as_bytes());
    }
    assert_eq!(ed.history_len(), HISTORY_CAP);
    assert_eq!(ed.history_entry(0).unwrap(), b"s0");
    assert_eq!(ed.history_entry(HISTORY_CAP - 1).unwrap(), b"s15");
    // Draft stash/restore at capacity: a full 128-byte draft round-trips
    // through history browsing with cursor at end, then submits exact.
    let mut ed = LineEditor::new();
    routed_typed(&mut ed, b"hist");
    assert_eq!(routed_submit(&mut ed), b"hist");
    wave27_fill(&mut ed, LINE_MAX);
    let draft = wave27_pattern(LINE_MAX);
    ed.feed(UP);
    assert_eq!(ed.line(), b"hist");
    ed.feed(DOWN);
    assert_eq!(ed.line(), draft.as_slice());
    assert_eq!(ed.cursor(), LINE_MAX);
    assert!(ed.check_invariant());
    assert_eq!(routed_submit(&mut ed), draft);
}

#[test]
fn wave27_boundary_source_pins_bind_guest_copies() {
    // Bind the mirrors to production: editor capacity and guards, the
    // guest 128-byte cmd_buf and its submit copy bound, and the repaint
    // tail/cursor loops must stay in the exact forms mirrored above.
    let lineedit_src = crate::source_pins::read_anchor("init/src/shell_lineedit.rs");
    assert!(
        lineedit_src.contains("pub const LINE_MAX: usize = 128;"),
        "LINE_MAX must stay 128, matching the guest cmd_buf"
    );
    let guards = lineedit_src.matches("if self.len >= LINE_MAX").count();
    assert!(
        guards >= 2,
        "editor insert and fallback append must both guard at LINE_MAX (found {guards})"
    );
    let src = crate::source_pins::read_anchor("init/src/main.rs");
    assert!(
        src.contains("MaybeUninit::<[u8; 128]>::uninit()"),
        "guest cmd_buf must stay 128 bytes, matching LINE_MAX"
    );
    let start = src
        .find("fn shell_main")
        .expect("shell_main present in init/src/main.rs");
    let shell_main = &src[start..];
    let shell_main = match shell_main.find("\nfn ") {
        Some(end) => &shell_main[..end],
        None => shell_main,
    };
    assert!(
        shell_main.contains("while i < submitted.len()"),
        "guest submit copy must stay bounded by submitted.len() (<= LINE_MAX)"
    );
    assert!(
        shell_main.contains("execute_command(shell_shmem, cmd_buf_ptr, i)"),
        "guest dispatch length must be the copied count i, never past 128"
    );
    let rstart = src
        .find("fn shell_repaint_line")
        .expect("shell_repaint_line present in init/src/main.rs");
    let repaint = &src[rstart..];
    let repaint = match repaint.find("\nfn ") {
        Some(end) => &repaint[..end],
        None => repaint,
    };
    assert!(
        repaint.contains("let mut tail = editor.len();") && repaint.contains("while tail < prev_len"),
        "repaint tail erase must start at editor.len() and run to prev_len"
    );
    assert!(
        repaint.contains("while col < editor.cursor()"),
        "repaint cursor reposition must run exactly to editor.cursor()"
    );
}

// --- Wave-28 exhaustive two-layer byte classification (Lane 1, shell26). ---
//
// Every byte value 0x00..=0xFF is classified at BOTH layers on a primed
// editor holding "ab" with the cursor at the end: the feed layer
// (feed_byte at ground) and the routing layer (route_byte, the exact
// call the guest shell_main makes). The documented contract splits the
// byte space into disjoint classes:
// - editor-handled with an action: Ctrl-A home (0x01), Ctrl-E end
//   (0x05), Ctrl-C abort (0x03), Ctrl-L clear-screen (0x0C), erase
//   (0x08 and 0x7F), submit (0x0A and 0x0D), escape begin (0x1B), and
//   printable insert (0x20..=0x7E). That is 9 control bytes plus 95
//   printables = 104 bytes. Boundary no-ops in this class (Ctrl-E at
//   end, erase at cursor 0, insert at LINE_MAX) return no event yet
//   stay editor-owned, because route_byte keeps its own handled set.
// - declined at ground: the other 24 C0 controls (including Tab 0x09)
//   and all high bytes 0x80..=0xFF, 152 bytes total. feed_byte ignores
//   them (never stored by the model); route_byte fallback-stores them
//   verbatim at end of line (or drops them when the line is full), with
//   the cursor unmoved. ESC (0x1B) is never fallback-stored.
// The cross-layer partition claim: at ground the editor-handled set and
// the fallback-stored set are disjoint and cover all 256 values, and
// inside escape sequences route_byte never falls back at all, so a
// byte the model swallows as framing can never leak into storage.

fn wave28_primed_ab_end() -> LineEditor {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"ab");
    assert_eq!(ed.cursor(), 2);
    ed
}

fn wave28_primed_history_ab_mid() -> LineEditor {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"old");
    assert_eq!(submit(&mut ed), b"old");
    typed(&mut ed, b"ab");
    let ev = ed.feed(LEFT);
    assert!(ev.line_changed);
    assert_eq!(ed.line(), b"ab");
    assert_eq!(ed.cursor(), 1);
    assert_eq!(ed.history_len(), 1);
    ed
}

fn wave28_full() -> LineEditor {
    let mut ed = LineEditor::new();
    for _ in 0..LINE_MAX {
        ed.feed_byte(b'a');
    }
    assert_eq!(ed.len(), LINE_MAX);
    assert_eq!(ed.cursor(), LINE_MAX);
    ed
}

fn wave28_submitted_bytes(ed: &LineEditor) -> Option<Vec<u8>> {
    ed.submitted().map(|s| s.to_vec())
}

fn wave28_assert_same_editor(a: &LineEditor, b: &LineEditor, label: &str) {
    assert_eq!(a.line(), b.line(), "{label}: line diverged");
    assert_eq!(a.cursor(), b.cursor(), "{label}: cursor diverged");
    assert_eq!(
        a.has_pending_escape(),
        b.has_pending_escape(),
        "{label}: pending-escape diverged"
    );
    assert_eq!(
        wave28_submitted_bytes(a),
        wave28_submitted_bytes(b),
        "{label}: submitted diverged"
    );
    assert_eq!(a.history_len(), b.history_len(), "{label}: history diverged");
    for i in 0..a.history_len() {
        assert_eq!(a.history_entry(i), b.history_entry(i), "{label}: entry {i}");
    }
    assert!(a.check_invariant() && b.check_invariant(), "{label}: invariant");
}

fn wave28_none() -> KeyEvent {
    KeyEvent {
        line_changed: false,
        submitted: false,
        aborted: false,
        clear_screen: false,
    }
}

// Postconditions of one grounded byte fed to the primed editor holding
// "ab" with cursor 2 and empty history. Groups are the documented
// classes; the declined group must be a pure no-op at this layer.
fn wave28_check_primed_ab_action(b: u8, ev: KeyEvent, ed: &LineEditor) {
    let changed_only = KeyEvent {
        line_changed: true,
        submitted: false,
        aborted: false,
        clear_screen: false,
    };
    match b {
        0x01 => {
            assert_eq!(ev, changed_only, "Ctrl-A on primed line");
            assert_eq!(ed.cursor(), 0);
            assert_eq!(ed.line(), b"ab");
            assert!(!ed.has_pending_escape());
        }
        0x05 => {
            // Already at end: boundary no-op, still in the handled class.
            assert_eq!(ev, wave28_none(), "Ctrl-E at end on primed line");
            assert_eq!(ed.cursor(), 2);
            assert_eq!(ed.line(), b"ab");
            assert!(!ed.has_pending_escape());
        }
        0x03 => {
            assert_eq!(
                ev,
                KeyEvent {
                    line_changed: true,
                    aborted: true,
                    ..wave28_none()
                },
                "Ctrl-C on primed line"
            );
            assert!(ed.line().is_empty());
            assert_eq!(ed.cursor(), 0);
            assert_eq!(ed.history_len(), 0);
        }
        0x0C => {
            assert_eq!(
                ev,
                KeyEvent {
                    clear_screen: true,
                    ..wave28_none()
                },
                "Ctrl-L on primed line"
            );
            assert_eq!(ed.line(), b"ab");
            assert_eq!(ed.cursor(), 2);
        }
        0x08 | 0x7F => {
            assert_eq!(ev, changed_only, "erase on primed line");
            assert_eq!(ed.line(), b"a");
            assert_eq!(ed.cursor(), 1);
        }
        b'\n' | b'\r' => {
            assert_eq!(
                ev,
                KeyEvent {
                    line_changed: true,
                    submitted: true,
                    ..wave28_none()
                },
                "Enter on primed line"
            );
            assert_eq!(wave28_submitted_bytes(ed), Some(b"ab".to_vec()));
            assert!(ed.line().is_empty());
            assert_eq!(ed.cursor(), 0);
            assert_eq!(ed.history_len(), 1);
            assert_eq!(ed.history_entry(0).unwrap(), b"ab");
        }
        0x1B => {
            assert_eq!(ev, wave28_none(), "ESC begin on primed line");
            assert_eq!(ed.line(), b"ab");
            assert_eq!(ed.cursor(), 2);
            assert!(ed.has_pending_escape());
        }
        _ if (0x20..=0x7E).contains(&b) => {
            assert_eq!(ev, changed_only, "printable insert 0x{b:02x}");
            let mut want = b"ab".to_vec();
            want.push(b);
            assert_eq!(ed.line(), want.as_slice(), "inserted byte 0x{b:02x}");
            assert_eq!(ed.cursor(), 3);
            assert!(!ed.has_pending_escape());
        }
        _ => {
            assert_eq!(ev, wave28_none(), "declined byte 0x{b:02x} at ground");
            assert_eq!(ed.line(), b"ab", "declined byte 0x{b:02x} stored by feed");
            assert_eq!(ed.cursor(), 2);
            assert!(!ed.has_pending_escape());
            assert_eq!(wave28_submitted_bytes(ed), None);
            assert_eq!(ed.history_len(), 0);
        }
    }
}

#[test]
fn wave28_ground_table_feed_and_route_partition_exhaustive() {
    // All 256 byte values, both layers, on the primed editor. A handled
    // byte must route Editor with the identical event and post-state the
    // feed layer produced; a declined byte must be ignored by feed and
    // fallback-stored by route. The two sets must partition the space:
    // 104 handled, 152 declined, no overlap, no gap.
    let mut handled_count = 0usize;
    let mut declined_count = 0usize;
    for b in 0u8..=0xFF {
        let handled = matches!(b, 0x01 | 0x03 | 0x05 | 0x08 | 0x0C | 0x7F | b'\n' | b'\r' | 0x1B)
            || (0x20..=0x7E).contains(&b);
        let mut fed = wave28_primed_ab_end();
        let fev = fed.feed_byte(b);
        wave28_check_primed_ab_action(b, fev, &fed);
        let mut routed = wave28_primed_ab_end();
        let route = routed.route_byte(b);
        if handled {
            handled_count += 1;
            match route {
                KeyRoute::Editor(ev) => {
                    assert_eq!(ev, fev, "byte 0x{b:02x} route event vs feed event");
                }
                other => panic!("handled byte 0x{b:02x} routed to {other:?}, want Editor"),
            }
            wave28_assert_same_editor(&fed, &routed, "ground partition");
        } else {
            declined_count += 1;
            assert_eq!(
                route,
                KeyRoute::FallbackAppended,
                "declined byte 0x{b:02x} must fall back"
            );
            let mut want = b"ab".to_vec();
            want.push(b);
            assert_eq!(routed.line(), want.as_slice(), "fallback store 0x{b:02x}");
            assert_eq!(routed.cursor(), 2, "fallback must not move cursor");
            assert!(!routed.has_pending_escape());
            assert_eq!(routed.history_len(), 0);
            assert_eq!(fev, wave28_none(), "declined byte 0x{b:02x} handled by feed");
        }
        assert!(fed.check_invariant() && routed.check_invariant());
        assert!(!fed.line().contains(&0x1B), "ESC stored by feed for 0x{b:02x}");
        assert!(!routed.line().contains(&0x1B), "ESC stored by route for 0x{b:02x}");
    }
    assert_eq!(handled_count, 104, "handled class size");
    assert_eq!(declined_count, 152, "declined class size");
    assert_eq!(handled_count + declined_count, 256);
}

#[test]
fn wave28_boundary_variants_stay_editor_owned_wave28() {
    // Empty line: every handled control stays editor-owned at route
    // even when its event is none (home, end, erase) or flag-only
    // (abort with no line change, clear-screen, empty submit, ESC).
    for b in [0x01u8, 0x03, 0x05, 0x08, 0x0C, b'\n', b'\r', 0x1B, 0x7F] {
        let mut fed = LineEditor::new();
        let fev = fed.feed_byte(b);
        let want = match b {
            0x03 => KeyEvent {
                aborted: true,
                ..wave28_none()
            },
            0x0C => KeyEvent {
                clear_screen: true,
                ..wave28_none()
            },
            b'\n' | b'\r' => KeyEvent {
                line_changed: true,
                submitted: true,
                ..wave28_none()
            },
            _ => wave28_none(),
        };
        assert_eq!(fev, want, "empty-line feed 0x{b:02x}");
        let mut routed = LineEditor::new();
        assert_eq!(
            routed.route_byte(b),
            KeyRoute::Editor(want),
            "empty-line route 0x{b:02x} must stay editor-owned"
        );
        wave28_assert_same_editor(&fed, &routed, "empty boundary");
        assert!(!routed.line().contains(&b) || b == b'\n' || b == b'\r');
    }
    // Cursor at 0 on a non-empty line: home and both erase keys are
    // editor no-ops. The legacy fallback must not pop the tail byte
    // nor store the control byte itself.
    for b in [0x01u8, 0x08, 0x7F] {
        let mut fed = wave28_primed_ab_end();
        fed.feed_byte(0x01);
        assert_eq!(fed.feed_byte(b), wave28_none(), "cursor-0 feed 0x{b:02x}");
        assert_eq!(fed.line(), b"ab");
        assert_eq!(fed.cursor(), 0);
        let mut routed = wave28_primed_ab_end();
        routed.feed_byte(0x01);
        assert_eq!(
            routed.route_byte(b),
            KeyRoute::Editor(wave28_none()),
            "cursor-0 route 0x{b:02x}"
        );
        assert_eq!(routed.line(), b"ab");
        assert_eq!(routed.cursor(), 0);
    }
    // End from cursor 0 does move and reports the change at both layers.
    let mut fed = wave28_primed_ab_end();
    fed.feed_byte(0x01);
    let fev = fed.feed_byte(0x05);
    assert!(fev.line_changed && fed.cursor() == 2);
    let mut routed = wave28_primed_ab_end();
    routed.feed_byte(0x01);
    assert_eq!(routed.route_byte(0x05), KeyRoute::Editor(fev));
    wave28_assert_same_editor(&fed, &routed, "end-from-home");
}

#[test]
fn wave28_full_line_table_fallback_full_partition_exhaustive() {
    // All 256 bytes again on a full 128-byte line. Handled bytes stay
    // editor-owned with the same event at both layers (insert is a
    // no-op, erase frees a byte, submit commits 128 bytes); every
    // declined byte routes FallbackFull and is stored by neither layer.
    let mut full_count = 0usize;
    let mut editor_count = 0usize;
    for b in 0u8..=0xFF {
        let handled = matches!(b, 0x01 | 0x03 | 0x05 | 0x08 | 0x0C | 0x7F | b'\n' | b'\r' | 0x1B)
            || (0x20..=0x7E).contains(&b);
        let mut fed = wave28_full();
        let fev = fed.feed_byte(b);
        let mut routed = wave28_full();
        let route = routed.route_byte(b);
        if handled {
            editor_count += 1;
            assert_eq!(route, KeyRoute::Editor(fev), "full-line route 0x{b:02x}");
            wave28_assert_same_editor(&fed, &routed, "full-line partition");
            match b {
                0x01 => {
                    assert!(fev.line_changed && routed.cursor() == 0 && routed.len() == LINE_MAX);
                }
                0x05 => {
                    assert_eq!(fev, wave28_none());
                    assert_eq!(routed.cursor(), LINE_MAX);
                }
                0x03 => {
                    assert!(fev.aborted && fev.line_changed && routed.is_empty());
                }
                0x0C => {
                    assert!(fev.clear_screen && routed.len() == LINE_MAX);
                }
                0x08 | 0x7F => {
                    assert!(fev.line_changed);
                    assert_eq!(routed.len(), LINE_MAX - 1);
                    assert_eq!(routed.cursor(), LINE_MAX - 1);
                }
                b'\n' | b'\r' => {
                    assert!(fev.submitted && fev.line_changed);
                    assert_eq!(wave28_submitted_bytes(&routed).unwrap().len(), LINE_MAX);
                    assert_eq!(routed.history_len(), 1);
                    assert!(routed.is_empty());
                }
                0x1B => {
                    assert_eq!(fev, wave28_none());
                    assert!(routed.has_pending_escape() && routed.len() == LINE_MAX);
                }
                _ => {
                    // Printable insert at capacity: owned no-op.
                    assert_eq!(fev, wave28_none(), "full insert 0x{b:02x}");
                    assert_eq!(routed.len(), LINE_MAX);
                    assert!(routed.line().iter().all(|&c| c == b'a'));
                }
            }
        } else {
            full_count += 1;
            assert_eq!(fev, wave28_none(), "full-line feed declined 0x{b:02x}");
            assert_eq!(fed.len(), LINE_MAX);
            assert_eq!(
                route,
                KeyRoute::FallbackFull,
                "declined byte 0x{b:02x} at full line"
            );
            assert_eq!(routed.len(), LINE_MAX);
            assert!(routed.line().iter().all(|&c| c == b'a'));
            assert_eq!(routed.cursor(), LINE_MAX);
            assert!(!routed.has_pending_escape());
        }
        assert!(fed.check_invariant() && routed.check_invariant());
        assert!(!routed.line().contains(&0x1B));
    }
    assert_eq!(editor_count, 104, "handled at full line");
    assert_eq!(full_count, 152, "fallback-full at full line");
}

#[test]
fn wave28_ground_framing_lookalikes_insert_literally_wave28() {
    // At ground the framing lookalikes are ordinary printables: they
    // insert literally through both layers and open no sequence. Only
    // a preceding ESC gives them framing meaning (next test).
    for b in [b'[', b'O', b'A', b'B', b'C', b'D'] {
        let mut fed = LineEditor::new();
        let fev = fed.feed_byte(b);
        assert!(fev.line_changed && !fed.has_pending_escape(), "feed lookalike 0x{b:02x}");
        assert_eq!(fed.line(), &[b]);
        assert_eq!(fed.cursor(), 1);
        let mut routed = LineEditor::new();
        assert_eq!(routed.route_byte(b), KeyRoute::Editor(fev));
        assert_eq!(routed.line(), &[b]);
        assert!(!routed.has_pending_escape());
    }
    // A literal bracket-A pair typed at ground is data, not Up recall:
    // history stays empty and no recall detaches anything.
    let mut routed = LineEditor::new();
    routed.route_byte(b'[');
    routed.route_byte(b'A');
    assert_eq!(routed.line(), b"[A");
    assert_eq!(routed.history_len(), 0);
    assert!(!routed.is_browsing());
    assert!(routed.check_invariant());
}

#[test]
fn wave28_esc_state_every_byte_editor_owned_and_matches_feed() {
    // Second byte after a lone ESC, all 256 values. Escape traffic is
    // editor-owned by construction, so route must never fall back here
    // even for the 152 ground-declined bytes: the ESC drops, the byte
    // is reprocessed as a fresh keystroke, and a declined byte is
    // swallowed (line untouched), never fallback-stored. The bracket
    // and O open a pending CSI or SS3 instead of inserting.
    for b in 0u8..=0xFF {
        let mut routed = wave28_primed_ab_end();
        assert_eq!(routed.route_byte(0x1B), KeyRoute::Editor(wave28_none()));
        assert!(routed.has_pending_escape());
        let mut fed = wave28_primed_ab_end();
        assert_eq!(fed.feed_byte(0x1B), wave28_none());
        let fev = fed.feed_byte(b);
        let route = routed.route_byte(b);
        match route {
            KeyRoute::Editor(ev) => assert_eq!(ev, fev, "ESC-state byte 0x{b:02x}"),
            other => panic!("ESC-state byte 0x{b:02x} fell back: {other:?}"),
        }
        wave28_assert_same_editor(&fed, &routed, "esc-state");
        if b == b'[' || b == b'O' {
            assert_eq!(fev, wave28_none(), "ESC-state opener 0x{b:02x}");
            assert!(routed.has_pending_escape(), "opener 0x{b:02x} must stay pending");
            assert_eq!(routed.line(), b"ab");
            assert_eq!(routed.cursor(), 2);
        } else {
            // Every other byte lands exactly as the grounded action on
            // the same primed editor (ESC restarts pending, handled
            // bytes act, declined bytes are swallowed no-ops).
            wave28_check_primed_ab_action(b, fev, &fed);
        }
        assert!(!routed.line().contains(&0x1B));
    }
}

#[test]
fn wave28_csi_state_every_byte_editor_owned_and_matches_feed() {
    // Third byte inside a CSI (ESC [ then b), all 256 values, on a
    // primed editor with history "old", line "ab", cursor 1. Route is
    // always Editor and identical to feed. Class contract: parameter
    // bytes 0x20..=0x3F stay pending and swallow printables that would
    // insert at ground; final bytes 0x40..=0x7E dispatch only A, B, C,
    // D and swallow the rest without inserting; ESC restarts pending;
    // other C0 bytes abort the CSI and reprocess as fresh keystrokes;
    // DEL and high bytes abort and swallow (DEL does not erase here).
    for b in 0u8..=0xFF {
        let mut routed = wave28_primed_history_ab_mid();
        assert_eq!(routed.route_byte(0x1B), KeyRoute::Editor(wave28_none()));
        assert_eq!(routed.route_byte(b'['), KeyRoute::Editor(wave28_none()));
        assert!(routed.has_pending_escape());
        let mut fed = wave28_primed_history_ab_mid();
        fed.feed_byte(0x1B);
        fed.feed_byte(b'[');
        let fev = fed.feed_byte(b);
        let route = routed.route_byte(b);
        match route {
            KeyRoute::Editor(ev) => assert_eq!(ev, fev, "CSI-state byte 0x{b:02x}"),
            other => panic!("CSI-state byte 0x{b:02x} fell back: {other:?}"),
        }
        wave28_assert_same_editor(&fed, &routed, "csi-state");
        if (0x20..=0x3F).contains(&b) {
            assert_eq!(fev, wave28_none(), "CSI param 0x{b:02x}");
            assert!(routed.has_pending_escape(), "CSI param 0x{b:02x} must stay pending");
            assert_eq!(routed.line(), b"ab");
            assert_eq!(routed.cursor(), 1);
        } else if (0x40..=0x7E).contains(&b) {
            assert!(!routed.has_pending_escape(), "CSI final 0x{b:02x} must close");
            match b {
                b'A' => {
                    assert!(fev.line_changed);
                    assert_eq!(routed.line(), b"old");
                    assert_eq!(routed.cursor(), 3);
                    assert!(routed.is_browsing());
                }
                b'B' => {
                    assert_eq!(fev, wave28_none());
                    assert_eq!(routed.line(), b"ab");
                    assert_eq!(routed.cursor(), 1);
                }
                b'C' => {
                    assert!(fev.line_changed);
                    assert_eq!(routed.line(), b"ab");
                    assert_eq!(routed.cursor(), 2);
                }
                b'D' => {
                    assert!(fev.line_changed);
                    assert_eq!(routed.line(), b"ab");
                    assert_eq!(routed.cursor(), 0);
                }
                _ => {
                    assert_eq!(fev, wave28_none(), "unknown CSI final 0x{b:02x}");
                    assert_eq!(routed.line(), b"ab", "final 0x{b:02x} must not insert");
                    assert_eq!(routed.cursor(), 1);
                }
            }
        } else if b == 0x1B {
            assert_eq!(fev, wave28_none());
            assert!(routed.has_pending_escape());
            assert_eq!(routed.line(), b"ab");
            assert_eq!(routed.cursor(), 1);
        } else if b < 0x20 {
            // CSI aborted, byte reprocessed at ground: identical to a
            // parallel grounded feed on the same primed editor. Tab
            // lands as a swallowed no-op, still Editor, never stored.
            let mut ground = wave28_primed_history_ab_mid();
            let gev = ground.feed_byte(b);
            assert_eq!(fev, gev, "CSI reprocess 0x{b:02x}");
            wave28_assert_same_editor(&ground, &routed, "csi-reprocess");
            assert!(!routed.has_pending_escape());
        } else {
            // DEL (0x7F) and high bytes: abort and swallow.
            assert_eq!(fev, wave28_none(), "CSI swallow 0x{b:02x}");
            assert!(!routed.has_pending_escape());
            assert_eq!(routed.line(), b"ab", "CSI swallow 0x{b:02x} must not store");
            assert_eq!(routed.cursor(), 1);
        }
        assert!(!routed.line().contains(&0x1B));
    }
}

#[test]
fn wave28_ss3_state_every_byte_editor_owned_and_matches_feed() {
    // Third byte inside an SS3 (ESC O then b), all 256 values, same
    // primed editor as the CSI sweep. Route is always Editor and
    // identical to feed. A, B, C, D dispatch as arrows; ESC restarts
    // pending; other C0 bytes abort and reprocess at ground; every
    // remaining byte (unknown finals, DEL, high bytes) aborts and is
    // swallowed as framing, never inserted and never fallback-stored.
    for b in 0u8..=0xFF {
        let mut routed = wave28_primed_history_ab_mid();
        assert_eq!(routed.route_byte(0x1B), KeyRoute::Editor(wave28_none()));
        assert_eq!(routed.route_byte(b'O'), KeyRoute::Editor(wave28_none()));
        assert!(routed.has_pending_escape());
        let mut fed = wave28_primed_history_ab_mid();
        fed.feed_byte(0x1B);
        fed.feed_byte(b'O');
        let fev = fed.feed_byte(b);
        let route = routed.route_byte(b);
        match route {
            KeyRoute::Editor(ev) => assert_eq!(ev, fev, "SS3-state byte 0x{b:02x}"),
            other => panic!("SS3-state byte 0x{b:02x} fell back: {other:?}"),
        }
        wave28_assert_same_editor(&fed, &routed, "ss3-state");
        match b {
            b'A' => {
                assert!(fev.line_changed);
                assert_eq!(routed.line(), b"old");
                assert_eq!(routed.cursor(), 3);
                assert!(routed.is_browsing());
                assert!(!routed.has_pending_escape());
            }
            b'B' => {
                assert_eq!(fev, wave28_none());
                assert_eq!(routed.line(), b"ab");
                assert_eq!(routed.cursor(), 1);
                assert!(!routed.has_pending_escape());
            }
            b'C' => {
                assert!(fev.line_changed);
                assert_eq!(routed.line(), b"ab");
                assert_eq!(routed.cursor(), 2);
                assert!(!routed.has_pending_escape());
            }
            b'D' => {
                assert!(fev.line_changed);
                assert_eq!(routed.line(), b"ab");
                assert_eq!(routed.cursor(), 0);
                assert!(!routed.has_pending_escape());
            }
            0x1B => {
                assert_eq!(fev, wave28_none());
                assert!(routed.has_pending_escape());
                assert_eq!(routed.line(), b"ab");
                assert_eq!(routed.cursor(), 1);
            }
            0x00..=0x1F => {
                let mut ground = wave28_primed_history_ab_mid();
                let gev = ground.feed_byte(b);
                assert_eq!(fev, gev, "SS3 reprocess 0x{b:02x}");
                wave28_assert_same_editor(&ground, &routed, "ss3-reprocess");
                assert!(!routed.has_pending_escape());
            }
            _ => {
                assert_eq!(fev, wave28_none(), "SS3 swallow 0x{b:02x}");
                assert_eq!(routed.line(), b"ab", "SS3 swallow 0x{b:02x} must not insert");
                assert_eq!(routed.cursor(), 1);
                assert!(!routed.has_pending_escape());
            }
        }
        assert!(!routed.line().contains(&0x1B));
    }
}

// Wave47 (Lane 1): leading-space / spaces-only submit robustness.
// Before this, "  help" and "  ls" submitted verbatim and fell to
// Unknown in the guest exact-byte dispatch (while parse_ls itself
// accepts leading spaces), and a spaces-only line echoed as an
// Unknown command and polluted history. Submit now strips leading
// spaces only; interior/trailing spacing stays verbatim.
#[test]
fn wave47_leading_spaces_stripped_at_submit() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"  help");
    assert_eq!(submit(&mut ed), b"help");
    assert_eq!(ed.history_len(), 1);
    assert_eq!(ed.history_entry(0), Some(b"help".as_slice()));
    // Routed path (guest wiring) behaves identically.
    let mut ed = LineEditor::new();
    assert_eq!(routed_line_submit(&mut ed, b"   ls /"), b"ls /");
    // Interior and trailing spaces are payload, preserved verbatim.
    let mut ed = LineEditor::new();
    typed(&mut ed, b"  echo   hi  ");
    assert_eq!(submit(&mut ed), b"echo   hi  ");
}

#[test]
fn wave47_spaces_only_line_submits_empty_without_history() {
    let mut ed = LineEditor::new();
    typed(&mut ed, b"help");
    assert_eq!(submit(&mut ed), b"help");
    assert_eq!(ed.history_len(), 1);
    typed(&mut ed, b"     ");
    assert_eq!(submit(&mut ed), b"");
    // No history pollution; recall still yields the real command.
    assert_eq!(ed.history_len(), 1);
    assert_eq!(ed.history_entry(0), Some(b"help".as_slice()));
    assert!(ed.is_empty() && ed.cursor() == 0 && ed.check_invariant());
    // A full 128-space line is likewise an empty submit, no panic.
    let mut ed = LineEditor::new();
    for _ in 0..200 {
        ed.feed_byte(b' ');
    }
    assert_eq!(ed.len(), LINE_MAX);
    assert_eq!(submit(&mut ed), b"");
    assert_eq!(ed.history_len(), 0);
}

// Wave47 (Lane 1, trailing-space follow-up): exact-byte verbs with
// trailing spaces ("help ", "mem ", "ps ", "cap ") submitted verbatim
// and fell to Unknown in guest dispatch, while ls/cat parsers and the
// "echo " prefix already tolerated them. Submit now strips trailing
// spaces too — except on an "echo " line, where they are payload.
#[test]
fn wave47_trailing_spaces_stripped_at_submit() {
    for (typed_line, want, outcome) in [
        (b"help ".as_slice(), b"help".as_slice(), "help"),
        (b"help    ".as_slice(), b"help".as_slice(), "help"),
        (b"mem ".as_slice(), b"mem".as_slice(), "mem"),
        (b"ps  ".as_slice(), b"ps".as_slice(), "ps"),
        (b"cap ".as_slice(), b"cap".as_slice(), "cap"),
        (b"ls ".as_slice(), b"ls".as_slice(), "ls"),
        (b"ls /a   ".as_slice(), b"ls /a".as_slice(), "ls"),
        (b"cat /f  ".as_slice(), b"cat /f".as_slice(), "cat"),
        // Leading + trailing together canonicalize to the bare verb.
        (b"  help  ".as_slice(), b"help".as_slice(), "help"),
        // Unknown verbs canonicalize too; still Unknown, cleaner echo.
        (b"foo   ".as_slice(), b"foo".as_slice(), "unknown"),
    ] {
        let mut ed = LineEditor::new();
        typed(&mut ed, typed_line);
        let submitted = submit(&mut ed);
        assert_eq!(submitted, want, "submit of {typed_line:?}");
        assert_eq!(dispatch_outcome(&submitted), outcome);
        // History holds the canonical form, not the padded typing.
        assert_eq!(ed.history_entry(0), Some(want));
    }
    // Routed path (guest wiring) behaves identically.
    let mut ed = LineEditor::new();
    assert_eq!(routed_line_submit(&mut ed, b"help "), b"help");
}

#[test]
fn wave47_echo_trailing_spaces_are_payload_verbatim() {
    // Payload trailing spaces survive submit byte-exact.
    let mut ed = LineEditor::new();
    typed(&mut ed, b"echo hi  ");
    assert_eq!(submit(&mut ed), b"echo hi  ");
    assert_eq!(ed.history_entry(0), Some(b"echo hi  ".as_slice()));
    // "echo" + spaces only: payload is spaces, preserved (guest
    // prints them), not collapsed to bare echo.
    let mut ed = LineEditor::new();
    typed(&mut ed, b"echo   ");
    let submitted = submit(&mut ed);
    assert_eq!(submitted, b"echo   ");
    assert_eq!(dispatch_outcome(&submitted), "echo-msg");
    // Leading strip still applies before the echo check.
    let mut ed = LineEditor::new();
    typed(&mut ed, b"  echo hi ");
    assert_eq!(submit(&mut ed), b"echo hi ");
    // A verb merely starting with "echo" is not payload-bearing.
    let mut ed = LineEditor::new();
    typed(&mut ed, b"echox  ");
    assert_eq!(submit(&mut ed), b"echox");
}

#[test]
fn wave47_help_lists_exactly_the_dispatchable_verbs() {
    // Every help line in production, verbatim, in order. The ls/cat
    // lines live in shell_filecmds (HELP_LS/HELP_CAT); the rest are
    // literals in the guest help arm. Argument shapes in help must
    // match dispatch: [msg]/[path] optional, <path> required, and
    // help/mem/ps/cap take no argument at all.
    let main = crate::source_pins::read_anchor("init/src/main.rs");
    let help_start = main.find("Available commands:").expect("help header");
    let help_end = main[help_start..]
        .find("b\"echo \"")
        .map(|i| help_start + i)
        .expect("help arm end");
    let help = &main[help_start..help_end];
    for line in [
        "  help          Show this help message\\r\\n",
        "  echo [msg]    Echo the message back\\r\\n",
        "  mem           Show memory and system telemetry\\r\\n",
        "  ps            Show static threads layout\\r\\n",
        "  cap           Show capability slots layout\\r\\n",
    ] {
        assert_eq!(help.matches(line).count(), 1, "help line {line:?}");
    }
    assert_eq!(
        super::init_shell_filecmds::HELP_LS,
        b"  ls [path]     List directory entries (VFS conditional)\r\n".as_slice()
    );
    assert_eq!(
        super::init_shell_filecmds::HELP_CAT,
        b"  cat <path>    Show file contents (VFS conditional)\r\n".as_slice()
    );
    // Each listed verb dispatches, in each form help advertises.
    for (line, outcome) in [
        (b"help".as_slice(), "help"),
        (b"echo".as_slice(), "echo-bare"),
        (b"echo hi".as_slice(), "echo-msg"),
        (b"mem".as_slice(), "mem"),
        (b"ps".as_slice(), "ps"),
        (b"cap".as_slice(), "cap"),
        (b"ls".as_slice(), "ls"),
        (b"ls /".as_slice(), "ls"),
        (b"cat /f".as_slice(), "cat"),
    ] {
        assert_eq!(dispatch_outcome(line), outcome, "dispatch {line:?}");
    }
    // No-arg verbs reject arguments (help shows none); cat's path is
    // required by the parser even though the arm dispatches bare.
    for line in [b"help x".as_slice(), b"mem x".as_slice(), b"ps x".as_slice(), b"cap x".as_slice()] {
        assert_eq!(dispatch_outcome(line), "unknown", "arg form {line:?}");
    }
    assert_eq!(dispatch_outcome(b"cat"), "cat");
    assert!(super::init_shell_filecmds::parse_cat(b"cat").is_err());
    assert!(super::init_shell_filecmds::parse_ls(b"ls").is_ok());
    // Nothing dispatchable is hidden from help: common unlisted
    // verbs stay Unknown.
    for line in [
        b"clear".as_slice(),
        b"exit".as_slice(),
        b"quit".as_slice(),
        b"version".as_slice(),
        b"pwd".as_slice(),
        b"cd /".as_slice(),
        b"write /f x".as_slice(),
        b"mkdir /d".as_slice(),
        b"rm /f".as_slice(),
    ] {
        assert_eq!(dispatch_outcome(line), "unknown", "unlisted {line:?}");
    }
}

#[test]
fn wave47_ps_cap_output_is_honestly_labelled() {
    // ps has no live source: no SYS_TCB enumeration/state/priority
    // query in the ABI and the shell holds no other threads' TCB
    // caps, so it must label itself static and must not print
    // invented TID/PRIO rows. cap prints the init-known layout,
    // including the VFS grant slots 12/13. mem is the live one
    // (telemetry page counters).
    let main = crate::source_pins::read_anchor("init/src/main.rs");
    let ps_start = main.find("Static thread layout (expected, not live)").expect("ps header");
    let cap_start = main.find("Shell capability slots (init-known layout)").expect("cap header");
    let ls_start = main[cap_start..].find("b\"ls\"").map(|i| cap_start + i).expect("ls arm");
    let ps = &main[ps_start..cap_start];
    let cap = &main[cap_start..ls_start];
    for line in [
        "no thread-enumeration ABI yet",
        "keyboard_driver",
        "console_server",
        "interactive_shell (this shell)",
        "TID/PRIO/state need a kernel query ABI",
    ] {
        assert!(ps.contains(line), "ps line {line:?}");
    }
    for invented in ["Active system threads", "TID  PRIO", "128  idle", "140  init-tx"] {
        assert!(!ps.contains(invented), "ps must not claim {invented:?}");
    }
    for line in [
        "Slot 0:  CSpace Root (radix 6)",
        "Slot 10/11: Wait / Console Signal Notif",
        "Slot 12/13: VFS Endpoint / Reply (grant)",
    ] {
        assert!(cap.contains(line), "cap line {line:?}");
    }
    assert!(!cap.contains("Console Signal Endpoint"), "slot 11 is a notification");
    // The ABI gap is documented at the ps arm for Lane 3.
    assert!(main.contains("Lane 3 gap: a capability-gated thread query"));
}

#[test]
fn wave47_mem_telemetry_layout_and_digit_bound_pinned() {
    // mem reads TelemetryData directly at the fixed user VA. The page
    // has no magic/version word, so pin the repr(C) layout the shell
    // offsets assume, and pin that init defines the VA exactly once
    // (shell arm + validators share it; kernel loader/vmm map the
    // same VA read-only PRESENT|USER in every vspace).
    use crate::syscall_abi::TelemetryData;
    assert_eq!(core::mem::size_of::<TelemetryData>(), 64);
    assert_eq!(core::mem::align_of::<TelemetryData>(), 8);
    assert_eq!(core::mem::offset_of!(TelemetryData, context_switches), 0);
    assert_eq!(core::mem::offset_of!(TelemetryData, syscall_count), 8);
    assert_eq!(core::mem::offset_of!(TelemetryData, page_faults), 16);
    assert_eq!(core::mem::offset_of!(TelemetryData, cpu_ticks), 24);
    assert_eq!(
        core::mem::offset_of!(TelemetryData, context_switches_cores),
        32
    );

    let main = crate::source_pins::read_anchor("init/src/main.rs");
    assert_eq!(
        main.matches("const TELEMETRY_USER_VA: usize = 0x7FFF_FF00_0000;")
            .count(),
        1,
        "telemetry VA defined once"
    );
    assert_eq!(
        main.matches("TELEMETRY_USER_VA as *const TelemetryData")
            .count(),
        3,
        "mem arm + two validators share the VA const"
    );
    assert_eq!(
        main.matches("0x7FFF_FF00_0000 as *const TelemetryData")
            .count(),
        0,
        "no raw telemetry VA literals left to drift"
    );
    // Compile-time layout asserts guard the guest build itself.
    assert!(main.contains("offset_of!(TelemetryData, cpu_ticks) == 24"));

    // shell_print_u64 formats into a 20-byte stack buffer counting
    // down from idx 20. u64::MAX is exactly 20 digits, so the bound
    // is tight but never underflows; pin the arithmetic mirror.
    for (val, digits) in [(0u64, 1usize), (9, 1), (10, 2), (u64::MAX, 20)] {
        let mut v = val;
        let mut idx = 20usize;
        if v == 0 {
            idx -= 1;
        }
        while v > 0 {
            idx -= 1;
            v /= 10;
        }
        assert_eq!(20 - idx, digits, "digit count for {val}");
    }
}

#[test]
fn wave47_error_messages_are_distinct_and_accurate() {
    // Audit (wave47): each failure class renders its own accurate
    // line. The one genuine gap was control bytes in a path: the
    // shell parser accepted them (only NUL refused), the VFS server
    // refuses < 0x20, and the guest collapsed that refusal into the
    // conditional "VFS unavailable" notice. check_path now mirrors
    // the server rule, so the distinct Invalid path line renders.
    for (line, cmd, shown, want) in [
        (
            &b"ls /a\tb"[..],
            &b"ls"[..],
            &b"/a\tb"[..],
            &b"ls: /a?b: Invalid path\r\n"[..],
        ),
        (
            &b"cat /a\x01b"[..],
            &b"cat"[..],
            &b"/a\x01b"[..],
            &b"cat: /a?b: Invalid path\r\n"[..],
        ),
        (
            &b"cat"[..],
            &b"cat"[..],
            &b""[..],
            &b"cat: missing path. Usage: cat <path>\r\n"[..],
        ),
        (
            &b"ls /a /b"[..],
            &b"ls"[..],
            &b"/a"[..],
            &b"Usage: ls [path]\r\n"[..],
        ),
        (
            &b"cat /a /b"[..],
            &b"cat"[..],
            &b"/a"[..],
            &b"Usage: cat <path>\r\n"[..],
        ),
    ] {
        let parsed = if cmd == b"cat" {
            parse_cat(line)
        } else {
            parse_ls(line)
        };
        let err = parsed.expect_err("line must refuse");
        let out = fc_collect(|emit| write_error(emit, cmd, shown, err));
        assert_eq!(out, want, "line {line:?}");
    }
    // Backend reasons stay pairwise distinct (missing vs permission
    // vs is-directory vs not-directory vs I/O), each naming the path.
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for err in [
        FileCmdError::NotFound,
        FileCmdError::Denied,
        FileCmdError::IsDirectory,
        FileCmdError::NotDirectory,
        FileCmdError::Io,
    ] {
        let out = fc_collect(|emit| write_error(emit, b"cat", b"/x", err));
        assert!(out.starts_with(b"cat: /x: "), "{err:?}: {out:?}");
        assert!(!seen.contains(&out), "duplicate message for {err:?}");
        seen.push(out);
    }
    // Unknown verbs and echo stay on their own dispatch arms.
    assert_eq!(dispatch_outcome(b"frobnicate /x"), "unknown");
    assert_eq!(dispatch_outcome(b"echo hi"), "echo-msg");
}
