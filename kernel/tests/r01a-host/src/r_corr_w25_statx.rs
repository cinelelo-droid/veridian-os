//! CORRECTIVE leg -- lane `corr-w25-statx` closing the five
//! findings of the hostile review `rev-w25-statx` (verdict
//! REVISE -- 0C/0M/0m/5nn, report
//! `docs/tracku/reviews/w25-statx.md`; the review merged at
//! `bafeafc4a` on `wave1/integration` and this lane branched
//! off `origin/wave1/integration` tip `4434f9cef` -- the tip
//! carrying that merge plus the integrator heals, so no fuse
//! was needed). All five findings are record-surface prose
//! drift -- nothing in the measured contract was falsified:
//! the lane doc's mark-discipline paragraph claims the stage
//! mark is skipped on failure where the persona emits it
//! unconditionally with ok=<v> before the fail line
//! (F-W25TX-REV-1, the F-W25ST-REV-2 class recurring); the
//! twenty-six miscount prose spans the doc x2 + the impl
//! sidecar + the impl pin's own comments where the machinery
//! + wire both count 27 (F-W25TX-REV-2); the impl pin's mkd
//! asserts mislabel their doors -- `rc3` named "symlink rc"
//! binds the third mkdir, `lr` named "readlink rc" binds the
//! symlink return, and no readlink door exists in this lane
//! (F-W25TX-REV-3; the adjacent `rc2` "open rc" label --
//! binding the second mkdir -- is the same mislabel healed
//! under the same FIXED clause); the doc's dr ledger gloss
//! invents readlink/pipe ops where the real 18 decompose to
//! mkdir x3 + symlink x1 + open x5 + close x4 + unlink x2 +
//! rmdir x3 (F-W25TX-REV-4); and the pack header records a
//! TYPE-only ask narrowing to "full mask" where the wire
//! records the BASIC_STATS|MNT_ID floor `msk=17ff`
//! (F-W25TX-REV-5). The frozen `defect_n_w25tx_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_statx.rs` assert the
//! corrected states on the record surfaces; this module
//! re-derives the healed states host-side: emit-then-fail is
//! re-derived from the flush/fail source order at every
//! abort site in init.c, the 27 census arms are re-counted
//! in linux_leg.rs, the mkd door labels are re-read against
//! init.c's bindings, the dr=18 decomposition is recomputed
//! from the persona's call sites, and the nrm floor mark is
//! re-read off the committed carrier. Zero edits to the
//! review pin file, the frozen carrier pair, the rev sidecar
//! + evidence dir, and the review doc's findings (an
//! append-only `## Corrective addendum (corr-w25-statx)`
//! section closes the report); the lane touches only record
//! surfaces: doc + impl-sidecar prose, impl-pin assert-label
//! strings + `//` comments, and the pack script's `#`
//! header comment.
//!
//! Findings + closures:
//!  F-W25TX-REV-1 (nn) -- the doc claimed "on failure the
//!      stage mark is skipped" -- falsified by the persona's
//!      emit-then-fail structure (`w25_ln_flush(&ln)`
//!      precedes `if (!v_*) fail(&ln, ...)` at every stage):
//!      on failure the mark prints ok=0 and the census
//!      counts it; the `w25tx fail <stage>` line is
//!      additional. CLOSED: the doc records the true
//!      emission order (the healed statfs wording verbatim).
//!  F-W25TX-REV-2 (nn) -- "twenty-six" miscounted the 27
//!      census arms across the doc x2, the impl sidecar, and
//!      the impl pin's comments (the commit body's "all 26
//!      stages" is merged history and stands unfixable, as
//!      the review itself records). CLOSED: the surfaces
//!      name 27 (the doc's "twenty-seven stage markers" /
//!      "twenty-seven w25tx census arms", the sidecar's "all
//!      25 stage marks + cnt/all", the pin comments
//!      twenty-seven).
//!  F-W25TX-REV-3 (nn) -- the impl pin's mkd asserts swapped
//!      the labels: rc3 named "symlink rc" binds the third
//!      mkdir (`long r3 = w25tx_mkdir("/w25tx.sw")`), lr
//!      named "readlink rc" binds `w25tx_symlink()`'s return
//!      -- and rc2 named "open rc" binds the second mkdir
//!      (same mislabel class, healed here). CLOSED: each
//!      assert names the door it actually checks -- rc2
//!      mkdir2, rc3 mkdir3, lr symlink.
//!  F-W25TX-REV-4 (nn) -- the doc's dr gloss invented
//!      "readlink/pipe" ops; the real dr=18 is mkdir x3 +
//!      symlink x1 + open x5 + close x4 + unlink x2 +
//!      rmdir x3 (cls's dfd close rides u_ok). CLOSED: the
//!      gloss names the real ops.
//!  F-W25TX-REV-5 (nn) -- the pack header's "(TYPE-only ->
//!      full mask)" misstated the narrowing: the wire's
//!      `w25tx nrm req=0001 msk=17ff` is the
//!      BASIC_STATS|MNT_ID floor, not the 1fff full mask.
//!      CLOSED: the comment names the floor.
//!
//! Corr doc `docs/tracku/CORR_W25_STATX.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-statx.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-statx/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_statx.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_statx.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_statx.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-statx.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_STATX.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-statx.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-statx.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-statx.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_STATX.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-statx/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-statx/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-statx-init.c";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-statx-initramfs.sh";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const DIFF: &str = "kernel/logs/corr-w25-statx/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-statx/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-statx/head-failed.txt";
    const BASE_SUITE: &str = "kernel/logs/corr-w25-statx/base-suite.log";
    const HEAD_SUITE: &str = "kernel/logs/corr-w25-statx/head-suite.log";
    const MARK: &str = "corr-w25-statx";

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
    /// (`4434f9cef` -- the tip carrying the review merge
    /// `bafeafc4a` plus the integrator heals); head = this
    /// lane's last content commit `LANE_HEAD`. The commits
    /// above `LANE_HEAD` touch only this pin file (window
    /// literals + guard refinement) and the evidence logs,
    /// so the window still covers every authored byte
    /// outside them.
    const LANE_HEAD: &str = "9004e8ff265e615e0b968a8552beb1762484aa8c";
    fn merge_base() -> String {
        "4434f9cef3bab5f7cb83f07bcd877a5e1a39e9dc".to_string()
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

    /// Occurrences of `needle` in `hay`.
    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    // === F-W25TX-REV-1 (nn): the lane doc records the true
    //        emit-then-fail emission order.

    /// The persona's emit-then-fail structure re-derived from
    /// init.c source order: every one of the 25
    /// `fail(&ln, "<stage>")` abort sites is preceded by a
    /// fresh `w25_ln_flush(&ln)` after the previous abort
    /// site -- the stage mark flushes unconditionally
    /// carrying ok=<v> (ok=0 on failure), then the
    /// `w25tx fail <stage>` line emits and the persona parks
    /// (the 27 flushes are the 25 stage marks + cnt + all --
    /// cnt/all carry no abort site). The lane doc's
    /// mark-discipline paragraph now records that order and
    /// no longer claims the mark is skipped.
    #[test]
    fn corr_rev1_doc_emit_then_fail() {
        let init = read_anchor(INIT_C);
        let flushes: Vec<usize> = init
            .match_indices("w25_ln_flush(&ln)")
            .map(|(i, _)| i)
            .collect();
        let fails: Vec<usize> = init.match_indices("fail(&ln,").map(|(i, _)| i).collect();
        assert_eq!(flushes.len(), 27, "stage flush count moved");
        assert_eq!(fails.len(), 25, "abort site count moved");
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
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("the stage mark is skipped"),
            "F-W25TX-REV-1 unhealed: doc still claims the mark is skipped"
        );
        for needle in ["emits unconditionally", "ok=0", "w25tx fail <stage>` abort"] {
            assert!(
                doc.contains(needle),
                "F-W25TX-REV-1 unhealed: doc missing the honest order {needle}"
            );
        }
    }

    // === F-W25TX-REV-2 (nn): the record surfaces name the
    //        true 27 census arms.

    /// The census machinery re-counted: 27 unguarded
    /// `contains("w25tx <stage> ")` arms at BOTH the THR-line
    /// drain and the tail-flush mirror (54 arm sites), 30
    /// counter decls (27 mark + sx/dr/mt), and the wire emits
    /// exactly 27 counted `w25tx` marks. The doc, the impl
    /// sidecar, and the impl pin's own comments now name 27
    /// and carry no twenty-six miscount literal.
    #[test]
    fn corr_rev2_stage_count_27() {
        let leg = read_anchor(LEG);
        let mut arms = 0usize;
        for st in [
            "ini", "roo", "prc", "syf", "dev", "mkd", "reg", "sln", "dfr", "emp", "opf", "bth",
            "nrm", "nbk", "mnt", "cut", "chr", "pip", "eno", "enp", "ebd", "ent", "ein", "eft",
            "cls", "cnt", "all",
        ] {
            arms += count(&leg, &format!("contains(\"w25tx {st} \")"));
        }
        assert_eq!(arms, 54, "F-2 premise gone: arm count drifted");
        let text = read_anchor(LOG);
        assert_eq!(
            count(&text, "guest: w25tx "),
            27,
            "F-2 premise gone: wire mark count drifted"
        );
        let doc = read_anchor(LANE_DOC);
        assert_eq!(
            count(&doc, "twenty-six"),
            0,
            "F-W25TX-REV-2 unhealed: doc still carries a twenty-six miscount"
        );
        // The healed claims wrap mid-phrase at the doc's
        // 72-col discipline -- match on the flattened text.
        let flat = doc.replace('\n', " ");
        for needle in [
            "the twenty-seven stage markers",
            "the twenty-seven w25tx census arms",
        ] {
            assert!(
                flat.contains(needle),
                "F-W25TX-REV-2 unhealed: doc missing {needle}"
            );
        }
        let sc = read_anchor(LANE_SIDECAR);
        assert!(
            !sc.contains("all 26 stage marks"),
            "F-W25TX-REV-2 unhealed: impl sidecar still says 26 stage marks"
        );
        assert!(
            sc.contains("all 25 stage marks"),
            "F-W25TX-REV-2 unhealed: impl sidecar does not name the 25 stage marks"
        );
        // The same miscount class sat in the impl pin's own
        // comments (a pinned surface, healed under F-2's
        // surfaces-name-27 clause).
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(
            count(&pin, "twenty-six"),
            0,
            "F-W25TX-REV-2 unhealed: impl pin comments still carry a twenty-six miscount"
        );
    }

    // === F-W25TX-REV-3 (nn): the impl pin's mkd asserts name
    //        the door each field actually checks.

    /// init.c re-read verbatim: `rc` binds the first mkdir
    /// (/w25tx.d), `rc2` the second (/w25tx.t), `rc3` the
    /// third (/w25tx.sw), `fr`/`w` the scratch-file
    /// open/write, `lr` `w25tx_symlink()`'s return, `pr` the
    /// pre-mount statx -- no readlink door exists in this
    /// lane at all. The impl pin's assert labels now name
    /// exactly those doors (mkdir / mkdir2 / mkdir3 / write
    /// / symlink / pre-mount mask); the swapped "symlink" on
    /// rc3 and "readlink" on lr -- and the adjacent same-
    /// class "open rc" on rc2 -- are gone.
    #[test]
    fn corr_rev3_mkd_labels() {
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("r = w25tx_mkdir(\"/w25tx.d\""),
            "F-3 premise gone: rc not bound to .d mkdir"
        );
        assert!(
            init.contains("r2 = w25tx_mkdir(\"/w25tx.t\""),
            "F-3 premise gone: rc2 not bound to .t mkdir"
        );
        assert!(
            init.contains("long r3 = w25tx_mkdir(\"/w25tx.sw\""),
            "F-3 premise gone: rc3 not bound to .sw mkdir"
        );
        assert!(
            init.contains("lr = w25tx_symlink("),
            "F-3 premise gone: lr not bound to symlink"
        );
        assert!(
            !init.contains("readlink"),
            "F-3 premise gone: a readlink door appeared"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("mkd readlink rc != 0"),
            "F-W25TX-REV-3 unhealed: pin still calls lr a readlink rc"
        );
        for needle in [
            "sfield(mkd, \" rc2=\"), 0, \"mkd mkdir2 rc != 0\"",
            "sfield(mkd, \" rc3=\"), 0, \"mkd mkdir3 rc != 0\"",
            "sfield(mkd, \" lr=\"), 0, \"mkd symlink rc != 0\"",
        ] {
            assert!(
                pin.contains(needle),
                "F-W25TX-REV-3 unhealed: pin missing the honest label {needle}"
            );
        }
    }

    // === F-W25TX-REV-4 (nn): the doc's dr ledger gloss names
    //        the real ops.

    /// The door ledger recomputed from the persona's call
    /// sites: 18 `n_dr++` sites = mkdir x3 (`/w25tx.d`,
    /// `/w25tx.t`, `/w25tx.sw`) + symlink x1 + open x5
    /// (mkd's scratch create + dfr's dirfd + opf's O_PATH +
    /// ebd's dirfd + ent's file-as-dirfd) + close x4 (mkd's
    /// scratch close + opf + ebd + ent; cls's dfd close rides
    /// u_ok and the pip/pipefd closes ride their own stage) +
    /// unlink x2 + rmdir x3. No readlink call exists and no
    /// pipe op rides the dr ledger. The doc's gloss now names
    /// that decomposition.
    #[test]
    fn corr_rev4_ledger_gloss() {
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "n_dr++"), 18, "F-4 premise gone: dr sites");
        assert!(
            !init.contains("readlink"),
            "F-4 premise gone: readlink call appeared"
        );
        let opens = init.matches("w25_open(\"/w25tx.d/f\"").count()
            + init.matches("w25_open(\"/w25tx.d\"").count()
            + init.matches("w25_open(w25tx_target").count();
        assert_eq!(opens, 5, "dr open sites moved: {opens}");
        let closes = init.matches("w25_close((int)fr)").count()
            + init.matches("w25_close(ofd)").count()
            + init.matches("w25_close(zfd)").count()
            + init.matches("w25_close(efd)").count();
        assert_eq!(closes, 4, "dr close sites moved: {closes}");
        let misc = init.matches("w25tx_mkdir(").count()
            + init.matches("w25tx_symlink(").count()
            + init.matches("w25tx_unlink(").count()
            + init.matches("w25tx_rmdir(").count();
        assert_eq!(misc, 9, "dr misc sites moved: {misc}");
        assert_eq!(opens + closes + misc, 18, "dr ledger != 18");
        // cls's dfd close rides u_ok, not the dr ledger.
        assert!(
            init.contains("w25_close(dfd) == 0"),
            "F-4 premise gone: cls u_ok close moved"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("open/close/readlink/pipe legs"),
            "F-W25TX-REV-4 unhealed: doc still invents readlink/pipe ops"
        );
        for needle in [
            "mkdir x3",
            "symlink x1",
            "open x5",
            "close x4",
            "unlink x2",
            "rmdir x3",
        ] {
            assert!(
                doc.contains(needle),
                "F-W25TX-REV-4 unhealed: doc gloss missing {needle}"
            );
        }
    }

    // === F-W25TX-REV-5 (nn): the pack header names the
    //        narrow-request floor.

    /// The wire's own `w25tx nrm req=0001 msk=17ff` mark
    /// re-read off the committed carrier: a TYPE-only ask
    /// narrows to the BASIC_STATS|MNT_ID floor (0x17ff), not
    /// the 1fff full mask the lane's vocabulary uses. The
    /// pack script's header comment now names the floor; the
    /// falsified literal is gone (it wrapped across the
    /// header's :16-17, so the needle carries the wrap).
    #[test]
    fn corr_rev5_pack_floor() {
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25tx nrm req=0001 msk=17ff"),
            "F-5 premise gone: nrm mark moved"
        );
        let pack = read_anchor(PACK_SH);
        assert!(
            !pack.contains("TYPE-only ->\n# full mask"),
            "F-W25TX-REV-5 unhealed: pack comment still says full mask"
        );
        for needle in ["BASIC_STATS|MNT_ID floor", "0x17ff"] {
            assert!(
                pack.contains(needle),
                "F-W25TX-REV-5 unhealed: pack comment missing the floor {needle}"
            );
        }
    }

    // === The defect pins stand verbatim; the review doc's
    //        findings stand verbatim and the append-only
    //        corrective addendum closes all five.

    /// Every `defect_n_w25tx_rev*` pin exists verbatim in the
    /// frozen review pin file (zero diff over the merge
    /// base), every finding id is verbatim in the review doc
    /// (append-only delta), and the addendum marks all five
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25tx_rev1_doc_fail_skip_falsified",
            "defect_n_w25tx_rev2_stage_count_26",
            "defect_n_w25tx_rev3_pin_lr_readlink_mislabel",
            "defect_n_w25tx_rev4_doc_ledger_readlink_pipe",
            "defect_n_w25tx_rev5_pack_comment_full_mask",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let base = merge_base();
        assert!(
            diff_names(&base, &[REV_PIN]).is_empty(),
            "frozen review pin edited"
        );
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25TX-REV-1",
            "F-W25TX-REV-2",
            "F-W25TX-REV-3",
            "F-W25TX-REV-4",
            "F-W25TX-REV-5",
        ] {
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
            .split("## Corrective addendum (corr-w25-statx)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in [
            "F-W25TX-REV-1",
            "F-W25TX-REV-2",
            "F-W25TX-REV-3",
            "F-W25TX-REV-4",
            "F-W25TX-REV-5",
        ] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            5,
            "the addendum must close all five findings"
        );
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25TX-REV-1",
            "F-W25TX-REV-2",
            "F-W25TX-REV-3",
            "F-W25TX-REV-4",
            "F-W25TX-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        assert!(corr.contains(MARK), "corr doc unmarked");
    }

    // === Scope guard: the declared fix surfaces plus the
    //        record surfaces -- zero kernel/src, shared,
    //        libveridian, vmm_smoke, pm, init bytes; the
    //        tools delta confined to the pack script's `#`
    //        header comment; the impl-pin delta confined to
    //        the mkd assert-label lines + `//`/`//!` comment
    //        lines; the frozen pins + carrier + rev evidence
    //        untouched; the review doc append-only; the doc/
    //        impl-sidecar/pack/impl-pin removed lines confined
    //        to the falsified literals; the TRACKER delta the
    //        new END row only; lib.rs + .gitignore add-only.

    /// The lane delta over the merge-base window touches no
    /// `kernel/src`, `shared`, `libveridian`, `vmm_smoke`,
    /// `pm`, or `init` bytes; the `tools` delta is exactly
    /// `pack-w25-statx-initramfs.sh` and its changed lines
    /// are all `#` comment text; the impl pin's changed lines
    /// are all `//`/`//!` comment text or the mkd
    /// assert-label lines; the frozen review pin, carrier
    /// pair, rev sidecar, and both `kernel/logs/{w25,rev-w25}
    /// -statx/` dirs are byte-identical; the review doc delta
    /// is append-only; the doc/impl-sidecar/pack/impl-pin
    /// removed lines each sit inside the fix sites and the
    /// joined removed text carries the falsified literals;
    /// the TRACKER delta is the new `| corr-w25-statx |` END
    /// row only; the lib.rs + .gitignore deltas are
    /// add-only; everything else sits on declared record
    /// surfaces.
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
        // The impl-pin delta is confined to `//`/`//!`
        // comment lines plus the mkd assert-label lines.
        for l in diff_text(&base, IMPL_PIN).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            let t = body.trim_start();
            assert!(
                t.starts_with("//") || t.contains("sfield(mkd"),
                "impl pin delta touched a non-comment/non-label line: {body:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            LOG,
            LOG_CMD,
            REV_SIDECAR,
            "kernel/logs/w25-statx",
            "kernel/logs/rev-w25-statx",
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
        // The pack script's removed lines each carry the
        // falsified narrowing literal.
        for l in diff_text(&base, PACK_SH).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    b.contains("full mask"),
                    "pack delta exceeded the fix site: {b:?}"
                );
            }
        }
        // The impl sidecar's removed lines each carry the
        // falsified count literal.
        for l in diff_text(&base, LANE_SIDECAR).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    b.contains("all 26 stage marks"),
                    "impl sidecar delta exceeded the fix site: {b:?}"
                );
            }
        }
        // The impl pin's removed lines each sit on a
        // falsified surface: the mislabeled mkd asserts or a
        // twenty-six miscount comment.
        for l in diff_text(&base, IMPL_PIN).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    b.contains("sfield(mkd") || b.contains("twenty-six"),
                    "impl pin delta exceeded the fix sites: {b:?}"
                );
            }
        }
        // The lane doc's delta is confined to the falsified
        // fix-site lines: bounded removed set whose joined
        // text carries the three falsified classes (the
        // mark-skipped claim, the readlink/pipe invention,
        // the twenty-six miscount).
        let doc_diff = diff_text(&base, LANE_DOC);
        let mut removed: Vec<&str> = Vec::new();
        for l in doc_diff.lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                removed.push(&l[1..]);
            }
        }
        assert!(
            removed.len() <= 12,
            "doc delta removed {} lines -- beyond the fix sites",
            removed.len()
        );
        let joined = removed.join("\n");
        for needle in ["the stage mark is skipped", "readlink/pipe", "twenty-six"] {
            assert!(
                joined.contains(needle),
                "doc delta does not remove the falsified {needle}"
            );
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
                body.starts_with("| corr-w25-statx |"),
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
                t.contains("corr_w25_statx")
                    || t.contains("corr-w25-statx")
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
            LANE_SIDECAR,
            LANE_DOC,
            LIB_RS,
            SELF_RS,
            IMPL_PIN,
            PACK_SH,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-statx/"),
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
            last_row.starts_with("| corr-w25-statx |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-statx");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-statx").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_statx;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_statx;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_statx\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-statx |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_statfs <
        // r_corr_w25_statx < r_corr_w25_syncfs.
        let mine = line_idx(&lib, "\"r_corr_w25_statx\"");
        let prev = line_idx(&lib, "\"r_corr_w25_statfs\"");
        let next = line_idx(&lib, "\"r_corr_w25_syncfs\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-statx-rev |.
        let rev_row = line_idx(&lib, "\"| w25-statx-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-statx |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25TX-REV-1",
            "F-W25TX-REV-2",
            "F-W25TX-REV-3",
            "F-W25TX-REV-4",
            "F-W25TX-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to.
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            IMPL_PIN,
            PACK_SH,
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
        // kernel/logs/corr-w25-statx/ -- the .gitignore
        // negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED, BASE_SUITE, HEAD_SUITE] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-statx/**/*.log",
            "!kernel/logs/corr-w25-statx/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
