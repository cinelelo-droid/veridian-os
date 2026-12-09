//! Lane 8 Wave-8 (fresh verification of integrated tip `d605ef963`,
//! wave range `560f9bec9..d605ef963` minus dashboard/pin-fix commits):
//! independent pins for the four Wave-8 production changes in scope.
//! Test-only: these pins observe production sources and exercise the
//! pure helpers the production doors call; they change no Lane 1/3/4/5
//! production code. QEMU is absent: nothing here claims a boot.

use crate::linux_boot::{
    BZ_INIT_SIZE_OFF, BZ_KERNEL_ALIGNMENT_OFF, BZ_MIN_PROTOCOL_WITH_KERNEL_ALIGNMENT,
    BZ_MIN_PROTOCOL_WITH_PAYLOAD, BZ_MIN_PROTOCOL_WITH_PREF_INIT, BZ_PAYLOAD_LENGTH_OFF,
    BZ_PAYLOAD_OFFSET_OFF, BZ_PREF_ADDRESS_OFF, BZ_VERSION_OFF, BzImageHeader, LinuxBootError,
    LinuxPayload, MOCK_BZIMAGE, validate_linux_guest_entry_alignment, validate_linux_payload,
};
use crate::source_pins;
use crate::spawn::{
    PTE_NO_EXECUTE, PTE_PRESENT, PTE_USER, SpawnError, exec_window_for_pte_walk,
    validate_entry_mapped, walk_levels_unchanged,
};
use crate::vb_decide::{
    VbHello, VbHelloNegotiated, VbSession, VbSessionEvent, VbSessionState, VbVersionError,
    negotiate_hello,
};
use crate::vbridge_contract::{VB_ERR_BAD_STATE, VB_ERR_UNSUPPORTED_VERSION};
use veridian_vfs_proto::OpenFlags;
use veridian_vfs_proto::ProcessId;
use veridian_vfs_proto::VfsError;
use veridian_vfs_proto::error::VfsResultCode;
use veridian_vfs_proto::ipc::VfsOpcode;
use veridian_vfs_proto::wire_transport::{
    WIRE_REPLY_MAX_PAYLOAD, decode_reply, encode_reply,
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

fn set_u16(img: &mut [u8], off: usize, v: u16) {
    img[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

fn set_u32(img: &mut [u8], off: usize, v: u32) {
    img[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn set_u64(img: &mut [u8], off: usize, v: u64) {
    img[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

fn leak(img: [u8; 4096]) -> &'static [u8] {
    Box::leak(Box::new(img))
}

// ---------------------------------------------------------------------
// (1) CONFIGURE funnel re-walk (Lane 3 proc7)
// ---------------------------------------------------------------------

/// Guard balance inside `configure_user_thread_identity_inner`: one
/// admission begin and one admission end (wave-10 proc9 hoisted the
/// end after the edit-lock closure, so every exit balances through
/// it); none on the begin-failure exit before the closure. The
/// re-walk sits under that guard and the THREAD lock, after the
/// EDIT acquisition (B1 fix (a) order), before the first identity
/// assignment; the refusal segment touches no identity field.
#[test]
fn wave8_funnel_inner_guard_balanced_commit_after_rewalk_pin() {
    let src = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let inner = window(
        &src,
        "fn configure_user_thread_identity_inner(",
        "/// Start thread execution.",
    );
    let begin = "vspace_thread_admission_begin(vspace)";
    let end = "vspace_thread_admission_end(vspace);";
    assert_eq!(inner.matches(begin).count(), 1, "one funnel admission begin");
    assert_eq!(
        inner.matches(end).count(),
        1,
        "single hoisted end after the edit-lock closure balances every exit"
    );
    let edit_at = inner
        .find("with_page_table_edit_locked")
        .expect("wave-10 EDIT acquisition anchor");
    assert_eq!(
        inner.matches("return Err").count(),
        5,
        "begin-failure + four guarded refusals; success returns Ok"
    );
    let begin_at = inner.find(begin).expect("begin anchor");
    let lock_at = inner
        .find("THREADS[thread_idx].lock()")
        .expect("THREAD lock anchor");
    assert!(begin_at < lock_at, "admission begin precedes the THREAD lock");
    assert!(
        edit_at < lock_at,
        "EDIT is acquired before the THREAD lock (B1 fix (a) order)"
    );
    let begin_fail_seg = &inner[begin_at..lock_at];
    assert!(
        !begin_fail_seg.contains("vspace_thread_admission_end"),
        "begin-failure exit holds no count and must not end the guard"
    );
    let inspect_at = inner
        .find("inspect_page(VirtAddr::new(entry))")
        .expect("funnel re-walk anchor");
    assert!(begin_at < inspect_at, "re-walk sits under the funnel guard");
    let first_mutation = inner
        .find("entry_slot.switch_ctx =")
        .expect("first commit assignment anchor");
    assert!(
        inspect_at < first_mutation,
        "re-walk precedes the first identity commit assignment"
    );
    let validate_at = inner
        .find("crate::sched::spawn::validate_entry_mapped(")
        .expect("fresh-walk validation anchor");
    let unchanged_at = inner
        .find("match expected_levels")
        .expect("baseline match anchor");
    assert!(
        validate_at < unchanged_at && unchanged_at < first_mutation,
        "validation is computed unconditionally before the baseline check"
    );
    let refusal = &inner[inspect_at..first_mutation];
    assert!(
        refusal.contains("walk_levels_unchanged"),
        "checked divergence must compare fresh levels to the baseline"
    );
    assert!(
        refusal.contains("if validation.is_err() || !unchanged"),
        "refusal gates on validation failure OR divergence"
    );
    assert!(
        refusal.contains("SpawnError::EntryPointUnmapped.reason()"),
        "divergence refuses EntryPointUnmapped-class"
    );
    assert!(refusal.contains("err.reason()"), "validation refusal reports its reason");
    assert!(
        refusal.contains("return Err(reason);") && !refusal.contains("drop(thread);"),
        "refusal returns from the closure (THREAD guard drops at closure \
         exit); the single post-closure admission end balances the guard \
         on every exit"
    );
    for field in [
        "entry_slot.switch_ctx =",
        "entry_slot.tcb.context =",
        "entry_slot.tcb.vspace_root =",
        "entry_slot.tcb.state =",
        "entry_slot.tcb.set_cspace",
    ] {
        assert!(
            !refusal.contains(field),
            "refusal segment must touch no identity field: {field}"
        );
    }
    // Plain entry threads None; checked entry threads Some(baseline).
    let plain = window(
        &src,
        "pub fn configure_user_thread_identity(",
        "pub fn configure_user_thread_identity_checked(",
    );
    assert!(plain.contains("None,"), "plain entry passes no baseline");
    assert!(!plain.contains("Some("), "plain entry must not invent a baseline");
    let checked = window(
        &src,
        "pub fn configure_user_thread_identity_checked(",
        "fn configure_user_thread_identity_inner(",
    );
    assert!(
        checked.contains("Some(expected_levels)"),
        "checked entry threads the door baseline"
    );
}

/// Checked-entry baseline threading from the CONFIGURE arm: the arm
/// calls only the checked funnel entry, with its first walk's levels
/// as the baseline; the plain entry is not called from the arm.
#[test]
fn wave8_funnel_checked_entry_threaded_from_arm_pin() {
    let src = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm = window(&src, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
    let call_at = arm
        .find("scheduler::configure_user_thread_identity_checked(")
        .expect("CONFIGURE arm must call the checked funnel entry");
    let call_window = &arm[call_at..(call_at + 400).min(arm.len())];
    assert!(
        call_window.contains("&walk_levels[..walk_level_count]"),
        "arm must pass the first walk's levels as the funnel baseline"
    );
    assert!(
        !arm.contains("scheduler::configure_user_thread_identity("),
        "arm must not call the plain (baseline-less) funnel entry"
    );
}

/// Behavioral funnel decision with the real spawn helpers: a checked
/// remap (fresh walk still user+exec, different frame) re-validates
/// but diverges from the baseline and refuses; accessed/dirty-only
/// drift admits; and the plain entry (no baseline) still refuses an
/// NX/absent fresh walk on validation alone — it cannot skip the
/// window re-validation.
#[test]
fn wave8_funnel_divergence_and_plain_standalone_validation_pin() {
    let entry = 0x4000_0010u64;
    let good_level = PTE_PRESENT | PTE_USER;
    let baseline = [good_level; 4];
    let remapped = [
        good_level,
        good_level,
        good_level,
        good_level | 0x0020_0000,
    ];
    // Premise: the remapped walk validates standalone, so only the
    // baseline comparison refuses it.
    let remap_windows: Vec<crate::spawn::ExecWindow> =
        exec_window_for_pte_walk(entry, &remapped).into_iter().collect();
    assert_eq!(remap_windows.len(), 1, "premise: remapped walk is user+exec");
    assert_eq!(validate_entry_mapped(entry, &remap_windows), Ok(()));
    assert!(
        !walk_levels_unchanged(&baseline, &remapped),
        "checked funnel must refuse a remapped entry page"
    );
    // Accessed/dirty drift only: masked equality admits.
    let ad_drift = [good_level | (1 << 5) | (1 << 6); 4];
    assert!(
        walk_levels_unchanged(&baseline, &ad_drift),
        "AD-bit drift is not an owner edit and must admit"
    );
    assert_eq!(
        validate_entry_mapped(
            entry,
            &exec_window_for_pte_walk(entry, &ad_drift).into_iter().collect::<Vec<_>>()
        ),
        Ok(())
    );
    // Plain entry (None baseline): unchanged is vacuously true in the
    // funnel, so refusal must come from validation — NX and absent
    // fresh walks fail validation with zero windows admitted.
    for fresh in [
        [good_level, good_level, good_level, good_level | PTE_NO_EXECUTE],
        [good_level, good_level, good_level, 0],
    ] {
        let fresh_window = exec_window_for_pte_walk(entry, &fresh);
        let windows: Vec<crate::spawn::ExecWindow> = fresh_window.into_iter().collect();
        assert_eq!(
            validate_entry_mapped(entry, &windows),
            Err(SpawnError::EntryPointUnmapped),
            "plain funnel entry must refuse a non-executable fresh walk"
        );
    }
    // Malformed entry keeps its distinct class.
    let good_windows: Vec<crate::spawn::ExecWindow> =
        exec_window_for_pte_walk(entry, &baseline).into_iter().collect();
    assert_eq!(
        validate_entry_mapped(0, &good_windows),
        Err(SpawnError::InvalidEntryPoint)
    );
}

// ---------------------------------------------------------------------
// (2) WireLoopbackTransport (Lane 1 shell6)
// ---------------------------------------------------------------------

/// Encode-failure writes nothing: an oversize payload and a too-small
/// output buffer both refuse `InvalidMessageSize` with the sentinel
/// buffer byte-for-byte intact; a well-formed call round-trips.
#[test]
fn wave8_wire_encode_reply_failure_writes_nothing_pin() {
    let pid = ProcessId::new(1);
    let mut small = [0xEEu8; 64];
    assert_eq!(
        encode_reply(
            &mut small,
            VfsOpcode::Stat,
            1,
            pid,
            VfsResultCode::SUCCESS,
            32,
            &[0u8; 32],
        ),
        Err(VfsError::InvalidMessageSize)
    );
    assert!(small.iter().all(|&b| b == 0xEE), "small-out failure wrote bytes");
    let mut big = [0xEEu8; 512];
    assert_eq!(
        encode_reply(
            &mut big,
            VfsOpcode::Stat,
            1,
            pid,
            VfsResultCode::SUCCESS,
            32,
            &[0u8; WIRE_REPLY_MAX_PAYLOAD + 1],
        ),
        Err(VfsError::InvalidMessageSize)
    );
    assert!(big.iter().all(|&b| b == 0xEE), "oversize-payload failure wrote bytes");
    // Well-formed encode/decode round-trip through the public API.
    let mut buf = [0u8; 320];
    let payload = [7u8; 32];
    let n = encode_reply(
        &mut buf,
        VfsOpcode::Stat,
        42,
        pid,
        VfsResultCode::SUCCESS,
        32,
        &payload,
    )
    .expect("well-formed reply must encode");
    assert_eq!(n, 128, "one header frame + one payload frame");
    let dec = decode_reply(&buf[..n]).expect("well-formed reply must decode");
    assert_eq!(dec.opcode, VfsOpcode::Stat);
    assert_eq!(dec.request_id, 42);
    assert_eq!(dec.pid, pid);
    assert_eq!(dec.payload, &payload[..]);
}

/// Hostile reply decode: every truncation prefix, trailing garbage,
/// and hostile length fields are typed errors, never panics.
#[test]
fn wave8_wire_reply_decode_truncation_and_hostile_typed_pin() {
    let pid = ProcessId::new(1);
    let mut buf = [0u8; 320];
    let n = encode_reply(
        &mut buf,
        VfsOpcode::Stat,
        7,
        pid,
        VfsResultCode::SUCCESS,
        32,
        &[0u8; 32],
    )
    .expect("seed reply must encode");
    let good = buf[..n].to_vec();
    assert_eq!(good.len(), 128);
    for cut in 0..good.len() {
        assert_eq!(
            decode_reply(&good[..cut]),
            Err(VfsError::InvalidMessageSize),
            "truncation to {cut} bytes must be a typed size error"
        );
    }
    let mut extra = good.clone();
    extra.extend_from_slice(&[0u8; 64]);
    assert_eq!(decode_reply(&extra), Err(VfsError::InvalidMessageSize));
    let mut hostile_len = good.clone();
    hostile_len[40..44].copy_from_slice(&9999u32.to_le_bytes());
    assert_eq!(decode_reply(&hostile_len), Err(VfsError::InvalidMessageSize));
    let mut hostile_frames = good.clone();
    hostile_frames[44..48].copy_from_slice(&99u32.to_le_bytes());
    assert_eq!(decode_reply(&hostile_frames), Err(VfsError::InvalidMessageSize));
    let mut bad_magic = good.clone();
    bad_magic[0] ^= 0xFF;
    assert_eq!(decode_reply(&bad_magic), Err(VfsError::InvalidInput));
    let mut bad_padding = good.clone();
    bad_padding[100] = 0xAA;
    assert_eq!(decode_reply(&bad_padding), Err(VfsError::InvalidInput));
}

/// Identity claims scoped honestly: `DIRECTORY` (0x0400) is a defined
/// bit that `OpenFlags::from` drops, so the transport's explicit
/// known-bit decode (mirroring the client's) is load-bearing; every
/// reply finisher skips typed `validate()` exactly on error replies
/// (parity with direct dispatch); request-id/opcode mismatch in
/// `reply_round_trip` is typed; truncation faults exist as a typed
/// injector. Guest flags stay false.
#[test]
fn wave8_wire_identity_scope_directory_and_error_skip_pin() {
    assert_eq!(OpenFlags::DIRECTORY.raw(), 0x0400);
    assert_eq!(
        OpenFlags::from(0x0400 | 0x0001).raw(),
        0x0001,
        "premise: From<u32> masks DIRECTORY out; explicit decode is required"
    );
    let src = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    assert!(
        src.contains("identical to direct dispatch"),
        "scoped identity claim must be present in the module docs"
    );
    let round_trip = window(&src, "fn reply_round_trip(", "fn apply_reply_fault(");
    assert!(
        round_trip.contains("dec.request_id != expected_rid"),
        "request-id mismatch must be checked against the request"
    );
    assert!(
        round_trip.contains("VfsError::InvalidInput"),
        "request-id/pid mismatch must be typed InvalidInput"
    );
    assert!(
        round_trip.contains("dec.opcode != opcode"),
        "opcode mismatch must be checked in reply_round_trip"
    );
    assert!(
        round_trip.contains("VfsError::InvalidOpcode"),
        "opcode mismatch must be typed InvalidOpcode"
    );
    assert!(
        src.contains("WireFault::TruncateReply"),
        "reply truncation fault injector must exist"
    );
    let finisher_count = src.matches("fn finish_").count();
    // Wave35: the queue-composed serve test mirror duplicates the
    // skip-validate idiom 18 times in the test region; the census
    // stays production-scoped (finishers live before #[cfg(test)]).
    let prod_end = src.find("#[cfg(test)]").expect("test region marker");
    let skip_count = src[..prod_end]
        .matches("Err(_) if out.header.result.is_err()")
        .count();
    assert_eq!(finisher_count, 18, "eighteen reply finishers expected");
    assert_eq!(
        skip_count, finisher_count,
        "every finisher must skip validate() exactly on error replies"
    );
    let flags_fn = window(&src, "fn open_flags_from_wire(", "impl VfsTransport for");
    assert!(
        flags_fn.contains("OpenFlags::DIRECTORY"),
        "wire flag decode must accumulate DIRECTORY explicitly"
    );
    assert!(
        flags_fn.contains("InvalidFlags"),
        "unknown wire flag bits must refuse InvalidFlags"
    );
    let client = source_pins::read_anchor("crates/veridian-vfs-core/src/client.rs");
    let client_decode = window(&client, "fn decode_open_flags(", "// -- error conversion");
    assert!(
        client_decode.contains("OpenFlags::DIRECTORY"),
        "client flag decode parity anchor (DIRECTORY explicit)"
    );
    let boot = source_pins::read_anchor("init/src/vfs_boot.rs");
    assert!(
        boot.contains("pub const GUEST_TRANSPORT_PRESENT: bool = true;"),
        "guest transport flag flipped true on grant landing (wave39)"
    );
}

// ---------------------------------------------------------------------
// (3) B3 payload range + alignment (Lane 4 linuxboot7)
// ---------------------------------------------------------------------

/// Protocol-gated field offsets match the bootparam.h layout
/// (`payload_offset` 0x0248 / `payload_length` 0x024c from protocol
/// 0x0208; `pref_address` 0x0258 / `init_size` 0x0260 from 0x020a;
/// `kernel_alignment` 0x0230 from 0x0205), exercised behaviorally:
/// below each gate the bytes are reported absent (0) despite being
/// nonzero in the image; at each gate they are parsed.
#[test]
fn wave8_b3_protocol_gated_offsets_match_bootparam_pin() {
    assert_eq!(BZ_PAYLOAD_OFFSET_OFF, 0x0248);
    assert_eq!(BZ_PAYLOAD_LENGTH_OFF, 0x024c);
    assert_eq!(BZ_PREF_ADDRESS_OFF, 0x0258);
    assert_eq!(BZ_INIT_SIZE_OFF, 0x0260);
    assert_eq!(BZ_KERNEL_ALIGNMENT_OFF, 0x0230);
    assert_eq!(BZ_MIN_PROTOCOL_WITH_PAYLOAD, 0x0208);
    assert_eq!(BZ_MIN_PROTOCOL_WITH_PREF_INIT, 0x020a);
    assert_eq!(BZ_MIN_PROTOCOL_WITH_KERNEL_ALIGNMENT, 0x0205);
    // Below the payload gate (0x0207): nonzero payload bytes present
    // in the mock are reported absent and unchecked.
    let mut below_payload = MOCK_BZIMAGE;
    set_u16(&mut below_payload, BZ_VERSION_OFF, 0x0207);
    let h = BzImageHeader::parse(&below_payload).expect("0x0207 header must parse");
    assert_eq!(h.payload_offset, 0, "pre-0x0208 payload_offset must read absent");
    assert_eq!(h.payload_length, 0, "pre-0x0208 payload_length must read absent");
    assert_eq!(h.pref_address, 0, "pre-0x020a pref_address must read absent");
    assert_eq!(h.init_size, 0, "pre-0x020a init_size must read absent");
    assert_ne!(h.kernel_alignment, 0, "0x0207 still carries kernel_alignment");
    // At the payload gate (0x0208): payload parsed, pref/init absent.
    let mut at_payload = MOCK_BZIMAGE;
    set_u16(&mut at_payload, BZ_VERSION_OFF, 0x0208);
    let h = BzImageHeader::parse(&at_payload).expect("0x0208 header must parse");
    assert_eq!(h.payload_offset, 256);
    assert_eq!(h.payload_length, 1024);
    assert_eq!(h.pref_address, 0, "0x0208 predates pref_address");
    assert_eq!(h.init_size, 0, "0x0208 predates init_size");
    // At the pref/init gate (0x020a): both parsed.
    let mut at_pref = MOCK_BZIMAGE;
    set_u16(&mut at_pref, BZ_VERSION_OFF, 0x020a);
    let h = BzImageHeader::parse(&at_pref).expect("0x020a header must parse");
    assert_eq!(h.pref_address, 0x0100_0000);
    assert_eq!(h.init_size, 0x1000);
    // Mock header (0x020f) carries every field in range.
    let h = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    assert_eq!(h.protected_mode_size, 4096 - 5 * 512);
}

/// Payload-range gate with checked arithmetic: zero offset/length,
/// a wrapping end, and an out-of-image end all refuse typed; the
/// exact-boundary end (offset+length == protected size) admits.
#[test]
fn wave8_b3_payload_range_checked_arithmetic_pin() {
    let protected_size = 4096usize - 5 * 512;
    let mut zero_off = MOCK_BZIMAGE;
    set_u32(&mut zero_off, BZ_PAYLOAD_OFFSET_OFF, 0);
    assert_eq!(
        BzImageHeader::parse(&zero_off),
        Err(LinuxBootError::InvalidBzImage("payload_offset is zero"))
    );
    let mut zero_len = MOCK_BZIMAGE;
    set_u32(&mut zero_len, BZ_PAYLOAD_LENGTH_OFF, 0);
    assert_eq!(
        BzImageHeader::parse(&zero_len),
        Err(LinuxBootError::InvalidBzImage("payload_length is zero"))
    );
    let mut wrapping = MOCK_BZIMAGE;
    set_u32(&mut wrapping, BZ_PAYLOAD_OFFSET_OFF, 0xFFFF_FFF0);
    set_u32(&mut wrapping, BZ_PAYLOAD_LENGTH_OFF, 0x20);
    assert_eq!(
        BzImageHeader::parse(&wrapping),
        Err(LinuxBootError::InvalidBzImage("payload range overflows image")),
        "a wrapping end must refuse as overflow, never truncate into range"
    );
    let mut beyond = MOCK_BZIMAGE;
    set_u32(&mut beyond, BZ_PAYLOAD_OFFSET_OFF, 256);
    set_u32(&mut beyond, BZ_PAYLOAD_LENGTH_OFF, protected_size as u32 - 255);
    assert_eq!(
        BzImageHeader::parse(&beyond),
        Err(LinuxBootError::InvalidBzImage("payload beyond image"))
    );
    let mut boundary = MOCK_BZIMAGE;
    set_u32(&mut boundary, BZ_PAYLOAD_OFFSET_OFF, 256);
    set_u32(&mut boundary, BZ_PAYLOAD_LENGTH_OFF, (protected_size - 256) as u32);
    assert!(
        BzImageHeader::parse(&boundary).is_ok(),
        "payload ending exactly at the protected size must admit"
    );
    // Checked arithmetic and bounds-before-read are structural too.
    let src = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    let parse_fn = window(&src, "pub fn parse(image: &[u8])", "pub fn validate_linux_guest_entry_alignment");
    assert!(
        parse_fn.contains("payload_offset.checked_add(payload_length)"),
        "payload end must use checked arithmetic"
    );
    assert!(
        parse_fn.contains("pref_address.checked_add(u64::from(init_size))"),
        "pref+init span must use checked arithmetic"
    );
    assert!(
        parse_fn.contains("image.len() < BZ_PAYLOAD_LENGTH_OFF + 4"),
        "payload fields must be bounds-checked before reading"
    );
    assert!(
        parse_fn.contains("image.len() < BZ_INIT_SIZE_OFF + 4"),
        "pref/init fields must be bounds-checked before reading"
    );
}

/// `pref_address` + `init_size` span: a wrapping span refuses typed;
/// a zero `init_size` (unspecified) admits even at the top of the
/// address space.
#[test]
fn wave8_b3_pref_init_span_checked_pin() {
    let mut wrapping = MOCK_BZIMAGE;
    set_u64(&mut wrapping, BZ_PREF_ADDRESS_OFF, u64::MAX);
    set_u32(&mut wrapping, BZ_INIT_SIZE_OFF, 1);
    assert_eq!(
        BzImageHeader::parse(&wrapping),
        Err(LinuxBootError::InvalidBzImage("init_size overflows pref_address"))
    );
    let mut unspecified = MOCK_BZIMAGE;
    set_u64(&mut unspecified, BZ_PREF_ADDRESS_OFF, u64::MAX);
    set_u32(&mut unspecified, BZ_INIT_SIZE_OFF, 0);
    let h = BzImageHeader::parse(&unspecified).expect("zero init_size must admit");
    assert_eq!(h.pref_address, u64::MAX);
    assert_eq!(h.init_size, 0);
}

/// Fail-closed entry alignment: an absent alignment (protocol
/// < 0x0205) passes; a non-power-of-two handed directly to the gate
/// refuses; a power-of-two the fixed guest GPA cannot honor refuses
/// through both the gate and `validate_linux_payload` (before the
/// initramfs check); an honoring alignment passes. Reachability:
/// VMX `build_prepared_linux_guest` validates before loading, and
/// SVM reuses that preparation via `prepare_real_linux_guest_for_backend`.
#[test]
fn wave8_b3_alignment_gate_reachable_both_backends_pin() {
    // Absent alignment: pre-0x0205 protocol reports 0 and passes.
    let mut legacy = MOCK_BZIMAGE;
    set_u16(&mut legacy, BZ_VERSION_OFF, 0x0204);
    let h = BzImageHeader::parse(&legacy).expect("legacy header must parse");
    assert_eq!(h.kernel_alignment, 0, "pre-0x0205 alignment must read absent");
    assert_eq!(validate_linux_guest_entry_alignment(&h), Ok(()));
    // Direct gate: non-power-of-two refuses with the parse error class.
    let mut direct = h;
    direct.kernel_alignment = 3;
    assert_eq!(
        validate_linux_guest_entry_alignment(&direct),
        Err(LinuxBootError::InvalidBzImage("invalid kernel_alignment"))
    );
    direct.kernel_alignment = 0x1000;
    assert_eq!(validate_linux_guest_entry_alignment(&direct), Ok(()));
    // Power-of-two alignment whose relocated GPA (wave-9: align_up
    // of the 0x0100_0000 base) plus span exceeds guest RAM: parses,
    // but the gate and full payload validation refuse fail-closed.
    let mut dishonoring = MOCK_BZIMAGE;
    set_u32(&mut dishonoring, BZ_KERNEL_ALIGNMENT_OFF, 0x2000_0000);
    let h = BzImageHeader::parse(&dishonoring).expect("pow2 alignment must parse");
    assert_eq!(
        validate_linux_guest_entry_alignment(&h),
        Err(LinuxBootError::InvalidBzImage(
            "kernel_alignment load address exceeds guest RAM"
        ))
    );
    assert_eq!(
        validate_linux_payload(LinuxPayload::embedded(leak(dishonoring), None)),
        Err(LinuxBootError::InvalidBzImage(
            "kernel_alignment load address exceeds guest RAM"
        )),
        "validate_linux_payload must refuse before the initramfs check"
    );
    // Honoring alignment through full validation reaches the
    // initramfs stage (missing initramfs proves alignment passed).
    assert_eq!(
        validate_linux_payload(LinuxPayload::embedded(leak(MOCK_BZIMAGE), None)),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs missing"))
    );
    // Structural reachability on both backends.
    let boot_src = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    let validate_fn = window(
        &boot_src,
        "pub fn validate_linux_payload(payload: LinuxPayload)",
        "/// Gzip magic",
    );
    let parse_at = validate_fn.find("BzImageHeader::parse(payload.bz_image)?").expect("parse in validate");
    let align_at = validate_fn
        .find("validate_linux_guest_entry_alignment(&header)?")
        .expect("alignment gate in validate");
    assert!(parse_at < align_at, "alignment gate must run on the parsed header");
    let vmx_src = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    let prepare = window(&vmx_src, "fn build_prepared_linux_guest(", "fn reset_linux_progress()");
    let validate_at = prepare.find("validate_linux_payload(payload)?").expect("VMX validation");
    let load_at = prepare
        .find("load_at_gpa(kernel_gpa, protected_payload)")
        .expect("VMX load at relocated GPA (wave-9)");
    assert!(validate_at < load_at, "VMX prepare must validate before loading the payload");
    let svm_src = source_pins::read_anchor("kernel/src/arch/x86_64/svm.rs");
    assert!(
        svm_src.contains("prepare_real_linux_guest_for_backend()"),
        "SVM must reuse the shared preparation"
    );
    assert!(
        svm_src.contains("SvmError::LinuxPrep"),
        "SVM must surface preparation refusal as LinuxPrep"
    );
    let real_at = vmx_src
        .find("pub fn prepare_real_linux_guest_for_backend")
        .expect("shared backend preparation anchor");
    assert!(
        vmx_src[real_at..].contains("build_prepared_linux_guest(caps, payload)"),
        "shared preparation must funnel into build_prepared_linux_guest"
    );
}

// ---------------------------------------------------------------------
// (4) VbSession (Lane 5 bridge7)
// ---------------------------------------------------------------------

/// Version refusal terminal-dominates: a HELLO whose window admits no
/// common version (features maximal) is refused with
/// `VB_ERR_UNSUPPORTED_VERSION`, the session closes terminally, no
/// grant escapes, and no later arrival reopens it. At the decision
/// layer the same window errors on version before features.
#[test]
fn wave8_vb_session_version_refusal_terminal_dominates_pin() {
    assert_eq!(
        negotiate_hello(2, 9, u32::MAX),
        Err(VbVersionError::PeerAboveMax),
        "version refusal must dominate even with maximal features offered"
    );
    let mut session = VbSession::new();
    assert_eq!(session.state(), VbSessionState::AwaitingHello);
    assert_eq!(session.negotiated(), None);
    let event = session.on_hello(VbHello::new(2, 9, u32::MAX));
    assert_eq!(
        event,
        VbSessionEvent::HelloRefused {
            error: VbVersionError::PeerAboveMax,
            code: VB_ERR_UNSUPPORTED_VERSION,
        }
    );
    assert_eq!(session.state(), VbSessionState::Closed);
    assert!(session.is_closed());
    assert!(!session.is_ready());
    assert_eq!(session.negotiated(), None, "a refusal grants nothing");
    // Terminal: neither a now-valid HELLO nor other traffic reopens.
    assert_eq!(session.on_hello(VbHello::new(1, 1, 0)), VbSessionEvent::Closed);
    assert_eq!(session.on_non_hello(), VbSessionEvent::Closed);
    assert_eq!(session.close(), VbSessionEvent::Closed);
    assert_eq!(session.state(), VbSessionState::Closed);
}

/// Bad-state refusals are non-terminal and consistent: pre-HELLO
/// traffic refuses `VB_ERR_BAD_STATE` leaving `AwaitingHello` (a
/// later valid HELLO still admits); a second HELLO in `Ready`
/// refuses the same code leaving the negotiated state intact
/// (negotiation not re-run, even for a refusing window); non-HELLO
/// in `Ready` is accepted and stays `Ready`.
#[test]
fn wave8_vb_session_bad_state_non_terminal_pin() {
    let mut session = VbSession::new();
    assert_eq!(
        session.on_non_hello(),
        VbSessionEvent::RefusedBadState {
            code: VB_ERR_BAD_STATE
        }
    );
    assert_eq!(
        session.state(),
        VbSessionState::AwaitingHello,
        "pre-HELLO bad-state refusal must leave the state unchanged"
    );
    let granted = VbHelloNegotiated {
        version: 1,
        features: 0,
    };
    assert_eq!(
        session.on_hello(VbHello::new(1, 1, u32::MAX)),
        VbSessionEvent::HelloAccepted(granted),
        "a valid HELLO after bad-state refusal must still admit (features masked to v1)"
    );
    assert_eq!(
        session.state(),
        VbSessionState::Ready {
            version: 1,
            features: 0
        }
    );
    assert_eq!(session.negotiated(), Some(granted));
    assert!(session.is_ready());
    // Second HELLO — even one whose window would refuse — is bad-state
    // only: no renegotiation, no close, grant intact.
    assert_eq!(
        session.on_hello(VbHello::new(5, 9, 0)),
        VbSessionEvent::RefusedBadState {
            code: VB_ERR_BAD_STATE
        }
    );
    assert_eq!(
        session.state(),
        VbSessionState::Ready {
            version: 1,
            features: 0
        },
        "second HELLO must leave Ready intact"
    );
    assert_eq!(session.negotiated(), Some(granted));
    assert_eq!(session.on_non_hello(), VbSessionEvent::NonHelloAccepted);
    assert_eq!(
        session.state(),
        VbSessionState::Ready {
            version: 1,
            features: 0
        }
    );
    // Close is terminal from Ready too.
    assert_eq!(session.close(), VbSessionEvent::Closed);
    assert_eq!(session.on_hello(VbHello::new(1, 1, 0)), VbSessionEvent::Closed);
    assert_eq!(session.state(), VbSessionState::Closed);
}

/// The five banned codec names stay absent from the non-test
/// `vb_decide` surface (ADR-0016: session landed without the codec),
/// while the session surface is present by anchor.
#[test]
fn wave8_vb_decide_banned_codec_names_absent_pin() {
    let src = source_pins::read_anchor("shared/src/vb_decide.rs");
    let (surface, tests) = src
        .split_once("#[cfg(test)]")
        .expect("vb_decide keeps its unit tests under one #[cfg(test)]");
    assert!(!tests.is_empty(), "the unit-test module must survive");
    for banned in [
        concat!("Vb", "Header"),
        concat!("encode", "_header"),
        concat!("decode", "_header"),
        concat!("VB_OPS", "_V1"),
        concat!("validate", "_frame"),
    ] {
        assert!(
            !surface.contains(banned),
            "`{banned}` in the vb_decide surface ports a deferred codec item ahead of ADR-0016"
        );
    }
    for anchor in [
        "pub struct VbHelloNegotiated",
        "pub const fn negotiate_hello(",
        "pub struct VbHello",
        "pub enum VbSessionState",
        "pub enum VbSessionEvent",
        "pub struct VbSession",
        "pub const fn on_hello(",
        "pub const fn on_non_hello(",
        "pub const fn close(",
    ] {
        assert!(
            surface.contains(anchor),
            "missing session anchor in the non-test surface: {anchor}"
        );
    }
}
