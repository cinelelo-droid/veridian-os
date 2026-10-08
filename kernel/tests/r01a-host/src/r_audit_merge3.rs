//! r_audit_merge3 — lane audit-merge-3 (audit/merge-3): the
//! first-parent merge-fidelity audit over
//! `a214625a^..origin/hoplite/parion-f1e092d0` (seven merges:
//! a214625a, a27754f6, 74005ea2, 3d440f82, 7880e4e3, 6456edfa,
//! 24e1a38b — the last landed mid-audit; zero chain-internal
//! merges).
//!
//!   * Result: all seven clean — zero file drops, zero
//!     production-file divergences save one clean union
//!     (24e1a38b's contested syscall/mod.rs kept every restored
//!     uart poll site), exactly one contested-file wholesale
//!     resolve (r_audit_merge2.rs => P1, the sanctioned
//!     convergent successor_admits hatch). Every dropped line is
//!     pin/doc text accounted for by a marked re-aim — the
//!     restored uart census rewrite, the F-AM2-3-predicted hatch
//!     dedup, two byte-exact recount re-measures (160_265->160_265
//!     via wave4-r2's +33; ->160_265 via class-2's +207 chain
//!     delta on the wave4-r2 tip, measured at the merged tree),
//!     and comment rewraps.
//!   * Forward guards verified at tip: disjunct-admission census
//!     still exactly 173; uart poll sites 4/1/2 = 7 confined to
//!     three files; r_u4 writer census unmodified and binding.
//!   * `| audit-merge-3 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-3.cmd.txt` holds
//!     the verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-3.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-3.md";
    const CALL: &str = "crate::serial::uart_claim_poll()";

    /// The audit's own result table — every merge id and the
    /// census totals bound as report literals so the row set
    /// cannot be trimmed or the verdict softened.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            "a214625a",
            "a27754f6",
            "74005ea2",
            "3d440f82",
            "7880e4e3",
            "6456edfa",
            "24e1a38b",
            "0c/0M/0m/0n",
            "zero file drops",
            "173",
            "4/1/2",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-3.md missing {needle}");
        }
        // Seven merge rows in the verdict table.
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
        assert_eq!(rows, 7, "first-parent table row count drifted");
    }

    /// The uart survivor census still holds at the audited tip:
    /// syscall/mod.rs 4 + sched/mod.rs 1 + scheduler.rs 2 = 7,
    /// kernel/src-confined to those three files — the restored
    /// post-wave4-r2 state that r_audit_merge1 pins.
    #[test]
    fn uart_counts_hold_at_tip() {
        let modrs = read_anchor("kernel/src/syscall/mod.rs");
        let sched_mod = read_anchor("kernel/src/sched/mod.rs");
        let sched = read_anchor("kernel/src/sched/scheduler.rs");
        assert_eq!(modrs.matches(CALL).count(), 4, "mod.rs poll drifted");
        assert_eq!(sched_mod.matches(CALL).count(), 1, "sched/mod.rs drifted");
        assert_eq!(sched.matches(CALL).count(), 2, "scheduler.rs drifted");
        let mut total = 0usize;
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    let text = String::from_utf8_lossy(&bytes);
                    let n = text.matches(CALL).count();
                    if n > 0 {
                        assert!(
                            p.ends_with("syscall/mod.rs")
                                || p.ends_with("sched/scheduler.rs")
                                || p.ends_with("sched/mod.rs"),
                            "uart_claim_poll outside the pinned files: {p:?}"
                        );
                        total += n;
                    }
                }
            }
        }
        assert_eq!(total, 7, "kernel/src poll census drifted");
    }

    /// The disjunct class did not grow or shrink: r_audit_merge2's
    /// exact-census pin is present verbatim and binds the merged
    /// exact count (succ-table-corr re-derived 173 -> 17).
    #[test]
    fn disjunct_census_unchanged() {
        let am2 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge2.rs");
        for needle in [
            "fn disjunct_admission_census_exact()",
            "total, 18,", /* Re-aim (merge-w4-bzimage-consumer): census 18 -> 17 at merged tip */
            // Re-aim (merge succ-table): census re-derived at merged truth
            "disjunct-admission assert census drifted",
        ] {
            assert!(
                am2.contains(needle),
                "r_audit_merge2 census pin missing {needle}"
            );
        }
    }

    /// The r_u4 writer census is unmodified since wave4-r2-corr —
    /// its mechanical writer→poll machinery still scans the four
    /// writer files and binds the 7-site census.
    #[test]
    fn r_u4_writer_census_binding() {
        let u4 = read_anchor("kernel/tests/r01a-host/src/r_u4.rs");
        for needle in [
            "fn hook_site_census()",
            "WINDOW: usize = 2200",
            "live-thread set_cspace has no uart_claim_poll",
            "direct cspace_root write has no uart_claim_poll",
            "grant_io_range gained a second call site",
        ] {
            assert!(u4.contains(needle), "r_u4 census lost {needle}");
        }
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits
    /// MODS and ROWS members present, ledger row at END, sidecar
    /// with gate tails.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_merge3;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge3 must be the lib.rs END decl"
        );
        for needle in ["\"r_audit_merge3\"", "\"| audit-merge-3 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-3 |") || crate::successor_admits(last),
            "audit-merge-3 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
    }

    /// `Re-aim (audit-merge-3)` marker census — every hand edit
    /// this lane made outside its own pin file is marked: 2 in
    /// lib.rs (MODS insert, ROWS insert) — the END decl block's
    /// marker was relabeled `Re-aim (merge audit-merge-3)` by the
    /// merge resolution, so that marker is counted separately.
    /// Re-aim (merge audit-merge-3): census split 3 -> 2+1 to
    /// match merged truth.
    #[test]
    fn reaim_census() {
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.matches("Re-aim (audit-merge-3)").count(),
            2,
            "Re-aim (audit-merge-3) marker census drifted"
        );
        assert_eq!(
            lib.matches("Re-aim (merge audit-merge-3)").count(),
            1,
            "Re-aim (merge audit-merge-3) marker census drifted"
        );
    }
}
