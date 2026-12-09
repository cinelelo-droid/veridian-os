//! Lane 8 Wave-42 (shell cat Read wiring, STOP branch):
//! pins for the derivation that cat today sends Open, never
//! Read, and discards the reply. Wave-43 update: the STOP
//! spec below has landed in init/src/main.rs (cat sequences
//! Open, Read loop, Close and prints data verbatim), so the
//! pins for legs (1)-(3) now assert the landed shape; legs
//! (4)-(5) (server framing, verbatim sink) are unchanged.
//! Original derivation: (1) Cat arm: one Open send,
//! no Read opcode, the recv outcome discarded with
//! `let _ =`, no data_len or SHELL_VFS_DATA_BUF use, then
//! the conditional notice. (2) Send door: shell_vfs_try_send
//! takes (opcode, path) only, hardcodes handle zero, gives
//! aux0 only to Open (RDONLY) and zero to every other
//! opcode, so a Read framed through it would carry handle
//! zero and a zero requested count. (3) Reply door:
//! Decoded carries result_code, entry name, and data_len
//! only -- no reply payload and no handle field, and
//! shell_vfs_try_recv never names handle_payload or
//! VfsHandle, so the Open reply handle is dropped inside
//! the receiver. (4) Server legs: serve_wire_request Open
//! returns handle_payload(rsp.handle) (u64_payload of
//! handle.raw()), its Read arm stages min(aux0, buffer,
//! wire cap) and recon_read_typed builds the typed read
//! from s.handle and s.aux0, the canonical client frames
//! Read as handle:req.handle, aux0:buf.len, path empty,
//! and handle_read resolves lookup_handle(req.handle,
//! pid) plus READ_DATA rights, so handle zero (INVALID)
//! can never read. (5) Print path precondition: the raw
//! shell_write_char pushes the byte unchanged (contrast
//! the sanitizing shell_write_display_byte), so verbatim
//! file bytes have a ready sink once data_len exists.
//! STOP spec (no production code changed this wave):
//! wire cat only after (a) Decoded gains the Open handle
//! parsed from payload[..8] when opcode is Open and the
//! result is Ok (rejecting INVALID zero), (b) the send
//! door gains handle and aux0 parameters (Read: handle
//! from (a), aux0 = SHELL_VFS_DATA_BUF_BYTES, path empty;
//! ls passes handle zero and aux0 zero unchanged), (c)
//! the cat arm sequences Open, Read, then Close, draining
//! the Close reply so no frame strands, with an EOF loop
//! rule (repeat Read until a short or zero data_len),
//! (d) on Decoded Read with data_len > 0 it prints
//! SHELL_VFS_DATA_BUF[..data_len] byte-verbatim through
//! shell_write_char and suppresses the conditional
//! notice, and (e) every failure before any print keeps
//! the conditional notice byte-identical. QEMU absent:
//! TESTED only.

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

// ---------------------------------------------------------------------
// (1) Cat arm today: Open send only, discarded recv, no
// drained-data use, conditional notice last.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_cat_sends_open_not_read_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let exec = window(&main, "fn execute_command", "fn shell_main");
    let cat = &exec[idx(&exec, "parse_cat")..];
    // Wave43 landed shape: Open (path, zero handle, RDONLY aux0),
    // Read loop on the Open handle (empty path, aux0 = buffer
    // bytes), Close drained, verbatim print, notice only when
    // nothing printed.
    assert_eq!(count(&cat, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Open, path, veridian_vfs_proto::types::VfsHandle::new(0), veridian_vfs_proto::types::OpenFlags::RDONLY.raw() as u64)"), 1, "cat Open send census (wave43)");
    assert_eq!(count(&cat, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Read, &[], open_handle, SHELL_VFS_DATA_BUF_BYTES as u64)"), 1, "cat Read send census (wave43)");
    assert_eq!(count(&cat, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Close, &[], open_handle, 0)"), 1, "cat Close send census (wave43)");
    assert_eq!(count(&cat, "let _ = shell_vfs_try_recv();"), 1, "cat Close drain discards outcome census (wave43)");
    assert_eq!(count(&cat, "data_len"), 6, "cat arm reads drained data_len (wave43)");
    assert_eq!(count(&cat, "SHELL_VFS_DATA_BUF"), 6, "cat arm touches the data buffer (wave43)");
    assert_eq!(count(&cat, "shell_write_char(shell_shmem, data_buf[i])"), 1, "cat verbatim print census (wave43)");
    assert_eq!(count(&cat, "if !printed"), 1, "cat notice guarded by printed flag census (wave43)");
    assert_eq!(count(&cat, "write_conditional(&mut emit, b\"cat\")"), 1, "cat conditional notice census");
    assert!(idx(&cat, "VfsOpcode::Open, path") < idx(&cat, "VfsOpcode::Read, &[]"), "cat Open send before Read send");
    assert!(idx(&cat, "VfsOpcode::Read, &[]") < idx(&cat, "VfsOpcode::Close, &[]"), "cat Read loop before Close send");
    assert!(idx(&cat, "VfsOpcode::Close, &[]") < idx(&cat, "write_conditional"), "cat Close drain before conditional notice");
    assert!(idx(&cat, "shell_write_char(shell_shmem, data_buf[i])") < idx(&cat, "if !printed"), "cat verbatim print before notice guard");
}

// ---------------------------------------------------------------------
// (2) Send door cannot frame a useful Read: signature is
// (opcode, path), handle is hardcoded zero, and only Open
// gets a nonzero aux0 (RDONLY); every other opcode,
// including Read, gets aux0 zero.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_try_send_cannot_frame_read_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let send = window(&main, "fn shell_vfs_try_send(", "/// Receive-output mirror");
    assert_eq!(count(&send, "opcode: veridian_vfs_proto::ipc::VfsOpcode,"), 1, "try_send opcode parameter census");
    assert_eq!(count(&send, "path: &[u8],"), 1, "try_send path parameter census");
    // Wave43: door gains handle+aux0 parameters, passed through
    // to WireRequest; no hardcoded zero handle, no door-side
    // Open RDONLY derivation (callers supply aux0).
    assert_eq!(count(&send, "handle: veridian_vfs_proto::types::VfsHandle,"), 1, "try_send handle parameter census (wave43)");
    assert_eq!(count(&send, "aux0: u64,"), 1, "try_send aux0 parameter census (wave43)");
    assert_eq!(count(&send, "        handle,"), 1, "try_send handle passthrough census (wave43)");
    assert_eq!(count(&send, "        aux0,"), 1, "try_send aux0 passthrough census (wave43)");
    assert_eq!(count(&send, "handle: veridian_vfs_proto::types::VfsHandle::new(0),"), 0, "try_send hardcoded zero handle gone (wave43)");
    assert_eq!(count(&send, "OpenFlags::RDONLY"), 0, "try_send door-side RDONLY derivation gone (wave43)");
    assert_eq!(count(&send, "aux1: 0,"), 1, "try_send aux1 zero census (wave43)");
    assert_eq!(count(&send, "request_id: SHELL_VFS_REQUEST_ID,"), 1, "try_send fixed request id census");
    assert_eq!(count(&main, "const SHELL_VFS_REQUEST_ID: u64 = 1;"), 1, "shell request id literal census");
}

// ---------------------------------------------------------------------
// (3) Reply door drops the Open handle: the Decoded enum
// has no payload or handle field, and the receiver never
// names handle_payload or VfsHandle.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_decoded_carries_no_handle_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let outcome = window(&main, "enum ShellVfsRecvOutcome", "/// Receive one reply frame");
    assert_eq!(count(&outcome, "result_code: veridian_vfs_proto::VfsResultCode,"), 1, "Decoded result_code field census");
    assert_eq!(count(&outcome, "entry_name: [u8; 64],"), 1, "Decoded entry_name field census");
    assert_eq!(count(&outcome, "data_len: usize,"), 1, "Decoded data_len field census");
    // Wave43: Decoded gains open_handle parsed from payload[..8]
    // on a successful Open, INVALID zero rejected in the receiver.
    assert_eq!(count(&outcome, "open_handle: veridian_vfs_proto::types::VfsHandle,"), 1, "Decoded open_handle field census (wave43)");
    assert_eq!(count(&outcome, "        payload"), 0, "Decoded still carries no payload field");

    let try_recv = window(&main, "fn shell_vfs_try_recv()", "fn shell_shmem_push");
    assert_eq!(count(&try_recv, "VfsHandle"), 2, "try_recv names VfsHandle (INVALID init + new parse) census (wave43)");
    assert_eq!(count(&try_recv, "dec.opcode == veridian_vfs_proto::ipc::VfsOpcode::Open && dec.result.is_ok()"), 1, "Open handle parse gate census (wave43)");
    assert_eq!(count(&try_recv, "handle_bytes.copy_from_slice(&dec.payload[..8]);"), 1, "Open handle payload[..8] parse census (wave43)");
    assert_eq!(count(&try_recv, "u64::from_le_bytes(handle_bytes)"), 1, "Open handle LE decode census (wave43)");
    assert_eq!(count(&try_recv, "if open_handle.raw() == 0"), 1, "INVALID zero handle rejection census (wave43)");
    assert_eq!(count(&main, "handle_payload"), 2, "init names handle_payload in wave43 doc+parse comments census");
    assert_eq!(count(&try_recv, "dec.opcode == veridian_vfs_proto::ipc::VfsOpcode::Read && dec.result.is_ok()"), 1, "trailer drain Read gate census");
}

// ---------------------------------------------------------------------
// (4) Server and canonical client legs: Open replies carry
// the handle, Read consumes handle plus aux0 count, and
// handle_read resolves the handle with READ_DATA rights.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_server_read_needs_open_handle_pin() {
    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    assert_eq!(count(&wt, "fn handle_payload(handle: VfsHandle) -> [u8; 8] {"), 1, "handle_payload definition census");
    assert_eq!(count(&wt, "u64_payload(handle.raw())"), 1, "handle_payload raw encoding census");

    let serve = window(&wt, "pub fn serve_wire_request(", "pub fn serve_wire_request_bytes");
    let open_arm = window(&serve, "VfsOpcode::Open => {", "VfsOpcode::Close => {");
    assert_eq!(count(&open_arm, "let payload = handle_payload(rsp.handle);"), 1, "serve Open handle payload census");
    let read_arm = window(&serve, "VfsOpcode::Read => {", "VfsOpcode::Write => {");
    assert_eq!(count(&read_arm, "let eff = (s.aux0 as usize)"), 1, "serve Read aux0 count census");
    assert_eq!(count(&read_arm, ".min(data_out.len())"), 1, "serve Read staging min census");
    assert_eq!(count(&read_arm, "server.handle_read(&req, &mut data_out[..eff])"), 1, "serve Read dispatch census");

    let recon = window(&wt, "fn recon_read_typed(", "fn recon_write_typed(");
    assert_eq!(count(&recon, "handle: s.handle,"), 1, "recon_read handle census");
    assert_eq!(count(&recon, "len: s.aux0 as u32,"), 1, "recon_read count census");

    let client_read = window(&wt, "fn send_read(&mut self, req: &ReadRequest) -> ReadResponse {", "fn send_write(");
    assert_eq!(count(&client_read, "handle: req.handle,"), 1, "canonical client Read handle census");
    assert_eq!(count(&client_read, "aux0: u64::from(req.buf.len),"), 1, "canonical client Read count census");
    assert_eq!(count(&client_read, "path: &[],"), 1, "canonical client Read empty path census");

    let server = source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");
    let handle_open = window(&server, "pub fn handle_open(", "pub fn handle_close(");
    assert_eq!(count(&handle_open, "VfsHandle::INVALID"), 1, "handle_open INVALID guard census");
    let handle_read = window(&server, "pub fn handle_read(", "pub fn handle_write(");
    assert_eq!(count(&handle_read, "lookup_handle(req.handle, req.header.pid)"), 1, "handle_read lookup census");
    assert_eq!(count(&handle_read, "VfsRights::READ_DATA"), 1, "handle_read READ_DATA census");
}

// ---------------------------------------------------------------------
// (5) Print precondition: shell_write_char emits the byte
// unchanged (the verbatim sink a future cat print must
// use), while shell_write_display_byte substitutes '?'.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_verbatim_print_path_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let write_char = window(&main, "fn shell_write_char(", "fn shell_write_str(");
    assert_eq!(count(&write_char, "shell_shmem_push(shell_c2p, c as u64)"), 1, "shell_write_char raw push census");
    assert_eq!(count(&write_char, "b'?'"), 0, "shell_write_char never substitutes");
    let display = window(&main, "fn shell_write_display_byte(", "#[inline(never)]\n#[unsafe(link_section = \".shell.text\")]\nfn execute_command");
    assert_eq!(count(&display, "b'?'"), 1, "shell_write_display_byte substitution census");
    assert_eq!(count(&main, "static mut SHELL_VFS_DATA_BUF: [u8; SHELL_VFS_DATA_BUF_BYTES] = [0; SHELL_VFS_DATA_BUF_BYTES];"), 1, "data buffer definition census");
}
