//! CORRECTIVE leg -- lane `corr-w21-cf9-reset` closing all
//! five findings of the hostile review `rev-w21-cf9-reset`
//! (verdict REVISE -- 0c/0M/1m/4n, report
//! `docs/reviews/REVIEW-W21-CF9-RESET.md`). The
//! `defect_*_w21cf9_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w21_cf9_reset.rs assert
//! the corrected states and flip green on this tree with
//! zero edits to the review file and zero edits to the
//! review doc's findings (append-only corrective addendum).
//! Four closures are doc/record-side (the impl lane doc and
//! the impl sidecar); F-W21CF9-REV-2 is a real budget
//! re-arm in the reset-commit arm (`vmm_smoke/src/
//! linux_leg.rs`, the lane's declared test domain). Zero
//! kernel/src/shared/init/tools bytes.
//!
//! No corrective carrier re-run is owed: every finding is
//! a record/narration slip or a bounded diagnostic
//! budget -- the committed carrier stays the runtime
//! evidence under the frozen pins, and each fix's
//! obligation is re-derived host-side below (the carrier
//! identity is recomputed live, the run-tree delta and the
//! unexercised dump are re-censused off the committed log,
//! the cites are re-grepped verbatim, and the re-arm is
//! re-read off the leg source).
//!
//! Closures (each re-derived live, not just grepped):
//!  F-W21CF9-REV-1 (m) -- the recorded carrier identity
//!      (sha256 `1ad080fd...` / 324,868 lines on the lane
//!      doc + impl sidecar) paired the payload minus the
//!      file's last line (QEMU's own stderr `terminating
//!      on signal 15` on the redirected fd). Both surfaces
//!      now record the committed bytes (sha256
//!      `bdf524da...`, 324,869 lines) and name the
//!      exclusion explicitly.
//!  F-W21CF9-REV-2 (n) -- `tr_tbl` (the per-device w14
//!      MSI-X-table print cap, `c.tr_tbl < 12`) was the one
//!      diagnostic budget the commit arm never re-armed.
//!      Real fix: `tr_tbl = 0` re-armed for blk/net/rng
//!      alongside `tr_irq` (w14_con polls no table).
//!  F-W21CF9-REV-3 (n) -- the carrier's run tree predates
//!      w23-irq-storm (`f474f9020` lineage): the merged leg
//!      prints `w23 done:`/`w23 rte:`/`w23 pic:` at
//!      teardown, the log carries zero `w23` bytes and the
//!      pre-fix `vec30=66` + 34x `0.48` storm. The lane
//!      doc now names the delta.
//!  F-W21CF9-REV-4 (n) -- the ~390-line `w21_vecirq_dump`
//!      late-park arm produced zero bytes in the committed
//!      run; the lane doc now names it unexercised
//!      machinery.
//!  F-W21CF9-REV-5 (n) -- the two commit cites elided the
//!      printed `@exits=` field; the lane doc now cites
//!      the verbatim lines (`n=1 @exits=19851 gen=1`,
//!      `n=2 @exits=37165 gen=2`).
//!
//! Corr doc `docs/tracku/CORR_W21_CF9_RESET.md`; sidecar
//! `kernel/logs/solo-integration/corr-w21-cf9-reset.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w21_cf9_reset.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w21_cf9_reset.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W21-CF9-RESET.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W21_CF9_RESET.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w21-cf9-reset.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W21_CF9_RESET.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w21-cf9-reset.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w21_cf9_reset.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MARK: &str = "corr-w21-cf9-reset";

    const CARRIER: &str = "kernel/logs/w21-cf9-reset/carrier-release.host-smp1-m768.log";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// The reset-commit arm's re-arm window: from the w21
    /// print-budget comment to the starve-bound re-arms that
    /// close the block.
    fn commit_arm_budgets(leg: &str) -> &str {
        let at = leg.find("w10_inject_log = 0;").expect("commit arm");
        let w = &leg[at..];
        let end = w
            .find("w17r_starve_rip = u64::MAX;")
            .map(|i| at + i)
            .unwrap_or(leg.len());
        &leg[at..end]
    }

    // === F-W21CF9-REV-1: the committed bytes are the record ===

    /// Re-derived live: `sha256sum` + `wc -l` of the committed
    /// carrier, then every surface that records the carrier
    /// identity (lane doc + impl sidecar) asserted to carry the
    /// recomputed pair -- and the last-line exclusion is named,
    /// so the earlier record is explained rather than silently
    /// replaced.
    #[test]
    fn corr_rev1_carrier_identity_repaired() {
        let out = Command::new("sha256sum")
            .arg(CARRIER)
            .current_dir(repo_root())
            .output()
            .expect("sha256sum runs");
        let stdout = String::from_utf8(out.stdout).unwrap();
        let sha = stdout.split_whitespace().next().unwrap_or("");
        assert_eq!(sha.len(), 64, "sha256sum output malformed");
        let file = read_anchor(CARRIER);
        let lines = file.lines().count();
        let dec = format!("{lines}");
        let com = format!("{},{:03}", lines / 1000, lines % 1000);
        // The committed file's last line is QEMU's own stderr
        // byte -- re-derive it, then require both surfaces to
        // name the exclusion alongside the real identity.
        let last = file.lines().last().unwrap_or("");
        assert!(
            last.contains("terminating on signal 15"),
            "carrier tail drifted: {last}"
        );
        for n in [LANE_DOC, LANE_SIDECAR] {
            let src = read_anchor(n);
            assert!(
                src.contains(sha),
                "F-W21CF9-REV-1: {n} does not record the committed \
                 file's sha256 ({sha} recomputed)"
            );
            assert!(
                src.contains(&dec) || src.contains(&com),
                "F-W21CF9-REV-1: {n} does not record the committed \
                 file's line count ({dec}/{com})"
            );
            assert!(
                src.contains("terminating on signal 15"),
                "F-W21CF9-REV-1: {n} does not name the excluded \
                 QEMU stderr line"
            );
        }
    }

    // === F-W21CF9-REV-2: tr_tbl is re-armed at commit ===

    /// Re-derived off the leg: the per-device `w14 tbl` print
    /// cap (`c.tr_tbl < 12` inside `w14_poll`) is a real
    /// budget, and the commit arm now re-arms it alongside
    /// `tr_irq` for every device that polls a table
    /// (blk/net/rng -- `w14_con` is cfg-only and carries no
    /// table budget).
    #[test]
    fn corr_rev2_tbl_budget_rearmed() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("c.tr_tbl < 12"),
            "the per-device tbl print cap is gone -- re-check the bound"
        );
        let arm = commit_arm_budgets(&leg);
        for needle in [
            "w10_inject_log = 0;",
            "w17_ipi_gate = 0;",
            "w14_blk.tr_irq = 0;",
            "w14_net.tr_irq = 0;",
            "w14_rng.tr_irq = 0;",
            "w14_blk.tr_tbl = 0;",
            "w14_net.tr_tbl = 0;",
            "w14_rng.tr_tbl = 0;",
        ] {
            assert!(arm.contains(needle), "commit arm missing re-arm {needle}");
        }
        // The re-arms sit alongside tr_irq, before the
        // starve-bound reset that closes the budget block.
        let irq = arm.find("w14_rng.tr_irq = 0;").expect("tr_irq");
        let tbl = arm.find("w14_rng.tr_tbl = 0;").expect("tr_tbl");
        assert!(irq < tbl, "tr_tbl re-arm not alongside tr_irq");
        // w14_con never polls an MSI-X table (cfg_rd/cfg_wr
        // only) -- it must not carry a re-arm that pretends a
        // budget exists.
        assert!(
            !leg.contains("w14_con.tr_tbl"),
            "w14_con gained a tbl budget it never spends"
        );
    }

    // === F-W21CF9-REV-3: the run-tree census delta is named ===

    /// Re-derived: the merged leg prints `w23 done:`/`w23 rte:`/
    /// `w23 pic:` unconditionally at teardown, the committed
    /// carrier (run on the pre-w23-irq-storm `f474f9020`
    /// lineage) carries zero `w23` bytes -- its teardown jumps
    /// `w16intx done` straight to `w15 sys done` -- and shows
    /// the pre-fix storm (`vec30=66`, 34x `No irq handler for
    /// 0.48`). The lane doc names the delta.
    #[test]
    fn corr_rev3_run_tree_census_named() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "[vmm_smoke] w23 done: vec30=",
            "[vmm_smoke] w23 rte:",
            "[vmm_smoke] w23 pic: init=",
        ] {
            assert!(
                leg.contains(needle),
                "merged leg lost the unconditional teardown print {needle}"
            );
        }
        let log = read_anchor(CARRIER);
        assert_eq!(
            log.matches("w23").count(),
            0,
            "the carrier gained w23 census bytes -- recheck the \
             run-tree claim"
        );
        let intx = log.find("w16intx done").expect("w16intx census");
        let sys = log[intx..].find("w15 sys done").expect("w15 sys census");
        assert!(
            sys < 600,
            "the teardown does not jump w16intx -> w15 sys directly"
        );
        assert!(log.contains("vec30=66"), "the pre-fix vec30 storm drifted");
        assert_eq!(
            log.matches("No irq handler for 0.48").count(),
            34,
            "the pre-fix 0.48 storm count drifted"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("w23-irq-storm"),
            "F-W21CF9-REV-3: lane doc does not name the \
             w23-irq-storm census window the carrier predates"
        );
    }

    // === F-W21CF9-REV-4: the unexercised dump is named ===

    /// Re-derived: `w21_vecirq_dump` exists and is reachable
    /// only from the post-commit halt-wake arm (one call
    /// site); all five of its print families produced zero
    /// bytes in the committed carrier; the lane doc names it
    /// unexercised-in-run machinery.
    #[test]
    fn corr_rev4_vecirq_dump_named_unexercised() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("fn w21_vecirq_dump("),
            "w21_vecirq_dump is gone"
        );
        assert_eq!(
            leg.matches("w21_vecirq_dump(&gmap").count(),
            1,
            "the dump gained a second call site -- recheck the \
             reachable-only-from-halt-wake claim"
        );
        assert!(
            leg.contains("w15_halt_probe_pending") && leg.contains("12_000"),
            "the late-park gate is gone"
        );
        let log = read_anchor(CARRIER);
        for family in [
            "w21 bars",
            "w21 vecirq",
            "w21 rngtbl",
            "w21 pdevres",
            "w21 msixva",
        ] {
            assert_eq!(
                log.matches(family).count(),
                0,
                "the carrier shows {family} bytes -- the dump \
                 exercised after all"
            );
        }
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("vecirq") && doc.contains("unexercised"),
            "F-W21CF9-REV-4: lane doc does not name the dump's \
             unexercised-in-run status"
        );
    }

    // === F-W21CF9-REV-5: the commit cites are verbatim ===

    /// Re-derived off the carrier: the real commit lines carry
    /// `@exits=` -- `w17r reset commit n=1 @exits=19851 gen=1`
    /// and `n=2 @exits=37165 gen=2`. The lane doc now cites
    /// both verbatim and carries no elided form.
    #[test]
    fn corr_rev5_commit_cites_verbatim() {
        let log = read_anchor(CARRIER);
        for needle in [
            "w17r reset commit n=1 @exits=19851 gen=1",
            "w17r reset commit n=2 @exits=37165 gen=2",
        ] {
            assert!(log.contains(needle), "carrier lost {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "commit n=1 @exits=19851 gen=1",
            "commit n=2 @exits=37165 gen=2",
        ] {
            assert!(
                doc.contains(needle),
                "F-W21CF9-REV-5: lane doc does not cite {needle} \
                 verbatim"
            );
        }
        assert!(
            !doc.contains("commit n=1 gen=1") && !doc.contains("commit n=2 gen=2"),
            "an elided commit cite remains"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w21cf9_rev*` pin is present verbatim in
    /// the frozen review file, all five finding ids are named
    /// in the review doc, and the corrective addendum closes
    /// exactly the five findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w21cf9_rev1_carrier_identity_pairs",
            "defect_n_w21cf9_rev2_tbl_budget_rearmed",
            "defect_n_w21cf9_rev3_run_tree_census_named",
            "defect_n_w21cf9_rev4_vecirq_dump_unexercised_named",
            "defect_n_w21cf9_rev5_commit_cite_form",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for n in 1..=5 {
            assert!(
                doc.contains(&format!("F-W21CF9-REV-{n}")),
                "finding F-W21CF9-REV-{n} absent from review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            5,
            "addendum must close exactly the five findings"
        );
    }

    // === scope ===

    /// The lane's only mechanism change is the `tr_tbl`
    /// re-arm in `vmm_smoke/src/linux_leg.rs` (the declared
    /// test domain): the lane's delta vs the integration base
    /// carries zero `kernel/src`/`shared`/`init`/`tools`
    /// bytes, and the only `vmm_smoke/src` file it touches is
    /// linux_leg.rs.
    #[test]
    fn corr_scope_is_test_domain() {
        let mb = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        let base = String::from_utf8_lossy(&mb.stdout).trim().to_string();
        assert!(!base.is_empty(), "merge-base empty");
        let out = Command::new("git")
            .args([
                "diff",
                "--name-only",
                &format!("{base}..HEAD"),
                "--",
                "kernel/src",
                "shared",
                "init",
                "tools",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        let names = String::from_utf8_lossy(&out.stdout);
        assert!(
            names.trim().is_empty(),
            "corr lane authored production bytes: {names}"
        );
        let out2 = Command::new("git")
            .args([
                "diff",
                "--name-only",
                &format!("{base}..HEAD"),
                "--",
                "vmm_smoke/src",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        let vmm = String::from_utf8_lossy(&out2.stdout);
        assert_eq!(
            vmm.trim(),
            "vmm_smoke/src/linux_leg.rs",
            "unexpected vmm_smoke bytes in the lane delta: {vmm}"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits +
    /// corr doc + sidecar all present; US-ASCII on this file,
    /// the corr doc, the review doc, and the corrected impl
    /// surfaces. No .gitignore negation this lane -- no log
    /// files are authored.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w21-cf9-reset |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w21-cf9-reset |"));
        assert!(
            tracker_row(&ledger, "w21-cf9-reset").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w21_cf9_reset;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w21_cf9_reset;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w21_cf9_reset\""), "MODS admit");
        assert!(lib.contains("\"| corr-w21-cf9-reset |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=5 {
            assert!(
                corr.contains(&format!("F-W21CF9-REV-{n}")),
                "corr doc missing F-W21CF9-REV-{n}"
            );
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            IMPL_PIN,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
