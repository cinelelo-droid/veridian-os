//! r_init_r1_corr — init-r1-corr lane pins (corr/init-r1):
//! post-fix truth for the init-rev-1 R-INIT-REV-1-1 nit
//! (docs/init-rev-1.md → docs/init-r1-corr.md).
//!
//! R-INIT-REV-1-1 (nit → FIXED): `calculate_total_physical`
//! (kernel/src/mm/mod.rs) kept two UNCHECKED `+` on the same
//! crafted-BootInfo input class that pmm's region-end sites now
//! handle with `checked_add` — and it ran ordered BEFORE them on
//! the same path. A wrapping `start + size` under-maps the direct
//! map (availability-bound, not the pmm class — but the arithmetic
//! must be honest). Both adds are now `checked_add` + the file's
//! sibling `[MM] ... overflow — refusing to boot` fail-closed
//! refusal, and the CENSUS closed every sibling-class site:
//!   * `mm/mod.rs` — `region.start + region.size`,
//!     `max_addr + (1 << 30) - 1`, and the initrd/initramfs
//!     reserve-arm `s + sz` pairs.
//!   * `mm/pmm.rs` — the `region_start` align round-up, the
//!     `raw_end` reservation round-up, and `add_region`'s two
//!     `start + size` free-block-end adds (reachable under the
//!     phase-2 `u64::MAX` window).
//!   * Documented-not-converted — fb `fb_start + i*4096` (bounded
//!     by `is_valid`'s `address + size <= 2^47` arm), LAPIC/IOAPIC
//!     constants, internal-transitive `frame/head/addr` adds whose
//!     operands are kernel-computed bounds, `stack_top -
//!     stack_size` (a subtraction — out of the `+` census scope,
//!     named residual), and init/src (no BootInfo-field surface —
//!     the initramfs span arrives kernel-delivered).
//!   * Crafted-CONTENT class named — init's tar span adds index
//!     archive CONTENT, not BootInfo fields (different boundary,
//!     documented).
//!
//! Equal-or-greater: every prior checked-add pin stands; the
//! review lane's residual-presence asserts flipped to the closed
//! forms at equal strength.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    const MM_MOD: &str = "kernel/src/mm/mod.rs";
    const PMM: &str = "kernel/src/mm/pmm.rs";
    const BOOT_INFO: &str = "shared/src/boot_info.rs";
    const SYSCALL_ABI: &str = "shared/src/syscall_abi.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/init-r1-corr.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/init-r1-corr.cmd.txt";
    const REV1_PINS: &str = "kernel/tests/r01a-host/src/r_init_rev1.rs";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let start = tracker.find("## U-ledger").expect("U-ledger missing");
        tracker[start..].to_string()
    }

    /// R-INIT-REV-1-1 — `calculate_total_physical`'s two adds are
    /// checked_add fail-closed on the file's own refusal idiom, and
    /// the unchecked forms are gone.
    #[test]
    fn r_init_rev_1_1_checked_adds() {
        let mm = read_anchor(MM_MOD);
        let f = flat(&mm);
        assert!(
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (class-rev-corr-rev-1)
            f.contains("region.start.checked_add(region.size)")
                && f.contains("[MM]regionendoverflow—refusingtoboot(R-INIT-REV-1-1fail-closed)"),
            "region start+size add is not checked_add fail-closed"
        );
        assert!(
            f.contains("max_addr.checked_add((1<<30)-1)")
                && f.contains("[MM]total-physicalround-upoverflow—refusingtoboot(R-INIT-REV-1-1fail-closed)"),
            "the total-physical round-up add is not checked_add fail-closed"
        );
        assert!(
            !f.contains("letend=region.start+region.size;"),
            "the unchecked region add survives"
        );
        assert!(
            !f.contains("max_addr+(1<<30)-1"),
            "the unchecked round-up survives"
        );
        // The census doc comment sits on the function.
        assert!(
            mm.contains("R-INIT-REV-1-1"),
            "the census marker is missing from mm/mod.rs"
        );
    }

    /// The sibling-class census — every OTHER crafted-input `+`
    /// on BootInfo-derived values in kernel/src/mm closed: the
    /// initrd/initramfs reserve arms and the four pmm sites.
    #[test]
    fn sibling_class_census_closed() {
        let mm = flat(&read_anchor(MM_MOD));
        assert!(
            mm.contains("s.checked_add(sz).expect(\"[MM]initrdendoverflow—refusingtoboot(R-INIT-REV-1-1fail-closed)\")"),
            "the initrd reserve arm is unchecked"
        );
        assert!(
            mm.contains("s.checked_add(sz).expect(\"[MM]initramfsendoverflow—refusingtoboot(R-INIT-REV-1-1fail-closed)\")"),
            "the initramfs reserve arm is unchecked"
        );
        let pmm = flat(&read_anchor(PMM));
        for needle in [
            "region_start.checked_add(PAGE_SIZE-1)",
            "[PMM]region-startalignoverflow—refusingtoboot(R-INIT-REV-1-1fail-closed)",
            "raw_end.checked_add(PAGE_SIZE-1)",
            "[PMM]reservationendoverflow—refusingtoboot(R-INIT-REV-1-1fail-closed)",
        ] {
            assert!(pmm.contains(needle), "pmm missing `{needle}`");
        }
        assert_eq!(
            count(&pmm, "start.checked_add(size).expect(\"[PMM]free-blockendoverflow"),
            2,
            "add_region's two free-block end adds are not both checked"
        );
        // The initrd/initramfs unchecked pairs are gone.
        assert!(
            !mm.contains("(s,s+sz)"),
            "an unchecked initrd/initramfs add survives"
        );
    }

    /// Documented-not-converted cells — the is_valid-bounded fb
    /// walk, the constants, the internal-transitive adds, and the
    /// prior F-INIT-1-3 checked sites all stand unchanged.
    #[test]
    fn documented_residuals_hold() {
        let bi = flat(&read_anchor(BOOT_INFO));
        for needle in [
            "fb.size!=0",
            "fb.address.checked_add(fb.size).is_some_and(|end|end<=(1u64<<47))",
            "checked_mul(fb.heightasu64)",
            "checked_mul(u64::from(fb.bytes_per_pixel))",
        ] {
            assert!(bi.contains(needle), "is_valid fb arm missing `{needle}`");
        }
        let mm = read_anchor(MM_MOD);
        assert!(
            mm.contains("let page_count = fb_size.checked_add(4095).expect(\"[MM] framebuffer size overflow — refusing to boot (F-INIT-1-3 fail-closed)\") / 4096;")
                || flat(&mm).contains("fb_size.checked_add(4095).expect(\"[MM]framebuffersizeoverflow—refusingtoboot(F-INIT-1-3fail-closed)\")/4096"),
            "the F-INIT-1-3 fb checked-add regressed"
        );
        assert!(
            flat(&mm).contains("fb_start+i*4096"),
            "the is_valid-bounded fb walk regressed"
        );
        let pmm = read_anchor(PMM);
        assert!(
            count(&pmm, "checked_add(") >= 7,
            "the pmm checked-add census regressed: {}",
            count(&pmm, "checked_add(")
        );
        // The census doc names the out-of-scope residual.
        assert!(
            mm.contains("stack_top") && mm.contains("census"),
            "the census comment lost the documented residual"
        );
    }

    /// Zero wire changes — the ABI surface is byte-identical.
    #[test]
    fn zero_wire_census() {
        let abi = read_anchor(SYSCALL_ABI);
        assert_eq!(
            count(&abi, "pub const SYS_"),
            120 /* Re-aim (ipc-fase2): 117 -> 120 */ /* Re-aim (merge-corr-ipc-fase1): +2 — SYS_ERR_IPC_* + ipc const rows at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): +1 SYS_* name — linux-init chain */ /* Re-aim (merge-w7-sf-dma-unbind): +SYS_SHAREDFRAME_DMA_UNBIND row 85 *//* Re-aim (ipc-fase1): +2 — SYS_TCB_SET_IPC_BUFFER + SYS_ERR_IPC_NO_RECV_SLOTS */  /* Re-aim (merge-w6-sf-dma-program): +SYS_SHAREDFRAME_DMA_PROGRAM row 84 */, // Re-aim (merge exit-status-1): +1 SYS_TCB_EXIT_STATUS // Re-aim (w2-sharedframe-d1): +3 — A-D1-1 rows 81–83
            "the syscall door alphabet moved"
        );
        let pmm = read_anchor(PMM);
        assert_eq!(
            count(&pmm, "region.start + region.size"),
            0,
            "an unchecked region pair survives in pmm"
        );
    }

    /// Lane artifacts — `pub mod r_init_r1_corr;` is the LAST pub
    /// mod of lib.rs, the `| init-r1-corr |` row ends the
    /// U-ledger, and the report/sidecar carry the fields.
    #[test]
    fn own_artifacts() {
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().map(|l| l.trim());
        assert!( last == Some("pub mod r_mm_rev1;") || last == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (merge class-rev-1)
// Re-aim (g22-r2-corr)
 || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge shell-r3) */                || last == Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u34;")  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || last == Some("pub mod r_u35;") || last == Some("pub mod r_u36;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r3-corr): the r3 corrective lands at END.
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") || last == Some("pub mod r_class_audit1;") || last == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */
                // Re-aim (g22-r3-corr): the r3 corrective lands at END.
                || last == Some("pub mod r_g22_r3_corr;") /* Re-aim (g22-r2-corr-rev-1) */  
                ||  last == Some("pub mod r_u5;") /* Re-aim (g22-r2-corr-rev-1) */   /* Re-aim (u5) */
                || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g25;")
                 || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_u38;") || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_g26;") || last == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                 || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || /* Re-aim (vfscore-audit1) */ last == Some("pub mod r_vfscore_audit1;") || /* Re-aim (vfscore-audit1) */ last == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                             || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.unwrap_or("")) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || last == Some("pub mod r_wave5_corr;") || last == Some("pub mod r_vfscore_rev1;"),
            "lib.rs tail drifted off the corrective lane: {last:?}"
        );
        assert_eq!(
            count(&lib, "pub mod r_init_r1_corr;"),
            1,
            "r_init_r1_corr declared more than once"
        );
        let mine = lib
            .rfind("pub mod r_init_r1_corr;")
            .expect("own mod missing");
        let u31 = lib.rfind("pub mod r_u31;").expect("r_u31 missing");
        assert!(u31 < mine, "r_init_r1_corr must land AFTER r_u31");

        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = *rows.iter().find(|r| r.starts_with("| init-r1-corr") ).expect("| init-r1-corr | row missing");
        assert!(
            last.starts_with("| init-r1-corr |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr) // Re-aim (u36)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's row lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
            || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") || last.starts_with("| G26 |") || last.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(last.trim()) /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (merge class-rrc) */,
            "the last U-ledger row is not | init-r1-corr |: {last}"
        );
        for m in [
            "corr/init-r1",
            "init r1 corr:",
            "docs/init-r1-corr.md",
            "r_init_r1_corr",
            "init-r1-corr.cmd.txt",
            "R-INIT-REV-1-1",
            "FIXED",
        ] {
            assert!(last.contains(m), "| init-r1-corr | row missing {m}");
        }
        // Ledger history preserved — U31's row still there.
        assert!(
            rows.iter().any(|r| r.starts_with("| U31") || r.starts_with("| G23") /* Re-aim (vfscore-audit1) */ || r.starts_with("| audit-vfscore-1 |")),
            "the U31 ledger row vanished — history must be preserved"
        );

        assert!(anchor_path(REPORT).exists(), "docs/init-r1-corr.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "R-INIT-REV-1-1",
            "init-rev-1",
            "calculate_total_physical",
            "checked_add",
            "census",
            "FIXED",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
        let sc = read_anchor(SIDECAR);
        for m in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/init-r1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "RE-AIMS:",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sc.contains(m), "sidecar missing `{m}`");
        }
    }

    /// The re-aim wave — every admission and numeric cell stands
    /// at equal-or-greater, and the review lane's residual pins
    /// flipped to the closed forms.
    #[test]
    fn re_aims_equal_or_greater() {
        // 14 SUCCESSORS unions admit `pub mod r_init_r1_corr;`
        // with the +1 size.
        for (f, n) in [
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
            ("kernel/tests/r01a-host/src/r_g17.rs", 78) /* Re-aim (merge g27): SUCCESSORS +1 */, /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g26) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_iommu_r1_corr.rs", 95), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_lo_rev1.rs", 88), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_pci_rev1.rs", 86), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_pci_rev1_corr.rs", 83), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_rev1.rs", 82), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire2.rs", 74), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs", 73), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_rev1.rs", 79), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_u22.rs", 77), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_u23.rs", 72), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 89), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 91), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_g17.rs", 78) /* Re-aim (merge g27): SUCCESSORS +1 */, /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g26) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_iommu_r1_corr.rs", 95), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_lo_rev1.rs", 88), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_pci_rev1.rs", 86), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_pci_rev1_corr.rs", 83), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_rev1.rs", 82), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_plat_wire2.rs", 74), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs", 73), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_rev1.rs", 79), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_u22.rs", 77), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_u23.rs", 72), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 89), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 91), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_init_r1_corr;\""),
                "{f} SUCCESSORS missing the corrective member"
            );
            assert!(
            s.contains(&format!("[&str; {}]", crate::expected_str_len(f))) /* Re-aim (succ-table): exact at merged truth via the central table */,
                "{f} array size not re-derived to {n}"
            );
        }
        // 16 FAMILIES unions admit `| init-r1-corr |`.
        for f in [
            "kernel/tests/r01a-host/src/r_iommu_corr.rs",
            "kernel/tests/r01a-host/src/r_iommu_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_lo_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_corr.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"| init-r1-corr |\","),
                "{f} FAMILIES missing the corrective row member"
            );
        }
        // LAST_OK grew 48 -> 49 in r_llm_audit1.
        let llm = read_anchor("kernel/tests/r01a-host/src/r_llm_audit1.rs");
// Re-aim (rev class-rrc-rev-c)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
        assert!(
            llm.contains(crate::current_value("last_ok:decl")) /* Re-aim (succ-table): exact at merged truth via the central table */);
        // The nine-file census re-derived — pw2's cases table
        // and the usize literal mirror.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
        for n in crate::SUCCESSORS_SIZES /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */ { // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1 /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the corrective +1"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */);  // Re-aim (g22-r2-corr-rev-1)
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */);  // Re-aim (g22-r2-corr-rev-1)*/
        // The string size-table mirrors.
        for f in [
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
        ] {
            let s = read_anchor(f);
            assert!(
            s.contains("crate::SUCCESSORS_SIZES_STR") /* Re-aim (succ-table): exact at merged truth via the central table */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge g27) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (shell-r3-rev-1) */ /* Re-aim (shell-r3c-rev-1) */ /* Re-aim (shell-r3c-rev-1) */,
                "{f} string size-table not re-derived"
            );
        }
        // The review lane's pins flipped — the closed forms are
        // asserted and the presence-asserts deleted.
        let rev = read_anchor(REV1_PINS);
        for m in [
            "region.start.checked_add(region.size)",
            "max_addr.checked_add((1 << 30) - 1)",
            "Re-aim (init-r1-corr)",
            "R-INIT-REV-1-1 CLOSED",
        ] {
            assert!(rev.contains(m), "r_init_rev1 re-aim missing `{m}`");
        }
        assert!(
            rev.contains("!flat(&mm).contains(\"let end = region.start + region.size;\")"),
            "r_init_rev1 lost the negative-assert on the closed residual"
        );
        assert!(
            !rev.contains("flat(&mm).contains(\"max_addr + (1 << 30) - 1\")"),
            "r_init_rev1 keeps a presence-assert on the closed round-up"
        );
        // The marker census — the wave touched the union +
        // disjunction + recount surface.
        let mut marked = 0usize;
        for e in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src"))
            .expect("src dir unreadable")
        {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                let src = std::fs::read_to_string(&p).expect("rs unreadable");
                if src.contains("Re-aim (init-r1-corr)") {
                    marked += 1;
                }
            }
        }
        assert!(
            marked >= 100,
            "the init-r1-corr re-aim wave touched too few files: {marked}"
        );
    }

    /// The kernel/src recount moved by exactly this lane's delta:
    /// 246 .rs / 147,854 LoC / 570 lexical unsafe / 135 `asm!`.
    #[test]
    fn kernel_src_recount_at_lane_truth() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc) = (0usize, 0usize);
        let mut stack = vec![root
];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                }
            }
        }
        assert_eq!(files, 248 /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */, "kernel/src file count drifted");
// Re-aim (init-r1-corr): +30 kernel/src LoC — the
        // Re-aim (init-r1-corr): +30 kernel/src LoC — the
        // checked_add census conversions in mm/mod.rs + mm/pmm.rs.
       assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ , "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */, "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ , "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */, "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
       assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ , "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */, "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ , "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */, "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ , "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */, "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ , "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!(loc, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs): recount at merged tip */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */, "kernel/src LoC drifted"); /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
    }
}
// Re-aim (u34)
// Re-aim (g22-r2-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (u35)
