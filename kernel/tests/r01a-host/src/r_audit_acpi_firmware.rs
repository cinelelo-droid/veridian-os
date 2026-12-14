//! r_audit_acpi_firmware -- lane w25-audit-acpi-firmware
//! (lane/w25-audit-acpi-firmware): the record-only deep static
//! audit of ACPI/firmware-table ingestion pinned at the branch's own
//! base `f290658c52a29dcbffd3c8d79f492ef18a19ec29` (the
//! origin/wave1/integration tip the lane rides on; the audited SHA is
//! the pinned base itself, the window above it is records-only).
//!
//!   * Scope: `kernel/src/acpi/` -- rsdp, sdt, mod, fadt, hpet, mcfg,
//!     madt, dmar, ivrs (9 files, 2,972 lines) plus the consumer spine
//!     that turns table fields into MMIO addresses / IRQ routes /
//!     CPU identities: main.rs, pci/ecam.rs, mm/{mod,vmm}.rs,
//!     arch/x86_64/{pre_if_hpet,hpet_temp_enable,pre_if_pm_timer}.rs,
//!     iommu/{intel_vtd,amd_vi}.rs, platform/{wiring,interrupt,
//!     device_tree}.rs -- 21 files, 18,157 lines deep-walked;
//!     platform/adapters/* + arch platform wiring enumerated only
//!     (~42,700 lines).
//!   * Verdicts: 0C/0M/1m/7n -- F-ACPI-1 (m) firmware-declared MMIO
//!     bases (HPET GAS, MCFG base, DRHD register_base, IVHD
//!     iommu_base, FADT SystemMemory PM-TMR) reach WRITABLE
//!     direct-map leaves with no memory-map/ownership gate
//!     (kernel-side complement of OPEN F-UR-REV-1); n-class
//!     F-ACPI-2..8 (SDT entry phys bounded by extent only, DMAR/IVRS
//!     cap truncation dropping denial records, find_table first-match
//!     dup collapse, x2APIC reserved-id boot candidate, unvalidated
//!     IVMD windows, reserved-byte check asymmetry, pm_tmr_len==0
//!     inconsistency).
//!   * Findings F-ACPI-1..8 in `docs/tracku/AUDIT_ACPI_FIRMWARE_W1.md`
//!     + `docs/tracku/AUDIT_FINDINGS.md` `### audit-acpi-firmware`;
//!     `| audit-acpi-firmware |` is the TRACK-U END row; the contract
//!     sidecar `kernel/logs/solo-integration/
//!     audit-acpi-firmware.cmd.txt` rides the lane window.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/AUDIT_ACPI_FIRMWARE_W1.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_acpi_firmware.rs";
    const MM: &str = "kernel/src/mm/mod.rs";
    const ECAM: &str = "kernel/src/pci/ecam.rs";
    const VTD: &str = "kernel/src/iommu/intel_vtd.rs";
    const AVI: &str = "kernel/src/iommu/amd_vi.rs";
    const SDT: &str = "kernel/src/acpi/sdt.rs";
    const MODRS: &str = "kernel/src/acpi/mod.rs";
    const DMAR: &str = "kernel/src/acpi/dmar.rs";
    const IVRS: &str = "kernel/src/acpi/ivrs.rs";
    const MADT: &str = "kernel/src/acpi/madt.rs";
    const FADT: &str = "kernel/src/acpi/fadt.rs";
    const MCFG: &str = "kernel/src/acpi/mcfg.rs";
    const BASE: &str = "f290658c52a29dcbffd3c8d79f492ef18a19ec29";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "b32d98b326d9b96f6320423b0fb3e56874295582";

    /// The deep-walk census set (21 files) -- the recount runs over
    /// exactly this list, so the doc's totals are re-derivable and
    /// the coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/acpi/dmar.rs",
        "kernel/src/acpi/fadt.rs",
        "kernel/src/acpi/hpet.rs",
        "kernel/src/acpi/ivrs.rs",
        "kernel/src/acpi/madt.rs",
        "kernel/src/acpi/mcfg.rs",
        "kernel/src/acpi/mod.rs",
        "kernel/src/acpi/rsdp.rs",
        "kernel/src/acpi/sdt.rs",
        "kernel/src/main.rs",
        "kernel/src/pci/ecam.rs",
        "kernel/src/mm/mod.rs",
        "kernel/src/mm/vmm.rs",
        "kernel/src/arch/x86_64/pre_if_hpet.rs",
        "kernel/src/arch/x86_64/hpet_temp_enable.rs",
        "kernel/src/arch/x86_64/pre_if_pm_timer.rs",
        "kernel/src/iommu/intel_vtd.rs",
        "kernel/src/iommu/amd_vi.rs",
        "kernel/src/platform/wiring.rs",
        "kernel/src/platform/interrupt.rs",
        "kernel/src/platform/device_tree.rs",
    ];

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-acpi-firmware",
            "f290658c5",
            "0C / 0M / 1m / 7n",
            "F-ACPI-1",
            "F-ACPI-8",
            "## Coverage / limitations",
            "## Recommended fix order",
            "Honest negatives",
            "18,157",
            "## Gates",
        ] {
            assert!(
                d.contains(needle),
                "AUDIT_ACPI_FIRMWARE_W1.md missing {needle}"
            );
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all eight rows
    /// recorded Status OPEN.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### audit-acpi-firmware"),
            "AUDIT_FINDINGS missing ### audit-acpi-firmware"
        );
        let sec = f.find("### audit-acpi-firmware").expect("section");
        let tail = &f[sec..];
        for n in 1..=8 {
            let row = format!("| F-ACPI-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            // Re-aim integrator post-#764: rows flipped to MERGED.
            assert!(
                line.ends_with("| MERGED (PR #764) |"),
                "F-ACPI-{n} row not MERGED: {line}"
            );
        }
    }

    /// Lexical recount over the 21-file spine matches the doc's
    /// coverage claims; drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 21, "scope file count drifted");
        // Re-aim integrator post-#764: live 18,456 (F-ACPI heal adds).
        assert_eq!(total, 19_189 /* Re-aim (orch4-smprace): 19_186 -> 19_189 (SMP user placement: CALL fallback, park races, AP clock, reap sweep, TLB servicing mutex) */ /* Re-aim (lane8): 18_555 -> 19_186 */ /* Re-aim integrator post-#773: acfix heals in scope */, "scope line census drifted");
    }

    /// F-ACPI-1 (m): firmware MMIO bases map WRITABLE with no
    /// memory-map/ownership gate. Healed shape: every map path the
    /// four parsers feed consults the phys map (a deny/region check
    /// inside the map functions).
    #[test]
    fn defect_acpi1_mmio_bases_ungated() {
        let mm = read_anchor(MM);
        let h = mm
            .find("pub fn map_hpet_mmio_pages")
            .expect("map fn drifted");
        let hw = &mm[h..mm.len().min(h + 1_600)];
        assert!(
            hw.contains("phys_deny") || hw.contains("memory_map") || hw.contains("Mmio"),
            "F-ACPI-1 healed: map_hpet_mmio_pages gates the phys window against the memory map"
        );
        let ecam = read_anchor(ECAM);
        let e = ecam.find("fn map_ecam_page").expect("map fn drifted");
        let ew = &ecam[e..ecam.len().min(e + 1_600)];
        assert!(
            ew.contains("phys_deny") || ew.contains("memory_map") || ew.contains("Mmio"),
            "F-ACPI-1 healed: map_ecam_page gates the firmware ECAM base"
        );
        let vtd = read_anchor(VTD);
        let v = vtd.find("fn extend_window").expect("map fn drifted");
        let vw = &vtd[v..vtd.len().min(v + 1_600)];
        assert!(
            vw.contains("phys_deny") || vw.contains("memory_map") || vw.contains("Mmio"),
            "F-ACPI-1 healed: VT-d register window gates the DRHD base"
        );
        let avi = read_anchor(AVI);
        let a = avi.find("fn map").expect("AMD-Vi map fn drifted");
        let aw = &avi[a..avi.len().min(a + 1_600)];
        assert!(
            aw.contains("phys_deny") || aw.contains("memory_map") || aw.contains("Mmio"),
            "F-ACPI-1 healed: AMD-Vi register window gates the IVHD base"
        );
    }

    /// F-ACPI-2 (n): SDT entry phys bounded by extent only. Healed
    /// shape: enumerate_root (or read_descriptor) refuses entry
    /// phys outside ACPI-data memory-map regions.
    #[test]
    fn defect_acpi2_sdt_entries_extent_only() {
        let sdt = read_anchor(SDT);
        let e = sdt.find("fn enumerate_root").expect("enumerate drifted");
        let w = &sdt[e..sdt.len().min(e + 2_500)];
        assert!(
            w.contains("AcpiReclaimable")
                || w.contains("memory_map")
                || w.contains("Mmio")
                || w.contains("MemoryMapped"),
            "F-ACPI-2 healed: SDT entry phys gated to ACPI-data regions"
        );
    }

    /// F-ACPI-3 (n): cap truncation drops denial-carrying records.
    /// Healed shape: a DMAR structures/IVRS blocks overflow refuses
    /// (typed error) instead of a serial-warn break when the tail
    /// could carry RMRR/IVMD denials.
    #[test]
    fn defect_acpi3_denial_record_truncation() {
        let dmar = read_anchor(DMAR);
        let d = dmar
            .find("table.structures.push(structure).is_err()")
            .expect("dmar cap drifted");
        let dw = &dmar[d..dmar.len().min(d + 400)];
        assert!(
            dw.contains("Err(AcpiError") || dw.contains("return"),
            "F-ACPI-3 healed: DMAR structure overflow refuses instead of truncating denials"
        );
        let ivrs = read_anchor(IVRS);
        let i = ivrs.find("table.blocks.push").expect("ivrs cap drifted");
        let iw = &ivrs[i..ivrs.len().min(i + 400)];
        assert!(
            iw.contains("Err(AcpiError") || iw.contains("return"),
            "F-ACPI-3 healed: IVRS block overflow refuses instead of truncating denials"
        );
    }

    /// F-ACPI-4 (n): find_table first-match collapses duplicates.
    /// Healed shape: same-signature duplicates are detected/logged.
    #[test]
    fn defect_acpi4_find_table_first_match() {
        let m = read_anchor(MODRS);
        let f = m.find("fn find_table").expect("find_table drifted");
        let w = &m[f..m.len().min(f + 1_200)];
        assert!(
            w.contains("duplicate") || w.contains("Duplicate"),
            "F-ACPI-4 healed: find_table/discover detects duplicate signatures"
        );
    }

    /// F-ACPI-5 (n): x2APIC reserved APIC id accepted. Healed shape:
    /// the TYPE_LOCAL_X2APIC arm refuses the u32::MAX sentinel.
    #[test]
    fn defect_acpi5_x2apic_reserved_id() {
        let madt = read_anchor(MADT);
        let x = madt
            .find("TYPE_LOCAL_X2APIC =>")
            .expect("x2apic arm drifted");
        let w = &madt[x..madt.len().min(x + 900)];
        assert!(
            w.contains("u32::MAX") || w.contains("0xFFFF_FFFF") || w.contains("0xffffffff"),
            "F-ACPI-5 healed: x2APIC reserved APIC id refused"
        );
    }

    /// F-ACPI-6 (n): IVMD base/length unvalidated. Healed shape:
    /// parse_ivmd bounds the window (checked_add / nonzero length /
    /// alignment) mirroring the RMRR gates.
    #[test]
    fn defect_acpi6_ivmd_unvalidated() {
        let ivrs = read_anchor(IVRS);
        let p = ivrs.find("fn parse_ivmd").expect("parse_ivmd drifted");
        let w = &ivrs[p..ivrs.len().min(p + 1_400)];
        assert!(
            w.contains("checked_add") || w.contains("alignment") || w.contains("% PAGE_SIZE"),
            "F-ACPI-6 healed: IVMD memory window validated"
        );
    }

    /// F-ACPI-7 (n): reserved bytes checked asymmetrically. Healed
    /// shape: the DMAR fixed header reserved field and the IO_APIC
    /// reserved byte are examined like the scope reserved bytes.
    #[test]
    fn defect_acpi7_reserved_asymmetric() {
        let dmar = read_anchor(DMAR);
        let p = dmar.find("pub fn parse").expect("dmar parse drifted");
        let w = &dmar[p..dmar.len().min(p + 1_800)];
        assert!(
            w.contains("reserved"),
            "F-ACPI-7 healed: DMAR header reserved bytes examined"
        );
        let madt = read_anchor(MADT);
        let io = madt.find("TYPE_IO_APIC =>").expect("io_apic arm drifted");
        let io_end = madt
            .find("TYPE_INTERRUPT_OVERRIDE =>")
            .expect("iso arm drifted");
        let iw = &madt[io..io_end];
        assert!(
            iw.contains("reserved") || iw.contains("entry[3]"),
            "F-ACPI-7 healed: IO_APIC reserved byte examined"
        );
    }

    /// F-ACPI-8 (n): pm_tmr_len==0 accepted with a present block.
    /// Healed shape: the accept-0 gate is gone (normalize to 4 or
    /// refuse the inconsistent pair).
    #[test]
    fn defect_acpi8_pm_tmr_len_zero() {
        let fadt = read_anchor(FADT);
        assert!(
            !fadt.contains("pm_tmr_len != 0 && pm_tmr_len != 4"),
            "F-ACPI-8 healed: pm_tmr_len==0 no longer accepted verbatim"
        );
    }

    /// The defective sites pinned verbatim -- green at pin, red on
    /// drift so the defect pins above stay honest.
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let mm = read_anchor(MM);
        assert!(mm.contains("pub fn hpet_mmio_flags() -> vmm::PageFlags"));
        assert!(mm.contains("pub fn map_hpet_mmio_pages(page_start_phys: u64, page_count: u32)"));
        let ecam = read_anchor(ECAM);
        assert!(ecam.contains("fn map_ecam_page(phys: u64) -> Result<(), PciError> {"));
        let vtd = read_anchor(VTD);
        assert!(vtd.contains("if drhd.register_base & (PAGE_SIZE - 1) != 0 {"));
        let avi = read_anchor(AVI);
        assert!(avi.contains("if ivhd.iommu_base & (PAGE_SIZE - 1) != 0 {"));
        let sdt = read_anchor(SDT);
        assert!(sdt.contains("if table_phys == 0 {"));
        let m = read_anchor(MODRS);
        assert!(m.contains(".find(|entry| entry.signature == signature)"));
        let dmar = read_anchor(DMAR);
        assert!(dmar.contains("table.structures.push(structure).is_err()"));
        let ivrs = read_anchor(IVRS);
        assert!(ivrs
            .contains("let memory_length = read_u64(bytes, 24).ok_or(AcpiError::InvalidIvrs)?;"));
        let madt = read_anchor(MADT);
        assert!(madt.contains("apic_id: read_u32(entry, 4).unwrap(),"));
        let fadt = read_anchor(FADT);
        // Healed post-#764 (integrator re-aim): the accept-0 gate
        // is gone; a present block with len != 4 refuses.
        assert!(fadt.contains("if pm_tmr_len != 4 {\n        return Err(FadtError::InvalidPmTmrLen);\n    }"));
    }

    /// Verified-good invariants the audit walked (the honest
    /// negatives) -- these are green and must stay green.
    #[test]
    fn honest_negatives_hold() {
        let sdt = read_anchor(SDT);
        assert!(
            sdt.contains("payload_len % entry_size != 0"),
            "payload stride gate"
        );
        assert!(
            sdt.contains("read_descriptor(table_phys)"),
            "per-entry revalidation"
        );
        let m = read_anchor(MODRS);
        assert!(
            m.contains("direct_map_phys_extent"),
            "phys_slice extent bound"
        );
        let mcfg = read_anchor(MCFG);
        assert!(
            mcfg.contains("payload % MCFG_ENTRY_LEN != 0"),
            "mcfg stride"
        );
        let madt = read_anchor(MADT);
        assert!(
            madt.contains("entry_len == 0") || madt.contains("length == 0"),
            "zero-len entry refusal"
        );
        assert!(madt.contains("MAX_SELECTED_CPUS"), "bounded CPU selection");
        let dmar = read_anchor(DMAR);
        assert!(
            dmar.contains("base > limit") || dmar.contains("> rmrr.limit"),
            "RMRR window gate"
        );
    }

    /// TRACK-U rows, lib.rs `pub mod` decls, whole-tree `fn defect_`
    /// sites, kernel/src loc by the newline convention -- every cell
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            // Re-aim integrator post-#764: live 1,179.
            1_307 /* Re-aim (lane8): 1_196 -> 1_307 */ /* Re-aim integrator post-#771 */,
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            // Re-aim integrator post-#764: live 1,391.
            1_530 /* Re-aim (lane8): 1_409 -> 1_530 */ /* Re-aim integrator post-#771 */,
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(mine, 11, "8 defect pins + 3 self-referential needles");
        // Re-aim integrator post-#764: live sites + loc.
        assert_eq!(sites, 1_462 + mine /* Re-aim (merge-rev-corr-cap-lifecycle-rev): base 1_457 -> 1_462 */ /* Re-aim (merge-corr-w25-space-doors): base 1_455 -> 1_457 */ /* Re-aim (merge-corr-w25-vmx-rip-order): base 1_451 -> 1_455 */ /* Re-aim (merge-corr-w25-pmm-freedoc): base 1_447 -> 1_451 */ /* Re-aim (merge-audit-vm-runloop): base 1_305 -> 1_447 */ /* Re-aim integrator post-#776 */, "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 170_971 /* Re-aim integrator post-#778 */, "kernel/src total loc");
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker
    /// + pin + lib.rs + .gitignore + evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/audit-acpi-firmware/")
                    || line == "kernel/logs/solo-integration/audit-acpi-firmware.cmd.txt",
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence files; END asserts hatch on any successor
    /// landing.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| audit-acpi-firmware |"),
            "TRACK-U missing | audit-acpi-firmware | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_acpi_firmware\""),
            "lib.rs MODS missing r_audit_acpi_firmware"
        );
        assert!(
            lib.contains("| audit-acpi-firmware |"),
            "lib.rs ROWS missing | audit-acpi-firmware |"
        );
        assert!(
            lib.contains("pub mod r_audit_acpi_firmware;"),
            "lib.rs missing END decl pub mod r_audit_acpi_firmware;"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| audit-acpi-firmware |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_audit_acpi_firmware;" || crate::successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/audit-acpi-firmware/**/*.log",
            "!kernel/logs/audit-acpi-firmware/**/*.txt",
            "!kernel/logs/solo-integration/audit-acpi-firmware.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path("kernel/logs/audit-acpi-firmware");
        assert!(ev.is_dir(), "evidence dir exists");
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("suite.log").exists());
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [
            DOC,
            SELF_RS,
            "kernel/logs/audit-acpi-firmware/sites.txt",
            "kernel/logs/audit-acpi-firmware/census.txt",
            "kernel/logs/audit-acpi-firmware/suite.log",
            "kernel/logs/solo-integration/audit-acpi-firmware.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
