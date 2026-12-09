//! Lane 8 Wave-7 (fresh verification of integrated tip `560f9bec9`,
//! wave range `7635120f6..560f9bec9`): independent pins for the four
//! Wave-7 production changes in scope. Test-only: these pins observe
//! production sources and exercise the pure helpers the production
//! doors call; they change no Lane 1/3/4/7 production code.
//!
//! (1) CONFIGURE pre-commit re-walk (Lane 3 proc6, merge `c571ed2c6`):
//! pair-2 `vspace_thread_admission` guard balance (no leaked count on
//! divergence/refusal exits, incl. provisioned-stack release),
//! masked-levels equality cannot admit supervisor/NX/remap, and a
//! re-walk refusal returns before the identity commit (identity
//! untouched).
//!
//! (2) `wire_codec` hostile decode (Lane 1 shell5, merge
//! `f6776ebd7`): hostile `path_len`/`frame_count`, truncation at
//! every prefix of a maximal message, trailing garbage, and nonzero
//! padding are rejected through the public API; structurally, the
//! cap check and checked length derivation precede every slice.
//! Gap tests added in the crate (`wire_codec.rs` tests module):
//! consistent hostile length pair on a short buffer, final padding
//! byte, helper ceiling boundaries, empty/oversize word frames.
//!
//! (3) `UserCopyError::PlanOverflow` (Lane 7 sec5, merge
//! `fe139222a`): positional faults unchanged (`Unmapped` first chunk,
//! `BufferOverrun` later chunks), capacity is the distinct variant,
//! every production match arm present (Display, `helpers.rs`), and
//! the doc states the exact THREADS-lock guarantee.
//!
//! (4) `build.rs` header parity (Lane 4 linuxboot6, merge
//! `fae06e5a6`): the duplicated subset checks are gone from
//! `kernel/build.rs`, validation delegates to the shared
//! `BzImageHeader::parse`, and that parse refuses every fault the
//! old subset refused (plus protocol/`code32_start`/`kernel_alignment`).

use crate::linux_boot::{
    BZ_BOOT_FLAG_OFF, BZ_HEADER_MAGIC_OFF, BZ_SETUP_SECTS_OFF, BzImageHeader, LinuxBootError,
    MOCK_BZIMAGE,
};
use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE};
use crate::mm::usercopy::{
    MAX_VSPACE_PLAN_CHUNKS, UserCopyError, build_vspace_plan, validate_vspace_plan,
};
use crate::source_pins;
use crate::spawn::{
    PTE_NO_EXECUTE, PTE_PRESENT, PTE_USER, exec_window_for_pte_walk, validate_entry_mapped,
};
use veridian_vfs_proto::ipc::VfsOpcode;
use veridian_vfs_proto::wire_codec::{
    WIRE_FRAME_BYTES, WIRE_MAX_PATH_LEN, WireRequest, decode_request, encode_request, encoded_len,
    frame_count_for_path_len,
};
use veridian_vfs_proto::{ProcessId, VfsError, VfsHandle};

/// Byte window of `src` starting at `needle`, for order pins.
fn arm_window<'a>(src: &'a str, needle: &str, end_needle: &str) -> &'a str {
    let start = src.find(needle).expect("arm anchor must exist");
    let rest = &src[start..];
    let end = rest
        .find(end_needle)
        .expect("arm end anchor must exist after arm start");
    &rest[..end]
}

/// Byte offset of the `n`-th (1-based) occurrence of `needle`.
fn nth(haystack: &str, needle: &str, n: usize) -> usize {
    haystack
        .match_indices(needle)
        .nth(n - 1)
        .unwrap_or_else(|| panic!("occurrence {n} of {needle:?} must exist"))
        .0
}

// ---------------------------------------------------------------------
// (1) CONFIGURE re-walk: pair-2 balance, masked equality, identity
// ---------------------------------------------------------------------

/// Pair-2 guard balance: exactly two begin/end pairs in the arm; the
/// segment between the second begin and the second end contains the
/// re-walk `inspect_page` and no `return`, so no exit inside the
/// guarded segment can leak a `thread_admissions` count (the
/// destroying-VSpace path takes no count — `begin` increments only on
/// the registered non-destroying arm, pinned in `vmm.rs` below). The
/// refusal that follows releases any provisioned stack and returns
/// `u64::MAX` before the identity commit, whose stored-stack write
/// sits after the commit call (identity untouched on refusal).
#[test]
fn wave7_configure_pair2_guard_balanced_no_leak_pin() {
    let src = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm = arm_window(&src, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
    let begin = "vspace_thread_admission_begin(vspace_root)";
    let end = "vspace_thread_admission_end(vspace_root)";
    assert_eq!(arm.matches(begin).count(), 2, "one begin per walk");
    assert_eq!(arm.matches(end).count(), 2, "one end per walk");
    let b2 = nth(arm, begin, 2);
    let e2 = nth(arm, end, 2);
    assert!(b2 < e2, "pair-2 end must follow pair-2 begin");
    let seg = &arm[b2..e2];
    assert!(
        seg.contains("let walked = PageTableManager::new_for_process(vspace_root)"),
        "re-walk must sit inside the pair-2 guard"
    );
    assert!(
        !seg.contains("return"),
        "no return between re-walk begin and end (no leaked count)"
    );
    // The guarded segment ends with the unconditional end on the same
    // branch that produced `Some(walked)` (destroying path is the
    // `else { None }` arm, which never held a count).
    let after_end = &arm[e2..];
    assert!(
        after_end[..160].contains("Some(walked)"),
        "pair-2 end must run before Some(walked) on the begin-success branch"
    );
    // Refusal releases the provisioned stack and returns before commit.
    let refusal_at = arm
        .find("if !walk_unchanged || revalidation.is_err()")
        .expect("re-walk refusal must gate on divergence/revalidation");
    let commit_at = arm
        .find("configure_user_thread_identity_checked(")
        .expect("identity commit must follow the re-walk refusal");
    let refusal_seg = &arm[refusal_at..commit_at];
    let rel_at = refusal_seg
        .find("release_provisioned_user_stack(vspace_root, phys, va)")
        .expect("re-walk refusal must release any provisioned stack");
    let ret_at = refusal_seg
        .find("return u64::MAX")
        .expect("re-walk refusal must fail closed");
    assert!(
        rel_at < ret_at,
        "provisioned stack must be released before the refusal returns"
    );
    let write_at = arm
        .find("tcb.provisioned_user_stack = Some(phys)")
        .expect("stored provisioned-stack write must exist in the Ok arm");
    assert!(
        commit_at < write_at,
        "identity/stack fields are written only after a successful commit"
    );
    // Guard semantics in vmm.rs: count taken exactly once, only when
    // registered and not destroying; released exactly once.
    let vmm = source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let begin_fn = arm_window(
        &vmm,
        "pub fn vspace_thread_admission_begin(root: PhysAddr) -> bool {",
        "pub fn vspace_thread_admission_end(root: PhysAddr) {",
    );
    assert!(
        begin_fn.contains("Some(entry) if !entry.destroying"),
        "begin must refuse (without counting) a destroying VSpace"
    );
    assert_eq!(
        begin_fn.matches("saturating_add(1)").count(),
        1,
        "begin must count in exactly one arm"
    );
    let end_fn = arm_window(
        &vmm,
        "pub fn vspace_thread_admission_end(root: PhysAddr) {",
        "pub fn update_vspace_affinity(",
    );
    assert_eq!(
        end_fn.matches("saturating_sub(1)").count(),
        1,
        "end must release in exactly one place"
    );
}

/// Masked-levels equality cannot admit a supervisor/NX/remap edit:
/// the production mask is accessed/dirty only (bits 5/6, disjoint
/// from present/user/NX), so clearing USER or setting NX diverges
/// (and the fresh window derivation refuses outright), while a
/// same-flags remap passes re-validation alone (the premise) and is
/// refused by the divergence check. Accessed/dirty-only drift admits.
#[test]
fn wave7_configure_masked_equality_cannot_admit_supervisor_nx_pin() {
    // Wave-8 Lane 3 moved the mask to the shared spawn::WALK_AD_MASK
    // (single divergence definition for arm + funnel re-walks).
    let src = source_pins::read_anchor("kernel/src/sched/spawn.rs");
    assert!(
        src.contains("pub const WALK_AD_MASK: u64 = (1 << 5) | (1 << 6);"),
        "shared walk mask must stay accessed/dirty only"
    );
    const AD_MASK: u64 = (1 << 5) | (1 << 6);
    assert_eq!(
        AD_MASK & (PTE_PRESENT | PTE_USER | PTE_NO_EXECUTE),
        0,
        "mask must not cover present/user/NX identity bits"
    );
    let masked_eq = |a: &[u64], b: &[u64]| {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x & !AD_MASK == y & !AD_MASK)
    };
    let entry = 0x40_1234u64;
    let first = [
        0x1000 | PTE_PRESENT | PTE_USER,
        0x2000 | PTE_PRESENT | PTE_USER,
        0x3000 | PTE_PRESENT | PTE_USER,
        0x4000 | PTE_PRESENT | PTE_USER,
    ];
    let first_window = exec_window_for_pte_walk(entry, &first).expect("first walk must admit");
    // Supervisor leaf (USER cleared): window derivation refuses and
    // the masked words diverge.
    let supervisor = [first[0], first[1], first[2], first[3] & !PTE_USER];
    assert_eq!(exec_window_for_pte_walk(entry, &supervisor), None);
    assert!(
        !masked_eq(&first, &supervisor),
        "supervisor edit must diverge"
    );
    // NX intermediate level: same double refusal.
    let nx_mid = [first[0], first[1] | PTE_NO_EXECUTE, first[2], first[3]];
    assert_eq!(exec_window_for_pte_walk(entry, &nx_mid), None);
    assert!(!masked_eq(&first, &nx_mid), "NX edit must diverge");
    // Same-flags remap to a different frame: premise — the fresh
    // window is identical and re-validation passes on its own, so
    // only the masked divergence check refuses (production).
    let remap = [first[0], first[1], first[2], first[3] | 0x20_0000];
    assert_eq!(exec_window_for_pte_walk(entry, &remap), Some(first_window));
    assert_eq!(
        validate_entry_mapped(entry, &[first_window]),
        Ok(()),
        "premise: remapped walk re-validates cleanly alone"
    );
    assert!(!masked_eq(&first, &remap), "frame remap must diverge");
    // Accessed/dirty drift only (CPU-set, no owner edit): windows
    // equal and masked words equal — admitted, as production admits.
    let ad_only = [
        first[0] | AD_MASK,
        first[1] | AD_MASK,
        first[2] | AD_MASK,
        first[3] | AD_MASK,
    ];
    assert_eq!(
        exec_window_for_pte_walk(entry, &ad_only),
        Some(first_window)
    );
    assert!(
        masked_eq(&first, &ad_only),
        "AD-only drift must not diverge"
    );
    // The divergence expression itself must gate the commit together
    // with re-validation (production shape, pinned at source). Wave-8
    // Lane 3 shared the definition: the arm delegates to
    // spawn::walk_levels_unchanged (masked compare inside spawn.rs).
    let syscall_src = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm = arm_window(&syscall_src, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
    assert!(
        arm.contains("let walk_unchanged = reinspection.is_some()"),
        "destroying re-walk (None) must count as divergence"
    );
    assert!(
        arm.contains("crate::sched::spawn::walk_levels_unchanged("),
        "arm re-walk must use the shared masked-equality definition"
    );
    assert!(
        src.contains("baseline[seen] & !WALK_AD_MASK != fresh[seen] & !WALK_AD_MASK"),
        "shared definition must compare every walked level masked"
    );
}

// ---------------------------------------------------------------------
// (2) wire_codec hostile decode
// ---------------------------------------------------------------------

fn wire_sample(path: &[u8]) -> WireRequest<'_> {
    WireRequest {
        opcode: VfsOpcode::Open,
        request_id: 7,
        pid: ProcessId::new(1),
        handle: VfsHandle::new(9),
        aux0: 0,
        aux1: 0,
        path,
    }
}

fn wire_encode_ok(req: &WireRequest<'_>) -> Vec<u8> {
    let mut buf = vec![0xEEu8; encoded_len(req.path.len()).unwrap()];
    let n = encode_request(&mut buf, req).unwrap();
    assert_eq!(n, buf.len());
    buf
}

/// Hostile decode through the public API: every truncation of a
/// maximal (4160-byte) message and every trailing-garbage shape is
/// `InvalidMessageSize`; a mutually consistent hostile length pair
/// on a short buffer is caught by the exact-length check; cap+1 is
/// `PathTooLong`; length helpers overflow to `None`, never wrap.
#[test]
fn wave7_wire_codec_hostile_lengths_exact_length_pin() {
    let max_path = vec![b'x'; WIRE_MAX_PATH_LEN];
    let buf = wire_encode_ok(&wire_sample(&max_path));
    assert_eq!(buf.len(), 4160, "maximal message is header + 64 frames");
    for cut in 0..buf.len() {
        assert_eq!(
            decode_request(&buf[..cut]),
            Err(VfsError::InvalidMessageSize),
            "prefix of {cut} bytes must be rejected"
        );
    }
    let mut extra = buf.clone();
    extra.extend_from_slice(&[0u8; WIRE_FRAME_BYTES]);
    assert_eq!(decode_request(&extra), Err(VfsError::InvalidMessageSize));
    let mut partial = buf.clone();
    partial.push(0);
    assert_eq!(decode_request(&partial), Err(VfsError::InvalidMessageSize));
    // Consistent hostile pair (path_len 4096 / frame_count 65) on a
    // 128-byte buffer: cap passes, exact-length refuses.
    let mut short = wire_encode_ok(&wire_sample(b"/f"));
    short[56..60].copy_from_slice(&(WIRE_MAX_PATH_LEN as u32).to_le_bytes());
    short[60..64].copy_from_slice(&65u32.to_le_bytes());
    assert_eq!(decode_request(&short), Err(VfsError::InvalidMessageSize));
    // One frame short of maximal, lengths consistent: still refused.
    assert_eq!(
        decode_request(&buf[..buf.len() - WIRE_FRAME_BYTES]),
        Err(VfsError::InvalidMessageSize)
    );
    // Cap+1 (4097) with consistent frame_count: PathTooLong.
    let mut over = short.clone();
    over[56..60].copy_from_slice(&((WIRE_MAX_PATH_LEN as u32) + 1).to_le_bytes());
    over[60..64].copy_from_slice(&66u32.to_le_bytes());
    assert_eq!(decode_request(&over), Err(VfsError::PathTooLong));
    // Wire extremes and helper ceilings.
    let mut extreme = wire_encode_ok(&wire_sample(b"/f"));
    extreme[56..60].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(decode_request(&extreme), Err(VfsError::PathTooLong));
    assert_eq!(encoded_len(usize::MAX), None);
    assert_eq!(encoded_len(usize::MAX - 63), None);
    assert_eq!(frame_count_for_path_len(usize::MAX), None);
    assert_eq!(frame_count_for_path_len(usize::MAX - 64), None);
}

/// Structural pin: inside `decode_request` the path-length cap and
/// the checked frame derivation precede the exact-length check,
/// which precedes every slice of the input; `encoded_len` uses
/// checked arithmetic for both the padding and header additions.
#[test]
fn wave7_wire_codec_checked_arithmetic_before_slicing_pin() {
    let src = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_codec.rs");
    let dec = arm_window(
        &src,
        "pub fn decode_request(input: &[u8])",
        "pub fn frame_to_words(frame: &[u8])",
    );
    let cap_at = dec
        .find("if path_len > WIRE_MAX_PATH_LEN")
        .expect("decode must cap path_len from the wire");
    let frames_at = dec
        .find("frame_count_for_path_len(path_len).ok_or")
        .expect("decode must derive frames with checked arithmetic");
    let exact_at = dec
        .find("if input.len() != expected_bytes")
        .expect("decode must require the exact encoded length");
    let pad_at = dec
        .find("input[path_end..expected_bytes]")
        .expect("padding scan must slice only after exact-length");
    let path_at = dec
        .find("&input[WIRE_FRAME_BYTES..path_end]")
        .expect("path slice must follow the exact-length check");
    assert!(
        cap_at < frames_at && frames_at < exact_at && exact_at < pad_at && pad_at < path_at,
        "cap -> checked frames -> exact length -> slicing order must hold"
    );
    let enc = arm_window(
        &src,
        "pub const fn encoded_len(path_len: usize)",
        "pub const fn frame_count_for_path_len(path_len: usize)",
    );
    assert_eq!(
        enc.matches("checked_add").count(),
        2,
        "encoded_len must check both additions (padding, header)"
    );
}

// ---------------------------------------------------------------------
// (3) PlanOverflow exhaustiveness + positional faults
// ---------------------------------------------------------------------

/// Positional faults are unchanged by the variant split: first-chunk
/// faults are `Unmapped`, later-chunk faults (incl. remaps found at
/// re-validation) are `BufferOverrun`, an exactly-8-chunk plan fits,
/// and 9 chunks with every page mapped is the distinct
/// `PlanOverflow` with its own Display text.
#[test]
fn wave7_plan_overflow_positional_faults_unchanged_pin() {
    let none_first = |_: u64| None;
    assert_eq!(
        build_vspace_plan(0x1000, 128, PAGE_SIZE, DIRECT_MAP_OFFSET, &none_first).unwrap_err(),
        UserCopyError::Unmapped,
        "first-chunk fault must stay Unmapped"
    );
    let first_page_only = |a: u64| if a < 0x2000 { Some(a) } else { None };
    assert_eq!(
        build_vspace_plan(0x1fff, 2, PAGE_SIZE, DIRECT_MAP_OFFSET, &first_page_only).unwrap_err(),
        UserCopyError::BufferOverrun,
        "later-chunk fault must stay BufferOverrun"
    );
    let identity = |a: u64| Some(a);
    let plan = build_vspace_plan(0x1000, 5000, PAGE_SIZE, DIRECT_MAP_OFFSET, &identity)
        .expect("two mapped chunks must build");
    assert_eq!(plan.chunks().len(), 2);
    let remap_second = |a: u64| Some(if a >= 0x2000 { a + 0x1_0000 } else { a });
    assert_eq!(
        validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, &remap_second).unwrap_err(),
        UserCopyError::BufferOverrun,
        "second-chunk remap at re-validation must stay BufferOverrun"
    );
    let remap_first = |a: u64| Some(a + 0x1_0000);
    assert_eq!(
        validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, &remap_first).unwrap_err(),
        UserCopyError::Unmapped,
        "first-chunk remap at re-validation must stay Unmapped"
    );
    let exact_len = MAX_VSPACE_PLAN_CHUNKS * PAGE_SIZE as usize;
    assert!(
        build_vspace_plan(0x1000, exact_len, PAGE_SIZE, DIRECT_MAP_OFFSET, &identity).is_ok(),
        "exactly-capacity plan must fit"
    );
    let over = build_vspace_plan(
        0x1000,
        exact_len + PAGE_SIZE as usize,
        PAGE_SIZE,
        DIRECT_MAP_OFFSET,
        &identity,
    )
    .unwrap_err();
    assert_eq!(over, UserCopyError::PlanOverflow);
    assert_ne!(over, UserCopyError::BufferOverrun);
    assert_ne!(over, UserCopyError::Unmapped);
    assert_ne!(
        UserCopyError::PlanOverflow.to_string(),
        UserCopyError::BufferOverrun.to_string(),
        "PlanOverflow must keep its own Display text"
    );
    assert!(
        UserCopyError::PlanOverflow
            .to_string()
            .contains("too many pages"),
        "PlanOverflow Display must name the plan bound"
    );
}

/// Exhaustiveness at source (helpers.rs is not host-mounted): the
/// `resolve_send_caps` mapping and the `Display` impl each carry all
/// six variants with no wildcard; `PlanOverflow` is constructed at
/// exactly one site, before the over-capacity chunk is translated.
/// The `copy_to_user_in_vspace` doc states the exact lock guarantee.
#[test]
fn wave7_plan_overflow_exhaustive_arms_and_exact_lock_doc_pin() {
    let helpers = source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    let resolve = arm_window(
        &helpers,
        "pub(super) fn resolve_send_caps(",
        "pub(super) fn try_deposit_received_caps(",
    );
    for needle in [
        "CopyError::RangeOverflow =>",
        "CopyError::NotUserRange =>",
        "CopyError::Unmapped =>",
        "CopyError::BufferOverrun => \"cap CPtrs extend past the mapped window\"",
        "CopyError::PlanOverflow => \"cap CPtrs span too many pages for the copy plan\"",
        "CopyError::DirectMapOverflow =>",
    ] {
        assert!(
            resolve.contains(needle),
            "resolve_send_caps arm missing: {needle}"
        );
    }
    assert!(
        !resolve.contains("_ =>"),
        "resolve_send_caps mapping must stay exhaustive without a wildcard"
    );
    let uc = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    let display = arm_window(
        &uc,
        "impl core::fmt::Display for UserCopyError {",
        "impl From<UserRangeError> for UserCopyError {",
    );
    assert!(
        display.contains("Self::PlanOverflow =>"),
        "Display must carry its own PlanOverflow arm"
    );
    assert!(
        !display.contains("_ =>"),
        "Display must stay exhaustive without a wildcard"
    );
    let build = arm_window(
        &uc,
        "pub fn build_vspace_plan<F>(",
        "pub fn validate_vspace_plan<F>(",
    );
    assert_eq!(
        build.matches("Err(UserCopyError::PlanOverflow)").count(),
        1,
        "PlanOverflow must be constructed at exactly one site"
    );
    let cap_at = build
        .find("plan.chunk_count >= MAX_VSPACE_PLAN_CHUNKS")
        .expect("capacity check must exist at the loop head");
    let chunk_at = build
        .find("next_vspace_chunk(")
        .expect("chunk translation must follow the capacity check");
    assert!(
        cap_at < chunk_at,
        "capacity must be checked before translating the over-capacity chunk"
    );
    // Exact lock guarantee, scoped to the copy_to_user_in_vspace doc.
    let doc_start = uc
        .find("/// Copy bytes from a kernel buffer into a user pointer in an explicit VSpace.")
        .expect("copy_to_user_in_vspace doc must exist");
    let doc_rest = &uc[doc_start..];
    let doc_end = doc_rest
        .find("pub fn copy_to_user_in_vspace(")
        .expect("doc must precede the function");
    let doc: String = doc_rest[..doc_end]
        .split_whitespace()
        .filter(|tok| *tok != "///")
        .collect::<Vec<_>>()
        .join(" ");
    for needle in [
        "peer mutation, destruction, and reuse",
        "independent unmap of the peer frame by a capability holder",
        "SYS_FRAME_UNMAP",
        "same class as the active-space `copy_to_user`",
    ] {
        assert!(
            doc.contains(needle),
            "lock-guarantee doc must state: {needle}"
        );
    }
    assert!(
        !doc.contains("which production excludes"),
        "the overstated exclusion sentence must not return"
    );
}

// ---------------------------------------------------------------------
// (4) build.rs parity via shared BzImageHeader::parse
// ---------------------------------------------------------------------

/// `kernel/build.rs` delegates: none of the old subset literals or
/// offset constants remain, `validate_bzimage` makes exactly one
/// shared-parse call forwarding both typed error variants, and the
/// `fail` path still reports via `cargo:error` + panic (the build
/// failure exit the negative gates rely on).
#[test]
fn wave7_build_rs_delegates_header_validation_to_shared_parse_pin() {
    let build = source_pins::read_anchor("kernel/build.rs");
    for needle in [
        "0xaa55",
        "HdrS",
        "is_power_of_two",
        "BZ_BOOT_FLAG_OFF",
        "BZ_HEADER_MAGIC_OFF",
        "BZ_SETUP_SECTS_OFF",
    ] {
        assert!(
            !build.contains(needle),
            "build.rs must not re-implement header checks ({needle})"
        );
    }
    let validate = arm_window(
        &build,
        "fn validate_bzimage(path: &Path) -> (u64, BzImageHeader) {",
        "fn rust_string_path(path: &Path) -> String {",
    );
    assert_eq!(
        validate.matches("BzImageHeader::parse(&bytes)").count(),
        1,
        "validate_bzimage must make exactly one shared-parse call"
    );
    assert!(
        validate.contains("LinuxBootError::InvalidBzImage(reason)"),
        "build failure must forward the InvalidBzImage reason unchanged"
    );
    assert!(
        validate.contains("LinuxBootError::InvalidLinuxPayload(reason)"),
        "build failure must forward the InvalidLinuxPayload reason unchanged"
    );
    let fail_at = build
        .find("fn fail(message: &str) -> !")
        .expect("fail must exist");
    let fail_tail = &build[fail_at..];
    assert!(
        fail_tail.contains("cargo:error="),
        "fail must emit the cargo build error"
    );
    assert!(
        fail_tail.contains("panic!"),
        "fail must panic so cargo exits nonzero on a bad payload"
    );
}

/// Parity superset, behaviorally: the shared parse accepts the mock
/// image (with the protected-mode offset strictly inside it, so the
/// build.rs size subtraction cannot underflow) and refuses every
/// fault the deleted build.rs subset refused, with the typed
/// reasons build.rs forwards.
#[test]
fn wave7_shared_parse_covers_every_old_build_rs_subset_check_pin() {
    let ok = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    assert!(
        ok.protected_mode_offset < MOCK_BZIMAGE.len(),
        "protected-mode offset must lie inside the image"
    );
    assert_eq!(
        ok.protected_mode_size,
        MOCK_BZIMAGE.len() - ok.protected_mode_offset
    );
    // Old subset check 1: minimum header size.
    assert_eq!(
        BzImageHeader::parse(&MOCK_BZIMAGE[..0x100]),
        Err(LinuxBootError::InvalidBzImage("header too small"))
    );
    // Old subset check 2: boot flag 0xaa55.
    let mut img = MOCK_BZIMAGE.to_vec();
    img[BZ_BOOT_FLAG_OFF] = 0x00;
    img[BZ_BOOT_FLAG_OFF + 1] = 0x00;
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage("missing boot flag"))
    );
    // Old subset check 3: HdrS magic.
    let mut img = MOCK_BZIMAGE.to_vec();
    img[BZ_HEADER_MAGIC_OFF] = b'X';
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage("missing setup header magic"))
    );
    // Old subset check 4: protected-mode payload present.
    let mut img = MOCK_BZIMAGE.to_vec();
    img[BZ_SETUP_SECTS_OFF] = 0xff;
    assert_eq!(
        BzImageHeader::parse(&img),
        Err(LinuxBootError::InvalidBzImage(
            "missing protected-mode payload"
        ))
    );
}
