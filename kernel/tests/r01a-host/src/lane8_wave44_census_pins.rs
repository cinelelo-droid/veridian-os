//! Lane 8 Wave-44 census pins (base 632ae66b5): measured
//! truth in init/src/main.rs locking the cat data-loop
//! shape landed in wave43. In the cat arm,
//! shell_write_char stands 3 times (emit closure, one
//! comment mention, verbatim data loop); inside the
//! `while i < data_len` loop it stands once, with the
//! data_buf[i] call. The cat arm sends Read once and
//! Close once file-wide (exact send shapes); the ls arm
//! sends neither. The open_handle.is_valid gate stands
//! once file-wide, left of the Read send, distinct from
//! the receiver raw()==0 rejection. The printed gate
//! triple (init false, set true, if !printed) stands
//! once in cat and once in ls. No discrepancy against
//! the wave43 pins was measured. Test-only: QEMU absent,
//! TESTED only.

use crate::source_pins;

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = src[start..]
        .find(end_anchor)
        .unwrap_or_else(|| panic!("window end anchor"))
        + start;
    &src[start..end]
}

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("anchor must exist"))
}

const LS_ARM: &str = r#"raw_eq(cmd_ptr, cmd_len, &raw const *b"ls" as *const u8, 2)"#;
const CAT_ARM: &str = r#"raw_eq(cmd_ptr, cmd_len, &raw const *b"cat" as *const u8, 3)"#;
const UNKNOWN: &str = r#"&raw const *b"Unknown command: '"#;

// ---------------------------------------------------------------------
// (1) shell_write_char in the cat data loop. Cat arm total
// is 3 (emit closure chunk call, comment mention, data
// loop call); the while-data_len window and the cat read
// loop each hold the single data_buf[i] call. ls has no
// data loop: its one call is the emit closure.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_census_shell_write_char_data_loop_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let ec = window(&main, "fn execute_command", "fn shell_main(");
    let ls_arm = window(&main, LS_ARM, CAT_ARM);
    let cat_arm = window(&main, CAT_ARM, UNKNOWN);
    let data_loop = window(&cat_arm, "while i < data_len {", "printed = true;");
    let read_loop = window(&cat_arm, "loop {", "let close_outcome");
    assert_eq!(count(&cat_arm, "shell_write_char"), 3, "cat-arm shell_write_char census (emit closure plus comment plus data loop)");
    assert_eq!(count(&data_loop, "shell_write_char"), 1, "cat data-loop shell_write_char census");
    assert_eq!(count(&data_loop, "shell_write_char(shell_shmem, data_buf[i])"), 1, "cat data-loop verbatim call census");
    assert_eq!(count(&read_loop, "shell_write_char"), 1, "cat read-loop shell_write_char census");
    assert_eq!(count(&read_loop, "shell_write_char(shell_shmem, data_buf[i])"), 1, "cat read-loop verbatim call census");
    assert_eq!(count(&cat_arm, "shell_write_char(shell_shmem, chunk[i])"), 1, "cat-arm emit-closure call census");
    assert_eq!(count(&ls_arm, "shell_write_char"), 1, "ls-arm shell_write_char census (emit closure only, no data loop)");
    assert_eq!(count(&ls_arm, "shell_write_char(shell_shmem, data_buf[i])"), 0, "ls-arm verbatim data call census");
    assert_eq!(count(&ec, "shell_write_char"), 4, "shell_write_char census in execute_command window");
    assert_eq!(count(&main, "fn shell_write_char"), 1, "shell_write_char definition census file-wide in main");
    assert_eq!(count(&main, "shell_write_char"), 15, "shell_write_char naming census file-wide in main (definition plus 13 calls plus 1 cat comment mention, wave47)");
    assert!(idx(&cat_arm, "shell_write_char(shell_shmem, data_buf[i])") < idx(&cat_arm, "printed = true;"), "order: verbatim data loop before printed set");
}

// ---------------------------------------------------------------------
// (2) VfsOpcode::Read/Close send census in the cat arm.
// Exact send shapes stand once each in cat and file-wide;
// ls sends neither (its send is ReadDir). Qualified
// counts use the ", &[]" suffix so ReadDir cannot leak
// into the Read census as a prefix match.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_census_vfs_read_close_send_cat_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let ls_arm = window(&main, LS_ARM, CAT_ARM);
    let cat_arm = window(&main, CAT_ARM, UNKNOWN);
    assert_eq!(count(&cat_arm, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Read, &[], open_handle, SHELL_VFS_DATA_BUF_BYTES as u64)"), 1, "cat-arm Read send census");
    assert_eq!(count(&cat_arm, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Close, &[], open_handle, 0)"), 1, "cat-arm Close send census");
    assert_eq!(count(&cat_arm, "veridian_vfs_proto::ipc::VfsOpcode::Read, &[]"), 1, "cat-arm qualified Read send census");
    assert_eq!(count(&cat_arm, "veridian_vfs_proto::ipc::VfsOpcode::Close, &[]"), 1, "cat-arm qualified Close send census");
    assert_eq!(count(&ls_arm, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Read, &[], open_handle, SHELL_VFS_DATA_BUF_BYTES as u64)"), 0, "ls-arm Read send census");
    assert_eq!(count(&ls_arm, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Close, &[], open_handle, 0)"), 0, "ls-arm Close send census");
    assert_eq!(count(&ls_arm, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::ReadDir, path, veridian_vfs_proto::types::VfsHandle::new(0), 0)"), 1, "ls-arm ReadDir send census (contrast)");
    assert_eq!(count(&main, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Read, &[], open_handle, SHELL_VFS_DATA_BUF_BYTES as u64)"), 1, "Read send census file-wide in main");
    assert_eq!(count(&main, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Close, &[], open_handle, 0)"), 1, "Close send census file-wide in main");
    assert!(idx(&cat_arm, "VfsOpcode::Read, &[]") < idx(&cat_arm, "VfsOpcode::Close, &[]"), "order: cat Read send before Close send");
    assert!(idx(&cat_arm, "VfsOpcode::Close, &[]") < idx(&cat_arm, "if !printed"), "order: cat Close send before printed gate");
}

// ---------------------------------------------------------------------
// (3) open_handle.is_valid gate census. The full gate
// stands once in cat and once file-wide; is_valid itself
// stands once file-wide. Distinct receiver gate: the
// try_recv INVALID rejection is open_handle.raw() == 0,
// also once file-wide, and is not the cat gate. In cat,
// open_handle is named 4 times (pattern field, gate,
// Read send, Close send).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_census_open_handle_is_valid_gate_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let ls_arm = window(&main, LS_ARM, CAT_ARM);
    let cat_arm = window(&main, CAT_ARM, UNKNOWN);
    assert_eq!(count(&cat_arm, "open_handle.is_valid()"), 1, "cat-arm is_valid gate census");
    assert_eq!(count(&cat_arm, "result_code.raw() == 0 && open_handle.is_valid()"), 1, "cat-arm full gate census");
    assert_eq!(count(&ls_arm, "open_handle.is_valid()"), 0, "ls-arm is_valid gate census");
    assert_eq!(count(&main, "open_handle.is_valid()"), 1, "is_valid gate census file-wide in main");
    assert_eq!(count(&main, "is_valid"), 1, "is_valid naming census file-wide in main");
    assert_eq!(count(&main, "if open_handle.raw() == 0"), 1, "receiver INVALID rejection gate census file-wide in main (distinct from cat gate)");
    assert_eq!(count(&cat_arm, "open_handle.raw() == 0"), 0, "cat-arm receiver rejection census");
    assert_eq!(count(&cat_arm, "open_handle"), 4, "cat-arm open_handle naming census (pattern, gate, Read send, Close send)");
    assert!(idx(&cat_arm, "open_handle.is_valid()") < idx(&cat_arm, "VfsOpcode::Read, &[]"), "order: is_valid gate before Read send");
}

// ---------------------------------------------------------------------
// (4) printed gate census in the cat arm. The triple
// (init false, set true after the data loop, if !printed
// guarding the cat conditional notice) stands once in
// cat; ls carries the same triple for its own notice.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_census_printed_gate_cat_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let ec = window(&main, "fn execute_command", "fn shell_main(");
    let ls_arm = window(&main, LS_ARM, CAT_ARM);
    let cat_arm = window(&main, CAT_ARM, UNKNOWN);
    assert_eq!(count(&cat_arm, "printed"), 3, "cat-arm printed naming census");
    assert_eq!(count(&cat_arm, "let mut printed = false;"), 1, "cat-arm printed init census");
    assert_eq!(count(&cat_arm, "printed = true;"), 1, "cat-arm printed set census");
    assert_eq!(count(&cat_arm, "if !printed {"), 1, "cat-arm printed gate census");
    assert_eq!(count(&cat_arm, "if !printed {\n                    shell_filecmds::write_conditional(&mut emit, b\"cat\")"), 1, "cat-arm printed gate plus conditional notice census");
    assert_eq!(count(&cat_arm, "write_conditional(&mut emit, b\"cat\")"), 1, "cat-arm conditional notice census");
    assert_eq!(count(&ls_arm, "printed"), 3, "ls-arm printed naming census (same triple, contrast)");
    assert_eq!(count(&ls_arm, "write_conditional(&mut emit, b\"cat\")"), 0, "ls-arm cat conditional notice census");
    assert_eq!(count(&ec, "printed"), 6, "printed census in execute_command window (ls triple plus cat triple)");
    assert_eq!(count(&main, "printed"), 7, "printed naming census file-wide in main (execute_command triples plus one doc mention)");
    assert!(idx(&cat_arm, "let mut printed = false;") < idx(&cat_arm, "printed = true;"), "order: cat printed init before set");
    assert!(idx(&cat_arm, "printed = true;") < idx(&cat_arm, "if !printed"), "order: cat printed set before gate");
}
