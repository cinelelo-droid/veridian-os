//! Lane 8 Wave-44: cat error-path semantics pinning after
//! wave43 wiring (base 632ae66b5), against the cat arm in
//! init execute_command (shell_filecmds::parse_cat arm).
//! Verdicts, body-derived:
//! (1) Mid-loop failure after the first print keeps
//! printed=true, so the conditional notice is suppressed.
//! The print loop emits via shell_write_char BEFORE
//! `printed = true;`; a later Read send failure or a
//! non-Decoded / non-zero Read reply breaks the loop with
//! printed still true, and the post-loop `if !printed`
//! gate skips write_conditional. Bytes already emitted
//! cannot be retracted, so suppression-on-partial-output
//! is the honest behaviour (documented, not hidden): the
//! notice would falsely claim nothing was printed.
//! (2) Close is attempted only inside the valid-open-
//! handle block (`result_code.raw() == 0 &&
//! open_handle.is_valid()`): Open send failure, non-Decoded
//! Open reply, non-zero Open result, or invalid handle all
//! skip both the Read loop and the Close send. Inside the
//! block, Close is sent exactly once after the loop exits
//! (any break path) and its reply is drained only when
//! the Close send itself was Sent.
//! (3) Empty file: the first Read reply Decoded-ok with
//! data_len == 0 hits the zero/oversize break BEFORE the
//! print loop and before `printed = true;`, so printed
//! stays false and the conditional notice still fires
//! after the block. Same break guards data_len > buffer
//! (defensive; honest server caps at the buffer).
//! No body-proven defect: pins only, no production
//! change. TESTED only, never BOOTED; QEMU absent.

use crate::source_pins;

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor must exist after offset"))
        + from
}

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = find_after(src, start, end_anchor);
    &src[start..end]
}

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn pos(src: &str, needle: &str) -> usize {
    src.find(needle).expect("anchor must exist")
}

fn cat_arm(main: &str) -> &str {
    window(
        main,
        "match shell_filecmds::parse_cat(line)",
        "Err(e) => shell_filecmds::write_error",
    )
}

// ---------------------------------------------------------------------
// (1) Mid-loop failure after first print: printed stays
// true, notice suppressed; emitted bytes cannot retract.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_cat_midloop_failure_suppresses_notice_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let cat = cat_arm(&main);

    assert_eq!(count(cat, "let mut printed = false;"), 1, "cat printed init census");
    assert_eq!(count(cat, "printed = true;"), 1, "cat printed set census");
    assert_eq!(count(cat, "printed = false"), 1, "cat printed never reset after init census");
    assert_eq!(count(cat, "if !printed {"), 1, "cat printed gate census");
    assert_eq!(count(cat, "write_conditional(&mut emit, b\"cat\")"), 1, "cat conditional notice census");

    // Emission precedes the flag: bytes go out via
    // shell_write_char in the print loop, only then is
    // printed set. A later-iteration break therefore
    // leaves printed=true and nothing can retract bytes.
    let emit_at = pos(cat, "shell_write_char(shell_shmem, data_buf[i]);");
    let set_at = pos(cat, "printed = true;");
    assert!(emit_at < set_at, "print loop emits before printed=true");
    assert_eq!(count(cat, "while i < data_len {"), 1, "cat print loop census");

    // Both mid-loop failure exits break out of the loop
    // without touching printed: Read send not Sent, and
    // Read reply not Decoded-ok. Both sit after the
    // printed=true assignment in loop-body order, so on
    // any iteration after the first successful print they
    // exit with printed=true and the gate below skips the
    // notice.
    assert_eq!(count(cat, "if !matches!(read_outcome, ShellVfsSendOutcome::Sent { .. })"), 1, "cat mid-loop Read send-failure break census");
    assert_eq!(count(cat, "_ => break,"), 1, "cat mid-loop Read reply-failure break census");
    assert!(pos(cat, "if !matches!(read_outcome, ShellVfsSendOutcome::Sent { .. })") < emit_at, "send-failure break precedes print in loop body (later iterations keep printed=true)");
    assert!(pos(cat, "_ => break,") > set_at, "reply-failure break follows printed=true in loop body");

    // Short-read EOF break also follows printed=true:
    // a final partial buffer prints, sets the flag, then
    // breaks; notice correctly suppressed.
    assert_eq!(count(cat, "if data_len < SHELL_VFS_DATA_BUF_BYTES {"), 1, "cat short-read EOF break census");
    assert!(pos(cat, "if data_len < SHELL_VFS_DATA_BUF_BYTES {") > set_at, "short-read break after printed=true");

    // The only notice site is gated on !printed, after
    // the whole Open/loop/Close structure.
    assert!(pos(cat, "if !printed {") > pos(cat, "VfsOpcode::Close"), "printed gate after Close block");
}

// ---------------------------------------------------------------------
// (2) Close only inside the valid-open-handle block.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_cat_close_only_inside_valid_open_block_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let cat = cat_arm(&main);

    assert_eq!(count(cat, "if result_code.raw() == 0 && open_handle.is_valid() {"), 1, "cat valid-open guard census");
    assert_eq!(count(cat, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Close, &[], open_handle, 0)"), 1, "cat Close send census");
    assert_eq!(count(&main, "VfsOpcode::Close"), 1, "main-wide Close send census (no Close outside cat arm)");

    // Structure order: guard opens, Read loop runs, loop
    // exits on any path, Close sent once, reply drained
    // only if that send was Sent. Open-sent and Decoded
    // checks wrap the guard, so every Open failure path
    // (send fail, non-Decoded reply, non-zero result,
    // invalid handle) skips loop and Close alike.
    let guard_at = pos(cat, "if result_code.raw() == 0 && open_handle.is_valid() {");
    let loop_at = pos(cat, "loop {");
    let close_at = pos(cat, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Close, &[], open_handle, 0)");
    assert!(guard_at < loop_at && loop_at < close_at, "loop and Close both inside valid-open guard");

    let tail = &cat[close_at..];
    assert_eq!(count(tail, "if matches!(close_outcome, ShellVfsSendOutcome::Sent { .. })"), 1, "cat Close drain gate census");
    assert_eq!(count(tail, "let _ = shell_vfs_try_recv();"), 1, "cat Close reply drain census");
    assert!(pos(tail, "if matches!(close_outcome, ShellVfsSendOutcome::Sent { .. })") < pos(tail, "let _ = shell_vfs_try_recv();"), "Close reply drained only after Sent check");

    // Read loop is the guard's first occupant and uses
    // the open handle with the staging-cap aux0 each pass.
    assert_eq!(count(cat, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Read, &[], open_handle, SHELL_VFS_DATA_BUF_BYTES as u64)"), 1, "cat Read send census");
}

// ---------------------------------------------------------------------
// (3) Empty file: first Read data_len=0 breaks before
// printed=true, so the conditional notice still fires.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_cat_empty_file_notice_fires_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let cat = cat_arm(&main);

    assert_eq!(count(cat, "if data_len == 0 || data_len > SHELL_VFS_DATA_BUF_BYTES {"), 1, "cat zero/oversize EOF break census");

    // Order inside the Decoded-ok Read arm: zero/oversize
    // break comes first, then the print loop, then
    // printed=true, then the short-read break. A first
    // Read of length zero therefore breaks with printed
    // still at its init value false.
    let zero_break_at = pos(cat, "if data_len == 0 || data_len > SHELL_VFS_DATA_BUF_BYTES {");
    let print_at = pos(cat, "while i < data_len {");
    let set_at = pos(cat, "printed = true;");
    assert!(zero_break_at < print_at && print_at < set_at, "zero-length break precedes print and printed=true");

    // printed init (false) precedes the Open send, and
    // the sole notice site is the post-block !printed
    // gate: empty file reaches it with printed=false.
    assert!(pos(cat, "let mut printed = false;") < pos(cat, "VfsOpcode::Open"), "printed=false before Open send");
    assert_eq!(count(cat, "if !printed {"), 1, "cat printed gate census (empty-file path)");
    assert!(pos(cat, "if !printed {") > set_at, "notice gate after loop body");
}
