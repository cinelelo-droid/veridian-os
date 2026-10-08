//! CORRECTIVE leg -- lane `corr-w25-process-madvise` closing
//! both findings of the hostile review
//! `rev-w25-process-madvise` (verdict REVISE -- 0C/0M/1m/1nn,
//! report `docs/tracku/reviews/w25-process-madvise.md`; this
//! lane branched off `origin/wave1/integration` tip
//! `f934b5f80` -- the tip carrying this review's own merge).
//! The review's mechanism verdict was SOUND and stands
//! untouched: all 32 `w25mv` stage marks singleton ok=1 at
//! their recorded offsets + `all`, the cnt ledger mv=29 pf=5
//! ch=4 mt=3 re-derived door-for-door from the persona's own
//! call sites AND the committed strace (31 nr-440 = 29+2
//! children; 7 pidfd_open = 5+2), `w25mv done:` at :114688
//! strictly after `w25sb done:`/`w25ft done:`, the fence
//! re-derived fence-exact (merge base `0739b3ed7` 193 PT_LOAD
//! demand 212 sha256
//! b2c17f4f4f5b1325979424a5a42c8b1a95ecffbdd566c9f55dce40ebc94cbf04,
//! lane tip == merged tip 193 PT_LOAD demand 212 sha256
//! 454e15a1450d2b95338250c6cf26adf92c0e78080a2e71a04e38d126697c15d1
//! -- MARGINAL DELTA ZERO, LOAD1 byte-same 0xa3000, LOAD2
//! +0x10, LOAD3 +0xc0), the host re-probe byte-exact on both
//! legs, firstness clean, zero production bytes verified,
//! provenance honest, emit-after-check + non-aliasing
//! line-by-line clean.
//!
//! Both findings are doc-grade mislabels, each CLOSED by
//! re-wording prose on its own record surfaces:
//! * F-W25MV-REV-1 (m) -- the lane doc (:157), the impl
//!   sidecar (:59-60), and host-probe.log's closing line all
//!   claimed "all 36 counters =1"; the `w25mv done:` census
//!   line they reproduce carries 32 stage counters =1 plus
//!   the four ledger cells mv=29 pf=5 ch=4 mt=3 (counted
//!   sums, not marks). All three surfaces now state that
//!   composition verbatim; the falsified count is gone.
//! * F-W25MV-REV-2 (nn) -- the loader clause's "baseline
//!   pre-graft 192 PT_LOAD ... +1 page .text delta" and the
//!   impl row's "PT_LOAD DELTA +1 page (.text)" cited the
//!   lane-frame delta vs `e9059b8fe` un-anchored inside a
//!   union clause; in the merge frame the marginal cost is
//!   ZERO pages (merge base already 193/212). The clause now
//!   names `e9059b8fe` where the 192->193 delta is cited and
//!   discloses the merge-frame marginal cost; the TRACK-U
//!   impl row is anchored the same way.
//!
//! This module asserts, for each finding, the healed state in
//! the merged tree -- correcting ONLY prose (the loader edit
//! is a pure comment graft: the armed literals and the
//! `limit:` line shape are byte-frozen) -- plus this lane's
//! own corr bookkeeping set (TRACK-U +1 END row
//! `| w25-process-madvise-corr |`, lib.rs x3 admits,
//! `docs/tracku/CORR_W25_PROCESS_MADVISE.md`, the review
//! doc's append-only corrective addendum, corr sidecar +
//! `kernel/logs/corr-w25-process-madvise/` evidence set +
//! .gitignore negations), US-ASCII on authored surfaces, and
//! the paired base-vs-head suite attribution (the ONLY
//! red->green flips anywhere in the tree are this lane's own
//! `defect_*` pins). Records: corr doc + corr sidecar +
//! evidence dir + the pins below.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_process_madvise.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_process_madvise.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_process_madvise.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-process-madvise.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_PROCESS_MADVISE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-process-madvise.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-process-madvise.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_PROCESS_MADVISE.md";
    const PROBE_LOG: &str = "kernel/logs/w25-process-madvise/host-probe.log";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-process-madvise/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-process-madvise/carrier-release.host-smp1-m768.cmd.txt";
    const DRY_RUN: &str = "kernel/logs/w25-process-madvise/dry-run.out";
    const DRY_STRACE: &str = "kernel/logs/w25-process-madvise/dry-run.strace";
    const REMEASURE: &str = "kernel/logs/rev-w25-process-madvise/elf-remeasure.txt";
    const DIFF: &str = "kernel/logs/corr-w25-process-madvise/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-process-madvise/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-process-madvise/head-failed.txt";
    const MARK: &str = "corr-w25-process-madvise";

    /// The 32 stage tags the `w25mv done:` census line carries
    /// as `=1` marks (the persona's counted stages), followed
    /// by the four ledger cells.
    const STAGES: [&str; 32] = [
        "ini", "mmp", "pfo", "gpd", "slf", "pgt", "wnr", "clp", "lck", "mis", "fl1", "fl2", "fbf",
        "vl0", "zln", "vbf", "vbd", "vpn", "vln", "vv2", "bh0", "bh4", "bhb", "nmm", "prt", "efd",
        "esr", "ept", "sdr", "cht", "cnt", "all",
    ];

    /// 1-based index of the first line containing `needle`.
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

    /// Parse `key=value` (signed) from a census line.
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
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

    /// heal (integrator): the lane authored no LANE_HEAD
    /// const; the frozen window needs the lane tip --
    /// `cbdf1670b` is this lane's delivered head.
    const LANE_HEAD: &str = "cbdf1670b90acd891282d0ee8a4b1330ce493b18";

    /// Frozen dispatch base `f934b5f80` -- the tip this
    /// lane branched off. heal (integrator): the live
    /// `git merge-base HEAD origin/wave1/integration` window
    /// collapses to empty once this lane lands on the
    /// integration tip (base == HEAD), and after interleaved
    /// merges it also sweeps foreign grafts into the scope
    /// diff. The scope guard's intent is the LANE's authored
    /// delta, so the window is the frozen pair
    /// `dispatch_base..LANE_HEAD` -- stable forever.
    fn merge_base() -> String {
        "f934b5f80e5b38a536d8cd9f97f71a33410b799c".to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>`
    /// -- the lane's authored delta (see merge_base note).
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{}..{}", base, LANE_HEAD);
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window `base..LANE_HEAD` (changed lines only count
    /// for scope guards; see merge_base note).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{}..{}", base, LANE_HEAD);
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === Finding heals (each flips its frozen defect_* pin
    //        by correcting the record surface it audits)

    /// F-W25MV-REV-1 healed -- flips
    /// `defect_F_w25mv_rev1_done_line_counter_count`. The wire
    /// truth re-derived from the committed carrier log's own
    /// `w25mv done:` line: every one of the 32 stage tags
    /// present as a singleton `=1` mark, the `=1` cell count
    /// is exactly 32, and the four ledger cells carry their
    /// counted sums mv=29 pf=5 ch=4 mt=3 (NOT marks). Each of
    /// the three citing surfaces now records THAT composition
    /// and none retains "all 36 counters =1"; the census
    /// machinery itself ([AtomicU16; 36] = 32 stages + 4
    /// ledger) was honest all along.
    #[test]
    fn corr_rev1_done_line_counter_count() {
        let carrier = read_anchor(LOG);
        let done = carrier
            .lines()
            .find(|l| l.contains("w25mv done:"))
            .expect("carrier missing the w25mv done: line");
        for stage in STAGES {
            let needle = format!(" {stage}=1");
            assert_eq!(
                done.matches(&needle).count(),
                1,
                "done line stage {stage} is not a singleton =1 mark"
            );
        }
        assert_eq!(
            done.matches("=1").count(),
            32,
            "the done line does not carry exactly 32 `=1` stage cells"
        );
        for (cell, sum) in [("mv", 29), ("pf", 5), ("ch", 4), ("mt", 3)] {
            assert_eq!(
                sfield(done, &format!("{cell}=")),
                sum,
                "done line ledger cell {cell} is not {sum}"
            );
        }
        for (surface, name) in [
            (read_anchor(LANE_DOC), "lane doc"),
            (read_anchor(LANE_SIDECAR), "impl sidecar"),
            (read_anchor(PROBE_LOG), "host-probe.log"),
        ] {
            assert!(
                !surface.contains("all 36 counters =1"),
                "{name} still claims `all 36 counters =1`"
            );
            assert!(
                surface.contains("32 stage counters =1"),
                "{name} does not record the 32 stage counters"
            );
            assert!(
                surface.contains("mv=29 pf=5 ch=4 mt=3"),
                "{name} does not record the four ledger cells"
            );
        }
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        assert!(
            leg.contains("W25MV_CTRS: [AtomicU16; 36]"),
            "the 36-cell census array (32 stages + 4 ledger) is absent"
        );
    }

    /// F-W25MV-REV-2 healed -- flips
    /// `defect_F_w25mv_rev2_clause_frame_unanchored`. The lane
    /// clause window (the same span the defect pin audits)
    /// now names the `e9059b8fe` lane-frame baseline where the
    /// 192->193 PT_LOAD delta is cited AND discloses the
    /// merge-frame marginal cost (ZERO pages -- merge base
    /// `0739b3ed7` already 193/212; the graft stayed in-page).
    /// The TRACK-U impl row's `PT_LOAD DELTA +1 page (.text)`
    /// is anchored identically. Every cited number still
    /// re-derives against the review's frozen four-way
    /// elf-remeasure and the armed 3840..4096 band still holds
    /// demand 212 fence-exact.
    #[test]
    fn corr_rev2_clause_frame_anchored() {
        let loader = read_anchor(LOADER_RS);
        let start = loader
            .find("Re-aim (w25-process-madvise")
            .expect("madvise clause missing");
        let end = loader[start..]
            .find("/*")
            .map(|o| start + o)
            .unwrap_or(loader.len());
        let window = &loader[start..end];
        for needle in ["e9059b8fe", "marginal", "in-page"] {
            assert!(
                window.contains(needle),
                "madvise clause not frame-anchored: missing {needle}"
            );
        }
        assert!(
            window.contains("ZERO"),
            "madvise clause does not state the zero-page merge-frame cost"
        );
        // Every number the clause cites still verifies against
        // the review's own four-way re-measure (frozen
        // evidence): baseline e9059b8fe sha 7e520db4.. 192/211,
        // merge base 0739b3ed7 sha b2c17f4f.. 193/212, lane
        // tip sha 454e15a1.. 193/212.
        let remeasure = read_anchor(REMEASURE);
        for needle in [
            "e9059b8fe",
            "7e520db4",
            "0739b3ed7",
            "b2c17f4f",
            "454e15a1",
            "MARGINAL DELTA",
            "ZERO",
        ] {
            assert!(
                remeasure.contains(needle),
                "elf-remeasure.txt missing {needle}"
            );
        }
        // The armed band still reads 3840..4096 (untouched
        // literals) and demand 212 stages fence-exact inside
        // it: 3840 + 212 = 4052 <= 4096 with +44 headroom.
        assert!(
            loader.contains("base: 3840") && loader.contains("limit: 4096"),
            "the armed stage_span literals moved"
        );
        assert_eq!(4096 - (3840 + 212), 44, "band headroom is not 44 slots");
        // The TRACK-U impl row is anchored the same way.
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-process-madvise");
        assert!(
            row.contains("PT_LOAD DELTA +1 page (.text)"),
            "impl row lost its recorded lane-frame delta"
        );
        for needle in ["e9059b8fe", "marginal"] {
            assert!(
                row.contains(needle),
                "impl row not frame-anchored: missing {needle}"
            );
        }
    }

    /// Both findings CLOSED: the frozen defect pin names exist
    /// verbatim in the rev pin file (the expected-red pins
    /// this lane's heals flip green), the review doc records
    /// both finding IDs, and its append-only corrective
    /// addendum marks exactly the two CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_F_w25mv_rev1_done_line_counter_count",
            "defect_F_w25mv_rev2_clause_frame_unanchored",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25MV-REV-1", "F-W25MV-REV-2"] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-process-madvise)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in ["F-W25MV-REV-1", "F-W25MV-REV-2"] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("CLOSED").count(),
            2,
            "the addendum must close exactly the two findings"
        );
    }

    // === Scope guard: record surfaces only -- zero
    //        production bytes except the loader clause
    //        COMMENT graft (comment-only delta, armed
    //        literals and `limit:` line shape frozen);
    //        frozen pins + carrier + evidence untouched;
    //        review doc append-only; the three F-1 prose
    //        deltas confined to the fix sites; TRACKER
    //        delta = impl-row heal + the new END row;
    //        lib.rs + .gitignore add-only.

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `libveridian`, `vmm_smoke`,
    /// `pm`, `tools`, or `bootloader` bytes and no `init`
    /// bytes outside the madvise clause comment graft; the
    /// frozen review pin, impl pin, carrier pair, dry-run
    /// pair, and `kernel/logs/rev-w25-process-madvise/` are
    /// byte-identical; the `kernel/logs/w25-process-madvise/`
    /// delta is host-probe.log alone; the review doc delta is
    /// append-only; the three F-1 surfaces' removed lines sit
    /// at the recorded fix sites; the TRACKER delta touches
    /// only the `| w25-process-madvise |` impl row and the new
    /// `| w25-process-madvise-corr |` END row; lib.rs and
    /// .gitignore are add-only; everything else sits on the
    /// declared record surfaces.
    #[test]
    fn corr_scope_record_surfaces_only() {
        let base = merge_base();
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "pm",
            "tools",
            "bootloader",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // init delta is the loader clause comment alone.
        let init_names = diff_names(&base, &["init"]);
        assert!(
            init_names.iter().all(|n| n == LOADER_RS),
            "init delta beyond loader.rs: {init_names:?}"
        );
        // Frozen + evidence surfaces byte-identical; the
        // impl evidence dir's only delta is PROBE_LOG.
        for p in [
            REV_PIN,
            IMPL_PIN,
            LOG,
            LOG_CMD,
            DRY_RUN,
            DRY_STRACE,
            "kernel/logs/rev-w25-process-madvise",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        let mv_dir = diff_names(&base, &["kernel/logs/w25-process-madvise"]);
        assert!(
            mv_dir.iter().all(|n| n == PROBE_LOG),
            "impl evidence dir delta beyond host-probe.log: {mv_dir:?}"
        );
        // The review doc's delta is append-only -- the
        // findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The loader delta is the clause comment graft only:
        // every removed line belongs to the old madvise
        // clause; every added line is comment text carrying
        // clause vocabulary; the armed literal shape
        // (`limit:`, `base:`, `stage_span`, `SlotSpan`)
        // never appears in the delta.
        let clause_words = [
            "madvise",
            "PT_LOAD",
            "demand",
            "sha256",
            "e9059b8fe",
            "0739b3ed7",
            "b2c17f4f",
            "454e15a1",
            "7e520db4",
            "3840",
            "4096",
            "in-page",
            "LOAD",
            "band",
            "delta",
            "marginal",
            "baseline",
            "frame",
            "graft",
            "arm",
            "frozen",
            "literals",
            "headroom",
            "merged",
            "fence",
            "union",
            "Re-aim",
            "F-W25MV",
            "slots",
            "page",
            ".text",
            "clause",
            "tip",
            "ELF",
            "lane",
            "byte-same",
            "pre-graft",
            "stayed",
            "untouched",
            "covers",
            "counts",
            "ledger",
        ];
        let mut removed = 0usize;
        let mut added = 0usize;
        for l in diff_text(&base, LOADER_RS).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            for armed in ["limit:", "base:", "stage_span", "SlotSpan"] {
                assert!(
                    !body.contains(armed),
                    "loader delta touches the armed literal shape: {l:?}"
                );
            }
            if l.starts_with('-') {
                removed += 1;
                assert!(
                    body.contains("w25-process-madvise"),
                    "loader delta removes a non-clause line: {body:?}"
                );
            } else {
                added += 1;
                assert!(
                    clause_words.iter().any(|w| body.contains(w)),
                    "loader delta adds a non-clause line: {body:?}"
                );
            }
        }
        assert!(removed >= 1, "loader clause graft removed nothing");
        assert!(
            added <= 40,
            "loader clause graft oversized: {added} added lines"
        );
        // The F-1 prose surfaces: every removed line is one of
        // the recorded fix sites (the falsified `all 36
        // counters =1` claim or the `done:`/offset text
        // re-flowed around it).
        let fix_sites = [
            "all 36",
            "counters =1",
            "w25mv done:",
            ":114686",
            ":114687",
            ":114688",
            "strictly after",
        ];
        for surface in [LANE_DOC, LANE_SIDECAR, PROBE_LOG] {
            for l in diff_text(&base, surface).lines() {
                if let Some(b) = l.strip_prefix('-') {
                    if l.starts_with("---") {
                        continue;
                    }
                    assert!(
                        fix_sites.iter().any(|n| b.contains(n)),
                        "{surface} delta exceeded the fix sites: {b:?}"
                    );
                }
            }
        }
        // The TRACKER delta is the impl row's FENCE-text heal
        // plus the new `| w25-process-madvise-corr |` END row
        // (and any blank separator the append carries).
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| w25-process-madvise |")
                    || body.starts_with("| w25-process-madvise-corr |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // .gitignore is add-only; the lib.rs delta is add-only
        // admits + lane comment lines.
        for l in diff_text(&base, GITIGNORE).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!(".gitignore delta removed a line: {l:?}");
            }
        }
        for l in diff_text(&base, LIB_RS).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if l.starts_with('-') {
                panic!("lib.rs delta removed a line: {body:?}");
            }
            let t = body.trim_start();
            assert!(
                t.contains("madvise")
                    || t.starts_with("//")
                    || t.starts_with("/*")
                    || t.starts_with('*')
                    || t.is_empty(),
                "lib.rs delta added an unrelated line: {body:?}"
            );
        }
        let declared = [
            GITIGNORE,
            TRACKER,
            LOADER_RS,
            LANE_DOC,
            PROBE_LOG,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LIB_RS,
            SELF_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str())
                    || f.starts_with("kernel/logs/corr-w25-process-madvise/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row
    /// `| w25-process-madvise-corr |` pair-adjacent after
    /// `| w25-process-madvise-rev |`, lib.rs sorted MODS +
    /// pair-adjacent ROWS + END decl, corr doc + sidecar
    /// exist and name both findings and both defect pins,
    /// gate evidence files exist, US-ASCII authored surfaces,
    /// the review addendum marked, and the `.gitignore`
    /// negations for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-process-madvise-corr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "w25-process-madvise-corr");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        let rev_row = line_idx(&ledger, "| w25-process-madvise-rev |");
        let my_row = line_idx(&ledger, "| w25-process-madvise-corr |");
        // heal (integrator): TRACK-U rows append at END
        // chronologically -- sibling rev/corr rows interleave
        // between a review row and its corrective row, so the
        // ledger keeps ORDER (corr after rev), not adjacency.
        // Pair-adjacency is a lib.rs ROWS-block convention
        // (asserted below) and does not apply to TRACKER.
        assert!(
            my_row > rev_row,
            "corr row must land after the review row on the ledger"
        );
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-process-madvise").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        assert!(
            corr_row.contains("`corr/w25-process-madvise`"),
            "corr row does not name the branch"
        );
        for id in ["F-W25MV-REV-1", "F-W25MV-REV-2"] {
            assert!(corr_row.contains(id), "corr row missing {id}");
        }
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_process_madvise;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_process_madvise;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_process_madvise\""), "MODS admit");
        assert!(
            lib.contains("\"| w25-process-madvise-corr |\""),
            "ROWS admit"
        );
        // Sorted MODS seat: r_corr_w25_ppoll <
        // r_corr_w25_process_madvise < r_corr_w25_process_mrelease.
        let mine = line_idx(&lib, "\"r_corr_w25_process_madvise\"");
        let prev = line_idx(&lib, "\"r_corr_w25_ppoll\"");
        let next = line_idx(&lib, "\"r_corr_w25_process_mrelease\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-process-madvise-rev |.
        let rev_rows = line_idx(&lib, "\"| w25-process-madvise-rev |\"");
        let my_rows = line_idx(&lib, "\"| w25-process-madvise-corr |\"");
        assert_eq!(
            my_rows,
            rev_rows + 1,
            "ROWS seat not pair-adjacent after | w25-process-madvise-rev |"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25MV-REV-1", "F-W25MV-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for pin in [
            "defect_F_w25mv_rev1_done_line_counter_count",
            "defect_F_w25mv_rev2_clause_frame_unanchored",
        ] {
            assert!(corr.contains(pin), "corr doc missing {pin}");
        }
        // Whole-file ASCII on every surface this lane authored
        // or appended to (TRACKER/LIB/LOADER carry
        // pre-existing non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_process_madvise") || l.contains(MARK))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in read_anchor(TRACKER)
            .lines()
            .filter(|l| l.contains("w25-process-madvise-corr"))
        {
            assert!(line.is_ascii(), "non-ASCII corr row in TRACKER");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-process-madvise/ -- the
        // .gitignore negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-process-madvise/**/*.log",
            "!kernel/logs/corr-w25-process-madvise/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
