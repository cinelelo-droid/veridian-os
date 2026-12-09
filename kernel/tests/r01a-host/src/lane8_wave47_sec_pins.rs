//! Lane 8 Wave-47 (sec47): targeted security pinning of the
//! guest Write-path admission, BEFORE the parallel single-
//! trailer implementation lands (base b7e0cbf0c, wave46 F1:
//! server task has dedicated cspace root 2103, serve locals
//! recv=1 send=2). Tests-only; no production change. TESTED
//! only, never BOOTED; QEMU absent.
//!
//! Pinned bodies (read directly, counts from bodies):
//!   (1) serve_wire_request Write arm in
//!       crates/veridian-vfs-core/src/wire_transport.rs:
//!       `s.aux0 > WIRE_DATA_MAX_LEN as u64` refuses
//!       FileTooLarge BEFORE `let want = s.aux0 as usize`;
//!       `Some(d) if d.len() == want` admits only exact-length
//!       data, `None` only when want == 0, every other shape
//!       refuses InvalidMessageSize before recon/dispatch;
//!       the arm itself copies nothing (no copy_from_slice,
//!       no src slicing) and dispatches handle_write(&req, src).
//!   (2) vfs_server_serve_one in init/src/main.rs today:
//!       passes write_data = None unconditionally (call-window
//!       census: exactly one `None,` at the serve call, zero
//!       before it), stages only Read into data_buf (non-Read
//!       gets zero-length no_data), never decodes a trailer
//!       (decode_data census 0 in the whole fn; the sole
//!       decode_data( in main.rs is the shell-side try_recv),
//!       never special-cases Write. So a guest Write with
//!       aux0 > 0 is refused InvalidMessageSize pre-dispatch
//!       today: the admission path is fail-closed, not open.
//!   (3) decode_data definition in wire_transport.rs: frame-
//!       multiple input, total_len length word (offset 4) capped
//!       at WIRE_DATA_MAX_LEN, chunk-count word (offset 8) and
//!       input.len() must equal the length-derived expectations,
//!       out must hold total_len, per-chunk chunk_len must equal
//!       the sequential expectation — all BEFORE the single
//!       copy_from_slice into out. Hostile total_len / short out
//!       are also refused behaviorally below.
//!
//! VERDICT (by body reading): the planned single-trailer design
//! admits NO unbounded copy path, provided the server receive
//! leg reuses these exact contracts: encode_data caps payload
//! and out before its copy; decode_data caps the wire
//! total_len and requires exact encoded length plus out
//! capacity before its only copy; serve caps aux0 then requires
//! Some(d) length equality before handle_write. The remaining
//! implementer obligation is receive-side only: cap trailer
//! frames into a WIRE_DATA_BUF_BYTES staging buffer (129 frames
//! max; VFS_SERVER_TRAILER_BUF is already exactly that size and
//! VFS_SERVER_DATA_BUF is already WIRE_DATA_MAX_LEN) before
//! calling decode_data — decode_data itself refuses an oversize
//! total_len even into a huge out, so no wire word can size a
//! copy. What must NOT happen: sizing any staging buffer or
//! loop from a wire length word ahead of these checks.
//!
//! Integrator flip list (when the trailer legs land): Write-arm
//! counts unchanged (server admission already final); serve_one
//! None census 1 -> 0 with decode_data census 0 -> 1 in
//! vfs_server_serve_one; send-door encode_data census in the
//! shell door 0 -> 1. Header (1)/(2) facts above flip with them.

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

fn chain(src: &str, anchors: &[&str], label: &str) {
    let mut prev: Option<usize> = None;
    for anchor in anchors {
        let at = idx(src, anchor);
        if let Some(pr) = prev {
            assert!(pr < at, "{label}: anchor order must increase at {anchor}");
        }
        prev = Some(at);
    }
}

// ---------------------------------------------------------------------
// (1) serve_wire_request Write arm admission census + order.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave47_sec_serve_write_arm_admission_pin() {
    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let serve = window(&wt, "pub fn serve_wire_request(", "pub fn serve_wire_request_bytes(");
    assert_eq!(count(serve, "write_data: Option<&[u8]>"), 1, "serve write_data param census (wave47)");
    let w = window(serve, "VfsOpcode::Write =>", "VfsOpcode::Seek =>");
    assert_eq!(count(w, "s.aux0 > WIRE_DATA_MAX_LEN as u64"), 1, "Write aux0 cap census (wave47)");
    assert_eq!(count(w, "VfsError::FileTooLarge"), 1, "Write cap refusal census (wave47)");
    assert_eq!(count(w, "let want = s.aux0 as usize"), 1, "Write want-cast census (wave47)");
    assert_eq!(count(w, "Some(d) if d.len() == want"), 1, "Write Some length-equality census (wave47)");
    assert_eq!(count(w, "None if want == 0"), 1, "Write None zero-only census (wave47)");
    assert_eq!(count(w, "VfsError::InvalidMessageSize"), 1, "Write mismatch refusal census (wave47)");
    assert_eq!(count(w, "recon_write_typed(&s, serve_buf_ptr(s.aux0 as u32))"), 1, "Write recon census (wave47)");
    assert_eq!(count(w, "handle_write(&req, src)"), 1, "Write dispatch census (wave47)");
    assert_eq!(count(w, "u64_payload(rsp.bytes)"), 1, "Write reply payload census (wave47)");
    assert_eq!(count(w, "serve_fail"), 3, "Write fail-closed exits: cap, mismatch, recon (wave47)");
    // Admission precedes any copy: the arm slices/copies nothing;
    // the only bytes handle_write can see are gated src above.
    assert_eq!(count(w, "copy_from_slice"), 0, "Write arm copies nothing census (wave47)");
    assert_eq!(count(w, "src["), 0, "Write arm never slices src census (wave47)");
    assert_eq!(count(w, "decode_data"), 0, "Write arm never decodes census (wave47)");
    assert_eq!(count(w, "encode_data"), 0, "Write arm never encodes census (wave47)");
    chain(
        w,
        &[
            "s.aux0 > WIRE_DATA_MAX_LEN as u64",
            "let want = s.aux0 as usize",
            "Some(d) if d.len() == want",
            "recon_write_typed",
            "handle_write(&req, src)",
        ],
        "Write admission order cap<cast<equality<recon<dispatch (wave47)",
    );
    // Contrast: the Read arm caps staging by min(), never by the
    // Write FileTooLarge gate; the as-u64 cap spelling is Write-only.
    let r = window(serve, "VfsOpcode::Read =>", "VfsOpcode::Write =>");
    assert_eq!(count(&r, "WIRE_DATA_MAX_LEN as u64"), 0, "Read arm has no Write cap spelling (wave47)");
    assert_eq!(count(&serve, "s.aux0 > WIRE_DATA_MAX_LEN as u64"), 1, "serve-wide Write cap spelling census (wave47)");
}

// ---------------------------------------------------------------------
// (2) decode_data definition bounds: length words before the copy.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave47_sec_decode_data_definition_bounds_pin() {
    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    assert_eq!(count(&wt, "pub fn decode_data("), 1, "decode_data definition census (wave47)");
    let dec = window(&wt, "pub fn decode_data(", "fn put_u16(");
    assert_eq!(count(dec, "input.len() < WIRE_FRAME_BYTES"), 1, "decode input-minimum census (wave47)");
    assert_eq!(count(dec, "!input.len().is_multiple_of(WIRE_FRAME_BYTES)"), 1, "decode frame-multiple census (wave47)");
    assert_eq!(count(dec, "get_u32(input, 0) != WIRE_DATA_MAGIC"), 1, "decode magic census (wave47)");
    assert_eq!(count(dec, "let total_len = get_u32(input, 4) as usize"), 1, "decode total_len word census (wave47)");
    assert_eq!(count(dec, "if total_len > WIRE_DATA_MAX_LEN"), 1, "decode total_len cap census (wave47)");
    assert_eq!(count(dec, "data_encoded_len(total_len)"), 1, "decode expected-bytes census (wave47)");
    assert_eq!(count(dec, "total_len.div_ceil(WIRE_DATA_CHUNK_PAYLOAD_MAX)"), 1, "decode expected-chunks census (wave47)");
    assert_eq!(count(dec, "get_u32(input, 8) as usize != expected_chunks"), 1, "decode chunk-count word census (wave47)");
    assert_eq!(count(dec, "input.len() != expected_bytes"), 1, "decode exact-input-length census (wave47)");
    assert_eq!(count(dec, "if out.len() < total_len"), 1, "decode out-capacity census (wave47)");
    assert_eq!(count(dec, "get_u32(input, base + 4) as usize != offset"), 1, "decode chunk-offset word census (wave47)");
    assert_eq!(count(dec, "get_u32(input, base + 8) as usize"), 1, "decode chunk_len word census (wave47)");
    assert_eq!(count(dec, "if chunk_len != expected_len"), 1, "decode chunk-length equality census (wave47)");
    assert_eq!(count(dec, "out[offset..offset + chunk_len].copy_from_slice(chunk)"), 1, "decode single copy site census (wave47)");
    assert_eq!(count(dec, "copy_from_slice"), 1, "decode copies nowhere else census (wave47)");
    assert_eq!(count(dec, "Ok(total_len)"), 1, "decode success census (wave47)");
    assert_eq!(count(dec, "VfsError::InvalidMessageSize"), 6, "decode size-refusal census (wave47)");
    assert_eq!(count(dec, "VfsError::InvalidInput"), 6, "decode input-refusal census (wave47)");
    assert_eq!(count(dec, "VfsError::InvalidReservedField"), 2, "decode reserved-refusal census (wave47)");
    chain(
        dec,
        &[
            "!input.len().is_multiple_of(WIRE_FRAME_BYTES)",
            "if total_len > WIRE_DATA_MAX_LEN",
            "input.len() != expected_bytes",
            "if out.len() < total_len",
            "if chunk_len != expected_len",
            "out[offset..offset + chunk_len].copy_from_slice(chunk)",
            "Ok(total_len)",
        ],
        "decode bound order frame<cap<exact<out<chunk<copy<ok (wave47)",
    );
}

// ---------------------------------------------------------------------
// (3) Cap constants: one 4096 payload cap sizes staging + trailers.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave47_sec_cap_constants_pin() {
    use veridian_vfs_proto::wire_transport::{data_encoded_len, WIRE_DATA_BUF_BYTES, WIRE_DATA_MAX_LEN};
    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    assert_eq!(count(&wt, "pub const WIRE_DATA_MAX_LEN: usize = VFS_MAX_MOCK_REGION_SIZE;"), 1, "WIRE_DATA_MAX_LEN definition census (wave47)");
    assert_eq!(count(&wt, "pub const WIRE_DATA_BUF_BYTES: usize = 8256;"), 1, "WIRE_DATA_BUF_BYTES definition census (wave47)");
    assert_eq!(count(&wt, "assert!(WIRE_DATA_BUF_BYTES == data_encoded_len(WIRE_DATA_MAX_LEN).unwrap())"), 1, "staging-exactness assert census (wave47)");
    assert_eq!(WIRE_DATA_MAX_LEN, 4096, "data cap literal (wave47)");
    assert_eq!(WIRE_DATA_MAX_LEN, veridian_vfs_proto::VFS_MAX_MOCK_REGION_SIZE, "data cap aliases mock region cap (wave47)");
    assert_eq!(WIRE_DATA_BUF_BYTES, 8256, "encoded staging literal (wave47)");
    assert_eq!(data_encoded_len(WIRE_DATA_MAX_LEN), Some(8256), "maximal trailer encoded length (wave47)");
    assert_eq!(data_encoded_len(0), Some(64), "empty trailer is one header frame (wave47)");
}

// ---------------------------------------------------------------------
// (4) vfs_server_serve_one today: write_data None, Read-only staging.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave47_sec_serve_one_write_data_none_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let serve_one = window(&main, "fn vfs_server_serve_one() {", "extern \"C\" fn vfs_server_thread_entry");
    let pre = window(&main, "fn vfs_server_serve_one() {", "serve_wire_request(");
    assert_eq!(count(pre, "None,"), 0, "serve_one pre-call None census (wave47)");
    let call_start = idx(&main, "fn vfs_server_serve_one() {");
    let call_win = &main[call_start..idx(&main[call_start..], "reply_buf,") + call_start];
    assert_eq!(count(call_win, "None,"), 1, "serve_one write_data None census (wave47)");
    assert_eq!(count(call_win, "wire_transport::serve_wire_request("), 1, "serve_one dispatch census (wave47)");
    assert!(idx(call_win, "is_read") < idx(call_win, "serve_wire_request("), "Read staging gate precedes serve (wave47)");
    assert_eq!(count(&serve_one, "decode_data"), 0, "serve_one never decodes trailer census (wave47)");
    assert_eq!(count(&serve_one, "VfsOpcode::Write"), 0, "serve_one never special-cases Write census (wave47)");
    assert_eq!(count(&serve_one, "VfsOpcode::Read"), 1, "serve_one Read-special census (wave47)");
    assert_eq!(count(&serve_one, "let mut no_data: [u8; 0] = [];"), 1, "serve_one non-Read zero staging census (wave47)");
    assert_eq!(count(&serve_one, "&mut no_data[..]"), 1, "serve_one zero-length data_out census (wave47)");
    assert_eq!(count(&serve_one, "&mut data_buf[..]"), 1, "serve_one Read data_buf staging census (wave47)");
    // encode_data in serve_one is the Read reply trailer only,
    // strictly after the serve call; the qualified-call census is 1
    // (the second bare naming is the wave40 comment).
    assert_eq!(count(&serve_one, "wire_transport::encode_data("), 1, "serve_one encode_data call census (wave47)");
    assert!(idx(&serve_one, "serve_wire_request(") < idx(&serve_one, "wire_transport::encode_data("), "Read trailer encodes after serve (wave47)");
    // Contrast: the only decode_data( in main.rs is shell-side;
    // serve_one owning zero of them is the pre-implementation fact.
    assert_eq!(count(&main, "decode_data("), 1, "main decode_data call census: shell-side only (wave47)");
    // Staging buffers a future Write leg needs already exist at
    // exactly the cap sizes; neither is sized by a wire word.
    assert_eq!(count(&main, "static mut VFS_SERVER_DATA_BUF: [u8; veridian_vfs_proto::wire_transport::WIRE_DATA_MAX_LEN]"), 1, "server data staging cap-sized census (wave47)");
    assert_eq!(count(&main, "static mut VFS_SERVER_TRAILER_BUF: [u8; veridian_vfs_proto::wire_transport::WIRE_DATA_BUF_BYTES]"), 1, "server trailer staging cap-sized census (wave47)");
}

// ---------------------------------------------------------------------
// (5) encode side + verdict: both copy sites gate on the cap first;
//     hostile decode lengths refuse behaviorally, never copy out.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave47_sec_encode_decode_hostile_lengths_pin() {
    use veridian_vfs_proto::wire_transport::{decode_data, encode_data, WIRE_DATA_BUF_BYTES, WIRE_DATA_MAX_LEN};
    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let enc = window(&wt, "pub fn encode_data(", "pub fn decode_data(");
    assert_eq!(count(enc, "if payload.len() > WIRE_DATA_MAX_LEN"), 1, "encode payload cap census (wave47)");
    assert_eq!(count(enc, "if out.len() < total"), 1, "encode out cap census (wave47)");
    assert_eq!(count(enc, "copy_from_slice(&payload[start..end])"), 1, "encode single copy site census (wave47)");
    chain(
        enc,
        &["if payload.len() > WIRE_DATA_MAX_LEN", "if out.len() < total", "copy_from_slice(&payload[start..end])"],
        "encode bound order cap<out<copy (wave47)",
    );

    // Behavioral: a well-formed trailer decodes; patching the
    // total_len length word past the cap refuses, and an
    // undersized out refuses — neither delivers bytes.
    let payload = [9u8, 8, 7, 6];
    let mut wire = [0u8; WIRE_DATA_BUF_BYTES];
    let n = encode_data(&mut wire, &payload).unwrap();
    let mut out = [0u8; WIRE_DATA_MAX_LEN];
    assert_eq!(decode_data(&wire[..n], &mut out).unwrap(), 4, "decode roundtrip length (wave47)");
    assert_eq!(&out[..4], &payload, "decode roundtrip bytes (wave47)");

    let mut hostile = wire;
    hostile[4..8].copy_from_slice(&((WIRE_DATA_MAX_LEN as u32) + 1).to_le_bytes());
    let err = decode_data(&hostile[..n], &mut out).unwrap_err();
    assert!(format!("{err:?}").contains("InvalidMessageSize"), "oversize total_len word refused (wave47)");

    let mut short = [0u8; 2];
    let err = decode_data(&wire[..n], &mut short).unwrap_err();
    assert!(format!("{err:?}").contains("InvalidMessageSize"), "undersized out refused (wave47)");
}
