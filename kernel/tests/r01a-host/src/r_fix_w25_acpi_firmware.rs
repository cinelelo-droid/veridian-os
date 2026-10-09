//! KERNEL-FIX LANE -- `w25-fix-acpi-firmware` (branched off
//! `origin/wave1-integration` tip
//! `7c714b46edf1a925ffcc1c49d4bc59c0e38caca4`): heals the eight
//! findings of the `w25-audit-acpi-firmware` record lane (PR
//! #760, doc `docs/tracku/AUDIT_ACPI_FIRMWARE_W1.md`, ledger
//! rows F-ACPI-1..8 in `docs/tracku/AUDIT_FINDINGS.md`).
//!
//!   * F-ACPI-1 (m) -- every firmware-declared MMIO map path now
//!     consults one shared device-window gate,
//!     `mm::phys_window_is_device_mmio`: RAM-class overlap
//!     (Usable / BootloaderReclaimable / KernelAndModules /
//!     AcpiReclaimable / AcpiNvs / Framebuffer regions, whose
//!     coverage already subsumes the kernel image, stack, initrd,
//!     and bootloader reserved_ranges carved from them) refuses
//!     outright, and the window must then be covered by an Mmio
//!     or Reserved region or sit inside a well-known
//!     architectural device hole (i440fx `0xB000_0000..0xC000_0000`
//!     ECAM; q35-class `0xE000_0000..4GiB` carrying ECAM/LAPIC/
//!     IOAPIC/HPET/IOMMU windows). Unlisted whitespace refuses.
//!     Consumers: `map_hpet_mmio_pages` (HPET GAS + FADT
//!     SystemMemory PM-TMR via map_pm_mmio), `map_ecam_page`
//!     (MCFG base), `VtdRegs::extend_window` (DRHD register_base),
//!     `AmdRegs::map` (IVHD iommu_base -- the AMD path previously
//!     had no overlap check at all), and `map_domain_page`
//!     (defense-in-depth: a domain leaf must not translate an
//!     IOVA onto a device aperture).
//!   * F-ACPI-2 (n) -- `enumerate_root` gates each SDT entry phys
//!     through `phys_window_is_acpi_data`
//!     (AcpiReclaimable/AcpiNvs/Reserved containment) before
//!     `read_descriptor`; a refused phys skips the entry, it
//!     cannot sink the rest of the walk.
//!   * F-ACPI-3 (n) -- denial-carrying caps refuse instead of
//!     truncating: DMAR structures-list and RMRR-list overflow,
//!     and IVRS blocks-list and IVMD-list overflow, return the
//!     typed table error. Descriptive caps (DRHD/IVHD lists) keep
//!     warn+under-claim -- dropping a unit over-claims nothing.
//!   * F-ACPI-4 (n) -- `find_table` now serial-warns every
//!     same-signature duplicate with its phys before returning
//!     the first match; precedence is unchanged.
//!   * F-ACPI-5 (n) -- the TYPE_LOCAL_X2APIC arm refuses APIC id
//!     `u32::MAX` (the x2APIC not-present sentinel) with a new
//!     `MadtError::ReservedApicId` arm; the verbatim field line
//!     is kept.
//!   * F-ACPI-6 (n) -- `parse_ivmd` now bounds the window like a
//!     DMAR RMRR: nonzero length, `checked_add` limit, page
//!     alignment on both ends.
//!   * F-ACPI-7 (n) -- the DMAR fixed header's 10 reserved bytes
//!     and the IO_APIC entry's reserved byte `entry[3]` are
//!     examined with the same strictness the scope reserved
//!     bytes already got; nonzero refuses
//!     (`AcpiError::InvalidDmar` / `MadtError::ReservedByteNonzero`).
//!   * F-ACPI-8 (n) -- the `pm_tmr_len != 0 && pm_tmr_len != 4`
//!     accept-0 gate is gone: `pm_tmr_len != 4` refuses with
//!     `FadtError::InvalidPmTmrLen`, so a present PM_TMR_BLK with
//!     a declared width of zero can no longer freeze an
//!     inconsistent descriptor verbatim.
//!
//! The audit pin's `defect_acpi*_at_pin` asserts flip red on all
//! eight heals (each needle window now carries its healed-shape
//! token; the accept-0 literal is gone) -- expected-red by
//! design, the integrator re-aims at merge. Its
//! `defective_sites_verbatim_at_pin` anchors stay green by
//! design: every pinned literal (signatures, alignment gates,
//! cap-push expressions, `.find(|entry| entry.signature ==
//! signature)`, `if table_phys == 0`, the x2APIC field line)
//! is preserved verbatim. `lexical_spine_recount` and
//! `census_re_derived_at_pin_point` flip on the new code +
//! records surfaces. Foreign expected-red: `r_pci_audit1`'s A-5
//! pin asserts the healed `pm_tmr_len!=0&&pm_tmr_len!=4`
//! literal (the tolerant behavior it recorded as conformant).
//!
//! Evidence: `kernel/logs/fix-w25-acpi-firmware/` (own-pins log
//! + audit-module flip tail + gate receipts). Lane doc
//! `docs/tracku/FIX_W25_ACPI_FIRMWARE.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-acpi-firmware.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;

    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_acpi_firmware.rs";
    /// The lane's own records head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD.
    /// Filled by the freeze commit that follows the content
    /// commit (mega2 convention).
    const LANE_HEAD: &str = "a46eb587cc2f75ba39afbca0598af8e00650d5be";
    const BASE: &str = "88370ea46c05dcbcba2ef31a384f4bd24218de9f";
    const LANE: &str = "w25-fix-acpi-firmware";
    const MM_RS: &str = "kernel/src/mm/mod.rs";
    const ECAM_RS: &str = "kernel/src/pci/ecam.rs";
    const INTEL_VTD_RS: &str = "kernel/src/iommu/intel_vtd.rs";
    const AMD_VI_RS: &str = "kernel/src/iommu/amd_vi.rs";
    const SDT_RS: &str = "kernel/src/acpi/sdt.rs";
    const MOD_RS: &str = "kernel/src/acpi/mod.rs";
    const DMAR_RS: &str = "kernel/src/acpi/dmar.rs";
    const IVRS_RS: &str = "kernel/src/acpi/ivrs.rs";
    const MADT_RS: &str = "kernel/src/acpi/madt.rs";
    const FADT_RS: &str = "kernel/src/acpi/fadt.rs";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_acpi_firmware.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_ACPI_FIRMWARE.md";
    const AUDIT: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The granted production surfaces, in `git diff` lexical
    /// order -- the ACPI parser spine plus the four MMIO install
    /// paths and their shared gate in mm/mod.rs.
    const PROD: &[&str] = &[
        DMAR_RS,
        FADT_RS,
        IVRS_RS,
        MADT_RS,
        MOD_RS,
        SDT_RS,
        AMD_VI_RS,
        INTEL_VTD_RS,
        MM_RS,
        ECAM_RS,
    ];

    /// `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only BASE..LANE_HEAD -- <paths>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The raw text window: `n` chars starting at `find(anchor)`.
    fn window<'a>(text: &'a str, anchor: &str, n: usize) -> &'a str {
        let i = text
            .find(anchor)
            .unwrap_or_else(|| panic!("anchor missing: {anchor}"));
        &text[i..text.len().min(i + n)]
    }

    // === F-ACPI-1: firmware MMIO bases are memory-map gated at
    //     every install path through one shared helper.

    /// The shared gate exists with the RAM-class refuse set and
    /// the device-class cover/whitelist; the refuse pass runs
    /// before the cover pass (fail closed on overlapping maps).
    #[test]
    fn fix_acpi1_shared_device_window_gate() {
        let mm = read_anchor(MM_RS);
        for needle in [
            "pub fn phys_window_is_device_mmio(map: &MemoryMap, phys: u64, len: u64) -> bool",
            "WELL_KNOWN_DEVICE_WINDOWS",
            "MemoryRegionKind::Usable",
            "MemoryRegionKind::BootloaderReclaimable",
            "MemoryRegionKind::KernelAndModules",
            "MemoryRegionKind::AcpiReclaimable",
            "MemoryRegionKind::AcpiNvs",
            "MemoryRegionKind::Framebuffer",
            "MemoryRegionKind::Mmio",
            "MemoryRegionKind::Reserved",
            "checked_add",
        ] {
            assert!(
                mm.contains(needle),
                "F-ACPI-1 gate needle missing: {needle}"
            );
        }
        let body = window(&mm, "pub fn phys_window_is_device_mmio", 2400);
        let refuse = body.find("Pass 1").expect("RAM-class sweep");
        let cover = body.find("Pass 2").expect("device-class cover");
        assert!(
            refuse < cover,
            "F-ACPI-1: RAM-class refuse must precede the device cover"
        );
        // Fail closed on arithmetic overflow and empty windows.
        assert!(body.contains("len == 0"), "F-ACPI-1: len==0 must refuse");
    }

    /// Every install path consults the gate before it installs a
    /// writable leaf: HPET/PM-TMR `map_hpet_mmio_pages`, MCFG
    /// `map_ecam_page`, VT-d `extend_window`, AMD-Vi `AmdRegs::map`
    /// (new parity check), and `map_domain_page` (a second-level
    /// leaf must not land an IOVA on a device aperture).
    #[test]
    fn fix_acpi1_install_paths_gated() {
        let mm = read_anchor(MM_RS);
        let hpet = window(&mm, "pub fn map_hpet_mmio_pages", 1600);
        assert!(
            hpet.contains("phys_window_is_device_mmio") && hpet.contains("memory_map"),
            "F-ACPI-1: map_hpet_mmio_pages lacks the memory-map gate"
        );
        let gate_at = hpet.find("phys_window_is_device_mmio").expect("hpet gate");
        let leaf_at = hpet.find("map_page_no_flush").expect("hpet leaf");
        assert!(
            gate_at < leaf_at,
            "F-ACPI-1: the HPET gate must precede the leaf install"
        );

        let ecam = read_anchor(ECAM_RS);
        let door = window(&ecam, "fn map_ecam_page", 1600);
        assert!(
            door.contains("phys_window_is_device_mmio") && door.contains("memory_map"),
            "F-ACPI-1: map_ecam_page lacks the memory-map gate"
        );
        let ecam_gate = door.find("phys_window_is_device_mmio").expect("ecam gate");
        let ecam_lock = door.find("VMM.lock()").expect("ecam vmm lock");
        assert!(
            ecam_gate < ecam_lock,
            "F-ACPI-1: the ECAM gate must precede the lock/install hold"
        );

        let vtd = read_anchor(INTEL_VTD_RS);
        let extend = window(&vtd, "fn extend_window", 1600);
        assert!(
            extend.contains("phys_window_is_device_mmio") && extend.contains("memory_map"),
            "F-ACPI-1: extend_window lacks the memory-map gate"
        );
        let vtd_gate = extend.find("phys_window_is_device_mmio").expect("vtd gate");
        let vtd_loop = extend.find("while self.mapped < end").expect("map loop");
        assert!(
            vtd_gate < vtd_loop,
            "F-ACPI-1: the VT-d gate must precede the page loop"
        );

        let avi = read_anchor(AMD_VI_RS);
        // `fn map` first lands on `map_domain_page` -- the leaf
        // door refusing device-window HPAs.
        let leaf = window(&avi, "fn map", 1600);
        assert!(
            leaf.contains("phys_window_is_device_mmio") && leaf.contains("memory_map"),
            "F-ACPI-1: map_domain_page lacks the device-window refusal"
        );
        let regs = window(&avi, "fn map(base: u64) -> Result<Self, IommuError>", 1800);
        assert!(
            regs.contains("phys_window_is_device_mmio"),
            "F-ACPI-1: AmdRegs::map lacks the IVHD base gate"
        );
        let align = regs
            .find("if base & (PAGE_SIZE - 1) != 0 {")
            .expect("align gate");
        let regs_gate = regs.find("phys_window_is_device_mmio").expect("regs gate");
        let regs_loop = regs.find("for page in 0..4u64").expect("4-page loop");
        assert!(
            align < regs_gate && regs_gate < regs_loop,
            "F-ACPI-1: the AMD-Vi gate must sit between the align check and the map loop"
        );
    }

    // === F-ACPI-2: an SDT entry phys must name ACPI data.

    /// `enumerate_root` gates each entry's phys through
    /// `phys_window_is_acpi_data` before `read_descriptor` --
    /// between the `table_phys == 0` skip and the descriptor
    /// read -- and a refused phys only skips its entry.
    #[test]
    fn fix_acpi2_sdt_entry_class_gated() {
        let sdt = read_anchor(SDT_RS);
        let mm = read_anchor(MM_RS);
        assert!(
            mm.contains(
                "pub fn phys_window_is_acpi_data(map: &MemoryMap, phys: u64, len: u64) -> bool"
            ),
            "F-ACPI-2: the acpi-data gate is missing"
        );
        let helper = window(&mm, "pub fn phys_window_is_acpi_data", 1400);
        // Re-aim (corr-w25-acfix-rev): F-ACFIX-REV-3 made the
        // Reserved class disjoint -- it now admits the device-mmio
        // gate only, so the acpi-data gate asserts
        // AcpiReclaimable/AcpiNvs alone (the Reserved needle dropped
        // here is asserted on the device gate by fix_acpi1).
        for needle in [
            "MemoryRegionKind::AcpiReclaimable",
            "MemoryRegionKind::AcpiNvs",
        ] {
            assert!(
                helper.contains(needle),
                "F-ACPI-2 gate class missing: {needle}"
            );
        }
        // Re-aim (corr-w25-acfix-rev): F-ACFIX-REV-2's root-phys
        // gate (~16 lines) precedes the entry loop, so the
        // fixed-length window must reach further to still cover
        // the `read_descriptor(table_phys)` entry read it orders.
        let er = window(&sdt, "fn enumerate_root", 4200);
        assert!(
            er.contains("phys_window_is_acpi_data") && er.contains("memory_map"),
            "F-ACPI-2: enumerate_root lacks the entry-class gate"
        );
        let zero_skip = er.find("if table_phys == 0 {").expect("zero skip");
        // Re-aim (corr-w25-acfix-rev): F-ACFIX-REV-2 added the
        // root-phys class gate before `read_descriptor(phys)`, so the
        // first `phys_window_is_acpi_data` in this window now names
        // the root gate; the per-entry gate asserted by this pin is
        // the occurrence after the `table_phys == 0` skip.
        let gate = zero_skip
            + er[zero_skip..]
                .find("phys_window_is_acpi_data")
                .expect("class gate");
        let read = er.find("read_descriptor(table_phys)").expect("entry read");
        assert!(
            zero_skip < gate && gate < read,
            "F-ACPI-2: the class gate must sit between the zero skip and the read"
        );
        // Skipped, not fatal: the refused entry continues the walk.
        assert!(
            er.contains("skipped") && er.contains("continue"),
            "F-ACPI-2: a refused entry must skip, not sink the walk"
        );
    }

    // === F-ACPI-3: denial-carrying caps refuse; descriptive
    //     caps keep under-claim.

    /// DMAR `structures` and `rmrrs` overflow now return
    /// `InvalidDmar`; IVRS `blocks` and `ivmds` overflow return
    /// `InvalidIvrs`. The DRHD and IVHD lists keep warn-only
    /// truncation (dropping a unit over-claims nothing).
    #[test]
    fn fix_acpi3_denial_caps_refuse() {
        let dmar = read_anchor(DMAR_RS);
        let dw = window(&dmar, "table.structures.push(structure).is_err()", 400);
        assert!(
            dw.contains("Err(AcpiError") || dw.contains("return"),
            "F-ACPI-3: DMAR structure overflow must refuse"
        );
        let rw = window(&dmar, "table.rmrrs.push(rmrr).is_err()", 400);
        assert!(
            rw.contains("return Err(AcpiError::InvalidDmar)"),
            "F-ACPI-3: RMRR overflow must refuse (denial record)"
        );
        // Refusal precedes any further tail processing.
        let refuse_at = dmar
            .find("table.structures.push(structure).is_err()")
            .and_then(|i| {
                dmar[i..i + 400]
                    .find("return Err(AcpiError::InvalidDmar)")
                    .map(|j| i + j)
            })
            .expect("structures refusal");
        let slice_at = dmar
            .find("let slice = &bytes[offset..")
            .expect("tail slice");
        assert!(
            refuse_at < slice_at,
            "F-ACPI-3: the refusal must precede tail processing"
        );
        let dh = window(&dmar, "table.drhds.push(drhd).is_err()", 200);
        assert!(
            !dh.contains("return Err"),
            "F-ACPI-3: the DRHD cap is descriptive -- warn+under-claim stays"
        );

        let ivrs = read_anchor(IVRS_RS);
        let bw = window(&ivrs, "table.blocks.push", 400);
        assert!(
            bw.contains("Err(AcpiError") || bw.contains("return"),
            "F-ACPI-3: IVRS block overflow must refuse"
        );
        let mw = window(&ivrs, "table.ivmds.push(ivmd).is_err()", 400);
        assert!(
            mw.contains("return Err(AcpiError::InvalidIvrs)"),
            "F-ACPI-3: IVMD overflow must refuse (denial record)"
        );
        let ih = window(&ivrs, "table.ivhds.push(ivhd).is_err()", 200);
        assert!(
            !ih.contains("return Err"),
            "F-ACPI-3: the IVHD cap is descriptive -- warn+under-claim stays"
        );
    }

    // === F-ACPI-4: duplicate signatures are logged, first match
    //     unchanged.

    #[test]
    fn fix_acpi4_duplicate_signatures_logged() {
        let m = read_anchor(MOD_RS);
        // Re-aim (corr-w25-acfix-rev): F-ACFIX-REV-4's
        // fence-carrying refusal block grew find_table past the
        // old 1200-char window; widen so the warn and the
        // first-match leg stay inside it.
        let w = window(&m, "fn find_table", 1800);
        assert!(
            w.contains("duplicate") || w.contains("Duplicate"),
            "F-ACPI-4: find_table lost the duplicate detection"
        );
        assert!(
            w.contains("shadowed by first match"),
            "F-ACPI-4: the duplicate warn with phys is missing"
        );
        let warn = w.find("duplicate signature").expect("dup warn");
        let first = w
            .find(".find(|entry| entry.signature == signature)")
            .expect("first-match leg");
        assert!(
            warn < first,
            "F-ACPI-4: the duplicate warn must precede the first-match return"
        );
    }

    // === F-ACPI-5: the x2APIC sentinel is refused before push.

    #[test]
    fn fix_acpi5_x2apic_sentinel_refused() {
        let madt = read_anchor(MADT_RS);
        assert!(
            madt.contains("ReservedApicId"),
            "F-ACPI-5: the MadtError::ReservedApicId arm is missing"
        );
        // Re-aim (corr-w25-acfix-rev): F-ACFIX-REV-5's reserved
        // u16 check grew this arm past the old 900-char window;
        // widen so the pinned field line stays inside it.
        let w = window(&madt, "TYPE_LOCAL_X2APIC =>", 1400);
        assert!(
            w.contains("u32::MAX") || w.contains("0xFFFF_FFFF"),
            "F-ACPI-5: the sentinel check is missing"
        );
        let sentinel = w.find("u32::MAX").expect("sentinel read");
        let push = w.find("push(").expect("cpus push");
        assert!(
            sentinel < push,
            "F-ACPI-5: the sentinel refusal must precede the push"
        );
        // The pinned field line is preserved verbatim.
        assert!(
            w.contains("apic_id: read_u32(entry, 4).unwrap(),"),
            "F-ACPI-5: the x2APIC field line drifted"
        );
    }

    // === F-ACPI-6: IVMD windows validated like RMRR windows.

    #[test]
    fn fix_acpi6_ivmd_window_validated() {
        let ivrs = read_anchor(IVRS_RS);
        let w = window(&ivrs, "fn parse_ivmd", 1400);
        for needle in [
            "checked_add",
            "% PAGE_SIZE",
            "memory_length == 0",
            "return Err(AcpiError::InvalidIvrs)",
        ] {
            assert!(w.contains(needle), "F-ACPI-6 validation missing: {needle}");
        }
        let checks_at = w.find("memory_length == 0").expect("nonzero leg");
        let ok_at = w.find("Ok(IvmdBlock").expect("construction");
        assert!(
            checks_at < ok_at,
            "F-ACPI-6: validation must precede construction"
        );
        // The pinned verbatim read lines are preserved.
        assert!(
            w.contains("let memory_base = read_u64(bytes, 16).ok_or(AcpiError::InvalidIvrs)?;"),
            "F-ACPI-6: memory_base read drifted"
        );
        assert!(
            w.contains("let memory_length = read_u64(bytes, 24).ok_or(AcpiError::InvalidIvrs)?;"),
            "F-ACPI-6: memory_length read drifted"
        );
    }

    // === F-ACPI-7: reserved bytes examined symmetrically.

    /// DMAR fixed-header reserved bytes refuse nonzero; the
    /// IO_APIC reserved byte `entry[3]` refuses nonzero; the
    /// scope reserved-byte check is intact.
    #[test]
    fn fix_acpi7_reserved_symmetric() {
        let dmar = read_anchor(DMAR_RS);
        let w = window(&dmar, "pub fn parse", 1800);
        assert!(
            w.contains("reserved") && w.contains("SDT_HEADER_LEN + 2..DMAR_HEADER_LEN"),
            "F-ACPI-7: the DMAR header reserved sweep is missing"
        );
        assert!(
            w.contains("return Err(AcpiError::InvalidDmar)"),
            "F-ACPI-7: header reserved nonzero must refuse"
        );
        let scope = window(&dmar, "fn parse_device_scopes", 2500);
        assert!(
            scope.contains("reserved") && scope.contains("!= 0"),
            "F-ACPI-7: the scope reserved check drifted (the conformant control)"
        );

        let madt = read_anchor(MADT_RS);
        assert!(
            madt.contains("ReservedByteNonzero"),
            "F-ACPI-7: the MadtError::ReservedByteNonzero arm is missing"
        );
        let io = madt.find("TYPE_IO_APIC =>").expect("io_apic arm");
        let io_end = madt.find("TYPE_INTERRUPT_OVERRIDE =>").expect("iso arm");
        let iw = &madt[io..io_end];
        assert!(
            iw.contains("reserved") || iw.contains("entry[3]"),
            "F-ACPI-7: the IO_APIC reserved byte is not examined"
        );
        assert!(
            iw.contains("ReservedByteNonzero"),
            "F-ACPI-7: the IO_APIC reserved refusal is missing"
        );
        let gate = iw.find("entry[3] != 0").expect("reserved gate");
        let push = iw.find("push(").expect("io_apics push");
        assert!(
            gate < push,
            "F-ACPI-7: the reserved check must precede the push"
        );
    }

    // === F-ACPI-8: pm_tmr_len==0 with a present block refuses.

    #[test]
    fn fix_acpi8_pm_tmr_len_inconsistent_refused() {
        let fadt = read_anchor(FADT_RS);
        assert!(
            !fadt.contains("pm_tmr_len != 0 && pm_tmr_len != 4"),
            "F-ACPI-8: the accept-0 gate survived"
        );
        let w = window(&fadt, "let pm_tmr_len", 900);
        assert!(
            w.contains("pm_tmr_len != 4") && w.contains("FadtError::InvalidPmTmrLen"),
            "F-ACPI-8: the != 4 refusal is missing"
        );
        assert!(
            w.contains("OFFSET_PM_TMR_LEN"),
            "F-ACPI-8: the pm_tmr_len read chain drifted"
        );
    }

    // === Audit-pin fidelity: the module is untouched, every flip
    //     lands on the live text, green-by-design anchors stay.

    /// The audit pin still carries its defect-needle literals
    /// (no re-aim on the records side) and every healed-shape
    /// flip verifies on the live text with the audit's own
    /// windows. Green-by-design: `defective_sites_verbatim_at_pin`
    /// literals (signatures, align gates, cap-push expressions,
    /// `.find(|entry|`, `if table_phys == 0`, the x2APIC field
    /// line) are all preserved; `lexical_spine_recount` +
    /// `census_re_derived_at_pin_point` flip on the added code
    /// and rows. Foreign expected-red disclosed: `r_pci_audit1`'s
    /// A-5 asserts the healed `pm_tmr_len!=0&&pm_tmr_len!=4`.
    #[test]
    fn fix_audit_pin_untouched_and_flips() {
        let pin = read_anchor(AUDIT_PIN);
        for needle in [
            "pub fn map_hpet_mmio_pages",
            "fn map_ecam_page",
            "fn extend_window",
            "fn enumerate_root",
            "table.structures.push(structure).is_err()",
            "table.blocks.push",
            "fn find_table",
            "TYPE_LOCAL_X2APIC =>",
            "fn parse_ivmd",
            "pub fn parse",
            "pm_tmr_len != 0 && pm_tmr_len != 4",
        ] {
            assert!(pin.contains(needle), "audit pin drifted: {needle}");
        }
        // Every flip LANDS on the live text (the audit's own
        // windows now carry the healed tokens).
        let mm = read_anchor(MM_RS);
        assert!(
            window(&mm, "pub fn map_hpet_mmio_pages", 1600).contains("memory_map"),
            "F-ACPI-1 flip did not land (hpet)"
        );
        let ecam = read_anchor(ECAM_RS);
        assert!(
            window(&ecam, "fn map_ecam_page", 1600).contains("memory_map"),
            "F-ACPI-1 flip did not land (ecam)"
        );
        let vtd = read_anchor(INTEL_VTD_RS);
        assert!(
            window(&vtd, "fn extend_window", 1600).contains("memory_map"),
            "F-ACPI-1 flip did not land (vtd)"
        );
        let avi = read_anchor(AMD_VI_RS);
        assert!(
            window(&avi, "fn map", 1600).contains("memory_map"),
            "F-ACPI-1 flip did not land (avi)"
        );
        let sdt = read_anchor(SDT_RS);
        let erw = window(&sdt, "fn enumerate_root", 2500);
        assert!(
            erw.contains("AcpiReclaimable") || erw.contains("memory_map"),
            "F-ACPI-2 flip did not land"
        );
        let dmar = read_anchor(DMAR_RS);
        assert!(
            window(&dmar, "table.structures.push(structure).is_err()", 400).contains("return"),
            "F-ACPI-3 flip did not land (dmar)"
        );
        let ivrs = read_anchor(IVRS_RS);
        assert!(
            window(&ivrs, "table.blocks.push", 400).contains("return"),
            "F-ACPI-3 flip did not land (ivrs)"
        );
        let m = read_anchor(MOD_RS);
        assert!(
            window(&m, "fn find_table", 1200).contains("duplicate"),
            "F-ACPI-4 flip did not land"
        );
        let madt = read_anchor(MADT_RS);
        assert!(
            window(&madt, "TYPE_LOCAL_X2APIC =>", 900).contains("u32::MAX"),
            "F-ACPI-5 flip did not land"
        );
        assert!(
            window(&ivrs, "fn parse_ivmd", 1400).contains("checked_add"),
            "F-ACPI-6 flip did not land"
        );
        assert!(
            window(&dmar, "pub fn parse", 1800).contains("reserved"),
            "F-ACPI-7 flip did not land (dmar)"
        );
        let fadt = read_anchor(FADT_RS);
        assert!(
            !fadt.contains("pm_tmr_len != 0 && pm_tmr_len != 4"),
            "F-ACPI-8 flip did not land"
        );
        // Disclosed green-by-design anchors: the verbatim pins.
        for kept in [
            (SDT_RS, "if table_phys == 0 {"),
            (MOD_RS, ".find(|entry| entry.signature == signature)"),
            (DMAR_RS, "table.structures.push(structure).is_err()"),
            (
                IVRS_RS,
                "let memory_length = read_u64(bytes, 24).ok_or(AcpiError::InvalidIvrs)?;",
            ),
            (MADT_RS, "apic_id: read_u32(entry, 4).unwrap(),"),
            (
                ECAM_RS,
                "fn map_ecam_page(phys: u64) -> Result<(), PciError> {",
            ),
            (
                INTEL_VTD_RS,
                "if drhd.register_base & (PAGE_SIZE - 1) != 0 {",
            ),
            (AMD_VI_RS, "if ivhd.iommu_base & (PAGE_SIZE - 1) != 0 {"),
        ] {
            let text = read_anchor(kept.0);
            assert!(text.contains(kept.1), "verbatim anchor lost: {}", kept.1);
        }
    }

    // === Records surfaces: ledger rows, lane doc, TRACK-U row.

    /// The ledger rows keep the recorded state: each F-ACPI row
    /// stays OPEN with the `--` assignee cell (the integrator
    /// flips the status at merge); the lane doc dispositions
    /// each finding; the TRACK-U row carries branch + finding ids.
    #[test]
    fn fix_findings_verbatim() {
        let audit = read_anchor(AUDIT);
        for id in [
            "F-ACPI-1", "F-ACPI-2", "F-ACPI-3", "F-ACPI-4", "F-ACPI-5", "F-ACPI-6", "F-ACPI-7",
            "F-ACPI-8",
        ] {
            let row = audit
                .lines()
                .find(|l| l.starts_with(&format!("| {id} |")))
                .unwrap_or_else(|| panic!("{id} row missing"));
            // Re-aim (integrator post-#773): the integrator flipped
            // the F-ACPI rows at the fix merge (PR #764).
            assert!(
                row.contains("MERGED (PR #764)"),
                "{id} row lost the merge status"
            );
            assert!(
                row.contains("| -- |"),
                "{id} row lost the records assignee cell"
            );
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-ACPI-1", "F-ACPI-2", "F-ACPI-3", "F-ACPI-4", "F-ACPI-5", "F-ACPI-6", "F-ACPI-7",
            "F-ACPI-8", LANE,
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-fix-acpi-firmware |"))
            .unwrap_or_else(|| panic!("TRACK-U lost the lane row"));
        assert!(
            row.contains("lane/w25-fix-acpi-firmware"),
            "row lost the branch"
        );
        assert!(row.contains("F-ACPI-"), "row lost the findings");
    }

    // === Scope: kernel/src delta is exactly the declared grant.

    /// kernel/src delta == exactly the ten granted files; nothing
    /// else under kernel/src moved.
    #[test]
    fn fix_scope_grant_confined() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let kern = diff_names(&["kernel/src"]);
        let expected: Vec<String> = PROD.iter().map(|s| s.to_string()).collect();
        assert_eq!(
            kern, expected,
            "kernel/src touched outside the grant: {kern:?}"
        );
    }

    /// The declared file set inside the lane window: the ten
    /// production files + this pin + lib.rs + tracker + lane doc
    /// + .gitignore only -- sidecar + evidence land above
    /// LANE_HEAD by convention.
    #[test]
    fn fix_declared_files_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD after the content commit"
        );
        let all = diff_names(&["."]);
        let allowed = |p: &str| {
            p == SELF_RS
                || p == LIB_RS
                || p == TRACKER
                || p == LANE_DOC
                || p == ".gitignore"
                || PROD.contains(&p)
        };
        for p in &all {
            assert!(allowed(p), "undeclared lane file: {p}");
        }
    }

    /// lib.rs admits (sorted MODS + sorted ROWS + END decl with
    /// the successor_admits hatch), the TRACK-U END row, lane
    /// doc presence, and US-ASCII on every authored surface.
    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-fix-acpi-firmware |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-fix-acpi-firmware |"))
            .unwrap_or("");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_acpi_firmware;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_acpi_firmware;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_acpi_firmware\""), "MODS admit");
        assert!(lib.contains("\"| w25-fix-acpi-firmware |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_vfs_mock" < "r_fix_w25_acpi_firmware"
        // < "r_fix_w25_ucv_aliasing".
        assert!(
            "r_fix_vfs_mock" < "r_fix_w25_acpi_firmware"
                && "r_fix_w25_acpi_firmware" < "r_fix_w25_ucv_aliasing",
            "MODS seat unsorted"
        );
        // Sorted ROWS seat: "| w25-fileio-persist-rev |" <
        // "| w25-fix-acpi-firmware |" < "| w25-fix-capspace-rev |".
        assert!(
            "| w25-fileio-persist-rev |" < "| w25-fix-acpi-firmware |"
                && "| w25-fix-acpi-firmware |" < "| w25-fix-capspace-rev |",
            "ROWS seat unsorted"
        );
        let mods_pos = lib.find("\"r_fix_w25_acpi_firmware\"").expect("MODS entry");
        assert!(
            lib.find("\"r_fix_vfs_mock\"").expect("vfs MODS") < mods_pos
                && mods_pos < lib.find("\"r_fix_w25_ucv_aliasing\"").expect("ucv MODS"),
            "MODS seat is not between vfs_mock and ucv_aliasing"
        );
        let rows_pos = lib
            .find("\"| w25-fix-acpi-firmware |\"")
            .expect("ROWS entry");
        assert!(
            lib.find("\"| w25-fileio-persist-rev |\"")
                .expect("fileio ROWS")
                < rows_pos
                && rows_pos
                    < lib
                        .find("\"| w25-fix-capspace-rev |\"")
                        .expect("capspace ROWS"),
            "ROWS seat is not between fileio-persist-rev and fix-capspace-rev"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains(LANE), "lane doc marker");
        for p in [SELF_RS, LANE_DOC] {
            assert_ascii(p);
        }
    }
}
