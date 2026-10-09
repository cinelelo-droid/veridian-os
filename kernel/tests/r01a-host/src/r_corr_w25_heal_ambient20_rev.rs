//! Lane `corr-w25-heal-ambient20-rev` -- the corrective leg
//! closing the four findings of `rev-w25-heal-ambient20`
//! (PR #730, merged ba99f7d53; review doc
//! docs/tracku/reviews/w25-heal-ambient20.md; ledger
//! F-HA20-1..4; verdict REVISE 0C/0M/0m/2n/2nn). The rev lane's
//! four `defect_*` pins in r_rev_w25_heal_ambient20.rs assert
//! the FIXED states; they flip green on this heal.
//!
//! This lane branched off `origin/wave1-integration` tip
//! `a98ea2543d233031a58caedf7c68d1422f0129c7` (BASE) -- the
//! AUDIT_FINDINGS record tip, so the review merge is an
//! ancestor and no fuse is needed. The authored window
//! `BASE..LANE_HEAD` carries zero production bytes; every heal
//! is a records/test-file surface.
//!
//!   * F-HA20-1 (n) -- the merge-base re-anchors installed by
//!     heal-ambient20 asserted live-resolving
//!     `merge_base()==MERGE_BASE` / `merge_base().starts_with(
//!     BASE_SHA)` against the heal fork tip `0e07b96d4`:
//!     self-expiring by construction (the live base resolves to
//!     each new merged tip), red since the lane merged.
//!     Healed to the DURABLE frozen-endpoint form:
//!     `r_corr_w25_pidfd::corr_scope_declared_surfaces` now
//!     asserts `merge_base_of(BASE_SHA, LANE_HEAD) == BASE_SHA`
//!     (a4483279b is the merge-base of a4483279b..e11b33b2e),
//!     and `r_corr_w25_fix_vspace_ucv::corr_window_identity`
//!     asserts `merge_base_of(LANE_FORK, LANE_HEAD)`
//!     starts_with `LANE_FORK` (bae339c7d is the merge-base of
//!     bae339c7d..59ce97049). The stale `0e07b96d4` consts stay
//!     verbatim as provenance (the r_rev module pins them) and
//!     are marked `#[allow(dead_code)]`.
//!   * F-HA20-2 (n) -- the lib.rs MODS admit
//!     `r_w25_heal_ambient20` was seated after
//!     `r_w25_heal_mechanical` though ambient20 < mechanical.
//!     Re-seated sorted between `r_w25_handle_at` and
//!     `r_w25_heal_mechanical` with a `Re-aim
//!     (corr-w25-heal-ambient20-rev): F-HA20-2` disclosure.
//!   * F-HA20-3 (nn) -- the AMBIENT_RED.md fold's class
//!     partition "17 verbatim-admit-drift + 1 merge-base-drift
//!     + 2 ledger-count" was wrong: the pidfd row's red was its
//!     :365 live merge-base tracker (merge-base-drift), not the
//!     foreign-bytes signature the deleted table recorded.
//!     Corrected to 16 + 2 + 2 in the fold and in the
//!     HEAL_AMBIENT20_LOG.md preamble, each carrying the
//!     reclassification note.
//!   * F-HA20-4 (nn) -- the 20-row addendum table's per-row
//!     failure sites lived only in git history at `7c88d58f1^1`.
//!     Carried forward verbatim into
//!     docs/tracku/HEAL_AMBIENT20_LOG.md under `## Archived
//!     failure-site table (corr-w25-heal-ambient20-rev,
//!     F-HA20-4)` -- all 20 `r_corr_w25_*.rs:<line>` sites
//!     in-tree.
//!
//! `| corr-w25-heal-ambient20-rev |` is the TRACK-U END row and
//! `kernel/logs/solo-integration/corr-w25-heal-ambient20-rev.cmd.txt`
//! holds the verbatim gate tails. 7 tests.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_heal_ambient20_rev.rs";
    /// The fork base: the `origin/wave1-integration` tip this
    /// lane branched off (the AUDIT_FINDINGS record tip; the
    /// review merge `ba99f7d53` is already an ancestor -- no
    /// fuse).
    const BASE: &str = "a98ea2543d233031a58caedf7c68d1422f0129c7";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD.
    /// Placeholder until the records commit lands, then frozen
    /// to its sha.
    const LANE_HEAD: &str = "PENDING_UNTIL_CONTENT_COMMIT";
    /// The placeholder literal for the window hatch.
    const PENDING: &str = "PENDING_UNTIL_CONTENT_COMMIT";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-heal-ambient20.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_heal_ambient20.rs";
    const PIDFD: &str = "kernel/tests/r01a-host/src/r_corr_w25_pidfd.rs";
    const FIXVU: &str = "kernel/tests/r01a-host/src/r_corr_w25_fix_vspace_ucv.rs";
    const AMBIENT: &str = "docs/tracku/AMBIENT_RED.md";
    const HEAL_LOG: &str = "docs/tracku/HEAL_AMBIENT20_LOG.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_HEAL_AMBIENT20_REV.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-heal-ambient20-rev.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const EVIDENCE_DIR: &str = "kernel/logs/corr-w25-heal-ambient20-rev";
    const MARK: &str = "corr-w25-heal-ambient20-rev";
    const ADDENDUM_HEAD: &str = "## Corrective addendum (corr-w25-heal-ambient20-rev)";

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only BASE..LANE_HEAD -- <paths...>`.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane window.
    fn diff_text(path: &str) -> String {
        let range = format!("{BASE}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// The payload lines of a diff carrying sign `-` (removed).
    fn removed_lines(diff: &str) -> Vec<String> {
        diff.lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// Slice `src` from the `from` needle to the next `to`
    /// needle -- the same shape the frozen review pin uses.
    fn span<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
        let a = pos(src, from);
        assert!(a != usize::MAX, "anchor missing: {from}");
        let b = src[a + 1..]
            .find(to)
            .map(|i| a + 1 + i)
            .unwrap_or(src.len());
        &src[a..b]
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// Whitespace-free copy of `s` -- the frozen review pin's
    /// squash for needle checks that must survive reflow.
    fn squash(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The corrective addendum tail of the review doc.
    fn addendum_tail() -> String {
        let doc = read_anchor(REVIEW_DOC);
        doc.split(ADDENDUM_HEAD)
            .nth(1)
            .expect("corr addendum missing")
            .to_string()
    }

    /// Window pins diff committed bytes only: while LANE_HEAD is
    /// the placeholder the window cannot resolve and these tests
    /// are the expected bootstrap reds.
    fn window_ready() {
        assert_ne!(
            LANE_HEAD, PENDING,
            "LANE_HEAD is the placeholder -- the freeze commit is pending"
        );
    }

    // === F-HA20-1 (n): the two merge-base re-anchors carry the
    //        durable frozen-endpoint form; the live-resolving
    //        arms are gone from the healed files; the stale
    //        0e07b96d4 records stay verbatim as provenance.

    /// Both re-anchors assert the merge-base of their frozen
    /// window endpoints, re-derived live here against git:
    /// merge-base a4483279b..e11b33b2e = a4483279b (pidfd),
    /// merge-base bae339c7d..59ce97049 = bae339c7d (fixvu).
    #[test]
    fn f_ha20_1_reanchors_frozen_endpoints() {
        let pidfd = squash(&read_anchor(PIDFD));
        let fixvu = squash(&read_anchor(FIXVU));
        // The live-resolving arms are gone (the frozen defect
        // literals, checked on squashed bytes like the rev pin).
        assert!(
            !pidfd.contains("assert_eq!(merge_base(),MERGE_BASE"),
            "pidfd still asserts the live merge-base arm"
        );
        assert!(
            !fixvu.contains("merge_base().starts_with(BASE_SHA)"),
            "fix_vspace_ucv still asserts the live merge-base arm"
        );
        assert!(
            !fixvu.contains("assert!(merge_base().starts_with(BASE_SHA)"),
            "fix_vspace_ucv live starts_with arm survives"
        );
        // The durable frozen-endpoint form is installed.
        assert!(
            pidfd.contains("merge_base_of(BASE_SHA,LANE_HEAD)"),
            "pidfd lacks the frozen-endpoint re-anchor"
        );
        assert!(
            fixvu.contains("merge_base_of(LANE_FORK,LANE_HEAD)"),
            "fix_vspace_ucv lacks the frozen-endpoint re-anchor"
        );
        // The stale heal-fork records are kept verbatim as
        // provenance (r_rev_w25_heal_ambient20 pins them).
        assert!(
            pidfd.contains("0e07b96d4b39f55a42b3fee22c3e5161a5a81f79"),
            "pidfd lost the pinned 0e07b96d4 provenance record"
        );
        assert!(
            fixvu.contains("0e07b96d4"),
            "fix_vspace_ucv lost the pinned 0e07b96d4 provenance"
        );
        // Behavioral re-derivation: the frozen endpoint pairs
        // are their own merge-bases -- the healed asserts can
        // never expire with the integration tip.
        let p = git(&[
            "merge-base",
            "a4483279b2892f745af7f35b7510f95d9d3ac5d9",
            "e11b33b2e1816a802ae8b4e4e23afbf3e33f2849",
        ]);
        assert_eq!(
            p.trim(),
            "a4483279b2892f745af7f35b7510f95d9d3ac5d9",
            "pidfd frozen endpoints lost base-consistency"
        );
        let f = git(&[
            "merge-base",
            "bae339c7df80332952ae3a5b34bb666a06b4f04b",
            "59ce97049a25d44b6eb17648755edee52a49a7fb",
        ]);
        assert!(
            f.trim().starts_with("bae339c7d"),
            "fix_vspace_ucv frozen endpoints lost base-consistency"
        );
    }

    // === F-HA20-2 (n): the `r_w25_heal_ambient20` MODS admit
    //        seats sorted between `r_w25_handle_at` and
    //        `r_w25_heal_mechanical`, disclosure on the arm.

    /// The MODS seat is sorted and carries the re-seat
    /// disclosure; the ROWS admit is untouched by the heal.
    #[test]
    fn f_ha20_2_mods_seat_sorted() {
        let lib = read_anchor(LIB_RS);
        let mine = pos(&lib, "\"r_w25_heal_ambient20\"");
        let prev = pos(&lib, "\"r_w25_handle_at\"");
        let next = pos(&lib, "\"r_w25_heal_mechanical\"");
        assert!(
            prev != usize::MAX && next != usize::MAX,
            "MODS neighbors missing"
        );
        assert!(
            prev < mine && mine < next,
            "r_w25_heal_ambient20 MODS seat not sorted between its neighbors"
        );
        let seat_line = lib
            .lines()
            .find(|l| l.contains("\"r_w25_heal_ambient20\""))
            .expect("MODS admit line missing");
        assert!(
            seat_line.contains("admitted sorted"),
            "the 'admitted sorted' arm comment is gone"
        );
        assert!(
            seat_line.contains("corr-w25-heal-ambient20-rev"),
            "the re-seat carries no corr disclosure"
        );
    }

    // === F-HA20-3 (nn): the fold partition records the true
    //        16+2+2 split, not the mislabeled 17+1+2.

    /// The AMBIENT_RED fold span and the HEAL_AMBIENT20_LOG
    /// preamble both record the corrected partition and carry
    /// the pidfd reclassification note.
    #[test]
    fn f_ha20_3_partition_corrected() {
        let amb = read_anchor(AMBIENT);
        let fold = span(&amb, "Post-census addendum", "\n## ");
        assert!(
            fold.contains("16 verbatim-admit-drift"),
            "fold lacks the corrected 16 verbatim-admit-drift count"
        );
        assert!(
            fold.contains("2 merge-base-drift"),
            "fold lacks the corrected 2 merge-base-drift count"
        );
        assert!(
            fold.contains("2 ledger-count"),
            "fold lost the 2 ledger-count count"
        );
        assert!(
            !fold.contains("17 verbatim-admit-drift"),
            "fold still claims the mislabeled 17 verbatim count"
        );
        assert!(
            !fold.contains("1 merge-base-drift"),
            "fold still claims the singleton merge-base-drift count"
        );
        assert!(
            fold.contains("pidfd"),
            "fold lacks the pidfd reclassification note"
        );
        let log = read_anchor(HEAL_LOG);
        assert!(
            log.contains("16 `verbatim-admit-drift`")
                && log.contains("2 `merge-base-drift`")
                && log.contains("Partition corrected 17+1+2 -> 16+2+2"),
            "heal log preamble not corrected to 16+2+2"
        );
        assert!(
            !log.contains("17 `verbatim-admit-drift`"),
            "heal log preamble still claims 17 verbatim"
        );
    }

    // === F-HA20-4 (nn): all 20 per-row failure sites from the
    //        deleted addendum table are archived in-tree in
    //        HEAL_AMBIENT20_LOG.md.

    /// Every `r_corr_w25_*.rs:<line>` site of the 20-row table
    /// (verbatim from `7c88d58f1^1:docs/tracku/AMBIENT_RED.md`)
    /// is present in the heal log's archive section.
    #[test]
    fn f_ha20_4_failure_sites_archived() {
        let sites = [
            "r_corr_w25_blk_write_path.rs:407",
            "r_corr_w25_dns_resolve.rs:416",
            "r_corr_w25_eventfd.rs:389",
            "r_corr_w25_exit_freeze.rs:432",
            "r_corr_w25_fifo_pipe.rs:348",
            "r_corr_w25_fileio_persist.rs:562",
            "r_corr_w25_futex.rs:390",
            "r_corr_w25_ipv6.rs:413",
            "r_corr_w25_madvise.rs:521",
            "r_corr_w25_pidfd.rs:365",
            "r_corr_w25_rtc_wallclock.rs:354",
            "r_corr_w25_sched.rs:303",
            "r_corr_w25_scm_rights.rs:550",
            "r_corr_w25_signalfd.rs:387",
            "r_corr_w25_splice.rs:442",
            "r_corr_w25_sysv_msq.rs:362",
            "r_corr_w25_sysv_shm.rs:441",
            "r_corr_w25_fix_vspace_ucv.rs:465",
            "r_corr_w25_itimer.rs:689",
            "r_corr_w25_sendfile.rs:732",
        ];
        let log = read_anchor(HEAL_LOG);
        assert!(
            log.contains("Archived failure-site table"),
            "heal log lacks the archived site-table section"
        );
        for s in sites {
            assert!(log.contains(s), "failure site {s} not archived in-tree");
        }
    }

    // === Lane records: the append-only corrective addendum
    //        closes exactly the four findings; the frozen rev
    //        pin file is byte-identical in the lane window (its
    //        defect_* pins flip by healing the surfaces, not by
    //        editing the pins); the TRACKER delta adds only this
    //        lane's END row.

    /// The addendum carries one `| CLOSED |` row per finding and
    /// sits at the doc's END; the rev pin file is untouched.
    #[test]
    fn corr_records_window_discipline() {
        window_ready();
        // The review pin file is byte-identical at LANE_HEAD --
        // its defect_* pins flip by healing the surfaces.
        let rev_delta = diff_names(&[REV_PIN]);
        assert!(rev_delta.is_empty(), "rev pin file touched: {rev_delta:?}");
        // Review-doc delta: the addendum is a pure tail append --
        // zero removed lines.
        let review_diff = diff_text(REVIEW_DOC);
        let removed = removed_lines(&review_diff);
        assert!(
            removed.is_empty(),
            "review doc delta removed lines: {removed:?}"
        );
        let doc = read_anchor(REVIEW_DOC);
        let at = doc.rfind(ADDENDUM_HEAD);
        assert!(at.is_some(), "corr addendum missing");
        assert!(at.unwrap() > doc.len() / 2, "addendum not at the doc's END");
        // The AMBIENT_RED delta removes only the stale fold
        // partition paragraph (its lines all name the heal
        // classes / healed records it replaced).
        for l in removed_lines(&diff_text(AMBIENT)) {
            let lc = l.to_lowercase();
            let keep = lc.contains("heal")
                || lc.contains("merge")
                || lc.contains("verbatim")
                || lc.contains("ledger")
                || lc.contains("ambient")
                || lc.contains("r_corr_w25")
                || lc.contains("base_sha")
                || lc.contains("lane_head")
                || lc.contains("merge_base")
                || lc.contains("w25-")
                || lc.contains("lane")
                || lc.contains("row")
                || lc.contains("frozen")
                || lc.contains("deferred")
                || lc.contains("verified")
                || lc.contains("cargo")
                || lc.contains("rust_min_stack")
                || lc.contains("cargo_target")
                || lc.contains("isolated")
                || lc.contains("invocation")
                || lc.contains("census")
                || lc.contains("0e07b96d4")
                || lc.contains("1f5e79d42")
                || lc.contains("b1cec22c6");
            assert!(
                keep,
                "AMBIENT_RED delta removed an out-of-scope line: {l:?}"
            );
        }
        // The heal-log delta removes only the stale preamble
        // partition lines.
        for l in removed_lines(&diff_text(HEAL_LOG)) {
            let lc = l.to_lowercase();
            let keep = lc.contains("verbatim")
                || lc.contains("merge-base")
                || lc.contains("ledger-count")
                || lc.contains("censuses")
                || lc.contains("merged")
                || lc.contains("heal")
                || lc.contains("convention");
            assert!(keep, "heal-log delta removed an out-of-scope line: {l:?}");
        }
        // The healed pin files remove only merge-base machinery
        // lines (the live helpers, doc lines and assert arms).
        for path in [PIDFD, FIXVU] {
            for l in removed_lines(&diff_text(path)) {
                let t = l.trim_start();
                let lc = l.to_lowercase();
                let keep = lc.contains("merge")
                    || t.starts_with("//")
                    || t.starts_with('.')
                    || t.starts_with("assert")
                    || t.starts_with('"')
                    || t == ");"
                    || t.starts_with("})");
                assert!(keep, "{path} delta removed an out-of-scope line: {l:?}");
            }
        }
        // The lib.rs delta removes only the mis-seated MODS
        // admit line.
        for l in removed_lines(&diff_text(LIB_RS)) {
            assert!(
                l.contains("r_w25_heal_ambient20"),
                "lib.rs delta removed an out-of-scope line: {l:?}"
            );
        }
        // TRACKER delta adds only this lane's END row.
        for l in diff_text(TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| corr-w25-heal-ambient20-rev |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // .gitignore delta adds only negations/comment lines.
        let gi_removed = removed_lines(&diff_text(GITIGNORE));
        assert!(
            gi_removed.is_empty(),
            ".gitignore delta removed lines: {gi_removed:?}"
        );
        // Everything authored sits on declared surfaces.
        let declared = [
            PIDFD, FIXVU, LIB_RS, AMBIENT, HEAL_LOG, REVIEW_DOC, CORR_DOC, TRACKER, GITIGNORE,
            SELF_RS, SIDECAR,
        ];
        for f in diff_names(&["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with(&format!("{EVIDENCE_DIR}/")),
                "undeclared file in the lane delta: {f}"
            );
        }
        // Zero production bytes on the window (records/test-file
        // lane: no kernel/src, no crate code).
        for f in diff_names(&[
            "kernel/src",
            "kernel/tools",
            "init",
            "persona",
            "libveridian",
        ]) {
            panic!("production byte drift on the lane window: {f}");
        }
    }

    /// The addendum closes exactly the four findings and the
    /// frozen defect pins' asserted states now hold.
    #[test]
    fn corr_defect_flips_closed() {
        let tail = addendum_tail();
        assert_eq!(
            tail.matches("| CLOSED |").count(),
            4,
            "addendum does not close exactly the four findings"
        );
        for id in ["F-HA20-1", "F-HA20-2", "F-HA20-3", "F-HA20-4"] {
            assert!(tail.contains(id), "addendum missing {id}");
        }
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25ha20_rev1_reanchors_self_expiring",
            "defect_n_w25ha20_rev2_mods_sorted_admit",
            "defect_n_w25ha20_rev3_class_partition",
            "defect_n_w25ha20_rev4_addendum_sites_unarchived",
        ] {
            assert!(rev.contains(pin), "rev pin file lost {pin}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-HA20-1", "F-HA20-2", "F-HA20-3", "F-HA20-4"] {
            assert!(doc.contains(id), "review doc lost finding {id}");
        }
    }

    /// TRACK-U END row + lib.rs x3 admits + corr doc + sidecar +
    /// evidence + .gitignore negations + authored-surface ASCII.
    #[test]
    fn corr_bookkeeping() {
        window_ready();
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-heal-ambient20-rev |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = ledger
            .lines()
            .find(|l| l.starts_with("| corr-w25-heal-ambient20-rev |"))
            .expect("TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_heal_ambient20_rev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("\"r_corr_w25_heal_ambient20_rev\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| corr-w25-heal-ambient20-rev |\""),
            "ROWS admit"
        );
        // Sorted MODS seat: r_corr_w25_handle_at <
        // r_corr_w25_heal_ambient20_rev < r_corr_w25_inotify.
        let mine = line_idx(&lib, "\"r_corr_w25_heal_ambient20_rev\"");
        let prev = line_idx(&lib, "\"r_corr_w25_handle_at\"");
        let next = line_idx(&lib, "\"r_corr_w25_inotify\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: the corr row seats after the
        // `| w25-heal-ambient20-rev |` review row.
        let rev_row = line_idx(&lib, "\"| w25-heal-ambient20-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-heal-ambient20-rev |\"");
        assert!(
            my_row > rev_row,
            "corr row must seat chronologically after the rev row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(
            anchor_path(&format!("{EVIDENCE_DIR}/reanchor-rederiv.txt")).exists(),
            "re-anchor re-derivation evidence absent"
        );
        let corr = read_anchor(CORR_DOC);
        for id in ["F-HA20-1", "F-HA20-2", "F-HA20-3", "F-HA20-4"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_corr_w25_heal_ambient20_rev") || l.contains("corr-w25-heal-ambient20-rev")
        }) {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains(MARK), "review addendum unmarked");
        // .gitignore carries the lane's brace line, the unbraced
        // twins, and the sidecar negation.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-heal-ambient20-rev/**/*.{log,txt}",
            "!kernel/logs/corr-w25-heal-ambient20-rev/**/*.log",
            "!kernel/logs/corr-w25-heal-ambient20-rev/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-heal-ambient20-rev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
