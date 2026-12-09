//! Lane 8 Wave-10 (fresh verification of integrated tip `57765c2ca`,
//! wave range `feece76d7..57765c2ca`): independent pins for the four
//! Wave-10 production changes in scope — (1) EDIT-before-THREADS
//! CONFIGURE funnel with hoisted admission end (Lane 3 proc9 + wave-10
//! integration pin updates), (2) microtensor-kv-cache first test
//! suite (78 tests) and its four overflow/fork production fixes
//! (Lane 7 sec8), (3) VFS server reply-validate parity incl. the D1
//! block transport (Lane 2 vfs8), and (4) codec-native second-path
//! frame kind with the Rename extension trailer deleted (Lane 1
//! shell8). Test-only: these pins observe production sources and
//! exercise the pure codec helpers; they change no production code.
//! QEMU is absent: nothing here claims a boot.

use crate::source_pins;
use veridian_vfs_proto::VfsError;
use veridian_vfs_proto::ipc::VfsOpcode;
use veridian_vfs_proto::types::{ProcessId, VfsHandle};
use veridian_vfs_proto::wire_codec::{
    WIRE_MAGIC, WIRE_MAX_PATH_LEN, WIRE_SECOND_PATH_MAGIC, WireRequest, decode_request,
    encode_request, encode_request_two_path, frame_count_for_path_len, frame_count_for_two_path,
};

/// Byte window of `src` starting at `needle`, ending before `end_needle`.
fn window<'a>(src: &'a str, needle: &str, end_needle: &str) -> &'a str {
    let start = src
        .find(needle)
        .unwrap_or_else(|| panic!("anchor {needle:?} must exist"));
    let rest = &src[start..];
    let end = rest
        .find(end_needle)
        .unwrap_or_else(|| panic!("end anchor {end_needle:?} must exist after {needle:?}"));
    &rest[..end]
}

fn normalized(src: &str) -> String {
    src.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------------
// (1) EDIT-before-THREADS funnel (Lane 3 proc9)
// ---------------------------------------------------------------------

/// Funnel order re-derived at the tip: admission begin, then the
/// page-table edit lock, then the target THREADS lock, then the
/// re-walk, then the first commit assignment — all inside the edit
/// closure. Exactly one admission end balances the begin, hoisted
/// after the closure so every exit path (stale, not-found, active,
/// validation refusal, success) flows through it once. The closure
/// takes no lock other than the target THREADS slot: no new
/// EDIT -> CORE/CAP/VMM edge is introduced by the funnel window.
#[test]
fn lane8_wave10_funnel_order_hoisted_admission_end_pin() {
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let inner = window(
        &sched,
        "fn configure_user_thread_identity_inner(",
        "/// Start thread execution.",
    );
    let begin = inner
        .find("vspace_thread_admission_begin(vspace)")
        .expect("admission begin");
    let edit = inner
        .find("crate::mm::vmm::with_page_table_edit_locked(|| {")
        .expect("EDIT acquisition");
    let thread_lock = inner
        .find("THREADS[thread_idx].lock()")
        .expect("target THREAD lock");
    let walk = inner
        .find("inspect_page(VirtAddr::new(entry))")
        .expect("funnel re-walk");
    let commit = inner
        .find("entry_slot.switch_ctx =")
        .expect("first commit assignment");
    assert!(
        begin < edit && edit < thread_lock && thread_lock < walk && walk < commit,
        "order must be admission -> EDIT -> THREADS -> inspect -> commit"
    );
    assert_eq!(
        inner.matches("vspace_thread_admission_begin").count(),
        1,
        "exactly one admission begin"
    );
    assert_eq!(
        inner.matches("vspace_thread_admission_end").count(),
        1,
        "single hoisted admission end balances all exits"
    );
    let close = inner[edit..].find("});").expect("edit closure close") + edit;
    let end = inner
        .find("vspace_thread_admission_end(vspace)")
        .expect("hoisted admission end");
    assert!(
        close < end,
        "admission end must run after the edit guard drops"
    );
    let closure = &inner[edit..close];
    assert_eq!(
        closure.matches(".lock()").count(),
        1,
        "closure takes only the target THREADS lock (no EDIT->CORE/CAP/VMM edge)"
    );
    assert!(
        closure.contains("THREADS[thread_idx].lock()"),
        "the sole closure lock is the THREADS slot"
    );
}

/// The accessor is the ONLY new take of the private edit lock and
/// stays crate-private: map_page, unmap_page, and the accessor are
/// the three takes; the scheduler holds exactly one accessor call.
#[test]
fn lane8_wave10_edit_accessor_only_new_take_pin() {
    let vmm = source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let n = normalized(&vmm);
    assert!(
        n.contains(
            "pub(crate) fn with_page_table_edit_locked<R>(f: impl FnOnce() -> R) -> R { \
                    let _page_table_edit = lock_page_table_edit(); f() }"
        ),
        "accessor must be pub(crate) and delegate to the guard take exactly once (wave-16)"
    );
    assert_eq!(
        n.matches("PAGE_TABLE_EDIT_LOCK.lock()").count(),
        3,
        "map_page + unmap_page + guard ctor: no fourth blocking take (wave-16)"
    );
    assert_eq!(
        n.matches("PAGE_TABLE_EDIT_LOCK.try_lock()").count(),
        1,
        "exactly one try-lock path (the unused guard ctor, wave-16)"
    );
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    assert_eq!(
        sched.matches("with_page_table_edit_locked").count(),
        2,
        "scheduler calls the accessor exactly twice (CONFIGURE funnel + START arg delivery, wave-13)"
    );
}

/// Spawn docs' closed-window claim, scoped to the funnel-editor
/// class: the proc9 text states an owner funnel edit cannot land
/// between inspect and first commit, bypass editors map kernel VAs
/// only, destroy stays excluded by admission, and the arm walks
/// remain a fail-closed residual. The proc8 STOPPED text (open
/// window, no accessor) must be gone.
#[test]
fn lane8_wave10_spawn_closed_window_doc_pin() {
    // Strip `//!` line markers so multi-line doc phrases join cleanly.
    let spawn_raw = source_pins::read_anchor("kernel/src/sched/spawn.rs");
    let spawn: String = spawn_raw
        .split_whitespace()
        .filter(|t| *t != "//!")
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        spawn.contains(
            "closed for the funnel-editor class (bypass editors map kernel VAs only; \
                        destroy stays excluded by admission)"
        ),
        "proc9 closed-window claim must scope bypass + destroy exclusions"
    );
    assert!(
        spawn.contains(
            "an owner edit between an arm walk and funnel entry can still diverge \
                        the mapping, but the funnel re-walk then refuses fail-closed"
        ),
        "arm residual must stay documented as fail-closed, not closed"
    );
    assert!(
        !spawn.contains("window remains open") && !spawn.contains("No accessor was added"),
        "proc8 open-window text must not survive proc9"
    );
}

// ---------------------------------------------------------------------
// (2) kv-cache fixes (Lane 7 sec8)
// ---------------------------------------------------------------------

/// Three checked/saturating arithmetic fixes at their cited sites:
/// layout offset/vector_range checked -> OffsetOverflow (forged
/// pub-field shapes cannot panic/wrap), multi per_token_len checked
/// -> MemoryPlanOverflow on validate()-passing hostile shapes, and
/// both planner total_kib/total_mib_ceil saturating (no unchecked
/// `total_bytes + ...` remains in either plan type).
#[test]
fn lane8_wave10_kv_overflow_sites_pin() {
    let layout = source_pins::read_anchor("crates/microtensor-kv-cache/src/layout.rs");
    let offset = window(&layout, "pub fn offset(", "pub fn vector_range(");
    assert!(
        offset.contains(".checked_mul(self.shape.head_dim)")
            && offset.contains(".checked_add(dim)")
            && offset.matches("OffsetOverflow").count() >= 6,
        "offset strides/parts must be checked with OffsetOverflow refusals"
    );
    assert!(
        layout.contains(".checked_add(self.shape.head_dim)")
            && !layout.contains("start + self.shape.head_dim"),
        "vector_range end must be checked, never unchecked add"
    );

    let multi = source_pins::read_anchor("crates/microtensor-kv-cache/src/multi.rs");
    let new_internal = window(&multi, "fn new_internal(", "fn per_token_len(&self)");
    assert!(
        new_internal.contains(".checked_mul(config.shape.kv_heads)")
            && new_internal.contains(".checked_mul(config.shape.head_dim)")
            && new_internal.contains("KvCacheError::MemoryPlanOverflow"),
        "per_token_len must be checked -> MemoryPlanOverflow before any use"
    );

    let planner = source_pins::read_anchor("crates/microtensor-kv-cache/src/planner.rs");
    assert_eq!(
        planner.matches("saturating_add(1023)").count(),
        2,
        "both plan types saturate total_kib"
    );
    assert_eq!(
        planner.matches("saturating_add(1024 * 1024 - 1)").count(),
        2,
        "both plan types saturate total_mib_ceil"
    );
    assert!(
        !planner.contains("(self.total_bytes + 1023)")
            && !planner.contains("(self.total_bytes + 1024 * 1024 - 1)"),
        "no unchecked overflow-add may remain in the planner"
    );
}

/// Fork refusal is transactional: the mid-block-head guard sits
/// after the pure prefix checks and BEFORE the validation pass,
/// the mutation pass, and the target-state assignment, so a refusal
/// leaves the target inactive with refcounts unchanged. The
/// `prefix_tokens > 0` conjunct keeps the zero-length fork accepted.
#[test]
fn lane8_wave10_kv_fork_guard_transactional_pin() {
    let multi = source_pins::read_anchor("crates/microtensor-kv-cache/src/multi.rs");
    let fork = window(
        &multi,
        "pub fn fork_sequence_prefix(",
        "pub fn sequence_len(",
    );
    let guard = fork
        .find("if prefix_tokens > 0 && src_is_full && src_head % self.config.block_size != 0")
        .expect("mid-block-head fork guard");
    let validation = fork.find("// Validation pass").expect("validation pass");
    let mutation = fork.find("// Mutation pass").expect("mutation pass");
    let activate = fork
        .find("self.sequence_states[tid] = SequenceState {")
        .expect("target activation");
    assert!(
        guard < validation && validation < mutation && mutation < activate,
        "guard must precede every mutation (transactional refusal)"
    );
    assert!(
        fork[guard..validation].contains("PrefixLengthNotBlockAligned"),
        "guard refusal error must be PrefixLengthNotBlockAligned"
    );
}

/// The 78-test suite is real, not vacuous scaffolding: the test
/// module is registered under cfg(test) and carries the four
/// production-fix regression tests by name, each asserting typed
/// errors and post-state (spot-read bodies in the wave-10 report).
#[test]
fn lane8_wave10_kv_test_suite_real_pin() {
    let lib = source_pins::read_anchor("crates/microtensor-kv-cache/src/lib.rs");
    assert!(
        lib.contains("#[cfg(test)]") && lib.contains("mod tests;"),
        "kv test module must be registered under cfg(test)"
    );
    let tests = source_pins::read_anchor("crates/microtensor-kv-cache/src/tests.rs");
    assert_eq!(
        tests.matches("#[test]").count(),
        78,
        "kv-cache suite must carry exactly 78 tests"
    );
    for regression in [
        "fn layout_forged_huge_shape_offset_no_panic()",
        "fn multi_new_overflow_shape_no_panic()",
        "fn plan_total_kib_mib_huge_no_overflow()",
        "fn multiseq_plan_total_kib_mib_huge_no_overflow()",
        "fn multi_fork_from_sliding_full_source_midblock_head_refused()",
    ] {
        assert!(
            tests.contains(regression),
            "missing regression {regression}"
        );
    }
    assert!(
        tests.contains("assert!(!c.sequence_is_active(SequenceId(1)).unwrap());"),
        "fork regression must assert the target stays inactive on refusal"
    );
}

// ---------------------------------------------------------------------
// (3) Server parity (Lane 2 vfs8)
// ---------------------------------------------------------------------

/// Every success reply is validate-before-return: 19 typed-validate
/// gates cover the 18 success ops (12 plain + 6 delivery; readdir
/// gates both its entry and EOF shapes). No handler returns a bare
/// success `rsp` ahead of its gate: each gate downgrades to the
/// op's `mk_err_*` carrying the validate error.
#[test]
fn lane8_wave10_server_validate_before_return_pin() {
    let server = source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");
    assert_eq!(
        server.matches("if let Err(e) = rsp.validate()").count(),
        19,
        "13 plain-op gates (readdir x2) + 6 delivery gates"
    );
    assert_eq!(
        server.matches("if let Err(error) = rsp.validate()").count(),
        0,
        "delivery gates use the same Err(e) downgrade shape"
    );
    // Field-bound mirrors on the producing side (wave-9 bounds):
    // open/create INVALID refusal, read/write overrun refusal,
    // seek negative-after-cast refusal.
    let n = normalized(&server);
    for mirror in [
        "if handle == VfsHandle::INVALID",
        "if bytes > dest.len() as u64",
        "if bytes > src.len() as u64",
        "if offset < 0",
    ] {
        assert!(n.contains(mirror), "missing producing-side bound {mirror}");
    }
    assert!(
        n.contains("zero name_len on an entry stays accepted")
            || server.contains("walker owns name semantics"),
        "readdir must keep walker-owns-names (no server name judgment)"
    );
    assert!(
        server.contains("validate_eof"),
        "readdir EOF shape must route through validate_eof dispatch"
    );
}

/// All 18 `mk_err_*` helpers build headers through the
/// `checked_err_header` gate (header.validate, InternalError
/// fallback): 18 gate calls, and the only two direct
/// `VfsReplyHeader::err(` constructions in the file are the gated
/// try + fallback pair inside the gate itself.
#[test]
fn lane8_wave10_server_checked_err_header_gate_pin() {
    let server = source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");
    assert_eq!(
        server.matches("fn mk_err_").count(),
        18,
        "18 mk_err helpers"
    );
    assert_eq!(
        server.matches("Self::checked_err_header(").count(),
        18,
        "every mk_err_* builds its header via checked_err_header"
    );
    let gate = window(&server, "fn checked_err_header(", "fn mk_err_open(");
    assert!(
        gate.contains("if header.validate().is_ok()") && gate.contains("VfsError::InternalError"),
        "gate must validate and fall back to InternalError"
    );
    assert_eq!(
        gate.matches("VfsReplyHeader::err(").count(),
        2,
        "gate holds the try + fallback header constructions"
    );
    assert_eq!(
        server.matches("VfsReplyHeader::err(").count(),
        2,
        "no mk_err_* may construct an ungated error header"
    );
}

/// D1 block delivery errors carry zeroed bodies: the observe
/// sender zeroes delivery/source ids (the wave-10 defect fix),
/// and no delivery error reply echoes request ids into its body.
/// Server delivery error shapes are likewise zeroed by
/// construction in their `mk_err_*` helpers.
#[test]
fn lane8_wave10_block_observe_zeroing_pin() {
    let block = source_pins::read_anchor("crates/veridian-vfs-core/src/block_transport.rs");
    let delivery = window(&block, "fn send_offer_handle(", "#[cfg(test)]");
    assert!(
        delivery.contains("delivery_id: 0") && delivery.contains("source_handle: 0"),
        "observe error body must zero delivery/source ids"
    );
    assert!(
        !delivery.contains("delivery_id: req.") && !delivery.contains("source_handle: req."),
        "no block delivery error reply may echo request ids"
    );
    let server = source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");
    let observe_err = window(
        &server,
        "fn mk_err_observe_handle_move(",
        "fn mk_err_acknowledge_handle_move(",
    );
    assert!(
        observe_err.contains("delivery_id: 0") && observe_err.contains("source_handle: 0"),
        "server observe error body must zero delivery/source ids"
    );
    let claim_err = window(
        &server,
        "fn mk_err_claim_handle(",
        "fn mk_err_cancel_handle(",
    );
    assert!(
        claim_err.contains("handle: crate::types::VfsHandle::INVALID")
            && claim_err.contains("reserved: [0; 6]"),
        "server claim error body must be the zeroed INVALID shape"
    );
}

// ---------------------------------------------------------------------
// (4) Two-path codec (Lane 1 shell8)
// ---------------------------------------------------------------------

fn wave10_sample<'a>(path: &'a [u8]) -> WireRequest<'a> {
    WireRequest {
        opcode: VfsOpcode::Open,
        request_id: 0xA0A1_A2A3_A4A5_A6A7,
        pid: ProcessId::new(7),
        handle: VfsHandle::new(0x1122_3344_5566_7788),
        aux0: 99,
        aux1: 7,
        path,
    }
}

/// V1 golden pin, independently hand-built: every field is written
/// from the documented v1 layout with literals (magic value, ABI 1,
/// Open opcode 1), never via the encoder under test. The encoder
/// must reproduce the bytes exactly and the decoder must accept
/// them with `second_path == None`. Magic constants are themselves
/// pinned to their documented ASCII-derived values.
#[test]
fn lane8_wave10_codec_v1_golden_pin() {
    assert_eq!(WIRE_MAGIC, 0x3153_4656, "VFS1 little-endian");
    assert_eq!(WIRE_SECOND_PATH_MAGIC, 0x3553_4656, "VFS5 little-endian");
    assert_eq!(WIRE_MAX_PATH_LEN, 4096);
    let mut golden = vec![0u8; 128];
    golden[0..4].copy_from_slice(&0x3153_4656u32.to_le_bytes());
    golden[4..6].copy_from_slice(&1u16.to_le_bytes()); // ABI version 1
    golden[6..8].copy_from_slice(&1u16.to_le_bytes()); // Open = 1
    golden[16..24].copy_from_slice(&0xA0A1_A2A3_A4A5_A6A7u64.to_le_bytes());
    golden[24..32].copy_from_slice(&7u64.to_le_bytes()); // pid
    golden[32..40].copy_from_slice(&0x1122_3344_5566_7788u64.to_le_bytes());
    golden[40..48].copy_from_slice(&99u64.to_le_bytes()); // aux0
    golden[48..56].copy_from_slice(&7u64.to_le_bytes()); // aux1
    golden[56..60].copy_from_slice(&2u32.to_le_bytes()); // path_len "/g"
    golden[60..64].copy_from_slice(&2u32.to_le_bytes()); // frame_count
    golden[64] = b'/';
    golden[65] = b'g';

    let mut encoded = vec![0xEEu8; 128];
    assert_eq!(encode_request(&mut encoded, &wave10_sample(b"/g")), Ok(128));
    assert_eq!(encoded, golden, "v1 encoder must reproduce golden bytes");
    let dec = decode_request(&golden).expect("golden must decode");
    assert_eq!(dec.opcode, VfsOpcode::Open);
    assert_eq!(dec.request_id, 0xA0A1_A2A3_A4A5_A6A7);
    assert_eq!(dec.pid, ProcessId::new(7));
    assert_eq!(dec.handle, VfsHandle::new(0x1122_3344_5566_7788));
    assert_eq!(dec.aux0, 99);
    assert_eq!(dec.aux1, 7);
    assert_eq!(dec.path, b"/g");
    assert_eq!(dec.second_path, None);
}

/// frame_count discrimination, exercised functionally: the whole-
/// message frame_count either equals the single-path count (v1,
/// `second_path == None`) or exceeds it by exactly one validated
/// second-path section. A lying frame_count, a short count, an
/// over-cap second length, and truncation are all typed refusals.
#[test]
fn lane8_wave10_codec_frame_count_discrimination_pin() {
    assert_eq!(frame_count_for_path_len(4096), Some(65));
    assert_eq!(frame_count_for_two_path(4096, 4096), Some(130));
    assert_eq!(frame_count_for_two_path(2, 2), Some(4));

    // Two-path round trip: frame 0 differs from v1 only in frame_count.
    let mut two = vec![0u8; 256];
    assert_eq!(
        encode_request_two_path(&mut two, &wave10_sample(b"/f"), b"/g"),
        Ok(256)
    );
    let mut one = vec![0u8; 128];
    assert_eq!(encode_request(&mut one, &wave10_sample(b"/f")), Ok(128));
    assert_eq!(&two[..60], &one[..60], "frame 0 prefix identical");
    assert_eq!(&two[60..64], &4u32.to_le_bytes(), "whole-message count");
    let dec = decode_request(&two).expect("two-path must decode");
    assert_eq!(dec.path, b"/f");
    assert_eq!(dec.second_path, Some(&b"/g"[..]));

    // V1 message whose frame_count alone claims a second section.
    let mut lying = one.clone();
    lying[60..64].copy_from_slice(&3u32.to_le_bytes());
    assert_eq!(decode_request(&lying), Err(VfsError::InvalidMessageSize));
    // Frame count below the single-path implication.
    let mut short_count = one.clone();
    short_count[60..64].copy_from_slice(&1u32.to_le_bytes());
    assert_eq!(
        decode_request(&short_count),
        Err(VfsError::InvalidMessageSize)
    );
    // Second-path length past the cap refuses before frame derivation.
    let mut hostile = two.clone();
    hostile[132..136].copy_from_slice(&4097u32.to_le_bytes());
    assert_eq!(decode_request(&hostile), Err(VfsError::PathTooLong));
    // Section frame_count disagreeing with second_path_len.
    let mut hostile = two.clone();
    hostile[136..140].copy_from_slice(&3u32.to_le_bytes());
    assert_eq!(decode_request(&hostile), Err(VfsError::InvalidMessageSize));
    // Every truncation of the two-path message is a typed size error.
    for cut in [0usize, 64, 128, 192, 255] {
        assert_eq!(
            decode_request(&two[..cut]),
            Err(VfsError::InvalidMessageSize),
            "prefix {cut}"
        );
    }
}

/// The transport extension trailer is fully gone: none of its
/// identifiers survive in the codec, the transport, or the crate
/// exports, replaced by the codec-native second-path frame kind.
#[test]
fn lane8_wave10_ext_trailer_gone_pin() {
    for rel in [
        "crates/veridian-vfs-core/src/wire_codec.rs",
        "crates/veridian-vfs-core/src/wire_transport.rs",
        "crates/veridian-vfs-core/src/lib.rs",
    ] {
        let src = source_pins::read_anchor(rel);
        for banned in [
            "WIRE_RENAME_EXT_MAGIC",
            "rename_ext_encoded_len",
            "decode_rename_ext",
            "ext_new_path",
        ] {
            assert!(!src.contains(banned), "{rel} must not contain {banned}");
        }
    }
    let lib = source_pins::read_anchor("crates/veridian-vfs-core/src/lib.rs");
    assert!(
        lib.contains("WIRE_SECOND_PATH_MAGIC") && lib.contains("encode_request_two_path"),
        "crate must export the codec-native second-path kind"
    );
    let transport = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    assert!(
        transport.contains("encode_request_two_path(&mut self.req_buf, wire, second)"),
        "transport Rename path must ride the codec second path"
    );
}
