//! Phase 39.2-cycle (audit/39-2-cycle): the external adversarial audit
//! cycle's ruling pins — the structural assertions the cycle's report
//! rests on. Audit lanes fix nothing outside their own pins file; these
//! are the cells the verdict `findings-filed` stands on.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at the convention path
//!     (`docs/audits/AUDIT-REPORT-PHASE39-39.2.md`) and covers all six
//!     §4 surfaces (4.1–4.6) with a closing verdict line;
//!   * both findings carry the §9 entry fields — surface file:line,
//!     stream, reach, bound analysis, observability class, severity +
//!     trigger sketch;
//!   * the anchors the findings cite re-derive at HEAD by content
//!     search — the door arms, the consume sites, and the retention-
//!     parity reference the findings' bound claims rest on;
//!   * the pinned→current drift record exists (the `0978ca22` →
//!     `4955721` re-anchor table) and the removal's moot cites are
//!     recorded, not silently skipped;
//!   * this cycle's own ledger row lands at END of `## Ledger` and the
//!     sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-PHASE39-39.2.md";
    const BRIEF_MD: &str = "docs/audits/AUDIT-BRIEF-PHASE39-39.2.md";
    const PLAN_MD: &str = "PLAN-PHASE39.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-39-2.cmd.txt";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const BLK_RS: &str = "crates/virtio-blk-driver/src/main.rs";
    const QUEUE_RS: &str = "vmm_smoke/src/virtio/queue.rs";

    /// The report exists and covers each of the brief's six surfaces
    /// with a verdict — the coverage the cycle was commissioned for.
    #[test]
    fn report_present_with_six_surface_coverage_and_verdict() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "### 4.1",
            "### 4.2",
            "### 4.3",
            "### 4.4",
            "### 4.5",
            "### 4.6",
            "4955721",
            "0978ca22",
            "findings-filed",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
        // The verdict is a delivered one — never the pre-written HOLD.
        assert!(
            !report.contains("cycle pending\"") || report.contains("cycle delivered"),
            "the report must move the HOLD cell off `cycle pending`"
        );
    }

    /// Every finding carries the §9 entry fields: surface file:line,
    /// stream, reach, bound analysis (incl. the mandatory §6.4
    /// observability class), severity + a trigger sketch.
    #[test]
    fn findings_carry_all_s9_fields() {
        let report = read_anchor(REPORT_MD);
        for fid in ["F-39-2-A", "F-39-2-B"] {
            let start = report
                .find(&format!("#### {fid}"))
                .unwrap_or_else(|| panic!("report missing finding {fid}"));
            let body = &report[start..];
            let end = body.find("\n#### ").map(|e| start + e).unwrap_or(
                body.find("\n### ").map(|e| start + e).unwrap_or(report.len()),
            );
            let entry = &report[start..end.min(report.len())];
            for field in [
                "**surface:**",
                "**stream:**",
                "**reach:**",
                "**bound analysis:**",
                "**severity + trigger sketch:**",
                "**owner suggestion:**",
                "static-only",
            ] {
                assert!(
                    entry.contains(field),
                    "finding {fid} missing §9 field `{field}`"
                );
            }
        }
        // The observability-class vocabulary is the §6.4 set only.
        assert!(report.contains("K-or-HW-parked"), "report dropped the §6.4 labels");
    }

    /// The findings' load-bearing anchors re-derive at HEAD by content
    /// search — a stale cite would put the bound claim on a phantom.
    #[test]
    fn finding_anchors_rederive_at_head() {
        let syscall = read_anchor(SYSCALL_RS);
        // F-39-2-A: the virtio map leg — door arm + snapshot validator +
        // no-retention recorder all present.
        assert!(syscall.contains("SYS_VIRTIO_DMA_MAP"), "SYS_VIRTIO_DMA_MAP arm gone");
        assert!(
            syscall.contains("fn validate_dma_window"),
            "validate_dma_window gone"
        );
        assert!(
            syscall.contains("fn dma_map_and_record"),
            "dma_map_and_record gone"
        );
        let space = read_anchor(SPACE_RS);
        // Re-aim (corr-w25-fix-capspace-rev): F-39-2-A parity cite now
        // binds the healed saturating form -- the retained leg still
        // retains.
        assert!(
            space.contains("frame.dma_ref_count = frame.dma_ref_count.saturating_add(1)"),
            "the dma_domain_map retain leg (parity cite) gone"
        );
        // F-39-2-B: 39.2-corr re-aim — the wrap band the finding cites
        // (`off + D3_CHUNK_BYTES > 2048` at both consume sites) is
        // closed: checked arithmetic on both legs, zero unchecked adds
        // survive anywhere in the driver.
        let blk = read_anchor(BLK_RS);
        assert_eq!(
            blk.matches("off + d3::D3_CHUNK_BYTES").count(),
            0,
            "an unchecked `off + D3_CHUNK_BYTES` survives post-corr"
        );
        let hits = blk.matches("off.checked_add(d3::D3_CHUNK_BYTES)").count();
        assert!(hits >= 2, "STORE_CHUNK checked bound not on both legs");
        // 4.1 load-bearing fold anchors.
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("fn svm_exitcode_to_vmexit") && vm.contains("Unknown { raw }"),
            "the total SVM decoder folded into `Unknown{{raw}}` is gone"
        );
        let queue = read_anchor(QUEUE_RS);
        for needle in ["fn check_buffer", "fn walk_chain", "fn pop_avail"] {
            assert!(queue.contains(needle), "queue engine lost `{needle}`");
        }
    }

    /// The drift table and the moot-post-removal record exist — dead
    /// cites are recorded, never silently skipped.
    #[test]
    fn drift_table_and_moot_cites_recorded() {
        let report = read_anchor(REPORT_MD);
        for needle in [
            "drift table",
            "dead cite",
            "720ca22",
            "moot post-removal",
            "vmx.rs:1149",
            "vmx_exit_reason_to_vmexit",
        ] {
            assert!(report.contains(needle), "report drift record missing `{needle}`");
        }
        // The report cites the brief it discharges.
        let brief = read_anchor(BRIEF_MD);
        assert!(
            brief.contains("R-LDD-4"),
            "the engagement contract lost its adversary definition"
        );
    }

    /// This cycle's own row is the last `| 39.*` row before Sign-off,
    /// and the sidecar exists at the convention path.
    #[test]
    fn cycle_row_at_ledger_end_and_sidecar_present() {
        let plan = read_anchor(PLAN_MD);
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE39.md missing the ledger section")
            .split("## Sign-off")
            .next()
            .expect("ledger missing Sign-off tail");
        let mut saw = Vec::new();
        let mut cycle_row = "";
        for line in ledger.lines() {
            if line.starts_with("| 39") || line.starts_with("| G") {
                saw.push(line.split('|').nth(1).unwrap().trim().to_string());
                if line.starts_with("| 39.2-cycle |") || line.starts_with("| G") {
                    cycle_row = line;
                }
            }
        }
        // 39.2-corr re-aim (the 37.6 convention): the cycle's own
        // corrective row may append after it — the row still sits
        // second-to-last with only `39.2-corr` following.
        let cycle_idx = saw
            .iter()
            .position(|s| s == "39.2-cycle")
            .expect("the 39.2-cycle row is missing");
        assert_eq!(
            saw[cycle_idx..],
            ["39.2-cycle", "39.2-corr"],
            "only the corrective row may follow 39.2-cycle: {saw:?}"
        );
        assert!(!cycle_row.is_empty(), "the 39.2-cycle row is missing");
        for needle in ["audit 39-2:", "4955721", "findings-filed"] {
            assert!(
                cycle_row.contains(needle),
                "39.2-cycle row missing `{needle}`"
            );
        }
        assert!(
            repo_root().join(SIDECAR).exists(),
            "missing sidecar {SIDECAR}"
        );
    }
}
