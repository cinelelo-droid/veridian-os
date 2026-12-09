//! Lane 1 Wave-4 host regression tests: shell line-editing + history model.
//!
//! The shared model in `init/src/shell_lineedit.rs` is exercised here by
//! path, so the future guest reader and these tests pin the same keystroke
//! semantics: every key in the contract, escape-sequence framing (whole,
//! split and partial CSI), cursor invariants after every byte, history
//! boundaries (exact capacity + overflow), and one scripted session.

use super::init_shell_lineedit::{HISTORY_CAP, LINE_MAX, LineEditor};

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
