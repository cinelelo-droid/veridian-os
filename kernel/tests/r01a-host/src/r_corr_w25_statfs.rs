//! CORRECTIVE leg -- lane `corr-w25-statfs` closing the
//! three findings of the hostile review `rev-w25-statfs`
//! (verdict REVISE -- 0C/0M/0m/3nn, report
//! `docs/tracku/reviews/w25-statfs.md`; the review merged
//! at `6f4871481` on `wave1/integration` and this lane
//! branched off `origin/wave1/integration` tip `eca5e3054`
//! -- the tip carrying that merge plus the integrator heal,
//! so no fuse was needed). All three findings are
//! record-surface prose drift -- nothing in the measured
//! contract was falsified: the pack script's header comment
//! describes the mount cutover with backwards magics plus an
//! invented blk/size (F-W25ST-REV-1), the lane doc's
//! mark-discipline paragraph claims the stage mark is
//! skipped on failure where the persona emits it
//! unconditionally with ok=0 before the fail line
//! (F-W25ST-REV-2), and the impl pin's cnt comment states
//! the stale predicted ledger "15 namespace ops" where the
//! wire proved dr=13 (F-W25ST-REV-3). The frozen
//! `defect_n_w25st_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_statfs.rs` assert
//! the corrected states on the record surfaces; this module
//! re-derives the healed states host-side: the wire's cut
//! mark and the persona's mount call sites are re-read
//! verbatim, the emit-then-fail order is re-derived from the
//! flush/fail line order at every abort site in init.c, and
//! the true door ledger is recomputed from the persona's
//! call sites. Zero edits to the review pin file, the frozen
//! carrier pair, the lane + review sidecars, and the review
//! doc's findings (an append-only
//! `## Corrective addendum (corr-w25-statfs)` section closes
//! the report); the lane touches only record surfaces plus
//! comment text on the three declared fix sites (the pack
//! script header, the lane doc's mark-discipline paragraph,
//! the impl pin's cnt comment).
//!
//! Findings + closures:
//!  F-W25ST-REV-1 (nn) -- the pack script's cutover comment
//!      inverted the magics (858458f6 is RAMFS = the POST
//!      mount; 01021994 is TMPFS = the pre state), invented
//!      blk=512 (ramfs reports zero blocks), and invented
//!      size=2m (the size= option is `4m` and rides the
//!      /w25st.t tmpfs mount; the /w25st.sw ramfs cutover
//!      takes no size option). CLOSED: the comment names
//!      the wire truth `cut mrc=0 pre=01021994
//!      post=858458f6 blk=0` and puts size=4m on the .t
//!      mount where the persona passes it.
//!  F-W25ST-REV-2 (nn) -- the doc claimed "on failure the
//!      stage mark is skipped" -- falsified by the persona's
//!      emit-then-fail structure (`w25_ln_flush(&ln)`
//!      precedes `if (!v_*) fail(&ln, ...)` at every stage):
//!      on failure the mark prints ok=0 and the census
//!      counts it; the `w25st fail <stage>` line is
//!      additional. CLOSED: the doc records the true
//!      emission order.
//!  F-W25ST-REV-3 (nn) -- the impl pin's cnt comment stated
//!      flatly "15 namespace ops" while its own asserts
//!      require dr=13 (the lane's TRACK-U row already
//!      disclosed the 15->13 correction -- cls's ffd/tfd
//!      closes ride u_ok). CLOSED: the comment names 13 and
//!      marks 15 as the pre-wire prediction it was.
//!
//! Corr doc `docs/tracku/CORR_W25_STATFS.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-statfs.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-statfs/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_statfs.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_statfs.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_statfs.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-statfs.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_STATFS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-statfs.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-statfs.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-statfs.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_STATFS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-statfs/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-statfs/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-statfs-init.c";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-statfs-initramfs.sh";
    const DIFF: &str = "kernel/logs/corr-w25-statfs/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-statfs/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-statfs/head-failed.txt";
    const BASE_SUITE: &str = "kernel/logs/corr-w25-statfs/base-suite.log";
    const HEAD_SUITE: &str = "kernel/logs/corr-w25-statfs/head-suite.log";
    const MARK: &str = "corr-w25-statfs";

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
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

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`eca5e3054` -- the tip carrying the review merge
    /// `6f4871481` plus the integrator heal); head = this
    /// lane's last content commit `LANE_HEAD`. The commits
    /// above `LANE_HEAD` touch only this pin file (window
    /// literals + guard refinement) and the evidence logs,
    /// so the window still covers every authored byte
    /// outside them.
    const LANE_HEAD: &str = "2c21ec4dfb7135bdbcf854fbcd7a9839d5733239";
    fn merge_base() -> String {
        "eca5e30549a66fcd58a007b468536aef6990d54b".to_string()
    }

    /// `git diff --name-only <base>..<LANE_HEAD> -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-W25ST-REV-1 (nn): the pack script's cutover
    //        comment names the wire truth.

    /// The wire's own `w25st cut` mark and the persona's mount
    /// call sites re-read verbatim: the cutover on the same
    /// /w25st.sw path is tmpfs -> ramfs (`pre=01021994
    /// post=858458f6 blk=0`), and the size= option is `4m`
    /// passed to the /w25st.t tmpfs mount --
    /// `w25st_mount_ramfs` takes no data at all. The pack
    /// script's header comment now records exactly that and
    /// carries none of the falsified literals (the inverted
    /// magics, the invented blk=512, the invented size=2m).
    #[test]
    fn corr_rev1_pack_comment_wire_truth() {
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25st cut mrc=0 pre=01021994 post=858458f6 blk=0"),
            "F-1 premise gone: cut mark moved"
        );
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("w25st_mount_tmpfs(\"/w25st.t\", \"size=4m\")"),
            "F-1 premise gone: the size=4m tmpfs mount moved"
        );
        assert!(
            init.contains("w25st_mount_ramfs(\"/w25st.sw\")"),
            "F-1 premise gone: the ramfs cutover mount moved"
        );
        let pack = read_anchor(PACK_SH);
        for bad in ["pre=858458f6 post=01021994", "blk=512", "size=2m"] {
            assert!(
                !pack.contains(bad),
                "F-W25ST-REV-1 unhealed: pack comment still carries {bad}"
            );
        }
        for good in ["pre=01021994 post=858458f6 blk=0", "size=4m"] {
            assert!(
                pack.contains(good),
                "F-W25ST-REV-1 unhealed: pack comment missing the wire truth {good}"
            );
        }
    }

    // === F-W25ST-REV-2 (nn): the lane doc records the true
    //        emit-then-fail emission order.

    /// The persona's emit-then-fail structure re-derived from
    /// init.c source order: every one of the 18
    /// `fail(&ln, "<stage>")` abort sites is preceded by a
    /// fresh `w25_ln_flush(&ln)` after the previous abort
    /// site -- the stage mark flushes unconditionally
    /// carrying ok=<v> (ok=0 on failure), then the
    /// `w25st fail <stage>` line emits and the persona parks.
    /// The lane doc's mark-discipline paragraph now records
    /// that order and no longer claims the mark is skipped.
    #[test]
    fn corr_rev2_doc_emit_then_fail() {
        let init = read_anchor(INIT_C);
        let flushes: Vec<usize> = init
            .match_indices("w25_ln_flush(&ln)")
            .map(|(i, _)| i)
            .collect();
        let fails: Vec<usize> = init.match_indices("fail(&ln,").map(|(i, _)| i).collect();
        assert_eq!(flushes.len(), 20, "stage flush count moved");
        assert_eq!(fails.len(), 18, "abort site count moved");
        let mut prev_fail = 0usize;
        for f in &fails {
            let fl = flushes
                .iter()
                .filter(|x| **x < *f)
                .max()
                .copied()
                .unwrap_or(0);
            assert!(
                fl > prev_fail && fl < *f,
                "a stage's mark flush does not precede its fail site"
            );
            prev_fail = *f;
        }
        // And the wire fact the first carrier pass left: the
        // failed roo mark emitted with ok=0 and was counted.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("the stage mark is skipped"),
            "F-W25ST-REV-2 unhealed: doc still claims the mark is skipped"
        );
        for needle in ["emits unconditionally", "ok=0", "w25st fail <stage>` abort"] {
            assert!(
                doc.contains(needle),
                "F-W25ST-REV-2 unhealed: doc missing the honest order {needle}"
            );
        }
    }

    // === F-W25ST-REV-3 (nn): the impl pin's cnt comment
    //        names the proved ledger.

    /// The door ledger recomputed from the persona's call
    /// sites: the dr field counts the fdr/opf/ebf open+close
    /// pairs (3 + 3), the fmn dirfd open, the gwr create
    /// open, the two mkdirs, the unlink, and the two rmdirs
    /// -- 13 namespace ops (cls's ffd/tfd closes ride u_ok,
    /// not the dr ledger; the predicted 15 counted them).
    /// The wire's `w25st cnt sf=14 ff=7 dr=13 mt=4` agrees.
    /// The impl pin comment now names 13 and carries no stale
    /// 15-as-fact literal.
    #[test]
    fn corr_rev3_pin_cnt_comment_13() {
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25st cnt sf=14 ff=7 dr=13 mt=4"),
            "F-3 premise gone: cnt ledger moved"
        );
        let init = read_anchor(INIT_C);
        let opens = init
            .matches("w25_open(\"/\", O_RDONLY | W25ST_O_DIRECTORY")
            .count()
            + init
                .matches("w25_open(\"/\", O_RDONLY | W25ST_O_PATH")
                .count()
            + init
                .matches("w25_open(\"/w25st.t\", O_RDONLY | W25ST_O_DIRECTORY")
                .count()
            + init.matches("w25_open(\"/w25st.t/w25st.bin\"").count();
        let closes: usize = ["dfd", "ofd", "zfd"]
            .iter()
            .map(|n| init.matches(&format!("w25_close({n})")).count())
            .sum();
        let misc = init.matches("w25st_mkdir(").count()
            + init.matches("w25st_rmdir(").count()
            + init.matches("w25st_unlink(").count();
        assert_eq!(opens + closes + misc, 13, "dr ledger recomputed != 13");
        // The u_ok closes stay outside the dr ledger.
        assert!(
            init.contains("w25_close(ffd)") && init.contains("w25_close(tfd)"),
            "F-3 premise gone: cls u_ok closes moved"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("15 namespace ops"),
            "F-W25ST-REV-3 unhealed: pin comment still carries '15 namespace ops'"
        );
        assert!(
            pin.contains("13 namespace ops"),
            "F-W25ST-REV-3 unhealed: pin comment does not name 13"
        );
    }

    // === The defect pins stand verbatim; the review doc's
    //        findings stand verbatim and the append-only
    //        corrective addendum closes all three.

    /// Every `defect_n_w25st_rev*` pin exists verbatim in the
    /// frozen review pin file (zero diff over the merge
    /// base), every finding id is verbatim in the review doc
    /// (append-only delta), and the addendum marks all three
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25st_rev1_pack_comment_falsified",
            "defect_n_w25st_rev2_doc_fail_skip_falsified",
            "defect_n_w25st_rev3_pin_comment_stale_15",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let base = merge_base();
        assert!(
            diff_names(&base, &[REV_PIN]).is_empty(),
            "frozen review pin edited"
        );
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25ST-REV-1", "F-W25ST-REV-2", "F-W25ST-REV-3"] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        // The review doc delta is append-only -- the findings
        // stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-statfs)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in ["F-W25ST-REV-1", "F-W25ST-REV-2", "F-W25ST-REV-3"] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            3,
            "the addendum must close all three findings"
        );
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25ST-REV-1", "F-W25ST-REV-2", "F-W25ST-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        assert!(corr.contains(MARK), "corr doc unmarked");
    }

    // === Scope guard: the declared fix surfaces plus the
    //        record surfaces -- zero kernel/src, shared,
    //        libveridian, vmm_smoke, pm, init bytes; the
    //        tools delta confined to the pack script's header
    //        comment lines; the impl-pin delta confined to
    //        comment lines; the frozen pins + carrier +
    //        evidence untouched; the review doc append-only;
    //        the doc + pack + impl-pin removed lines confined
    //        to the falsified literals; the TRACKER delta the
    //        new END row only; lib.rs + .gitignore add-only.

    /// The lane delta over the merge-base window touches no
    /// `kernel/src`, `shared`, `libveridian`, `vmm_smoke`,
    /// `pm`, or `init` bytes; the `tools` delta is exactly
    /// `pack-w25-statfs-initramfs.sh` and its changed lines
    /// are all `#` comment text; the impl pin's changed lines
    /// are all `//` comment text; the frozen review pin,
    /// carrier pair, lane + review sidecars, and both
    /// `kernel/logs/{w25,rev-w25}-statfs/` dirs are
    /// byte-identical; the review doc delta is append-only;
    /// the pack/doc/impl-pin removed lines each carry a
    /// falsified literal; the TRACKER delta is the new
    /// `| corr-w25-statfs |` END row only; the lib.rs +
    /// .gitignore deltas are add-only; everything else sits
    /// on declared record surfaces.
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "pm",
            "init",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // The tools delta is exactly the pack script, and its
        // changed lines are all `#` comment text.
        let tools_names = diff_names(&base, &["tools"]);
        assert_eq!(
            tools_names,
            vec![PACK_SH.to_string()],
            "unexpected tools delta: {tools_names:?}"
        );
        for l in diff_text(&base, PACK_SH).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            assert!(
                body.trim_start().starts_with('#'),
                "pack delta touched a non-comment line: {body:?}"
            );
        }
        // The impl-pin delta is confined to `//` comment
        // lines.
        for l in diff_text(&base, IMPL_PIN).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            assert!(
                body.trim_start().starts_with("//"),
                "impl pin delta touched a non-comment line: {body:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            LOG,
            LOG_CMD,
            REV_SIDECAR,
            LANE_SIDECAR,
            "kernel/logs/w25-statfs",
            "kernel/logs/rev-w25-statfs",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only -- the
        // findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The pack script's removed lines each carry a
        // falsified cutover literal.
        for l in diff_text(&base, PACK_SH).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    b.contains("pre=858458f6 post=01021994")
                        || b.contains("blk=512")
                        || b.contains("size=2m"),
                    "pack delta exceeded the fix site: {b:?}"
                );
            }
        }
        // The lane doc's delta is the single
        // falsified-paragraph hunk: a bounded set of
        // removed lines inside the one hunk whose joined
        // text carries the "stage mark is skipped" claim
        // (wrap-carry lines need not each carry a needle).
        let doc_diff = diff_text(&base, LANE_DOC);
        let mut hunks = 0usize;
        let mut removed: Vec<&str> = Vec::new();
        for l in doc_diff.lines() {
            if l.starts_with("@@") {
                hunks += 1;
            } else if l.starts_with('-') && !l.starts_with("---") {
                removed.push(&l[1..]);
            }
        }
        assert_eq!(hunks, 1, "doc delta is not a single fix-site hunk");
        assert!(
            removed.len() <= 8,
            "doc delta removed {} lines -- beyond the fix-site paragraph",
            removed.len()
        );
        assert!(
            removed.join("\n").contains("the stage mark is skipped"),
            "doc delta does not remove the falsified claim"
        );
        // The impl pin's removed lines each carry the stale
        // predicted-ledger literal.
        for l in diff_text(&base, IMPL_PIN).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    b.contains("15 namespace ops"),
                    "impl pin delta exceeded the fix site: {b:?}"
                );
            }
        }
        // The TRACKER delta is confined to this lane's END
        // row.
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| corr-w25-statfs |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // .gitignore + lib.rs add-only.
        for path in [GITIGNORE, LIB_RS] {
            for l in diff_text(&base, path).lines() {
                if l.starts_with('-') && !l.starts_with("---") {
                    panic!("{path} delta removed a line: {l:?}");
                }
            }
        }
        for l in diff_text(&base, LIB_RS).lines() {
            let body = match l.strip_prefix('+') {
                Some(b) if !l.starts_with("+++") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            let t = body.trim_start();
            assert!(
                t.contains("corr_w25_statfs")
                    || t.contains("corr-w25-statfs")
                    || t.starts_with("//")
                    || t.starts_with("/*")
                    || t.starts_with("pub mod "),
                "lib.rs delta added an unrelated line: {body:?}"
            );
        }
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_DOC,
            LIB_RS,
            SELF_RS,
            IMPL_PIN,
            PACK_SH,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-statfs/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files exist,
    /// US-ASCII authored surfaces, the review addendum
    /// marked, and the `.gitignore` negations for the lane's
    /// gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-statfs |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-statfs");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-statfs").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_statfs;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_statfs;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_statfs\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-statfs |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_splice <
        // r_corr_w25_statfs < r_corr_w25_syncfs.
        let mine = line_idx(&lib, "\"r_corr_w25_statfs\"");
        let prev = line_idx(&lib, "\"r_corr_w25_splice\"");
        let next = line_idx(&lib, "\"r_corr_w25_syncfs\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-statfs-rev |.
        let rev_row = line_idx(&lib, "\"| w25-statfs-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-statfs |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25ST-REV-1", "F-W25ST-REV-2", "F-W25ST-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to.
        for path in [
            SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR, LANE_DOC, IMPL_PIN, PACK_SH,
        ] {
            assert_ascii(path);
        }
        // TRACKER/LIB carry pre-existing non-ASCII bytes --
        // line-level ASCII on the lines this lane added.
        let base = merge_base();
        for path in [LIB_RS, TRACKER] {
            for l in diff_text(&base, path).lines() {
                if let Some(b) = l.strip_prefix('+') {
                    if !l.starts_with("+++") {
                        assert!(b.is_ascii(), "non-ASCII added line in {path}");
                    }
                }
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-statfs/ -- the .gitignore
        // negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED, BASE_SUITE, HEAD_SUITE] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-statfs/**/*.log",
            "!kernel/logs/corr-w25-statfs/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
