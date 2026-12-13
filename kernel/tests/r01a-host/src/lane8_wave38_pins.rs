//! Lane 8 Wave-38 (fresh verification of base b63778288):
//! adversarial pins for five items. (1) Recv-all census:
//! one shell_vfs_recv_frame definition carrying the single
//! shell SYS_RECV asm shape, the try_recv frame loop and
//! reply cap consts, one decode_reply call, and the ls
//! Decoded consume order send, gate, recv, decode check,
//! print by index. (2) Frame-count source: the shell word5
//! high-half derivation in try_recv against the offset 44
//! encode site in encode_reply (plus its decode check).
//! (3) Serial suite recount: 45 test definitions, live run
//! recorded in the verify doc. (4) vb_decide recount: 132
//! test attributes in the shared source. (5) Data-leg:
//! the serve_frame_only guest-shape test name once, with
//! the Write refuse arm and the Read zero-stage min each
//! once in serve_wire_request. Test-only: no production
//! code changed. QEMU absent: TESTED only.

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
// (1) Recv-all census. The recv_frame window holds the sole
// shell SYS_RECV asm shape (file-wide the shape also appears
// in the older wrapper, so window scoping is load-bearing).
// The try_recv window holds one frame loop, one got step,
// and one decode_reply call, in first-recv, loop, decode,
// Decoded-construction order. Cap consts census once each
// as definitions file-wide. In the ls arm the order is
// send, Sent gate, Decoded pattern, recv call, result-code
// decode check, sanitized print, conditional fallback.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave38_recv_all_census_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    assert_eq!(count(&main, "fn shell_vfs_recv_frame(out: &mut ShellVfsRecvOutput) -> u64 {"), 1, "recv_frame definition census");
    assert_eq!(count(&main, "shell_vfs_recv_frame"), 5, "recv_frame naming census (definition plus reply first and loop calls plus wave41 trailer first and loop calls)");

    let recv = window(&main, "fn shell_vfs_recv_frame(", "fn shell_vfs_try_recv()");
    assert_eq!(count(&recv, "inout(\"rax\") SYS_RECV => word0,"), 1, "recv_frame SYS_RECV asm shape census");
    assert_eq!(count(&recv, "inout(\"rdi\") vfs_boot::SHELL_VFS_REPLY_SLOT => badge,"), 1, "recv_frame reply slot operand census");
    assert_eq!(count(&recv, "inout(\"r14\")"), 1, "recv_frame r14 out-pointer operand census");

    assert_eq!(count(&main, "const SHELL_VFS_REPLY_BUF_BYTES: usize ="), 1, "reply buffer cap definition census");
    assert_eq!(count(&main, "const SHELL_VFS_REPLY_MAX_FRAMES: usize = SHELL_VFS_REPLY_BUF_BYTES"), 1, "reply frames cap definition census");
    assert_eq!(count(&main, "let mut buf = [0u8; SHELL_VFS_REPLY_BUF_BYTES];"), 1, "reply staging buffer declaration census");

    let try_recv = window(&main, "fn shell_vfs_try_recv()", "fn shell_shmem_push");
    assert_eq!(count(&try_recv, "shell_vfs_recv_frame(&mut first)"), 1, "first frame recv census");
    assert_eq!(count(&try_recv, "while got < frames {"), 1, "frame loop census in try_recv");
    assert_eq!(count(&try_recv, "got += 1;"), 1, "frame loop step census in try_recv");
    assert_eq!(count(&try_recv, "if frames == 0 || frames > SHELL_VFS_REPLY_MAX_FRAMES {"), 1, "frame count cap guard census");
    assert_eq!(count(&main, "decode_reply"), 2, "decode_reply naming census in main (wave40: + serve_one trailer gate)");
    assert_eq!(count(&try_recv, "wire_transport::decode_reply(&buf[..frames * WIRE_FRAME_BYTES])"), 1, "decode_reply call census in try_recv");
    assert_eq!(count(&try_recv, "ShellVfsRecvOutcome::Decoded {"), 1, "Decoded construction census in try_recv");
    assert!(idx(&try_recv, "shell_vfs_recv_frame(&mut first)") < idx(&try_recv, "while got < frames {"), "first recv before frame loop");
    assert!(idx(&try_recv, "while got < frames {") < idx(&try_recv, "decode_reply"), "frame loop before decode");
    assert!(idx(&try_recv, "decode_reply") < idx(&try_recv, "ShellVfsRecvOutcome::Decoded {"), "decode before Decoded construction");

    let exec = window(&main, "fn execute_command", "fn shell_main");
    let ls = window(&exec, "parse_ls", "parse_cat");
    assert_eq!(count(&ls, "shell_vfs_try_send("), 1, "ls send census");
    assert_eq!(count(&ls, "ShellVfsRecvOutcome::Decoded"), 1, "ls Decoded consume census");
    assert_eq!(count(&ls, "shell_vfs_try_recv()"), 1, "ls recv census");
    assert_eq!(count(&ls, "shell_write_display_byte"), 1, "ls sanitized print census");
    assert!(idx(&ls, "shell_vfs_try_send(") < idx(&ls, "ShellVfsSendOutcome::Sent"), "ls send before Sent gate");
    assert!(idx(&ls, "ShellVfsSendOutcome::Sent") < idx(&ls, "shell_vfs_try_recv()"), "ls Sent gate before recv");
    assert!(idx(&ls, "shell_vfs_try_recv()") < idx(&ls, "result_code.raw()"), "ls recv before decode check");
    assert!(idx(&ls, "result_code.raw()") < idx(&ls, "shell_write_display_byte"), "ls decode check before sanitized print");
    assert!(idx(&ls, "shell_write_display_byte") < idx(&ls, "write_conditional"), "ls print before conditional fallback");
}

// ---------------------------------------------------------------------
// (2) Frame-count source. Derivation site: try_recv takes
// the whole-message count from the high half of word 5 of
// the first frame (reply header offset 44), once, guarded
// by the reply frames cap. The request side in serve_one
// instead reads word 7, also once, so the two sites cannot
// be confused. Encode site: encode_reply writes the count
// at offset 44 once per body, and decode_reply checks that
// same offset once per body.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave38_frame_count_source_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let try_recv = window(&main, "fn shell_vfs_try_recv()", "fn shell_shmem_push");
    assert_eq!(count(&try_recv, "let frames = (first.words[5] >> 32) as usize;"), 1, "word5 derivation census in try_recv");
    assert_eq!(count(&main, "let frames = (first.words[5] >> 32) as usize;"), 1, "word5 derivation census file-wide");
    assert_eq!(count(&main, "let frames = (out.words[7] >> 32) as usize;"), 1, "word7 request-side derivation contrast census");
    assert!(idx(&try_recv, "let frames = (first.words[5] >> 32) as usize;") < idx(&try_recv, "frames > SHELL_VFS_REPLY_MAX_FRAMES"), "derivation before cap guard");
    assert!(idx(&try_recv, "let frames = (first.words[5] >> 32) as usize;") < idx(&try_recv, "while got < frames {"), "derivation before frame loop");

    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let enc = window(&wt, "pub fn encode_reply(", "pub fn decode_reply");
    assert_eq!(count(&enc, "put_u32(out, 44, (total / WIRE_FRAME_BYTES) as u32);"), 1, "offset 44 encode census in encode_reply");
    assert_eq!(count(&wt, "put_u32(out, 44, (total / WIRE_FRAME_BYTES) as u32);"), 1, "offset 44 encode census file-wide");
    let dec = window(&wt, "pub fn decode_reply(input", "One-shot corruption");
    assert_eq!(count(&dec, "get_u32(input, 44)"), 1, "offset 44 decode check census in decode_reply");
}

// ---------------------------------------------------------------------
// (3) Serial suite recount. The python suite in
// tools/test_serial_log_markers.py holds 45 test definitions
// by independent matches(), including both wave38 census
// tests once each. The live unittest run is recorded in
// the verify doc (Ran 45 tests, OK).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave38_serial_suite_recount_pin() {
    let suite = source_pins::read_anchor("tools/test_serial_log_markers.py");
    assert_eq!(count(&suite, "def test_"), 76, "serial suite test definition census (wave45: +3 write-error notices, wave47: +3 pre-write-door +4 LF-only splitting)");
    assert_eq!(count(&suite, "def test_wave38_census_keys_and_earn_coverage"), 1, "wave38 census keys test census");
    assert_eq!(count(&suite, "def test_wave38_unpatterned_kernel_init_literals_no_credit"), 1, "wave38 unpatterned literals test census");
}

// ---------------------------------------------------------------------
// (4) vb_decide recount. The shared source holds 132 test
// attributes by independent matches(), matching the
// integrator wave38 pin flip (127 plus wave36, wave37, and
// wave38 lane5 growth, derived in the wave35 pin).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave38_vb_decide_recount_pin() {
    let vb = source_pins::read_anchor("shared/src/vb_decide.rs");
    assert_eq!(count(&vb, "#[test]"), 168, "vb_decide source test census (wave39: +3, wave40: +5 Err, wave41: +2, wave42: +2, wave43: +2, wave44: +2, wave45: +2, wave46: +5, wave47: +13)");
}

// ---------------------------------------------------------------------
// (5) Data-leg. The guest frame-only test name censuses
// once in wire_transport.rs. In the production
// serve_wire_request body the Write arm refuses a missing
// or short data leg with InvalidMessageSize once (the
// None zero-count arm is the sole pass-through), and the
// Read arm stages zero bytes through the min with the
// caller buffer length once, so an empty buffer yields a
// zero-length stage instead of a refusal.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave38_data_leg_pin() {
    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    assert_eq!(count(&wt, "fn serve_frame_only_guest_shape_write_refused_read_zero_stage()"), 1, "serve_frame_only test name census");

    let serve = window(&wt, "pub fn serve_wire_request(", "pub fn serve_wire_request_bytes");
    let read_arm = window(&serve, "VfsOpcode::Read => {", "VfsOpcode::Write => {");
    assert_eq!(count(&read_arm, ".min(data_out.len())"), 1, "Read zero-stage buffer min census");
    assert_eq!(count(&read_arm, "handle_read(&req, &mut data_out[..eff])"), 1, "Read staged handle census");
    assert_eq!(count(&read_arm, "VfsError::InvalidMessageSize"), 1, "Read oversize refusal census");

    let write_arm = window(&serve, "VfsOpcode::Write => {", "VfsOpcode::Seek => {");
    assert_eq!(count(&write_arm, "None if want == 0 => empty,"), 1, "Write zero-count pass-through census");
    assert_eq!(count(&write_arm, "Some(d) if d.len() == want => d,"), 1, "Write staged data arm census");
    assert_eq!(count(&write_arm, "VfsError::InvalidMessageSize"), 1, "Write refuse census");

    let guest = &wt[idx(&wt, "fn serve_frame_only_guest_shape_write_refused_read_zero_stage()")..];
    assert_eq!(count(&guest, "VfsError::InvalidMessageSize.to_result_code().raw()"), 3, "guest Write refuse assertion census (wave38 guest-shape + wave46 integrated missing-trailer + wave47 trailer-length mismatch loop site)");
    assert_eq!(count(&guest, "r.outcome.data_len, 0"), 3, "guest zero-stage data length assertions census");
}
