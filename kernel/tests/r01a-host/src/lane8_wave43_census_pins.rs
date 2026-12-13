//! Lane 8 Wave-43 census pins (base c2a9dd337): measured
//! truth in init/src/main.rs locking the shape Lane 1 will
//! change. shell_vfs_try_send stands 3 times file-wide
//! (1 definition + 2 calls: ReadDir in ls, Open in cat);
//! the raw "shell_vfs_try_send(" count is also 3 because
//! the definition line carries the paren. Qualified
//! VfsOpcode::Open stands twice file-wide (definition
//! match arm plus the cat send; zero in the ls arm).
//! Decoded { stands 3 times file-wide (enum definition,
//! try_recv construction, ls dispatch pattern) though
//! construction itself stands once. shell_write_char is
//! named 12 times file-wide (1 definition + 11 calls);
//! in execute_command it stands twice, once per ls/cat
//! emit closure. Test-only: QEMU absent, TESTED only.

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

// ---------------------------------------------------------------------
// (1) shell_vfs_try_send definition + call census. One
// definition; two call sites file-wide, both with the
// "let outcome =" shape inside execute_command (ReadDir
// for ls, Open for cat).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave43_census_shell_vfs_try_send_def_call_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let send_def = window(&main, "fn shell_vfs_try_send(", "fn shell_vfs_try_recv() -> ShellVfsRecvOutcome {");
    let ec = window(&main, "fn execute_command", "fn shell_main(");
    assert_eq!(count(&main, "fn shell_vfs_try_send("), 1, "try_send definition census file-wide in main");
    assert_eq!(count(&main, "shell_vfs_try_send"), 5, "try_send naming census file-wide in main (definition plus four calls, wave43)");
    assert_eq!(count(&main, "shell_vfs_try_send("), 5, "try_send paren census file-wide in main (definition line plus four calls, wave43)");
    assert_eq!(count(&main, "let outcome = shell_vfs_try_send("), 2, "try_send call census file-wide in main");
    assert_eq!(count(&send_def, "shell_vfs_try_send"), 1, "try_send naming census in definition window");
    assert_eq!(count(&ec, "shell_vfs_try_send"), 4, "try_send call census in execute_command window (wave43: ls ReadDir, cat Open/Read/Close)");
    assert_eq!(count(&ec, "let outcome = shell_vfs_try_send("), 2, "try_send outcome-call census in execute_command window");
    assert!(idx(&main, "fn shell_vfs_try_send(") < idx(&main, "let outcome = shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::ReadDir, path, veridian_vfs_proto::types::VfsHandle::new(0), 0)"), "order: definition before first call");
}

// ---------------------------------------------------------------------
// (2) VfsOpcode::Open send census in the cat arm. The cat
// branch sends Open once; the ls branch sends ReadDir and
// never Open. File-wide the qualified Open stands twice:
// the definition match arm and the cat send.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave43_census_vfs_opcode_open_cat_send_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let send_def = window(&main, "fn shell_vfs_try_send(", "fn shell_vfs_try_recv() -> ShellVfsRecvOutcome {");
    let ls_arm = window(&main, LS_ARM, CAT_ARM);
    let cat_arm = window(&main, CAT_ARM, r#"&raw const *b"Unknown command: '"#);
    assert_eq!(count(&cat_arm, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Open, path, veridian_vfs_proto::types::VfsHandle::new(0), veridian_vfs_proto::types::OpenFlags::RDONLY.raw() as u64)"), 1, "cat-arm Open send census (wave43 handle+RDONLY params)");
    assert_eq!(count(&cat_arm, "veridian_vfs_proto::ipc::VfsOpcode::Open"), 1, "cat-arm qualified Open census");
    assert_eq!(count(&ls_arm, "veridian_vfs_proto::ipc::VfsOpcode::Open"), 0, "ls-arm qualified Open census");
    assert_eq!(count(&ls_arm, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::ReadDir, path, veridian_vfs_proto::types::VfsHandle::new(0), 0)"), 1, "ls-arm ReadDir send census (wave43 zero params)");
    assert_eq!(count(&send_def, "veridian_vfs_proto::ipc::VfsOpcode::Open"), 0, "definition-window qualified Open census (wave43: match arm removed, caller supplies opcode)");
    assert_eq!(count(&main, "veridian_vfs_proto::ipc::VfsOpcode::Open"), 2, "qualified Open census file-wide in main (cat send plus try_recv Open gate, wave43)");
    assert_eq!(count(&main, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Open, path, veridian_vfs_proto::types::VfsHandle::new(0), veridian_vfs_proto::types::OpenFlags::RDONLY.raw() as u64)"), 1, "Open send census file-wide in main (wave43)");
}

// ---------------------------------------------------------------------
// (3) Decoded construction census. Construction stands
// once, in the try_recv tail. File-wide the qualified
// shape stands twice (construction plus the ls dispatch
// pattern) and "Decoded {" three times (enum definition,
// construction, pattern).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave43_census_decoded_construction_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let try_recv = window(&main, "fn shell_vfs_try_recv() -> ShellVfsRecvOutcome {", "fn shell_shmem_push(q_ptr");
    let ec = window(&main, "fn execute_command", "fn shell_main(");
    assert_eq!(count(&try_recv, "ShellVfsRecvOutcome::Decoded {"), 1, "Decoded construction census in try_recv window");
    assert_eq!(count(&try_recv, "ShellVfsRecvOutcome::Decoded {\n        result_code: dec.result,"), 1, "Decoded construction shape census in try_recv window");
    assert_eq!(count(&ec, "ShellVfsRecvOutcome::Decoded {"), 3, "Decoded pattern census in execute_command window (ls plus cat if-let plus Read match, wave43)");
    assert_eq!(count(&main, "ShellVfsRecvOutcome::Decoded {"), 4, "qualified Decoded census file-wide in main (construction plus three patterns, wave43)");
    assert_eq!(count(&main, "Decoded {"), 5, "Decoded opening census file-wide in main (definition, construction, three patterns, wave43)");
    assert_eq!(count(&main, "Decoded"), 9, "Decoded naming census file-wide in main (wave43)");
    assert!(idx(&try_recv, "decode_data(") < idx(&try_recv, "ShellVfsRecvOutcome::Decoded {"), "order: trailer decode before Decoded construction");
}

// ---------------------------------------------------------------------
// (4) shell_write_char census in the execute_command
// cat/ls region. Derivable: each arm carries one emit
// closure call. File-wide the name stands 12 times
// (1 definition + 11 calls); execute_command holds 2.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave43_census_shell_write_char_cat_ls_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let ec = window(&main, "fn execute_command", "fn shell_main(");
    let ls_arm = window(&main, LS_ARM, CAT_ARM);
    let cat_arm = window(&main, CAT_ARM, r#"&raw const *b"Unknown command: '"#);
    assert_eq!(count(&ls_arm, "shell_write_char"), 1, "ls-arm shell_write_char census");
    assert_eq!(count(&cat_arm, "shell_write_char"), 3, "cat-arm shell_write_char census (wave43: emit closure plus verbatim data loop)");
    assert_eq!(count(&ls_arm, "shell_write_char(shell_shmem, chunk[i])"), 1, "ls-arm emit-closure call census");
    assert_eq!(count(&cat_arm, "shell_write_char(shell_shmem, chunk[i])"), 1, "cat-arm emit-closure call census");
    assert_eq!(count(&ec, "shell_write_char"), 4, "shell_write_char census in execute_command window (wave43)");
    assert_eq!(count(&ec, "shell_write_char(shell_shmem, chunk[i])"), 2, "emit-closure call census in execute_command window");
    assert_eq!(count(&main, "fn shell_write_char"), 1, "shell_write_char definition census file-wide in main");
    assert_eq!(count(&main, "shell_write_char"), 15, "shell_write_char naming census file-wide in main (definition plus 13 calls plus 1 cat comment mention, wave47)");
}
