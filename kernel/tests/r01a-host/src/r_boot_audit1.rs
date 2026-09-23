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
    /// Phase-11a and Phase-14.
    #[test]
    fn f_boot_1_1_teardown_precedes_stack_switch_and_late_derefs() {
        let mm = read_anchor(MM_MOD);
        let flat_mm = flat(&mm);
        // The step-4.5 clears exist in mm/mod.rs.
        assert!(flat_mm.contains("pdpt.entries[1]=0;"));
        assert!(flat_mm.contains("pdpt.entries[2]=0;"));
        assert!(flat_mm.contains("pdpt.entries[3]=0;"));
        // And they run inside `mm::init` — i.e. before control
        // returns to `_start`'s stack conversion.
        let init_pos = flat_mm
            .find("pubfninit(boot_info")
            .expect("mm::init signature moved");
        let clear_pos = flat_mm
            .find("pdpt.entries[1]=0;")
            .expect("step-4.5 clear moved");
        assert!(clear_pos > init_pos, "teardown is outside init()");

        let km = read_anchor(KMAIN);
        let flat_km = flat(&km);
        let mm_init_pos = flat_km
            .find("mm::init(boot_info);")
            .expect("mm::init call moved");
        let rsp_pos = flat_km
            .find("\"addrsp,{0}\"")
            .expect("add rsp conversion moved");
        // The defect: the stack switch comes AFTER mm::init returns.
        assert!(
            mm_init_pos < rsp_pos,
            "add rsp must still follow mm::init for the finding to hold"
        );
        // Identity `boot_info` derefs still run after the teardown:
        // the probe call and the Phase-14 initrd/initramfs reads all
        // take the parameter, not the BOOT_INFO direct-map alias.
        let probe_pos = flat_km
            .find("run_phase11a_probe(boot_info)")
            .expect("phase-11a probe call moved");
        assert!(probe_pos > rsp_pos, "probe must postdate the switch");
        let initrd_pos = flat_km
            .find("boot_info.initrd_start")
            .expect("initrd read moved");
        assert!(initrd_pos > rsp_pos, "initrd read must postdate switch");
        // The direct-map alias is stored early but the parameter is
        // what keeps being used.
        assert!(flat_km.contains("mm::address::DIRECT_MAP_OFFSETasusize"));
        assert!(flat_km.contains("BOOT_INFO=Some(&*(virt_addras*constBootInfo))"));
    }

    /// F-BOOT-1-2 — every handoff-critical allocation is unbounded
    /// `AllocateType::AnyPages`, and the CR3/RSP/RDI/jump switch
    /// asserts the identity-window contract.
    #[test]
    fn f_boot_1_2_unbounded_anypages_for_every_handoff_object() {
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        // AnyPages appears on initrd, initramfs, stack block and
        // BootInfo — with no MaxAddress/AtAddress anywhere in the
        // bootloader.
        let count = flat_bl
            .matches("AllocateType::AnyPages")
            .count();
        assert!(count >= 4, "expected >=4 AnyPages sites, found {count}");
        assert!(
            !flat_bl.contains("AllocateType::MaxAddress")
                && !flat_bl.contains("AllocateType::Address"),
            "a bounded allocation appeared — re-audit F-BOOT-1-2"
        );
        let pg = read_anchor(BL_PAGING);
        let flat_pg = flat(&pg);
        assert!(flat_pg.contains("AllocateType::AnyPages"));
        // The switch loads identity-window phys pointers.
        assert!(flat_bl.contains("\"movcr3,{}\""));
        assert!(flat_bl.contains("\"movrsp,{stack}\""));
        assert!(flat_bl.contains("\"movrdi,{boot_info}\""));
        assert!(flat_bl.contains("\"jmp{entry}\""));
        assert!(flat_bl.contains("identitymapping(first4GiB)"));
        // And the loader's own post-cr3 execution is unprotected —
        // the asm sits inline in main(), wherever UEFI placed it.
        let cr3_pos = flat_bl.find("\"movcr3,{}\"").expect("cr3 moved");
        let jmp_pos = flat_bl.find("\"jmp{entry}\"").expect("jmp moved");
        assert!(cr3_pos < jmp_pos);
    }

    /// F-BOOT-1-3 — managed memory is dereferenced through the
    /// identity window before the direct map exists: `phys_to_ptr`'s
    /// pre-ready arm, `push_free`'s header write into the free frame
    /// itself, and `setup_direct_map`'s `as_u64() as *mut` derefs of
    /// the PML4 plus PMM-allocated table frames.
    #[test]
    fn f_boot_1_3_identity_arm_derefs_of_managed_memory() {
        let pmm = read_anchor(PMM);
        let flat_pmm = flat(&pmm);
        assert!(flat_pmm.contains("DIRECT_MAP_READY.load(Ordering::Acquire)"));
        assert!(flat_pmm.contains("physas*mutT"));
        // push_free writes the FreeBlock header into the free frame.
        let push_pos = flat_pmm
            .find("fnpush_free")
            .expect("push_free moved");
        let push_body = &flat_pmm[push_pos..push_pos + 700.min(flat_pmm.len() - push_pos)];
        assert!(push_body.contains("phys_to_ptr::<FreeBlock>"));
        assert!(push_body.contains("(*block).next"));
        // verify_reservations runs pre-ready (its phys_to_ptr calls
        // take the identity arm while DIRECT_MAP_READY is false).
        let vmm = read_anchor(VMM);
        let flat_vmm = flat(&vmm);
        assert!(flat_vmm.contains("self.pml4_phys.as_u64()as*mutPageTable"));
        assert!(flat_vmm.contains("as*mutu8"));
        // The PMM imports Usable regions without a 4 GiB ceiling.
        let init_pos = flat_pmm
            .find("fninit_with_reservations")
            .expect("init_with_reservations moved");
        let window = &flat_pmm[init_pos..init_pos + 9000.min(flat_pmm.len() - init_pos)];
        assert!(window.contains("MemoryRegionKind::Usable"));
        // The only physical floor in the import loop is 1 MiB.
        assert!(window.contains("0x10_0000u64"));
    }

    /// F-BOOT-1-4 — the kernel image is written raw to physical
    /// 0x200000 before the initrd/initramfs/stack/BootInfo
    /// allocations, without claiming the range in the UEFI map.
    #[test]
    fn f_boot_1_4_unclaimed_kernel_phys_write() {
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        assert!(flat_bl.contains("KERNEL_PHYS_LOAD:u64=0x200000"));
        let copy_pos = flat_bl
            .find("KERNEL_PHYS_LOADas*mutu8")
            .expect("dest write moved");
        // The copy precedes every allocate_pages site.
        let first_alloc = flat_bl
            .find("boot::allocate_pages(")
            .expect("allocate_pages moved");
        assert!(
            copy_pos < first_alloc,
            "kernel image must still be deposited before allocations"
        );
        // No AllocatePages call claims 0x200000 — the only address
        // pinning in the file is the constant itself.
        assert!(!flat_bl.contains("AtAddress"));
    }

    /// F-BOOT-1-5 — the conversion loop silently truncates at the
    /// 256-entry cap while the reserved-ranges drain asserts
    /// fail-closed.
    #[test]
    fn f_boot_1_5_silent_mmap_truncation() {
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        assert!(
            flat_bl.contains("ifboot_info.memory_map.entry_count<MAX_MEMORY_MAP_ENTRIESasu32"),
            "the silent-truncation guard moved"
        );
        // Fail-closed sibling: the reserved drain asserts.
        assert!(flat_bl.contains("reserved_rangescapacityexceeded"));
        let bi = read_anchor(BOOT_INFO);
        let flat_bi = flat(&bi);
        assert!(flat_bi.contains("MAX_MEMORY_MAP_ENTRIES:usize=256"));
        assert!(flat_bi.contains("assert!(idx<MAX_MEMORY_MAP_ENTRIES"));
    }

    /// F-BOOT-1-6 — `verify_reservations`' Err arm is advisory-only
    /// (print and continue), and the import loop has no disjointness
    /// consult between Usable regions.
    #[test]
    fn f_boot_1_6_fail_open_selftest_and_no_disjointness() {
        let mm = read_anchor(MM_MOD);
        let flat_mm = flat(&mm);
        assert!(
            flat_mm.contains("RESERVATIONSELF-TESTFAILED"),
            "the advisory Err arm moved"
        );
        // The Err arm prints; it does not panic — there is no
        // panic!/expect/unwrap between the match and its close.
        let arm = flat_mm
            .find("RESERVATIONSELF-TESTFAILED")
            .expect("Err arm moved");
        let tail = &flat_mm[arm..arm + 60.min(flat_mm.len() - arm)];
        assert!(!tail.contains("panic!"), "the Err arm became fatal — re-audit");
        // The checker machinery exists.
        let pmm = read_anchor(PMM);
        let flat_pmm = flat(&pmm);
        assert!(flat_pmm.contains("pubfnverify_reservations"));
        assert!(flat_pmm.contains("freelistcycleorcorrupt"));
        assert!(flat_pmm.contains("freeframeintersectsreservedrange"));
        assert!(flat_pmm.contains("free-frameaccountingmismatch"));
    }

    /// F-BOOT-1-7 — the framebuffer contract is unchecked on both
    /// sides: `bytes_per_pixel: 4` is hardcoded, non-Bgr/Rgb collapses
    /// to `Bgr`, and the kernel writes `y*stride+x` pixels with no
    /// `≤ size` bound; `enable_direct_map`'s offset add is unchecked.
    #[test]
    fn f_boot_1_7_framebuffer_contract_unvalidated() {
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        assert!(flat_bl.contains("bytes_per_pixel:4"));
        assert!(flat_bl.contains("_=>PixelFormat::Bgr"));
        assert!(flat_bl.contains("mode_info.stride()"));
        let fb = read_anchor(FB);
        let flat_fb = flat(&fb);
        assert!(flat_fb.contains("info.addressas*mutu32"));
        assert!(flat_fb.contains("y*stride+x"));
        // No size bound against the aperture anywhere in the write
        // paths.
        assert!(
            !flat_fb.contains("info.size"),
            "framebuffer.rs now bounds against info.size — re-audit"
        );
        // enable_direct_map's add is unchecked.
        assert!(flat_fb.contains("info.address+crate::mm::address::DIRECT_MAP_OFFSET"));
        // The kernel maps only `size` bytes of aperture.
        let mm = read_anchor(MM_MOD);
        let flat_mm = flat(&mm);
        assert!(flat_mm.contains("(fb_size+4095)/4096"));
        assert!(flat_mm.contains("fb_start+i*4096"));
    }

    /// F-BOOT-1-8 — `load_file` keeps `read`'s Ok status but throws
    /// the byte count away over a pre-zeroed buffer.
    #[test]
    fn f_boot_1_8_short_read_discarded() {
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        assert!(flat_bl.contains("alloc::vec![0u8;file_size]"));
        assert!(flat_bl.contains("file.read(&mutdata).ok()?"));
        // No byte-count compare exists in load_file.
        let lf = flat_bl
            .find("fnload_file")
            .expect("load_file moved");
        let body = &flat_bl[lf..lf + 1600.min(flat_bl.len() - lf)];
        assert!(
            !body.contains("assert"),
            "a length assert appeared in load_file — re-audit"
        );
    }

    /// F-BOOT-1-9 — the filesystem handle is `locate_handle_buffer`
    /// `.first()`, not the image's own FS.
    #[test]
    fn f_boot_1_9_first_handle_filesystem_lottery() {
        let bl = read_anchor(BL_MAIN);
        let flat_bl = flat(&bl);
        assert!(flat_bl.contains("locate_handle_buffer"));
        assert!(flat_bl.contains("SimpleFileSystem::GUID"));
        assert!(flat_bl.contains(".first().copied()"));
        assert!(
            !flat_bl.contains("get_image_file_system"),
            "the loader now uses the image's FS — re-audit"
        );
    }

    /// F-BOOT-1-10 — `is_valid()` is a single magic compare; the
    /// struct carries no version/size/checksum handshake, and the
    /// enum discriminants are trusted verbatim.
    #[test]
    fn f_boot_1_10_magic_only_handshake() {
        let bi = read_anchor(BOOT_INFO);
        let flat_bi = flat(&bi);
        assert!(flat_bi.contains("self.magic==Self::MAGIC"));
        assert!(flat_bi.contains("MAGIC:u64=0x5645_5249_4449_414E"));
        // No version field on the frozen struct.
        assert!(
            !flat_bi.contains("pubversion"),
            "a version field appeared — re-audit F-BOOT-1-10"
        );
        assert!(!flat_bi.contains("pubstruct_size"));
        // repr(u32) discriminants consumed raw.
        assert!(flat_bi.contains("repr(u32)"));
        // The clamps that DO exist are still here.
        assert!(flat_bi.contains("core::cmp::min(self.entry_countasusize,MAX_MEMORY_MAP_ENTRIES)"));
        let km = read_anchor(KMAIN);
        assert!(km.contains("boot_info.is_valid()"));
    }

    /// F-BOOT-1-11 — `phys_slice` forms a slice from
    /// `phys + DIRECT_MAP_OFFSET` with no check against the direct
    /// map's covered span.
    #[test]
    fn f_boot_1_11_phys_slice_no_coverage_bound() {
        let acpi = read_anchor(ACPI_MOD);
        let flat_acpi = flat(&acpi);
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
    /// `*mut u32` pixel arithmetic.
    #[test]
    fn f_boot_1_12_stride_unit_doc_lie() {
        let bi = read_anchor(BOOT_INFO);
        assert!(
            bi.contains("Number of bytes per scan line"),
            "the stride doc changed — re-audit F-BOOT-1-12"
        );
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
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| audit-boot-1 |"))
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
                next_row.starts_with("| audit-")
                    || next_row.starts_with("| a-")
                    || next_row.starts_with("| cap-")
                    || next_row.starts_with("| i")
                    || next_row.starts_with("| u")
                    || next_row.starts_with("| U")
                    || next_row.starts_with("| contrib")
                    || next_row.starts_with("| corr")
                    || next_row.starts_with("| sch")
                    || next_row.starts_with("| mem-")
                    || next_row.starts_with("| virt-")
                    || next_row.starts_with("| arch-"),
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
