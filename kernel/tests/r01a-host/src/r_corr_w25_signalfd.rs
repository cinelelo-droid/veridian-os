//! CORRECTIVE leg -- lane `corr-w25-signalfd` closing the
//! five findings of the hostile review `rev-w25-signalfd`
//! (verdict REVISE -- 0c/0M/0m/5n, report
//! `docs/reviews/REVIEW-W25-SIGNALFD.md`, merged at
//! `d66e4f3cd`). The `defect_n_w25sf_rev{1..5}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_signalfd.rs` assert
//! the corrected states; all five flip green on this tree
//! with zero edits to the review pin file and zero edits to
//! the review doc's findings (an append-only `## Corrective
//! addendum (corr-w25-signalfd)` section closes the
//! report).
//!
//! Findings + closures (record-domain only -- the lane
//! delta carries zero code bytes):
//!  F-W25SF-REV-1 (n) -- all four abort-capable stages emit
//!      the counted stage mark BEFORE their own fail check
//!      (`w25sf sbk rc=` :184 < `sbk fail` :190; `ins rc=`
//!      :207 < :213; `sfd fd=` :222 < :228; `kil rc=` :258
//!      < :262), so an aborted stage still posts census=1
//!      -- the arm exclusion dedups the fail line only.
//!      CLOSED: the doc's census claim is re-scoped to the
//!      fail-mark level and discloses the emit-before-check
//!      order.
//!  F-W25SF-REV-2 (n) -- the sidecar claimed the `w25sf`/
//!      `w25qz` prefixes unused elsewhere; `w25qz` is the
//!      w25-posix-mq persona's own hush prefix (emit sites
//!      in w25-mq-init.c). CLOSED: the claim scopes lane-
//!      uniqueness to `w25sf` and names `w25qz` shared.
//!  F-W25SF-REV-3 (n) -- the TRACK-U impl row folded every
//!      sibling census into "all-zero fields", but this
//!      carrier's own staged-feed consumers report nonzero
//!      `stq` (fileio-shape `w25fp done:` :109318 `stq=250`,
//!      `w25fm done:` :109319 `stq=14`). CLOSED: the row
//!      names which censuses the claim means.
//!  F-W25SF-REV-4 (n) -- the sidecar recorded
//!      `grep -ci "BUG"` over the whole log = "0 hits"; the
//!      committed log yields 3 (the `[TIMER DEBUG]`
//!      substring lines :208/:210/:212). CLOSED: the record
//!      names the real count with its attribution.
//!  F-W25SF-REV-5 (n) -- the lib.rs admits sat out of
//!      sorted position at the merge tip (`r_w25_signalfd`
//!      after `r_w25_splice` in MODS, `| w25-signalfd |`
//!      after the splice pair in ROWS) -- the union-fold
//!      class the integrator's heal `7ea45303e` already
//!      addressed for the sibling fileio/fifo MODS pair.
//!      CLOSED healed-by-integrator: the named signalfd
//!      admits are reseated to sorted position.
//!
//! All five are claim-text/admit-order corrections on
//! `docs/tracku/W25_SIGNALFD.md`,
//! `kernel/logs/solo-integration/w25-signalfd.cmd.txt`,
//! `TRACK-U-NATIVE-USERLAND.md`, and `lib.rs`; no corrective
//! carrier re-run is owed (wire bytes unchanged) and the
//! committed carrier stays the runtime evidence under the
//! frozen pins. Zero `kernel/src`/`shared`/`init`/
//! `libveridian`/`vmm_smoke`/`tools` bytes.
//!
//! Corr doc `docs/tracku/CORR_W25_SIGNALFD.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-signalfd.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-signalfd/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_signalfd.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_signalfd.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SIGNALFD.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_SIGNALFD.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-signalfd.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_SIGNALFD.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-signalfd.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-signalfd/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sigfd-init.c";
    const MQ_C: &str = "tools/linux-guest/src/w25-mq-init.c";
    const MARK: &str = "corr-w25-signalfd";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's own
    /// numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`44f642181`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `d5efe7493`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "c6f39b683f69b44690f32a98e784a7537cc75982";
    fn merge_base() -> String {
        "44f642181678297fa761f69dd4809d86adb38abc".to_string()
    }
    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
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

    // === F-W25SF-REV-1: the doc claim is re-scoped to the
    //        fail-mark level with the emit order disclosed.

    /// Re-derived: all four guarded stages still emit the
    /// counted stage mark before their fail branches (the
    /// code is unchanged -- the fix is claim scope), the
    /// census arms still exclude the `<stage> fail` lines at
    /// both scan sites, and the doc now binds the exclusion
    /// to the fail line and discloses the emit-before-check
    /// order.
    #[test]
    fn corr_rev1_fail_line_scope_disclosed() {
        let init = read_anchor(INIT_C);
        // The buggy order re-anchored per stage so the
        // re-scope can't pass vacuously.
        for (emit, fail) in [
            ("veridian-ldd guest: w25sf sbk rc=", "w25sf sbk fail"),
            ("veridian-ldd guest: w25sf ins rc=", "w25sf ins fail"),
            ("veridian-ldd guest: w25sf sfd fd=", "w25sf sfd fail"),
            ("veridian-ldd guest: w25sf kil rc=", "w25sf kil fail"),
        ] {
            assert!(
                line_idx(&init, emit) < line_idx(&init, fail),
                "{emit} no longer precedes {fail} -- the defect's re-anchor"
            );
        }
        // The arm exclusions still guard the fail lines at
        // both scan sites.
        let leg = read_anchor(LEG_RS);
        for fail in ["sbk fail", "ins fail", "sfd fail", "kil fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
        // The corrected claim: fail-line scope + the emit
        // order disclosed.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("line is excluded from its") && doc.contains("stage's count."),
            "fail-mark-level claim missing"
        );
        assert!(
            doc.contains("emit unconditionally") && doc.contains("BEFORE their own success checks"),
            "emit-before-check disclosure missing"
        );
        assert!(
            doc.contains("stage still counts"),
            "the surviving stage mark is undisclosed"
        );
        assert!(doc.contains("w25sf done"), "census paragraph gone");
    }

    // === F-W25SF-REV-2: the uniqueness claim scopes to
    //        w25sf; w25qz is named shared with w25-posix-mq.

    /// Re-derived: the w25-posix-mq persona emits `w25qz`
    /// hush marks of its own (the verbatim-identical emit
    /// sites this lane shares), and the sidecar's prefix
    /// claim now scopes lane-uniqueness to `w25sf` while
    /// naming the w25qz sharing.
    #[test]
    fn corr_rev2_w25sf_unique_w25qz_shared() {
        // The sharing is real: w25qz is the posix-mq lane's
        // own hush prefix.
        let mq = read_anchor(MQ_C);
        for needle in ["w25qz printk-mute", "w25qz echo-off", "w25qz mounts="] {
            assert!(mq.contains(needle), "posix-mq hush emit missing: {needle}");
        }
        // This lane's own hush emits ride w25qz too.
        let init = read_anchor(INIT_C);
        assert!(init.contains("veridian-ldd guest: w25qz printk-mute rc="));
        // The scoped claim.
        let side = read_anchor(LANE_SIDECAR);
        assert!(
            side.contains("`w25sf` prefix is lane-unique"),
            "the uniqueness claim is not scoped to w25sf"
        );
        assert!(
            side.contains("`w25qz` is shared with the")
                && side.contains("w25-posix-mq persona's own hush marks"),
            "the w25qz sharing is undisclosed"
        );
    }

    // === F-W25SF-REV-3: the TRACK-U impl row names which
    //        sibling censuses the shape claim means.

    /// Re-derived: the staged-feed consumers on this carrier
    /// report nonzero `stq` (the fileio-shape `w25fp done:`
    /// at :109318 `stq=250` and `w25fm done:` at :109319
    /// `stq=14`), the fifo-shape `w25fp done:` at :109325 is
    /// zero-fielded, and the impl row now names the set by
    /// shape instead of folding every sibling into all-zero.
    #[test]
    fn corr_rev3_sibling_census_named_by_shape() {
        let log = read_anchor(LOG);
        // Re-anchors: both w25fp census shapes + w25fm.
        let fileio = line_at(&log, 109318);
        assert!(fileio.contains("w25fp done:"));
        assert!(fileio.contains("stq=250"));
        let fm = line_at(&log, 109319);
        assert!(fm.contains("w25fm done:"));
        assert!(fm.contains("stq=14"));
        let fifo = line_at(&log, 109325);
        assert!(fifo.contains("w25fp done:"));
        assert!(fifo.contains("all=0"));
        // The corrected claim names the shapes.
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-signalfd");
        assert!(!row.is_empty(), "impl tracker row missing");
        assert!(
            row.contains("zero-fielded sets"),
            "the row does not scope the claim to the zero-fielded sets"
        );
        assert!(
            row.contains("stq=250") && row.contains("stq=14"),
            "the nonzero staged-feed consumers are undisclosed"
        );
    }

    // === F-W25SF-REV-4: the sidecar records the real BUG
    //        substring count with its attribution.

    /// Re-derived: the committed carrier really does yield 3
    /// `BUG` substring hits -- all `[TIMER DEBUG]` lines at
    /// :208/:210/:212 -- and the sidecar's gate record now
    /// names the real count instead of zero.
    #[test]
    fn corr_rev4_bug_grep_count_real() {
        let log = read_anchor(LOG);
        assert!(line_at(&log, 208).contains("[TIMER DEBUG] cpu=0 tick=1"));
        assert!(line_at(&log, 210).contains("[TIMER DEBUG] cpu=0 tick=2"));
        assert!(line_at(&log, 212).contains("[TIMER DEBUG] cpu=0 tick=3"));
        assert_eq!(log.matches("BUG").count(), 3, "BUG substring count drifted");
        // The corrected record.
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains("grep -ci \"BUG\" over the"));
        assert!(
            side.contains("whole log: 3 hits"),
            "the real BUG count is unrecorded"
        );
        assert!(
            side.contains("TIMER DEBUG"),
            "the substring-noise attribution is missing"
        );
    }

    // === F-W25SF-REV-5: the signalfd admits sit in sorted
    //        position (integrator-owned union-fold class).

    /// Re-derived: the integrator's heal `7ea45303e` is on
    /// this lane's base, and both signalfd admits now sit in
    /// sorted position -- `r_w25_signalfd` between
    /// `r_w25_signal_delivery` and `r_w25_splice` in MODS;
    /// the `| w25-signalfd |` + `| w25-signalfd-rev |` pair
    /// between `| w25-signal-delivery-rev |` and
    /// `| w25-splice |` in ROWS.
    #[test]
    fn corr_rev5_admits_reseated_sorted() {
        let lib = read_anchor(LIB);
        // The integrator heal is an ancestor of this lane.
        assert!(lib.contains("\"r_corr_w25_fileio_persist\""));
        // MODS: signalfd sits before splice, after
        // signal_delivery.
        let sd = line_idx(&lib, "\"r_w25_signal_delivery\"");
        let sf = line_idx(&lib, "\"r_w25_signalfd\"");
        let sp = line_idx(&lib, "\"r_w25_splice\"");
        assert!(
            sd < sf && sf < sp,
            "MODS signalfd admit out of sorted position"
        );
        // ROWS: the signalfd impl+rev pair sits before the
        // splice pair, after the signal-delivery pair.
        let sdr = line_idx(&lib, "\"| w25-signal-delivery-rev |\"");
        let sfr = line_idx(&lib, "\"| w25-signalfd-rev |\"");
        let sfi = line_idx(&lib, "\"| w25-signalfd |\"");
        let spi = line_idx(&lib, "\"| w25-splice |\"");
        assert!(
            sdr < sfi && sfi < sfr && sfr < spi,
            "ROWS signalfd pair out of sorted position"
        );
    }

    // === The five defect pins + finding ids are intact; the
    //        addendum closes exactly the five findings.

    /// The five `defect_n_w25sf_revN` pin names exist
    /// verbatim in the frozen review pin file, the five
    /// finding ids exist in the review doc, and the
    /// append-only corrective addendum marks every finding
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25sf_rev1_abort_still_counts_stage",
            "defect_n_w25sf_rev2_w25qz_shared_prefix",
            "defect_n_w25sf_rev3_sibling_census_not_all_zero",
            "defect_n_w25sf_rev4_bug_grep_zero_hits_drift",
            "defect_n_w25sf_rev5_mods_rows_unsorted",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25SF-REV-1",
            "F-W25SF-REV-2",
            "F-W25SF-REV-3",
            "F-W25SF-REV-4",
            "F-W25SF-REV-5",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-signalfd)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            5,
            "the addendum must close exactly the five findings"
        );
    }

    // === Scope guard: record surfaces only -- zero code
    //        bytes anywhere in the lane delta.

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `init`, `libveridian`,
    /// `vmm_smoke`, or `tools` bytes; the frozen review pin
    /// file is byte-identical; every touched path is a
    /// declared record surface.
    #[test]
    fn corr_scope_record_surfaces_only() {
        // healed by w25-heal-ambient20 (verbatim-admit-drift):
        // the live `merge_base()..HEAD` window admitted the
        // merged corr-wave-25 heal legs' production bytes;
        // this guard now diffs the frozen lane window
        // `BASE..LANE_HEAD`.
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for dir in [
            "kernel/src",
            "shared",
            "init",
            "libveridian",
            "vmm_smoke",
            "tools",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        let declared = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-SIGNALFD.md",
            "docs/tracku/CORR_W25_SIGNALFD.md",
            "docs/tracku/W25_SIGNALFD.md",
            "kernel/logs/solo-integration/corr-w25-signalfd.cmd.txt",
            "kernel/logs/solo-integration/w25-signalfd.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_signalfd.rs",
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-signalfd/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + sorted ROWS + END decl, corr doc,
    /// sidecar, US-ASCII, the review addendum marked, and the
    /// `.gitignore` negations for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-signalfd |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-signalfd |"));
        assert!(
            tracker_row(&ledger, "w25-signalfd").is_ascii()
                && tracker_row(&ledger, "corr-w25-signalfd").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_signalfd;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_signalfd;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_signalfd\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-signalfd |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25SF-REV-1",
            "F-W25SF-REV-2",
            "F-W25SF-REV-3",
            "F-W25SF-REV-4",
            "F-W25SF-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            SIDECAR,
            LANE_SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-signalfd/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-signalfd/**/*.log",
            "!kernel/logs/corr-w25-signalfd/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
