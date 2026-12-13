//! Lane 8 Wave-45 census pins (base 40a59427e): measured
//! truth in init/src/main.rs. In the cat arm,
//! shell_vfs_try_send stands 3 times: Open once (exact
//! RDONLY shape), Read once inside the `loop {` read
//! loop (exact data-buf shape), Close once after the
//! loop (exact zero-aux shape); the ls arm sends only
//! ReadDir. The Decoded variant declares open_handle
//! once in the enum and constructs it once by shorthand
//! in shell_vfs_try_recv (named 11 times file-wide:
//! enum doc plus declaration, receiver init/assign/
//! raw-gate/shorthand, ls pattern, cat pattern/gate/
//! Read send/Close send). In the cat data loop
//! (`while i < data_len`), shell_write_char stands
//! once with the data_buf[i] call; cat total is 3
//! (emit closure, one comment mention, data loop).
//! Test-only: QEMU absent, TESTED only.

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
const OPEN_SEND: &str = "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Open, path, veridian_vfs_proto::types::VfsHandle::new(0), veridian_vfs_proto::types::OpenFlags::RDONLY.raw() as u64)";
const READ_SEND: &str = "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Read, &[], open_handle, SHELL_VFS_DATA_BUF_BYTES as u64)";
const CLOSE_SEND: &str = "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Close, &[], open_handle, 0)";
const READDIR_SEND: &str = "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::ReadDir, path, veridian_vfs_proto::types::VfsHandle::new(0), 0)";

// ---------------------------------------------------------------------
// (1) shell_vfs_try_send per-opcode census in the cat arm.
// Open 1 before the read loop, Read 1 inside it, Close 1
// after it; ls sends ReadDir only. File-wide naming is 5
// (definition plus four calls).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_census_vfs_try_send_cat_opcode_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let ls_arm = window(&main, LS_ARM, CAT_ARM);
    let cat_arm = window(&main, CAT_ARM, UNKNOWN);
    let read_loop = window(&cat_arm, "loop {", "let close_outcome");
    assert_eq!(count(&cat_arm, "shell_vfs_try_send("), 3, "cat-arm try_send call census (Open plus Read plus Close)");
    assert_eq!(count(&cat_arm, OPEN_SEND), 1, "cat-arm Open send census");
    assert_eq!(count(&cat_arm, READ_SEND), 1, "cat-arm Read send census");
    assert_eq!(count(&cat_arm, CLOSE_SEND), 1, "cat-arm Close send census");
    assert_eq!(count(&cat_arm, READDIR_SEND), 0, "cat-arm ReadDir send census");
    assert_eq!(count(&read_loop, "shell_vfs_try_send("), 1, "cat read-loop try_send call census");
    assert_eq!(count(&read_loop, READ_SEND), 1, "cat read-loop Read send census (Read is the looped send)");
    assert_eq!(count(&read_loop, OPEN_SEND), 0, "cat read-loop Open send census");
    assert_eq!(count(&read_loop, CLOSE_SEND), 0, "cat read-loop Close send census (Close is after the loop)");
    assert_eq!(count(&ls_arm, READDIR_SEND), 1, "ls-arm ReadDir send census (contrast)");
    assert_eq!(count(&ls_arm, OPEN_SEND), 0, "ls-arm Open send census");
    assert_eq!(count(&ls_arm, READ_SEND), 0, "ls-arm Read send census");
    assert_eq!(count(&ls_arm, CLOSE_SEND), 0, "ls-arm Close send census");
    assert_eq!(count(&main, "fn shell_vfs_try_send("), 1, "try_send definition census file-wide in main");
    assert_eq!(count(&main, "shell_vfs_try_send"), 5, "try_send naming census file-wide in main (definition plus four calls)");
    assert_eq!(count(&main, OPEN_SEND), 1, "Open send census file-wide in main");
    assert_eq!(count(&main, READ_SEND), 1, "Read send census file-wide in main");
    assert_eq!(count(&main, CLOSE_SEND), 1, "Close send census file-wide in main");
    assert_eq!(count(&cat_arm, "let outcome = shell_vfs_try_send("), 1, "cat-arm outcome-call census (Open)");
    assert_eq!(count(&cat_arm, "let close_outcome = shell_vfs_try_send("), 1, "cat-arm close-outcome call census");
    assert!(idx(&cat_arm, OPEN_SEND) < idx(&cat_arm, READ_SEND), "order: cat Open send before looped Read send");
    assert!(idx(&cat_arm, READ_SEND) < idx(&cat_arm, CLOSE_SEND), "order: cat Read send before Close send");
}

// ---------------------------------------------------------------------
// (2) Decoded open_handle field census in enum plus
// construction. Enum declares the field once (named twice
// in the narrow enum window: doc mention plus declaration).
// try_recv constructs it once by shorthand; its four
// namings are INVALID init, parsed assignment, raw()==0
// rejection, and the shorthand. File-wide the shorthand
// shape stands twice (construction plus cat pattern).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_census_decoded_open_handle_field_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let enum_w = window(&main, "enum ShellVfsRecvOutcome {", "fn shell_vfs_recv_frame");
    let try_recv = window(&main, "fn shell_vfs_try_recv() -> ShellVfsRecvOutcome {", "fn shell_shmem_push(q_ptr");
    let construction = &try_recv[idx(&try_recv, "ShellVfsRecvOutcome::Decoded {")..];
    assert_eq!(count(&enum_w, "open_handle: veridian_vfs_proto::types::VfsHandle,"), 1, "enum Decoded open_handle field declaration census");
    assert_eq!(count(&enum_w, "open_handle"), 2, "enum-window open_handle naming census (doc mention plus declaration)");
    assert_eq!(count(&enum_w, "    Decoded {"), 1, "enum Decoded variant census in narrow enum window");
    assert_eq!(count(&try_recv, "ShellVfsRecvOutcome::Decoded {"), 1, "Decoded construction census in try_recv window");
    assert_eq!(count(&construction, "open_handle"), 1, "construction-slice open_handle census (shorthand only)");
    assert_eq!(count(&construction, "        open_handle,\n"), 1, "construction shorthand census");
    assert_eq!(count(&construction, "result_code: dec.result,"), 1, "construction result_code census");
    assert_eq!(count(&try_recv, "let mut open_handle = veridian_vfs_proto::types::VfsHandle::INVALID;"), 1, "receiver open_handle INVALID init census");
    assert_eq!(count(&try_recv, "if open_handle.raw() == 0"), 1, "receiver open_handle raw rejection census");
    assert_eq!(count(&try_recv, "open_handle"), 4, "try_recv open_handle naming census (init, assignment, raw gate, shorthand)");
    assert_eq!(count(&main, "open_handle: veridian_vfs_proto::types::VfsHandle,"), 1, "open_handle field declaration census file-wide in main");
    assert_eq!(count(&main, "        open_handle,\n"), 2, "open_handle shorthand census file-wide in main (receiver construction plus cat pattern)");
    assert_eq!(count(&main, "open_handle"), 11, "open_handle naming census file-wide in main");
    assert!(idx(&try_recv, "let mut open_handle") < idx(&try_recv, "if open_handle.raw() == 0"), "order: INVALID init before raw rejection");
    assert!(idx(&try_recv, "if open_handle.raw() == 0") < idx(&try_recv, "        open_handle,\n"), "order: raw rejection before Decoded construction shorthand");
}

// ---------------------------------------------------------------------
// (3) shell_write_char data-loop census. The
// `while i < data_len` window holds the single
// data_buf[i] call; the read loop holds that same call.
// Cat total is 3 (emit closure, comment, data loop);
// ls has the emit closure only.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave45_census_shell_write_char_data_loop_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let ec = window(&main, "fn execute_command", "fn shell_main(");
    let ls_arm = window(&main, LS_ARM, CAT_ARM);
    let cat_arm = window(&main, CAT_ARM, UNKNOWN);
    let data_loop = window(&cat_arm, "while i < data_len {", "printed = true;");
    let read_loop = window(&cat_arm, "loop {", "let close_outcome");
    assert_eq!(count(&data_loop, "while i < data_len"), 1, "cat data-loop bound census");
    assert_eq!(count(&data_loop, "shell_write_char"), 1, "cat data-loop shell_write_char census");
    assert_eq!(count(&data_loop, "shell_write_char(shell_shmem, data_buf[i]);"), 1, "cat data-loop verbatim call census");
    assert_eq!(count(&data_loop, "shell_write_char(shell_shmem, chunk[i])"), 0, "cat data-loop emit-closure call census");
    assert_eq!(count(&read_loop, "shell_write_char"), 1, "cat read-loop shell_write_char census");
    assert_eq!(count(&read_loop, "shell_write_char(shell_shmem, data_buf[i]);"), 1, "cat read-loop verbatim call census");
    assert_eq!(count(&cat_arm, "shell_write_char"), 3, "cat-arm shell_write_char census (emit closure plus comment plus data loop)");
    assert_eq!(count(&cat_arm, "shell_write_char(shell_shmem, chunk[i])"), 1, "cat-arm emit-closure call census");
    assert_eq!(count(&ls_arm, "shell_write_char"), 1, "ls-arm shell_write_char census (emit closure only)");
    assert_eq!(count(&ls_arm, "shell_write_char(shell_shmem, data_buf[i]);"), 0, "ls-arm verbatim data call census");
    assert_eq!(count(&ls_arm, "while i < data_len"), 0, "ls-arm data-loop bound census");
    assert_eq!(count(&ec, "shell_write_char"), 4, "shell_write_char census in execute_command window");
    assert_eq!(count(&main, "fn shell_write_char"), 1, "shell_write_char definition census file-wide in main");
    assert_eq!(count(&main, "shell_write_char"), 15, "shell_write_char naming census file-wide in main (definition plus 13 calls plus 1 cat comment mention, wave47)");
    assert!(idx(&cat_arm, "shell_write_char(shell_shmem, data_buf[i]);") < idx(&cat_arm, "printed = true;"), "order: verbatim data loop before printed set");
}
