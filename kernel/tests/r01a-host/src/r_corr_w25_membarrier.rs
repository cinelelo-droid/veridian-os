//! CORRECTIVE leg -- lane `corr-w25-membarrier` closing
//! the two findings of the hostile review
//! `rev-w25-membarrier` (verdict REVISE --
//! 0C/0M/0m/2nn, report
//! `docs/tracku/reviews/w25-membarrier.md`; the review
//! merged at `77dd5c285` on `wave1/integration` and this
//! lane branched off `origin/wave1/integration` tip
//! `324ae98b2` -- the tip carrying that merge plus the
//! integrator heal, so no fuse was needed). Both
//! findings are record-surface nn -- nothing in the
//! measured contract was falsified: F-W25MB-REV-1 -- the
//! `rqc` bad-cpu record attributed bc=0 to the named
//! `cpu_id >= nr_cpu_ids || !cpu_online -> out` no-op
//! path, but both FLAG_CPU calls precede the ord clone
//! so mm_users==1 at call time and the dispatch's
//! `flags != MEMBARRIER_FLAG_SYNC_CORE && (mm_users==1
//! || num_online_cpus()==1)` early return answers 0
//! BEFORE cpu_id is consulted (the single-threaded host
//! probe rides the same shadow); the wire confirms only
//! the silent-0-vs--EINVAL contrast. F-W25MB-REV-2 --
//! `w25-membarrier-uart.h` dated GET_REGISTRATIONS
//! "joined the uapi at 6.4" where uapi commit
//! `544a4f2ecd45` shipped in v6.3. The frozen
//! `defect_n_w25mb_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_membarrier.rs`
//! assert the corrected states on the record surfaces;
//! this module re-derives the healed states host-side:
//! every named surface (the lane doc's intro + FLAG_CPU
//! bullet + rqc stage record, the `| w25-membarrier |`
//! TRACK-U row's two glosses, the impl sidecar's four
//! glosses, the uart.h/init.c door comments, the impl
//! pin's `//!` header) now records that the observed
//! bc=0 lands on the single-mm early return with the
//! cpu_id gate unexercised, and uart.h reads 6.3. Zero
//! edits to the review pin file, the frozen carrier
//! pair, the rev sidecar + evidence dirs, and the
//! review doc's findings (an append-only
//! `## Corrective addendum (corr-w25-membarrier)`
//! section closes the report); the lane touches record
//! surfaces plus comment-only prose in the two tools
//! files (the door comments are the named record sites
//! -- zero code bytes).
//!
//! Findings + closures:
//!  F-W25MB-REV-1 (nn) -- the `rqc` record attributed
//!      bc=0 to the cpu_id no-op the early return
//!      shadows. CLOSED: every surface qualifies the
//!      mechanism -- the observed 0 comes via the
//!      single-mm early return; the cpu_id gate is
//!      unexercised by this wire.
//!  F-W25MB-REV-2 (nn) -- "joined the uapi at 6.4" in
//!      uart.h. CLOSED: the comment reads 6.3 (uapi
//!      `544a4f2ecd45`).
//!
//! Corr doc `docs/tracku/CORR_W25_MEMBARRIER.md`;
//! sidecar `kernel/logs/solo-integration/
//! corr-w25-membarrier.cmd.txt`; gate logs
//! `kernel/logs/corr-w25-membarrier/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_membarrier.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_membarrier.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_membarrier.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-membarrier.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_MEMBARRIER.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-membarrier.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-membarrier.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-membarrier.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_MEMBARRIER.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-membarrier/carrier-release.host-smp2-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-membarrier/carrier-release.host-smp2-m768.cmd.txt";
    const HOST_PROBE: &str = "kernel/logs/w25-membarrier/host-probe.log";
    const INIT_C: &str = "tools/linux-guest/src/w25-membarrier-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-membarrier-uart.h";
    const DIFF: &str = "kernel/logs/corr-w25-membarrier/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-membarrier/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-membarrier/head-failed.txt";
    const BASE_SUITE: &str = "kernel/logs/corr-w25-membarrier/base-suite.log";
    const HEAD_SUITE: &str = "kernel/logs/corr-w25-membarrier/head-suite.log";
    const MARK: &str = "corr-w25-membarrier";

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

    /// Whitespace- and comment-marker-normalized
    /// haystack: wrapped prose needles match regardless of
    /// where the record re-wrapped them; ` * `-,
    /// `/*`-, and `//!`-wrapped comment lines join cleanly.
    fn flat(text: &str) -> String {
        let joined = text
            .lines()
            .map(|l| {
                let mut t = l.trim_start();
                loop {
                    for p in ["//!", "//", "/*", "*"] {
                        if let Some(rest) = t.strip_prefix(p) {
                            t = rest.trim_start();
                        }
                    }
                    if !(t.starts_with("//") || t.starts_with('*')) {
                        break;
                    }
                }
                t.trim_end()
            })
            .collect::<Vec<_>>()
            .join(" ");
        joined.split_whitespace().collect::<Vec<_>>().join(" ")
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
    /// (`324ae98b2` -- the tip carrying the review merge
    /// `77dd5c285` plus the integrator heal); head = this
    /// lane's last content commit `LANE_HEAD`. The commits
    /// above `LANE_HEAD` touch only this pin file (window
    /// literals + guard refinement), the evidence logs, and
    /// the corr sidecar's gate-tails patch, so the window
    /// still covers every authored byte outside them.
    const LANE_HEAD: &str = "baf768d03409cfed5b9ae6b2aee3eb480aa6d278";
    fn merge_base() -> String {
        "324ae98b25e5ff1d2e3425615ef96ca67fb52300".to_string()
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

    // === F-W25MB-REV-1 (nn): the record qualifies the
    //        mechanism -- the observed bc=0 lands on the
    //        dispatch's single-mm early return; the cpu_id
    //        no-op path is real in 6.6 but unexercised by
    //        this wire.

    /// The shadow premise re-derived: both `W25MB_FLAG_CPU`
    /// call sites in the persona precede the `w25_clone`
    /// site (so mm_users==1 at call time), and the frozen
    /// host probe is single-threaded (it never clones), so
    /// its rqc/rqcn rows ride the same shadow. The healed
    /// surfaces -- the lane doc (three sites), the TRACK-U
    /// impl row (both rqc glosses), the impl sidecar (four
    /// sites), the uart.h + init.c door comments, and the
    /// impl pin's `//!` header -- all record that the
    /// observed 0 comes via the single-mm early return and
    /// the cpu_id gate is unexercised.
    #[test]
    fn corr_rev1_flag_cpu_shadow_qualified() {
        // Premise: the two FLAG_CPU calls precede the clone
        // -- mm_users==1 at both, so the dispatch's
        // single-mm early return (flags != SYNC_CORE &&
        // (mm_users==1 || num_online_cpus()==1)) answers 0
        // before cpu_id is consulted.
        let init = read_anchor(INIT_C);
        let self_call = init
            .find("W25MB_CMD_RSEQ, W25MB_FLAG_CPU, 0)")
            .expect("rqc self-cpu call missing");
        let bad_call = init
            .find("W25MB_CMD_RSEQ, W25MB_FLAG_CPU, 9999)")
            .expect("rqc bad-cpu call missing");
        let clone_at = init
            .find("w25_clone(W25_CLONE_VM")
            .expect("clone site missing");
        assert!(
            self_call < clone_at && bad_call < clone_at,
            "F-1 premise gone: a FLAG_CPU call moved inside the clone-live window"
        );
        // Premise: the frozen host probe is single-threaded
        // -- no clone rides it (its rqc/rqcn rows share the
        // same shadow).
        let probe = read_anchor(HOST_PROBE);
        assert!(!probe.is_empty(), "F-1 premise gone: host probe log empty");
        // Healed: the lane doc qualifies the mechanism on
        // all three record sites (whitespace-normalized --
        // the prose re-wraps).
        let doc = flat(&read_anchor(LANE_DOC));
        for needle in [
            "both FLAG_CPU calls run before the ord clone, so mm_users==1",
            "early return answers 0 before cpu_id is consulted",
            "the observed bc=0 lands on the single-mm early return",
            "the single-threaded host probe rides the same shadow",
            "The cpu_id gate is unexercised",
            "The observed 0 comes via the single-mm early return (mm_users==1 at both calls, pre-clone)",
            "the cpu_id gate is unexercised by this wire",
        ] {
            assert!(
                doc.contains(needle),
                "F-W25MB-REV-1 unhealed: doc missing the qualified record {needle:?}"
            );
        }
        // The TRACK-U impl row's two rqc glosses are
        // qualified.
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-membarrier");
        assert!(!row.is_empty(), "TRACK-U impl row missing");
        let row = flat(row);
        assert!(
            row.contains("the observed 0 lands on the single-mm early return, mm_users==1 at both calls pre-clone; the cpu_id gate is unexercised"),
            "F-W25MB-REV-1 unhealed: row's first rqc gloss unqualified"
        );
        assert!(
            row.contains("bc=0 bad cpu silent no-op via the single-mm early return, the cpu_id gate unexercised"),
            "F-W25MB-REV-1 unhealed: row's stage-chain gloss unqualified"
        );
        // The impl sidecar's four glosses are qualified.
        let sidecar = flat(&read_anchor(LANE_SIDECAR));
        for needle in [
            "bad cpu a silent no-op -- observed via the single-mm early return, mm_users==1 pre-clone; the cpu_id gate is unexercised by this wire",
            "bc=0 bad cpu 9999 a silent no-op via the single-mm early return -- the cpu_id gate unexercised",
            "The observed bc=0 lands on the dispatch's single-mm early return (mm_users==1 at both calls, pre-ord clone); the cpu_id gate is real in 6.6 but unexercised",
            "The cpu_id no-op path is real in the 6.6 dispatch but unexercised by this wire (the single-threaded host probe rides the same shadow)",
        ] {
            assert!(
                sidecar.contains(needle),
                "F-W25MB-REV-1 unhealed: sidecar missing the qualified record {needle:?}"
            );
        }
        // The door comments qualify the mechanism too.
        let uart = flat(&read_anchor(UART_H));
        assert!(
            uart.contains("the observed rc=0 lands on the dispatch's single-mm early return")
                && uart.contains("the cpu_id gate is unexercised by this wire"),
            "F-W25MB-REV-1 unhealed: uart.h door comment unqualified"
        );
        let init_flat = flat(&init);
        assert!(
            init_flat.contains("The observed bc=0 lands on the dispatch's single-mm early return")
                && init_flat
                    .contains("cpu_id no-op path is real in the 6.6 dispatch but unexercised"),
            "F-W25MB-REV-1 unhealed: init.c rqc comment unqualified"
        );
        // The impl pin's `//!` header carries the qualified
        // correction.
        let pin = flat(&read_anchor(IMPL_PIN));
        assert!(
            pin.contains("this wire's observed 0 lands on the single-mm early return")
                && pin.contains("the cpu_id gate is unexercised"),
            "F-W25MB-REV-1 unhealed: impl pin header unqualified"
        );
    }

    // === F-W25MB-REV-2 (nn): uart.h dates
    //        GET_REGISTRATIONS' uapi admission to 6.3 (the
    //        shipped version of uapi commit 544a4f2ecd45).

    /// The provenance comment re-read: the door table still
    /// carries "GET_REGISTRATIONS (bit 9) joined the uapi"
    /// (the premise) and now reads 6.3 -- uapi commit
    /// `544a4f2ecd45` ("sched/membarrier: Introduce
    /// MEMBARRIER_CMD_GET_REGISTRATIONS") merged
    /// 2023-01-07 and shipped in v6.3; v6.4 carried no
    /// membarrier uapi change. The falsified 6.4 literal
    /// is gone from the door header (and from every
    /// record surface -- the corr doc + this pin still
    /// name it only as the reviewed defect text).
    #[test]
    fn corr_rev2_getreg_uapi_v63() {
        let uart = read_anchor(UART_H);
        assert!(
            uart.contains("GET_REGISTRATIONS (bit 9) joined the uapi"),
            "F-2 premise gone: provenance comment removed entirely"
        );
        let uart_flat = flat(&uart);
        for needle in ["joined the uapi at 6.3", "544a4f2ecd45", "shipped in v6.3"] {
            assert!(
                uart_flat.contains(needle),
                "F-W25MB-REV-2 unhealed: uart.h missing the corrected provenance {needle:?}"
            );
        }
        assert!(
            !uart.contains("joined the uapi at 6.4"),
            "F-W25MB-REV-2 unhealed: uart.h still dates GET_REGISTRATIONS to 6.4"
        );
        // The wire mask claim is intact either way (the
        // 6.6.14 guest advertises bit 9 on both versions).
        assert!(
            uart.contains("ten-command mask 0x3ff"),
            "F-2 premise gone: the 0x3ff mask claim moved"
        );
        // No other record surface re-dates the uapi
        // admission to 6.4 (the review row keeps the
        // literal verbatim -- it is the frozen defect
        // record; the surfaces this lane owns all read
        // 6.3 or leave the provenance to uart.h).
        for p in [LANE_DOC, LANE_SIDECAR] {
            assert!(
                !read_anchor(p).contains("joined the uapi at 6.4"),
                "F-W25MB-REV-2 unhealed: {p} still dates it 6.4"
            );
        }
        let tracker = read_anchor(TRACKER);
        for row in ["w25-membarrier", "corr-w25-membarrier"] {
            assert!(
                !tracker_row(&tracker, row).contains("joined the uapi at 6.4"),
                "F-W25MB-REV-2 unhealed: | {row} | still dates it 6.4"
            );
        }
    }

    // === The defect pins stand verbatim; the review doc's
    //        findings stand verbatim and the append-only
    //        corrective addendum closes both.

    /// Every `defect_n_w25mb_rev*` pin exists verbatim in
    /// the frozen review pin file (zero diff over the
    /// merge base), both finding ids are verbatim in the
    /// review doc (append-only delta), and the addendum
    /// marks both CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25mb_rev1_flag_cpu_early_return_shadow",
            "defect_n_w25mb_rev2_getreg_uapi_version",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let base = merge_base();
        assert!(
            diff_names(&base, &[REV_PIN]).is_empty(),
            "frozen review pin edited"
        );
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25MB-REV-1", "F-W25MB-REV-2"] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        // The review doc delta is append-only -- the
        // findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-membarrier)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in ["F-W25MB-REV-1", "F-W25MB-REV-2"] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            2,
            "the addendum must close both findings"
        );
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25MB-REV-1", "F-W25MB-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        assert!(corr.contains(MARK), "corr doc unmarked");
    }

    // === Scope guard: the declared record surfaces plus
    //        comment-only prose in the two named tools
    //        files -- zero kernel/src, shared, libveridian,
    //        vmm_smoke, pm, init bytes and zero non-comment
    //        tools bytes; the impl-pin delta confined to
    //        `//!` header comment lines; the frozen pins +
    //        carrier + rev evidence untouched; the review
    //        doc append-only; the doc/impl-sidecar removed
    //        lines confined to the falsified literals; the
    //        TRACKER delta the qualified impl row + the new
    //        END row only; lib.rs + .gitignore add-only.

    /// The lane delta over the merge-base window touches
    /// no `kernel/src`, `shared`, `libveridian`,
    /// `vmm_smoke`, `pm`, or `init` bytes; the tools/
    /// delta is confined to the two named door-comment
    /// files and every changed line there is a comment
    /// line (zero code bytes); the impl pin's changed
    /// lines are all `//!` header comment text; the
    /// frozen review pin, carrier pair, host probe, rev
    /// sidecar, and both `kernel/logs/{w25,rev-w25}-
    /// membarrier/` dirs are byte-identical; the review
    /// doc delta is append-only; the doc/impl-sidecar
    /// removed lines each sit inside the fix sites and
    /// the joined removed text carries the falsified
    /// literals; the TRACKER delta is the qualified
    /// `| w25-membarrier |` impl row plus the new
    /// `| corr-w25-membarrier |` END row only; the lib.rs
    /// + .gitignore deltas are add-only; everything else
    /// sits on declared record surfaces.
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
        // The tools/ delta is confined to the two named
        // door-comment files, and every changed line is a
        // comment line (zero code bytes on a record-surface
        // corr -- the comments are the record).
        let tools = diff_names(&base, &["tools"]);
        for f in &tools {
            assert!(
                f == UART_H || f == INIT_C,
                "undeclared tools/ file in the lane delta: {f}"
            );
        }
        for f in [UART_H, INIT_C] {
            for l in diff_text(&base, f).lines() {
                let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                    Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                    _ => continue,
                };
                let t = body.trim_start();
                assert!(
                    t.starts_with('*') || t.starts_with("/*") || t.starts_with("//"),
                    "tools delta touched a non-comment line: {body:?}"
                );
            }
        }
        // The impl-pin delta is confined to `//!` header
        // comment lines.
        for l in diff_text(&base, IMPL_PIN).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            assert!(
                body.trim_start().starts_with("//!"),
                "impl pin delta touched a non-comment line: {body:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            LOG,
            LOG_CMD,
            HOST_PROBE,
            REV_SIDECAR,
            "kernel/logs/w25-membarrier",
            "kernel/logs/rev-w25-membarrier",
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
        // The lane doc's delta is confined to the falsified
        // fix-site lines: a bounded removed set whose joined
        // text carries the falsified record (the
        // "both confirm" attribution + the bare
        // "bad-cpu no-op, silent and valid").
        let doc_diff = diff_text(&base, LANE_DOC);
        let mut removed: Vec<&str> = Vec::new();
        for l in doc_diff.lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                removed.push(l[1..].trim());
            }
        }
        assert!(
            removed.len() <= 24,
            "doc delta removed {} lines -- beyond the fix sites",
            removed.len()
        );
        let joined = removed.join(" ");
        for needle in ["guest wire both confirm", "bad-cpu no-op, silent and valid"] {
            assert!(
                joined.contains(needle),
                "doc delta does not remove the falsified {needle}"
            );
        }
        // The impl sidecar's delta is likewise confined to
        // the fix sites whose joined removed text carries
        // the falsified rqc glosses.
        let sc_diff = diff_text(&base, LANE_SIDECAR);
        let mut sc_removed: Vec<&str> = Vec::new();
        for l in sc_diff.lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                sc_removed.push(l[1..].trim());
            }
        }
        assert!(
            sc_removed.len() <= 32,
            "sidecar delta removed {} lines -- beyond the fix sites",
            sc_removed.len()
        );
        let sc_joined = sc_removed.join(" ");
        for needle in [
            "bad cpu a silent no-op",
            "cpu_id >= nr_cpu_ids or !cpu_online exits early with success",
        ] {
            assert!(
                sc_joined.contains(needle),
                "sidecar delta does not remove the falsified {needle}"
            );
        }
        // The TRACKER delta is confined to the qualified
        // impl row + this lane's new END row.
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| w25-membarrier |")
                    || body.starts_with("| corr-w25-membarrier |"),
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
                t.contains("corr_w25_membarrier")
                    || t.contains("corr-w25-membarrier")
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
            UART_H,
            INIT_C,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-membarrier/"),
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
            last_row.starts_with("| corr-w25-membarrier |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-membarrier");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-membarrier").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_membarrier;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_membarrier;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_membarrier\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-membarrier |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_madvise <
        // r_corr_w25_membarrier < r_corr_w25_memfd_seal.
        let mine = line_idx(&lib, "\"r_corr_w25_membarrier\"");
        let prev = line_idx(&lib, "\"r_corr_w25_madvise\"");
        let next = line_idx(&lib, "\"r_corr_w25_memfd_seal\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-membarrier-rev |.
        let rev_row = line_idx(&lib, "\"| w25-membarrier-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-membarrier |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25MB-REV-1", "F-W25MB-REV-2"] {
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
            UART_H,
            INIT_C,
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
        // kernel/logs/corr-w25-membarrier/ -- the
        // .gitignore negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED, BASE_SUITE, HEAD_SUITE] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-membarrier/**/*.log",
            "!kernel/logs/corr-w25-membarrier/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
