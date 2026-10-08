//! CORRECTIVE leg — lane `corr/w9-native-halt-console`, closing all
//! four findings of `rev/w9-native-halt-console`
//! (`docs/reviews/REVIEW_W9_NATIVE_HALT_CONSOLE.md`, verdict REVISE
//! 0c/1M/3m/0n) at the merged head — `rev/w9-native-halt-console`
//! unioned with `origin/wave1/integration` FIRST (the w9 chain fused
//! with wave1's exp-irq chain; merged-tip census re-derived:
//! kernel/src 159,621 LoC / 248 files / 637 unsafe / 141 asm;
//! TRACK-U `| ` rows 538 including this lane's END row).
//!
//!   * F-NHC-REV-1 (M): the canonical evidence log
//!     `kernel/logs/w9-native-halt-console/
//!     carrier-release.host-smp1-m512.log` is committed — a
//!     verbatim `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier
//!     --cpu host --smp 1 --memory 512 --release` re-run at the
//!     merged tip, admitted by a `.gitignore` lane block (the w8
//!     precedent). The 3 `read_anchor` lane pins un-panic.
//!   * F-NHC-REV-2 (m): attribution misclaims corrected in both
//!     directions — the pre-existing vm.rs inject doors
//!     (byte-identical at merge-base `9346a6487`) are named
//!     pre-existing/carried, and the lane-authored legs
//!     (`exit_advances_rip`, `W9_DEADLY_EXCEPTION_BITMAP`, the
//!     preemption-timer arm, the per-entry 0x4016 consume, the
//!     loader stage_span bump) are named authored.
//!   * F-NHC-REV-3 (m): the branch-global VMX posture is disclosed
//!     in the lane doc §5 — deadly-exception bitmap (census-only
//!     swallow, no re-delivery), the 30M-TSC preemption timer, and
//!     the unconditional 0x4016 entry-event write apply to every
//!     VMX guest on this kernel.
//!   * F-NHC-REV-4 (m): bookkeeping — "8 pins"/"8 tests" corrected
//!     to 9 committed `#[test]` fns in the impl sidecar + TRACK-U
//!     row.
//!
//! `defect_*_nhc_rev*` pins flip green via the tree changes — zero
//! edits to `r_rev_w9_native_halt_console.rs`; its `rows == 534`,
//! END-decl, and absent-log assertions drift expected-red
//! (integrator-owned, classified in the corr sidecar).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOG: &str = "kernel/logs/w9-native-halt-console/carrier-release.host-smp1-m512.log";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w9_native_halt_console.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w9_native_halt_console.rs";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w9-native-halt-console.cmd.txt";
    const REVIEW: &str = "docs/reviews/REVIEW_W9_NATIVE_HALT_CONSOLE.md";
    const LANE_DOC: &str = "docs/tracku/W9_NATIVE_HALT_CONSOLE.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W9_NATIVE_HALT_CONSOLE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w9-native-halt-console.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";

    /// F-NHC-REV-1: the evidence log is committed at the corr tip
    /// under a `.gitignore` lane block, and it carries the pinned
    /// bound — the ordered leg chain (VMXON → w4 plan → watch
    /// 0x0→0x40 → efer → console → ttyS0 → delay loop → park census
    /// → idt census → g[0] persisted) with every defect class
    /// absent and the `/init` marker absent.
    #[test]
    fn f1_evidence_log_committed_with_bound() {
        assert!(
            anchor_path(LOG).exists(),
            "F-NHC-REV-1: evidence log still absent at corr tip"
        );
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w9-native-halt-console/"),
            "F-NHC-REV-1: .gitignore lacks the w9 lane `!` block"
        );
        let log = read_anchor(LOG);
        let mut pos = 0usize;
        for needle in [
            "[HYP] VMXON ok at phys",
            "[HYP] VM-entry vmlaunch phys=",
            "[vmm_smoke] w4 plan: ram=0x3400000",
            "[vmm_smoke] w9 watch g[0] pa=0x25ab7bc v=0x0",
            "efer=0xd01 entry_ctls=0x13fb",
            "[vmm_smoke] w9 watch g[0] pa=0x25ab7bc v=0x40",
            "Linux version 6.6.14-0-virt",
            "printk: console [ttyS0] enabled",
            "Calibrating delay loop...",
            "[vmm_smoke] w9 timer park census rip=",
            "[vmm_smoke] w9 idt vectors_present=144",
            "[vmm_smoke] w9 g[0]0xffffffff825ab7bc=0x40",
        ] {
            let idx = log[pos..]
                .find(needle)
                .unwrap_or_else(|| panic!("log missing/out-of-order {needle}"));
            pos += idx + needle.len();
        }
        for gone in [
            "detected buffer overflow",
            "__fortify_panic",
            "Attempted to kill the idle task",
            "Kernel panic",
            "BUG: kernel NULL pointer dereference",
            "VeridianOS Linux guest init reached",
        ] {
            assert!(!log.contains(gone), "defect class present: {gone}");
        }
        assert!(
            log.matches("[guest]").count() >= 50,
            "expected a streamed console (>=50 guest lines)"
        );
    }

    /// F-NHC-REV-2: attribution is honest in both directions — the
    /// sidecar no longer calls the authored legs "carried w7/w8" and
    /// names the vm.rs doors pre-existing; the lane doc no longer
    /// claims the doors were built/added this lane.
    #[test]
    fn f2_attribution_claims_honest() {
        let sd = read_anchor(LANE_SIDECAR);
        assert!(
            !sd.contains("(Plus the carried w7/w8 legs: exit_advances_rip whitelist,"),
            "F-NHC-REV-2: sidecar still calls authored legs 'carried w7/w8'"
        );
        for needle in [
            "byte-identical at\n   merge-base 9346a6487",
            "are pre-existing",
            "authored",
        ] {
            assert!(sd.contains(needle), "sidecar missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("delivery door was built and\nproven this lane")
                && !doc.contains("A full injection path was added"),
            "F-NHC-REV-2: lane doc still claims the pre-existing inject \
             doors were built/added this lane"
        );
        for needle in [
            "pre-existing",
            "byte-identical at merge-base",
            "authored this lane",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// F-NHC-REV-3: the branch-global VMX posture is disclosed in
    /// the lane doc — the deadly-exception bitmap's census-only
    /// (no re-delivery) semantics, the 30M-TSC preemption timer, and
    /// the unconditional 0x4016 entry write are named as shipped
    /// kernel-wide behavior.
    #[test]
    fn f3_global_vmx_posture_disclosed() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("W9_DEADLY_EXCEPTION_BITMAP")
                && (doc.contains("no re-deliver")
                    || doc.contains("not re-delivered")
                    || doc.contains("census-only")),
            "F-NHC-REV-3: lane doc does not name the deadly bitmap + its \
             census-only (no redelivery) semantics"
        );
        for needle in [
            "PIN_BASED_VMX_PREEMPTION_TIMER",
            "W9_PREEMPTION_TIMER_TSC",
            "0x4016",
            "configure_vmcs_execution_controls",
            "every VMX guest",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// F-NHC-REV-4: bookkeeping matches the committed tree — 9
    /// `#[test]` fns in the lane pin module, "9 pins" in the sidecar,
    /// "9 tests" in the TRACK-U impl row (and no residual "8"
    /// counts).
    #[test]
    fn f4_pin_count_bookkeeping_nine() {
        let pins = read_anchor(LANE_PINS);
        let count = pins
            .lines()
            .filter(|line| line.trim_start() == "#[test]")
            .count();
        assert_eq!(count, 9, "lane pin module test count drifted");
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("9\n   pins") && !sidecar.contains("(new, 8\n   pins)"),
            "impl sidecar still miscounts the pin module"
        );
        let tracker = read_anchor(TRACKER);
        let impl_row = tracker
            .lines()
            .find(|l| l.starts_with("| w9-native-halt-console |"))
            .expect("impl row");
        assert!(
            !impl_row.contains("8 tests)"),
            "TRACK-U impl row still miscounts the pin module"
        );
        assert!(
            impl_row.contains("9 tests)"),
            "TRACK-U impl row not amended to the true 9-test count"
        );
    }

    /// The review's expected-red defect pins exist and now read
    /// green (the suite's own run is the flip evidence — this pin
    /// anchors their names).
    #[test]
    fn defect_pins_flip_green() {
        let rev = read_anchor(REV_PIN);
        for needle in [
            "fn defect_M_nhc_rev1_evidence_log_committed",
            "fn defect_m_nhc_rev2_attribution_claims_honest",
            "fn defect_m_nhc_rev3_vmcs_global_posture_disclosed",
            "fn defect_m_nhc_rev4_pin_count_bookkeeping",
        ] {
            assert!(rev.contains(needle), "rev pin missing {needle}");
        }
    }

    /// The review doc carries the corrective addendum recording the
    /// closure.
    #[test]
    fn review_addendum_records_closure() {
        let review = read_anchor(REVIEW);
        for needle in ["corr-w9-native-halt-console", "CLOSED"] {
            assert!(review.contains(needle), "review missing {needle}");
        }
    }

    /// TRACK-U `| ` census at the corr head: 538 rows (the merged
    /// union's 537 + this corr END row); the last row is this lane's
    /// (or a successor's own END append).
    #[test]
    fn tracker_census() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */
            /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* merged union 537 (integ 535 + w9 impl + rev END rows) +1 corr END row */
            "TRACK-U `| ` census drifted (+1: this lane's END row)"
         /* heal (w25-heal-derived, r_corr_w9_native_halt_console::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U rows");
        assert!(
            last_row.starts_with("| corr-w9-native-halt-console |") || successor_admits(last_row),
            "TRACK-U END row drifted: {last_row}"
        );
    }

    /// Bookkeeping: TRACK-U corr END row + amended impl/rev Evidence
    /// cells, sorted MODS/ROWS inserts + END decl in lib.rs, R0_14
    /// cells at live recount, lane doc + corr doc + sidecar needles.
    #[test]
    fn evidence_and_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        let corr_row = tracker
            .lines()
            .find(|l| l.starts_with("| corr-w9-native-halt-console |"))
            .expect("corr END row");
        assert!(
            corr_row.contains("corr/w9-native-halt-console")
                && corr_row.contains("REVIEW_W9_NATIVE_HALT_CONSOLE.md"),
            "corr END row names the branch + review doc"
        );
        for row_label in [
            "| w9-native-halt-console |",
            "| rev-w9-native-halt-console |",
        ] {
            let row = tracker
                .lines()
                .find(|l| l.starts_with(row_label))
                .unwrap_or_else(|| panic!("missing {row_label}"));
            assert!(
                row.contains("correction landed via corr-w9-native-halt-console"),
                "{row_label} Evidence cell missing corr amendment"
            );
        }
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_corr_w9_native_halt_console\""),
            "MODS missing the corr pin mod"
        );
        assert!(
            lib.contains("\"| corr-w9-native-halt-console |\""),
            "ROWS missing the corr ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .expect("lib.rs mod decls");
        assert!(
            last_mod == "pub mod r_corr_w9_native_halt_console;" || successor_admits(last_mod),
            "lib.rs END decl drifted"
        );
        // R0_14 — every pinned figure re-derived against the tree.
        let r0 = read_anchor(R0_14);
        let total_row = r0
            .lines()
            .find(|l| l.contains("**total**"))
            .expect("total row");
        assert_eq!(
            loc_cell(total_row),
            kernel_src_loc(),
            "R0_14 total LoC drifted"
        );
        let arch_row = r0
            .lines()
            .find(|l| l.starts_with("| `arch/"))
            .expect("arch/ row");
        assert_eq!(
            loc_cell(arch_row),
            cluster_loc("kernel/src/arch"),
            "R0_14 arch/ LoC drifted"
        );
        assert!(r0.contains("Re-aim (merge-corr-w9-native-halt-console)"));
        let doc = read_anchor(CORR_DOC);
        for needle in [
            "F-NHC-REV-1",
            "F-NHC-REV-2",
            "F-NHC-REV-3",
            "F-NHC-REV-4",
            "CLOSED",
        ] {
            assert!(doc.contains(needle), "corr doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: corr/w9-native-halt-console",
            "VERDICT: CLOSED",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// R0_14-style per-file LoC cell: the row's third `|`-delimited
    /// number cell (the file-count cell is column 2; the LoC figure
    /// is column 3).
    fn loc_cell(row: &str) -> u64 {
        row.split('|')
            .nth(3)
            .expect("cluster row loc cell")
            .trim()
            .replace(',', "")
            .replace('*', "")
            .parse()
            .expect("cluster row loc parse")
    }

    /// Live newline census of a kernel/src subtree (R0_14 §1's
    /// `find | cat | wc -l` convention).
    fn cluster_loc(rel: &str) -> u64 {
        let root = crate::source_pins::repo_root();
        let mut loc = 0u64;
        let mut stack = vec![root.join(rel)];
        while let Some(dir) = stack.pop() {
            for ent in std::fs::read_dir(dir).expect("cluster walk") {
                let path = ent.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    loc += std::fs::read(&path)
                        .expect("source read")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count() as u64;
                }
            }
        }
        loc
    }

    fn kernel_src_loc() -> u64 {
        cluster_loc("kernel/src")
    }
}
