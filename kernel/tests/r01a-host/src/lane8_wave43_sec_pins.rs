//! Lane 8 Wave-43 (sec41): verification of the Wave-42 Lane1
//! cat STOP spec steps (a)-(e) against production bodies at
//! base c2a9dd337, locking the verified shape. Per-step
//! verdicts (file+symbol evidence in the pins below):
//! (a) CONFIRMED: serve Open payload is
//! handle_payload(rsp.handle) = u64_payload(handle.raw()),
//! put_u64 little-endian (wire_transport serve_wire_request,
//! handle_payload, u64_payload, put_u64); the reply door
//! already parses a payload[..8] length-guarded LE u64 for
//! the Read trailer cross-check (init shell_vfs_try_recv),
//! and VfsHandle::INVALID is raw zero with is_valid() != 0
//! (types.rs), so rejecting zero is the in-tree guard.
//! (b) CONFIRMED-CONDITIONAL: shell_vfs_try_send has exactly
//! two call sites (ls ReadDir, cat Open, both in
//! execute_command); shell_wait/shell_signal/
//! shell_yield_now use shell_syscall directly and never the
//! send door, so the blast radius is those two sites and ls
//! passing handle zero + aux0 zero is unchanged. Condition:
//! the cat Open site must keep passing RDONLY in aux0,
//! because recon_open_typed derives open flags from aux0;
//! the spec text names only the ls side.
//! (c) PARTIAL: the Open/Read/Close sequence and Close-reply
//! drain are derivable (serve Close arm builds
//! recon_close_typed from s.handle and finishes with an
//! empty payload, a normal reply the Read-gated trailer
//! drain correctly skips). The EOF rule is derivable for
//! the in-tree driver: fs.read_data returns
//! min(available, dest.len()) and Ok(0) at/past EOF
//! (fs_mock read_data), the driver read advances the
//! offset by the actual count (server MockDriver::read),
//! serve Read stages
//! eff = min(aux0, staging, WIRE_DATA_MAX_LEN) with the
//! init server staging at the full wire cap, and data_len
//! is zero on a failed Read. REFUTED sub-claim: no numeric
//! iteration bound is body-derivable (it depends on the
//! runtime file size and server honesty; a server
//! returning full buffers forever loops forever), so the
//! bound sub-claim is STOPPED here, never invented.
//! (d) CONFIRMED: shell_write_char pushes the byte
//! unchanged (shell_shmem_push of c as u64, yield-spin on
//! full, then signal) with no substitution, unlike
//! shell_write_display_byte; data_len > 0 only on a
//! trailer-validated Read Ok into the bounded data buffer.
//! (e) CONFIRMED-CONDITIONAL: write_conditional is a pure
//! function of cmd (display cmd + one literal suffix,
//! shell_filecmds), so the fallback stays byte-identical
//! iff nothing is emitted before the failure decision;
//! the ls printed-flag gate is the in-tree template. A
//! failure after a first print cannot retract emitted
//! bytes and is outside step (e) scope. No production
//! change. QEMU absent: TESTED only.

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

// ---------------------------------------------------------------------
// (a) Handle parse shape: server Open payload is the LE
// u64 of handle.raw(); INVALID is raw zero; the reply door
// already carries an identical payload[..8] LE parse.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave43_sec_step_a_handle_payload_parse_shape_pin() {
    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    assert_eq!(count(&wt, "fn handle_payload(handle: VfsHandle) -> [u8; 8] {"), 1, "handle_payload definition census");
    assert_eq!(count(&wt, "u64_payload(handle.raw())"), 1, "handle_payload raw census");
    assert_eq!(count(&wt, "out[off..off + 8].copy_from_slice(&v.to_le_bytes());"), 1, "put_u64 little-endian census");
    let serve = window(&wt, "pub fn serve_wire_request(", "pub fn serve_wire_request_bytes");
    let open_arm = window(&serve, "VfsOpcode::Open => {", "VfsOpcode::Close => {");
    assert_eq!(count(&open_arm, "let payload = handle_payload(rsp.handle);"), 1, "serve Open handle payload census");

    let types = source_pins::read_anchor("crates/veridian-vfs-core/src/types.rs");
    let handle_ty = window(&types, "pub struct VfsHandle(pub u64);", "impl From<u64> for VfsHandle");
    assert_eq!(count(&handle_ty, "pub const INVALID: Self = Self(0);"), 1, "VfsHandle INVALID zero census");
    assert_eq!(count(&handle_ty, "self.0 != 0"), 1, "VfsHandle is_valid nonzero census");

    let main = source_pins::read_anchor("init/src/main.rs");
    let try_recv = window(&main, "fn shell_vfs_try_recv()", "fn shell_shmem_push");
    assert_eq!(count(&try_recv, "if dec.payload.len() != 8 {"), 1, "payload length guard census");
    assert_eq!(count(&try_recv, "payload_bytes.copy_from_slice(&dec.payload[..8]);"), 1, "payload[..8] copy census");
    assert_eq!(count(&try_recv, "u64::from_le_bytes(payload_bytes)"), 1, "payload LE parse census");
    let outcome = window(&main, "enum ShellVfsRecvOutcome", "/// Receive one reply frame");
    assert_eq!(count(&outcome, "handle"), 7, "Decoded open_handle field landed (wave43 implementation step)");
}

// ---------------------------------------------------------------------
// (b) Send-door blast radius: exactly two call sites (ls,
// cat); WAIT/SIGNAL/YIELD helpers never touch the door;
// Open RDONLY aux0 must be preserved by the Open caller.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave43_sec_step_b_send_door_blast_radius_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    assert_eq!(count(&main, "shell_vfs_try_send("), 5, "try_send definition plus four call sites census (wave43)");
    assert_eq!(count(&main, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::ReadDir, path, veridian_vfs_proto::types::VfsHandle::new(0), 0)"), 1, "ls ReadDir call census (wave43 zero params)");
    assert_eq!(count(&main, "shell_vfs_try_send(veridian_vfs_proto::ipc::VfsOpcode::Open, path, veridian_vfs_proto::types::VfsHandle::new(0), veridian_vfs_proto::types::OpenFlags::RDONLY.raw() as u64)"), 1, "cat Open call census (wave43 RDONLY retained at caller)");

    let send = window(&main, "fn shell_vfs_try_send(", "/// Receive-output mirror");
    assert_eq!(count(&send, "handle: veridian_vfs_proto::types::VfsHandle,"), 1, "try_send handle parameter census (wave43 caller-supplied passthrough)");
    assert_eq!(count(&send, "OpenFlags::RDONLY.raw() as u64,"), 0, "try_send Open RDONLY aux census (wave43: moved to cat Open caller, main-wide 1)");
    assert_eq!(count(&send, "SYS_WAIT"), 0, "try_send never waits");
    assert_eq!(count(&send, "SYS_SIGNAL"), 0, "try_send never signals");
    assert_eq!(count(&send, "SYS_YIELD"), 0, "try_send never yields");

    let waits = window(&main, "fn shell_wait(", "// Shell VFS client send door");
    assert_eq!(count(&waits, "shell_syscall(SYS_WAIT, notif_cptr, 0, 0, 0, 0)"), 1, "shell_wait direct syscall census");
    assert_eq!(count(&waits, "shell_syscall(SYS_SIGNAL, notif_cptr, bits, 0, 0, 0)"), 1, "shell_signal direct syscall census");
    assert_eq!(count(&waits, "shell_syscall(SYS_YIELD, 0, 0, 0, 0, 0)"), 1, "shell_yield_now direct syscall census");
    assert_eq!(count(&waits, "try_send"), 0, "WAIT/SIGNAL/YIELD helpers never touch the send door");

    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let recon_open = window(&wt, "fn recon_open_typed(", "fn recon_close_typed(");
    assert_eq!(count(&recon_open, "flags: open_flags_from_wire(s.aux0 as u32)?,"), 1, "Open flags derive from aux0 census");
    let recon_read = window(&wt, "fn recon_read_typed(", "fn recon_write_typed(");
    assert_eq!(count(&recon_read, "handle: s.handle,"), 1, "recon_read handle census");
    assert_eq!(count(&recon_read, "len: s.aux0 as u32,"), 1, "recon_read aux0 count census");
}

// ---------------------------------------------------------------------
// (c) EOF chain: serve eff staging, Close empty-payload
// reply, driver short-read-at-EOF semantics. No numeric
// iteration bound exists at base (bound sub-claim STOPPED).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave43_sec_step_c_eof_chain_pin() {
    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let serve = window(&wt, "pub fn serve_wire_request(", "pub fn serve_wire_request_bytes");
    let read_arm = window(&serve, "VfsOpcode::Read => {", "VfsOpcode::Write => {");
    assert_eq!(count(&read_arm, "let eff = (s.aux0 as usize)"), 1, "serve Read aux0 count census");
    assert_eq!(count(&read_arm, ".min(data_out.len())"), 1, "serve Read staging min census");
    assert_eq!(count(&read_arm, ".min(WIRE_DATA_MAX_LEN);"), 1, "serve Read wire cap census");
    assert_eq!(count(&read_arm, "let data_len = if rsp.header.result.is_err() {"), 1, "serve Read failed data_len zero gate census");
    let close_arm = window(&serve, "VfsOpcode::Close => {", "VfsOpcode::Read => {");
    assert_eq!(count(&close_arm, "let req = match recon_close_typed(&s) {"), 1, "serve Close recon census");
    assert_eq!(count(&close_arm, "serve_finish(opcode, rid, pid, &rsp.header, &[], 0, reply_out)"), 1, "serve Close empty payload census");
    let recon_close = window(&wt, "fn recon_close_typed(", "fn recon_read_typed(");
    assert_eq!(count(&recon_close, "handle: s.handle,"), 1, "recon_close handle census");

    let main = source_pins::read_anchor("init/src/main.rs");
    assert_eq!(count(&main, "static mut VFS_SERVER_DATA_BUF: [u8; veridian_vfs_proto::wire_transport::WIRE_DATA_MAX_LEN] ="), 1, "server staging at wire cap census");
    let try_recv = window(&main, "fn shell_vfs_try_recv()", "fn shell_shmem_push");
    assert_eq!(count(&try_recv, "dec.opcode == veridian_vfs_proto::ipc::VfsOpcode::Read && dec.result.is_ok()"), 1, "trailer drain Read-only gate census");

    let fs = source_pins::read_anchor("crates/veridian-vfs-core/src/fs_mock.rs");
    let read_data = window(&fs, "pub fn read_data(", "pub fn write_data(");
    assert_eq!(count(&read_data, "return Ok(0);"), 3, "read_data at/past EOF zero census");
    assert_eq!(count(&read_data, "let to_read = core::cmp::min(available, dest.len() as u64);"), 1, "read_data short-read min census");

    let server = source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");
    let driver_read = window(&server, "let n = fs.read_data(node_id, offset as u64, dest)?;", "pub fn write(");
    assert_eq!(count(&driver_read, "state.offset = offset.wrapping_add(actual as i64);"), 1, "driver read offset advance census");
    let handle_read = window(&server, "pub fn handle_read(", "pub fn handle_write(");
    assert_eq!(count(&handle_read, "if bytes > dest.len() as u64 {"), 1, "handle_read overrun guard census");
    // No loop-bound constant is consumed by the data buffer
    // sizing at base: the bound sub-claim is not derivable.
    assert_eq!(count(&main, "const SHELL_VFS_DATA_BUF_BYTES: usize = veridian_vfs_proto::wire_transport::WIRE_DATA_MAX_LEN;"), 1, "data buffer cap definition census");
}

// ---------------------------------------------------------------------
// (d) Verbatim sink: shell_write_char pushes the byte raw;
// data_len is nonzero only for a trailer-validated Read Ok.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave43_sec_step_d_verbatim_sink_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let write_char = window(&main, "fn shell_write_char(", "fn shell_write_str(");
    assert_eq!(count(&write_char, "shell_shmem_push(shell_c2p, c as u64)"), 1, "shell_write_char raw push census");
    assert_eq!(count(&write_char, "b'?'"), 0, "shell_write_char never substitutes");
    assert_eq!(count(&write_char, "shell_yield_now();"), 1, "shell_write_char yield-spin census");
    assert_eq!(count(&write_char, "shell_signal(CHILD_SRV_SIGNAL_NOTIF_SLOT, 0x1)"), 1, "shell_write_char signal census");
    let display = window(&main, "fn shell_write_display_byte(", "#[inline(never)]\n#[unsafe(link_section = \".shell.text\")]\nfn execute_command");
    assert_eq!(count(&display, "b'?'"), 1, "shell_write_display_byte substitution census");
    let try_recv = window(&main, "fn shell_vfs_try_recv()", "fn shell_shmem_push");
    assert_eq!(count(&try_recv, "Ok(n) if n == total_len => data_len = n,"), 1, "trailer-validated data_len census");
    assert_eq!(count(&main, "static mut SHELL_VFS_DATA_BUF: [u8; SHELL_VFS_DATA_BUF_BYTES] = [0; SHELL_VFS_DATA_BUF_BYTES];"), 1, "data buffer definition census");
}

// ---------------------------------------------------------------------
// (e) Notice fallback: write_conditional is pure literal
// output; ls printed-flag is the gate template; cat has no
// such gate at base.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave43_sec_step_e_notice_fallback_pin() {
    let fc = source_pins::read_anchor("init/src/shell_filecmds.rs");
    let notice = window(&fc, "pub fn write_conditional(", "pub fn write_error(");
    assert_eq!(count(&notice, "emit(b\": VFS unavailable in this build (guest end-to-end is conditional).\\r\\n\");"), 1, "conditional notice literal census");
    assert_eq!(count(&notice, "emit_display(emit, cmd);"), 1, "conditional notice cmd census");

    let main = source_pins::read_anchor("init/src/main.rs");
    let exec = window(&main, "fn execute_command", "fn shell_main");
    let cat = &exec[exec.find("parse_cat").expect("cat anchor")..];
    assert_eq!(count(&cat, "write_conditional(&mut emit, b\"cat\")"), 1, "cat conditional notice census");
    assert_eq!(count(&cat, "printed"), 3, "cat printed gate landed (wave43, ls template mirrored)");
    let ls = window(&exec, "parse_ls(line)", "parse_cat(line)");
    assert_eq!(count(&ls, "let mut printed = false;"), 1, "ls printed gate definition census");
    assert_eq!(count(&ls, "printed = true;"), 1, "ls printed gate set census");
    assert_eq!(count(&ls, "if !printed {"), 1, "ls printed gate check census");
}
