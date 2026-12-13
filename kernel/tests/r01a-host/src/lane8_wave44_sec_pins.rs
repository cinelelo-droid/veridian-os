//! Lane 8 Wave-44 (sec42): adversarial post-hoc review of the
//! Wave-43 Lane1 cat wiring in init/src/main.rs at base
//! 632ae66b5. Each falsification attempt and its verdict:
//! (1) Handle forgery via short payload -- REFUTED:
//! shell_vfs_try_recv parses the Open handle only when
//! opcode is Open and result is Ok, rejects payloads
//! shorter than 8 bytes and the INVALID zero handle with
//! DecodeFailed (open_handle parse), the receiver
//! initializes open_handle to INVALID, and the cat arm
//! additionally requires open_handle.is_valid(); a forged
//! nonzero handle over a long payload still fails at the
//! server lookup_handle (BadHandle for unknown handle or
//! pid mismatch), so forgery cannot yield file bytes.
//! (2) Read framing on invalid handle -- REFUTED: the Read
//! loop is entered only under result_code.raw() == 0 &&
//! open_handle.is_valid(), and the Read send passes that
//! parsed open_handle with aux0 = SHELL_VFS_DATA_BUF_BYTES
//! and an empty path; the cat arm never reassigns
//! open_handle, and Open itself passes handle zero with
//! RDONLY aux0.
//! (3) data_len > cap print overrun -- REFUTED: the
//! receiver rejects trailer total_len above
//! WIRE_DATA_MAX_LEN and sets data_len only from a
//! decode_data result equal to total_len into the bounded
//! buffer (decode_data itself rejects total_len above the
//! cap and outputs shorter than total_len), and the cat
//! arm breaks on data_len == 0 or data_len >
//! SHELL_VFS_DATA_BUF_BYTES before the print loop.
//! (4) Strand paths -- REFUTED at the cat arm, CONFIRMED
//! residual at the receiver: all four cat-arm breaks
//! (Read send refused, zero/oversize data_len, short
//! final read, recv refusal) fall through the loop to
//! the Close send and its drained reply before the
//! notice guard, and the cat arm has no return; a failed
//! Read result_code consumes the full reply (trailer
//! drain is gated on Read Ok), so no reply is left unread
//! on any cat break. Residual (pre-existing Wave-36/41
//! receiver shape, not introduced by cat): hostile or
//! broken trailer headers make shell_vfs_try_recv return
//! after the first trailer frame, stranding later trailer
//! frames; unreachable with the in-tree honest server
//! framing and the seam-blocked grant, documented here
//! rather than patched (no body-proven cat defect).
//! (5) Notice byte-identity on pre-print failures --
//! CONFIRMED: printed starts false, is set only after a
//! fully printed buffer, and write_conditional(cat) runs
//! only under if !printed; every pre-print failure
//! (encode/send refusal, recv refusal, Open result or
//! handle rejection, Read refusal, zero or oversize
//! data_len) leaves printed false, so the notice is the
//! pure literal from shell_filecmds. A failure after the
//! first printed buffer suppresses the notice by design
//! (bytes already emitted cannot be retracted); an empty
//! file (first data_len == 0) is therefore
//! indistinguishable from a pre-print failure and also
//! shows the notice. Test-only; TESTED only, no QEMU.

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

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("anchor must exist"))
}

fn cat_arm(main: &str) -> &str {
    let exec = window(main, "fn execute_command", "fn shell_main");
    &exec[idx(exec, "parse_cat")..]
}

// ---------------------------------------------------------------------
// (1) Handle forgery: short payload and INVALID zero are
// rejected in the receiver; forged handles die at the
// server lookup.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_sec_handle_forgery_short_payload_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let try_recv = window(&main, "fn shell_vfs_try_recv()", "fn shell_shmem_push");
    assert_eq!(count(&try_recv, "dec.opcode == veridian_vfs_proto::ipc::VfsOpcode::Open && dec.result.is_ok()"), 1, "Open handle parse gate census");
    assert_eq!(count(&try_recv, "if dec.payload.len() < 8 {"), 1, "short Open payload rejection census");
    assert_eq!(count(&try_recv, "return ShellVfsRecvOutcome::DecodeFailed"), 13, "try_recv DecodeFailed returns census (wave44 counted)");
    assert_eq!(count(&try_recv, "let mut open_handle = veridian_vfs_proto::types::VfsHandle::INVALID;"), 1, "open_handle INVALID init census");
    assert_eq!(count(&try_recv, "if open_handle.raw() == 0"), 1, "INVALID zero handle rejection census");
    assert_eq!(count(&try_recv, "handle_bytes.copy_from_slice(&dec.payload[..8]);"), 1, "Open handle payload[..8] parse census");

    let types = source_pins::read_anchor("crates/veridian-vfs-core/src/types.rs");
    let handle_ty = window(&types, "pub struct VfsHandle(pub u64);", "impl From<u64> for VfsHandle");
    assert_eq!(count(&handle_ty, "pub const INVALID: Self = Self(0);"), 1, "VfsHandle INVALID zero census");
    assert_eq!(count(&handle_ty, "self.0 != 0"), 1, "VfsHandle is_valid nonzero census");

    let server = source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");
    let lookup = window(&server, "pub(crate) fn lookup_handle(", "fn lookup_handle_for_close(");
    assert_eq!(count(&lookup, "self.open_files.get(handle).ok_or(VfsError::BadHandle)?"), 1, "forged unknown handle BadHandle census");
    assert_eq!(count(&lookup, "if entry.pid != pid {"), 1, "forged wrong-pid handle BadHandle census");
}

// ---------------------------------------------------------------------
// (2) Read framing: loop entry requires a valid parsed
// handle; Read/Close carry it, Open carries zero+RDONLY.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_sec_read_framing_invalid_handle_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let cat = cat_arm(&main);
    assert_eq!(count(&cat, "if result_code.raw() == 0 && open_handle.is_valid() {"), 1, "cat Read loop valid-handle gate census");
    assert_eq!(count(&cat, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Read, &[], open_handle, SHELL_VFS_DATA_BUF_BYTES as u64)"), 1, "cat Read send framing census");
    assert_eq!(count(&cat, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Close, &[], open_handle, 0)"), 1, "cat Close send framing census");
    assert_eq!(count(&cat, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Open, path, veridian_vfs_proto::types::VfsHandle::new(0), veridian_vfs_proto::types::OpenFlags::RDONLY.raw() as u64)"), 1, "cat Open send framing census");
    assert_eq!(count(&cat, "open_handle ="), 0, "cat arm never reassigns open_handle census");
    assert_eq!(count(&cat, "VfsOpcode::Read, &[], veridian_vfs_proto::types::VfsHandle::new(0)"), 0, "cat Read never frames handle zero census");
    assert!(idx(&cat, "open_handle.is_valid()") < idx(&cat, "VfsOpcode::Read, &[]"), "valid-handle gate before Read send");
}

// ---------------------------------------------------------------------
// (3) data_len > cap: receiver bounds total_len, cat
// guard precedes the verbatim print loop.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_sec_data_len_overrun_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let try_recv = window(&main, "fn shell_vfs_try_recv()", "fn shell_shmem_push");
    assert_eq!(count(&try_recv, "total_len > veridian_vfs_proto::wire_transport::WIRE_DATA_MAX_LEN"), 1, "trailer total_len cap rejection census");
    assert_eq!(count(&try_recv, "Ok(n) if n == total_len => data_len = n,"), 1, "data_len from validated decode census");
    assert_eq!(count(&main, "const SHELL_VFS_DATA_BUF_BYTES: usize = veridian_vfs_proto::wire_transport::WIRE_DATA_MAX_LEN;"), 1, "data buffer equals wire cap census");

    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let decode_data = window(&wt, "pub fn decode_data(", "fn put_u16(");
    assert_eq!(count(&decode_data, "if total_len > WIRE_DATA_MAX_LEN {"), 1, "decode_data total_len cap census");
    assert_eq!(count(&decode_data, "if out.len() < total_len {"), 1, "decode_data output bound census");

    let cat = cat_arm(&main);
    assert_eq!(count(&cat, "if data_len == 0 || data_len > SHELL_VFS_DATA_BUF_BYTES {"), 1, "cat zero/oversize data_len guard census");
    assert_eq!(count(&cat, "while i < data_len {"), 1, "cat print loop bound census");
    assert!(idx(&cat, "data_len > SHELL_VFS_DATA_BUF_BYTES") < idx(&cat, "shell_write_char(shell_shmem, data_buf[i])"), "oversize guard before print");
    assert!(idx(&cat, "while i < data_len") < idx(&cat, "shell_write_char(shell_shmem, data_buf[i])"), "print loop bound before byte push");
}

// ---------------------------------------------------------------------
// (4) Strand paths: every cat break reaches Close+drain;
// no cat return; failed Read consumes its reply.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_sec_strand_paths_cat_breaks_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let cat = cat_arm(&main);
    assert_eq!(count(&cat, "break"), 5, "cat arm break census (wave47 CAT_MAX_READS budget, send refusal, zero/oversize, short EOF, recv refusal; all fall through to Close)");
    assert_eq!(count(&cat, "return"), 0, "cat arm never returns early census");
    assert_eq!(count(&cat, "reads >= shell_filecmds::CAT_MAX_READS"), 1, "cat numeric Read bound census (wave47)");
    assert_eq!(count(&cat, "let _ = shell_vfs_try_recv();"), 1, "cat Close reply drain census");
    assert!(idx(&cat, "VfsOpcode::Close, &[]") < idx(&cat, "let _ = shell_vfs_try_recv();"), "Close send before its drain");
    assert!(idx(&cat, "let _ = shell_vfs_try_recv();") < idx(&cat, "write_conditional"), "Close drain before notice guard");

    let try_recv = window(&main, "fn shell_vfs_try_recv()", "fn shell_shmem_push");
    assert_eq!(count(&try_recv, "dec.opcode == veridian_vfs_proto::ipc::VfsOpcode::Read && dec.result.is_ok()"), 1, "trailer drain Read-Ok gate census (failed Read has no trailer to strand)");
    assert_eq!(count(&try_recv, "return ShellVfsRecvOutcome::Unavailable;"), 5, "try_recv Unavailable returns census (wave44 counted; hostile-header residual in header)");
}

// ---------------------------------------------------------------------
// (5) Notice byte-identity: printed set only after a
// printed buffer; notice only under !printed.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_sec_notice_byte_identity_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let cat = cat_arm(&main);
    assert_eq!(count(&cat, "let mut printed = false;"), 1, "cat printed init census");
    assert_eq!(count(&cat, "printed = true;"), 1, "cat printed set census");
    assert_eq!(count(&cat, "if !printed {"), 1, "cat notice gate census");
    assert_eq!(count(&cat, "shell_filecmds::write_conditional(&mut emit, b\"cat\")"), 1, "cat conditional notice census");
    assert!(idx(&cat, "shell_write_char(shell_shmem, data_buf[i])") < idx(&cat, "printed = true;"), "printed set only after verbatim print");
    assert!(idx(&cat, "printed = true;") < idx(&cat, "if !printed {"), "printed set before notice gate");
    assert!(idx(&cat, "if data_len == 0 || data_len > SHELL_VFS_DATA_BUF_BYTES") < idx(&cat, "printed = true;"), "zero-length first read breaks before printed set (empty file shows notice)");

    let fc = source_pins::read_anchor("init/src/shell_filecmds.rs");
    let notice = window(&fc, "pub fn write_conditional(", "pub fn write_error(");
    assert_eq!(count(&notice, "emit(b\": VFS unavailable in this build (guest end-to-end is conditional).\\r\\n\");"), 1, "conditional notice literal census");
    assert_eq!(count(&notice, "emit_display(emit, cmd);"), 1, "conditional notice cmd census");
}

// ---------------------------------------------------------------------
// (6) EOF rule + verbatim sink: continuation only on a
// full buffer; bytes go through shell_write_char raw.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave44_sec_eof_rule_and_verbatim_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let cat = cat_arm(&main);
    assert_eq!(count(&cat, "if data_len < SHELL_VFS_DATA_BUF_BYTES {"), 1, "cat short-read EOF break census");
    assert_eq!(count(&cat, "shell_write_char(shell_shmem, data_buf[i])"), 1, "cat verbatim print census");
    assert_eq!(count(&cat, "shell_write_display_byte(shell_shmem, data_buf[i])"), 0, "cat never sanitizes file bytes census");
    assert!(idx(&cat, "printed = true;") < idx(&cat, "if data_len < SHELL_VFS_DATA_BUF_BYTES"), "EOF break evaluated after print");

    let write_char = window(&main, "fn shell_write_char(", "fn shell_write_str(");
    assert_eq!(count(&write_char, "shell_shmem_push(shell_c2p, c as u64)"), 1, "shell_write_char raw push census");
    assert_eq!(count(&write_char, "b'?'"), 0, "shell_write_char never substitutes census");
}
