//! CORRECTIVE leg -- lane `corr-w24-http-complete` closing the
//! lone finding of the hostile review `rev-w24-http-complete`
//! (verdict SOUND -- 0c/0M/0m/1n, report
//! `docs/reviews/REVIEW-W24-HTTP-COMPLETE.md`). The
//! `defect_*_w24hc_rev*` pin in
//! kernel/tests/r01a-host/src/r_rev_w24_http_complete.rs asserts
//! the corrected state and flips green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum). F-W24HC-REV-1 is
//! a record correction on the impl lane doc's own verdict
//! (`docs/tracku/W24_HTTP_COMPLETE.md`): the run did not end
//! "(no bound tripped)" -- the committed carrier carries `w15
//! post-userspace bound: 8192 kernel exits` (:334282, the
//! designed end-state bound the lane's own sidecar names
//! verbatim) and `w18 err bound:` (:334411) before the terminal
//! marker at :334414. The verdict now names the fired bound
//! verbatim. Zero kernel/src/shared/init/tools/vmm_smoke bytes.
//!
//! No corrective carrier re-run is owed: the finding cites the
//! bound prints already on the committed carrier -- the review
//! itself re-derived them there -- so the committed carrier
//! stays the runtime evidence under the frozen pins, and the
//! fix's obligation is re-derived host-side below (the bound
//! lines re-parsed off the carrier in order, the sidecar's own
//! naming re-read, and the corrected verdict window re-read for
//! the bound's name and the dropped denial).
//!
//! Closures (re-derived live, not just grepped):
//!  F-W24HC-REV-1 (n) -- the verdict now reads "the run ends on
//!      the designed `w15 post-userspace bound: 8192 kernel
//!      exits` end-state teardown bound (the `w18 err bound:`
//!      teardown print follows) before its terminal marker
//!      `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`" --
//!      the bound that fired named verbatim, the no-bound
//!      denial gone from the whole doc.
//!
//! Corr doc `docs/tracku/CORR_W24_HTTP_COMPLETE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w24-http-complete.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w24_http_complete.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w24_http_complete.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-HTTP-COMPLETE.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W24_HTTP_COMPLETE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w24-http-complete.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W24_HTTP_COMPLETE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-http-complete.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const CARRIER_LOG: &str = "kernel/logs/w24-http-complete/carrier-release.host-smp1-m768.log";
    const MARK: &str = "corr-w24-http-complete";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..HEAD");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    // === F-W24HC-REV-1: the verdict names the bound that fired ===

    /// Re-derived: the carrier carries `w15 post-userspace
    /// bound: 8192 kernel exits` BEFORE `w18 err bound:` BEFORE
    /// the terminal `exiting; teardown via SYS_PROCESS_EXIT`
    /// marker (positions re-parsed off the log, not grepped) --
    /// the designed end-state teardown bound the lane sidecar
    /// itself names verbatim. The corrected verdict section in
    /// the lane doc names `post-userspace bound`, and the
    /// `no bound tripped` denial is absent anywhere in the doc.
    #[test]
    fn corr_rev1_verdict_names_fired_bound() {
        // The fired bounds, re-parsed off the committed carrier
        // in the order they printed.
        let log = read_anchor(CARRIER_LOG);
        let post = log
            .find("w15 post-userspace bound: 8192 kernel exits")
            .expect("post-userspace bound line lost");
        let err = log.find("w18 err bound:").expect("err bound line lost");
        let term = log
            .find("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT")
            .expect("terminal marker lost");
        assert!(post < err && err < term, "bound/marker print order drifted");
        assert!(
            log.contains("last user rip=0x403bb2"),
            "the post-userspace bound's parked-rip field lost"
        );
        // The lane's own sidecar named the bound honestly all
        // along -- re-read for contrast.
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("post-userspace bound"),
            "sidecar lost its own bound naming"
        );
        // FIXED surface: the verdict section names the fired
        // bound; the denial is gone from the whole doc.
        let doc = read_anchor(LANE_DOC);
        let verdict = doc
            .split("## Verdict")
            .nth(1)
            .expect("verdict section lost");
        assert!(
            verdict.contains("post-userspace bound"),
            "verdict still does not name the bound that fired"
        );
        assert!(
            verdict.contains("w15 post-userspace bound: 8192 kernel exits"),
            "verdict does not name the bound verbatim"
        );
        assert!(
            !doc.contains("no bound tripped"),
            "verdict still denies the fired bound"
        );
    }

    // === defect pins + addendum ===

    /// The `defect_*_w24hc_rev*` pin is present verbatim in the
    /// frozen review file, the finding id is named in the
    /// review doc, and the corrective addendum closes exactly
    /// the one finding.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        assert!(
            rev.contains("defect_n_w24hc_rev1_bound_denial_fired"),
            "defect pin absent from the frozen review file"
        );
        assert!(
            doc.contains("F-W24HC-REV-1"),
            "finding F-W24HC-REV-1 absent from review doc"
        );
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            1,
            "addendum must close exactly the one finding"
        );
    }

    // === scope ===

    /// Record correction only: the lane's delta vs the
    /// integration base carries zero `kernel/src`/`shared`/
    /// `init`/`libveridian`/`tools`/`vmm_smoke/src` bytes, and
    /// the frozen review pin file carries zero bytes in the
    /// delta.
    #[test]
    fn corr_scope_zero_production_bytes() {
        let base = merge_base();
        assert!(!base.is_empty(), "merge-base empty");
        let names = diff_names(
            &base,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "tools",
                "vmm_smoke/src",
            ],
        );
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the
    /// corr doc, the review doc, the corrected lane doc/sidecar,
    /// and this lane's sidecar. No .gitignore negation this lane
    /// -- no log files are authored.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w24-http-complete |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w24-http-complete |"));
        assert!(
            tracker_row(&ledger, "w24-http-complete").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w24_http_complete;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w24_http_complete;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w24_http_complete\""), "MODS admit");
        assert!(lib.contains("\"| corr-w24-http-complete |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        assert!(
            corr.contains("F-W24HC-REV-1"),
            "corr doc missing F-W24HC-REV-1"
        );
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
