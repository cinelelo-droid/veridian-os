//! CORRECTIVE leg -- lane `corr-w25-landlock` closing the
//! three findings of the hostile review `rev-w25-landlock`
//! (verdict REVISE -- 0C/0M/1m/2n, report
//! `docs/tracku/reviews/w25-landlock.md`; this lane branched
//! off `origin/wave1/integration` tip `d17523acd`). The
//! `defect_*_w25ll_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_landlock.rs`
//! assert the corrected states; this module re-derives the
//! healed states host-side. Zero edits to the review pin
//! file and zero edits to the review doc's findings (an
//! append-only `## Corrective addendum
//! (corr-w25-landlock)` section closes the report).
//!
//! Findings + closures:
//!  F-W25LL-REV-1 (m, integrator-owned union-loss) -- the
//!      merge `3c05ad877` resolve dropped the landlock prov
//!      clause's `/* Re-aim (w25-` opener at
//!      `init/src/loader.rs:2804`, leaving the bare tail
//!      ` landlock, FEATURED re-measure):`. CLOSED-verified,
//!      not edited here: the clause opener stands verbatim
//!      at tip after the `(integrator, w25-clone3 union)`
//!      clause's `*/` -- the heal landed integrator-side
//!      before this lane branched, and the impl pin's
//!      `stage_span_reaimed` substring stands again. This
//!      lane's delta touches zero init/ bytes (the heal is
//!      the integrator's).
//!  F-W25LL-REV-2 (n) -- the `| w25-landlock |` TRACK-U
//!      row quoted the :42952 garble `prhintk-omute rc=1w`
//!      single-spaced where the carrier carries two spaces
//!      (`prhintk-omute  rc=1w`). CLOSED: the row's
//!      backtick quote is byte-exact, matching the lane
//!      sidecar's existing correct quote.
//!  F-W25LL-REV-3 (n) -- `docs/tracku/W25_LANDLOCK.md`
//!      :122 named `w25fp fed` among the marks paced "onto
//!      COM1 RX during the run"; the carrier carries zero
//!      `w25fp fed` (the w25fp script staged 220 bytes --
//!      `stq=220` in the zero-fielded `w25fp done:` census
//!      :103409 -- but the fed latch never fired this run;
//!      only `w24 m fed` :9589 printed). CLOSED: the feed
//!      sentence names `w24 m fed` as this run's fed mark
//!      and discloses the staged-but-unfired w25fp latch
//!      with its staged-byte count.
//!
//! Both lane-side fixes are record-class literals -- a
//! ledger quote and a doc sentence -- so the committed
//! carrier stays the runtime evidence and zero emitted
//! bytes change.
//!
//! Corr doc `docs/tracku/CORR_W25_LANDLOCK.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-landlock.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-landlock/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_landlock.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_landlock.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_landlock.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-landlock.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_LANDLOCK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-landlock.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_LANDLOCK.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-landlock.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LOG: &str = "kernel/logs/w25-landlock/carrier-release.host-smp1-m768.log";
    const DIFF: &str = "kernel/logs/corr-w25-landlock/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-landlock/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-landlock/head-failed.txt";
    const MARK: &str = "corr-w25-landlock";

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The 1-based line at `n` (empty string out of range).
    fn line_at(text: &str, n: usize) -> &str {
        text.lines().nth(n - 1).unwrap_or("")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Lines containing `needle`.
    fn hits(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        git(&["merge-base", "HEAD", "origin/wave1/integration"])
            .trim()
            .to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..HEAD");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the merge
    /// base (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..HEAD");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    // === F-W25LL-REV-1 (m, integrator-owned union-loss):
    //        the prov clause's `/* Re-aim (w25-` opener
    //        stands verbatim at tip -- verified healed, not
    //        authored by this lane.

    /// Re-derived: `init/src/loader.rs` carries the healed
    /// prov clause `/* Re-aim (w25-landlock, FEATURED
    /// re-measure): the eleven w25ll census arms ...` sitting
    /// after the `(integrator, w25-clone3 union)` clause's
    /// `*/`, the armed band literals (`base: 3840`,
    /// `limit: 4054`) stand, and the impl pin's own
    /// `stage_span_reaimed` needle is present again. The
    /// heal is integrator-owned: this lane's committed delta
    /// touches zero `init/` bytes, so the restored opener
    /// cannot be a lane authorship.
    #[test]
    fn corr_rev1_prov_clause_healed() {
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("base: 3840"));
        assert!(loader.contains("limit: 4096")); /* heal (w25-heal-mechanical, AMBIENT_RED L954): limit: 4055->limit: 4096, band 3888..4054 inside fence headroom 4054..4096->band 3840..4096 inside fence headroom 4054..4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(loader.contains("(integrator, w25-clone3 union)"));
        // The healed clause opener -- the 12 bytes the merge
        // resolve dropped -- stands verbatim, `/*` included.
        assert!(
            loader.contains(
                "/* Re-aim (w25-landlock, FEATURED re-measure): the eleven w25ll census arms"
            ),
            "prov clause opener `/* Re-aim (w25-` lost again"
        );
        // Position: the landlock clause sits after the
        // clone3 integrator clause's `*/`.
        let clone3 = loader
            .find("(integrator, w25-clone3 union)")
            .expect("clone3 union clause missing");
        let clause = loader
            .find("/* Re-aim (w25-landlock, FEATURED re-measure):")
            .expect("landlock prov clause missing");
        assert!(
            clone3 < clause,
            "prov clause precedes the clone3 union clause"
        );
        assert!(
            loader[clone3..clause].contains("*/"),
            "prov clause not after the clone3 clause's */"
        );
        // The surviving measure tail still stands (the
        // review re-derived every claim in it).
        for needle in [
            "149 PT_LOAD pages (123+15+11)",
            "demand 166",
            "band 3840..4096 inside fence headroom 4054..4096",
        ] {
            assert!(loader.contains(needle), "prov tail lost {needle}");
        }
        // Verified-healed, not authored: this lane's delta
        // is zero init/ bytes.
        let base = merge_base();
        assert!(
            diff_names(&base, &["init"]).is_empty(),
            "this lane authored init bytes -- the heal is the integrator's"
        );
    }

    // === F-W25LL-REV-2 (n): the `| w25-landlock |` TRACK-U
    //        row's :42952 garble quote is byte-exact.

    /// Re-derived: the carrier :42952 carries
    /// `w25qcz prhintk-omute  rc=1w` (TWO spaces -- the
    /// byte-loss situs mid-word is the record's evidentiary
    /// value); the impl row's backtick quote now matches
    /// byte-exact and the single-space form is gone from
    /// that row; the lane sidecar's own quote was already
    /// correct and stands.
    #[test]
    fn corr_rev2_tracku_garble_byte_exact() {
        let log = read_anchor(LOG);
        assert!(
            line_at(&log, 42_952).contains("?veridian-ldd guest:e w25qcz prhintk-omute  rc=1w"),
            "carrier :42952 moved"
        );
        assert_eq!(
            hits(&log, "prhintk-omute  rc=1w"),
            1,
            "the two-space garble is not a singleton in the carrier"
        );
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-landlock");
        assert!(!row.is_empty(), "w25-landlock TRACK-U row missing");
        // FIXED: the row's quote carries the verbatim two
        // spaces and the dropped-space form is gone.
        assert!(
            row.contains("`?veridian-ldd guest:e w25qcz prhintk-omute  rc=1w`"),
            "TRACK-U row's garble quote not byte-exact"
        );
        assert!(
            !row.contains("prhintk-omute rc=1w"),
            "the single-space quote survives in the impl row"
        );
        // The sidecar already quoted it correctly (re-anchor).
        let sc = read_anchor(LANE_SIDECAR);
        assert!(
            sc.contains("prhintk-omute  rc=1w"),
            "lane sidecar's two-space quote moved"
        );
    }

    // === F-W25LL-REV-3 (n): the lane doc's feed claim names
    //        only marks the carrier carries -- `w24 m fed`
    //        the run's fed mark, the w25fp latch disclosed
    //        staged-but-unfired.

    /// Re-derived: the carrier carries `w24 m fed gen=0
    /// @exits=1` exactly once (:9589) and zero `w25fp fed`
    /// lines, while the w25fp script's 220 staged bytes read
    /// `stq=220` in the zero-fielded `w25fp done:` census at
    /// :103409. The doc's foreign-feeds sentence now records
    /// the run's fed mark as `w24 m fed` alone and discloses
    /// the w25fp latch stayed unfired this run -- it no
    /// longer names `w25fp fed` among the marks paced onto
    /// COM1 RX during the run.
    #[test]
    fn corr_rev3_doc_feed_latch_honest() {
        let log = read_anchor(LOG);
        // Re-anchors: carrier facts the claim must match.
        assert_eq!(hits(&log, "w24 m fed"), 1, "w24 feed not a singleton");
        assert_eq!(hits(&log, "w25fp fed"), 0, "a w25fp fed latch fired");
        assert!(
            line_at(&log, 9_589).contains("[vmm_smoke] w24 m fed gen=0 @exits=1"),
            "w24 m fed moved off :9589"
        );
        assert!(
            line_at(&log, 103_409).contains("w25fp done:")
                && line_at(&log, 103_409).contains("stq=220"),
            "the zero-fielded w25fp census / stq=220 moved"
        );
        // FIXED: the doc names `w24 m fed` verbatim as the
        // run's fed mark, discloses the staged-but-unfired
        // w25fp latch with its staged-byte count, and no
        // longer carries the finding's misnamed phrase.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("`w24 m fed gen=0 @exits=1` (:9589)"),
            "doc does not name w24 m fed as the run's fed mark"
        );
        assert!(
            doc.contains("staged-but-unfired") && doc.contains("stq=220"),
            "doc does not disclose the staged-but-unfired w25fp latch"
        );
        assert!(
            !doc.contains("`w25fp fed`) onto COM1 RX during the run"),
            "doc still names the unfired w25fp fed latch as this run's mark"
        );
    }

    // === The three defect pins + finding ids are intact;
    //        the append-only addendum closes exactly the
    //        three findings.

    /// The three `defect_*_w25ll_rev*` pin names exist
    /// verbatim in the frozen review pin file, the review
    /// doc's own finding headings (m-1 / n-1 / n-2) stand,
    /// and the append-only corrective addendum names the
    /// F-W25LL-REV-* ids and marks every finding CLOSED
    /// (F-1 closed-verified-healed, not edited).
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25ll_rev1_prov_clause_opener_lost",
            "defect_n_w25ll_rev2_tracku_garble_quote_spacing",
            "defect_n_w25ll_rev3_doc_feed_latch_unfired",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["### m-1", "### n-1", "### n-2"] {
            assert!(doc.contains(id), "finding heading {id} absent");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-landlock)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in ["F-W25LL-REV-1", "F-W25LL-REV-2", "F-W25LL-REV-3"] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "the addendum must close exactly the three findings"
        );
    }

    // === Scope guard: record surfaces only -- zero
    //        production bytes, the frozen pin untouched,
    //        the review doc append-only.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `init`,
    /// `libveridian`, `vmm_smoke`, or `tools` bytes; the
    /// frozen review pin file and the impl pin/sidecar/
    /// carrier are byte-identical; the review doc delta is
    /// append-only (zero deletions); the TRACKER delta is
    /// confined to the `| w25-landlock |` row plus the new
    /// `| corr-w25-landlock |` END row; the lane doc delta
    /// is a single hunk (the foreign-feeds paragraph);
    /// everything else sits on declared record surfaces.
    #[test]
    fn corr_scope_records_domain_only() {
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
        // Frozen + evidence surfaces byte-identical.
        for p in [REV_PIN, IMPL_PIN, LANE_SIDECAR, LOG] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only over the
        // merge base -- the findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The TRACKER delta touches only the corrected impl
        // row and the new corr END row.
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            assert!(
                body.starts_with("| w25-landlock |") || body.starts_with("| corr-w25-landlock |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // The lane-doc delta is one hunk -- the foreign
        // staged-feeds paragraph alone.
        let ddoc = diff_text(&base, LANE_DOC);
        let hunks = ddoc.lines().filter(|l| l.starts_with("@@")).count();
        assert_eq!(hunks, 1, "lane doc delta spans {hunks} regions");
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_DOC,
            LIB_RS,
            SELF_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-landlock/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files exist,
    /// US-ASCII authored surfaces, the review addendum
    /// marked, and the `.gitignore` negations for the
    /// lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-landlock |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-landlock");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-landlock").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_landlock;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_landlock;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_landlock\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-landlock |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_ipv6 <
        // r_corr_w25_landlock < r_corr_w25_memfd_seal.
        let mine = line_idx(&lib, "\"r_corr_w25_landlock\"");
        let prev = line_idx(&lib, "\"r_corr_w25_ipv6\"");
        let next = line_idx(&lib, "\"r_corr_w25_memfd_seal\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-landlock-rev |.
        let rev_row = line_idx(&lib, "\"| w25-landlock-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-landlock |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25LL-REV-1", "F-W25LL-REV-2", "F-W25LL-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, LANE_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_landlock") || l.contains("corr-w25-landlock"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-landlock/ -- the .gitignore
        // negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-landlock/**/*.log",
            "!kernel/logs/corr-w25-landlock/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
