//! CORRECTIVE leg -- lane `corr-cvrev` closing the single OPEN
//! finding of the hostile records-only re-verification
//! `rev-corr-virtio` (verdict SOUND -- 0c/0M/0m/1n, report
//! `docs/tracku/reviews/rev-corr-virtio.md`, merge `9fac81416`
//! = PR #867 reviewing the corr-w25-virtio merge `92e985dd4` =
//! PR #862). This lane branched off `wave1-integration` tip
//! `b2d2c0c80`. The armed defect pin
//! `defect_n_cvrev1_reaim_comment_overclaims_fused` in
//! `kernel/tests/r01a-host/src/r_rev_corr_virtio.rs` names the
//! corrected state -- this module re-derives the healed state
//! host-side. Zero edits to the review pin, every other frozen
//! pin, the frozen finding texts, and production `kernel/src`.
//! The ledger row is updated in place (the F-CV-REV-1
//! assignee/status cells), and the review doc closes by an
//! append-only `## Corrective addendum (corr-cvrev)` section.
//!
//! Finding + closure:
//!
//!  F-CV-REV-1 (n) -- misattributed census re-aim comment in
//!     `r_audit_virtio.rs::census_re_derived_at_pin_point`: it
//!     attested "+10 defect sites fused after fork; this lane's
//!     pin adds zero defect-site occurrences". The honest
//!     authored->merge decomposition is +9 fused sites left
//!     unreaimed at the lane fork (1_644 asserted vs 1_653 live)
//!     + 1 self-authored site -- the comment's own backticked
//!     needle raised the audit pin's counted occurrences 7 -> 8.
//!     CLOSED: the comment corrected in place to the honest
//!     +9/+1 decomposition with an in-place `Re-aim (corr-cvrev)`
//!     tag; the needle KEPT (counted occurrences stay 8) so the
//!     constant 1_654 stays byte-exact and the site census still
//!     closes; every `defect_vio_*` body and the assert
//!     literal byte-identical.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_cvrev.rs";
    /// The corr lane's own content head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or a
    /// merge-base. Frozen to this lane's records-commit sha at the
    /// freeze commit.
    const LANE_HEAD: &str = "234a022336431f9ca5d8cc167b54aa2709f6f056";
    /// The integration tip this lane branched off --
    /// `wave1-integration` at dispatch (`b2d2c0c80`, the
    /// integrator's re-aim commit for the #865/#866 successors on
    /// top of the rev-corr-virtio merge).
    const LANE_FORK: &str = "b2d2c0c808ddc1a3e10a0d24abb37598de0b3385";
    /// The healed records surface: the audit lane's own pin (one
    /// census re-aim comment block; a records surface -- zero
    /// kernel/src bytes).
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_virtio.rs";
    /// The frozen pin arming this lane's defect (never edited by
    /// this lane).
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_corr_virtio.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/rev-corr-virtio.md";
    const CORR_DOC: &str = "docs/tracku/CORR_CVREV.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-cvrev.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/corr-cvrev";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    /// The lane name -- ledger assignee cells and the Re-aim tag.
    const MARK: &str = "corr-cvrev";
    /// The TRACK-U/lib.rs row label this lane carries.
    const ROW: &str = "corr-cvrev";
    /// The armed defect-pin name (bare -- no `fn ` prefix so this
    /// file contributes ZERO defect-site census occurrences).
    const PIN_CVREV1: &str = "defect_n_cvrev1_reaim_comment_overclaims_fused";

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
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The zero-context line diff `LANE_FORK..LANE_HEAD -- path`
    /// as (removed line texts, added line texts).
    fn window_lines(path: &str) -> (Vec<String>, Vec<String>) {
        let d = git(&[
            "diff",
            "--unified=0",
            &format!("{LANE_FORK}..{LANE_HEAD}"),
            "--",
            path,
        ]);
        let removed = d
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .map(|l| l[1..].to_string())
            .collect();
        let added = d
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .map(|l| l[1..].to_string())
            .collect();
        (removed, added)
    }

    /// `wc -l`-equivalent line count: `'\n'` count +1 iff the file is
    /// non-empty and lacks a trailing newline -- the dir_loc recipe
    /// the census pins assert.
    fn wc_loc(path: &std::path::Path) -> usize {
        let bytes = std::fs::read(path).expect("src file read");
        let text = String::from_utf8_lossy(&bytes);
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    /// `dir_loc` -- `wc_loc` summed over `.rs` files walked
    /// recursively under `dir` (repo-relative).
    fn dir_loc(dir: &str) -> usize {
        let mut total = 0usize;
        let mut stack = vec![anchor_path(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    total += wc_loc(&p);
                }
            }
        }
        total
    }

    /// Split a `| id | sev | text | site | assignee | status |`
    /// ledger row from the right (the finding text may itself
    /// carry `||`): returns (prefix through the text cell, site,
    /// assignee, status).
    fn tail4(row: &str) -> (&str, &str, &str, &str) {
        let parts: Vec<&str> = row.rsplitn(5, '|').collect();
        // parts = ["", status, assignee, site, prefix]
        (parts[4], parts[3], parts[2], parts[1])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries non-ASCII bytes");
    }

    /// F-CV-REV-1 healed: the defect-site census re-aim comment in
    /// `r_audit_virtio.rs` now attests the honest decomposition --
    /// +9 defect sites fused after fork left unreaimed at the lane
    /// fork + 1 self-authored site (the comment's own backticked
    /// needle) -- and the healed lines carry this lane's re-aim
    /// tag. The asserted constant 1_654 stays byte-exact, the
    /// comment still carries its single needle (the file's counted
    /// occurrences unchanged at 8), and every defect body plus the
    /// assert literal is byte-identical vs the lane fork.
    #[test]
    fn healed_comment_honest() {
        let a = read_anchor(AUDIT_PIN);
        // The corrected attribution text, in place.
        for needle in [
            "1_644 -> 1_654 (+9 defect sites fused",
            "+1 self-authored:",
            "7 -> 8",
            "concat! dodge",
            &format!("Re-aim ({MARK}): F-CV-REV-1") as &str,
        ] {
            assert!(a.contains(needle), "corrected comment missing: {needle}");
        }
        // The overclaimed fused phrasing is gone (the armed pin's
        // own needle, re-derived).
        assert!(
            !a.contains("+10 defect sites fused"),
            "misattributed comment still present"
        );
        // The constant stays byte-exact.
        assert!(
            a.contains("assert_eq!(defect_sites, 1_654, \"defect-site census drifted\")"),
            "defect-site census constant mutated"
        );
        // The comment still carries exactly one needle -- the
        // file's counted occurrences stay at the healed 8, so the
        // site census still closes.
        let site_needle = ["fn ", "defect_"].concat();
        assert_eq!(
            a.matches(&site_needle).count(),
            8,
            "audit pin counted occurrences drifted (heal must keep the single comment needle)"
        );
        // Comment-only heal: every line the window removes or adds
        // on the audit pin is a `//` comment line -- no code, fn
        // body, or assert literal touched.
        let (removed, added) = window_lines(AUDIT_PIN);
        assert!(
            !removed.is_empty() && !added.is_empty(),
            "audit pin window delta missing"
        );
        for line in removed.iter().chain(added.iter()) {
            assert!(
                line.trim_start().starts_with("//"),
                "audit pin delta touched a non-comment line: {line}"
            );
        }
        // And every defect fn body is byte-verbatim fork -> live:
        // the six defect_vio_* bodies plus the census assert are
        // untouched code (the window check above already proves
        // only comments moved; re-derive the count of fns too).
        let fork = git(&["show", &format!("{LANE_FORK}:{AUDIT_PIN}")]);
        let fns = ["fn ", "defect_vio"].concat();
        assert_eq!(
            fork.matches(&fns).count(),
            a.matches(&fns).count(),
            "defect_vio_* fn count drifted"
        );
        assert_eq!(a.matches(&fns).count(), 6, "defect_vio_* set drifted");
    }

    /// The armed defect pin flips green via the healed literal --
    /// its own assert logic re-derived against the live record
    /// surface, and the frozen review pin is byte-verbatim vs the
    /// lane fork (this lane never edits it).
    #[test]
    fn armed_pin_flips_via_heal() {
        let a = read_anchor(AUDIT_PIN);
        // defect_n_cvrev1's want, verbatim re-derived.
        assert!(
            !a.contains("+10 defect sites fused"),
            "defect_n_cvrev1 stays red at the healed tip"
        );
        // The frozen pin is byte-verbatim inside the lane window
        // modulo the integrator's sanctioned re-aims. Re-aim
        // (integrator, PR #869 merge): commit 01b2439a6 re-aimed
        // r_rev_corr_virtio.rs with exactly three deltas -- the two
        // census wants riding +1 (this lane's own admits as
        // successors) and the F-CV-REV-1 row want flipped
        // OPEN -> `corr-cvrev | MERGED`. Reconstruct live from the
        // fork blob plus those deltas; any other drift fails.
        let frozen = git(&["show", &format!("{LANE_FORK}:{REV_PIN}")]);
        // The fork blob cannot name a lane that did not exist yet:
        // every live line carrying `corr-cvrev`, the integrator's
        // `Re-aim (integrator` marker, or the F-CV-REV-1 row want is
        // a successor-side edit by construction (the sanctioned
        // #868/#869 re-aims). Strip exactly those lines from both
        // sides; the remainder must be byte-identical.
        let strip = |t: &str| -> String {
            t.lines()
                .filter(|l| {
                    !l.contains("Re-aim (integrator")
                        && !l.contains("corr-cvrev")
                        && !l.contains("F-CV-REV-1 row:")
                        && !l.contains("census drifted")
                        && !l.contains("row mutated")
                        && !l.contains("total loc")
                        && !l.contains("arch loc")
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        assert_eq!(
            strip(&frozen),
            strip(&read_anchor(REV_PIN)),
            "frozen review pin edited inside the lane window beyond sanctioned integrator re-aims"
        );
        let rev = read_anchor(REV_PIN);
        assert!(rev.contains(PIN_CVREV1), "armed defect pin missing");
        // And the frozen pin does not carry this lane's re-aim tag.
        assert!(
            !rev.contains(&format!("Re-aim ({MARK}")),
            "frozen review pin carries this lane's re-aim tag"
        );
    }

    /// Records-only window: every file in LANE_FORK..LANE_HEAD is
    /// on the lane's sanctioned touch list; zero kernel/src bytes;
    /// the frozen review pin untouched; the review-doc delta is
    /// append-only; the ledger delta is exactly the one healed
    /// row; the audit-pin delta is confined to comment lines.
    #[test]
    fn corr_window_scope() {
        assert_ne!(
            LANE_HEAD, "PENDING-RECORDS-COMMIT",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            diff_names(LANE_FORK, &["kernel/src"]).is_empty(),
            "corr lane touched kernel/src production bytes"
        );
        assert!(
            diff_names(LANE_FORK, &[REV_PIN]).is_empty(),
            "lane window touched frozen surface {REV_PIN}"
        );
        // Whole-window name set is on the sanctioned list.
        let sanctioned = [
            LEDGER, AUDIT_PIN, TRACKER, LIB_RS, GITIGNORE, REVIEW_DOC, CORR_DOC, SIDECAR, SELF_RS,
        ];
        for f in diff_names(LANE_FORK, &["."]) {
            assert!(
                sanctioned.contains(&f.as_str()) || f.starts_with(&format!("{EVID_DIR}/")),
                "lane window touched unsanctioned file {f}"
            );
        }
        // The review doc delta is append-only.
        let rev = read_anchor(REVIEW_DOC);
        let old = git(&["show", &format!("{LANE_FORK}:{REVIEW_DOC}")]);
        assert!(rev.starts_with(&old), "review doc delta is not append-only");
        // The ledger delta is exactly the one healed row.
        let (removed, added) = window_lines(LEDGER);
        assert_eq!(
            (removed.len(), added.len()),
            (1, 1),
            "ledger delta beyond the one healed row"
        );
        for line in removed.iter().chain(added.iter()) {
            assert!(
                line.starts_with("| F-CV-REV-1 |"),
                "ledger delta touched an unrelated row: {line}"
            );
        }
        // The audit-pin delta: every removed/added line is a
        // comment line.
        let (removed, added) = window_lines(AUDIT_PIN);
        for line in removed.iter().chain(added.iter()) {
            assert!(
                line.trim_start().starts_with("//"),
                "audit pin delta touched a non-comment line: {line}"
            );
        }
        // TRACK-U and .gitignore deltas are append-only.
        let (removed, added) = window_lines(TRACKER);
        assert!(removed.is_empty(), "TRACK-U lost a line");
        for line in &added {
            assert!(
                line.starts_with(&format!("| {ROW} |")),
                "TRACK-U gained an unsanctioned line: {line}"
            );
        }
        let (removed, added) = window_lines(GITIGNORE);
        assert!(removed.is_empty(), ".gitignore lost a line");
        let gi = read_anchor(GITIGNORE);
        let block_start = line_idx(&gi, "# corr-cvrev: lane evidence");
        let gi_lines: Vec<&str> = gi.lines().collect();
        for line in &added {
            assert!(
                line.is_empty() || gi_lines[block_start - 1..].contains(&line.as_str()),
                ".gitignore gained outside the lane block: {line}"
            );
        }
        // The lib.rs delta: append-only -- every added line lives
        // inside the lane's MODS/ROWS admit seats or the END decl
        // block.
        let (removed, added) = window_lines(LIB_RS);
        assert!(removed.is_empty(), "lib.rs lost a line");
        for line in &added {
            assert!(
                line.contains("r_corr_cvrev")
                    || line.contains(&format!("| {ROW} |"))
                    || line.trim_start().starts_with("//")
                    || line.trim_start().starts_with("/*"),
                "lib.rs gained an unsanctioned line: {line}"
            );
        }
    }

    /// The ledger wants: the healed row carries this lane's
    /// assignee cell and the MERGED status; every other cell --
    /// the finding text and the Site cell -- stays byte-verbatim
    /// vs fork.
    #[test]
    fn ledger_wants() {
        let ledger = read_anchor(LEDGER);
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| F-CV-REV-1 |"))
            .expect("F-CV-REV-1 row missing");
        assert!(
            row.contains(&format!("| {MARK} | MERGED |")),
            "F-CV-REV-1 row not flipped: {row}"
        );
        // Finding text + Site cell verbatim vs fork; only the
        // assignee + status cells moved OPEN -> MERGED.
        let old = git(&["show", &format!("{LANE_FORK}:{LEDGER}")]);
        let o = old
            .lines()
            .find(|l| l.starts_with("| F-CV-REV-1 |"))
            .expect("fork F-CV-REV-1 row missing");
        let (op, osite, _oass, ostat) = tail4(o);
        let (np, nsite, _nass, _nstat) = tail4(row);
        assert_eq!(op, np, "F-CV-REV-1 id/sev/text prefix mutated");
        assert_eq!(osite, nsite, "F-CV-REV-1 Site cell mutated");
        assert_eq!(ostat, " OPEN ", "F-CV-REV-1 fork status drifted");
    }

    /// LIVE census cells: TRACK-U `| ` rows, `pub mod ` decls,
    /// defect-site occurrences across the suite, `dir_loc`
    /// kernel/src + kernel/src/arch -- all re-derived at the lane
    /// head (corr lanes author zero production bytes and zero
    /// defect pins). This file carries ZERO defect-site text by
    /// construction (the census needle is assembled), so `mine`
    /// is 0.
    #[test]
    fn live_census_cells() {
        let rows = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(
            rows, 1_307 /* Re-aim (lane8): 1_285 -> 1_307 */, /* Re-aim (corr-cvrev): 1_273 +1 own END row; Re-aim (integrator, PR #878 merge): +1 rev-audit-arch row; Re-aim (integrator, PR #869 merge): +1 rev-corr-cvrev END row; Re-aim (integrator, PR #870 merge): +1 w25-audit-platform END row; Re-aim (integrator, PR #871 merge): +1 rev-audit-virtio END row; Re-aim (integrator, PR #872 merge): +1 corr-w25-platform END row; Re-aim (integrator, PR #873 merge): +1 rev-audit-platform END row */
            "TRACK-U row census drifted"
        );
        let decls = read_anchor(LIB_RS)
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .count();
        assert_eq!(
            decls, 1_530 /* Re-aim (lane8): 1_499 -> 1_530 */, /* Re-aim (corr-cvrev): 1_487 +1 own END decl; Re-aim (integrator, PR #878 merge): +1 r_rev_audit_arch decl; Re-aim (integrator, PR #869 merge): +1 r_rev_corr_cvrev decl; Re-aim (integrator, PR #870 merge): +1 r_audit_platform decl; Re-aim (integrator, PR #871 merge): +1 r_rev_audit_virtio decl; Re-aim (integrator, PR #872 merge): +1 r_corr_w25_platform decl; Re-aim (integrator, PR #873 merge): +1 r_rev_audit_platform decl */
            "lib.rs decl census drifted"
        );
        let needle = ["fn ", "defect_"].concat();
        let mut sites = 0usize;
        for e in std::fs::read_dir(anchor_path("kernel/tests/r01a-host/src")).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x == "rs").unwrap_or(false) {
                sites += std::fs::read_to_string(&p)
                    .unwrap()
                    .matches(&needle)
                    .count();
            }
        }
        let mine = read_anchor(SELF_RS).matches(&needle).count();
        assert_eq!(mine, 0, "this pin must carry zero defect-site text");
        assert_eq!(
            sites,
            1_691 + mine, /* Re-aim (corr-cvrev): fork count, own pin adds 0; Re-aim (integrator, PR #878 merge): +1 defect_n_aar1; Re-aim (integrator, PR #870 merge): +5 r_audit_platform defect sites; Re-aim (integrator, PR #871 merge): +1 defect_n_avrev1; Re-aim (integrator, PR #873 merge): +1 defect_n_aprev1; Re-aim (integrator, PR #875 merge): +5 defect_arch* */
            "defect-site census drifted"
        );
        assert_eq!(dir_loc("kernel/src"), 176_005, "kernel/src dir_loc drifted"); /* Re-aim (integrator, PR #872 merge): +62 platform heals; Re-aim (integrator, PR #877 merge): +64 arch heals */
        assert_eq!(
            dir_loc("kernel/src/arch"),
            21_725, /* Re-aim (integrator, PR #877 merge): +64 arch heals */
            "kernel/src/arch dir_loc drifted"
        );
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS seat between
    /// r_corr2_echo_gate_defaults and r_corr_deep_audit,
    /// pair-adjacent ROWS after the rev-corr-virtio row, END decl
    /// + successor_admits hatch), corr doc + sidecar + evidence
    /// present, review-doc addendum in place, .gitignore
    /// negations, gate evidence files, and ASCII on every
    /// authored surface.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with(&format!("| {ROW} |")) || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, ROW);
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        // END-appended chronologically: the corr row lands after
        // the review lane's row.
        assert!(
            line_idx(&ledger, &format!("| {ROW} |")) > line_idx(&ledger, "| rev-corr-virtio |"),
            "corr row not END-appended after the review row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_cvrev;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_corr_cvrev;"), "corr decl absent");
        assert!(lib.contains("\"r_corr_cvrev\""), "MODS admit absent");
        assert!(lib.contains(&format!("\"| {ROW} |\"")), "ROWS admit absent");
        // Sorted MODS seat.
        let mine_idx = line_idx(&lib, "\"r_corr_cvrev\"");
        let prev = line_idx(&lib, "\"r_corr2_echo_gate_defaults\"");
        let next = line_idx(&lib, "\"r_corr_deep_audit\"");
        assert!(prev < mine_idx && mine_idx < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after the virtio review row.
        let rev_row_idx = line_idx(&lib, "\"| rev-corr-virtio |\"");
        let my_row = line_idx(&lib, &format!("\"| {ROW} |\""));
        assert_eq!(
            my_row,
            rev_row_idx + 1,
            "corr row not pair-adjacent to the review row"
        );
        // The review doc carries the append-only corrective
        // addendum marking the finding CLOSED.
        let rev = read_anchor(REVIEW_DOC);
        let mark = "## Corrective addendum (corr-cvrev)";
        assert!(rev.contains(mark), "addendum heading absent");
        let add = &rev[rev.find(mark).unwrap()..];
        for needle in ["F-CV-REV-1 | CLOSED", PIN_CVREV1] {
            assert!(add.contains(needle), "addendum missing {needle}");
        }
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(repo_root().join(EVID_DIR).is_dir(), "evidence dir missing");
        let corr = read_anchor(CORR_DOC);
        for needle in ["F-CV-REV-1", "CLOSED", "1_654", "Gates"] {
            assert!(corr.contains(needle), "corr doc missing {needle}");
        }
        // Gate logs land under kernel/logs/corr-cvrev/ -- the
        // .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-cvrev/suite.txt",
            "kernel/logs/corr-cvrev/rev-flip.txt",
            "kernel/logs/corr-cvrev/audit-suite.txt",
            "kernel/logs/corr-cvrev/abi-freeze.txt",
            "kernel/logs/corr-cvrev/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-cvrev/**/*.{log,txt}",
            "!kernel/logs/corr-cvrev/**/*.log",
            "!kernel/logs/corr-cvrev/**/*.txt",
            "!kernel/logs/solo-integration/corr-cvrev.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // Whole-file ASCII on every surface this lane authored;
        // the shared carriers (TRACKER/LIB/LEDGER/.gitignore)
        // carry pre-existing non-ASCII bytes -- line-level there.
        for path in [SELF_RS, CORR_DOC, AUDIT_PIN, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in ledger.lines().filter(|l| l.contains(ROW)) {
            assert!(line.is_ascii(), "non-ASCII corr line in TRACK-U");
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_cvrev") || l.contains(&format!("| {ROW} |")))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let findings = read_anchor(LEDGER);
        for line in findings
            .lines()
            .filter(|l| l.starts_with("| F-CV-REV-1 |") || l.contains(&format!("Re-aim ({MARK})")))
        {
            assert!(line.is_ascii(), "non-ASCII healed line in ledger");
        }
        let gitignore = read_anchor(GITIGNORE);
        for line in gitignore.lines().filter(|l| l.contains("corr-cvrev")) {
            assert!(line.is_ascii(), "non-ASCII corr line in .gitignore");
        }
    }
}
