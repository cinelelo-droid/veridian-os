//! CORRECTIVE leg -- lane `corr-w19-rng-bind` closing all five
//! findings of the hostile review `rev-w19-rng-bind` (verdict
//! REVISE -- 0c/0M/4m/1n, report
//! `docs/review/REVIEW-W19-RNG-BIND.md`, merged at `904bd0ce9`
//! via `722bccfb3`). The `defect_*_w19rb_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w19_rng_bind.rs assert the
//! correct state and flip green on this tree with zero edits to
//! the review file and zero edits to the review doc's findings
//! (append-only corrective addendum). Every closure lands on the
//! rng-bind lane's own report machinery -- impl doc + impl
//! sidecar + the impl TRACK-U row -- plus census bookkeeping;
//! zero `kernel/src`/`shared`/`tools`/`vmm_smoke`/`init` bytes.
//!
//! Closures (each re-derived live below, not just grepped):
//!  F-W19RB-REV-1 (m) -- doc + sidecar now name the acb2fecc9
//!      counterexample and the residual ambiguity: the identical
//!      overlapping `_CRS` coexisted with committed BAR3s at
//!      0x1000x000 in the w17-era log (e820-derived fallback
//!      windowing), so the wedge era additionally lost the
//!      fallback path; the verified fix now bypasses that path,
//!      so a persisting second trigger is masked, not removed.
//!      Re-derived below from the committed w17 log, the base
//!      acpi.rs, and the wedge-era net-traffic log.
//!  F-W19RB-REV-2 (m) -- the req=4 attribution now matches the
//!      drain timeline re-derived live: 2 bind/boot fills +
//!      1 gated-read service + 1 post-read kernel pull; the
//!      "three kernel-side hwrng pool fills" claim is gone from
//!      doc and sidecar.
//!  F-W19RB-REV-3 (m) -- the doc's Evidence stamp now cites the
//!      committed artifact (sha256 3c198836ffa5a130..., 301,327
//!      lines), recomputed live below; the stale stamp is gone.
//!  F-W19RB-REV-4 (m) -- the sidecar names the clean-tree
//!      21-name diff (+ the integration delta of exactly 2) and
//!      calls the five extras pre-commit worktree artifacts;
//!      the four bookkeeping pins' git-diff-cleanliness
//!      mechanism and the re-aimed rng-absence pin are
//!      re-derived from source below.
//!  F-W19RB-REV-5 (n) -- the TRACK-U row says 12 tests (counted
//!      live against the impl pin file) and names the 16/4001
//!      merged union; the doc names the union and marks both
//!      bring-up citations uncommitted.
//!
//! Corr doc `docs/tracku/CORR_W19_RNG_BIND.md`; sidecar
//! `kernel/logs/solo-integration/corr-w19-rng-bind.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LOG: &str = "kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log";
    const W17_LOG: &str = "kernel/logs/w17-userspace-bind/carrier-release.host-smp1-m768.log";
    const NET_LOG: &str = "kernel/logs/w19-net-traffic/carrier-release.host-smp1-m768.log";
    const ACPI_RS: &str = "vmm_smoke/src/boot/acpi.rs";
    const IMPL_DOC: &str = "docs/tracku/W19_RNG_BIND.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w19-rng-bind.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w19_rng_bind.rs";
    const W17_PIN: &str = "kernel/tests/r01a-host/src/r_w17_userspace_bind.rs";
    const REVIEW_DOC: &str = "docs/review/REVIEW-W19-RNG-BIND.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w19_rng_bind.rs";
    const CORR_DOC: &str = "docs/tracku/CORR_W19_RNG_BIND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w19-rng-bind.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w19_rng_bind.rs";
    const MARK: &str = "corr (w19-rng-bind";

    fn git(args: &[&str]) -> std::process::Output {
        Command::new("git")
            .arg("-C")
            .arg(repo_root())
            .args(args)
            .output()
            .expect("git runs")
    }

    // === F-W19RB-REV-1 (m): the counterexample is named ===

    /// Re-derived, not asserted: the w17-era committed log ran
    /// the identical overlapping `_CRS` (the base acpi.rs at
    /// f6dcccba1 -- pre-merge tip -- still carried
    /// `DWordMemory[0x100000,0x3FFFFFFF]`) and still committed
    /// every BAR3 just above the 256 MiB RAM top via the
    /// e820-fallback window; the wedge-era net-traffic log
    /// carries no `can't assign` line to isolate the second
    /// trigger. The doc + sidecar then name the counterexample
    /// and the masked-residual wording.
    #[test]
    fn corr_rev1_counterexample_rederived() {
        // The conflict existed before the lane's fix: the
        // pre-merge acpi.rs carries the overlapping window the
        // w17 era also emitted.
        let out = git(&["show", "f6dcccba1:vmm_smoke/src/boot/acpi.rs"]);
        assert!(out.status.success(), "base acpi.rs readable");
        let base = String::from_utf8_lossy(&out.stdout);
        assert!(
            base.contains("DWordMemory[0x100000,0x3FFFFFFF]"),
            "the overlapping _CRS was not the pre-fix state"
        );
        // Same-conflict counterexample: BAR3s committed at
        // 0x1000x000 (just above the 256 MiB e820 RAM top).
        let w17 = read_anchor(W17_LOG);
        for needle in [
            "BIOS-e820: [mem 0x0000000000100000-0x000000000fffffff]  System RAM",
            "w11 bar3 committed gpa=0x10003000",
            "w12 bar3 committed gpa=0x10004000",
            "w13 bar3 committed gpa=0x10006000",
        ] {
            assert!(w17.contains(needle), "w17 evidence lost {needle}");
        }
        // The wedge-era log isolates nothing: no can't-assign,
        // and its census shows BAR1 never assigned (b1=0x0).
        let net = read_anchor(NET_LOG);
        assert!(
            !net.contains("can't assign"),
            "wedge-era can't-assign evidence appeared -- re-derive"
        );
        assert!(net.contains("b1=0x0"), "wedge-era census lost b1=0x0");
        // The corrected wording is in the lane's own machinery.
        let doc = read_anchor(IMPL_DOC);
        for needle in ["acb2fecc9", "fallback", "counterexample", "mask"] {
            assert!(
                doc.contains(needle),
                "impl doc does not name the counterexample ({needle})"
            );
        }
        let sidecar = read_anchor(IMPL_SIDECAR);
        for needle in ["acb2fecc9", "fallback"] {
            assert!(
                sidecar.contains(needle),
                "impl sidecar does not name the counterexample ({needle})"
            );
        }
    }

    // === F-W19RB-REV-2 (m): req=4 attribution matches the log ===

    /// The drain timeline is re-derived from the canonical log
    /// itself -- drains 1-2 precede `rngprobe begin`, drain 3 sits
    /// inside the gated read's service window, drain 4 post-dates
    /// the completed read -- then the doc + sidecar are checked
    /// for the corrected split and the absence of the 3+1 claim.
    #[test]
    fn corr_rev2_req4_split_rederived() {
        let log = read_anchor(LOG);
        let begin = log.find("w19 rngprobe begin").expect("begin missing");
        let hwrng = log.find("[rngprobe] hwrng avail=").expect("hwrng missing");
        let dd = log.find("[rngprobe] dd rc=64").expect("dd missing");
        let drains: Vec<usize> = log
            .match_indices("w13 rng head=0 descs=1 bytes=64")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(drains.len(), 4, "drain count drifted");
        assert!(drains[0] < begin && drains[1] < begin, "2 bind fills");
        assert!(
            drains[2] > hwrng && drains[2] < dd,
            "drain 3 is the gated read's service"
        );
        assert!(drains[3] > dd, "drain 4 is a post-read pull");
        let doc = read_anchor(IMPL_DOC);
        assert!(
            !doc.contains("three kernel-side hwrng pool fills"),
            "doc still claims the 3+1 split"
        );
        assert!(
            doc.contains("post-read") || doc.contains("post-dates"),
            "doc does not name the post-read pull"
        );
        let sidecar = read_anchor(IMPL_SIDECAR);
        assert!(
            !sidecar.contains("(3 fills)"),
            "sidecar still claims 3 bind fills"
        );
        assert!(
            sidecar.contains("2 bind/boot fills"),
            "sidecar does not carry the re-derived split"
        );
    }

    // === F-W19RB-REV-3 (m): the stamp is the committed artifact ===

    /// sha256 + line count recomputed live from the committed
    /// log; the doc must cite exactly that identity and carry no
    /// stale stamp values.
    #[test]
    fn corr_rev3_evidence_stamp_rederived() {
        let log = read_anchor(LOG);
        let lines = log.lines().count();
        let out = Command::new("sha256sum")
            .arg(anchor_path(LOG))
            .output()
            .expect("sha256sum runs");
        assert!(out.status.success(), "sha256sum failed");
        let digest = String::from_utf8_lossy(&out.stdout);
        // The re-derived identity of the committed artifact.
        assert_eq!(lines, 301327, "canonical line count drifted");
        assert!(
            digest.starts_with("3c198836ffa5a130"),
            "canonical sha drifted: {digest}"
        );
        let doc = read_anchor(IMPL_DOC);
        assert!(
            doc.contains("3c198836ffa5a130") && doc.contains("301,327"),
            "doc does not cite the committed artifact's identity"
        );
        assert!(
            !doc.contains("082d3cbfe3471f19") && !doc.contains("301,312"),
            "doc still carries the stale stamp"
        );
    }

    // === F-W19RB-REV-4 (m): the five extras reclassified ===

    /// The environment-artifact classification is re-derived
    /// from source: each named `review_bookkeeping` pin asserts
    /// `git diff ... HEAD` cleanliness over production paths
    /// (flips only on a dirty worktree), and the w17 rng-absence
    /// pin now asserts presence under the lane's Re-aim tag
    /// (flips only if the suite ran pre-re-aim). The sidecar
    /// then carries the corrected accounting.
    #[test]
    fn corr_rev4_overcount_reclassified() {
        for rev_file in [
            "kernel/tests/r01a-host/src/r_rev_w18_starve_bound.rs",
            "kernel/tests/r01a-host/src/r_rev_w18_syscall_census.rs",
            "kernel/tests/r01a-host/src/r_rev_w19_reset_trampoline.rs",
            "kernel/tests/r01a-host/src/r_rev_w19_vm_reset_op.rs",
        ] {
            let text = read_anchor(rev_file);
            let whole = &text[text.find("fn review_bookkeeping").expect("bookkeeping fn")..];
            assert!(
                whole.contains("\"diff\"") && whole.contains("HEAD") && whole.contains("git"),
                "{rev_file} bookkeeping is not a worktree-cleanliness \
                 assert -- the artifact classification needs re-derivation"
            );
        }
        // The fifth extra: the rng-absence pin asserts presence
        // now -- it flips only when the suite runs before the
        // lane's Re-aim edit, i.e. a mid-edit run artifact.
        let w17pin = read_anchor(W17_PIN);
        assert!(
            w17pin.contains("Re-aim (w19-rng-bind)")
                && w17pin.contains("cfg.contains(\"CONFIG_HW_RANDOM_VIRTIO=y\")"),
            "the re-aimed rng-absence pin drifted"
        );
        let sidecar = read_anchor(IMPL_SIDECAR);
        assert!(
            !sidecar.contains("adds 26"),
            "sidecar still claims the 26-name moved-literal diff"
        );
        for needle in ["21 names", "pre-commit", "exactly 2"] {
            assert!(
                sidecar.contains(needle),
                "sidecar lost the corrected accounting ({needle})"
            );
        }
    }

    // === F-W19RB-REV-5 (n): bookkeeping drift corrected ===

    /// The impl pin's test count is counted live (12 `#[test]`),
    /// the TRACK-U row's text is sliced and checked, and the
    /// doc's union naming + uncommitted marks are verified.
    #[test]
    fn corr_rev5_bookkeeping_corrected() {
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(
            pin.matches("#[test]").count(),
            12,
            "impl pin test count drifted"
        );
        let tracker = read_anchor(TRACKER);
        let row_start = tracker
            .find("| w19-rng-bind |")
            .expect("impl TRACK-U row missing");
        let row_end = tracker[row_start..]
            .find("\n| ")
            .map(|i| row_start + i)
            .unwrap_or(tracker.len());
        let row = &tracker[row_start..row_end];
        assert!(!row.contains("11 tests"), "TRACK-U row still says 11 tests");
        assert!(
            row.contains("12 tests"),
            "TRACK-U row does not say 12 tests"
        );
        assert!(
            row.contains("4001") || row.contains("16"),
            "TRACK-U row does not name the merged union"
        );
        let doc = read_anchor(IMPL_DOC);
        assert!(
            doc.contains("union") || doc.contains("16-page"),
            "doc does not name the 16/4001 union outcome"
        );
        assert!(
            doc.contains("uncommitted") || doc.contains("not committed"),
            "doc does not mark the bring-up citations uncommitted"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w19rb_rev*` pin is present verbatim in the
    /// frozen review file, every finding id is named in the
    /// review doc, and the corrective addendum closes exactly
    /// the five findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w19rb_rev1_crs_causal_incomplete",
            "defect_m_w19rb_rev2_req4_attribution",
            "defect_m_w19rb_rev3_evidence_stamp_mismatch",
            "defect_m_w19rb_rev4_expected_red_overcount",
            "defect_n_w19rb_rev5_bookkeeping_drift",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for n in 1..=5 {
            assert!(
                doc.contains(&format!("F-W19RB-REV-{n}")),
                "finding F-W19RB-REV-{n} absent from the review doc"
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

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + .gitignore negation all present; US-ASCII
    /// on this file, the corr doc, the corrected impl
    /// doc+sidecar, and the review addendum.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w19-rng-bind |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w19-rng-bind |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w19_rng_bind;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w19_rng_bind;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w19_rng_bind\""), "MODS admit");
        assert!(lib.contains("\"| corr-w19-rng-bind |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=5 {
            assert!(
                corr.contains(&format!("F-W19RB-REV-{n}")),
                "corr doc missing F-W19RB-REV-{n}"
            );
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/corr-w19-rng-bind/**/*.log"),
            "gitignore negation missing"
        );
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(corr.is_ascii(), "corr doc US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(IMPL_DOC).is_ascii(), "impl doc US-ASCII");
        assert!(
            read_anchor(IMPL_SIDECAR).is_ascii(),
            "impl sidecar US-ASCII"
        );
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
