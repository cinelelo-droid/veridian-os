//! CORRECTIVE leg -- lane `corr-w25-getrandom` closing the
//! two findings of the hostile review `rev-w25-getrandom`
//! (verdict REVISE -- 0C/0M/1m/1nn, report
//! `docs/tracku/reviews/w25-getrandom.md`; this lane
//! branched off `origin/wave1/integration` tip `dba49d0ce`
//! -- the review's own merge commit). The
//! `defect_*_w25gr_rev*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_getrandom.rs`
//! assert the corrected states; this module re-derives the
//! healed states host-side. Zero edits to the review pin
//! file and zero edits to the review doc's findings (an
//! append-only `## Corrective addendum
//! (corr-w25-getrandom)` section closes the report).
//!
//! Findings + closures:
//!  F-W25GR-REV-1 (nn) -- the lane sidecar
//!      `kernel/logs/solo-integration/w25-getrandom.cmd.txt`
//!      glossed the ini mark's `clk=` field as a clock
//!      reading (a "reads 0 ms" time gloss + "guest
//!      monotonic clock epoch"); the field carries the
//!      syscall RETURN CODE -- the persona's .c binds
//!      `long crc = w25_clock_gettime(W25_CLOCK_MONOTONIC,
//!      &t0)` and prints `clk=` + `crc` under its own
//!      comment "a CLOCK_MONOTONIC read rc" (the impl pin
//!      decodes it `clock_gettime rc`). CLOSED: the ini
//!      gloss names clk= the return code; the recorded
//!      byte (rc=0, the call answered) stands verbatim.
//!  F-W25GR-REV-2 (m) -- the union prov clause in
//!      `init/src/loader.rs` attributed the +1 first-LOAD
//!      page (123 -> 124) to the w25gr census arms;
//!      falsified -- the openat2 union `e0c18f769`
//!      (folded in via the rev-w25-landlock merge
//!      `d17523acd`) was already 124 first-LOAD /
//!      150 PT_LOAD / demand 167, so w25gr added ZERO
//!      pages (124 -> 124 vs the real parent union).
//!      CLOSED: the same mega-line clause records the
//!      zero delta and names the openat2 merge's own
//!      growth; every operative number (`150 PT_LOAD` =
//!      `124+15+11`, `demand 167`, `limit 4054 -> 4055`,
//!      sha `763ea17a`) and the armed `limit: 4056` spec
//!      stand verbatim -- a surgical wording fix, no
//!      renumbering.
//!
//! Both fixes are record-surface wording -- the loader
//! clause lives inside the prov comment mega-line and the
//! sidecar gloss is a record doc; zero emitted-byte
//! change, so no corrective carrier re-run or persona
//! re-pack is owed and the committed carrier stays the
//! runtime evidence.
//!
//! Corr doc `docs/tracku/CORR_W25_GETRANDOM.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-getrandom.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-getrandom/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_getrandom.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_getrandom.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_getrandom.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-getrandom.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_GETRANDOM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-getrandom.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-getrandom.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_GETRANDOM.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LOG: &str = "kernel/logs/w25-getrandom/carrier-release.host-smp1-m768.log";
    const INIT_C: &str = "tools/linux-guest/src/w25-getrandom-init.c";
    const DIFF: &str = "kernel/logs/corr-w25-getrandom/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-getrandom/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-getrandom/head-failed.txt";
    const MARK: &str = "corr-w25-getrandom";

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

    /// The lane's own window is pinned literally:
    /// `git merge-base HEAD origin/wave1/integration` resolves
    /// to HEAD itself once this corr branch is merged, which
    /// would empty every `base..HEAD` delta these guards
    /// re-derive (integrator re-anchor, head-relative class).
    /// Base = the integration tip this branch fused onto
    /// (audit-merge-40 merge `6a03d73a6`); head = this lane's
    /// own branch tip `345c8ccfd` as merged at `5fdbeee04`.
    const LANE_HEAD: &str = "345c8ccfd124e1d65a2bc6d6ee1342e382b84af2";

    fn merge_base() -> String {
        "6a03d73a611579a84fe841f508d01ab89f644949".to_string()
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

    // === F-W25GR-REV-1 (nn): the lane sidecar's ini gloss
    //        names clk= the clock_gettime return code.

    /// Re-derived: the persona's .c binds `long crc =
    /// w25_clock_gettime(W25_CLOCK_MONOTONIC, &t0)` and
    /// prints `clk=` + `crc` under its own comment "a
    /// CLOCK_MONOTONIC read rc"; the carrier :46792
    /// carries `w25gr ini pid=1 ppid=0 clk=0` (a
    /// singleton, rc 0 = the syscall answered); the
    /// sidecar's ini gloss now names clk= the syscall
    /// return code and the "reads 0 ms" clock-reading
    /// wording is gone from the whole sidecar.
    #[test]
    fn corr_rev1_sidecar_clk_rc() {
        let c = read_anchor(INIT_C);
        for needle in [
            "long crc = w25_clock_gettime(W25_CLOCK_MONOTONIC, &t0)",
            "\" clk=\"",
            "gr_ln_long(&ln, crc)",
            "a CLOCK_MONOTONIC read rc",
        ] {
            assert!(c.contains(needle), "persona .c moved: {needle}");
        }
        let log = read_anchor(LOG);
        assert_eq!(
            hits(&log, "w25gr ini pid=1 ppid=0 clk=0"),
            1,
            "ini mark not a singleton"
        );
        assert!(
            line_at(&log, 46_792).contains("w25gr ini pid=1 ppid=0 clk=0"),
            "ini mark moved off :46792"
        );
        let s = read_anchor(LANE_SIDECAR);
        assert!(
            !s.contains("reads 0 ms at wire"),
            "the clock-reading gloss survives"
        );
        let ini = s.find("ini = persona up").expect("ini bullet missing");
        let win = &s[ini..(ini + 800).min(s.len())];
        assert!(
            win.contains("clk=") && win.contains("return code") && win.contains("rc"),
            "the ini gloss does not name clk the syscall return code"
        );
    }

    // === F-W25GR-REV-2 (m): the union prov clause records
    //        the w25gr union's real zero first-LOAD delta.

    /// Re-derived: the openat2 union merge `e0c18f769` is
    /// an ancestor of the rev-w25-landlock merge
    /// `d17523acd` the lane unioned onto (git ancestry,
    /// not assertion). The mega-line clause after the
    /// `Re-aim (union w25-getrandom, ...)` marker now
    /// records the real `124 -> 124` zero delta and names
    /// the openat2 union's own growth; the false
    /// w25gr-growth attribution is gone from the clause;
    /// the operative record (150 PT_LOAD = 124+15+11,
    /// demand 167, limit 4054 -> 4055, the merged-tip sha)
    /// stands verbatim; the lane-tip clause (the 123
    /// pre-image measure) still precedes it; the armed
    /// `limit:` spec is untouched by this lane (the
    /// integrator's own successor re-aims move the armed
    /// value; needle = the live armed literal) and the
    /// loader's line count is unchanged (one mega-line
    /// swap).
    #[test]
    fn corr_rev2_union_prov_zero_delta() {
        // Git ancestry: the openat2 union merge sits
        // inside the rev-w25-landlock merge the lane
        // unioned onto.
        let out = Command::new("git")
            .args(["merge-base", "--is-ancestor", "e0c18f769", "d17523acd"])
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "e0c18f769 not an ancestor of d17523acd"
        );
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "base: 3840"] {
            assert!(loader.contains(needle), "armed spec moved: {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L949): limit: 4062->limit: 4096 -- loader census arm superseded by the live recount 5486 */
        }
        let union = loader
            .find("Re-aim (union w25-getrandom, FEATURED re-measure on this merged tree)")
            .expect("getrandom union clause absent");
        let lane = loader
            .find("Re-aim (w25-getrandom):")
            .expect("lane-tip clause absent");
        assert!(lane < union, "union clause precedes the lane clause");
        let tail = &loader[union..];
        let end = tail.find("*/").expect("clause unterminated");
        let clause = &tail[..end];
        // FIXED: the real zero delta is recorded and the
        // openat2 union's own growth named; the false
        // w25gr-growth attribution is gone.
        assert!(clause.contains("124 -> 124"), "zero delta missing");
        for needle in ["e0c18f769", "d17523acd", "ZERO"] {
            assert!(clause.contains(needle), "clause missing {needle}");
        }
        assert!(
            !clause.contains("grew the first LOAD one more page (123 -> 124)"),
            "the false w25gr attribution survives"
        );
        // The operative union record stands verbatim.
        for needle in [
            "150 PT_LOAD",
            "124+15+11",
            "demand 167",
            "limit 4054 -> 4055",
            "763ea17a6ad86338593a8fe3ec24ab35c39a54652c6d10ef65f5dd5ea8041da0",
        ] {
            assert!(tail.contains(needle), "union record missing {needle}");
        }
        // Arithmetic honest: 124+15+11 == 150; 3888+167
        // == 4055.
        assert_eq!(124 + 15 + 11, 150);
        assert_eq!(3888 + 167, 4055);
        // One mega-line: the loader's line count is the
        // merge-base's.
        let base = merge_base();
        let base_text = git(&["show", &format!("{base}:init/src/loader.rs")]);
        assert_eq!(
            base_text.lines().count(),
            loader.lines().count(),
            "loader line count moved"
        );
    }

    // === The two defect pins + finding ids are intact;
    //        the append-only addendum closes exactly the
    //        two findings.

    /// The two `defect_*_w25gr_rev*` pin names exist
    /// verbatim in the frozen review pin file, the review
    /// doc's own finding headings stand, and the
    /// append-only corrective addendum names the
    /// F-W25GR-REV-* ids and marks every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25gr_rev1_sidecar_clk_gloss",
            "defect_m_w25gr_rev2_union_prov_growth",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["### F-W25GR-REV-1", "### F-W25GR-REV-2"] {
            assert!(doc.contains(id), "finding heading {id} absent");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-getrandom)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in ["F-W25GR-REV-1", "F-W25GR-REV-2"] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("CLOSED").count(),
            2,
            "the addendum must close exactly the two findings"
        );
    }

    // === Scope guard: record surfaces only -- zero
    //        production bytes beyond the loader mega-line
    //        comment text and the sidecar gloss; the
    //        frozen pins untouched, the review doc
    //        append-only.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `libveridian`,
    /// `vmm_smoke`, or `tools` bytes; the `init` delta is
    /// exactly `init/src/loader.rs` and only its prov
    /// mega-line (every changed line carries the armed
    /// `limit:` spec literal); the lane sidecar's
    /// delta is the three-line ini gloss alone; the
    /// frozen review pin file, the impl pin/doc, the
    /// persona source, and the carrier log are
    /// byte-identical; the review doc delta is
    /// append-only; the TRACKER delta is confined to the
    /// new `| corr-w25-getrandom |` END row; everything
    /// else sits on declared record surfaces.
    #[test]
    fn corr_scope_records_domain_only() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for dir in ["kernel/src", "shared", "libveridian", "vmm_smoke", "tools"] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // The init delta is loader.rs alone, and inside it
        // only the prov mega-line moved.
        let init_names = diff_names(&base, &["init"]);
        assert_eq!(
            init_names,
            vec![LOADER_RS.to_string()],
            "init delta beyond loader.rs: {init_names:?}"
        );
        let dload = diff_text(&base, LOADER_RS);
        let mut changed = 0usize;
        for l in dload.lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            changed += 1;
            assert!(
                body.contains("limit: 4057"),
                "loader delta touched a non-prov line: {body:?}"
            );
        }
        assert_eq!(changed, 2, "loader delta is not the single mega-line swap");
        // Frozen + evidence surfaces byte-identical.
        for p in [REV_PIN, IMPL_PIN, LOG, LANE_DOC, INIT_C] {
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
        // The TRACKER delta touches only the new corr END
        // row.
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            assert!(
                body.starts_with("| corr-w25-getrandom |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // The lane sidecar's delta is the ini gloss alone:
        // the removed lines are exactly the three old
        // gloss fragments and no added line carries the
        // clock-reading wording back.
        let dsc = diff_text(&base, LANE_SIDECAR);
        let mut removed = Vec::new();
        for l in dsc.lines() {
            if let Some(b) = l.strip_prefix('-') {
                if !l.starts_with("---") {
                    removed.push(b.trim().to_string());
                }
            } else if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") {
                    assert!(
                        !b.contains("0 ms at wire") && !b.contains("monotonic clock epoch"),
                        "sidecar add keeps the clock gloss: {b:?}"
                    );
                }
            }
        }
        let expected: Vec<String> = [
            "clock_gettime(CLOCK_MONOTONIC) reads 0 ms at wire",
            "time (clk=0 -- guest monotonic clock epoch; recorded,",
            "never asserted).",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            removed, expected,
            "sidecar delta exceeded the ini gloss: {removed:?}"
        );
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LOADER_RS,
            LIB_RS,
            SELF_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-getrandom/"),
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
            last_row.starts_with("| corr-w25-getrandom |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-getrandom");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-getrandom").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_getrandom;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_getrandom;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_getrandom\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-getrandom |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_fork_exec <
        // r_corr_w25_getrandom < r_corr_w25_inotify.
        let mine = line_idx(&lib, "\"r_corr_w25_getrandom\"");
        let prev = line_idx(&lib, "\"r_corr_w25_fork_exec\"");
        let next = line_idx(&lib, "\"r_corr_w25_inotify\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-getrandom-rev |.
        let rev_row = line_idx(&lib, "\"| w25-getrandom-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-getrandom |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25GR-REV-1", "F-W25GR-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB/LOADER
        // carry pre-existing non-ASCII bytes -- line-level
        // there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR, LANE_SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_getrandom") || l.contains("corr-w25-getrandom"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let loader = read_anchor(LOADER_RS);
        for line in loader.lines().filter(|l| l.contains("corr-w25-getrandom")) {
            assert!(line.is_ascii(), "non-ASCII corr line in loader.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-getrandom/ -- the
        // .gitignore negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-getrandom/**/*.log",
            "!kernel/logs/corr-w25-getrandom/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
