//! CORRECTIVE leg -- lane `corr-w25-io-uring` closing the
//! single finding of the hostile review `rev-w25-io-uring`
//! (verdict REVISE -- 0C/0M/0m/1n, report
//! `docs/tracku/reviews/w25-io-uring.md`; this lane
//! branched off `origin/wave1/integration` tip
//! `aba3c4fc6`). The `defect_n_w25iu_rev*` pin in
//! `kernel/tests/r01a-host/src/r_rev_w25_io_uring.rs`
//! asserts the corrected state; this module re-derives the
//! healed state host-side. Zero edits to the review pin
//! file and zero edits to the review doc's findings (an
//! append-only `## Corrective addendum
//! (corr-w25-io-uring)` section closes the report).
//!
//! Finding + closure:
//!  F-W25IU-REV-1 (n, record-only) -- the TRACK-U
//!      `| w25-io-uring |` row, the lane sidecar, and the
//!      persona comment all claimed the uncounted `w25iu
//!      dbg` mark dumps "the first 96 bytes" of the ring
//!      mapping on the wire. The emit loop iterates
//!      `k < 96`, but `w25-proc-uart.h`'s W25_LN_MAX=240
//!      line budget truncates the wire line: the committed
//!      :58377 carries exactly 70 comma-separated ring
//!      byte values (indices 0..69). Every load-bearing
//!      byte landed (ring_mask=7 @16, ring_entries=8 @24,
//!      both offset tables complete) and the dropped
//!      values are all zero -- the standing-evidence
//!      purpose is unaffected. CLOSED: all three claim
//!      sites name the wire truth (the first 70 ring
//!      bytes); the emit loop and the wire bytes are
//!      untouched.
//!
//! The lane-side fixes are record-class literals -- a
//! ledger phrase, a sidecar gloss, and a persona comment
//! block -- so the committed carrier stays the runtime
//! evidence and zero emitted bytes change.
//!
//! Corr doc `docs/tracku/CORR_W25_IO_URING.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-io-uring.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-io-uring/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_io_uring.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_io_uring.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_io_uring.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-io-uring.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_IO_URING.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-io-uring.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-io-uring.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-io-uring-init.c";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-io-uring/carrier-release.host-smp1-m768.log";
    const DIFF: &str = "kernel/logs/corr-w25-io-uring/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-io-uring/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-io-uring/head-failed.txt";
    const MARK: &str = "corr-w25-io-uring";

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

    // === F-W25IU-REV-1 (n, record-only): all three claim
    //        sites name the wire truth -- 70 ring byte
    //        values on the committed :58377, not 96.

    /// Re-derived: the carrier :58377 carries the `w25iu
    /// dbg` line verbatim -- 248 bytes long, `ring=` list
    /// holding exactly 70 comma-separated byte values
    /// (indices 0..69) with the load-bearing fields landed
    /// (mask=7 @16, entries=8 @24); the shared door's
    /// W25_LN_MAX=240 budget is what truncates the line.
    /// FIXED state at all three claim sites: the TRACK-U
    /// `| w25-io-uring |` row, the lane sidecar's `dbg =`
    /// gloss, and the persona's dbg comment each name 70
    /// ring bytes and none carries the stale 96-byte claim;
    /// the persona's emit loop still walks `k < 96` (the
    /// fix is record-only -- no wire byte changes).
    #[test]
    fn corr_rev1_dbg_ring_bytes_wire_truth() {
        let log = read_anchor(LOG);
        let dbg = line_at(&log, 58_377);
        assert!(
            dbg.contains(
                "w25iu dbg p_soff=0,4,16,24,36,32,320,0,0 p_coff=8,12,20,28,44,64,40,0,0 ring="
            ),
            "carrier :58377 dbg line moved"
        );
        assert_eq!(
            dbg.len(),
            246,
            "the committed wire line moved ({dbg}): 246 chars + CRLF = the 248 bytes counted"
        );
        let ring = dbg
            .split("ring=")
            .nth(1)
            .expect("dbg line carries no ring= list");
        let vals: Vec<&str> = ring.split(',').collect();
        assert_eq!(vals.len(), 70, "dbg ring= holds {} values", vals.len());
        // The load-bearing bytes the finding named.
        assert_eq!(vals[16], "7", "ring_mask byte @16 moved");
        assert_eq!(vals[24], "8", "ring_entries byte @24 moved");
        // The truncating budget is the shared door's.
        let shared = read_anchor(SHARED_H);
        assert!(
            shared.contains("W25_LN_MAX 240"),
            "shared door's W25_LN_MAX=240 budget moved"
        );
        // The emit bound is unchanged -- record-only fix.
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("for (k = 0; k < 96; k++)"),
            "the dbg emit loop's k < 96 bound moved"
        );
        // FIXED: all three claim sites name the wire truth.
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-io-uring");
        assert!(!row.is_empty(), "w25-io-uring TRACK-U row missing");
        assert!(
            row.contains("the first 70 ring bytes"),
            "TRACK-U row does not name the 70 ring bytes on the wire"
        );
        assert!(
            !row.contains("first 96"),
            "TRACK-U row still claims the dbg mark dumps the first 96 ring bytes"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("the first 70 bytes"),
            "lane sidecar does not name the first 70 bytes"
        );
        assert!(
            !sidecar.contains("first 96 bytes"),
            "lane sidecar still claims the dbg mark dumps the first 96 bytes"
        );
        assert!(
            init.contains("the first 70 bytes of the ring mapping"),
            "persona comment does not name the first 70 bytes"
        );
        assert!(
            !init.contains("first 96 bytes of the ring"),
            "persona comment still claims the first 96 bytes of the ring"
        );
    }

    // === The defect pin + finding id are intact; the
    //        append-only addendum closes exactly the one
    //        finding.

    /// The `defect_n_w25iu_rev1_*` pin name exists verbatim
    /// in the frozen review pin file, the review doc's
    /// finding id stands, and the append-only corrective
    /// addendum names F-W25IU-REV-1 and marks it CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in ["defect_n_w25iu_rev1_dbg_ring_bytes_truncated"] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["### F-W25IU-REV-1"] {
            assert!(doc.contains(id), "finding heading {id} absent");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-io-uring)")
            .nth(1)
            .expect("corrective addendum missing");
        assert!(
            addendum.contains("F-W25IU-REV-1"),
            "addendum missing F-W25IU-REV-1"
        );
        assert_eq!(
            addendum.matches("CLOSED").count(),
            1,
            "the addendum must close exactly the one finding"
        );
    }

    // === Scope guard: record surfaces + the one persona
    //        comment -- zero production bytes, the frozen
    //        pin untouched, the review doc append-only.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `init`,
    /// `libveridian`, or `vmm_smoke` bytes; the `tools`
    /// delta is exactly the persona comment hunk inside
    /// `w25-io-uring-init.c` (comment lines only); the
    /// frozen review pin file and the impl pin + carrier
    /// are byte-identical; the review doc delta is
    /// append-only (zero deletions); the TRACKER delta is
    /// confined to the `| w25-io-uring |` row plus the new
    /// `| corr-w25-io-uring |` END row; the lane-sidecar
    /// delta is a single hunk (the `dbg =` gloss);
    /// everything else sits on declared record surfaces.
    #[test]
    fn corr_scope_records_and_persona_comment() {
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
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // The tools delta is the persona comment alone --
        // the declared record surface.
        assert_eq!(
            diff_names(&base, &["tools"]),
            vec![INIT_C.to_string()],
            "tools delta is not the persona comment alone"
        );
        // ... and it is comment-only: every touched line is
        // inside the dbg `/* */` block (zero code bytes).
        let dinit = diff_text(&base, INIT_C);
        let hunks = dinit.lines().filter(|l| l.starts_with("@@")).count();
        assert_eq!(hunks, 1, "persona delta spans {hunks} regions");
        for l in dinit.lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            let t = body.trim_start();
            assert!(
                t.starts_with('*') || t.starts_with("/*"),
                "persona delta touched a non-comment line: {body:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [REV_PIN, IMPL_PIN, LOG] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only over the
        // merge base -- the finding stands verbatim.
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
                body.starts_with("| w25-io-uring |") || body.starts_with("| corr-w25-io-uring |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // The lane-sidecar delta is one hunk -- the `dbg =`
        // gloss alone (96-byte claim out, 70-byte truth in).
        let dsc = diff_text(&base, LANE_SIDECAR);
        let hunks = dsc.lines().filter(|l| l.starts_with("@@")).count();
        assert_eq!(hunks, 1, "lane sidecar delta spans {hunks} regions");
        let removed: Vec<&str> = dsc
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .collect();
        let added: Vec<&str> = dsc
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .collect();
        assert!(
            removed.iter().any(|l| l.contains("first 96 bytes")),
            "sidecar delta did not remove the stale claim"
        );
        assert!(
            added.iter().any(|l| l.contains("first 70 bytes")),
            "sidecar delta did not add the wire truth"
        );
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LIB_RS,
            SELF_RS,
            INIT_C,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str())
                    || f.starts_with("kernel/logs/corr-w25-io-uring/"),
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
            last_row.starts_with("| corr-w25-io-uring |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-io-uring");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-io-uring").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_io_uring;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_io_uring;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_io_uring\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-io-uring |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_inotify <
        // r_corr_w25_io_uring < r_corr_w25_ipv6.
        let mine = line_idx(&lib, "\"r_corr_w25_io_uring\"");
        let prev = line_idx(&lib, "\"r_corr_w25_inotify\"");
        let next = line_idx(&lib, "\"r_corr_w25_ipv6\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-io-uring-rev |.
        let rev_row = line_idx(&lib, "\"| w25-io-uring-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-io-uring |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        assert!(
            corr.contains("F-W25IU-REV-1"),
            "corr doc missing F-W25IU-REV-1"
        );
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, LANE_SIDECAR, INIT_C, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_io_uring") || l.contains("corr-w25-io-uring"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-io-uring/ -- the .gitignore
        // negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-io-uring/**/*.log",
            "!kernel/logs/corr-w25-io-uring/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
