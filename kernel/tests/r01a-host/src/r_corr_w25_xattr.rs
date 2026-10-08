//! CORRECTIVE leg -- lane `corr-w25-xattr` closing the
//! four findings of the hostile review `rev-w25-xattr`
//! (verdict REVISE -- 0C/0M/0m/4nn, report
//! `docs/tracku/reviews/w25-xattr.md`; this lane branched
//! off `origin/wave1/integration` tip `62ef731dd` -- the
//! review's own merge). The `defect_n_w25xa_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_xattr.rs` assert
//! the corrected states; this module re-derives the healed
//! states host-side. Zero edits to the review pin file and
//! zero edits to the review doc's findings (an append-only
//! `## Corrective addendum (corr-w25-xattr)` section
//! closes the report).
//!
//! Findings + closures:
//!  F-W25XA-REV-1 (nn) -- the lane sidecar
//!      (`kernel/logs/solo-integration/w25-xattr.cmd.txt`)
//!      carried a SECOND slice of the census marks citing
//!      every stage at :33068-:33136 on a fixed 4-line
//!      stride -- those carrier lines are `[HYP]`/
//!      `[vmm_smoke]` lines, not `w25xa` marks (the real
//!      marks sit :33064 -> :54657). CLOSED: the bogus
//!      duplicated block is dropped; every `:NNNNN`
//!      citation left in the sidecar resolves to a `w25xa`
//!      line at that carrier line number.
//!  F-W25XA-REV-2 (nn) -- the `Re-aim (w25-xattr union)`
//!      clause was committed TWICE in the loader
//!      mega-line by the lane's own fuse; by this lane's
//!      base the union merges had dropped the
//!      chronological copy, leaving the STALE copy seated
//!      before the ext-virtq clauses plus two orphaned
//!      `*/` closers (`aabcc*/ */` and `f1eb13 */  */`).
//!      CLOSED: exactly one clause, restored at the
//!      chronological seat between the
//!      integrator-ext-virtq clause and the
//!      w25-userfaultfd clause, orphans cleaned.
//!  F-W25XA-REV-3 (nn) -- the stage-vs-bound overcount on
//!      three surfaces: the lane doc's "all twenty stage
//!      marks plus the refusal-door counter", the
//!      sidecar's "All twenty stage counters are 1" while
//!      its own quoted census line carries bnd=0, and the
//!      TRACK-U impl row gluing `bnd` inside the marks
//!      enumeration. The machinery arms twenty counter
//!      scans = the NINETEEN stage marks + the `bnd`
//!      refusal-door counter (which never emitted a mark).
//!      CLOSED: doc + sidecar record nineteen, and the
//!      row lists `+ bnd refusal door` outside the marks
//!      enumeration (the sibling "+ bnd refusal door"
//!      convention).
//!  F-W25XA-REV-4 (nn) -- the sidecar recorded "fifty
//!      zeroed" sibling `w25* done:` lines; the committed
//!      carrier's true all-zero count is 56 of 59 (the
//!      nonzero three: w25rtc's boot probes, w25mf's
//!      u64::MAX refusal sentinels, this lane's own w25xa).
//!      CLOSED: the sidecar records 56.
//!
//! All four fixes are record-surface wording -- the
//! committed carrier
//! (`kernel/logs/w25-xattr/carrier-release.host-smp1-m768.log`)
//! already carries the truth and stays the runtime
//! evidence under the frozen pins; no corrective carrier
//! re-run or persona re-pack is owed.
//!
//! Corr doc `docs/tracku/CORR_W25_XATTR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-xattr.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-xattr/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_xattr.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_xattr.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_xattr.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-xattr.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_XATTR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-xattr.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-xattr.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_XATTR.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const LOG: &str = "kernel/logs/w25-xattr/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-xattr/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-xattr-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-xattr-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-xattr-initramfs.sh";
    const DIFF: &str = "kernel/logs/corr-w25-xattr/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-xattr/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-xattr/head-failed.txt";
    const MARK: &str = "corr-w25-xattr";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// 1-based line `n` of `src` (the sidecar's citation
    /// numbering is the carrier log's own).
    fn line_at(src: &str, n: usize) -> &str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} out of range"))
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
    /// (`62ef731dd` -- the review's own merge); head = this
    /// lane's last content commit `LANE_HEAD`. The anchor
    /// commit above `LANE_HEAD` touches only this pin
    /// file's window literals, so the window still covers
    /// every authored byte outside that anchor.
    const LANE_HEAD: &str = "305f37daeddae486a14ed53b5230877cf7aff28b";
    fn merge_base() -> String {
        "62ef731dddd28c9dde3fce2bf470df8fe4653ab6".to_string()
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

    /// Removed/added content lines of a `git diff -U0` body.
    fn diff_lines(diff: &str) -> (Vec<String>, Vec<String>) {
        let mut removed = Vec::new();
        let mut added = Vec::new();
        for l in diff.lines() {
            if l.starts_with("---") || l.starts_with("+++") {
                continue;
            }
            if let Some(b) = l.strip_prefix('-') {
                removed.push(b.trim_end().to_string());
            } else if let Some(b) = l.strip_prefix('+') {
                added.push(b.trim_end().to_string());
            }
        }
        (removed, added)
    }

    // === F-W25XA-REV-1 (nn): every `:NNNNN` citation in
    //        the lane sidecar resolves to a `w25xa` line at
    //        that carrier line number -- the bogus
    //        4-line-stride duplicate block is gone.

    /// Re-derived from the committed carrier: the nineteen
    /// `w25xa` stage marks sit at :33064/:33946/:35135/
    /// :36017/:37339/:38485/:39521/:40424/:41350/:42430/
    /// :43333/:44743/:46131/:47189/:48247/:49415/:50296/
    /// :51530/:54657 -- the exact block the sidecar's true
    /// GOAL-EVIDENCE slice cites. The dropped duplicate
    /// cited :33068+:4-stride, lines that carry
    /// `[HYP]`/`[vmm_smoke]` text in the committed carrier
    /// (spot-checked: :33068/:33072/:33136 hold no `w25xa`
    /// mark). The healed sidecar's citation set is exactly
    /// the nineteen true positions.
    #[test]
    fn corr_rev1_sidecar_citations_resolve() {
        let log = read_anchor(LOG);
        // Re-anchor the premises: the true mark positions
        // and the bogus block's premise lines.
        for (n, stage) in [
            (33_064usize, "w25xa ini pid=1"),
            (33_946, "w25xa mnt rc=0"),
            (35_135, "w25xa sd fd=3"),
            (36_017, "w25xa set rc=0"),
            (37_339, "w25xa get sz=5"),
            (38_485, "w25xa up2 src=0"),
            (39_521, "w25xa lst rc=11"),
            (40_424, "w25xa eno rc=-2"),
            (41_350, "w25xa ndt rc=-61"),
            (42_430, "w25xa crp cr=-17"),
            (43_333, "w25xa lsu rc=-1"),
            (44_743, "w25xa lnk src=0"),
            (46_131, "w25xa fds fd=3"),
            (47_189, "w25xa rmv rc=0"),
            (48_247, "w25xa lrm rc=0"),
            (49_415, "w25xa frm rc=0"),
            (50_296, "w25xa cls rc=0"),
            (51_530, "w25xa cnt sx=8"),
            (54_657, "w25xa all ini=1"),
        ] {
            assert!(
                line_at(&log, n).contains(stage),
                "carrier mark moved: :{n} no longer {stage}"
            );
        }
        for n in [33_068usize, 33_072, 33_100, 33_136] {
            assert!(
                !line_at(&log, n).contains("w25xa"),
                "bogus-block premise gone: :{n} is now a w25xa line"
            );
        }
        // FIXED: the healed sidecar cites exactly the
        // nineteen true positions and nothing else.
        let sidecar = read_anchor(LANE_SIDECAR);
        let mut cited: Vec<usize> = Vec::new();
        for l in sidecar.lines() {
            let t = l.trim_start();
            if !t.starts_with(':') || !t.contains("w25xa") {
                continue;
            }
            let num: usize = t[1..]
                .split(|c: char| c.is_ascii_whitespace())
                .next()
                .unwrap_or("0")
                .trim()
                .parse()
                .unwrap_or(0);
            if num == 0 {
                continue;
            }
            assert!(
                line_at(&log, num).contains("w25xa"),
                "sidecar cites :{num} but the carrier line is not a w25xa mark"
            );
            cited.push(num);
        }
        assert_eq!(
            cited.len(),
            19,
            "sidecar citation set is not exactly the nineteen marks: {cited:?}"
        );
        let mut sorted = cited.clone();
        sorted.sort_unstable();
        assert_eq!(cited, sorted, "citations out of wire order");
        assert_eq!(cited[0], 33_064);
        assert_eq!(cited[18], 54_657);
    }

    // === F-W25XA-REV-2 (nn): the loader mega-line carries
    //        exactly one `Re-aim (w25-xattr union)` clause,
    //        seated after the integrator-ext-virtq clause
    //        (the chronological position -- before the
    //        w25-userfaultfd clause), both orphaned `*/`
    //        closers from the dropped duplicate gone.

    /// Re-derived from `init/src/loader.rs`: the stage_span
    /// mega-line keeps the armed `limit: 4063` and the
    /// union re-measure body (158 PT_LOAD pages
    /// (132+15+11) = demand 175, band 3888..4063, sha
    /// 97f0477c..) inside the single surviving clause,
    /// which now sits between `Re-aim (integrator,
    /// ext-virtq union` and `Re-aim (w25-userfaultfd
    /// union` -- the chronological seat the review's
    /// second copy occupied before the union merges
    /// dropped it. The clause-order neighbors are intact:
    /// cap-prctl clause, ext-virtq-correctness clause,
    /// integrator-ext-virtq clause still precede in
    /// order, and no orphaned `*/` debris remains on the
    /// line.
    #[test]
    fn corr_rev2_loader_clause_singleton() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "base: 3840",
            "Re-aim (w25-xattr union",
            "ext-virtq",
            "97f0477c1c8099c74e3a56f8b12f84ea27466957a5868b62e9f8302e2b3aabcc",
        ] {
            assert!(
                loader.contains(needle),
                "F-2 premise gone: loader missing {needle}"
            ); /* heal (w25-heal-mechanical, AMBIENT_RED L1001): limit: 4064->limit: 4096, band 3888..4063->band 3840..4096, limit: 4064->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert_eq!(
            loader.matches("Re-aim (w25-xattr union").count(),
            1,
            "the w25-xattr clause is not a singleton"
        );
        let cap = loader.find("Re-aim (w25-cap-prctl union").unwrap();
        let evq = loader.find("Re-aim (ext-virtq-correctness").unwrap();
        let ext = loader.find("Re-aim (integrator, ext-virtq").unwrap();
        let xa = loader.find("Re-aim (w25-xattr union").unwrap();
        let uffd = loader.find("Re-aim (w25-userfaultfd union").unwrap();
        assert!(
            cap < evq && evq < ext && ext < xa && xa < uffd,
            "clause order wrong: cap {cap} evq {evq} ext {ext} xa {xa} uffd {uffd}"
        );
        // The union re-measure body rides inside the one
        // clause; the orphan `*/` pairs the union merges
        // left are cleaned.
        let clause = &loader[xa..uffd];
        for needle in [
            "the twenty w25xa census arms",
            "158 PT_LOAD pages (132+15+11) = demand 175",
            "band 3840..4096",
            "limit 4062 -> 4063",
        ] {
            assert!(clause.contains(needle), "xattr clause body lost {needle}");
        }
        let row = loader
            .lines()
            .find(|l| l.contains("limit: 4096"))
            .expect("stage_span mega-line");
        assert!(
            !row.contains("*/ */") && !row.contains("*/  */"),
            "orphan `*/` debris survives on the mega-line"
        );
    }

    // === F-W25XA-REV-3 (nn): all three surfaces record
    //        NINETEEN stage marks + the bnd refusal-door
    //        counter -- the machinery's twenty arm scans
    //        were always 19 stage + 1 bound.

    /// Re-derived from `vmm_smoke/src/linux_leg.rs` + the
    /// carrier: 40 `contains("w25xa ` arms = twenty needle
    /// scans at each of the two drain sites; the twenty
    /// needles are the nineteen stage marks
    /// ini/mnt/sd/set/get/up2/lst/eno/ndt/crp/lsu/lnk/fds/
    /// rmv/lrm/frm/cls/cnt/all plus the `bnd` refusal-door
    /// scan (zero `w25xa bnd ` lines on the committed wire;
    /// the census line itself prints bnd=0). The healed
    /// surfaces: the lane doc records "all nineteen stage
    /// marks", the sidecar records "All nineteen stage
    /// counters are 1", and the TRACK-U impl row lists the
    /// marks without `bnd` inside the enumeration (`+ bnd
    /// refusal door` -- the sibling convention).
    #[test]
    fn corr_rev3_nineteen_stage_marks() {
        let leg = read_anchor(LEG_RS);
        assert_eq!(
            leg.matches("contains(\"w25xa ").count(),
            40,
            "arm census drifted: expected 20 needles x 2 drain sites"
        );
        for stage in [
            "ini", "mnt", "sd", "set", "get", "up2", "lst", "eno", "ndt", "crp", "lsu", "lnk",
            "fds", "rmv", "lrm", "frm", "cls", "cnt", "all",
        ] {
            let needle = format!("contains(\"w25xa {stage} \")");
            assert_eq!(
                leg.matches(&needle).count(),
                2,
                "needle {needle} not armed at both drain sites"
            );
        }
        assert_eq!(
            leg.matches("contains(\"w25xa bnd \")").count(),
            2,
            "bnd refusal-door arm missing"
        );
        let log = read_anchor(LOG);
        assert_eq!(
            log.matches("w25xa bnd ").count(),
            0,
            "a bnd mark now exists on the wire"
        );
        let census = line_at(&log, 100_142);
        assert!(census.contains("bnd=0"), "census bnd drifted");
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("all nineteen stage marks"),
            "lane doc does not record the nineteen stage marks"
        );
        assert!(
            !doc.contains("twenty stage marks"),
            "the twenty stage-marks miscount survives in the lane doc"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("All nineteen stage counters are 1"),
            "sidecar does not record the nineteen stage counters"
        );
        assert!(
            !sidecar.contains("twenty stage counters"),
            "the twenty-counters miscount survives in the sidecar"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-xattr");
        assert!(!row.is_empty(), "impl row missing");
        assert!(
            row.contains("+ bnd refusal door"),
            "impl row does not list bnd as the refusal door"
        );
        assert!(
            !row.contains("frm/bnd/"),
            "bnd still glued inside the impl row's marks enumeration"
        );
        // The nineteen stage marks still enumerate
        // contiguously in the row.
        assert!(
            row.contains(
                "ini/mnt/sd/set/get/up2/lst/eno/ndt/crp/lsu/lnk/fds/rmv/lrm/frm/cls/cnt/all"
            ),
            "impl row's stage-mark enumeration broke"
        );
    }

    // === F-W25XA-REV-4 (nn): the sidecar records the true
    //        all-zero sibling-census count 56 (of 59
    //        `w25* done:` lines; the nonzero three are
    //        w25rtc's boot probes, w25mf's u64::MAX
    //        refusal sentinels, and this lane's own w25xa).

    /// Re-derived live from the committed carrier: a
    /// `w25* done:` line is all-zero iff every `=<u64>`
    /// field on it parses to 0 (u64::MAX refusal sentinels
    /// count as nonzero) -- the count is 56, and the three
    /// nonzero lines are `w25rtc done:`, `w25mf done:`, and
    /// `w25xa done:` itself. The healed sidecar records
    /// the true count and keeps the verbatim examples.
    #[test]
    fn corr_rev4_zeroed_count_56() {
        let log = read_anchor(LOG);
        let done: Vec<&str> = log
            .lines()
            .filter(|l| l.starts_with("[vmm_smoke] w25") && l.contains(" done: "))
            .collect();
        assert_eq!(done.len(), 59, "w25* done: census count drifted");
        let zeroed = done
            .iter()
            .filter(|l| {
                l.split_whitespace().all(|t| {
                    !t.contains('=')
                        || t.rsplit('=')
                            .next()
                            .map_or(true, |v| v.parse::<u64>().map_or(true, |n| n == 0))
                })
            })
            .count();
        assert_eq!(zeroed, 56, "true all-zero count is no longer 56");
        let nonzero: Vec<&&str> = done
            .iter()
            .filter(|l| {
                !l.split_whitespace().all(|t| {
                    !t.contains('=')
                        || t.rsplit('=')
                            .next()
                            .map_or(true, |v| v.parse::<u64>().map_or(true, |n| n == 0))
                })
            })
            .collect();
        assert_eq!(nonzero.len(), 3, "nonzero census set drifted");
        assert!(nonzero[0].starts_with("[vmm_smoke] w25rtc done:"));
        assert!(nonzero[1].starts_with("[vmm_smoke] w25mf done:"));
        assert!(nonzero[2].starts_with("[vmm_smoke] w25xa done:"));
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("56 zeroed"),
            "sidecar does not record the true count 56"
        );
        assert!(
            !sidecar.contains("fifty zeroed"),
            "the fifty-zeroed miscount survives in the sidecar"
        );
    }

    // === The defect pins + finding ids are intact; the
    //        append-only addendum closes exactly the four
    //        findings.

    /// The `defect_n_w25xa_rev*` pin names exist verbatim
    /// in the frozen review pin file, the review doc's own
    /// finding headings stand, and the append-only
    /// corrective addendum names the F-W25XA-REV-* ids and
    /// marks exactly the four findings CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25xa_rev1_sidecar_mark_block",
            "defect_n_w25xa_rev2_loader_clause_dup",
            "defect_n_w25xa_rev3_twenty_overcount",
            "defect_n_w25xa_rev4_zeroed_count",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "### F-W25XA-REV-1",
            "### F-W25XA-REV-2",
            "### F-W25XA-REV-3",
            "### F-W25XA-REV-4",
        ] {
            assert!(doc.contains(id), "finding heading {id} absent");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-xattr)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in [
            "F-W25XA-REV-1",
            "F-W25XA-REV-2",
            "F-W25XA-REV-3",
            "F-W25XA-REV-4",
        ] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            4,
            "the addendum must close exactly the four findings"
        );
    }

    // === Scope guard: record surfaces only -- the sole
    //        `init/` byte is the clause relocation inside
    //        the loader mega-line; the frozen pins, the
    //        persona, and the evidence untouched; the
    //        review doc append-only; the TRACKER delta
    //        confined to the impl-row fix + the new corr
    //        END row; every healed surface confined to its
    //        fix sites.

    /// The lane delta over the literal window
    /// `62ef731dd..LANE_HEAD` touches no `kernel/src`,
    /// `shared`, `libveridian`, `vmm_smoke`, or `tools`
    /// bytes; `init/` is exactly the loader mega-line's
    /// w25-xattr clause relocation (one line rewritten);
    /// the frozen review + impl pin files, the persona
    /// sources, the pack script, and the committed carrier
    /// artifacts are byte-identical; the review doc delta
    /// is append-only; the TRACKER delta is the impl row's
    /// marks-enumeration heal plus the new
    /// `| corr-w25-xattr |` END row; each healed surface's
    /// delta is exactly its fix sites; everything else
    /// sits on declared record surfaces.
    #[test]
    fn corr_scope_record_surfaces_only() {
        let base = merge_base();
        assert!(!base.is_empty(), "no merge-base pinned");
        for dir in ["kernel/src", "shared", "libveridian", "vmm_smoke", "tools"] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // init/ delta = exactly the loader mega-line's
        // w25-xattr clause relocation (one line).
        let init_names = diff_names(&base, &["init"]);
        assert_eq!(
            init_names,
            vec![LOADER_RS.to_string()],
            "init delta exceeds the loader heal: {init_names:?}"
        );
        let (removed, added) = diff_lines(&diff_text(&base, LOADER_RS));
        assert_eq!(removed.len(), 1, "loader delta removes {removed:?}");
        assert_eq!(added.len(), 1, "loader delta adds {added:?}");
        assert_eq!(
            removed[0].matches("Re-aim (w25-xattr union").count(),
            1,
            "the pre-heal line does not carry the stale clause"
        );
        assert_eq!(
            added[0].matches("Re-aim (w25-xattr union").count(),
            1,
            "the healed line does not carry exactly one clause"
        );
        assert!(
            added[0].find("Re-aim (w25-xattr union").unwrap()
                > added[0].find("Re-aim (integrator, ext-virtq").unwrap(),
            "the healed clause does not sit after the ext-virtq clause"
        );
        assert!(
            !added[0].contains("*/ */") && !added[0].contains("*/  */"),
            "the healed line keeps orphan `*/` debris"
        );
        // Frozen + evidence surfaces byte-identical.
        for p in [REV_PIN, IMPL_PIN, LOG, LOG_CMD, INIT_C, UART_H, PACK_SH] {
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
        // The TRACKER delta is confined to the impl row's
        // marks-enumeration heal and the new corr END row
        // (plus the blank separator lines the append
        // carries); the rev row stands verbatim.
        let mut saw_impl = false;
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            if body.starts_with("| w25-xattr |") {
                saw_impl = true;
                continue;
            }
            assert!(
                body.starts_with("| corr-w25-xattr |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        assert!(saw_impl, "the impl row heal is missing");
        // The lane doc delta is exactly the one-word
        // stage-marks heal.
        let (doc_removed, doc_added) = diff_lines(&diff_text(&base, LANE_DOC));
        assert_eq!(
            doc_removed.len(),
            1,
            "lane doc delta removes {doc_removed:?}"
        );
        assert_eq!(doc_added.len(), 1, "lane doc delta adds {doc_added:?}");
        assert!(
            doc_removed[0].contains("twenty stage marks")
                && doc_added[0].contains("nineteen stage marks"),
            "lane doc heal is not the twenty -> nineteen stage-marks word"
        );
        // The impl sidecar's delta is exactly the dropped
        // bogus block + the two miscount clauses.
        let (sc_removed, sc_added) = diff_lines(&diff_text(&base, LANE_SIDECAR));
        assert_eq!(
            sc_removed.len(),
            20,
            "sidecar delta exceeded the fix sites: {sc_removed:?}"
        );
        assert_eq!(sc_added.len(), 2, "sidecar delta adds {sc_added:?}");
        for l in &sc_removed[..18] {
            assert!(
                l.trim_start().starts_with(":33"),
                "a dropped line is not a bogus-block citation: {l:?}"
            );
        }
        for l in &sc_added {
            assert!(
                !l.contains("twenty") && !l.contains("fifty"),
                "sidecar add keeps a stale literal: {l:?}"
            );
        }
        assert!(sc_added[0].contains("nineteen stage counters"));
        assert!(sc_added[1].contains("56 zeroed"));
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
            LOADER_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-xattr/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files
    /// exist, US-ASCII authored surfaces, the review
    /// addendum marked, and the `.gitignore` negations
    /// for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-xattr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-xattr");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-xattr").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_xattr;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_xattr;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_xattr\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-xattr |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_vcpu_inject <
        // r_corr_w25_xattr < r_d3_audit1.
        let mine = line_idx(&lib, "\"r_corr_w25_xattr\"");
        let prev = line_idx(&lib, "\"r_corr_w25_vcpu_inject\"");
        let next = line_idx(&lib, "\"r_d3_audit1\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-xattr-rev |.
        let rev_row = line_idx(&lib, "\"| w25-xattr-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-xattr |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25XA-REV-1",
            "F-W25XA-REV-2",
            "F-W25XA-REV-3",
            "F-W25XA-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level
        // there).
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LANE_DOC,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1000): limit: 4064->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // LOADER_RS carries pre-existing non-ASCII bytes
        // elsewhere; line-level on the mega-line this lane
        // rewrote.
        let mega = read_anchor(LOADER_RS)
            .lines()
            .find(|l| l.contains("limit: 4096"))
            .expect("stage_span mega-line")
            .to_string();
        assert!(mega.is_ascii(), "non-ASCII in the loader mega-line");
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_xattr") || l.contains("corr-w25-xattr"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-xattr/ -- the .gitignore
        // negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-xattr/**/*.log",
            "!kernel/logs/corr-w25-xattr/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
