//! Lane 8 Wave-41 (shell Read-trailer drain):
//! adversarial pins for the derivation chain and its shell-side
//! drain. (1) Frame derivation: encode_data writes total_len at
//! byte offset 4 and chunk_count at offset 8, data_encoded_len
//! gives one header frame plus two frames per 64-byte chunk, the
//! queue transport exchange derives the trailer length from the
//! first trailer frame with get_u32(first, 4), and the server
//! entry sends the trailer only after a successful Read reply.
//! (2) Shell drain: bounded trailer and data buffers derived from
//! the wire caps, the Read-and-Ok gate, the word0 word1 header
//! derivation, every cap before the trailer loop, and decode_data
//! before the Decoded construction. (3) Not wired: cat still
//! discards the recv outcome and never names data_len. Test-only:
//! no production code changed by this file. QEMU absent: TESTED
//! only.

use crate::source_pins;
use veridian_vfs_proto::wire_codec::WIRE_FRAME_BYTES;
use veridian_vfs_proto::wire_transport::{
    data_encoded_len, WIRE_DATA_BUF_BYTES, WIRE_DATA_CHUNK_PAYLOAD_MAX, WIRE_DATA_MAX_LEN,
};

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
// (1) Frame derivation. data_encoded_len(len) is one trailer
// header frame plus two frames (chunk header and payload) per
// 64-byte chunk, so an empty payload is one frame and the maximal
// payload fills the staging cap exactly. encode_data writes
// total_len at offset 4 (the high half of word 0 on the wire) and
// chunk_count at offset 8 (the low half of word 1). The queue
// transport exchange derives its trailer length from offset 4 of
// the first trailer frame, and the server entry gates the trailer
// on Read plus a decoded Ok reply after the reply frames.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_trailer_frame_derivation_pin() {
    for len in [0usize, 1, 63, 64, 65, 4095, 4096] {
        let chunks = len.div_ceil(WIRE_DATA_CHUNK_PAYLOAD_MAX);
        let frames = data_encoded_len(len).unwrap() / WIRE_FRAME_BYTES;
        assert_eq!(frames, 1 + 2 * chunks, "trailer frames for len {len}");
    }
    assert_eq!(data_encoded_len(0), Some(64), "empty trailer is the header frame only");
    assert_eq!(data_encoded_len(5), Some(192), "five-byte trailer frames");
    assert_eq!(WIRE_DATA_MAX_LEN, 4096, "data payload cap literal");
    assert_eq!(WIRE_DATA_CHUNK_PAYLOAD_MAX, 64, "chunk payload literal");
    assert_eq!(WIRE_DATA_BUF_BYTES, 8256, "data buffer cap literal");
    assert_eq!(WIRE_DATA_BUF_BYTES, data_encoded_len(WIRE_DATA_MAX_LEN).unwrap(), "staging cap holds the maximal trailer exactly");
    assert_eq!(WIRE_DATA_BUF_BYTES / WIRE_FRAME_BYTES, 129, "maximal trailer frames");

    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let enc = window(&wt, "pub fn encode_data(", "pub fn decode_data(");
    assert_eq!(count(&enc, "put_u32(out, 4, payload.len() as u32);"), 1, "total_len offset 4 encode census");
    assert_eq!(count(&enc, "put_u32(out, 8, chunks as u32);"), 1, "chunk_count offset 8 encode census");
    let exchange = window(&wt, "fn exchange(", "impl VfsTransport for QueueServeTransport");
    assert_eq!(count(&exchange, "let total_len = get_u32(&first, 4) as usize;"), 1, "queue exchange trailer derivation census");
    assert_eq!(count(&exchange, "let total = data_encoded_len(total_len).ok_or(VfsError::InvalidMessageSize)?;"), 1, "queue exchange trailer length census");
    assert_eq!(count(&wt, "pub const fn data_encoded_len(payload_len: usize) -> Option<usize> {"), 1, "data_encoded_len definition census");

    let main = source_pins::read_anchor("init/src/main.rs");
    let serve = window(&main, "fn vfs_server_serve_one()", "fn vfs_server_thread_entry");
    assert_eq!(count(&serve, "let is_read = dec.opcode == veridian_vfs_proto::ipc::VfsOpcode::Read;"), 1, "server is_read derivation census");
    assert_eq!(count(&serve, "if rd.result.is_ok() {"), 1, "server Ok trailer gate census");
    assert_eq!(count(&serve, "wire_transport::encode_data("), 1, "server trailer encode census");
    assert_eq!(count(&serve, "&data_buf[..outcome.data_len]"), 1, "server trailer payload census");
    assert!(idx(&serve, "send_words(vfs_boot::VFS_SERVER_SEND_SLOT") < idx(&serve, "wire_transport::encode_data("), "reply frames before trailer encode (wave46: server-local slot)");
    assert!(idx(&serve, "rd.result.is_ok()") < idx(&serve, "wire_transport::encode_data("), "Ok gate before trailer encode");
}

// ---------------------------------------------------------------------
// (2) Shell drain. The buffers derive from the wire caps (8256
// encoded, 129 frames, 4096 decoded). In the reply attempt the
// gate is the decoded Read opcode plus is_ok, the header fields
// come from word 0 high half and word 1 low half, the magic, the
// payload cap, the chunk count, the encoded length, the frame
// cap, and the reply payload byte count are all checked before
// the trailer loop, and decode_data runs before Decoded.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_shell_trailer_drain_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    assert_eq!(count(&main, "const SHELL_VFS_TRAILER_BUF_BYTES: usize ="), 1, "trailer buffer cap definition census");
    assert_eq!(count(&main, "const SHELL_VFS_TRAILER_MAX_FRAMES: usize = SHELL_VFS_TRAILER_BUF_BYTES"), 1, "trailer frames cap definition census");
    assert_eq!(count(&main, "const SHELL_VFS_DATA_BUF_BYTES: usize = veridian_vfs_proto::wire_transport::WIRE_DATA_MAX_LEN;"), 1, "data buffer cap definition census");
    assert_eq!(count(&main, "static mut SHELL_VFS_TRAILER_BUF: [u8; SHELL_VFS_TRAILER_BUF_BYTES]"), 1, "trailer buffer definition census");
    assert_eq!(count(&main, "static mut SHELL_VFS_DATA_BUF: [u8; SHELL_VFS_DATA_BUF_BYTES]"), 1, "data buffer definition census");
    assert_eq!(count(&main, "data_len: usize,"), 1, "Decoded data_len field census");

    let try_recv = window(&main, "fn shell_vfs_try_recv()", "fn shell_shmem_push");
    assert_eq!(count(&try_recv, "if dec.opcode == veridian_vfs_proto::ipc::VfsOpcode::Read && dec.result.is_ok() {"), 1, "trailer gate census");
    assert_eq!(count(&try_recv, "shell_vfs_recv_frame(&mut tfirst)"), 1, "trailer first frame recv census");
    assert_eq!(count(&try_recv, "shell_vfs_recv_frame(&mut tnext)"), 1, "trailer loop frame recv census");
    assert_eq!(count(&try_recv, "shell_vfs_recv_frame(&mut first)"), 1, "reply first frame recv census kept");
    assert_eq!(count(&try_recv, "shell_vfs_recv_frame(&mut next)"), 1, "reply loop frame recv census kept");
    assert_eq!(count(&try_recv, "let total_len = (tfirst.words[0] >> 32) as u32 as usize;"), 1, "total_len word0 derivation census");
    assert_eq!(count(&try_recv, "let chunk_count = tfirst.words[1] as u32 as usize;"), 1, "chunk_count word1 derivation census");
    assert_eq!(count(&try_recv, "(tfirst.words[0] as u32) != veridian_vfs_proto::wire_transport::WIRE_DATA_MAGIC"), 1, "trailer magic census");
    assert_eq!(count(&try_recv, "total_len > veridian_vfs_proto::wire_transport::WIRE_DATA_MAX_LEN"), 1, "trailer payload cap census");
    assert_eq!(count(&try_recv, "veridian_vfs_proto::wire_transport::data_encoded_len(total_len)"), 1, "trailer encoded length census");
    assert_eq!(count(&try_recv, "trailer_frames > SHELL_VFS_TRAILER_MAX_FRAMES"), 1, "trailer frame cap census");
    assert_eq!(count(&try_recv, "u64::from_le_bytes(payload_bytes) != total_len as u64"), 1, "reply payload cross-check census");
    assert_eq!(count(&try_recv, "while tsent < trailer_frames {"), 1, "trailer frame loop census");
    assert_eq!(count(&try_recv, "addr_of_mut!(SHELL_VFS_TRAILER_BUF)"), 1, "trailer buffer use census");
    assert_eq!(count(&try_recv, "addr_of_mut!(SHELL_VFS_DATA_BUF)"), 1, "data buffer use census");
    assert_eq!(count(&try_recv, "veridian_vfs_proto::wire_transport::decode_data("), 1, "trailer decode census in try_recv");
    assert_eq!(count(&main, "wire_transport::decode_data"), 1, "trailer decode census file-wide");

    assert!(idx(&try_recv, "decode_reply") < idx(&try_recv, "dec.opcode =="), "reply decode before trailer gate");
    assert!(idx(&try_recv, "dec.opcode ==") < idx(&try_recv, "shell_vfs_recv_frame(&mut tfirst)"), "gate before trailer recv");
    assert!(idx(&try_recv, "let total_len = (tfirst.words[0] >> 32)") < idx(&try_recv, "data_encoded_len(total_len)"), "header derivation before encoded length");
    assert!(idx(&try_recv, "total_len > veridian_vfs_proto::wire_transport::WIRE_DATA_MAX_LEN") < idx(&try_recv, "while tsent < trailer_frames"), "payload cap before trailer loop");
    assert!(idx(&try_recv, "trailer_frames > SHELL_VFS_TRAILER_MAX_FRAMES") < idx(&try_recv, "while tsent < trailer_frames"), "frame cap before trailer loop");
    assert!(idx(&try_recv, "u64::from_le_bytes(payload_bytes)") < idx(&try_recv, "while tsent < trailer_frames"), "cross-check before trailer loop");
    assert!(idx(&try_recv, "while tsent < trailer_frames") < idx(&try_recv, "decode_data"), "trailer loop before decode");
    assert!(idx(&try_recv, "decode_data") < idx(&try_recv, "ShellVfsRecvOutcome::Decoded {"), "trailer decode before Decoded construction");
}

// ---------------------------------------------------------------------
// (3) Not wired. The ls arm ignores the new field, the cat arm
// still discards the whole outcome, and no dispatch arm reads the
// drained bytes this wave.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave41_cat_not_wired_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let exec = window(&main, "fn execute_command", "fn shell_main");
    assert_eq!(count(&exec, "data_len: _,"), 1, "ls ignores drained length census");
    assert_eq!(count(&exec, "let _ = shell_vfs_try_recv();"), 1, "cat discards recv outcome census");
    let cat = &exec[idx(&exec, "parse_cat")..];
    assert_eq!(count(&cat, "data_len"), 6, "cat arm reads drained data (wave43)");
    assert_eq!(count(&cat, "SHELL_VFS_DATA_BUF"), 6, "cat arm touches the data buffer (wave43)");
}
