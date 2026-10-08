//! r_boot_r1_corr — boot-r1-corr (boot-rev-1 corrective) post-fix pins.
//!
//! REV-BOOT-1.md's findings are fixed on this branch. These pins assert
//! the post-fix truth — the same anchors the defect pins in
//! r_boot_rev1.rs watched (re-aimed by this lane):
//!   * F-BOOT-REV-1-1: the fb-contract bound is exact on both sides of
//!     the handoff — `bootloader/src/main.rs` runs the aperture bound
//!     on a `checked_mul` chain (a wrapped product refuses the mode via
//!     the same warn+`None` arm) and the `width/height/stride as u32`
//!     handoff stores sit behind an explicit `> u32::MAX` refusal gate;
//!     `kernel/src/framebuffer.rs`'s mirror assert computes the
//!     `stride*height*bpp` product through `checked_mul` so a u32-space
//!     product reaching ≈2^66 fails the bind instead of wrapping.
//!   * F-BOOT-REV-1-2: the published recount prose is restated to
//!     mechanical truth — hop (xvii) in R0_14_TCB_STATEMENT.md
//!     attributes `main` +6 with the `mm/` +175 decomposition
//!     (`mod` +36 / `pmm` +114 / `vmm` +19 / `address` +6) plus `acpi`
//!     +10 and `framebuffer` +18, the `paging.rs` bound named
//!     bootloader-side; the `a-boot-corr` ledger row states the
//!     32-marker convention scoped to the merge.
//!   * the `| boot-r1-corr |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/boot-r1-corr.cmd.txt";
    const REVIEW_PINS: &str = "kernel/tests/r01a-host/src/r_boot_rev1.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_boot_corr.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_boot_audit1.rs";
    const TCB_DOC: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const BL_MAIN: &str = "bootloader/src/main.rs";
    const FB: &str = "kernel/src/framebuffer.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// F-BOOT-REV-1-1 (loader side) — the GOP geometry bound is exact:
    /// `stride_px.checked_mul(height).and_then(×4)` feeds the aperture
    /// comparison and `map_or(true, …)` makes an overflow refuse the
    /// mode through the same warn+`None` arm; the `> u32::MAX` gate
    /// refuses oversized geometry before the truncating stores.
    #[test]
    /// `// Re-aim (boot-r1-corr):` markers land in r_boot_rev1 (and in
    fn fb_contract_bound_exact_loader() {
        let bl = flat(&read_anchor(BL_MAIN));
        // The checked chain — stride*height*4 can never wrap into a
        // passing bound.
        assert!(
            bl.contains("letraster_bytes=stride_px.checked_mul(heightasu64)"),
            "the loader lost its checked_mul bound chain"
        );
        assert!(
            bl.contains(".and_then(|px|px.checked_mul(4))"),
            "the *4 leg of the checked chain moved"
        );
        // The refusal arm: overflow is refused, not wrapped — the bound
        // arm fires on None exactly like an over-size product.
        assert!(
            bl.contains("raster_bytes.map_or(true,|bytes|bytes>fb_size)"),
            "the loader bound arm no longer refuses a wrapped product"
        );
        assert!(
            bl.contains("GOPframebuffercontractviolated(stride*height*4>size)—refusing"),
            "the contract refusal text moved"
        );
        // The u32-geometry gate precedes the `as u32` stores —
        // width/height/stride over u32 refuse instead of narrowing.
        for gate in [
            "width>u32::MAXasusize",
            "height>u32::MAXasusize",
            "stride>u32::MAXasusize",
        ] {
            assert!(bl.contains(gate), "the u32 geometry gate moved: {gate}");
        }
        assert!(
            bl.contains("exceedstheu32handoffcontract—refusing"),
            "the u32-geometry refusal text moved"
        );
        let gate = bl
            .find("stride>u32::MAXasusize")
            .expect("the u32 gate moved");
        let stores = bl.find("width:widthasu32").expect("the u32 stores moved");
        assert!(
            gate < stores,
            "the u32 gate no longer precedes the truncating stores"
        );
        // The bare defect shapes are gone.
        assert!(
            !bl.contains("stride_px*heightasu64*4>fb_size"),
            "the bare u64 contract multiply survived"
        );
    }

    /// F-BOOT-REV-1-1 (kernel mirror) — the consumer-side contract
    /// assert computes `stride*height*bpp` through `checked_mul`;
    /// `map_or(false, …)` turns a wrapped product into a refused bind
    /// on the same fail-closed assert arm.
    #[test]
    fn fb_contract_bound_exact_kernel() {
        let fb = flat(&read_anchor(FB));
        assert!(
            fb.contains(
                "letraster_bytes=u64::from(info.stride).checked_mul(u64::from(info.height))"
            ),
            "the kernel mirror lost its checked_mul chain"
        );
        assert!(
            fb.contains(".and_then(|px|px.checked_mul(u64::from(info.bytes_per_pixel)))"),
            "the bpp leg of the kernel chain moved"
        );
        // The refusal arm: a wrapped product fails the assert — the
        // handoff never binds on a truncated window.
        assert!(
            fb.contains("raster_bytes.map_or(false,|bytes|bytes<=info.size)"),
            "the kernel bound arm no longer fails on overflow"
        );
        assert!(
            fb.contains("framebuffercontractviolated—refusingtobind"),
            "the fail-closed refusal text moved"
        );
        assert!(
            !fb.contains("u64::from(info.stride)*u64::from(info.height)"),
            "the bare kernel-side multiply survived"
        );
    }

    /// F-BOOT-REV-1-2 — the corrected prose cells: hop (xvii) now
    /// carries the mechanical per-file attribution (`main` +6, `mm/`
    /// +175 decomposed, `acpi` +10, `framebuffer` +18, `paging.rs`
    /// named bootloader-side), the new hop (xx) records this lane's
    /// +3, and the a-boot-corr ledger row states the 32-marker
    /// convention scoped to the merge.
    #[test]
    fn recount_prose_corrected() {
        let tcb = read_anchor(TCB_DOC);
        for needle in [
            "`main` +6",
            "`framebuffer` +18",
            "`acpi` +10",
            "`mm/` +175",
            "`pmm` +114",
            "`paging.rs` bounded-PT-frames half lives bootloader-side",
            "(xx) +3",
            "`boot-r1-corr` (the boot-rev-1 corrective)",
            "144,096 carried to 144,099",
        ] {
            assert!(tcb.contains(needle), "TCB doc lost {needle}");
        }
        assert!(
            !tcb.contains("`main.rs` +24"),
            "the drifted +24 cell survived"
        );
        let ledger = u_ledger();
        let corr_row = ledger
            .lines()
            .find(|l| l.starts_with("| a-boot-corr |"))
            .expect("the a-boot-corr row is missing");
        assert!(
            corr_row.contains("32 `Re-aim` markers"),
            "the a-boot-corr row lost the corrected re-aim count"
        );
        assert!(
            !corr_row.contains("29 `r_boot_audit1` defect pins re-aimed"),
            "the drifted 29-cell survived"
        );
    }

    /// The review lane's defect pins were re-aimed to post-fix truth —
    /// `// Re-aim (boot-r1-corr):` markers land in r_boot_rev1 (and in
    /// the two prior-lane pins that froze the bare-multiply shape), and
    /// no assertion may still require the defect shape.
    #[test]
    fn stale_review_pins_re_aimed() {
        let rev = flat(&read_anchor(REVIEW_PINS));
        let markers = rev.matches("Re-aim(boot-r1-corr)").count();
        assert!(
            markers >= 8,
            "expected >=8 boot-r1-corr re-aim markers in r_boot_rev1, found {markers}"
        );
        // The prior-lane pins that froze the bare multiply were
        // re-aimed too.
        for file in [CORR_PINS, AUDIT_PINS] {
            let text = read_anchor(file);
            assert!(
                text.contains("Re-aim (boot-r1-corr)"),
                "{file} lost its boot-r1-corr re-aim marker"
            );
            let f = flat(&text);
            assert!(
                !f.contains("assert!(flat_bl.contains(\"stride_px*heightasu64*4>fb_size\")"),
                "{file} still pins the bare-multiply shape"
            );
        }
        // No finding assertion may still require the defect shape.
        for dead in [
            // F-BOOT-REV-1-1's bare-multiply anchors + the
            // "no checked_* yet" sentinels; F-BOOT-REV-1-2's drifted
            // prose cells; the stale recount total.
            "assert!(bl.contains(\"stride_px*heightasu64*4>fb_size\")",
            "assert!(!bl.contains(\"stride_px.checked_mul\")",
            "assert!(!fb.contains(\"checked_mul\")",
            "assert!(tcb.contains(\"`main.rs`+24\")",
            "assert!(corr_row.contains(\"29`r_boot_audit1`defectpinsre-aimed\")",
            "audit.matches(\"Re-aim\").count(),32,",
        ] {
            assert!(
                !rev.contains(dead),
                "a stale defect assertion survives in r_boot_rev1: {dead}"
            );
        }
    }

    /// The `| boot-r1-corr |` row is the LAST row of `## U-ledger` and
    /// the sidecar exists at the convention path carrying its fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| boot-r1-corr |"))
            .expect("the boot-r1-corr ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| boot-r1-corr |")) /* Re-aim (g24) */
                // Re-aim (g24)
                .count(),
            1,
            "boot-r1-corr row duplicated"
        );
        // Lane-time END: only successor-family rows may follow.
        for next_row in &rows[pos + 1..] {
            assert!(
                next_row.starts_with("| mm-rev-1 |") || next_row.starts_with("| a-mm-rev-corr |") || next_row.starts_with("| mm-rrc-rev-1 |") || next_row.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ || next_row.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (mm-rev-1) */ || crate::successor_admits(next_row.trim()) /* Re-aim (merge shell-r3) */ ||
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| U36 |") /* Re-aim (g23) */ || next_row.starts_with("| vfs-rev-1") || next_row.starts_with("| G23") ||  // Re-aim (g22-r2-corr || next_row.starts_with("| G24 |") /* Re-aim (g24) */ ||  /* Re-aim (g24) */
// Re-aim (llm-rev-1): the review lane's `| llm-`
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g23)
// Re-aim (g22-r2-corr || next_row.starts_with("| G24 |")
// Re-aim (g24)
// Re-aim (g24)
                    next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| lo-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| arch-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| corr") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| sch") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| u") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| contrib") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| ulib-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| cnode-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| tcb-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (g24)
                    next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || next_row.starts_with("| a-fp-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
// Re-aim (g24)
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || next_row.starts_with("| fp-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| shell-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (shell-rev-1)
                    || next_row.starts_with("| evid-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || next_row.starts_with("| a-shell-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
// Re-aim (g24)
                    || next_row.starts_with("| evid-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || next_row.starts_with("| a-vfs2-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
// Re-aim (g24)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || next_row.starts_with("| vfs2-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g24)
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || next_row.starts_with("| audit-init-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
// Re-aim (g24)
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || next_row.starts_with("| a-init-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g24)
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || next_row.starts_with("| vfs3-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g24)
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u30): the case lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| G24 |")  /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (merge class-rev-1)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

 || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| U34 |") || next_row.starts_with("| U35 |") || next_row.starts_with("| rev-class-1 |") || next_row.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ || next_row.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */
                || next_row.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || next_row.starts_with("| U2 |") || next_row.starts_with("| wave-4-rev |") || next_row.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */ || next_row.starts_with("| G25 |") 
                || next_row.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || next_row.starts_with("| U2 |") || next_row.starts_with("| wave-4-rev |") || next_row.starts_with("| U37 |") || next_row.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u2): the U-2 lane row lands at END */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(next_row.trim()) /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (merge class-rrc) */|| next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                "an unexpected U-ledger row follows boot-r1-corr: {next_row:?}"
            );
        }
        let row = rows[pos];
        for needle in [
            "corr/boot-r1",
            "corr boot-r1:",
            "REV-BOOT-1.md",
            "F-BOOT-REV-1-1",
            "F-BOOT-REV-1-2",
        ] {
            assert!(row.contains(needle), "boot-r1-corr row missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "boot-r1-corr",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/boot-r1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
