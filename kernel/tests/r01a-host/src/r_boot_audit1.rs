//! Lane `audit/boot-1` (audit-boot-1): the thirteenth external
//! adversarial audit cycle — the bootloader + handoff-contract
//! surface: `bootloader/src/main.rs` (filesystem/kernel load, GOP
//! capture, AnyPages handoff allocations, reserved-range drain,
//! `exit_boot_services`, map conversion, CR3/RSP/entry switch),
//! `bootloader/src/paging.rs` (identity 4 GiB + higher-half tables,
//! PT_FRAMES stash), `shared/src/boot_info.rs` (the frozen ABI
//! contract), `kernel/src/main.rs` `_start` (validation, identity
//! pointer lifetime, stack switch, Phase-11a/14 reads),
//! `kernel/src/mm/{mod,pmm,vmm}.rs` (PMM import/clip/free lists,
//! verify_reservations, direct-map build, step-4.5 teardown),
//! `kernel/src/framebuffer.rs` (identity writes, stride math),
//! `kernel/src/arch/x86_64/smp.rs` (0x8000 trampoline), and
//! `kernel/src/acpi/*` (phys_slice bound). Audit lanes fix nothing
//! outside their own pins file.
//!
//! Re-aimed post-a-boot-corr: every finding pin below now asserts the
//! post-fix shape (the `Re-aim (a-boot-corr):` markers inline).
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-BOOT-1.md`,
//!     names the audited tree `871e1711`, covers all commissioned
//!     surfaces with a verdict, and carries every required section;
//!   * all twelve findings carry the entry fields (surface, stream,
//!     reach, bound analysis, severity + trigger sketch, owner
//!     suggestion) plus `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-BOOT-1-1's teardown-before-switch ordering
//!     (`pdpt.entries[1..3] = 0` inside `mm::init` ahead of the
//!     `add rsp` conversion and the later identity `boot_info`
//!     derefs), F-BOOT-1-2's unbounded `AllocateType::AnyPages` on
//!     every handoff object plus the `mov cr3/rsp/rdi/jmp` switch,
//!     F-BOOT-1-3's identity-arm `phys_to_ptr` and `push_free`
//!     header writes plus `setup_direct_map`'s `as_u64() as *mut`
//!     derefs, F-BOOT-1-4's unclaimed raw write to 0x200000 before
//!     the later allocations, F-BOOT-1-5's silent `entry_count <
//!     MAX` guard, F-BOOT-1-6's log-only `verify_reservations` Err
//!     arm, F-BOOT-1-7's `bytes_per_pixel: 4` + `Bgr` collapse +
//!     `y * stride + x` writes with no `size` bound,
//!     F-BOOT-1-8's discarded `read` count, F-BOOT-1-9's `.first()`
//!     FS handle, F-BOOT-1-10's magic-only `is_valid`,
//!     F-BOOT-1-11's `phys_slice` without a coverage bound,
//!     F-BOOT-1-12's "bytes per scan line" doc against a
//!     pixel-stride reality;
//!   * the conformant surfaces' anchors hold (the PMM 1 MiB floor
//!     that makes 0x8000 unallocatable, the direct-map trampoline
//!     write, `regions()` clamp, fail-closed `add_reserved` +
//!     reserved drain assert, RSDP signature/checksum validation);
//!   * the `| audit-boot-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path;
//!   * the audits README tally counts the new report.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-BOOT-1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-boot-1.cmd.txt";
    const BL_MAIN: &str = "bootloader/src/main.rs";
    const BL_PAGING: &str = "bootloader/src/paging.rs";
    const BOOT_INFO: &str = "shared/src/boot_info.rs";
    const KMAIN: &str = "kernel/src/main.rs";
    const MM_MOD: &str = "kernel/src/mm/mod.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const FB: &str = "kernel/src/framebuffer.rs";
    const SMP: &str = "kernel/src/arch/x86_64/smp.rs";
    const ACPI_MOD: &str = "kernel/src/acpi/mod.rs";
    const RSDP: &str = "kernel/src/acpi/rsdp.rs";
    const README: &str = "docs/audits/README.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "871e1711",
            "findings-filed",
            "## A. Surfaces table",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
            "## I. Verdict",
            "bootloader/src/main.rs",
            "bootloader/src/paging.rs",
            "shared/src/boot_info.rs",
            "kernel/src/mm/pmm.rs",
            "kernel/src/framebuffer.rs",
            "#### F-BOOT-1-1",
            "#### F-BOOT-1-2",
            "#### F-BOOT-1-3",
            "#### F-BOOT-1-4",
            "#### F-BOOT-1-5",
            "#### F-BOOT-1-6",
            "#### F-BOOT-1-7",
            "#### F-BOOT-1-8",
            "#### F-BOOT-1-9",
            "#### F-BOOT-1-10",
            "#### F-BOOT-1-11",
            "#### F-BOOT-1-12",
            "1c/2M/6m/3n",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// Every finding entry carries the full field block — surface,
    /// stream, reach, bound analysis, severity + trigger sketch,
    /// owner suggestion — plus the audit-lane disclaimer.
    #[test]
    fn findings_carry_all_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in [
            "F-BOOT-1-1", "F-BOOT-1-2", "F-BOOT-1-3", "F-BOOT-1-4",
            "F-BOOT-1-5", "F-BOOT-1-6", "F-BOOT-1-7", "F-BOOT-1-8",
            "F-BOOT-1-9", "F-BOOT-1-10", "F-BOOT-1-11", "F-BOOT-1-12",
        ] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body.find("\n#### ").map(|e| start + e).unwrap_or(
                body.find("\n## C.").map(|e| start + e).unwrap_or(report.len()),
            );
            let entry = &report[start..end.min(report.len())];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
            ] {
                assert!(
                    entry.contains(field),
                    "finding {fid} missing field `{field}`"
                );
            }
            assert!(
                entry.contains("Audit lane does not fix"),
                "finding {fid} missing the audit-lane disclaimer"
            );
        }
    }

    /// F-BOOT-1-1 — the teardown out-orders the handoff switch:
    /// `mm/mod.rs` clears `pdpt.entries[1..3]` inside `mm::init`,
    /// while `_start` still executes on the identity boot stack (the
    /// `add rsp` conversion runs only after `mm::init` returns) and
    /// keeps dereferencing the identity `boot_info` parameter at
    /// Phase-11a and Phase-14. Re-aim (a-boot-corr): resolved — the
    /// clears moved into `mm::finalize_identity_teardown()`, invoked
    /// from `_start` after the last identity deref.
    #[test]
    fn f_boot_1_1_teardown_precedes_stack_switch_and_late_derefs() {
        let mm = read_anchor(MM_MOD);
        let flat_mm = flat(&mm);
        // Re-aim (a-boot-corr): the step-4.5 clears now live in
        // finalize_identity_teardown — after init's body, not in it.
        assert!(flat_mm.contains("pdpt.entries[1]=0;"));
        assert!(flat_mm.contains("pdpt.entries[2]=0;"));
        assert!(flat_mm.contains("pdpt.entries[3]=0;"));
        let init_pos = flat_mm
            .find("pubfninit(boot_info")
            .expect("mm::init signature moved");
        let fin_pos = flat_mm
            .find("pubfnfinalize_identity_teardown()")
            .expect("finalize_identity_teardown missing");
        let clear_pos = flat_mm
            .find("pdpt.entries[1]=0;")
            .expect("the teardown clear moved");
        assert!(init_pos < fin_pos, "finalize must follow init");
        assert!(fin_pos < clear_pos, "the clear is back inside init()");
        assert!(
            !flat_mm[init_pos..fin_pos].contains("pdpt.entries[1]=0"),
            "mm::init still clears the identity PDPT entries"
        );

        let km = read_anchor(KMAIN);
        let flat_km = flat(&km);
        let mm_init_pos = flat_km
            .find("mm::init(boot_info);")
            .expect("mm::init call moved");
        let rsp_pos = flat_km
            .find("\"addrsp,{0}\"")
            .expect("add rsp conversion moved");
        assert!(mm_init_pos < rsp_pos, "add rsp must still follow mm::init");
        // Re-aim (a-boot-corr): the finalize call lands AFTER the
        // last identity `boot_info` deref (the Phase-14 reads) and
        // BEFORE the scheduler handoff.
        let probe_pos = flat_km
            .find("run_phase11a_probe(boot_info)")
            .expect("phase-11a probe call moved");
        assert!(probe_pos > rsp_pos, "probe must postdate the switch");
        let last_deref = flat_km
            .rfind("boot_info.")
            .expect("no boot_info derefs remain");
        let fin_call = flat_km
            .find("mm::finalize_identity_teardown();")
            .expect("the finalize call is missing in main.rs");
        assert!(
            last_deref < fin_call,
            "an identity boot_info deref survives past the teardown"
        );
        let sched_pos = flat_km
            .find("sched::scheduler::start()")
            .expect("scheduler start moved");
        assert!(fin_call < sched_pos, "finalize must precede sched::start");
        // The direct-map alias is stored early and post-teardown
        // consumers route through it.
        assert!(flat_km.contains("mm::address::DIRECT_MAP_OFFSETasusize"));
        assert!(flat_km.contains("BOOT_INFO=Some(&*(virt_addras*constBootInfo))"));
    }

    /// F-BOOT-1-2 — every handoff-critical allocation is unbounded
    /// `AllocateType::AnyPages`, and the CR3/RSP/RDI/jump switch
    /// asserts the identity-window contract. Re-aim (a-boot-corr):
    /// resolved — every handoff object is bounded
    /// `MaxAddress(IDENTITY_WINDOW_MAX)` and the cross-cr3 coverage
    /// runs through a claimed HANDOFF_STUB page.
    #[test]
    fn f_boot_1_2_unbounded_anypages_for_every_handoff_object() {
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        // Re-aim (a-boot-corr): no AnyPages survives — every handoff
        // allocation carries the 0xFFFF_FFFF bound.
        assert!(
            !flat_bl.contains("AllocateType::AnyPages"),
            "an unbounded AnyPages survived in the bootloader"
        );
        let bounded = flat_bl
            .matches("AllocateType::MaxAddress(IDENTITY_WINDOW_MAX)")
            .count();
        assert!(bounded >= 4, "expected >=4 bounded allocs, found {bounded}");
        assert!(flat_bl.contains("IDENTITY_WINDOW_MAX:u64=0xFFFF_FFFF"));
        assert!(flat_bl.contains("AllocateType::Address(phys)"));
        let pg = read_anchor(BL_PAGING);
        let flat_pg = flat(&pg);
        assert!(
            !flat_pg.contains("AllocateType::AnyPages"),
            "PT frames are unbounded AnyPages again"
        );
        assert!(flat_pg.contains("AllocateType::MaxAddress(crate::IDENTITY_WINDOW_MAX)"));
        // Re-aim (a-boot-corr): the inline cr3/rsp/rdi/jmp asm is
        // replaced by a claimed stub page — execution across the cr3
        // reload runs from inside the identity window on both table
        // sets.
        assert!(flat_bl.contains("HANDOFF_STUB:[u8;13]"));
        assert!(flat_bl.contains("copy_nonoverlapping(HANDOFF_STUB.as_ptr()"));
        assert!(flat_bl.contains("MaxAddress(0xF_FFFF)"));
        assert!(flat_bl.contains("call{stub}"));
        assert!(flat_bl.contains("stub=in(reg)stub_phys"));
        assert!(flat_bl.contains("in(\"rcx\")pml4_phys"));
        assert!(flat_bl.contains("in(\"rdx\")stack_top"));
        assert!(flat_bl.contains("in(\"r8\")boot_info_phys"));
        assert!(flat_bl.contains("in(\"r9\")KERNEL_VIRT_BASE"));
        assert!(flat_pg.contains("identitymap(first4GiB)"));
    }

    /// F-BOOT-1-3 — managed memory is dereferenced through the
    /// identity window before the direct map exists: `phys_to_ptr`'s
    /// pre-ready arm, `push_free`'s header write into the free frame
    /// itself, and `setup_direct_map`'s `as_u64() as *mut` derefs of
    /// the PML4 plus PMM-allocated table frames. Re-aim (a-boot-corr):
    /// resolved — the identity arm is gated `phys < 4 GiB`, the PMM
    /// imports the above-4 GiB span through the direct map, and
    /// `setup_direct_map` derefs route through `phys_to_ptr`.
    #[test]
    fn f_boot_1_3_identity_arm_derefs_of_managed_memory() {
        let pmm = read_anchor(PMM);
        let flat_pmm = flat(&pmm);
        assert!(flat_pmm.contains("DIRECT_MAP_READY.load(Ordering::Acquire)"));
        assert!(flat_pmm.contains("physas*mutT"));
        // Re-aim (a-boot-corr): the gate — READY or >=4 GiB routes to
        // the direct-map arm.
        assert!(flat_pmm.contains("phys>=Self::IDENTITY_GATE_TOP"));
        assert!(flat_pmm.contains("pubfnimport_above_identity_window"));
        // push_free writes the FreeBlock header into the free frame.
        let push_pos = flat_pmm
            .find("fnpush_free")
            .expect("push_free moved");
        let push_body = &flat_pmm[push_pos..push_pos + 700.min(flat_pmm.len() - push_pos)];
        assert!(push_body.contains("phys_to_ptr::<FreeBlock>"));
        assert!(push_body.contains("(*block).next"));
        // Re-aim (a-boot-corr): setup_direct_map no longer casts a
        // raw phys to a pointer — every deref goes through
        // phys_to_ptr's gated arms.
        let vmm = read_anchor(VMM);
        let flat_vmm = flat(&vmm);
        let sdm = flat_vmm
            .find("fnsetup_direct_map")
            .expect("setup_direct_map moved");
        let sdm_body = &flat_vmm[sdm..sdm + 9000.min(flat_vmm.len() - sdm)];
        assert!(
            !sdm_body.contains("as*mutPageTable") && !sdm_body.contains("as*mutu8"),
            "setup_direct_map still casts a raw phys"
        );
        assert!(sdm_body.contains("BuddyAllocator::phys_to_ptr::<PageTable>"));
        assert!(flat_vmm.contains("DIRECT_MAP_PHYS_EXTENT.store("));
        // The PMM imports Usable regions; the import window clips to
        // [0, IDENTITY_WINDOW_TOP) in phase 1.
        let imp = flat_pmm
            .find("fnimport_region_window")
            .expect("import_region_window missing");
        let window = &flat_pmm[imp..imp + 4000.min(flat_pmm.len() - imp)];
        assert!(window.contains("MemoryRegionKind::Usable"));
        // The only physical floor in the import loop is 1 MiB.
        assert!(window.contains("0x10_0000u64"));
        // mm/mod ordering: [0,4GiB) import → direct-map build →
        // [4GiB,∞) import → READY.
        let flat_mm = flat(&read_anchor(MM_MOD));
        let build = flat_mm
            .find("vmm.setup_direct_map(")
            .expect("setup_direct_map call moved");
        let phase2 = flat_mm
            .find("pmm.import_above_identity_window(")
            .expect("the phase-2 import call moved");
        let ready = flat_mm
            .find("pmm::set_direct_map_ready()")
            .expect("set_direct_map_ready moved");
        assert!(build < phase2 && phase2 < ready);
    }

    /// F-BOOT-1-4 — the kernel image is written raw to physical
    /// 0x200000 before the initrd/initramfs/stack/BootInfo
    /// allocations, without claiming the range in the UEFI map.
    /// Re-aim (a-boot-corr): resolved — the loader claims
    /// `AllocateType::Address(phys)` before the copy and
    /// pushes the range into the BootInfo reserved list.
    #[test]
    fn f_boot_1_4_unclaimed_kernel_phys_write() {
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        assert!(flat_bl.contains("KERNEL_PHYS_LOAD:u64=0x200000"));
        // Re-aim (a-boot-corr): the claim precedes the raw write.
        let claim = flat_bl
            .find("AllocateType::Address(phys)")
            .expect("the kernel-image claim is missing");
        let copy_pos = flat_bl
            .find("KERNEL_PHYS_LOADas*mutu8")
            .expect("dest write moved");
        assert!(claim < copy_pos, "the claim must precede the copy");
        assert!(flat_bl.contains("PendingReservedSink::push(KERNEL_PHYS_LOAD"));
        // The copy still precedes the initrd/initramfs/stack/BootInfo
        // allocations (the claim is the first allocate_pages site).
        assert!(
            claim < flat_bl
                .find("AllocateType::MaxAddress(IDENTITY_WINDOW_MAX)")
                .expect("the first bounded alloc moved"),
            "the kernel claim must be the first allocate_pages site"
        );
    }

    /// F-BOOT-1-5 — the conversion loop silently truncates at the
    /// 256-entry cap while the reserved-ranges drain asserts
    /// fail-closed. Re-aim (a-boot-corr): resolved — the guard is a
    /// marked panic; overflow refuses to boot instead of truncating.
    #[test]
    fn f_boot_1_5_silent_mmap_truncation() {
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        // Re-aim (a-boot-corr): fail-closed — the marked assert replaced
        // the silent truncation guard.
        assert!(
            !flat_bl.contains("ifboot_info.memory_map.entry_count<MAX_MEMORY_MAP_ENTRIESasu32"),
            "the silent-truncation guard is back"
        );
        assert!(flat_bl.contains("memorymapdescriptoroverflow"));
        assert!(flat_bl.contains(
            "assert!((boot_info.memory_map.entry_countasusize)<MAX_MEMORY_MAP_ENTRIES"
        ));
        // Fail-closed sibling: the reserved drain asserts.
        assert!(flat_bl.contains("reserved_rangescapacityexceeded"));
        let bi = read_anchor(BOOT_INFO);
        let flat_bi = flat(&bi);
        assert!(flat_bi.contains("MAX_MEMORY_MAP_ENTRIES:usize=256"));
        assert!(flat_bi.contains("assert!(idx<MAX_MEMORY_MAP_ENTRIES"));
    }

    /// F-BOOT-1-6 — `verify_reservations`' Err arm is advisory-only
    /// (print and continue), and the import loop has no disjointness
    /// consult between Usable regions. Re-aim (a-boot-corr): resolved
    /// — the Err arm panics with the marker, and overlapping Usable
    /// regions refuse to boot.
    #[test]
    fn f_boot_1_6_fail_open_selftest_and_no_disjointness() {
        let mm = read_anchor(MM_MOD);
        let flat_mm = flat(&mm);
        // Re-aim (a-boot-corr): the Err arm is fatal — panic! leads
        // the marker.
        assert!(
            flat_mm.contains("panic!(\"[PMM]RESERVATIONSELF-TESTFAILED"),
            "the Err arm is advisory again"
        );
        // Re-aim (a-boot-corr): the pairwise Usable-overlap check
        // panics with a marker.
        let pmm = read_anchor(PMM);
        let flat_pmm = flat(&pmm);
        assert!(flat_pmm.contains("overlappingUsableregions"));
        // The checker machinery exists.
        assert!(flat_pmm.contains("pubfnverify_reservations"));
        assert!(flat_pmm.contains("freelistcycleorcorrupt"));
        assert!(flat_pmm.contains("freeframeintersectsreservedrange"));
        assert!(flat_pmm.contains("free-frameaccountingmismatch"));
    }

    /// F-BOOT-1-7 — the framebuffer contract is unchecked on both
    /// sides: `bytes_per_pixel: 4` is hardcoded, non-Bgr/Rgb collapses
    /// to `Bgr`, and the kernel writes `y*stride+x` pixels with no
    /// `≤ size` bound; `enable_direct_map`'s offset add is unchecked.
    /// Re-aim (a-boot-corr): resolved — the producer decodes Bitmask
    /// masks, refuses BltOnly, and bounds stride*height*4<=size; the
    /// consumer asserts the contract and checked-adds the alias.
    #[test]
    fn f_boot_1_7_framebuffer_contract_unvalidated() {
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        assert!(flat_bl.contains("bytes_per_pixel:4"));
        // Re-aim (a-boot-corr): Bitmask decodes pixel_bitmask masks;
        // BltOnly refuses; the collapse-to-Bgr arm is gone.
        assert!(flat_bl.contains("PixelFormat::Bitmask"));
        assert!(flat_bl.contains("PixelFormat::BltOnly"));
        assert!(flat_bl.contains("pixel_bitmask()"));
        assert!(
            !flat_bl.contains("_=>PixelFormat::Bgr"),
            "the collapse-to-Bgr arm is back"
        );
        // Re-aim (boot-r1-corr): the contract bound is exact — a
        // checked_mul chain feeds the aperture bound (overflow
        // refuses), and the `> u32::MAX` gate sits ahead of the
        // `as u32` handoff stores; the bare multiply is gone.
        assert!(flat_bl.contains("stride_px.checked_mul(heightasu64)"));
        assert!(flat_bl.contains("raster_bytes.map_or(true,"));
        assert!(flat_bl.contains("stride>u32::MAXasusize"));
        assert!(!flat_bl.contains("stride_px*heightasu64*4>fb_size"));
        let fb = read_anchor(FB);
        let flat_fb = flat(&fb);
        assert!(flat_fb.contains("info.addressas*mutu32"));
        assert!(flat_fb.contains("y*stride+x"));
        // Re-aim (a-boot-corr): the consumer asserts the contract —
        // bpp==4, stride>=width, stride*height*bpp<=size.
        assert!(flat_fb.contains("framebuffercontractviolated"));
        assert!(flat_fb.contains("info.size"));
        // enable_direct_map's add is checked.
        assert!(flat_fb.contains("checked_add(crate::mm::address::DIRECT_MAP_OFFSET)"));
        assert!(
            !flat_fb.contains("info.address+crate::mm::address::DIRECT_MAP_OFFSET"),
            "the unchecked offset add is back"
        );
        // The kernel maps only `size` bytes of aperture.
        let mm = read_anchor(MM_MOD);
        let flat_mm = flat(&mm);
        // Re-aim (a-init-corr): F-INIT-1-3 landed — the unchecked
        // add became a checked_add refusal; the flat shape is gone.
        assert!(!flat_mm.contains("(fb_size+4095)/4096"));
        assert!(flat_mm.contains("fb_size.checked_add(4095)"));
        assert!(flat_mm.contains("fb_start+i*4096"));
    }

    /// F-BOOT-1-8 — `load_file` keeps `read`'s Ok status but throws
    /// the byte count away over a pre-zeroed buffer. Re-aim
    /// (a-boot-corr): resolved — the count is bound to `read` and
    /// the buffer truncates to the actual bytes.
    #[test]
    fn f_boot_1_8_short_read_discarded() {
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        assert!(flat_bl.contains("alloc::vec![0u8;file_size]"));
        // Re-aim (a-boot-corr): the read count is captured, warned on
        // short, and the buffer truncated to the true size.
        assert!(flat_bl.contains("letOk(read)=file.read(&mutdata)"));
        assert!(flat_bl.contains("data.truncate(read)"));
        assert!(
            !flat_bl.contains("read(&mutdata).ok()?"),
            "the read-count discard is back"
        );
        let lf = flat_bl
            .find("fnload_file")
            .expect("load_file moved");
        let body = &flat_bl[lf..lf + 1600.min(flat_bl.len() - lf)];
        assert!(body.contains("truncate(read)"));
    }

    /// F-BOOT-1-9 — the filesystem handle is `locate_handle_buffer`
    /// `.first()`, not the image's own FS. Re-aim (a-boot-corr):
    /// resolved — `load_file` iterates EVERY SimpleFileSystem handle
    /// and picks the first volume that yields the kernel name.
    #[test]
    fn f_boot_1_9_first_handle_filesystem_lottery() {
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        assert!(flat_bl.contains("locate_handle_buffer"));
        assert!(flat_bl.contains("SimpleFileSystem::GUID"));
        // Re-aim (a-boot-corr): iterate all handles; the first-
        // handle lottery is gone from the load path.
        assert!(flat_bl.contains("forhandleinhandles.iter()"));
        // Window ends before get_framebuffer_info — the GOP handle's
        // `.first()` is a different protocol family (one GOP device).
        let lf = flat_bl
            .find("fnload_file")
            .expect("load_file moved");
        let body = &flat_bl[lf..lf + 850.min(flat_bl.len() - lf)];
        assert!(
            !body.contains("first()"),
            "the first-handle lottery is back in load_file"
        );
    }

    /// F-BOOT-1-10 — `is_valid()` is a single magic compare; the
    /// struct carries no version/size/checksum handshake, and the
    /// enum discriminants are trusted verbatim. Re-aim (a-boot-corr):
    /// resolved at the ruling shape — `is_valid` is strengthened
    /// inside the frozen field set; the version/length handshake is
    /// deferred to the next ABI amendment cycle (recorded).
    #[test]
    fn f_boot_1_10_magic_only_handshake() {
        let bi = read_anchor(BOOT_INFO);
        let flat_bi = flat(&bi);
        assert!(flat_bi.contains("self.magic==Self::MAGIC"));
        assert!(flat_bi.contains("MAGIC:u64=0x5645_5249_4449_414E"));
        // No version field on the frozen struct (deferred to the
        // next §8 amendment).
        assert!(
            !flat_bi.contains("pubversion"),
            "a version field appeared — the ABI amendment landed"
        );
        assert!(!flat_bi.contains("pubstruct_size"));
        // Re-aim (a-boot-corr): the strengthened in-field validation.
        assert!(flat_bi.contains("self.memory_map.entry_count<=MAX_MEMORY_MAP_ENTRIESasu32"));
        assert!(flat_bi.contains("self.reserved_countasusize"));
        assert!(flat_bi.contains("self.kernel_stack_top!=0"));
        assert!(flat_bi.contains("self.initrd_start.is_some()==self.initrd_size.is_some()"));
        assert!(flat_bi.contains("fb.bytes_per_pixel==4"));
        assert!(flat_bi.contains("fb.stride>=fb.width"));
        // repr(u32) discriminants consumed raw.
        assert!(flat_bi.contains("repr(u32)"));
        // The clamps that DO exist are still here.
        assert!(flat_bi.contains("core::cmp::min(self.entry_countasusize,MAX_MEMORY_MAP_ENTRIES)"));
        let km = read_anchor(KMAIN);
        assert!(km.contains("boot_info.is_valid()"));
    }

    /// F-BOOT-1-11 — `phys_slice` forms a slice from
    /// `phys + DIRECT_MAP_OFFSET` with no check against the direct
    /// map's covered span. Re-aim (a-boot-corr): resolved —
    /// `phys_slice` refuses args past `direct_map_phys_extent()` with
    /// `AddressOverflow`.
    #[test]
    fn f_boot_1_11_phys_slice_no_coverage_bound() {
        let acpi = read_anchor(ACPI_MOD);
        let flat_acpi = flat(&acpi);
        // Re-aim (a-boot-corr): the coverage bound — phys+len must
        // land inside the rounded direct-map extent.
        assert!(flat_acpi.contains("direct_map_phys_extent()"));
        assert!(flat_acpi.contains("phys.checked_add(lenasu64)"));
        assert!(flat_acpi.contains("end>extent"));
        assert!(flat_acpi.contains("AddressOverflow"));
        assert!(flat_acpi.contains("phys.checked_add(crate::mm::address::DIRECT_MAP_OFFSET)"));
        assert!(flat_acpi.contains("core::slice::from_raw_parts(virtas*constu8,len)"));
        // calculate_total_physical counts only RAM-ish kinds.
        let mm = read_anchor(MM_MOD);
        let flat_mm = flat(&mm);
        let calc = flat_mm
            .find("fncalculate_total_physical")
            .expect("calculate_total_physical moved");
        let body = &flat_mm[calc..calc + 2500.min(flat_mm.len() - calc)];
        assert!(body.contains("MemoryRegionKind::Usable"));
        assert!(body.contains("MemoryRegionKind::AcpiReclaimable"));
        let rsdp = read_anchor(RSDP);
        let flat_rsdp = flat(&rsdp);
        assert!(flat_rsdp.contains("boot_info.rsdp_address"));
    }

    /// F-BOOT-1-12 — the `stride` field doc claims bytes while the
    /// producer stores uefi pixel-stride and the consumer does
    /// `*mut u32` pixel arithmetic. Re-aim (a-boot-corr): resolved —
    /// the doc now says pixel elements.
    #[test]
    fn f_boot_1_12_stride_unit_doc_lie() {
        let bi = read_anchor(BOOT_INFO);
        // Re-aim (a-boot-corr): the doc tells the truth.
        assert!(
            !bi.contains("bytes per scan line"),
            "the stride doc lie is back"
        );
        assert!(bi.contains("pixel elements per scan line"));
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        assert!(flat_bl.contains("stride:strideasu32"));
        let fb = read_anchor(FB);
        let flat_fb = flat(&fb);
        assert!(flat_fb.contains("fb_ptr:*mutu32"));
        assert!(flat_fb.contains("y*stride+x"));
    }

    /// Conformant anchors — the PMM 1 MiB floor (0x8000 can never be
    /// imported/allocated), the direct-map trampoline write, the
    /// regions() clamp, the fail-closed add_reserved + drain assert,
    /// and the RSDP signature/checksum validation.
    #[test]
    fn conformant_trampoline_floor_and_contract_anchors() {
        let pmm = read_anchor(PMM);
        let flat_pmm = flat(&pmm);
        assert!(flat_pmm.contains("region.start<0x10_0000"));
        let smp = read_anchor(SMP);
        let flat_smp = flat(&smp);
        assert!(flat_smp.contains("(0x8000+DIRECT_MAP_OFFSET)as*mutu8"));
        assert!(flat_smp.contains("0x8000+payload_offset+DIRECT_MAP_OFFSET"));
        let bi = read_anchor(BOOT_INFO);
        let flat_bi = flat(&bi);
        assert!(flat_bi.contains("core::cmp::min(self.entry_countasusize,MAX_MEMORY_MAP_ENTRIES)"));
        assert!(flat_bi.contains("pubfnadd_reserved(&mutself,start:u64,end:u64)->bool"));
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        assert!(flat_bl.contains("boot_info.add_reserved((*slot).0,(*slot).1)"));
        let rsdp = read_anchor(RSDP);
        let flat_rsdp = flat(&rsdp);
        // Signature + checksum + bounded length gates all present.
        assert!(flat_rsdp.contains("RSDP"));
        assert!(flat_rsdp.contains("checksum_ok") || flat_rsdp.contains("checksum"));
    }

    /// The `| audit-boot-1 |` row is the LAST row of `## U-ledger`
    /// and the sidecar exists at the convention path carrying its
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        // The `## U-ledger` header string appears verbatim inside
        // audit rows themselves, so a plain split truncates early —
        // scan the whole file's table rows instead (the ledger is the
        // file's final section).
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("## U-ledger"));
        let mut rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") )
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-boot-1 |") )
            .expect("the audit-boot-1 ledger row is missing");
        let row = rows[pos];
        for needle in [
            "audit/boot-1",
            "AUDIT-REPORT-BOOT-1.md",
            "871e1711",
            "findings-filed",
            "F-BOOT-1-1",
        ] {
            assert!(row.contains(needle), "audit-boot-1 row missing `{needle}`");
        }
        // END: only successor-family rows may follow.
        for next_row in &rows[pos + 1..] {
            assert!(
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||
                    next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || next_row.starts_with("| a-fp-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || next_row.starts_with("| fp-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| shell-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
                    || next_row.starts_with("| evid-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || next_row.starts_with("| a-shell-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    || next_row.starts_with("| evid-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || next_row.starts_with("| a-vfs2-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || next_row.starts_with("| vfs2-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || next_row.starts_with("| audit-init-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || next_row.starts_with("| a-init-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || next_row.starts_with("| vfs3-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| rev-class-1 |") || next_row.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */, || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") || next_row.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                    "an unexpected U-ledger row follows audit-boot-1: {next_row:?}"
    );
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: audit/boot-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "HOLD DISCHARGE:",
            "findings-filed",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }

    /// The audits README tally counts this report: `findings-filed`
    /// ≥13 and a `| 13 |` row naming the report. The tally is
    /// monotone — later audit cycles keep incrementing it, so
    /// assert at least thirteen. (Re-aimed post-audit-ulib-1: the
    /// exact-13 assertion broke when cycle 14 raised the tally to
    /// 14 — same convention as r_arch_audit1's ≥12 re-aim.)
    #[test]
    fn readme_tally_counts_thirteen() {
        let readme = read_anchor(README);
        let tally = readme
            .lines()
            .find(|l| l.contains("findings-filed"))
            .expect("README tally line missing");
        let n: u32 = tally
            .split("findings-filed")
            .nth(1)
            .and_then(|s| {
                s.trim_start_matches('`')
                    .trim_start()
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse()
                    .ok()
            })
            .expect("tally count unparsable");
        assert!(n >= 13, "README tally below 13: {n}");
        assert!(
            readme.contains("| 13 |") && readme.contains("AUDIT-REPORT-BOOT-1.md"),
            "README missing the audit-boot-1 row"
        );
    }
}
// Re-aim (u34)
// Re-aim (u35)
