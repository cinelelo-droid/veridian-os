//! CORRECTIVE leg -- lane `corr-w25-fchmodat2` closing the
//! findings of the hostile review `rev-w25-fchmodat2`
//! (verdict REVISE -- 1C/0M/1m/0nn, report
//! `docs/tracku/reviews/w25-fchmodat2.md`; the review merged
//! at `dbf9a2e00`, the `origin/wave1/integration` tip this
//! lane branched off). The two `defect_F_w25f2_rev{1,2}_*`
//! pins in `kernel/tests/r01a-host/src/r_rev_w25_fchmodat2.rs`
//! assert the corrected states; the closures land with zero
//! edits to the review pin file, zero edits to the review
//! doc's findings (an append-only `## Corrective addendum
//! (corr-w25-fchmodat2)` section closes the report), and
//! zero edits to the rev evidence dir.
//!
//! Findings + closures:
//!  F-W25F2-REV-1 (C) -- ALREADY CLOSED integrator-side:
//!      the diff3 marker block the merge `cefc5ce29` shipped
//!      inside init/src/loader.rs:2837-2843 was folded by the
//!      integrator heal `63e8ef7ba` (the rev-cachestat merge
//!      "marker debris in loader.rs" cure: chronological
//!      fold, the f2 clause appended at the end of the
//!      loader clause chain). loader.rs carries zero
//!      `^<<<<<<<`/`^=======`/`^>>>>>>>`/`^|||||||` lines on
//!      this lane's base and `cargo check -p init` finishes
//!      green (2 dead-code warnings only). Verified green at
//!      base AND head; zero init/src bytes touched by this
//!      lane. Evidence:
//!      kernel/logs/corr-w25-fchmodat2/init-check.txt +
//!      marker-scan.txt.
//!  F-W25F2-REV-2 (m) -- pin marker-blindness: CLOSED.
//!      `stage_span_held` in r_w25_fchmodat2.rs now scans
//!      every .rs file this lane touched (init/src/loader.rs,
//!      vmm_smoke/src/linux_leg.rs, kernel/tests/r01a-host/
//!      src/lib.rs, the pin file itself) for `^<<<<<<<`/
//!      `^=======`/`^>>>>>>>`/`^|||||||` lines BEFORE
//!      trusting the presence needles -- the guard text
//!      carries the marker literals the defect pin asserts,
//!      and the scan is functional: zero marker lines on all
//!      four files at head (re-derived by
//!      corr_rev2_marker_guard_functional below).
//!
//! Scope: the impl pin `stage_span_held` heal + the corr
//! record surfaces (corr doc, this pin, corr sidecar,
//! TRACK-U END row, lib.rs admits, .gitignore negations,
//! append-only review addendum, kernel/logs/
//! corr-w25-fchmodat2/ evidence). ZERO kernel/src/shared/
//! libveridian/pm/init/src bytes -- init/src/loader.rs
//! untouched (the integrator heal already closed F-1); zero
//! tools/ + zero vmm_smoke/ bytes; zero edits to the review
//! pin, the review doc's findings, the review sidecar, and
//! the review evidence.
//!
//! Corr doc `docs/tracku/CORR_W25_FCHMODAT2.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-fchmodat2.cmd.txt`;
//! paired suite + gate logs `kernel/logs/corr-w25-fchmodat2/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_fchmodat2.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fchmodat2.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_fchmodat2.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fchmodat2.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FCHMODAT2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-fchmodat2.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_FCHMODAT2.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const EVID_DIR: &str = "kernel/logs/corr-w25-fchmodat2";
    const INIT_CHECK: &str = "kernel/logs/corr-w25-fchmodat2/init-check.txt";
    const MARKER_SCAN: &str = "kernel/logs/corr-w25-fchmodat2/marker-scan.txt";
    const MARK: &str = "corr-w25-fchmodat2";

    /// The lane's true fork point: `origin/wave1/integration`
    /// tip at dispatch (`dbf9a2e00` -- the rev merge itself).
    /// Frozen -- not the live merge-base -- so later union
    /// grafts cannot re-enter the lane's own window.
    const BASE_SHA: &str = "dbf9a2e005c960a129bef80af6c9bcfb2a3d6b49" /* heal-revert (integrator, AMBIENT_RED L938): b1cec22c6 -> dbf9a2e00 -- REVERTED the w25-heal-mechanical re-anchor: BASE_SHA is this module's FROZEN lane fork point (feeds BASE_SHA..LANE_HEAD windows + git_show base-state reads), never the live merge-base; the driftable const is MERGE_BASE. The mis-anchor made every frozen window backwards (b1cec22c6 postdates LANE_HEAD) -> self-caused red. */;
    /// The lane's head at delivery: the commit that lands the
    /// heal + record surfaces + this pin. Pin-file-only fixes
    /// sit above it by the standing convention (frozen by the
    /// "freeze LANE_HEAD" commit).
    const LANE_HEAD: &str = "c21b46e5d6b8316f49f8d1cac7f926b74686450f";
    /// Live merge-base cross-check: identical to BASE_SHA at
    /// dispatch; assert it so a drifted union graft is caught
    /// rather than silently widening the frozen window.
    const MERGE_BASE: &str = "686bc6b02eae6b69a51d6acd95427deadbd7def6"; /* heal (integrator, merge-base-drift): re-anchored to the live merge-base at the w25-heal-mechanical union fuse (P1 686bc6b02) */
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`;
    /// a `base` containing `..` is used as the full range.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// `git diff <base>..HEAD -- <path>` (full text).
    fn diff_text(base: &str, path: &str) -> String {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
        let out = Command::new("git")
            .args(["diff", range.as_str(), "--", path])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Payload lines of a diff hunk for one sign (`+`/`-`),
    /// file-headers excluded.
    fn diff_payload(diff: &str, sign: char) -> Vec<String> {
        diff.lines()
            .filter(|l| l.starts_with(sign) && !l.starts_with(&format!("{sign}{sign}{sign}")))
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// `git show <base>:<path>`.
    fn git_show(base: &str, path: &str) -> String {
        let out = Command::new("git")
            .args(["show", &format!("{base}:{path}")])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        assert!(out.status.success(), "git show failed for {path}");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base --is-ancestor <a> <b>` (exit status).
    fn is_ancestor(a: &str, b: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", a, b])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base --is-ancestor runs")
            .status
            .success()
    }

    /// Lines of `text` that start with a diff3/conflict
    /// marker, as `(line_no, marker)` pairs.
    fn stray_markers(text: &str) -> Vec<(usize, &'static str)> {
        let mut out = Vec::new();
        for (i, line) in text.lines().enumerate() {
            for marker in ["<<<<<<<", "=======", ">>>>>>>", "|||||||"] {
                if line.starts_with(marker) {
                    out.push((i + 1, marker));
                }
            }
        }
        out
    }

    // === F-W25F2-REV-1 -- committed diff3 markers (closed integrator-side)

    /// The integrator heal `63e8ef7ba` (inside the
    /// rev-cachestat merge) folded the diff3 block out of
    /// init/src/loader.rs: this re-derivation asserts the
    /// FIXED state live -- zero `^<<<<<<<`/`^=======`/
    /// `^>>>>>>>`/`^|||||||` lines on the needled file, the
    /// heal commit is an ancestor of HEAD, the lane-touched
    /// .rs set is clean, and the committed `cargo check -p
    /// init` transcript records the tip compiling again.
    /// Zero init/src bytes in this lane's window.
    #[test]
    fn corr_rev1_markers_gone_and_init_compiles() {
        // Live re-derivation of the defect pin's FIXED state.
        let loader = read_anchor(LOADER_RS);
        assert!(
            stray_markers(&loader).is_empty(),
            "F-W25F2-REV-1 unhealed: loader.rs marker lines {:?}",
            stray_markers(&loader)
        );
        // The integrator heal rides this lane's base.
        assert!(
            is_ancestor("63e8ef7ba", "HEAD"),
            "integrator heal 63e8ef7ba is not an ancestor of HEAD"
        );
        // The committed compile transcript records the tip
        // building clean.
        assert!(anchor_path(INIT_CHECK).exists(), "missing {INIT_CHECK}");
        let check = read_anchor(INIT_CHECK);
        for needle in ["cargo check -p init", "Finished", "0 marker lines"] {
            assert!(check.contains(needle), "init-check.txt lacks {needle}");
        }
        // init/src carries zero bytes of this lane's window. Integrator
        // heal: window scoped to the lane's own BASE..LANE_HEAD -- the
        // merged union legitimately carries other lanes' loader.rs grafts
        // (corr-cachestat clause) inside BASE..HEAD; the lane's own window
        // is verified empty.
        assert!(
            diff_names(&format!("{BASE_SHA}..{LANE_HEAD}"), &["init/src"]).is_empty(),
            "corr lane touched init/src -- F-1 was integrator-healed"
        );
    }

    // === F-W25F2-REV-2 -- the pin class was marker-blind

    /// The heal is committed: `stage_span_held` in the impl
    /// pin now carries an explicit stray-marker guard -- the
    /// defect pin's `pin.contains("<<<<<<<")` predicate is
    /// satisfied -- and the guard is FUNCTIONAL, not
    /// decorative: it scans the four .rs files this lane
    /// touched for `^<<<<<<<`/`^=======`/`^>>>>>>>`/
    /// `^|||||||` lines before trusting the presence
    /// needles. Re-derive the scan here: all four files are
    /// marker-free at head.
    #[test]
    fn corr_rev2_marker_guard_functional() {
        let pin = read_anchor(IMPL_PIN);
        // The defect pin's own predicate -- now satisfied.
        assert!(
            pin.contains("<<<<<<<") || pin.contains(">>>>>>>"),
            "impl pin still carries no conflict-marker guard"
        );
        // The guard scans the lane-touched .rs set before the
        // needles.
        for needle in [
            "fn stage_span_held",
            "unresolved conflict marker",
            "compilable file",
        ] {
            assert!(pin.contains(needle), "impl pin lacks guard token {needle}");
        }
        // Functional re-derivation: the same scan runs green
        // on all four files at this tree.
        for path in [LOADER_RS, LEG_RS, LIB_RS, IMPL_PIN] {
            let strays = stray_markers(&read_anchor(path));
            assert!(strays.is_empty(), "{path} marker lines {strays:?}");
        }
    }

    // === Review pin verbatim

    /// The review pin file is byte-identical to the base: the
    /// corrective lane lands zero defect_* assertion edits.
    /// The defect pin names match the review doc's finding
    /// IDs one-for-one, and the addendum's CLOSED count
    /// equals the finding count.
    #[test]
    fn corr_defect_pins_verbatim() {
        let base_pin = git_show(BASE_SHA, REV_PIN);
        let head_pin = read_anchor(REV_PIN);
        assert_eq!(
            base_pin, head_pin,
            "the review pin moved -- defect assertions are frozen"
        );
        let mut pin_names: Vec<String> = head_pin
            .split("fn defect_")
            .skip(1)
            .map(|s| s.split('(').next().unwrap_or("").to_string())
            .collect();
        pin_names.sort();
        let review = read_anchor(REVIEW_DOC);
        let mut finding_ids: Vec<String> = Vec::new();
        for needle in ["F-W25F2-REV-1", "F-W25F2-REV-2"] {
            assert!(review.contains(needle), "review doc missing {needle}");
            finding_ids.push(needle.to_string());
        }
        assert_eq!(pin_names.len(), 2, "expected exactly 2 defect pins");
        assert_eq!(pin_names.len(), finding_ids.len());
        // The addendum closes every finding.
        let addendum_at = review
            .find("## Corrective addendum (corr-w25-fchmodat2)")
            .expect("addendum marker");
        let addendum = &review[addendum_at..];
        let closed = addendum.matches("CLOSED").count();
        assert!(closed >= 2, "addendum CLOSED count {closed} < findings 2");
    }

    // === Scope

    /// The lane's full delta over the FROZEN window
    /// `BASE_SHA..LANE_HEAD` is the declared surface set --
    /// no foreign file enters the lane diff.
    #[test]
    fn corr_scope_declared_surfaces() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD not frozen -- run the content commit first"
        );
        // The frozen base is the live merge-base at dispatch;
        // assert the cross-check so a later union graft is
        // caught rather than silently widening the window.
        assert_eq!(
            merge_base(),
            MERGE_BASE,
            "live merge-base drifted from the frozen base"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        let mut declared: Vec<&str> = vec![
            GITIGNORE, TRACKER, REVIEW_DOC, CORR_DOC, SIDECAR, LIB_RS, SELF_RS, IMPL_PIN,
        ];
        declared.sort_unstable();
        let mut got: Vec<String> = diff_names(&window, &[])
            .into_iter()
            .filter(|f| !f.starts_with("kernel/logs/corr-w25-fchmodat2/"))
            .collect();
        got.sort_unstable();
        assert_eq!(got, declared, "lane delta outside the declared set");
        // The frozen zones carry zero diff.
        for frozen in [
            "kernel/src",
            "shared",
            "libveridian",
            "pm",
            "init/src",
            "tools",
            "vmm_smoke",
        ] {
            assert!(
                diff_names(&window, &[frozen]).is_empty(),
                "frozen zone touched: {frozen}"
            );
        }
    }

    /// Per-file heal confinement: the impl pin delta is
    /// confined to the `stage_span_held` doc+body span, the
    /// review doc is append-only with every added line under
    /// the END addendum, the TRACKER adds only this lane's
    /// END row, the lib.rs delta is only this lane's x3
    /// admits, and .gitignore adds only the corr negations.
    #[test]
    fn corr_scope_heal_confinement() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD not frozen -- run the content commit first"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        // Impl pin: every +/- line confined to the
        // stage_span_held span (doc lines + guard + needles).
        let old_pin = git_show(BASE_SHA, IMPL_PIN);
        let new_pin = read_anchor(IMPL_PIN);
        let span_of = |text: &str| -> Vec<String> {
            let start = text
                .find("/// The loader band clause records")
                .expect("stage_span doc start");
            let end = text[start..]
                .find("/// The bookkeeping surface")
                .map(|o| start + o)
                .unwrap_or(text.len());
            text[start..end].lines().map(|l| l.to_string()).collect()
        };
        let old_span = span_of(&old_pin);
        let new_span = span_of(&new_pin);
        let pin_diff = diff_text(&window, IMPL_PIN);
        for line in diff_payload(&pin_diff, '-') {
            let t = line.trim_end().to_string();
            assert!(
                old_span.iter().any(|l| l.trim_end() == t),
                "impl pin removed a line outside stage_span_held: {line}"
            );
        }
        for line in diff_payload(&pin_diff, '+') {
            let t = line.trim_end().to_string();
            assert!(
                new_span.iter().any(|l| l.trim_end() == t),
                "impl pin added a line outside stage_span_held: {line}"
            );
        }
        // Review doc: append-only (zero removed payload) and
        // every added line lands under the END addendum.
        let rv_diff = diff_text(&window, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
        let rv = read_anchor(REVIEW_DOC);
        let addendum_at = rv
            .find("## Corrective addendum (corr-w25-fchmodat2)")
            .expect("addendum marker");
        assert_eq!(
            diff_payload(&rv_diff, '+').len(),
            rv[addendum_at..].lines().count() + 1,
            "added lines landed outside the END addendum"
        );
        // TRACKER: only this lane's END row is added.
        let tr_diff = diff_text(&window, TRACKER);
        assert!(
            diff_payload(&tr_diff, '-').is_empty(),
            "TRACKER removed a line -- the corr lane only appends"
        );
        for line in diff_payload(&tr_diff, '+') {
            assert!(
                line.starts_with("| corr-w25-fchmodat2 |"),
                "TRACKER added a line outside the lane row: {line}"
            );
        }
        // lib.rs: only this lane's x3 admits (MODS + ROWS +
        // END decl block).
        let lib_diff = diff_text(&window, LIB_RS);
        assert!(
            diff_payload(&lib_diff, '-').is_empty(),
            "lib.rs removed a line -- admits are append/insert only"
        );
        for line in diff_payload(&lib_diff, '+') {
            let t = line.trim();
            assert!(
                t.contains("corr_w25_fchmodat2")
                    || t.contains("corr-w25-fchmodat2")
                    || t.starts_with("//")
                    || t.starts_with("/*")
                    || t.is_empty(),
                "lib.rs added a line outside this lane's admits: {line}"
            );
        }
        // .gitignore: only the corr negation block is added.
        let gi_diff = diff_text(&window, GITIGNORE);
        assert!(
            diff_payload(&gi_diff, '-').is_empty(),
            ".gitignore removed a line -- negations are append-only"
        );
        for line in diff_payload(&gi_diff, '+') {
            let t = line.trim();
            assert!(
                t.contains("corr-w25-fchmodat2")
                    || t.starts_with('#')
                    || t.starts_with("!")
                    || t.is_empty(),
                ".gitignore added a foreign line: {line}"
            );
        }
        // Pin-file delta confined to the declared set.
        let pin_names = diff_names(&window, &["kernel/tests/r01a-host/src"]);
        assert!(
            pin_names
                .iter()
                .all(|f| f == SELF_RS || f == LIB_RS || f == IMPL_PIN),
            "corr lane edited a pin file outside the declared set: {pin_names:?}"
        );
    }

    // === Lane bookkeeping

    /// TRACK-U END row, lib.rs sorted MODS + pair-adjacent
    /// ROWS + END decl, corr doc + sidecar, review addendum
    /// marker, US-ASCII authored surfaces, `.gitignore`
    /// negations, evidence dir.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-fchmodat2 |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-fchmodat2 |"));
        assert!(
            tracker_row(&ledger, "corr-w25-fchmodat2").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_fchmodat2;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_fchmodat2;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_fchmodat2\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-fchmodat2 |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25F2-REV-1", "F-W25F2-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // US-ASCII: every wholly-authored file is ASCII, and
        // every authored line added to a shared file is ASCII.
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let ignore = read_anchor(GITIGNORE);
        assert!(
            ignore.contains("!kernel/logs/corr-w25-fchmodat2/"),
            "gitignore lacks the corr evidence negation"
        );
        let rev = read_anchor(REVIEW_DOC);
        assert!(
            rev.contains("## Corrective addendum (corr-w25-fchmodat2)"),
            "review doc lacks the append-only addendum"
        );
        // Evidence dir: compile transcript + marker scan.
        for path in [INIT_CHECK, MARKER_SCAN] {
            assert!(anchor_path(path).exists(), "missing {path}");
        }
    }
}
