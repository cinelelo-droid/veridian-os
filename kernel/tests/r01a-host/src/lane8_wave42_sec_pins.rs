//! Lane 8 Wave-42 (sec40): adversarial review pins for the two
//! Wave-41 production changes, falsification attempted per claim.
//!
//! (1) Lane1 trailer drain in `shell_vfs_try_recv`: every cap
//! (magic, payload cap, chunk count, encoded length, frame cap)
//! and the payload cross-check precede the trailer receive loop;
//! hostile headers fail to DecodeFailed before any further frame
//! is taken; mid-loop refusal fails to Unavailable; the decoded
//! length is reported only when `decode_data` returns exactly
//! `total_len`. Behavioral pins exercise the same hostile
//! mutations against the production `decode_data` backstop.
//!
//! (2) Lane3 parent-revoke cleanup in the grant arm: the revoke
//! runs only when the slot 12 mint landed (`endpoint_granted`);
//! the cascade chain retype-insert assigns a CDT root
//! (`ensure_root_cdt_node`), mint derives the child node from
//! the parent (`derive_cdt_node` in `mint_cap_to_cnode_slot`),
//! `CDT::revoke` frees the subtree, and `revoke_cap_in_slot`
//! sweeps every cnode of invalid-node caps. Refusal direction
//! is safe: retype or slot 12 refusal never reaches the revoke.
//!
//! Test-only: no production code changed by this file (no
//! body-proven defect found; see lane commit notes). QEMU
//! absent: TESTED only.

use crate::source_pins;
use veridian_vfs_proto::wire_transport::{
    data_encoded_len, decode_data, encode_data, WIRE_DATA_BUF_BYTES, WIRE_DATA_MAX_LEN,
    WIRE_DATA_MAGIC,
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
    src.find(needle).unwrap_or_else(|| panic!("anchor must exist"))
}

fn try_recv_window<'a>(main: &'a str) -> &'a str {
    window(main, "fn shell_vfs_try_recv()", "fn shell_shmem_push")
}

// ---------------------------------------------------------------------
// (1a) Bounds before the trailer loop. The header frame is
// necessarily received and parsed first; every derived cap and
// the payload cross-check must land before `while tsent ...`
// receives another frame, so a hostile header can force at most
// the one header receive already taken.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_sec_trailer_bounds_before_loop_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let w = try_recv_window(&main);
    assert_eq!(
        count(
            w,
            "if dec.opcode == veridian_vfs_proto::ipc::VfsOpcode::Read && dec.result.is_ok() {"
        ),
        1,
        "Read-and-Ok trailer gate census"
    );
    let loop_at = idx(w, "while tsent < trailer_frames {");
    for anchor in [
        "(tfirst.words[0] as u32) != veridian_vfs_proto::wire_transport::WIRE_DATA_MAGIC",
        "total_len > veridian_vfs_proto::wire_transport::WIRE_DATA_MAX_LEN",
        "total_len.div_ceil(",
        "data_encoded_len(total_len)",
        "trailer_frames > SHELL_VFS_TRAILER_MAX_FRAMES",
        "dec.payload.len() != 8",
        "u64::from_le_bytes(payload_bytes) != total_len as u64",
    ] {
        assert!(
            idx(w, anchor) < loop_at,
            "cap/cross-check must precede trailer loop: {anchor}"
        );
    }
    // Header derivation shape: total_len is the high half of
    // word 0 (byte offset 4), chunk_count the low half of word 1
    // (byte offset 8), matching encode_data put_u32 offsets.
    assert_eq!(
        count(w, "let total_len = (tfirst.words[0] >> 32) as u32 as usize;"),
        1,
        "total_len derivation census"
    );
    assert_eq!(
        count(w, "let chunk_count = tfirst.words[1] as u32 as usize;"),
        1,
        "chunk_count derivation census"
    );
}

// ---------------------------------------------------------------------
// (1b) Hostile header paths fail closed. Refused receives map
// to Unavailable (dispatch unchanged); bad headers map to
// DecodeFailed before the loop; the decoded length is set only
// on an exact decode_data match, before Decoded construction.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_sec_trailer_hostile_paths_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let w = try_recv_window(&main);
    // First trailer receive refusal -> Unavailable, before any
    // header field is read.
    let tfirst_at = idx(w, "let mut tfirst = ShellVfsRecvOutput::new();");
    let unavail = find_after(w, tfirst_at, "return ShellVfsRecvOutcome::Unavailable;");
    assert!(
        unavail < idx(w, "let total_len ="),
        "tfirst refusal must precede header parse"
    );
    // Mid-loop refusal -> Unavailable (never a partial Decoded).
    let loop_at = idx(w, "while tsent < trailer_frames {");
    let mid_unavail = find_after(w, loop_at, "return ShellVfsRecvOutcome::Unavailable;");
    assert!(mid_unavail > loop_at, "mid-loop refusal arm exists");
    // Header failures -> DecodeFailed (magic/cap/chunk-count are
    // one combined guard; encoded-length, frame-cap, payload
    // length and payload value are separate guards).
    assert_eq!(
        count(w, "ShellVfsRecvOutcome::DecodeFailed"),
        13,
        "DecodeFailed census: reply words_to_frame x2, reply decode, \
         header guard, encoded len, frame cap, payload len, payload value, \
         trailer words_to_frame x2, decode_data mismatch, \
         Open short payload + INVALID zero handle (wave43)"
    );
}

#[test]
fn lane8_wave42_sec_trailer_decode_gate_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let w = try_recv_window(&main);
    let gate = "Ok(n) if n == total_len => data_len = n,";
    assert_eq!(count(w, gate), 1, "exact decode gate census");
    assert_eq!(
        count(w, "decode_data("),
        1,
        "single decode_data backstop call census"
    );
    assert!(
        idx(w, gate) < idx(w, "ShellVfsRecvOutcome::Decoded {"),
        "data_len is set only before Decoded construction"
    );
    // Write bound: each loop write is off..off+64 with
    // tsent < trailer_frames, and trailer_bytes was capped at
    // the buffer size before the loop.
    assert_eq!(
        count(w, "n <= SHELL_VFS_TRAILER_BUF_BYTES"),
        1,
        "encoded-length buffer cap census"
    );
    assert_eq!(
        count(w, "&mut trailer_buf[off..off + WIRE_FRAME_BYTES]"),
        1,
        "bounded trailer write census"
    );
}

// ---------------------------------------------------------------------
// (1c) Payload cross-check derivation. serve_wire_request's
// Read arm reports data_len == rsp.bytes on Ok and encodes the
// reply payload as u64_payload(rsp.bytes); the server entry
// stages exactly outcome.data_len bytes into encode_data. So
// trailer total_len must equal the reply payload count — the
// shell check is neither vacuous nor divergent.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_sec_trailer_payload_crosscheck_pin() {
    let wt = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let serve = window(&wt, "pub fn serve_wire_request(", "pub fn serve_wire_request_bytes(");
    let read_at = idx(serve, "VfsOpcode::Read => {");
    let len_at = idx(serve, "let data_len = if rsp.header.result.is_err() {");
    let pay_at = idx(serve, "let payload = u64_payload(rsp.bytes);");
    assert!(
        read_at < len_at && len_at < pay_at,
        "Read arm derives data_len then payload from rsp.bytes"
    );
    assert_eq!(
        count(serve, "rsp.bytes as usize"),
        1,
        "Ok data_len == rsp.bytes census"
    );
    let main = source_pins::read_anchor("init/src/main.rs");
    let srv = window(&main, "fn vfs_server_serve_one()", "fn boot_vfs_server()");
    assert_eq!(count(srv, "if rd.result.is_ok() {"), 1, "server trailer gate census");
    assert_eq!(
        count(srv, "&data_buf[..outcome.data_len]"),
        1,
        "server stages outcome.data_len census"
    );
    assert!(
        idx(srv, "if rd.result.is_ok() {") < idx(srv, "encode_data("),
        "server trailer follows the Ok gate"
    );
}

// ---------------------------------------------------------------------
// (1d) Behavioral backstop: production encode_data/decode_data
// accept a well-formed trailer and refuse every hostile header
// mutation the shell pre-checks mirror (oversize total_len,
// wrong chunk_count, bad magic, truncation). Frame-cap
// arithmetic: empty = 1 frame, maximal = 129 frames == cap.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_sec_trailer_decode_backstop_behavior_pin() {
    assert_eq!(data_encoded_len(0), Some(64), "empty trailer is one frame");
    assert_eq!(
        data_encoded_len(WIRE_DATA_MAX_LEN),
        Some(WIRE_DATA_BUF_BYTES),
        "maximal trailer fills the staging cap exactly"
    );
    assert_eq!(
        WIRE_DATA_BUF_BYTES / 64,
        129,
        "maximal trailer frame count"
    );
    let payload: Vec<u8> = (0..100u32).map(|i| (i % 251) as u8).collect();
    let mut enc = vec![0u8; WIRE_DATA_BUF_BYTES];
    let n = encode_data(&mut enc, &payload).expect("encode valid payload");
    assert_eq!(n, data_encoded_len(payload.len()).unwrap());
    let mut out = vec![0u8; WIRE_DATA_MAX_LEN];
    assert_eq!(decode_data(&enc[..n], &mut out), Ok(100), "valid trailer decodes");
    assert_eq!(&out[..100], payload.as_slice(), "payload round-trips");

    let mut hostile = enc.clone();
    hostile[4..8].copy_from_slice(&((WIRE_DATA_MAX_LEN + 1) as u32).to_le_bytes());
    assert!(decode_data(&hostile[..n], &mut out).is_err(), "oversize total_len refused");

    let mut hostile = enc.clone();
    hostile[8..12].copy_from_slice(&99u32.to_le_bytes());
    assert!(decode_data(&hostile[..n], &mut out).is_err(), "wrong chunk_count refused");

    let mut hostile = enc.clone();
    hostile[0..4].copy_from_slice(&0xDEAD_BEEFu32.to_le_bytes());
    assert!(decode_data(&hostile[..n], &mut out).is_err(), "bad magic refused");
    assert_ne!(WIRE_DATA_MAGIC, 0xDEAD_BEEF);

    assert!(decode_data(&enc[..n - 64], &mut out).is_err(), "truncated trailer refused");
}

// ---------------------------------------------------------------------
// (2a) Refusal-direction safety in the grant arm. The parent
// revoke is reachable only behind `endpoint_granted` (retype
// landed AND slot 12 mint landed): a retype refusal
// short-circuits the slot 12 mint itself, and a slot 12 refusal
// leaves endpoint_granted false, so the parent is preserved on
// every path except the partial grant it cleans up.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_sec_grant_revoke_gating_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let arm = window(&main, "Step::GrantShellCap => {", "Step::MarkReady");
    assert_eq!(
        count(arm, "let endpoint_granted = cnode_mint("),
        1,
        "endpoint_granted definition census (wave46: reply retype moved to SpawnTask)"
    );
    let def_at = idx(arm, "let endpoint_granted = cnode_mint(");
    assert_eq!(
        count(&arm[def_at..], "&& cnode_mint("),
        1,
        "reply mint short-circuits behind endpoint_granted (wave46)"
    );
    assert_eq!(
        count(arm, "cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT)"),
        1,
        "single parent-revoke cleanup call census"
    );
    let guard_at = idx(arm, "if endpoint_granted {");
    let revoke_at = idx(arm, "cnode_revoke(vfs_boot::CPTR_VFS_ENDPOINT)");
    assert!(guard_at < revoke_at, "revoke is guarded by endpoint_granted");
    assert!(
        idx(arm, "let granted = endpoint_granted") < revoke_at,
        "revoke sits in the refusal branch after the grant verdict"
    );
    assert!(
        revoke_at < idx(arm, "StepOutcome::SeamBlocked"),
        "cleanup precedes the honest SeamBlocked verdict"
    );
}

// ---------------------------------------------------------------------
// (2b) Cascade reach, link by link in production bodies:
// retype inserts through insert_cap_slot (assigns a CDT root
// when nodeless); mint refuses a nodeless source and derives
// the child node from the parent; revoke_cap_in_slot refuses a
// nodeless target, revokes the CDT subtree, and sweeps every
// cnode removing invalid-node caps. The syscall resolves its
// single target in the caller's own root: no foreign-slot or
// second-argument addressing exists to bypass the cascade.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_sec_revoke_cascade_chain_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let ensure = window(&space, "fn ensure_root_cdt_node", "fn derive_cdt_node");
    assert_eq!(count(ensure, "create_root()"), 1, "root assignment census");
    let insert = window(&space, "fn insert_cap_slot(", "fn destination_slot_is_empty");
    assert_eq!(
        count(insert, "Self::ensure_root_cdt_node(&mut cap)?;"),
        1,
        "every insert assigns a CDT root when nodeless"
    );
    let retype = window(&space, "fn retype_into_slot(", "fn resolve_source_grantable(");
    assert_eq!(
        count(retype, "insert_cap_slot(root_cnode_id, dest_slot, new_cap.clone())"),
        1,
        "retype inserts through the root-assigning path"
    );
    let grantable = window(&space, "fn resolve_source_grantable(", "fn copy_cap_to_cnode_slot(");
    assert_eq!(
        count(grantable, "source capability missing CDT node"),
        1,
        "mint source must carry a CDT node"
    );
    assert_eq!(
        count(grantable, "source capability missing GRANT right"),
        1,
        "mint source must hold GRANT"
    );
    let mint = window(&space, "fn mint_cap_to_cnode_slot(", "fn revoke_cap_in_slot(");
    assert_eq!(
        count(mint, "derive_cdt_node(source_cap.cdt_node)"),
        1,
        "minted child derives its CDT node from the parent"
    );
    let sweep = window(
        &space,
        "fn revoke_cap_in_slot(",
        "pub(crate) fn deposit_ipc_caps_transactional(",
    );
    assert_eq!(
        count(sweep, "target capability has no CDT node"),
        1,
        "nodeless revoke target refused, never silently passed"
    );
    assert_eq!(count(sweep, "cdt.revoke(cdt_node)"), 1, "subtree revoke census");
    assert_eq!(
        count(sweep, "!cdt.is_valid(slot_cap.cdt_node)"),
        1,
        "global sweep predicate census"
    );
    assert_eq!(count(sweep, "cnode.remove(slot_idx)"), 1, "sweep removal census");

    let cdt = source_pins::read_anchor("kernel/src/cap/cdt.rs");
    let revoke = window(&cdt, "/// Revoke a node and all its descendants.", "pub fn is_valid");
    assert!(
        revoke.contains("first_child"),
        "revoke walks descendants, not a single node"
    );

    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let handler = window(&sys, "SYS_CNODE_REVOKE => {", "SYS_SIGNAL => {");
    assert_eq!(
        count(handler, "current_cspace_root()"),
        1,
        "revoke resolves in the caller cspace root"
    );
    assert_eq!(
        count(handler, "revoke_cap_in_slot(root.object_ref, frame.rdi)"),
        1,
        "single-target revoke census"
    );
    assert_eq!(
        count(handler, "frame.rsi"),
        0,
        "no second-argument foreign cnode addressing"
    );

    let runtime = source_pins::read_anchor("init/src/runtime.rs");
    let wrapper = window(&runtime, "pub(crate) fn cnode_revoke(", "pub(crate) fn sys_signal");
    assert_eq!(
        count(wrapper, "SYS_CNODE_REVOKE, target_cptr"),
        1,
        "init revoke wrapper passes a single target slot"
    );
}

// ---------------------------------------------------------------------
// (2c) Collateral bound: the sweep removes only caps whose CDT
// node the subtree revoke invalidated — the parent itself and
// its derived descendants. Independent roots (the reply parent
// at slot 2102, any pre-existing slot 13 occupant) keep valid
// nodes and survive; the server task, whose request endpoint
// is the revoked parent in the shared init cspace, yields on
// the resulting receive refusal instead of spinning.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave42_sec_revoke_collateral_bound_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let srv = window(&main, "fn vfs_server_serve_one()", "fn boot_vfs_server()");
    let recv_at = idx(srv, "recv_word(vfs_boot::VFS_SERVER_RECV_SLOT");
    assert!(
        recv_at < idx(srv, "yield_now();"),
        "server yields on first receive refusal (revoked parent included)"
    );
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let sweep = window(
        &space,
        "fn revoke_cap_in_slot(",
        "pub(crate) fn deposit_ipc_caps_transactional(",
    );
    assert_eq!(
        count(sweep, "slot_cap.cdt_node != CDT_NODE_NONE && !cdt.is_valid(slot_cap.cdt_node)"),
        1,
        "sweep touches only invalid-node caps; independent roots survive"
    );
}
