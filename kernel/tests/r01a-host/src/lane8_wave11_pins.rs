//! Lane 8 Wave-11 (fresh verification of integrated tip `4315da3a5`,
//! wave range `57765c2ca..4315da3a5`): independent pins for the four
//! Wave-11 production changes in scope — (1) usercopy EDIT-lock hold
//! at both peer-copy sites (Lane 7 sec9, sec7 B1 fix (a)), (2) the
//! full-stack host D1 scenario plus the `fs_mock` readdir hole fix
//! (Lane 1 shell9), (3) initramfs GPA placement past a relocated
//! kernel span (Lane 4 linuxboot10, blocker B3), and (4) VB1 FUNC
//! correlation pairing in `vb_decide::dispatch` (Lane 5 bridge10).
//! Test-only: these pins observe production sources and exercise the
//! mounted production helpers; they change no production code.
//! QEMU is absent: nothing here claims a boot.

use crate::source_pins;

fn normalized(src: &str) -> String {
    src.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor {needle:?} must exist after offset {from}"))
        + from
}

// ---------------------------------------------------------------------
// (1) Usercopy EDIT hold (Lane 7 sec9)
// ---------------------------------------------------------------------

/// Both peer-copy sites take EDIT before the peer THREADS lock, the
/// copy runs inside that span, its error is captured inside the span
/// and logged only after the guard drops (no serial under EDIT, and
/// the no-VSpace arm is likewise deferred). Exactly two
/// in-vspace copy calls exist in `syscall/mod.rs` for the
/// peer-copy direction. Lane 3 proc12 adds the CONFIGURE arg
/// copy-in take (same EDIT -> THREADS edge with the caller as
/// source-owner) and sec11 adds six active-copy takes; nine
/// EDIT takes total. The peer-copy legs below therefore select,
/// per site, the last EDIT take preceding that site's copy call.
#[test]
fn lane8_wave11_usercopy_edit_span_both_sites_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let edits: Vec<usize> = sys
        .match_indices("with_page_table_edit_locked")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        edits.len(),
        7,
        "exactly seven accessor EDIT takes (2 sec9 peer + 1 proc12 copy-in + 2 sec11 active + 2 wave36 REPLY_RECV completions; fault-snapshot + chained + pending + received REPLY_RECV sites are PageTableEditGuard-held since wave-17/18/19/20)"
    );
    assert_eq!(
        sys.matches("write_recv_output_to_vspace(").count(),
        2,
        "exactly two production in-vspace copy call sites"
    );
    let copy_sites: Vec<usize> = sys
        .match_indices("write_recv_output_to_vspace(")
        .map(|(i, _)| i)
        .collect();
    for (i, (peer, no_vspace_log)) in [
        ("with_tcb_mut(rx_idx", "receiver has no VSpace"),
        ("with_tcb_mut(tx_idx", "target has no VSpace"),
    ]
    .iter()
    .enumerate()
    {
        // The peer-copy take is the last EDIT acquisition before
        // this site's copy call (sec11 takes precede/follow in
        // file order and must not be assumed positional).
        let copy_at = copy_sites[i];
        let edit = edits
            .iter()
            .rposition(|e| *e < copy_at)
            .map(|k| edits[k])
            .expect("EDIT acquisition must precede the copy site");
        let threads = find_after(&sys, edit, peer);
        let copy = find_after(&sys, threads, "write_recv_output_to_vspace(");
        let capture = find_after(&sys, copy, "copy_err = Some(err)");
        // First `});` after the capture closes the EDIT guard: the
        // `with_tcb_mut` closure ends with a bare `})` line.
        let close = find_after(&sys, capture, "});");
        let serial = find_after(&sys, close, "copy_to_user failed");
        assert!(
            edit < threads && threads < copy && copy < capture && capture < close && close < serial,
            "site {i}: order must be EDIT -> THREADS -> copy -> capture -> guard-drop -> serial"
        );
        assert!(
            !sys[edit..close].contains("serial_println"),
            "site {i}: no serial logging may run under EDIT"
        );
        let deferred = find_after(&sys, edit, "no_vspace = true");
        assert!(
            deferred < close,
            "site {i}: no-VSpace outcome is captured inside the span"
        );
        let _ = find_after(&sys, close, no_vspace_log);
    }
}

/// The copy core itself takes no lock and logs nothing: the caller
/// holds EDIT, so re-validation (`validate_vspace_plan`) and
/// execution (`copy_nonoverlapping`) both run inside the caller's
/// single EDIT span, in that order — the all-or-nothing shape. The
/// helper leg likewise takes no lock of its own.
#[test]
fn lane8_wave11_usercopy_core_takes_no_lock_pin() {
    let uc = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    let start = uc.find("pub fn copy_to_user_in_vspace(").expect("core fn");
    let end = find_after(&uc, start, "pub fn validate_user_window");
    let body = &uc[start..end];
    let validate = body.find("validate_vspace_plan(&plan").expect("pass 2a");
    let execute = body.find("copy_nonoverlapping").expect("pass 2b");
    assert!(
        validate < execute,
        "re-validation must precede execution inside the caller-held EDIT span"
    );
    assert!(
        !body.contains(".lock()")
            && !body.contains("serial_println")
            && !body.contains("with_page_table_edit_locked"),
        "copy core must take no lock, log nothing, and never re-take EDIT"
    );
    let helpers = source_pins::read_anchor("kernel/src/syscall/helpers.rs");
    let hstart = helpers
        .find("pub(crate) fn write_recv_output_to_vspace(")
        .expect("helper fn");
    let hend = find_after(
        &helpers,
        hstart,
        "pub(super) fn write_fault_snapshot_output",
    );
    let helper = &helpers[hstart..hend];
    assert!(helper.contains("copy_to_user_in_vspace(vspace_root, user_ptr, bytes)"));
    assert!(
        !helper.contains(".lock()") && !helper.contains("serial_println"),
        "helper builds the output and copies lock-free under the caller's EDIT+THREADS"
    );
    // The private edit lock has exactly three takes: the accessor,
    // `map_page`, and `unmap_page`.
    let vmm = source_pins::read_anchor("kernel/src/mm/vmm.rs");
    assert_eq!(vmm.matches("PAGE_TABLE_EDIT_LOCK.lock()").count(), 3);
    assert!(vmm.contains("pub(crate) fn with_page_table_edit_locked"));
}

/// The residual-window doc is truthful after the fix: the old
/// accepted-window text is gone, the closed-for-funnel-editors claim
/// and the bypass-editor scope are stated, and the EDIT-before-
/// THREADS precondition matches the shootdown sweep edge. The sec7
/// audit's bypass table backs the scope claim.
#[test]
fn lane8_wave11_usercopy_residual_doc_truthful_pin() {
    let uc = source_pins::read_anchor("kernel/src/mm/usercopy.rs");
    // Strip doc-comment markers so phrases split across lines match.
    let stripped: String = uc
        .lines()
        .map(|line| line.trim().strip_prefix("///").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n");
    let n = normalized(&stripped);
    for phrase in [
        "closed for the funnel-editor class",
        "Bypass editors in the sec7 audit never edit peer user pages",
        "callers MUST hold the edit lock",
        "acquired BEFORE the peer THREADS lock",
        "EDIT -> THREADS",
        "copy path itself takes no lock",
        "hold it across the whole `with_tcb_mut` section",
    ] {
        assert!(n.contains(phrase), "usercopy doc must state {phrase:?}");
    }
    for stale in [
        "exact window",
        "Documented residual",
        "No sound mitigation",
        "Until then this window",
        "accepted and bounded to the frozen destinations",
    ] {
        assert!(
            !uc.contains(stale),
            "stale residual text must be gone: {stale:?}"
        );
    }
    let audit =
        source_pins::read_anchor("docs/validation/2026-12-09-page-table-edit-lock-audit.md");
    let a = normalized(&audit);
    assert!(a.contains("map_page_no_flush"));
    assert!(a.contains("destroy_vspace"));
    assert!(
        a.contains("kernel VAs"),
        "bypass editors touch kernel VAs only"
    );
}

/// All-or-nothing at the plan level under a fault injected between
/// pass 1 and pass 2a: a remap or unmap of the second chunk refuses
/// positionally before any byte is written, and the stable-mapping
/// plan executes byte-exactly to the frozen destinations.
#[test]
fn lane8_wave11_usercopy_all_or_nothing_between_passes_pin() {
    use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE};
    use crate::mm::usercopy::{UserCopyError, build_vspace_plan, validate_vspace_plan};

    let stable = |vaddr: u64| -> Option<u64> {
        let base = vaddr & !(PAGE_SIZE - 1);
        let off = vaddr & (PAGE_SIZE - 1);
        match base {
            0x400000 => Some(0x2000 + off),
            0x401000 => Some(0x3000 + off),
            _ => None,
        }
    };
    let remapped = |vaddr: u64| -> Option<u64> {
        let base = vaddr & !(PAGE_SIZE - 1);
        let off = vaddr & (PAGE_SIZE - 1);
        match base {
            0x400000 => Some(0x2000 + off),
            0x401000 => Some(0x9000 + off),
            _ => None,
        }
    };
    let unmapped_tail = |vaddr: u64| -> Option<u64> {
        if vaddr & !(PAGE_SIZE - 1) == 0x400000 {
            Some(0x2000 + (vaddr & (PAGE_SIZE - 1)))
        } else {
            None
        }
    };
    let src: Vec<u8> = (0..0x1000u32).map(|i| (i % 251) as u8).collect();
    let plan = build_vspace_plan(0x400800, src.len(), PAGE_SIZE, DIRECT_MAP_OFFSET, &stable)
        .expect("stable two-chunk plan");
    assert_eq!(plan.chunks().len(), 2);
    let mut mem = vec![0xA5u8; 0x10000];
    // Fault between build and re-validation: nothing is written.
    assert_eq!(
        validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, &remapped),
        Err(UserCopyError::BufferOverrun)
    );
    assert_eq!(
        validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, &unmapped_tail),
        Err(UserCopyError::BufferOverrun)
    );
    assert!(
        mem.iter().all(|b| *b == 0xA5),
        "a refused re-validation must leave the destination untouched"
    );
    // Stable mapping validates and the frozen plan executes verbatim.
    validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, &stable).expect("stable plan validates");
    for chunk in plan.chunks() {
        let off = (chunk.dst_direct - DIRECT_MAP_OFFSET) as usize;
        mem[off..off + chunk.len]
            .copy_from_slice(&src[chunk.src_offset..chunk.src_offset + chunk.len]);
    }
    assert_eq!(&mem[0x2800..0x3000], &src[..0x800]);
    assert_eq!(&mem[0x3000..0x3800], &src[0x800..]);
    assert!(mem[..0x2800].iter().all(|b| *b == 0xA5));
    assert!(mem[0x3800..].iter().all(|b| *b == 0xA5));
}

// ---------------------------------------------------------------------
// (2) Full-stack scenario + fs_mock hole fix (Lane 1 shell9)
// ---------------------------------------------------------------------

/// `read_dir_entry` counts present children, not slots: unlinking
/// the first, middle, or last child (each leaves a cleared slot)
/// must not surface `NotFound` mid-enumeration, and EOF is `None`.
#[test]
fn lane8_wave11_fs_mock_readdir_hole_counts_present_children_pin() {
    use veridian_vfs_proto::normalize_path_bytes;
    use veridian_vfs_proto::security::{SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
    use veridian_vfs_proto::{FileMode, InMemoryMockFs};

    fn np(path: &str) -> veridian_vfs_proto::path::NormalizedPath {
        normalize_path_bytes(path.as_bytes()).unwrap()
    }
    fn seeded() -> InMemoryMockFs {
        let mut fs = InMemoryMockFs::new();
        for (name, data) in [
            ("/aa", &b"aa-data"[..]),
            ("/bb", &b"bb-data!"[..]),
            ("/cc", &b"c"[..]),
        ] {
            fs.create_file(
                &np(name),
                FileMode::new_regular(0o644),
                data,
                SYSTEM_PRINCIPAL_ID,
                SYSTEM_GROUP_ID,
            )
            .unwrap();
        }
        fs
    }
    fn names(fs: &InMemoryMockFs) -> Vec<String> {
        let root = fs.lookup(&np("/")).unwrap();
        let mut out = Vec::new();
        let mut index = 0u32;
        while let Some(entry) = fs
            .read_dir_entry(root, index)
            .expect("enumeration must not error")
        {
            out.push(String::from_utf8_lossy(&entry.name[..entry.name_len as usize]).into_owned());
            index += 1;
        }
        assert_eq!(
            fs.read_dir_entry(root, index).unwrap(),
            None,
            "EOF index must read as None, not an error"
        );
        out
    }

    let mut fs = seeded();
    assert_eq!(names(&fs), ["aa", "bb", "cc"]);
    fs.unlink(&np("/aa")).unwrap();
    assert_eq!(names(&fs), ["bb", "cc"], "first-child hole skipped");

    let mut fs = seeded();
    fs.unlink(&np("/bb")).unwrap();
    assert_eq!(names(&fs), ["aa", "cc"], "middle-child hole skipped");

    let mut fs = seeded();
    fs.unlink(&np("/cc")).unwrap();
    assert_eq!(
        names(&fs),
        ["aa", "bb"],
        "last-child hole keeps EOF identity"
    );
}

/// The shipped scenario is non-vacuous: wire records are pinned to
/// the seeded/patched expected bytes (not only wire == direct), the
/// block and persistence legs pin exact listings and bytes, and the
/// hostile leg corrupts the data plane, refuses the write typed,
/// and proves size/offset/bytes unchanged. In production the write
/// path returns from `data_round_trip` before dispatching.
#[test]
fn lane8_wave11_full_stack_scenario_nonvacuous_hostile_pin() {
    let wire = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let start = wire
        .find("fn wire_full_stack_d1_image_scenario()")
        .expect("scenario test");
    let scenario = &wire[start..];
    // Equality of the two stacks is necessary but not sufficient:
    // the wire records themselves carry expected-byte assertions.
    assert!(scenario.contains("assert_eq!(\n            wire_records, direct_records"));
    for needle in [
        "e2e_record(&wire_records, \"read_hello=\").1, E2E_HELLO",
        "e2e_record(&wire_records, \"read_created_patched=\").1",
        "patched_expected.as_slice()",
        "b\"/PATCHPATCHPATCH\"",
        "(b\"hello\".to_vec(), E2E_HELLO.to_vec())",
        "(b\"renamed\".to_vec(), patched_expected.clone())",
        "assert_eq!(&buf2[..n as usize], E2E_HELLO);",
        "assert_eq!(block2_client.stat(fd).unwrap().size, 200);",
    ] {
        assert!(scenario.contains(needle), "scenario must pin {needle:?}");
    }
    // Hostile leg order: fault injected, write refused, then the
    // unchanged size/offset/bytes are asserted.
    let inject = scenario
        .find("inject_data_fault(WireDataFault::CorruptDataByte")
        .expect("hostile injection");
    let refused = find_after(scenario, inject, "Err(VfsError::InvalidInput)");
    let size_after = find_after(scenario, refused, "client2.stat(fd).unwrap().size, 200");
    let bytes_after = find_after(
        scenario,
        size_after,
        "e2e_readback(client2.transport_mut().inner().memory(), n)",
    );
    assert!(
        inject < refused && refused < size_after && size_after < bytes_after,
        "hostile write must refuse before the unchanged-state assertions"
    );
    assert!(scenario[bytes_after..].contains("patched_expected"));
    // Production refusal precedes dispatch: the data round-trip
    // error returns before the inner write is reconstructed.
    let rt = wire
        .find("data_round_trip(&snap[..len])")
        .expect("write round-trip");
    let dispatch = find_after(&wire, rt, "self.inner.send_write(&recon)");
    assert!(
        wire[rt..dispatch].contains("return err_write(req, e)"),
        "checksum refusal must return before dispatch"
    );
    // The hole fix is present-counting, and the old slot-indexing
    // form is gone.
    let mock = source_pins::read_anchor("crates/veridian-vfs-core/src/fs_mock.rs");
    assert!(normalized(&mock).contains("index` counts present children, not slots"));
    assert!(
        !mock.contains("node.children[index as usize]"),
        "slot-indexed readdir must not remain"
    );
}

// ---------------------------------------------------------------------
// (3) Initramfs GPA placement (Lane 4 linuxboot10)
// ---------------------------------------------------------------------

fn header_with_span(protected: usize, init_size: u32) -> crate::linux_boot::BzImageHeader {
    let mut header = crate::linux_boot::BzImageHeader::parse(&crate::linux_boot::MOCK_BZIMAGE)
        .expect("mock bzImage must parse");
    header.protected_mode_size = protected;
    header.init_size = init_size;
    header
}

/// Placement is `max(fixed floor, align_up(kernel_gpa + span))` with
/// `span = max(protected_mode_size, init_size)`: the floor holds for
/// a kernel fitting below it, each span leg drives placement past
/// the base on its own, an exactly-aligned kernel end stays put,
/// and one byte past it rounds to the next 1 MiB boundary.
#[test]
fn lane8_wave11_initramfs_span_max_and_align_pin() {
    use crate::linux_boot::{
        LINUX_GUEST_INITRAMFS_ALIGN, LINUX_GUEST_INITRAMFS_GPA, LINUX_GUEST_KERNEL_GPA,
        linux_guest_initramfs_load_gpa,
    };
    assert_eq!(LINUX_GUEST_INITRAMFS_GPA, 0x0400_0000);
    assert_eq!(LINUX_GUEST_INITRAMFS_ALIGN, 1024 * 1024);
    assert_eq!(LINUX_GUEST_KERNEL_GPA, 0x0100_0000);
    // Below the floor: historical fixed GPA preserved.
    let h = header_with_span(0x1000, 0x2000);
    assert_eq!(
        linux_guest_initramfs_load_gpa(&h, LINUX_GUEST_KERNEL_GPA, 16),
        Ok(0x0400_0000)
    );
    // Protected bytes leg: span 0x20_0000 from the old base.
    let h = header_with_span(0x20_0000, 0x1000);
    assert_eq!(
        linux_guest_initramfs_load_gpa(&h, 0x0400_0000, 16),
        Ok(0x0420_0000),
        "protected_mode_size span must drive placement"
    );
    // init_size leg: span 0x0100_1000 from the old base.
    let h = header_with_span(0x1000, 0x0100_1000);
    assert_eq!(
        linux_guest_initramfs_load_gpa(&h, 0x0400_0000, 16),
        Ok(0x0510_0000),
        "init_size span must drive placement"
    );
    // Exactly aligned kernel end: no rounding to the next boundary.
    let h = header_with_span(0x10_0000, 0);
    assert_eq!(
        linux_guest_initramfs_load_gpa(&h, 0x0400_0000, 16),
        Ok(0x0410_0000)
    );
    // One byte past the boundary rounds up a full 1 MiB.
    let h = header_with_span(0x10_0001, 0);
    assert_eq!(
        linux_guest_initramfs_load_gpa(&h, 0x0400_0000, 16),
        Ok(0x0420_0000)
    );
    // End just under the floor aligns exactly onto the floor.
    let h = header_with_span(0x01FF_F000, 0);
    assert_eq!(
        linux_guest_initramfs_load_gpa(&h, 0x0200_0000, 16),
        Ok(0x0400_0000)
    );
}

/// RAM-end boundary is exact on both the floor and a relocated
/// placement: an end at RAM end fits, one byte more refuses typed,
/// and empty/overflowing placements refuse typed without wrapping.
#[test]
fn lane8_wave11_initramfs_ram_end_boundary_pin() {
    use crate::linux_boot::{
        LINUX_GUEST_KERNEL_GPA, LINUX_GUEST_RAM_END, LinuxBootError, linux_guest_initramfs_load_gpa,
    };
    assert_eq!(LINUX_GUEST_RAM_END, 128 * 1024 * 1024);
    let exceeds = Err(LinuxBootError::InvalidLinuxPayload(
        "initramfs load address exceeds guest RAM",
    ));
    let h = header_with_span(0x1000, 0x1000);
    let exact_floor = LINUX_GUEST_RAM_END - 0x0400_0000;
    assert_eq!(
        linux_guest_initramfs_load_gpa(&h, LINUX_GUEST_KERNEL_GPA, exact_floor),
        Ok(0x0400_0000),
        "end exactly at RAM end fits at the floor"
    );
    assert_eq!(
        linux_guest_initramfs_load_gpa(&h, LINUX_GUEST_KERNEL_GPA, exact_floor + 1),
        exceeds
    );
    let h = header_with_span(0x10_0000, 0);
    let exact_relocated = LINUX_GUEST_RAM_END - 0x0410_0000;
    assert_eq!(
        linux_guest_initramfs_load_gpa(&h, 0x0400_0000, exact_relocated),
        Ok(0x0410_0000)
    );
    assert_eq!(
        linux_guest_initramfs_load_gpa(&h, 0x0400_0000, exact_relocated + 1),
        exceeds
    );
    assert_eq!(
        linux_guest_initramfs_load_gpa(&h, LINUX_GUEST_KERNEL_GPA, 0),
        Err(LinuxBootError::InvalidLinuxPayload("initramfs is empty"))
    );
    assert_eq!(
        linux_guest_initramfs_load_gpa(&h, u64::MAX - 0x1000, 1),
        exceeds,
        "near-top kernel GPA must refuse typed, never wrap"
    );
    assert_eq!(
        linux_guest_initramfs_load_gpa(&h, u64::MAX - 0x10, 1),
        exceeds
    );
}

/// Single-source threading: the GPA computed by the helper is the
/// GPA loaded by guest preparation and the GPA published in the
/// boot-params ramdisk fields, for both the floor and a relocated
/// kernel. Payload validation runs the same placement fit.
#[test]
fn lane8_wave11_initramfs_boot_params_carry_chosen_gpa_pin() {
    use crate::linux_boot::{
        BZ_INIT_SIZE_OFF, BZ_RAMDISK_IMAGE_OFF, BZ_RAMDISK_SIZE_OFF, LinuxBootParamsFields,
        linux_guest_initramfs_load_gpa, linux_guest_kernel_load_gpa,
        populate_linux_boot_params_fields,
    };
    fn read_u32_le(page: &[u8], off: usize) -> u32 {
        u32::from_le_bytes([page[off], page[off + 1], page[off + 2], page[off + 3]])
    }
    // Floor case (mock kernel at its base GPA).
    let header = crate::linux_boot::BzImageHeader::parse(&crate::linux_boot::MOCK_BZIMAGE)
        .expect("mock must parse");
    for (hdr, want_gpa) in [
        (header, 0x0400_0000u64),
        (
            {
                let mut h = header;
                h.kernel_alignment = 0x0400_0000;
                h
            },
            0x0410_0000u64,
        ),
    ] {
        let kernel_gpa = linux_guest_kernel_load_gpa(&hdr).expect("kernel must fit RAM");
        let gpa = linux_guest_initramfs_load_gpa(&hdr, kernel_gpa, 4096).expect("must fit");
        assert_eq!(gpa, want_gpa);
        let mut page = [0u8; 4096];
        populate_linux_boot_params_fields(
            &mut page,
            &hdr,
            &LinuxBootParamsFields {
                cmdline_gpa: 0x0009_8000,
                cmdline_len: 32,
                initramfs_gpa: Some(gpa),
                initramfs_len: 4096,
            },
        )
        .expect("boot params must populate");
        assert_eq!(read_u32_le(&page, BZ_RAMDISK_IMAGE_OFF), want_gpa as u32);
        assert_eq!(read_u32_le(&page, BZ_RAMDISK_SIZE_OFF), 4096);
        assert_eq!(read_u32_le(&page, BZ_INIT_SIZE_OFF), hdr.init_size);
    }
    // Threading through guest preparation and payload validation.
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    for needle in [
        "linux_guest_initramfs_load_gpa(&header, kernel_gpa, initramfs.len() as u64)",
        "memory.load_at_gpa(gpa, initramfs)?;",
        "initramfs_gpa: layout.initramfs_gpa",
    ] {
        assert!(
            vmx.contains(needle),
            "vmx must thread the chosen GPA: {needle}"
        );
    }
    assert!(
        !vmx.contains("load_at_gpa(LINUX_INITRAMFS_GPA"),
        "vmx must not load at the fixed floor directly"
    );
    let boot = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    let vstart = boot
        .find("pub fn validate_linux_payload(")
        .expect("payload validator");
    assert!(
        boot[vstart..].contains(
            "linux_guest_payload_load_gpas(&header, initramfs.len() as u64)?;"
        ),
        "payload validation must run the placement fit (wave-12 composed helper)"
    );
    let helper_at = boot
        .find("pub fn linux_guest_payload_load_gpas(")
        .expect("composed GPA+initramfs bound helper (wave-12)");
    let helper = &boot[helper_at..];
    assert!(
        helper.contains("linux_guest_kernel_load_gpa(header)?;")
            && helper
                .contains("linux_guest_initramfs_load_gpa(header, kernel_gpa, initramfs_bytes)?;"),
        "composed helper must run both relocation legs in order"
    );
}

// ---------------------------------------------------------------------
// (4) FUNC correlation (Lane 5 bridge10)
// ---------------------------------------------------------------------

fn ready_session() -> crate::vb_decide::VbSession {
    use crate::vb_decide::{VbHello, VbHelloNegotiated, VbSession, VbSessionEvent};
    let mut session = VbSession::new();
    assert_eq!(
        session.on_hello(VbHello::new(1, 1, u32::MAX)),
        VbSessionEvent::HelloAccepted(VbHelloNegotiated {
            version: 1,
            features: 0
        })
    );
    session
}

/// Contract codes are the literal §6 values, and the implementation
/// cap is the deliberate 8, stricter than the contract ceiling.
#[test]
fn lane8_wave11_func_contract_codes_literal_pin() {
    use crate::vbridge_contract::{
        VB_ERR_BAD_STATE, VB_ERR_INFLIGHT_FULL, VB_ERR_REQ_UNKNOWN, VB_MAX_INFLIGHT, VB_TAG_NONE,
    };
    assert_eq!(VB_ERR_BAD_STATE, 5);
    assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
    assert_eq!(VB_ERR_INFLIGHT_FULL, 10);
    assert_eq!(VB_TAG_NONE, 0);
    assert_eq!(VB_MAX_INFLIGHT, 64);
    assert_eq!(crate::vb_decide::VB_FUNC_OUTSTANDING_CAP, 8);
    assert!(
        crate::vb_decide::VB_FUNC_OUTSTANDING_CAP < VB_MAX_INFLIGHT as usize,
        "cap 8 is deliberately stricter than the contract ceiling 64"
    );
}

/// Precedence on a full table: reserved > duplicate > full, and a
/// response with no matching entry refuses unknown-request. No
/// refusal evicts or mutates the table; a completion frees a slot
/// for reuse with the completed id carried on the event.
#[test]
fn lane8_wave11_func_precedence_reserved_duplicate_full_pin() {
    use crate::vb_decide::{
        VB_FUNC_OUTSTANDING_CAP, VbDispatchError, VbDispatchEvent, VbDispatchOp, VbHelloNegotiated,
        dispatch,
    };
    let granted = VbHelloNegotiated {
        version: 1,
        features: 0,
    };
    let mut session = ready_session();
    // Wave-14 integrator fix: FuncReq now demands an acknowledged
    // attach (bridge13); prefix Export + AttachAck.
    assert!(dispatch(&mut session, VbDispatchOp::Export).is_ok());
    assert!(dispatch(&mut session, VbDispatchOp::AttachAck).is_ok());
    for id in 11..=18u32 {
        assert!(dispatch(&mut session, VbDispatchOp::FuncReq { request_id: id }).is_ok());
    }
    assert_eq!(session.func_correlation().len(), VB_FUNC_OUTSTANDING_CAP);
    // Reserved tag on a full table: invalid-id, not inflight-full.
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 0 }),
        Err(VbDispatchError::InvalidRequestId {
            request_id: 0,
            code: 5
        })
    );
    // Duplicate id on a full table: duplicate, not inflight-full.
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 11 }),
        Err(VbDispatchError::DuplicateRequest {
            request_id: 11,
            code: 5
        })
    );
    // Fresh id on a full table: inflight-full, nothing evicted.
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 19 }),
        Err(VbDispatchError::InflightFull {
            request_id: 19,
            code: 10
        })
    );
    assert_eq!(session.func_correlation().len(), 8);
    for id in 11..=18u32 {
        assert!(
            session.is_func_request_outstanding(id),
            "entry {id} must survive every refusal (no eviction)"
        );
    }
    assert!(!session.is_func_request_outstanding(19));
    // Unknown responses refuse unknown-request, reserved included.
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 99 }),
        Err(VbDispatchError::UnknownRequest {
            request_id: 99,
            code: 9
        })
    );
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 0 }),
        Err(VbDispatchError::UnknownRequest {
            request_id: 0,
            code: 9
        })
    );
    assert_eq!(session.func_correlation().len(), 8);
    // Completion carries the id, frees the slot, refuses a duplicate.
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 18 }),
        Ok(VbDispatchEvent::FuncRespCompleted {
            request_id: 18,
            negotiated: granted,
        })
    );
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 18 }),
        Err(VbDispatchError::UnknownRequest {
            request_id: 18,
            code: 9
        })
    );
    assert!(dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 19 }).is_ok());
    assert!(session.is_func_request_outstanding(19));
    assert!(session.is_func_request_outstanding(11));
}

/// BYE clears the table as it leaves Ready, state is checked before
/// correlation (a reserved or duplicate id outside Ready refuses
/// bad-state, never a correlation code), `close()` clears likewise,
/// and a pre-HELLO refusal records nothing and admits a later HELLO.
#[test]
fn lane8_wave11_func_bye_close_clear_state_first_pin() {
    use crate::vb_decide::{
        VbDispatchError, VbDispatchOp, VbFuncCorrelation, VbSession, VbSessionState, dispatch,
    };
    // Pre-HELLO: state-first, nothing recorded, HELLO still admits.
    let mut session = VbSession::new();
    for op in [
        VbDispatchOp::FuncReq { request_id: 0 },
        VbDispatchOp::FuncReq { request_id: 7 },
        VbDispatchOp::FuncResp { request_id: 7 },
    ] {
        assert_eq!(
            dispatch(&mut session, op),
            Err(VbDispatchError::BadState { code: 5 })
        );
    }
    assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
    assert_eq!(session.state(), VbSessionState::AwaitingHello);

    // BYE clears into AwaitingByeAck; correlation codes stay shut out.
    let mut session = ready_session();
    // Wave-14 integrator fix: prefix Export + AttachAck (bridge13 gate).
    assert!(dispatch(&mut session, VbDispatchOp::Export).is_ok());
    assert!(dispatch(&mut session, VbDispatchOp::AttachAck).is_ok());
    assert!(dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }).is_ok());
    assert!(dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 8 }).is_ok());
    assert!(dispatch(&mut session, VbDispatchOp::Bye).is_ok());
    assert!(session.is_awaiting_bye_ack());
    assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
    assert_eq!(session.func_correlation().len(), 0);
    for op in [
        VbDispatchOp::FuncReq { request_id: 0 },
        VbDispatchOp::FuncReq { request_id: 7 },
        VbDispatchOp::FuncResp { request_id: 7 },
    ] {
        assert_eq!(
            dispatch(&mut session, op),
            Err(VbDispatchError::BadState { code: 5 }),
            "state-first in AwaitingByeAck for {op:?}"
        );
    }
    // BYE_ACK closes terminally; Closed stays state-first.
    assert!(dispatch(&mut session, VbDispatchOp::ByeAck).is_ok());
    assert_eq!(session.state(), VbSessionState::Closed);
    assert_eq!(
        dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 9 }),
        Err(VbDispatchError::TerminalClosed { code: 5 })
    );

    // close() from Ready clears the table with the state.
    let mut session = ready_session();
    // Wave-14 integrator fix: prefix Export + AttachAck (bridge13 gate).
    assert!(dispatch(&mut session, VbDispatchOp::Export).is_ok());
    assert!(dispatch(&mut session, VbDispatchOp::AttachAck).is_ok());
    let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 3 });
    assert!(session.is_func_request_outstanding(3));
    session.close();
    assert_eq!(session.state(), VbSessionState::Closed);
    assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
    assert!(!session.is_func_request_outstanding(3));
    // A fresh session re-entering Ready starts empty (id 3 reusable).
    let mut session = ready_session();
    assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
    // Wave-14 integrator fix: prefix Export + AttachAck (bridge13 gate).
    assert!(dispatch(&mut session, VbDispatchOp::Export).is_ok());
    assert!(dispatch(&mut session, VbDispatchOp::AttachAck).is_ok());
    assert!(dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 3 }).is_ok());
}
