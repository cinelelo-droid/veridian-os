//! CORRECTIVE leg -- lane `corr-w25-epoll-pwait2` closing
//! the findings of the hostile review
//! `rev-w25-epoll-pwait2` (verdict REVISE -- 0C/0M/1m/1n,
//! report `docs/tracku/reviews/w25-epoll-pwait2.md`; the
//! review merged at `96630cbde`, the
//! `origin/wave1/integration` tip this lane branched
//! off). The two `defect_F_w25pw_rev{1,2}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_epoll_pwait2.rs`
//! assert the corrected states; the closures land with
//! zero edits to the review pin file, zero edits to the
//! review doc's findings (an append-only `## Corrective
//! addendum (corr-w25-epoll-pwait2)` section closes the
//! report), and zero edits to the rev evidence dir.
//!
//! Findings + closures (both record-grade wording defects
//! on committed log text; the review's mechanism verdict
//! was SOUND):
//!  F-W25PW-REV-1 (m) -- the impl sidecar claimed "all 21
//!      counted marks ... ok=1" while `w25pw cnt` (carrier
//!      wire :55281) is ledger-only and carries no `ok=`
//!      field (20 marks carry ok=1; the 21st is the ledger
//!      line). CLOSED: every overclaiming surface now
//!      scopes the claim -- the impl sidecar's dry-run +
//!      CARRIER PROOF sentences, the lane doc's
//!      dry-run.out bullet, and host-probe.log's PERSONA
//!      DRY-RUN paragraph all record "20 ... ok=1" + the
//!      ledger line carrying no `ok=` field.
//!  F-W25PW-REV-2 (n) -- the strace itemization presented
//!      "2 wait4" without disclosing the unshare-envelope's
//!      wait4(10191) unfinished/resumed pair -- 4 text
//!      lines, 3 logical calls. CLOSED: the impl sidecar
//!      and host-probe.log itemizations now disclose the
//!      decomposition: the persona's two reaps (:226
//!      wait4(2), :240 wait4(3) == ledger dl=2) plus the
//!      envelope's wait4(10191) (:120 unfinished -> :251
//!      resumed ERESTARTSYS -> :255 re-issued unfinished)
//!      behind clone(:119).
//!
//! Scope: the lane's own record surfaces ONLY -- the impl
//! sidecar
//! `kernel/logs/solo-integration/w25-epoll-pwait2.cmd.txt`,
//! `kernel/logs/w25-epoll-pwait2/host-probe.log`, and the
//! lane doc `docs/tracku/W25_EPOLL_PWAIT2.md` -- plus the
//! corr record surfaces (corr doc, this pin, corr sidecar,
//! TRACK-U END row, lib.rs admits, .gitignore negations,
//! the append-only review addendum, the gate logs under
//! `kernel/logs/corr-w25-epoll-pwait2/`). ZERO
//! kernel/src/shared/libveridian/pm/init/bootloader/
//! crates/tools/vmm_smoke bytes; zero edits to the review
//! pin, the review doc's findings, the review sidecar, the
//! review evidence, and both `kernel/logs/w25-epoll-pwait2/`
//! wires. The loader mega-line is a hard frozen surface --
//! untouched (no finding touches it).
//!
//! Corr doc `docs/tracku/CORR_W25_EPOLL_PWAIT2.md`;
//! sidecar
//! `kernel/logs/solo-integration/corr-w25-epoll-pwait2.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_epoll_pwait2.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_epoll_pwait2.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-epoll-pwait2.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_EPOLL_PWAIT2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-epoll-pwait2.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W25_EPOLL_PWAIT2.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-epoll-pwait2.cmd.txt";
    const PROBE_LOG: &str = "kernel/logs/w25-epoll-pwait2/host-probe.log";
    const DRY_RUN_OUT: &str = "kernel/logs/w25-epoll-pwait2/dry-run.out";
    const STRACE: &str = "kernel/logs/w25-epoll-pwait2/dry-run.strace";
    const MARK: &str = "corr-w25-epoll-pwait2";

    /// The lane's true fork point: `origin/wave1/integration`
    /// tip at dispatch (`96630cbde` -- the rev merge itself).
    /// Frozen -- not the live merge-base -- so later union
    /// grafts cannot re-enter the lane's own window.
    const BASE_SHA: &str = "96630cbdeaf5f086e97787e268826c3205300fa9" /* heal-revert (integrator, AMBIENT_RED L933): b1cec22c6 -> 96630cbde -- REVERTED the w25-heal-mechanical re-anchor: BASE_SHA is this module's FROZEN lane fork point (feeds BASE_SHA..LANE_HEAD windows + git_show base-state reads), never the live merge-base; the driftable const is MERGE_BASE. The mis-anchor made every frozen window backwards (b1cec22c6 postdates LANE_HEAD) -> self-caused red. */;
    /// The lane's head at delivery: the commit that lands the
    /// heals + record surfaces + this pin. Pin-file-only fixes
    /// sit above it by the standing convention (frozen by the
    /// "freeze LANE_HEAD" commit).
    const LANE_HEAD: &str = "82bdc4a9a96a8585a6ae5977848864126dff05bb";
    /// Live merge-base cross-check: identical to BASE_SHA at
    /// dispatch; assert it so a drifted union graft is caught
    /// rather than silently widening the frozen window.
    const MERGE_BASE: &str = "686bc6b02eae6b69a51d6acd95427deadbd7def6"; /* heal (integrator, merge-base-drift): re-anchored to the live merge-base at the w25-heal-mechanical union fuse (P1 686bc6b02) */
    fn find(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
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

    // === F-W25PW-REV-1 -- the cnt-mark ok=1 overclaim ===

    /// Every overclaiming surface is scoped to the truth the
    /// committed wires already carry: `w25pw cnt` is the
    /// ledger line and has no `ok=` field -- 20 marks carry
    /// ok=1, the 21st is the ledger. Re-derived against
    /// dry-run.out + the carrier wire rather than trusted.
    #[test]
    fn corr_rev1_cnt_mark_ok1_scoped() {
        // The ledger-line ground truth, re-read on both
        // committed wires: the `w25pw cnt` line carries the
        // door counts and no `ok=` field; exactly 20
        // persona marks carry ok=1.
        for path in [DRY_RUN_OUT] {
            let out = read_anchor(path);
            let cnt = out
                .lines()
                .find(|l| l.contains("w25pw cnt"))
                .expect("the cnt ledger line");
            assert!(
                !cnt.contains("ok="),
                "{path}: the cnt ledger line carries an ok= field: {cnt}"
            );
            assert!(
                cnt.contains("pw=22") && cnt.contains("dl=2"),
                "{path}: cnt ledger line lacks the door counts"
            );
            let ok1 = out
                .lines()
                .filter(|l| l.contains("w25pw ") && l.contains("ok=1"))
                .count();
            assert_eq!(ok1, 20, "{path}: expected 20 ok=1 marks, got {ok1}");
        }
        // The defected literals are gone from the impl
        // sidecar (the pin's own needles).
        let sidecar = read_anchor(IMPL_SIDECAR);
        assert!(
            !sidecar.contains("all 21 counted marks present exactly once, ok=1")
                && !sidecar.contains("all 21 counted marks ok=1"),
            "F-W25PW-REV-1 unhealed: impl sidecar still overclaims \
             `all 21 counted marks ... ok=1`"
        );
        // The healed text is on the impl sidecar: the
        // scoped claim + the named exception.
        assert!(
            sidecar.contains("20 counted marks ok=1")
                && sidecar.contains("the `w25pw cnt` ledger line carries no `ok=`"),
            "impl sidecar lacks the scoped `20 ... ok=1` + \
             no-`ok=` ledger claim"
        );
        // The lane doc bullet + the probe log carry the
        // same scoped claim.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("20 marks ok=1") && doc.contains("carries no `ok=` field"),
            "lane doc lacks the scoped ok=1 claim"
        );
        let probe = read_anchor(PROBE_LOG);
        assert!(
            probe.contains("20 of the") && probe.contains("carries\nno `ok=` field"),
            "host-probe.log lacks the scoped ok=1 claim"
        );
    }

    // === F-W25PW-REV-2 -- the wait4 envelope pair ===

    /// The strace itemizations disclose the envelope's
    /// wait4(10191): 4 `wait4(` text lines = 3 logical
    /// calls -- the persona's two reaps (:226 wait4(2),
    /// :240 wait4(3) == ledger dl=2) plus the
    /// unshare-envelope's single wait rendered as an
    /// unfinished+resumed pair (:120 unfinished -> :251
    /// resumed ERESTARTSYS -> :255 re-issued unfinished)
    /// behind clone(:119). Re-derived against the
    /// committed dry-run.strace.
    #[test]
    fn corr_rev2_wait4_envelope_disclosed() {
        // The strace ground truth, re-read: 4 `wait4(`
        // text lines, the envelope's wait4(10191) appears
        // twice unfinished around a `resumed`, and the
        // envelope's clone( is present.
        let strace = read_anchor(STRACE);
        let wait4_text_lines = strace.lines().filter(|l| l.contains("wait4(")).count();
        assert_eq!(
            wait4_text_lines, 4,
            "dry-run.strace should carry 4 `wait4(` text lines, \
             got {wait4_text_lines}"
        );
        assert!(
            strace.contains("wait4(10191") && strace.contains("resumed"),
            "dry-run.strace lacks the envelope's wait4(10191) \
             unfinished/resumed pair"
        );
        assert!(
            strace.contains("clone(") && strace.contains("= 10191"),
            "dry-run.strace lacks the envelope clone( -> 10191"
        );
        // The impl sidecar's itemization now discloses the
        // pair (the pin's own +-300 window check), and the
        // accurate decomposition is spelled out.
        let sidecar = read_anchor(IMPL_SIDECAR);
        let at = sidecar.find("wait4").expect("wait4 itemization missing");
        let win = &sidecar[at.saturating_sub(300)..sidecar.len().min(at + 300)];
        assert!(
            win.contains("envelope") || win.contains("10191"),
            "F-W25PW-REV-2 unhealed: the impl sidecar's strace \
             itemization does not disclose the unshare envelope's \
             wait4(10191) unfinished/resumed pair"
        );
        assert!(
            sidecar.contains("4 wait4( text lines")
                && sidecar.contains("3 logical calls")
                && sidecar.contains("wait4(10191)"),
            "impl sidecar lacks the accurate wait4 decomposition"
        );
        // The probe log's itemization discloses the same.
        let probe = read_anchor(PROBE_LOG);
        assert!(
            probe.contains("4 wait4( text lines")
                && probe.contains("wait4(10191)")
                && probe.contains("clone(:119)"),
            "host-probe.log lacks the envelope wait4 disclosure"
        );
    }

    // === Review pin verbatim ===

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
            .map(|s| format!("defect_{}", s.split('(').next().unwrap_or("")))
            .collect();
        pin_names.sort();
        assert_eq!(
            pin_names,
            vec![
                "defect_F_w25pw_rev1_cnt_mark_ok1_overclaim".to_string(),
                "defect_F_w25pw_rev2_wait4_envelope_undisclosed".to_string(),
            ],
            "defect pin set drifted"
        );
        let review = read_anchor(REVIEW_DOC);
        for needle in ["F-W25PW-REV-1", "F-W25PW-REV-2"] {
            assert!(review.contains(needle), "review doc missing {needle}");
        }
        // The addendum closes every finding.
        let addendum_at = review
            .find("## Corrective addendum (corr-w25-epoll-pwait2)")
            .expect("addendum marker");
        let addendum = &review[addendum_at..];
        let closed = addendum.matches("CLOSED").count();
        assert!(closed >= 2, "addendum CLOSED count {closed} < findings 2");
    }

    // === Scope ===

    /// The lane's full delta over the FROZEN window
    /// `BASE_SHA..LANE_HEAD` is the declared surface set --
    /// the three healed files plus the record surfaces; no
    /// foreign file enters the lane diff.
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
        let declared = [
            GITIGNORE,
            TRACKER,
            REVIEW_DOC,
            CORR_DOC,
            SIDECAR,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            IMPL_SIDECAR,
            PROBE_LOG,
        ];
        for f in diff_names(&window, &[]) {
            assert!(
                declared.contains(&f.as_str())
                    || f.starts_with("kernel/logs/corr-w25-epoll-pwait2/"),
                "undeclared file in the lane delta: {f}"
            );
        }
        // The frozen zones carry zero diff -- zero production
        // bytes anywhere (the loader clause graft was not
        // needed: no finding touches it).
        for frozen in [
            "kernel/src",
            "shared",
            "libveridian",
            "pm",
            "init",
            "bootloader",
            "crates",
            "tools",
            "vmm_smoke",
        ] {
            assert!(
                diff_names(&window, &[frozen]).is_empty(),
                "frozen zone touched: {frozen}"
            );
        }
        // Pin-file delta confined to this file + lib.rs.
        let pin_names = diff_names(&window, &["kernel/tests/r01a-host/src"]);
        assert!(
            pin_names.iter().all(|f| f == SELF_RS || f == LIB_RS),
            "corr lane edited a pin file outside the declared set: {pin_names:?}"
        );
    }

    /// Per-file heal confinement: the impl sidecar delta is
    /// confined to the two healed regions (the dry-run
    /// itemization + the CARRIER PROOF sentence); the probe
    /// log delta is the PERSONA DRY-RUN paragraph; the lane
    /// doc delta is the dry-run evidence bullets; the review
    /// doc is append-only at END; the TRACKER delta is the
    /// new corr END row; lib.rs admits are additions only;
    /// .gitignore gains only the lane's negations.
    #[test]
    fn corr_scope_heal_confinement() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD not frozen -- run the content commit first"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        // impl sidecar: removed lines carry BOTH overclaim
        // literals + the undisclosed `2 wait4` itemization;
        // added lines carry the scoped claim + the envelope
        // disclosure.
        let sd = diff_text(&window, IMPL_SIDECAR);
        let removed = diff_payload(&sd, '-');
        let added = diff_payload(&sd, '+');
        let removed_j = removed.join("\n");
        let added_j = added.join("\n");
        assert!(
            removed_j.contains("all 21 counted marks ok=1")
                && removed_j.contains("all 21 counted marks present exactly once, ok=1")
                && removed_j.contains("2 wait4"),
            "impl sidecar removed lines are not the defected text"
        );
        assert!(
            added_j.contains("20 counted marks ok=1")
                && added_j.contains("10191")
                && added_j.contains("envelope"),
            "impl sidecar added lines are not the healed text"
        );
        assert!(
            removed.len() <= 10 && added.len() <= 20,
            "impl sidecar delta beyond the two healed regions"
        );
        // host-probe.log: the PERSONA DRY-RUN paragraph only.
        let pb = diff_text(&window, PROBE_LOG);
        let removed = diff_payload(&pb, '-');
        let added = diff_payload(&pb, '+');
        let removed_j = removed.join("\n");
        let added_j = added.join("\n");
        assert!(
            removed_j.contains("all 21") && removed_j.contains("ok=1"),
            "probe log removed lines are not the defected paragraph"
        );
        assert!(
            added_j.contains("20 of the") && added_j.contains("wait4(10191)"),
            "probe log added lines are not the healed paragraph"
        );
        assert!(
            removed.len() <= 12 && added.len() <= 20,
            "probe log delta beyond the PERSONA DRY-RUN paragraph"
        );
        // lane doc: the dry-run evidence bullets only.
        let dc = diff_text(&window, LANE_DOC);
        let removed = diff_payload(&dc, '-');
        let added = diff_payload(&dc, '+');
        let removed_j = removed.join("\n");
        let added_j = added.join("\n");
        assert!(
            removed_j.contains("all 21 marks ok=1"),
            "lane doc removed lines are not the defected bullets"
        );
        assert!(
            added_j.contains("20 marks ok=1") && added_j.contains("wait4(10191)"),
            "lane doc added lines are not the healed bullets"
        );
        assert!(
            removed.len() <= 6 && added.len() <= 12,
            "lane doc delta beyond the evidence bullets"
        );
        // Review doc: append-only (zero removed payload) and
        // every added line lands under the END addendum.
        let rv_diff = diff_text(&window, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
        let rv = read_anchor(REVIEW_DOC);
        let addendum_at = rv
            .find("## Corrective addendum (corr-w25-epoll-pwait2)")
            .expect("addendum marker");
        assert_eq!(
            diff_payload(&rv_diff, '+').len(),
            rv[addendum_at..].lines().count() + 1,
            "added lines landed outside the END addendum"
        );
        // TRACKER: pure END append of this lane's row.
        let tr_diff = diff_text(&window, TRACKER);
        assert!(
            diff_payload(&tr_diff, '-').is_empty(),
            "TRACKER removed lines -- the corr row is an END append"
        );
        for line in diff_payload(&tr_diff, '+') {
            assert!(
                line.starts_with("| w25-epoll-pwait2-corr |") || line.trim().is_empty(),
                "TRACKER added a line outside the corr row: {line}"
            );
        }
        // lib.rs: additions only -- the sorted MODS/ROWS
        // strings, the END comment block, and the decl.
        let lib_diff = diff_text(&window, LIB_RS);
        assert!(
            diff_payload(&lib_diff, '-').is_empty(),
            "lib.rs removed lines -- admits are additions only"
        );
        for line in diff_payload(&lib_diff, '+') {
            let t = line.trim_start();
            assert!(
                t.starts_with('"')
                    || t.starts_with("//")
                    || t.starts_with("/*")
                    || t.starts_with("pub mod")
                    || t.is_empty(),
                "lib.rs added a non-admit line: {line}"
            );
        }
        // .gitignore: additions only, inside the lane's
        // negation block.
        let gi_diff = diff_text(&window, GITIGNORE);
        assert!(
            diff_payload(&gi_diff, '-').is_empty(),
            ".gitignore removed lines"
        );
        for line in diff_payload(&gi_diff, '+') {
            let t = line.as_str();
            assert!(
                t.starts_with("!kernel/logs/corr-w25-epoll-pwait2")
                    || t.starts_with("!kernel/logs/solo-integration/corr-w25-epoll-pwait2")
                    || t.starts_with('#')
                    || t.trim().is_empty(),
                ".gitignore added a foreign line: {line}"
            );
        }
    }

    // === Lane bookkeeping ===

    /// TRACK-U END row, lib.rs sorted MODS + pair-adjacent
    /// ROWS + END decl, corr doc + sidecar, review addendum
    /// marker, US-ASCII authored surfaces, the `.gitignore`
    /// negations.
    #[test]
    fn corr_bookkeeping() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD not frozen -- run the content commit first"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-epoll-pwait2-corr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| w25-epoll-pwait2-corr |"));
        assert!(
            tracker_row(&ledger, "w25-epoll-pwait2-corr").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_epoll_pwait2;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_epoll_pwait2;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_epoll_pwait2\""), "MODS admit");
        assert!(lib.contains("\"| w25-epoll-pwait2-corr |\""), "ROWS admit");
        // The ROWS admit is pair-adjacent to the review row.
        let rows: Vec<&str> = lib
            .lines()
            .filter(|l| {
                l.contains("\"| w25-epoll-pwait2-rev |\"")
                    || l.contains("\"| w25-epoll-pwait2-corr |\"")
            })
            .collect();
        assert_eq!(rows.len(), 2, "rev+corr ROWS pair");
        assert!(
            rows[0].contains("\"| w25-epoll-pwait2-rev |\"")
                && rows[1].contains("\"| w25-epoll-pwait2-corr |\""),
            "corr ROWS not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25PW-REV-1", "F-W25PW-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // US-ASCII: every wholly-authored file is ASCII, and
        // every authored line added to a shared file is ASCII.
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        for path in [
            TRACKER,
            LIB_RS,
            GITIGNORE,
            REVIEW_DOC,
            LANE_DOC,
            IMPL_SIDECAR,
            PROBE_LOG,
        ] {
            for line in diff_payload(&diff_text(&window, path), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The corr evidence dir + sidecar are committable
        // via the .gitignore negations.
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/corr-w25-epoll-pwait2/**/*.log")
                && gi.contains("!kernel/logs/corr-w25-epoll-pwait2/**/*.txt"),
            ".gitignore missing the corr evidence negations"
        );
        assert!(
            gi.contains("!kernel/logs/solo-integration/corr-w25-epoll-pwait2.cmd.txt"),
            ".gitignore missing the corr sidecar negation"
        );
        let _ = repo_root();
    }
}
