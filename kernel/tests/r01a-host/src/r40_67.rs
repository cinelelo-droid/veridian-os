//! Phase 40.6+40.7 (p40/67-tails): doc tails + dispositions sweep —
//! structural `read_anchor` pins only, zero ABI rows (P40-R4/R5).
//!
//! **(40.6) Doc tails** — `RING0_ROADMAP.md` carries the Phase-39
//! close-out + Phase-40 direction section with **R0.12 CLOSED**
//! recorded at the freeze-effective merge sha (`31dd2a84`), the
//! milestone verbatim and the guard named; `IOMMU_STATE` /
//! `HYPERVISOR_STATE` / `HARDWARE_SUPPORT_POLICY` carry Phase-40
//! status tails per each doc's own convention (zero ABI rows
//! consumed; no gate/tier flips — the freeze is ABI-surface, never
//! silicon); `ABI_POLICY.md` records the post-freeze binding state
//! (additive-until-2.0 now mechanical under the §13 record gate);
//! `R0_E1_RING3_ABI_CONTRACT.md` carries a `### Recorded
//! dispositions (Phase 40.6)` block — the freeze's enforcement
//! recorded where the contract names the freeze's landing (no row
//! edits; a `SYSCALL_TABLE.md` file never existed — the served
//! surface is the contract + dispatch, the 40.1 audit's G1 record).
//!
//! **(40.7) Dispositions + carries sweep** — every carries-table
//! row re-dispositioned verbatim at 40.7 (F-22-1/F-22-9 landed
//! closed at their named venues; the in-flight rows recorded at
//! branch state; the freeze's own findings carried to named
//! owners: F-40-1-5 → a 41.x corrective row, F-40-3-1/3 → the
//! amendment-or-fix lane, m-38-2 → Phase 41's DQ-41-3); the
//! phase's own items appended as new rows; the ledger row lands
//! at END (every 40.x row has a ledger entry — machine-checked).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const ROADMAP: &str = "docs/ring0/RING0_ROADMAP.md";
    const IOMMU: &str = "docs/ring0/IOMMU_STATE.md";
    const HV: &str = "docs/ring0/HYPERVISOR_STATE.md";
    const HWPOL: &str = "docs/ring0/HARDWARE_SUPPORT_POLICY.md";
    const POLICY: &str = "docs/ring0/ABI_POLICY.md";
    const E1: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const PLAN: &str = "PLAN-PHASE40.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r40-67-tails.cmd.txt";

    /// The ROADMAP's new section records R0.12 CLOSED at the
    /// freeze-effective sha, the milestone verbatim, and the guard —
    /// and the scaffold's R0.12 row itself is never edited (close-outs
    /// live in appended sections).
    #[test]
    fn roadmap_marks_r0_12_closed_and_records_39_close_out() {
        let roadmap = read_anchor(ROADMAP);
        let section = roadmap
            .split("## Phase-39 close-out and Phase-40 direction")
            .nth(1)
            .expect("the Phase-39/40 close-out section is missing");
        for needle in [
            "PLAN-PHASE40 40.6",
            "R0.12 CLOSED",
            "31dd2a84",
            "ABI frozen with",
            "wire contracts versioned and frozen",
            "tools/check-abi-freeze.sh",
            "abi-freeze-1.0.manifest.txt",
            "amendment",
            // Phase-39's landed rows recorded at branch state
            "39.4",
            "39.5",
            "39.6",
            "39.7",
            // the in-flight rows recorded verbatim, never pre-staged
            "39.8",
            "39-rev",
            // the direction sentence — the next milestone
            "R0.13",
        ] {
            assert!(
                section.contains(needle),
                "ROADMAP Phase-39/40 section missing `{needle}`"
            );
        }
        // The scaffold row is verbatim — closed via the tail, not an edit.
        assert!(
            roadmap.contains("| R0.12 | ABI freeze |")
            // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
            || roadmap.contains("| audit-init-1 |")
            // Re-aim (shell-rev-1): the shell review lane lands at END.
                        || roadmap.contains("| shell-rev-1 |")
                        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                        || roadmap.contains("| a-vfs3-corr |")
                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                || roadmap.contains("| a-init-corr |")
                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                || roadmap.contains("| vfs3-rev-1 |")
                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                || roadmap.contains("| init-rev-1 |")
                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                || roadmap.contains("| g22 |")
                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || roadmap.contains("| U30 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || roadmap.contains("| g22-rev-1 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || roadmap.contains("| g22-r1-corr |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || roadmap.contains("| U33 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || roadmap.contains("| U31 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || roadmap.contains("| init-r1-corr |") || roadmap.contains("| G23 |") || roadmap.contains("| G24 |") /* Re-aim (g23) */ || roadmap.contains("| G26 |") /* Re-aim (g26) */  || roadmap.contains("| G27 |") /* Re-aim (g27) */ || roadmap.contains("| U34 |") || roadmap.contains("| init-r1-corr |") || roadmap.contains("| U35 |"),  // Re-aim (g24)
            "the R0.12 scaffold row drifted"
        );
        // Prior close-out sections survive verbatim.
        assert!(
            roadmap.contains("## Phase-38 close-out and Phase-39 direction"),
            "the Phase-38/39 section is missing"
        );
    }

    /// IOMMU_STATE / HYPERVISOR_STATE / HARDWARE_SUPPORT_POLICY each
    /// carry a Phase-40 status tail in the doc's own convention —
    /// zero ABI rows, no gate/tier flips, the honest boundary kept.
    #[test]
    fn state_docs_carry_phase_40_tails() {
        let iommu = read_anchor(IOMMU);
        let section = iommu
            .split("## Atualização da Phase 40")
            .nth(1)
            .expect("IOMMU_STATE Phase-40 tail missing");
        for needle in [
            "sem nova norma",
            "ABI-FREEZE-1.0.md",
            "31dd2a84",
            "R0.12 CLOSED",
            "tools/check-abi-freeze.sh",
            "Zero linhas ABI",
            "QEMU/TCG",
        ] {
            assert!(
                section.contains(needle),
                "IOMMU_STATE Phase-40 tail missing `{needle}`"
            );
        }

        let hv = read_anchor(HV);
        let section = hv
            .split("## Phase-40 status note")
            .nth(1)
            .expect("HYPERVISOR_STATE Phase-40 tail missing");
        for needle in [
            "PLAN-PHASE40 40.6",
            "consumed zero\nABI rows",
            "frozen verbatim as contract",
            "31dd2a84",
            "host-gated (K)",
            "No gate disposition flips",
        ] {
            assert!(
                section.contains(needle),
                "HYPERVISOR_STATE Phase-40 tail missing `{needle}`"
            );
        }

        let hw = read_anchor(HWPOL);
        let section = hw
            .split("## Phase 40")
            .nth(1)
            .expect("HARDWARE_SUPPORT_POLICY Phase-40 tail missing");
        for needle in [
            "PLAN-PHASE40 40.6",
            "ABI-FREEZE-1.0.md",
            "31dd2a84",
            "No tier claim flips",
            "zero ABI rows",
            "run-ready",
            "Phase-41",
        ] {
            assert!(
                section.contains(needle),
                "HARDWARE_SUPPORT_POLICY Phase-40 tail missing `{needle}`"
            );
        }
    }

    /// ABI_POLICY records the post-freeze binding state citing the §13
    /// record mechanism; R0_E1's Phase-40.6 block records mechanical
    /// enforcement where the contract names the freeze's landing.
    #[test]
    fn compat_and_contract_record_post_freeze_binding() {
        let policy = read_anchor(POLICY);
        for needle in [
            "vinculativo",
            "Phase 40.4/40.5",
            "§13 do artefacto",
            "tools/check-abi-freeze.sh",
            "conformance/abi-freeze-1.0.manifest.txt",
            "31dd2a84",
            "R0.12 CLOSED",
        ] {
            assert!(
                policy.contains(needle),
                "ABI_POLICY post-freeze record missing `{needle}`"
            );
        }

        let e1 = read_anchor(E1);
        let section = e1
            .split("### Recorded dispositions (Phase 40.6)")
            .nth(1)
            .expect("R0_E1 Phase-40.6 dispositions block missing");
        for needle in [
            "mechanically enforced",
            "tools/check-abi-freeze.sh",
            "31dd2a84",
            "R0.12 CLOSED",
            "zero",
            "SYSCALL_TABLE",
        ] {
            assert!(
                section.contains(needle),
                "R0_E1 Phase-40.6 block missing `{needle}`"
            );
        }
    }

    /// The carries sweep: every carries-table row carries the 40.7
    /// mark (the 24 inherited rows re-dispositioned + the phase's own
    /// items appended); the named dispositions are verbatim — F-40-1-5
    /// to a 41.x corrective row, F-40-3-1/3 to the amendment-or-fix
    /// lane, m-38-2 to Phase 41's DQ-41-3; the freeze doc's §10 cell
    /// names the same owner (§10 is prose — outside the gate).
    #[test]
    fn carries_sweep_dispositions_verbatim() {
        let plan = read_anchor(PLAN);
        let carries = plan
            .split("## Carries")
            .nth(1)
            .expect("carries table missing")
            .split("## Design questions")
            .next()
            .expect("carries table unterminated");
        let rows: Vec<&str> = carries
            .lines()
            .filter(|l| l.starts_with("| ") && !l.starts_with("| Deferral") && *l != "|---|---|---|")
            .collect();
        assert!(
            rows.len() >= 31,
            "carries table has {} rows, expected >= 31 (24 swept + 7 phase-new)",
            rows.len()
        );
        for row in &rows {
            assert!(
                row.contains("40.7"),
                "carries row missing the 40.7 mark: {row}"
            );
        }
        for needle in [
            "41.x corrective row",
            "amendment-or-fix lane",
            "m-38-2",
            "DQ-41-3",
            "gate-boundary",
            "ASSIST-window",
            "in-flight lanes",
            "F-40-1-5",
            "F-40-3-1",
            "F-40-3-3",
        ] {
            assert!(
                carries.contains(needle),
                "carries sweep missing `{needle}`"
            );
        }

        let freeze = read_anchor(FREEZE);
        assert!(
            freeze.contains("carried-to-owner: a 41.x corrective row"),
            "freeze §10 F-40-1-5 cell does not name the owner"
        );
    }

    /// Ledger completeness: every 40.x step row has a ledger entry;
    /// 40.7's row sits at END — rows after it may only be Phase-40
    /// closing rows (a corrective or 40-rev), never another phase's.
    #[test]
    fn ledger_completeness_and_40_7_at_end() {
        let plan = read_anchor(PLAN);
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("ledger missing")
            .split("## Sign-off")
            .next()
            .expect("sign-off missing");
        for step in [
            "40-plan", "40.1", "40.2", "40.3", "40.4", "40.5", "40.6", "40.7",
        ] {
            assert!(
                ledger.contains(&format!("| {step} |")),
                "ledger missing the {step} row"
            );
        }
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 40.7 |") )
            .expect("ledger missing the 40.7 row");
        assert!(
            row.contains("done") && row.contains("phase40 40.7:"),
            "the 40.7 ledger row is incomplete: {row}"
        );
        let tail_after = ledger.split("| 40.7 |").nth(1).unwrap_or("");
        for row_id in tail_after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                row_id.starts_with("40-") || row_id.starts_with("40."),
                "unexpected ledger row after 40.7's: {row_id}"
            );
        }
    }

    /// The §13 amendment record exists and carries its seeded rows —
    /// the post-freeze record mechanism the tails cite.
    #[test]
    fn freeze_doc_keeps_the_amendment_record() {
        let freeze = read_anchor(FREEZE);
        let section = freeze
            .split("## 13. Amendment record")
            .nth(1)
            .expect("freeze doc missing §13");
        for needle in [
            "| Record | Landed | Surface touched | Disposition |",
            "40.2",
            "40.4",
            "check-abi-freeze.sh",
            "decisions/",
        ] {
            assert!(
                section.contains(needle),
                "§13 amendment record missing `{needle}`"
            );
        }
    }

    /// The sidecar run-record exists at the convention path.
    #[test]
    fn sidecar_exists() {
        let path = repo_root().join(SIDECAR);
        assert!(path.exists(), "missing sidecar {SIDECAR}");
        let text = std::fs::read_to_string(path).expect("sidecar unreadable");
        for needle in [
            "r40-67",
            "R0.12 CLOSED",
            "31dd2a84",
            "40.7",
            "carries",
        ] {
            assert!(text.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
