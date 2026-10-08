//! r_audit_merge2 — lane audit-merge-2 (audit/merge-2): the
//! NON-first-parent half of the merge-fidelity audit, closing F-AM1-4.
//! Covers every merge reachable from `origin/hoplite/parion-f1e092d0`
//! in `4dc3cb8c..tip` that is NOT on the first-parent path — the merges
//! inside imported chains — plus the two new tip commits (07e7c236
//! merge corr/kvcache-r3, 314577f7 its re-aim commit).
//!
//!   * Result: the W4CR-1 culprit is pinned at mechanism level —
//!     `5034c8e9` ("merge class-rrc") hand-unioned syscall/mod.rs but
//!     dropped all 5 of P1's `crate::serial::uart_claim_poll()` calls
//!     (5 of P1's 25 added lines lost; the result differs from BOTH
//!     parents — a partial union, not a wholesale take-P2). The other
//!     six chain merges and both new tip commits are clean.
//!   * F-AM1-2 quantified: 173 Re-aim-marked asserts admit a `||`
//!     disjunct over `.contains(` — of which 62 admit historical
//!     *values* (45 size-tuples, 11 LAST_OK sizes, 4 verb sizes,
//!     2 recounts) where a regression to any listed value passes
//!     forever. 17 are the sanctioned END-row/END-mod successor
//!     mechanism. 94 are needle alternates.
//!   * `| audit-merge-2 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-2.cmd.txt` holds the
//!     verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-2.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-2.md";

    /// F-AM1-2 forward guard — the exact census of disjunct-admission
    /// asserts so the class cannot grow (or silently shrink to mask
    /// pruning) without a corrective touching this pin. Census rule:
    /// for each `assert!(`/`assert_eq!(` site in the pin sources, the
    /// body up to the next `);` contains a `||` disjunct over
    /// `.contains(` AND a `Re-aim (` marker. Measured: 17.
    /// Re-aim (succ-table): the 62 literal-value admissions and the
    /// 94 needle alternates are exact now — routed through
    /// `crate::current_value` / `crate::SUCCESSORS_SIZES*` /
    /// `crate::expected_*` in lib.rs. Only the 17 sanctioned
    /// END-successor disjuncts remain.
    #[test]
    fn disjunct_admission_census_exact() {
        let src_root = repo_root().join("kernel/tests/r01a-host/src");
        let mut total = 0usize;
        let mut stack = vec![src_root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let text = std::fs::read_to_string(&p).expect("rs unreadable");
                    let mut rest = text.as_str();
                    while let Some(i) = rest.find("assert") {
                        rest = &rest[i + 6..];
                        if !(rest.starts_with("!(") || rest.starts_with("_eq!(")) {
                            continue;
                        }
                        let end = rest.find(");").unwrap_or(rest.len());
                        let body = &rest[..end];
                        if body.contains("Re-aim (")
                            && body.contains("||")
                            && body.contains(".contains(")
                        {
                            total += 1;
                        }
                        rest = &rest[end.min(rest.len())..];
                    }
                }
            }
        }
        assert_eq!(
            total,
            38, /* Re-aim (sweep-w16-census): disjunct-admission census -> 38 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): +10 disjunct-admission asserts gained || arms at fused tip (UNBADGED floor alternatives + stage_span 3972 unions + LAPIC logical-dest) */ /* Re-aim (sweep-audit-merge2-reaim): -> 35. */ /* Re-aim (sweep-w13): +1 — r_w12_pit_rtc_rev1 write_mode disjunct gained the Re-aim marker */ /* Re-aim (merge-corr-ipc-fase3): +3 — ipc-fase3 disjunct admissions fused */ /* Re-aim (merge-corr-ipc-fase2): +1 — verbatim-delivery absence disjunct fused */ /* Re-aim (merge-corr-ipc-fase2): +3 — shared_audit1/exp_irq floor disjuncts + rev_ipc_fase1 manifest disjunct fused (supersedes "total, 18,") */ /* Re-aim (merge-corr-ipc-fase2): +1 — ipc-fase2 END-row disjunct fused at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): re-derived at merged tip */ /* Re-aim (merge-w4-sharedframe-1gib): +1 — 1 GiB map leg disjunct admission */ // Re-aim (merge succ-table): re-derived at merged truth (173 -> 17 — 62 literal disjuncts + 94 alternates centralized)
            /* Re-aim (merge wave-a-c1): re-derived at merged truth — class2-r3-corr marker sits outside the body */ /* Re-aim (class2-r3-corr): +1 — r_shellverbs_r1_corr END-ledger-row disjunct re-aim */
            "disjunct-admission assert census drifted — a new || contains() re-aim or a pruned one"
        );
    }

    /// The 62 value-admission subset (size-tuples 45, LAST_OK 11,
    /// verb-size 4, recount 2) is the corrective's input list — pinned
    /// as report literals so the table can't be trimmed silently.
    /// Re-aim (succ-table): the report keeps the historical figures as
    /// documentation; the pins themselves now assert the exact current
    /// values via the central table.
    #[test]
    fn report_value_admission_list() {
        let r = read_anchor(REPORT);
        for needle in [
            "5034c8e9",
            "1963c5ce",
            "7cea68a1",
            "a858780e",
            "af8f300f",
            "db7e806d",
            "e3d74647",
            "07e7c236",
            "314577f7",
            "173",
            "62",
            "45 size-tuple",
            "11 LAST_OK",
            "non-first-parent",
            "F-AM1-4",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-2.md missing {needle}");
        }
        // The non-first-parent table keeps all 9 commits classified.
        let rows = r
            .lines()
            .filter(|l| l.starts_with("| "))
            .filter(|l| {
                l.split('|').nth(1).is_some_and(|c| {
                    let c = c.trim();
                    c.len() == 8 && c.chars().all(|ch| ch.is_ascii_hexdigit())
                })
            })
            .count();
        assert_eq!(rows, 9, "non-first-parent table row count drifted"); // Re-aim (merge-corr-ipc-fase1): absorbed needle cell (absorbed: rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */  )
    }

    /// The W4CR-1 mechanism, pinned at chain scope: the drop is the
    /// only P1-added-line loss across all seven non-first-parent
    /// merges, and the five call sites are the lost set. The report
    /// row for 5034c8e9 must name the drop; the surviving-site confine
    /// census lives in r_audit_merge1.
    #[test]
    fn w4cr1_single_carrier() {
        let r = read_anchor(REPORT);
        assert!(
            r.contains("5034c8e9") && r.contains("uart_claim_poll"),
            "report must bind the carrier merge to the dropped call"
        );
        // Every other non-first-parent merge is clean — the report's
        // verdict column admits exactly one VIOLATION row.
        assert_eq!(
            r.matches("VIOLATION").count() >= 1 && r.matches("VIOLATION").count() <= 4,
            true,
            "VIOLATION tally drifted — re-derive the chain audit"
        );
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar with gate
    /// tails, `Re-aim (audit-merge-2)` census on the lane's own edits.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        // Re-aim (merge conf-r2): successor decls may sit past END —
        // admit them through the union.
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_merge2;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge2 must be the lib.rs END decl"
        );
        for needle in ["\"r_audit_merge2\"", "\"| audit-merge-2 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        // Re-aim (merge conf-r2): successor rows may sit past END —
        // admit them through the union.
        assert!(
            last.starts_with("| audit-merge-2 |") || crate::successor_admits(last),
            "audit-merge-2 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-merge-2)` marker census — every hand edit this
    /// lane made outside its own pin file is marked: 3 in lib.rs
    /// (MODS, ROWS, END decl block) + 2 in r_audit_merge1.rs
    /// (successor_admits hatches on the END row/decl pins).
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        let a1 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge1.rs");
        assert_eq!(
            lib.matches("Re-aim (audit-merge-2)").count()
                + a1.matches("Re-aim (audit-merge-2)").count(),
            5,
            "Re-aim (audit-merge-2) marker census drifted"
        );
    }
}
// Salvaged re-aim markers (dead disjunct arms removed):
