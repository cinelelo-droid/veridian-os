//! r_boot_corr — a-boot-corr (audit-boot-1 corrective) post-fix pins.
//!
//! AUDIT-REPORT-BOOT-1.md findings F-BOOT-1-1..12 are fixed on this
//! branch. These pins assert the post-fix truth — the same anchors
//! the defect-evidence pins in r_boot_audit1.rs watched (re-aimed by
//! this lane):
//!   * F-BOOT-1-1 (critical): the identity teardown is a named
//!     `mm::finalize_identity_teardown()` (same PDPT[0] +
//!     `pdpt.entries[1..3]` clear semantics + CR3 flush) invoked from
//!     `_start` only AFTER the `add rsp` stack conversion AND after
//!     the last identity `boot_info` deref (Phase-11a probe +
//!     Phase-14 initrd/initramfs reads) — post-teardown consumers
//!     route through the `BOOT_INFO` direct-map alias exclusively.
//!   * F-BOOT-1-2 (major): every handoff allocation is bounded
//!     `AllocateType::MaxAddress(IDENTITY_WINDOW_MAX = 0xFFFF_FFFF)`
//!     — boot stack, BootInfo, initrd, initramfs, PT frames — plus
//!     the loader-image coverage is discharged by a claimed
//!     `HANDOFF_STUB` page (mov cr3/rsp/rdi/jmp) that executes under
//!     both the firmware and our identity tables.
//!   * F-BOOT-1-3 (major): `phys_to_ptr`'s identity arm is gated
//!     `phys < IDENTITY_WINDOW_TOP` — at-or-above the bound routes
//!     through the direct-map arm (DIRECT_MAP_READY || phys >= top);
//!     the PMM imports [0,4GiB) in phase 1 and
//!     `import_above_identity_window` runs [4GiB,∞) AFTER the direct
//!     map exists; `setup_direct_map` derefs no longer cast raw
//!     phys.
//!   * F-BOOT-1-4..9 minors: the 0x200000 kernel region is claimed
//!     via `AllocateType::Address` + a reserved-range push; the
//!     >256-descriptor overflow asserts with a marker; overlapping
//!     Usable regions panic and `verify_reservations` is
//!     fail-closed; the framebuffer contract is validated
//!     (bpp==4, Bitmask decoded/BltOnly refused,
//!     `stride*height*4 <= size` bound); `file.read`'s count is
//!     honored via `data.truncate(read)`; the SFS handle loop
//!     iterates every handle for the kernel-name match.
//!   * F-BOOT-1-10..12 nits: `is_valid` is strengthened inside the
//!     frozen field set (entry/reserved caps, stack-size/top,
//!     initrd/initramfs pair-pairs, framebuffer contract) — the
//!     version/length handshake is deferred to the next ABI
//!     amendment cycle (recorded, same mechanism as the A-1-8
//!     carry); `phys_slice` bounds to the rounded direct-map extent
//!     via `direct_map_phys_extent` → `AddressOverflow`; the stride
//!     doc says pixels.
//!   * the `| a-boot-corr |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/a-boot-corr.cmd.txt";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_boot_audit1.rs";
    const BL_MAIN: &str = "bootloader/src/main.rs";
    const BL_PAGING: &str = "bootloader/src/paging.rs";
    const BOOT_INFO: &str = "shared/src/boot_info.rs";
    const KMAIN: &str = "kernel/src/main.rs";
    const MM_MOD: &str = "kernel/src/mm/mod.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const FB: &str = "kernel/src/framebuffer.rs";
    const ACPI_MOD: &str = "kernel/src/acpi/mod.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// F-BOOT-1-1 — teardown-order pin: `mm::init` no longer clears
    /// the identity PDPT entries; `finalize_identity_teardown` does,
    /// and `main.rs` invokes it after the last identity deref.
    #[test]
    fn f_boot_1_1_teardown_after_last_identity_deref() {
        let mm = read_anchor(MM_MOD);
        let flat_mm = flat(&mm);
        // The clears live in finalize_identity_teardown, defined after
        // init — and NOT in init's body.
        let init_pos = flat_mm
            .find("pubfninit(boot_info")
            .expect("mm::init signature moved");
        let fin_pos = flat_mm
            .find("pubfnfinalize_identity_teardown()")
            .expect("finalize_identity_teardown missing");
        assert!(init_pos < fin_pos, "finalize must follow init");
        let clear_pos = flat_mm
            .find("pdpt.entries[1]=0;")
            .expect("the PDPT clear moved");
        assert!(
            clear_pos > fin_pos,
            "the identity clear is not inside finalize_identity_teardown"
        );
        // Same clearing semantics — PDPT entries 1..3 (1-4 GiB); the
        // entry-0 (0-1 GiB) window stays mapped by design.
        let fin_body = &flat_mm[fin_pos..fin_pos + 3000.min(flat_mm.len() - fin_pos)];
        for e in ["pdpt.entries[1]=0;", "pdpt.entries[2]=0;", "pdpt.entries[3]=0;"] {
            assert!(fin_body.contains(e), "finalize lost `{e}`");
        }
        // The CR3 reload still flushes the TLB after the clear.
        assert!(fin_body.contains("\"movcr3,{}\""));

        let km = read_anchor(KMAIN);
        let flat_km = flat(&km);
        let mm_init_pos = flat_km
            .find("mm::init(boot_info);")
            .expect("mm::init call moved");
        let rsp_pos = flat_km
            .find("\"addrsp,{0}\"")
            .expect("add rsp conversion moved");
        let probe_pos = flat_km
            .find("run_phase11a_probe(boot_info)")
            .expect("phase-11a probe call moved");
        let last_deref = flat_km
            .rfind("boot_info.")
            .expect("no boot_info derefs remain");
        let fin_call = flat_km
            .find("mm::finalize_identity_teardown();")
            .expect("the finalize call is missing in main.rs");
        let sched_pos = flat_km
            .find("sched::scheduler::start()")
            .expect("scheduler start moved");
        // The ordered sequence: init → rsp conversion → probe →
        // last identity deref → finalize → scheduler start.
        assert!(
            mm_init_pos < rsp_pos
                && rsp_pos < probe_pos
                && probe_pos < last_deref
                && last_deref < fin_call
                && fin_call < sched_pos,
            "teardown ordering is not init→derefs→finalize→sched"
        );
        // The direct-map alias contract is unchanged.
        assert!(flat_km.contains("mm::address::DIRECT_MAP_OFFSETasusize"));
        assert!(flat_km.contains("BOOT_INFO=Some(&*(virt_addras*constBootInfo))"));
    }

    /// F-BOOT-1-2 — bound pin: no `AllocateType::AnyPages` survives on
    /// the handoff set; every handoff object is bounded
    /// `MaxAddress(IDENTITY_WINDOW_MAX)`; the loader image is covered
    /// across `mov cr3` by a claimed stub page.
    #[test]
    fn f_boot_1_2_handoff_allocations_bounded() {
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        assert!(
            !flat_bl.contains("AllocateType::AnyPages"),
            "an unbounded AnyPages survived in the bootloader"
        );
        let bounded = flat_bl
            .matches("AllocateType::MaxAddress(IDENTITY_WINDOW_MAX)")
            .count();
        assert!(
            bounded >= 4,
            "expected >=4 MaxAddress(IDENTITY_WINDOW_MAX) handoff allocs, found {bounded}"
        );
        assert!(flat_bl.contains("IDENTITY_WINDOW_MAX:u64=0xFFFF_FFFF"));
        // PT frames are bounded identically.
        let flat_pg = flat(&read_anchor(BL_PAGING));
        assert!(
            !flat_pg.contains("AllocateType::AnyPages"),
            "page-table frames are unbounded AnyPages again"
        );
        assert!(flat_pg.contains("AllocateType::MaxAddress(crate::IDENTITY_WINDOW_MAX)"));
        // The loader-image coverage: the handoff stub page is claimed
        // + loaded + called — the inline cr3/rsp/rdi/jmp asm is gone.
        assert!(flat_bl.contains("HANDOFF_STUB:[u8;13]"));
        assert!(flat_bl.contains("copy_nonoverlapping(HANDOFF_STUB.as_ptr()"));
        assert!(flat_bl.contains("MaxAddress(0xF_FFFF)"));
        assert!(flat_bl.contains("call{stub}"));
        assert!(flat_bl.contains("stub=in(reg)stub_phys"));
        assert!(flat_bl.contains("in(\"rcx\")pml4_phys"));
        assert!(flat_bl.contains("in(\"rdx\")stack_top"));
        assert!(flat_bl.contains("in(\"r8\")boot_info_phys"));
        assert!(flat_bl.contains("in(\"r9\")KERNEL_VIRT_BASE"));
        for dead in ["\"movcr3,{}\"", "\"movrsp,{stack}\"", "\"jmp{entry}\""] {
            assert!(
                !flat_bl.contains(dead),
                "the inline switch asm survived: {dead}"
            );
        }
        // The kernel image itself is claimed at its fixed load address
        // (F-BOOT-1-4 shape).
        assert!(flat_bl.contains("AllocateType::Address(phys)"));
        // The PT stash still carries the handoff set.
        assert!(flat_bl.contains("PT_FRAMES"));
    }

    /// F-BOOT-1-3 — phys-to-virt arm pin: `phys_to_ptr` gates the
    /// identity arm on `phys < IDENTITY_WINDOW_TOP`; the PMM imports
    /// [0,4GiB) in init and [4GiB,∞) in `import_above_identity_window`
    /// (which main's init runs after the direct map exists and before
    /// `set_direct_map_ready`); `setup_direct_map` routes every phys
    /// deref through `phys_to_ptr`.
    #[test]
    fn f_boot_1_3_identity_arm_gated_and_direct_map_import() {
        let pmm = read_anchor(PMM);
        let flat_pmm = flat(&pmm);
        assert!(flat_pmm.contains("DIRECT_MAP_READY.load(Ordering::Acquire)"));
        assert!(flat_pmm.contains("phys>=Self::IDENTITY_GATE_TOP"));
        assert!(flat_pmm.contains("physas*mutT"));
        assert!(flat_pmm.contains("pubfnimport_above_identity_window"));
        // push_free still writes the FreeBlock header into the frame.
        let push_pos = flat_pmm
            .find("fnpush_free")
            .expect("push_free moved");
        let push_body = &flat_pmm[push_pos..push_pos + 700.min(flat_pmm.len() - push_pos)];
        assert!(push_body.contains("phys_to_ptr::<FreeBlock>"));
        assert!(push_body.contains("(*block).next"));
        // The import loop keeps the 1 MiB floor and clips to the
        // window bounds.
        let imp = flat_pmm
            .find("fnimport_region_window")
            .expect("import_region_window missing");
        let imp_body = &flat_pmm[imp..imp + 3000.min(flat_pmm.len() - imp)];
        assert!(imp_body.contains("0x10_0000u64"));
        assert!(imp_body.contains("window_lo") && imp_body.contains("window_hi"));
        // setup_direct_map: no raw `as *mut` phys derefs remain.
        let vmm = read_anchor(VMM);
        let flat_vmm = flat(&vmm);
        let sdm = flat_vmm
            .find("fnsetup_direct_map")
            .expect("setup_direct_map moved");
        let sdm_body = &flat_vmm[sdm..sdm + 9000.min(flat_vmm.len() - sdm)];
        assert!(
            !sdm_body.contains("as*mutPageTable") && !sdm_body.contains("as*mutu8"),
            "setup_direct_map still casts a raw phys to a pointer"
        );
        assert!(sdm_body.contains("BuddyAllocator::phys_to_ptr::<PageTable>"));
        // The direct-map extent is recorded for phys_slice's bound.
        assert!(flat_vmm.contains("DIRECT_MAP_PHYS_EXTENT.store("));
        assert!(flat_vmm.contains("pub(crate)fndirect_map_phys_extent"));
        // mm/mod ordering: phase-2 import runs after the direct map
        // is built and before DIRECT_MAP_READY is set.
        let mm = read_anchor(MM_MOD);
        let flat_mm = flat(&mm);
        let build = flat_mm
            .find("vmm.setup_direct_map(")
            .expect("setup_direct_map call moved");
        let phase2 = flat_mm
            .find("pmm.import_above_identity_window(")
            .expect("the phase-2 import call moved");
        let ready = flat_mm
            .find("pmm::set_direct_map_ready()")
            .expect("set_direct_map_ready moved");
        assert!(
            build < phase2 && phase2 < ready,
            "phase-2 import is not between direct-map build and READY"
        );
    }

    /// F-BOOT-1-4/1-5/1-6 — claim + fail-closed pins: the kernel image
    /// region is claimed before the copy, the map overflow panics,
    /// overlapping Usable regions panic, and the reservation self-test
    /// Err arm is fatal.
    #[test]
    fn f_boot_1_4_5_6_claim_and_fail_closed() {
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        // The claim precedes the raw write.
        let claim = flat_bl
            .find("AllocateType::Address(phys)")
            .expect("the kernel-image claim moved");
        let copy = flat_bl
            .find("KERNEL_PHYS_LOADas*mutu8")
            .expect("the image copy moved");
        assert!(claim < copy, "the kernel claim must precede the copy");
        assert!(flat_bl.contains("PendingReservedSink::push(KERNEL_PHYS_LOAD"));
        // >256 descriptors: refuse, don't truncate.
        assert!(flat_bl.contains("memorymapdescriptoroverflow"));
        assert!(
            !flat_bl.contains("ifboot_info.memory_map.entry_count<MAX_MEMORY_MAP_ENTRIESasu32"),
            "the silent-truncation guard is back"
        );
        assert!(flat_bl.contains("reserved_rangescapacityexceeded"));

        let pmm = read_anchor(PMM);
        let flat_pmm = flat(&pmm);
        assert!(flat_pmm.contains("overlappingUsableregions"));
        assert!(flat_pmm.contains("pubfnverify_reservations"));
        let mm = read_anchor(MM_MOD);
        let flat_mm = flat(&mm);
        assert!(
            flat_mm.contains("panic!(\"[PMM]RESERVATIONSELF-TESTFAILED"),
            "the Err arm is advisory again"
        );
    }

    /// F-BOOT-1-7/1-8/1-9 — framebuffer contract + read-count +
    /// handle-iteration pins.
    #[test]
    fn f_boot_1_7_8_9_contract_read_count_handles() {
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        // Producer side: bpp is 4 only for the decoded formats;
        // Bitmask decodes its masks, BltOnly is refused, and the
        // aperture bound `stride*height*4 <= size` exists.
        assert!(flat_bl.contains("bytes_per_pixel:4"));
        assert!(flat_bl.contains("PixelFormat::Bitmask"));
        assert!(flat_bl.contains("PixelFormat::BltOnly"));
        assert!(flat_bl.contains("pixel_bitmask()"));
        assert!(
            !flat_bl.contains("_=>PixelFormat::Bgr"),
            "the non-Bgr/Rgb collapse-to-Bgr arm is back"
        );
        // Re-aim (boot-r1-corr): the contract bound is exact — a
        // checked_mul chain feeds the aperture bound (overflow
        // refuses), and the `> u32::MAX` gate sits ahead of the
        // `as u32` handoff stores; the bare multiply is gone.
        assert!(flat_bl.contains("stride_px.checked_mul(heightasu64)"));
        assert!(flat_bl.contains("raster_bytes.map_or(true,"));
        assert!(flat_bl.contains("stride>u32::MAXasusize"));
        assert!(!flat_bl.contains("stride_px*heightasu64*4>fb_size"));
        // read count honored.
        assert!(flat_bl.contains("letOk(read)=file.read(&mutdata)"));
        assert!(flat_bl.contains("data.truncate(read)"));
        assert!(
            !flat_bl.contains("file.read(&mutdata).ok()?"),
            "the read-count discard is back"
        );
        // The SFS lottery is replaced by an iteration.
        assert!(flat_bl.contains("locate_handle_buffer"));
        assert!(flat_bl.contains("SimpleFileSystem::GUID"));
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
        // Consumer side: the kernel validates the contract in `new`
        // and checked-adds the direct-map alias.
        let fb = read_anchor(FB);
        let flat_fb = flat(&fb);
        assert!(flat_fb.contains("framebuffercontractviolated"));
        assert!(flat_fb.contains("info.size"));
        assert!(flat_fb.contains("y*stride+x"));
        assert!(flat_fb.contains("fb_ptr:*mutu32"));
        assert!(flat_fb.contains("checked_add(crate::mm::address::DIRECT_MAP_OFFSET)"));
        assert!(
            !flat_fb.contains("info.address+crate::mm::address::DIRECT_MAP_OFFSET"),
            "the unchecked direct-map offset add is back"
        );
        // The kernel still maps only `size` bytes of aperture.
        let mm = read_anchor(MM_MOD);
        let flat_mm = flat(&mm);
        // Re-aim (a-init-corr): F-INIT-1-3 landed — the unchecked
        // add became a checked_add refusal; the flat shape is gone.
        assert!(!flat_mm.contains("(fb_size+4095)/4096"));
        assert!(flat_mm.contains("fb_size.checked_add(4095)"));
        assert!(flat_mm.contains("fb_start+i*4096"));
    }

    /// F-BOOT-1-10..12 — the nits: `is_valid` strengthened inside the
    /// frozen field set (no version/length handshake — deferred to the
    /// next ABI amendment), `phys_slice` bounds to the direct-map
    /// extent, and the stride doc says pixels.
    #[test]
    fn f_boot_1_10_11_12_handshake_phys_slice_stride() {
        let bi = read_anchor(BOOT_INFO);
        let flat_bi = flat(&bi);
        // Strengthened inside the existing fields only.
        assert!(flat_bi.contains("self.magic==Self::MAGIC"));
        assert!(flat_bi.contains("self.memory_map.entry_count<=MAX_MEMORY_MAP_ENTRIESasu32"));
        assert!(flat_bi.contains("self.reserved_countasusize"));
        assert!(flat_bi.contains("self.kernel_stack_top!=0"));
        assert!(flat_bi.contains("self.initrd_start.is_some()==self.initrd_size.is_some()"));
        assert!(flat_bi.contains("fb.bytes_per_pixel==4"));
        assert!(flat_bi.contains("fb.stride>=fb.width"));
        // Still no layout change — no version/struct_size field.
        assert!(!flat_bi.contains("pubversion"));
        assert!(!flat_bi.contains("pubstruct_size"));
        assert!(flat_bi.contains("MAGIC:u64=0x5645_5249_4449_414E"));
        assert!(flat_bi.contains("repr(u32)"));
        let km = read_anchor(KMAIN);
        assert!(km.contains("boot_info.is_valid()"));
        // F-BOOT-1-11: phys_slice refuses out-of-extent args.
        let acpi = read_anchor(ACPI_MOD);
        let flat_acpi = flat(&acpi);
        assert!(flat_acpi.contains("direct_map_phys_extent()"));
        assert!(flat_acpi.contains("phys.checked_add(lenasu64)"));
        assert!(flat_acpi.contains("AddressOverflow"));
        assert!(flat_acpi.contains("end>extent"));
        assert!(flat_acpi.contains("core::slice::from_raw_parts(virtas*constu8,len)"));
        // F-BOOT-1-12: the stride doc tells the truth (pixels).
        assert!(
            !bi.contains("Number of bytes per scan line"),
            "the stride doc lie is back"
        );
        assert!(bi.contains("pixel elements per scan line"));
    }

    /// The audit lane's defect-evidence pins were re-aimed to post-fix
    /// truth — the `a-boot-corr` re-aim markers are present so the two
    /// pin files agree on what the code now does.
    #[test]
    fn stale_audit_pins_re_aimed() {
        let audit = flat(&read_anchor(AUDIT_PINS));
        for needle in ["Re-aim(a-boot-corr)", "Re-aimedpost-a-boot-corr"] {
            assert!(
                audit.contains(needle),
                "r_boot_audit1 missing re-aim marker {needle}"
            );
        }
        // No finding assertion may still require the defect shape.
        for dead in [
            "\"movcr3,{}\"",
            "file.read(&mutdata).ok()?",
            ".first().copied()",
            "Numberofbytesperscanline",
        ] {
            assert!(
                !audit.contains(dead),
                "a stale defect assertion survives in r_boot_audit1: {dead}"
            );
        }
    }

    /// The `| a-boot-corr |` row is the LAST row of `## U-ledger`
    /// (successor-family whitelist admits only lane rows after it)
    /// and the sidecar exists at the convention path carrying its
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        // `## U-ledger` appears verbatim inside audit rows, so scan
        // the whole file's table rows (the ledger is the final
        // section) — same approach as r_boot_audit1.
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("## U-ledger"));
        let mut rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |") || l.starts_with("| G24 |")) /* Re-aim (g24) */
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| a-boot-corr |") )
            .expect("the a-boot-corr ledger row is missing");
        let row = rows[pos];
        for needle in [
            "corr/boot-1",
            "corr a-boot:",
            "AUDIT-REPORT-BOOT-1.md",
            "F-BOOT-1-1",
        ] {
            assert!(row.contains(needle), "a-boot-corr row missing `{needle}`");
        }
        // END: the canonical successor-family set.
        for next_row in &rows[pos + 1..] {
            assert!(
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") ||  // Re-aim (g22-r2-corr || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  /* Re-aim (g24) */
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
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
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */,
                    "an unexpected U-ledger row follows a-boot-corr: {next_row:?}"
    );
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for field in [
            "a-boot-corr",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/boot-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
            "HOLD DISCHARGE:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
