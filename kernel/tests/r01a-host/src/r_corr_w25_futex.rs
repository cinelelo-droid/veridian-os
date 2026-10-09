//! CORRECTIVE leg -- lane `corr-w25-futex` closing the
//! single finding of the hostile review `rev-w25-futex`
//! (verdict REVISE -- 0C/0M/0m/1nn, report
//! `docs/tracku/reviews/w25-futex.md`; the review merged at
//! `da24abf2e` on `wave1/integration`, and this lane
//! branched off `origin/wave1/integration` tip `287bcffe5`
//! -- the tip carrying that merge, so no fuse was needed).
//! F-W25FU-REV-1 (nn) is a prose-only defect: the lane doc's
//! emit-discipline paragraph and the impl sidecar's GATES
//! emit-gate paragraph claimed a failed stage's mark is
//! skipped (the fail line framed as the stage's terminal
//! line), falsified three ways by
//! `tools/linux-guest/src/w25-futex-init.c` -- every stage
//! mark flushes unconditionally carrying ok=0 BEFORE any
//! fail emit, only map/crt/unm carry an abort site at all,
//! and under the deliberate `contains("w25fu <stage> ")`
//! census alias an aborted stage counts TWICE (the ok=0
//! mark plus the fail line). The frozen defect pin in
//! `kernel/tests/r01a-host/src/r_rev_w25_futex.rs` asserts
//! the corrected state; this module re-derives the healed
//! state host-side: the verdict-then-emit order and the
//! three real abort sites are re-read from the persona
//! source, and the alias double count is re-derived from
//! the 26 unguarded census arms in
//! `vmm_smoke/src/linux_leg.rs`. Zero edits to the review
//! pin file, the impl pin, the frozen carrier pair, and
//! the review doc's findings (an append-only
//! `## Corrective addendum (corr-w25-futex)` section closes
//! the report).
//!
//! Findings + closures:
//!  F-W25FU-REV-1 (nn) -- failure-path prose misdescribed
//!      the persona's emit discipline on two record
//!      surfaces. CLOSED: both surfaces now describe
//!      mark-then-fail (the ok=0 mark flushes first), the
//!      three-stage abort scope (map/crt/unm only; the
//!      other ten stages continue past a failed check),
//!      and the fail-path double count under the census
//!      alias (the each-once claim scoped to the green
//!      wire).
//!
//! Corr doc `docs/tracku/CORR_W25_FUTEX.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-futex.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-futex/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_futex.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_futex.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_futex.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-futex.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FUTEX.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-futex.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-futex.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-futex.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_FUTEX.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-futex/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-futex/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-futex-init.c";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const DIFF: &str = "kernel/logs/corr-w25-futex/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-futex/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-futex/head-failed.txt";
    const BASE_SUITE: &str = "kernel/logs/corr-w25-futex/base-suite.log";
    const HEAD_SUITE: &str = "kernel/logs/corr-w25-futex/head-suite.log";
    const MARK: &str = "corr-w25-futex";

    /// 1-based index of the first line containing `needle`.
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// Literal-substring occurrence count.
    fn count(text: &str, needle: &str) -> usize {
        text.matches(needle).count()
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
    /// (`287bcffe5`); head = this lane's last authored commit
    /// `LANE_HEAD` (the second parent of the lane's
    /// integration merge `db37bfcf6`).
    /// heal (w25-heal-ambient20, verbatim-admit-drift): the
    /// live `base..HEAD` window admitted the merged
    /// corr-wave-25 heal legs' production bytes -- frozen
    /// to `BASE..LANE_HEAD`.
    const LANE_HEAD: &str = "6c7ff33f84d7ddb64b5efce1c388785f2d19ae9d";
    fn merge_base() -> String {
        "287bcffe583ceb62801842a3d77c44adb29234e4".to_string()
    }
    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`.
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

    // === F-W25FU-REV-1 (nn): the failure-path prose now
    //        describes the persona's true emit discipline.

    /// Re-derived from w25-futex-init.c: every stage's
    /// ok_<stage> verdict is computed before its mark flush
    /// (emit-after-check on all thirteen stages); the mark
    /// carries the verdict field, so on failure it flushes
    /// ok=0 -- the mark is never skipped. Exactly three
    /// abort sites exist (map/crt/unm), each sitting AFTER
    /// its stage mark flush (the ok=0 mark first, then the
    /// `w25fu <stage> fail` line + park -- mark-then-fail);
    /// no other stage carries a fail emit.
    #[test]
    fn corr_rev1_emit_shape_re_derived() {
        let init = read_anchor(INIT_C);
        // Each stage's mark flush follows its own verdict
        // computation, in wire order.
        let order = [
            ("ok_ini =", "w25fu ini pid="),
            ("ok_ega =", "w25fu ega rc="),
            ("ok_ewk =", "w25fu ewk rc="),
            ("ok_tmo =", "w25fu tmo rc="),
            ("ok_map =", "w25fu map stk="),
            ("ok_crt =", "w25fu crt tid="),
            ("ok_wak =", "w25fu wak waits="),
            ("ok_prv =", "w25fu prv waits="),
            ("ok_ext =", "w25fu ext waits="),
            ("ok_zro =", "w25fu zro rc="),
            ("ok_unm =", "w25fu unm rc="),
            ("ok_cnt =", "w25fu cnt w="),
            ("ok_all =", "w25fu all ini="),
        ];
        let mut prev = 0usize;
        for (verdict, emit) in order {
            let v_at = init.find(verdict).unwrap_or(0);
            let e_at = init.find(emit).unwrap_or(0);
            assert!(
                v_at != 0 && e_at > v_at && e_at > prev,
                "emit not after verdict for {emit}"
            );
            prev = e_at;
        }
        // The three abort sites emit the stage mark FIRST
        // (carrying ok=0 on failure), then the fail line +
        // park -- mark-then-fail, never mark-skipped.
        for (mark, fail) in [
            ("w25fu map stk=", "w25fu map fail"),
            ("w25fu crt tid=", "w25fu crt fail"),
            ("w25fu unm rc=", "w25fu unm fail"),
        ] {
            let m_at = init.find(mark).unwrap_or(0);
            let f_at = init.find(fail).unwrap_or(0);
            assert!(
                m_at != 0 && f_at > m_at,
                "fail {fail} not after its stage mark {mark}"
            );
            // The abort is guarded on the mark's own
            // verdict field -- the flush already carried
            // ok=0 when the fail emit runs.
            let guard = init[m_at..f_at].contains("if (!ok_");
            assert!(guard, "no !ok_ guard between {mark} and {fail}");
        }
        // No other stage carries a fail emit at all -- the
        // other ten stages continue past a failed check.
        assert_eq!(
            count(&init, " fail\\n"),
            count(&init, "w25fu map fail")
                + count(&init, "w25fu crt fail")
                + count(&init, "w25fu unm fail"),
            "extra fail sites outside map/crt/unm"
        );
        assert_eq!(count(&init, "w25fu map fail"), 1);
        assert_eq!(count(&init, "w25fu crt fail"), 1);
        assert_eq!(count(&init, "w25fu unm fail"), 1);
    }

    /// Re-derived from vmm_smoke/src/linux_leg.rs: the
    /// thirteen `contains("w25fu <stage> ")` census arms sit
    /// UNGUARDED at both the THR-line and tail-flush sites
    /// (26 arms, no `fail` guard on the arm line), and each
    /// arm's needle is a literal substring of the
    /// corresponding `w25fu <stage> fail` line -- so under
    /// the deliberate alias an aborted stage counts TWICE
    /// (the ok=0 mark plus the fail line). The each-once
    /// census holds only on the green wire.
    #[test]
    fn corr_rev1_census_alias_double_counts() {
        let leg = read_anchor(LEG);
        for st in [
            "ini", "ega", "ewk", "tmo", "map", "crt", "wak", "prv", "ext", "zro", "unm", "cnt",
            "all",
        ] {
            let arm = format!("contains(\"w25fu {st} \")");
            let arm_lines: Vec<&str> = leg.lines().filter(|l| l.contains(&arm)).collect();
            assert_eq!(arm_lines.len(), 2, "arm {st} not at both census sites");
            for l in arm_lines {
                assert!(
                    !l.contains("fail"),
                    "census arm {st} carries a fail guard: {l}"
                );
            }
        }
        // The alias is real: each abort stage's fail line
        // carries that stage's arm needle as a substring.
        let init = read_anchor(INIT_C);
        for st in ["map", "crt", "unm"] {
            let fail = format!("w25fu {st} fail");
            assert!(
                fail.contains(&format!("w25fu {st} ")),
                "fail line escapes the {st} stage alias"
            );
            assert!(init.contains(&fail), "abort site missing {fail}");
        }
    }

    /// The lane doc's emit-discipline paragraph now records
    /// the true wire shape: the surviving true clause
    /// ("emitted AFTER each stage's own rc check" -- the
    /// defect pin's premise anchor), the mark-then-fail
    /// order (the ok=0 mark first), the three-stage abort
    /// scope (map/crt/unm only), and the singleton claim
    /// scoped to the green wire under the alias double
    /// count. The falsified claims are gone.
    #[test]
    fn corr_rev1_doc_prose_healed() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("emitted AFTER each stage's own rc check"),
            "the emit-discipline premise clause moved"
        );
        for needle in [
            "ok=0",
            "mark-then-fail",
            "map/crt/unm",
            "ten stages",
            "TWICE",
            "green wire",
        ] {
            assert!(doc.contains(needle), "doc missing healed clause {needle}");
        }
        for fab in [
            "the stage mark is skipped",
            "abort line emits, and the persona parks",
            "singleton on the wire",
        ] {
            assert!(!doc.contains(fab), "falsified prose survives: {fab}");
        }
    }

    /// The impl sidecar's GATES emit-gate paragraph records
    /// the same truth: mark-then-fail (the stage's own mark
    /// flushes FIRST carrying ok=0), the three-stage abort
    /// scope (map/crt/unm only), and the alias double count
    /// scoping the each-once census to the green wire. The
    /// "fail line IS the stage's terminal line" framing is
    /// gone.
    #[test]
    fn corr_rev1_sidecar_prose_healed() {
        let sidecar = read_anchor(LANE_SIDECAR);
        for needle in [
            "ok=0",
            "mark-then-fail",
            "map/crt/unm",
            "ten stages",
            "TWICE",
            "green wire",
        ] {
            assert!(
                sidecar.contains(needle),
                "sidecar missing healed clause {needle}"
            );
        }
        for fab in [
            "terminal line",
            "evidence shows it either way",
            "the stage it aborted on",
        ] {
            assert!(!sidecar.contains(fab), "falsified prose survives: {fab}");
        }
    }

    // === The defect pin stands verbatim; the review doc's
    //        findings stand verbatim and the append-only
    //        corrective addendum closes the finding.

    /// The `defect_n_w25fu_rev1_*` pin exists verbatim in
    /// the frozen review pin file, the finding id is
    /// verbatim in the review doc, and the addendum marks
    /// the single finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        assert!(
            rev.contains("defect_n_w25fu_rev1_fail_mark_not_skipped"),
            "defect pin missing from the frozen rev file"
        );
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("F-W25FU-REV-1"), "finding id missing");
        let addendum = doc
            .split("## Corrective addendum (corr-w25-futex)")
            .nth(1)
            .expect("corrective addendum missing");
        assert!(
            addendum.contains("F-W25FU-REV-1"),
            "addendum missing F-W25FU-REV-1"
        );
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            1,
            "the addendum must close the single finding"
        );
    }

    // === Scope guard: the declared fix surfaces plus the
    //        record surfaces -- zero kernel/src, shared,
    //        libveridian, vmm_smoke, pm, init, tools bytes;
    //        the frozen pins + carrier + evidence
    //        byte-identical; the review doc append-only;
    //        the doc + sidecar deltas confined to the
    //        falsified-prose literal windows; the TRACKER
    //        delta the new END row alone; lib.rs add-only
    //        admits; .gitignore add-only.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `libveridian`,
    /// `vmm_smoke`, `pm`, `init`, or `tools` bytes; the
    /// frozen review pin, impl pin, carrier pair, rev
    /// sidecar, and both `kernel/logs/{w25,rev-w25}-futex/`
    /// dirs are byte-identical; the review doc delta is
    /// append-only; the lane doc's removed lines are
    /// exactly the falsified failure-prose window (the
    /// mark-skipped / park-all / unconditional-singleton
    /// claims); the lane sidecar's removed lines are
    /// exactly the GATES fail-mark parenthetical; the
    /// TRACKER delta adds only this lane's END row; the
    /// lib.rs delta is add-only admits; .gitignore is
    /// add-only; everything else sits on declared record
    /// surfaces.
    #[test]
    fn corr_scope_declared_surfaces() {
        // healed by w25-heal-ambient20 (verbatim-admit-drift):
        // the live `merge_base()..HEAD` window admitted the
        // merged corr-wave-25 heal legs' production bytes;
        // this guard now diffs the frozen lane window
        // `BASE..LANE_HEAD`.
        let base = merge_base();
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "pm",
            "init",
            "tools",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            IMPL_PIN,
            LOG,
            LOG_CMD,
            REV_SIDECAR,
            "kernel/logs/w25-futex",
            "kernel/logs/rev-w25-futex",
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
        // The lane doc's removed lines sit inside the
        // falsified failure-prose window: each carries one
        // of the defected literals.
        for l in diff_text(&base, LANE_DOC).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    b.contains("the stage mark is skipped")
                        || b.contains("w25fu <stage> fail`")
                        || b.contains("abort line emits")
                        || b.contains("the persona parks")
                        || b.contains("singleton on the wire"),
                    "doc delta exceeded the failure-prose window: {b:?}"
                );
            }
        }
        // The lane sidecar's removed lines sit inside the
        // GATES fail-mark parenthetical.
        for l in diff_text(&base, LANE_SIDECAR).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    b.contains("Fail marks")
                        || b.contains("fail line")
                        || b.contains("terminal line")
                        || b.contains("aborts park")
                        || b.contains("evidence shows it either way")
                        || b.contains("census counts it")
                        || b.contains("aborted on"),
                    "sidecar delta exceeded the fail-mark window: {b:?}"
                );
            }
        }
        // The TRACKER delta adds only this lane's END row
        // (plus the blank separator the append carries).
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| corr-w25-futex |"),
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
                t.contains("futex")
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
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-futex/"),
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
            last_row.starts_with("| corr-w25-futex |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-futex");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-futex").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_futex;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_futex;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_futex\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-futex |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_fsync_dir <
        // r_corr_w25_futex < r_corr_w25_getrandom.
        let mine = line_idx(&lib, "\"r_corr_w25_futex\"");
        let prev = line_idx(&lib, "\"r_corr_w25_fsync_dir\"");
        let next = line_idx(&lib, "\"r_corr_w25_getrandom\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-futex-rev |.
        let rev_row = line_idx(&lib, "\"| w25-futex-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-futex |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        assert!(
            corr.contains("F-W25FU-REV-1"),
            "corr doc missing F-W25FU-REV-1"
        );
        // Whole-file ASCII on every surface this lane
        // authored or appended to.
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LANE_DOC,
        ] {
            assert_ascii(path);
        }
        // TRACKER/LIB_RS carry pre-existing non-ASCII bytes
        // -- line-level ASCII on the lines this lane added.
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
        // kernel/logs/corr-w25-futex/ -- the .gitignore
        // negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED, BASE_SUITE, HEAD_SUITE] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-futex/**/*.log",
            "!kernel/logs/corr-w25-futex/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
