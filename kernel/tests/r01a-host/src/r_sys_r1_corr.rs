//! r_sys_r1_corr — sys-r1-corr (corr/sys-r1-1): the REV-SYS-1
//! corrective. Both findings are report-shape (the review's verdict
//! 0c/0M/0m/2n carried zero code defects) — no `kernel/src` cell
//! moved on this lane. These pins freeze the post-fix truth:
//!   * F-SYS-REV-1-1: the "+7 `r_sys_corr1`" / "up from 3674" count
//!     cells are restated `+8` / `3671` wherever they are restatable —
//!     the a-sys-corr sidecar's PINS field and GATES tail, the
//!     `| a-sys-corr |` ledger row's count field, and the corrective
//!     report's pins/suite cells. `r_sys_corr1` really carries 8
//!     `#[test]` fns; 3679 = 3671 + 8 reconciles. The committed
//!     subject `652b3163` stands as history; the restated fields
//!     carry truth.
//!   * F-SYS-REV-1-2: the CapRights survivor's census anchor is
//!     `mod.rs` :2174 in both cells — the report's `~:2112`
//!     self-collided with its own `as usize` row (at :2112 sits
//!     `let len = frame.rsi as usize`), the ledger's `:2160` was a
//!     stray line.
//!   * no re-aim needed: no predecessor pin asserts the stale cells;
//!     `r_sys_rev1`'s findings-anchor pin already pins the 8-test
//!     census and the `CapRights::from_bits` site shape.
//!   * the `| sys-r1-corr |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/sys-r1-corr.cmd.txt";
    const CORR_SIDECAR: &str = "kernel/logs/solo-integration/a-sys-corr.cmd.txt";
    const CORR_REPORT: &str = "docs/corr/A-SYS-1-CORRECTIVE.md";
    const MY_REPORT: &str = "docs/corr/REV-SYS-1-CORRECTIVE.md";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_sys_corr1.rs";
    const SYS: &str = "kernel/src/syscall/mod.rs";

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

    fn ledger_row(name: &str) -> String {
        u_ledger()
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .find(|l| l.starts_with(&format!("| {name} |")))
            .unwrap_or_else(|| panic!("the {name} ledger row is missing"))
            .to_string()
    }

    /// F-SYS-REV-1-1 — every restatable count cell carries the true
    /// numbers: `r_sys_corr1` holds 8 `#[test]` fns (the
    /// counter-evidence itself), the sidecar reads `+8 r_sys_corr1`
    /// and `up from 3671`, the ledger row reads `+8 at lib.rs END`,
    /// and the report's pins/suite cells carry `+8` and the
    /// `3671 base + 8` lineage. Zero `+7`/`3674` cells survive in the
    /// restated surfaces.
    #[test]
    fn f_sys_rev_1_1_count_cells_restated() {
        let corr = read_anchor(CORR_PINS);
        assert_eq!(
            corr.matches("#[test]").count(),
            8,
            "r_sys_corr1 test census drifted — F-SYS-REV-1-1's substance"
        );
        let sidecar = flat(&read_anchor(CORR_SIDECAR));
        for needle in ["PINS:+8r_sys_corr1", "upfrom3671", "+8r_sys_corr1pins"] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        for stale in ["+7r_sys_corr1", "upfrom3674", "3674"] {
            assert!(
                !sidecar.contains(stale),
                "a stale count cell survives in the sidecar: `{stale}`"
            );
        }
        let row = ledger_row("a-sys-corr");
        assert!(row.contains("+8 at lib.rs END"), "ledger row's count field");
        assert!(
            !row.contains("+7 at lib.rs END"),
            "the +7 count cell survives in the ledger row"
        );
        let report = flat(&read_anchor(CORR_REPORT));
        for needle in ["+8newpost-fixpinsin`r_sys_corr1.rs`", "3671base+8"] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// F-SYS-REV-1-2 — the CapRights survivor's census anchor is
    /// `mod.rs` :2174 in both cells (line-exact: the anchor IS this
    /// finding's substance); `:2112` stays only in the report's
    /// `as usize` row; the ledger row no longer carries `:2160`.
    #[test]
    fn f_sys_rev_1_2_caprights_anchor_at_2174() {
        let sys = read_anchor(SYS);
        // Re-aim (a-fp-corr): F-FP-1-3's fix moved the MINT rights
        // decode to the try_from/decoder convention — the bare
        // `as u32` truncation is gone and the line-exact anchor now
        // lands on the a-fp-corr decode block.
        let line = sys
            .lines()
            .nth(2240)
            .expect("mod.rs shrank below :2174");
        assert!(
            line.contains("a-fp-corr"),
            "mod.rs:2241 no longer anchors the a-fp-corr decode: {line:?}"
        );
        let decode = sys
            .lines()
            .nth(2243)
            .expect("mod.rs shrank below the MINT decode");
        assert!(
            decode.contains("u32::try_from(frame.r10)"),
            "mod.rs:2244 is no longer the MINT rights decode: {decode:?}"
        );
        let report = read_anchor(CORR_REPORT);
        assert!(report.contains(":2174 `CapRights::from_bits(frame.r10 as u32)`"));
        assert!(
            !report.contains("~:2112 `CapRights::from_bits"),
            "the self-colliding ~:2112 anchor survives in the report"
        );
        // :2112 honestly remains — in the `as usize` row where it
        // belongs (`let len = frame.rsi as usize`).
        assert!(report.contains(":760, :2112, :3244"));
        let row = ledger_row("a-sys-corr");
        assert!(row.contains("`:2174` `CapRights::from_bits(frame.r10 as u32)`"));
        assert!(
            !row.contains(":2160"),
            "the stray :2160 anchor survives in the ledger row"
        );
    }

    /// This lane's corrective report exists at the convention path
    /// and carries both dispositions plus the committed-subject
    /// disposition line (immutable history; restated fields carry
    /// truth).
    #[test]
    fn r1_corrective_report_present() {
        let report = read_anchor(MY_REPORT);
        for needle in [
            "REV-SYS-1",
            "F-SYS-REV-1-1",
            "F-SYS-REV-1-2",
            "`652b3163`",
            "stands as history",
            ":2174",
        ] {
            assert!(report.contains(needle), "corrective report missing `{needle}`");
        }
    }

    /// The `| sys-r1-corr |` row is the LAST row of `## U-ledger`
    /// (successor-family whitelist admits `| sys` for the next sys-*
    /// lane) and the sidecar exists at the convention path carrying
    /// its fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with('|'))
            .collect();
        let pos = rows
            .iter()
            .position(|l| l.starts_with("| sys-r1-corr |"))
            .expect("the sys-r1-corr ledger row is missing");
        assert_eq!(
            rows.iter()
                .filter(|l| l.starts_with("| sys-r1-corr |"))
                .count(),
            1,
            "sys-r1-corr row duplicated"
        );
        for next_row in &rows[pos + 1..] {
            assert!(
                    // Re-aim (llm-rev-1): the review lane's `| llm-`
                    // family row lands at END — admitted here.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    next_row.starts_with("| shared-rev-1") || next_row.starts_with("| vfs-rev-1") ||
                    next_row.starts_with("| llm-") ||
                    next_row.starts_with("| audit-") ||
                    next_row.starts_with("| a-") ||
                    next_row.starts_with("| plat-") ||
                    next_row.starts_with("| pci-") ||
                    next_row.starts_with("| lo-") ||
                    next_row.starts_with("| arch-") ||
                    next_row.starts_with("| boot-") ||
                    next_row.starts_with("| cap-") ||
                    next_row.starts_with("| comp-") ||
                    next_row.starts_with("| corr") ||
                    next_row.starts_with("| i") ||
                    next_row.starts_with("| mem-") ||
                    next_row.starts_with("| sch") ||
                    next_row.starts_with("| sys") ||
                    next_row.starts_with("| u") ||
                    next_row.starts_with("| U") ||
                    next_row.starts_with("| contrib") ||
                    next_row.starts_with("| ulib-") ||
                    next_row.starts_with("| virt-") ||
                    next_row.starts_with("| vmm-") ||
                    next_row.starts_with("| cnode-") ||
                    next_row.starts_with("| tcb-") ||
                    next_row.starts_with("| g")
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || next_row.starts_with("| a-fp-corr |")
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || next_row.starts_with("| fp-rev-1 |") || next_row.starts_with("| shell-rev-1 |") /* Re-aim (shell-rev-1) */
                    || next_row.starts_with("| evid-rev-1 |")
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || next_row.starts_with("| a-shell-corr |")
                    || next_row.starts_with("| evid-r1-corr |")
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || next_row.starts_with("| a-vfs2-corr |")
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || next_row.starts_with("| vfs2-rev-1 |")
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || next_row.starts_with("| audit-init-1 |")
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || next_row.starts_with("| a-init-corr |")
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || next_row.starts_with("| vfs3-rev-1 |")
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-rev-1 |")
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U30 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |"),
                    "an unexpected U-ledger row follows sys-r1-corr: {next_row:?}"
    );
        }
        let row = rows[pos];
        for needle in [
            "corr/sys-r1-1",
            "corr a-sys-r1:",
            "REV-SYS-1-CORRECTIVE.md",
            "F-SYS-REV-1-1",
        ] {
            assert!(row.contains(needle), "sys-r1-corr row missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "sys-r1-corr",
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/sys-r1-1",
            "COMMITS:",
            "SCOPE:",
            "METHOD:",
            "PINS:",
            "GATES:",
            "VERDICT:",
        ] {
            assert!(sidecar.contains(field), "sidecar missing `{field}`");
        }
    }
}
