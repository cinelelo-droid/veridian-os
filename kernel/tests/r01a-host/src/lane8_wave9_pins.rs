//! Lane 8 Wave-9 (fresh verification of integrated tip `feece76d7`,
//! wave range `d605ef963..feece76d7`): independent pins for the four
//! Wave-9 production changes in scope — (1) wire data plane with
//! checksum-refused mutation (Lane 1 shell7), (2) VFS client plain-op
//! validate parity plus the walker-owns-names readdir decision
//! (Lane 2 vfs7 + integration fix `5e149669c`), (3) `kernel_alignment`
//! GPA relocation (Lane 4 linuxboot8), and (4) the page-table
//! edit-lock AB-BA audits (Lane 3 proc8 + Lane 7 sec7). Test-only:
//! these pins observe production sources and exercise the pure
//! helpers the production paths call; they change no production code.
//! QEMU is absent: nothing here claims a boot.

use crate::linux_boot::{
    BzImageHeader, LinuxBootError, BZ_INIT_SIZE_OFF, BZ_KERNEL_ALIGNMENT_OFF, BZ_VERSION_OFF,
    LINUX_GUEST_KERNEL_GPA, LINUX_GUEST_RAM_END, LINUX_GUEST_RAM_SIZE, MOCK_BZIMAGE,
    linux_guest_kernel_load_gpa, validate_linux_guest_entry_alignment,
};
use crate::source_pins;
use veridian_vfs_proto::wire_transport::{
    WIRE_DATA_BUF_BYTES, WIRE_DATA_MAX_LEN, data_encoded_len, decode_data, encode_data,
};
use veridian_vfs_proto::{VFS_MAX_MOCK_REGION_SIZE, VfsError};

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

fn set_u32(img: &mut [u8], off: usize, v: u32) {
    img[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn data_pattern(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i * 7 + 3) as u8).collect()
}

// ---------------------------------------------------------------------
// (1) Wire data plane (Lane 1 shell7)
// ---------------------------------------------------------------------

/// Caps are const-locked: the data-plane payload cap mirrors the
/// mock-region cap (4096) and the staging buffer is exactly the
/// maximal encoded message (8256 = 129 frames). Any drift fails to
/// compile at the production const-assert; this pin holds the values.
#[test]
fn lane8_wave9_wire_caps_const_asserted_pin() {
    assert_eq!(VFS_MAX_MOCK_REGION_SIZE, 4096);
    assert_eq!(WIRE_DATA_MAX_LEN, 4096);
    assert_eq!(WIRE_DATA_BUF_BYTES, 8256);
    assert_eq!(data_encoded_len(WIRE_DATA_MAX_LEN), Some(8256));
    assert_eq!(data_encoded_len(0), Some(64));
    assert_eq!(data_encoded_len(64), Some(192));
    assert_eq!(data_encoded_len(65), Some(320));
    assert_eq!(data_encoded_len(usize::MAX), None);
}

/// Checksum discipline, exercised functionally against the production
/// codec: a mutated payload byte or checksum field is refused with
/// the typed `InvalidInput`, a hostile `total_len` past the cap and
/// any truncation with `InvalidMessageSize` — never a panic, never a
/// silently delivered byte. Encode failures write nothing.
#[test]
fn lane8_wave9_wire_decode_checksum_refuses_pin() {
    let payload = data_pattern(200);
    let mut good = vec![0xEEu8; data_encoded_len(200).unwrap()];
    assert_eq!(encode_data(&mut good, &payload), Ok(576));
    let mut out = vec![0xEEu8; 200];
    assert_eq!(decode_data(&good, &mut out), Ok(200));
    assert_eq!(out, payload);

    // Mid-stream payload mutation (chunk 0 payload frame at 128).
    let mut m = good.clone();
    m[128 + 5] ^= 0xFF;
    assert_eq!(decode_data(&m, &mut out), Err(VfsError::InvalidInput));

    // Whole-payload checksum field corruption.
    let mut m = good.clone();
    m[12] ^= 0xFF;
    assert_eq!(decode_data(&m, &mut out), Err(VfsError::InvalidInput));

    // Wire total_len past the 4096 cap.
    let mut m = good.clone();
    m[4..8].copy_from_slice(&(WIRE_DATA_MAX_LEN as u32 + 1).to_le_bytes());
    assert_eq!(
        decode_data(&m, &mut out),
        Err(VfsError::InvalidMessageSize)
    );

    // Truncation at every prefix length is a typed size error.
    for cut in [0usize, 1, 63, 64, 100, 575] {
        assert_eq!(
            decode_data(&good[..cut], &mut out),
            Err(VfsError::InvalidMessageSize),
            "prefix {cut}"
        );
    }

    // Oversize encode refuses and leaves the output untouched.
    let hostile = vec![7u8; WIRE_DATA_MAX_LEN + 1];
    let mut buf = vec![0xEEu8; WIRE_DATA_BUF_BYTES];
    assert_eq!(
        encode_data(&mut buf, &hostile),
        Err(VfsError::InvalidMessageSize)
    );
    assert!(buf.iter().all(|&b| b == 0xEE));
}

/// Write snapshot-gate order in `send_write`: buffer validity gate,
/// then the region read into the snapshot, then the chunked-trailer
/// round-trip (checksum + byte-equality proof), and only then inner
/// dispatch. A decode failure returns before dispatch, so a refused
/// write never touches the file.
#[test]
fn lane8_wave9_wire_write_snapshot_gate_order_pin() {
    let src = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let w = window(&src, "fn send_write(&mut self", "fn send_seek(&mut self");
    let validate_at = w
        .find("validate_buffer_access(req.buf, false)")
        .expect("write buffer gate");
    let read_at = w.find("read_bytes(req.buf.ptr, req.buf.len, &mut snap[..len])").expect("snapshot read");
    let round_trip_at = w
        .find("self.data_round_trip(&snap[..len])")
        .expect("data round-trip before dispatch");
    let dispatch_at = w.find("self.inner.send_write(&recon)").expect("inner write dispatch");
    assert!(
        validate_at < read_at && read_at < round_trip_at && round_trip_at < dispatch_at,
        "write must gate, snapshot, prove over the wire, then dispatch"
    );
    // The refusal arm returns the typed error without dispatching.
    let refuse_at = w
        .find("if let Err(e) = self.data_round_trip(&snap[..len])")
        .expect("refusal arm");
    let refuse_seg = &w[refuse_at..dispatch_at];
    assert!(
        refuse_seg.contains("return err_write(req, e);"),
        "decode failure must refuse before dispatch"
    );
    // Byte-equality proof lives in the round-trip helper.
    let helper = window(&src, "fn data_round_trip(&mut self", "fn apply_data_fault(&mut self");
    assert!(
        helper.contains("self.data_decoded[..m] != payload[..]"),
        "decoded bytes must be proven identical to the snapshot"
    );
    // Fault injector surface: one-shot, both directions share it.
    assert!(src.contains("pub enum WireDataFault"));
    assert!(src.contains("pub fn inject_data_fault(&mut self, fault: WireDataFault)"));
}

/// Read peek discipline: the peek reads at the current offset and
/// immediately seeks back by exactly the peeked count, so the offset
/// is restored before the trailer round-trip runs; a round-trip
/// failure then refuses before inner dispatch with the offset
/// untouched. Peek failures fall through to plain dispatch (`Ok(None)`).
#[test]
fn lane8_wave9_wire_read_peek_restore_and_refuse_order_pin() {
    let src = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let peek = window(&src, "fn peek_read_bytes(", "impl WireLoopbackTransport {");
    let read_at = peek.find("driver.read(entry.driver_handle").expect("peek read");
    let restore_at = peek
        .find("self.inner.send_seek(&restore)")
        .expect("peek offset restore");
    assert!(read_at < restore_at, "peek must restore the offset after reading");
    assert!(
        peek.contains("offset: -(n as i64)"),
        "restore must seek back by exactly the peeked count"
    );
    assert!(
        peek.contains("return Ok(None)"),
        "peek gate failures must fall through to canonical dispatch errors"
    );
    let r = window(&src, "fn send_read(&mut self", "fn send_write(&mut self");
    let peek_at = r.find("self.peek_read_bytes(req)").expect("read peek");
    let round_trip_at = r
        .find("self.data_round_trip(&temp[..n])")
        .expect("read trailer proof");
    let dispatch_at = r.find("self.inner.send_read(&recon)").expect("inner read dispatch");
    assert!(
        peek_at < round_trip_at && round_trip_at < dispatch_at,
        "read must peek, prove over the wire, then dispatch"
    );
    let refuse_at = r
        .find("if let Err(e) = self.data_round_trip(&temp[..n])")
        .expect("read refusal arm");
    assert!(
        r[refuse_at..dispatch_at].contains("return err_read(req, e);"),
        "decode failure must refuse before dispatch, offset already restored"
    );
}

// ---------------------------------------------------------------------
// (2) Client parity (Lane 2 vfs7 + integration fix 5e149669c)
// ---------------------------------------------------------------------

/// All twelve plain ops decode through `check_reply_plain` and run
/// the typed reply `validate()` on success bodies — except `readdir`,
/// which is structural-only by the walker-owns-names decision (next
/// pin). Delivery ops keep the legacy `check_reply` path.
#[test]
fn lane8_wave9_client_twelve_plain_ops_validate_pin() {
    let raw = source_pins::read_anchor("crates/veridian-vfs-core/src/client.rs");
    let n: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(
        n.matches("self.check_reply_plain(rid,").count(),
        12,
        "exactly the twelve plain ops use the parity gate"
    );
    // Delivery ops stay on the legacy gate (validate-first precedence).
    for op in ["ClaimHandle", "AcknowledgeHandleClaim", "CancelHandle", "ObserveHandleMove", "AcknowledgeHandleMove"] {
        assert!(
            n.contains(&format!("self.check_reply(rid, VfsOpcode::{op},")),
            "delivery op {op} must keep check_reply"
        );
    }
    let plain_windows: [(&str, &str); 11] = [
        ("pub fn open(", "pub fn open_bytes("),
        ("pub fn close(", "pub fn read("),
        ("pub fn read(", "pub fn write("),
        ("pub fn write(", "pub fn seek("),
        ("pub fn seek(", "pub fn stat("),
        ("pub fn stat(", "pub fn offer_handle("),
        ("pub fn create(", "pub fn mkdir("),
        ("pub fn mkdir(", "pub fn unlink("),
        ("pub fn unlink(", "pub fn rmdir("),
        ("pub fn rmdir(", "pub fn rename("),
        ("pub fn rename(", "pub fn transport_mut("),
    ];
    for (start, end) in plain_windows {
        let w = window(&n, start, end);
        assert!(
            w.contains("self.check_reply_plain(rid,"),
            "plain op at {start:?} must use the parity gate"
        );
        assert!(
            w.contains("rsp.validate()?;"),
            "plain op at {start:?} must validate its success body"
        );
    }
}

/// Positive-nonzero result codes are refused by the parity gate, and
/// the field bounds refuse instead of truncating: byte counts are
/// bounded by the caller buffer then `try_from`-converted (never
/// `as u32`), a negative seek result is refused (never wrapped), and
/// an `INVALID` handle on open/create success allocates no FD.
#[test]
fn lane8_wave9_client_positive_result_and_bounds_pin() {
    let raw = source_pins::read_anchor("crates/veridian-vfs-core/src/client.rs");
    let n: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let gate = window(&n, "fn check_reply_plain(", "fn check_reply_identity(");
    assert!(
        gate.contains("self.check_reply(expected_rid, expected_opcode, reply)?;"),
        "parity gate must keep identity + error conversion first"
    );
    assert!(
        gate.contains("reply.result != VfsResultCode::SUCCESS"),
        "only exact SUCCESS may pass the parity gate"
    );
    assert!(
        gate.contains("VfsError::InvalidResultCode"),
        "positive nonzero must refuse as InvalidResultCode"
    );
    assert_eq!(
        n.matches("rsp.bytes > u64::from(buffer.len)").count(),
        2,
        "read and write must bound counts by the caller buffer"
    );
    assert_eq!(
        n.matches("u32::try_from(rsp.bytes)").count(),
        2,
        "read and write must convert checked, never truncating"
    );
    assert!(
        !n.contains("rsp.bytes as u32"),
        "no truncating bytes conversion may remain in the client"
    );
    assert!(
        n.contains("if rsp.offset < 0"),
        "seek must refuse a negative success offset, never wrap it"
    );
    assert_eq!(
        n.matches("rsp.handle == VfsHandle::INVALID").count(),
        2,
        "open and create must refuse INVALID handles on success"
    );
}

/// Readdir is structural-only at the client (integration decision
/// `5e149669c`): `has_entry` and reserved fields are bounded, entry
/// name semantics are not — the D1 walker owns the name check and
/// parks corrupt dirents as `WalkFail::BadName` before slicing.
#[test]
fn lane8_wave9_client_readdir_structural_only_walker_owns_names_pin() {
    let raw = source_pins::read_anchor("crates/veridian-vfs-core/src/client.rs");
    let n: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let w = window(&n, "pub fn readdir(", "pub fn create(");
    assert!(w.contains("self.check_reply_plain(rid,"), "readdir keeps the parity gate");
    assert!(
        w.contains("rsp.reserved != 0 || rsp.entry.reserved != 0"),
        "readdir must bound reserved fields structurally"
    );
    assert!(
        w.contains("rsp.has_entry != 0 && rsp.has_entry != 1"),
        "readdir must bound has_entry to {{0,1}}"
    );
    assert!(
        !w.contains("rsp.validate()"),
        "readdir must not run full validate (walker owns name semantics)"
    );
    assert!(
        w.contains("WalkFail::BadName") && w.contains("vfs-walk-bad-name"),
        "readdir docs must name the walker BadName contract"
    );
    let walk_raw = source_pins::read_anchor("crates/veridian-vfs-core/src/walk.rs");
    let walk = window(&walk_raw, "pub fn d1_walk<", "#[cfg(test)]");
    let bound_at = walk
        .find("if name_len == 0 || name_len > VFS_DIRENT_NAME_MAX")
        .expect("walker name bound");
    let park_at = walk.find("return Err(WalkFail::BadName);").expect("BadName park");
    let slice_at = walk
        .find("copy_from_slice(&entry.name[..name_len])")
        .expect("walker name slice");
    assert!(
        bound_at < park_at && park_at < slice_at,
        "walker must bounds-check and park BadName before slicing the name"
    );
}

// ---------------------------------------------------------------------
// (3) GPA relocation (Lane 4 linuxboot8)
// ---------------------------------------------------------------------

/// `align_up` math, exercised through the production parse + GPA
/// choice: a 32 MiB alignment relocates the 16 MiB base to the next
/// boundary, dividing alignments keep the base, an absent alignment
/// (pre-0x0205) loads at the base, and a hand-built non-power-of-two
/// header (parse bypassed) refuses with the typed error.
#[test]
fn lane8_wave9_gpa_align_up_math_pin() {
    let mut img = MOCK_BZIMAGE;
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0200_0000);
    let header = BzImageHeader::parse(&img).expect("32 MiB alignment must parse");
    assert_eq!(linux_guest_kernel_load_gpa(&header), Ok(0x0200_0000));
    assert_eq!(validate_linux_guest_entry_alignment(&header), Ok(()));

    for (alignment, expected) in [
        (2u32, LINUX_GUEST_KERNEL_GPA),
        (0x1000, LINUX_GUEST_KERNEL_GPA),
        (0x0100_0000, LINUX_GUEST_KERNEL_GPA),
        (0x0400_0000, 0x0400_0000u64),
    ] {
        let mut img = MOCK_BZIMAGE;
        set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, alignment);
        let header = BzImageHeader::parse(&img).expect("alignment must parse");
        let gpa = linux_guest_kernel_load_gpa(&header).expect("alignment must fit RAM");
        assert_eq!(gpa, expected, "alignment {alignment:#x}");
        assert_eq!(gpa % u64::from(alignment), 0, "GPA must be aligned");
        assert!(gpa >= LINUX_GUEST_KERNEL_GPA, "relocation never moves below base");
    }

    // Pre-0x0205 protocol: alignment absent, base load unchanged.
    let mut img = MOCK_BZIMAGE;
    img[BZ_VERSION_OFF] = 0x04;
    img[BZ_VERSION_OFF + 1] = 0x02;
    let header = BzImageHeader::parse(&img).expect("protocol 0x0204 must parse");
    assert_eq!(header.kernel_alignment, 0);
    assert_eq!(
        linux_guest_kernel_load_gpa(&header),
        Ok(LINUX_GUEST_KERNEL_GPA)
    );

    // Parse bypass: non-power-of-two refused by the GPA choice itself.
    let mut header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock must parse");
    header.kernel_alignment = 3;
    assert_eq!(
        linux_guest_kernel_load_gpa(&header),
        Err(LinuxBootError::InvalidBzImage("invalid kernel_alignment"))
    );
}

/// RAM-end boundary is exact: a relocated span ending precisely at
/// `LINUX_GUEST_RAM_END` is accepted; one byte more refuses. Spans
/// are derived from the production constants, not magic offsets.
#[test]
fn lane8_wave9_gpa_ram_end_boundary_exact_pin() {
    assert_eq!(LINUX_GUEST_RAM_END, LINUX_GUEST_RAM_SIZE);
    assert_eq!(LINUX_GUEST_RAM_END, 0x0800_0000);
    let aligned_gpa: u64 = 0x0400_0000;
    let exact_span = (LINUX_GUEST_RAM_END - aligned_gpa) as u32;
    let mut img = MOCK_BZIMAGE;
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0400_0000);
    set_u32(&mut img, BZ_INIT_SIZE_OFF, exact_span);
    let header = BzImageHeader::parse(&img).expect("RAM-end-exact span must parse");
    assert_eq!(
        linux_guest_kernel_load_gpa(&header),
        Ok(aligned_gpa),
        "end exactly at RAM end must be accepted"
    );
    set_u32(&mut img, BZ_INIT_SIZE_OFF, exact_span + 1);
    let header = BzImageHeader::parse(&img).expect("one-past span must parse");
    assert_eq!(
        linux_guest_kernel_load_gpa(&header),
        Err(LinuxBootError::InvalidBzImage(
            "kernel_alignment load address exceeds guest RAM"
        )),
        "one byte past RAM end must refuse"
    );
    // Alignment landing on RAM end itself plus the mock span refuses.
    let mut img = MOCK_BZIMAGE;
    set_u32(&mut img, BZ_KERNEL_ALIGNMENT_OFF, 0x0800_0000);
    let header = BzImageHeader::parse(&img).expect("huge alignment must parse");
    assert_eq!(
        linux_guest_kernel_load_gpa(&header),
        Err(LinuxBootError::InvalidBzImage(
            "kernel_alignment load address exceeds guest RAM"
        ))
    );
}

/// Both backends reach the relocated load through the one shared
/// prepare: VMX validates, chooses the GPA, loads and enters there;
/// SVM prepares via the same VMX helper and sets RIP from the layout.
/// `kernel/build.rs` reuses the same shared gate, which is why the
/// Wave-9 branch needed no build.rs edit (empty diff over the range).
#[test]
fn lane8_wave9_gpa_shared_prepare_both_backends_pin() {
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    let prepare = window(&vmx, "fn build_prepared_linux_guest(", "fn reset_linux_progress()");
    let validate_at = prepare.find("validate_linux_payload(payload)?").expect("validate first");
    let gpa_at = prepare
        .find("linux_guest_kernel_load_gpa(&header)?")
        .expect("shared GPA choice");
    let entry_at = prepare.find("let code32_entry = kernel_gpa;").expect("entry follows GPA");
    let load_at = prepare
        .find("load_at_gpa(kernel_gpa, protected_payload)?")
        .expect("load at relocated GPA");
    assert!(
        validate_at < gpa_at && gpa_at < entry_at && entry_at < load_at,
        "prepare must validate, relocate, then load and enter at the GPA"
    );
    assert!(
        !prepare.contains("load_at_gpa(LINUX_KERNEL_GPA"),
        "no backend may load at the fixed base after relocation"
    );
    let svm = source_pins::read_anchor("kernel/src/arch/x86_64/svm.rs");
    assert!(
        svm.contains("prepare_real_linux_guest_for_backend()"),
        "SVM must prepare through the shared VMX helper"
    );
    assert!(
        svm.contains("set_guest_rip(layout.code32_entry)"),
        "SVM entry must come from the shared layout, never a fixed GPA"
    );
    let build_rs = source_pins::read_anchor("kernel/build.rs");
    let n: String = build_rs.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        n.contains("validate_linux_guest_entry_alignment(&header)"),
        "build.rs must reuse the shared relocation gate verbatim"
    );
}

// ---------------------------------------------------------------------
// (4) Edit-lock audits (Lane 3 proc8 + Lane 7 sec7)
// ---------------------------------------------------------------------

/// The edit lock is still private at the Wave-9+10 tip: exactly
/// three takes (map_page, unmap_page, and the wave-10
/// `with_page_table_edit_locked` accessor proc9 landed for B1 fix
/// (a)). Any further take or try-lock reopens lock-order review.
#[test]
fn lane8_wave9_edit_lock_private_accessor_three_takes_pin() {
    let vmm = source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let n: String = vmm.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        n.contains("static PAGE_TABLE_EDIT_LOCK: Mutex<()> = Mutex::new(());"),
        "edit lock must remain the private vmm static"
    );
    assert!(
        !n.contains("pub static PAGE_TABLE_EDIT_LOCK")
            && !n.contains("pub(crate) static PAGE_TABLE_EDIT_LOCK"),
        "edit lock must not be exposed"
    );
    assert_eq!(
        n.matches("PAGE_TABLE_EDIT_LOCK.lock()").count(),
        3,
        "map_page, unmap_page, and the with_page_table_edit_locked accessor"
    );
    assert_eq!(
        n.matches("PAGE_TABLE_EDIT_LOCK.try_lock()").count(),
        1,
        "wave-16: exactly one try-lock path (the unused guard ctor)"
    );
    assert!(
        n.contains("pub(crate) fn with_page_table_edit_locked"),
        "accessor must stay crate-private (B1 fix (a))"
    );
}

/// Lock order re-derived independently at the tip: the funnels hold
/// the edit lock across their shootdown; on success the flush drops
/// the coordinator and then sweeps `THREADS` still under that guard
/// (`EDIT -> THREADS`); since wave-10 proc9 (B1 fix (a)) the
/// CONFIGURE funnel acquires EDIT BEFORE the target `THREADS` lock
/// and holds both across inspect+commit, matching the sweep edge
/// instead of cycling against it. The IPI handler takes no lock.
#[test]
fn lane8_wave9_edit_lock_ab_ba_corrected_order_pin() {
    // Funnel half: each take precedes its funnel's flush.
    let vmm = source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let n: String = vmm.split_whitespace().collect::<Vec<_>>().join(" ");
    let map_sig = n.find("pub fn map_page(&mut self").expect("map funnel");
    let unmap_sig = n.find("pub fn unmap_page(&mut self").expect("unmap funnel");
    let locks: Vec<usize> = n.match_indices("PAGE_TABLE_EDIT_LOCK.lock()").map(|(i, _)| i).collect();
    let flushes: Vec<usize> = n
        .match_indices("flush_vspace_invalidations_batched(")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(locks.len(), 3, "map, unmap, and accessor takes");
    assert_eq!(flushes.len(), 2, "exactly two production shootdown sites");
    assert!(
        map_sig < locks[1] && locks[1] < flushes[0] && flushes[0] < unmap_sig,
        "map_page must hold EDIT across its shootdown sweep"
    );
    assert!(
        unmap_sig < locks[2] && locks[2] < flushes[1],
        "unmap_page must hold EDIT across its shootdown sweep"
    );

    // Sweep half: coordinator drop before the THREADS sweep call.
    let tlb = source_pins::read_anchor("kernel/src/mm/tlb.rs");
    let drop_at = tlb.find("drop(_serial);").expect("coordinator drop");
    let sweep_at = tlb
        .find("mark_inactive_threads_stale(pml4);")
        .expect("stale sweep call");
    assert!(
        drop_at < sweep_at,
        "flush must drop TLB_COORDINATOR before the THREADS sweep"
    );
    let sweep = window(&tlb, "fn mark_inactive_threads_stale(", "fn cpu_bit(");
    assert!(
        sweep.contains("THREADS[idx].lock()"),
        "sweep must take THREADS slots (the EDIT -> THREADS edge)"
    );

    // Funnel half (wave-10): EDIT acquired before THREADS, both held
    // across the re-walk — the same edge direction as the sweep.
    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    let inner = window(
        &sched,
        "fn configure_user_thread_identity_inner(",
        "/// Start thread execution.",
    );
    let edit_at = inner
        .find("with_page_table_edit_locked")
        .expect("funnel EDIT acquisition");
    let lock_at = inner.find("THREADS[thread_idx].lock()").expect("funnel THREAD lock");
    let walk_at = inner
        .find("inspect_page(VirtAddr::new(entry))")
        .expect("funnel re-walk");
    assert!(
        edit_at < lock_at,
        "funnel must take EDIT before THREADS (B1 fix (a), no AB-BA)"
    );
    assert!(lock_at < walk_at, "re-walk runs under both locks");

    // Handler half: lock-free, so a sender under EDIT never waits on
    // a THREAD holder through the handler path.
    let handler = window(&tlb, "pub fn handle_tlb_shootdown_ipi()", "fn local_invalidate(");
    assert!(
        !handler.contains(".lock()"),
        "TLB IPI handler must stay lock-free"
    );
}
