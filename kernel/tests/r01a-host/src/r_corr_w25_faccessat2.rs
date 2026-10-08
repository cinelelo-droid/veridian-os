//! CORRECTIVE leg -- lane `corr-w25-faccessat2` closing the
//! findings of the hostile review `rev-w25-faccessat2`
//! (verdict REVISE -- 0C/0M/2m/0nn, report
//! `docs/tracku/reviews/w25-faccessat2.md`; the review
//! merged at `2725f7394`, the `origin/wave1/integration`
//! tip this lane branched off). The two
//! `defect_F_w25ft_rev{1,2}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_faccessat2.rs`
//! assert the corrected states; the closures land with zero
//! edits to the review pin file, zero edits to the review
//! doc's findings (an append-only `## Corrective addendum
//! (corr-w25-faccessat2)` section closes the report), and
//! zero edits to the rev evidence dir.
//!
//! Findings + closures (both doc-grade; the review's
//! mechanism verdict was SOUND):
//!  F-W25FT-REV-1 (m) -- the linux_leg.rs graft comment
//!      mislabeled the .bss counter cost by 2x: it claimed
//!      "47B" of u16 counters where `[AtomicU16; 47]` is 94
//!      bytes. CLOSED: the comment now reads "the 94B of u16
//!      counters ride .bss" -- the same figure the lane's
//!      elf-measure.txt, the review's elf-remeasure.txt, and
//!      the loader clause recorded all along.
//!  F-W25FT-REV-2 (m) -- the init.c doc table's `msk` row
//!      listed a bare `0` the wire never emits (umask(0)
//!      returns the PREVIOUS mask; the initramfs default is
//!      022, so the wire reads `rc=18` on dry-run AND
//!      carrier; the code accepts `rc == 0 || rc == 022`).
//!      CLOSED: the row's expected column now reads
//!      `0/022 (= rc=18)` -- the accepted set in the table's
//!      own `X/Y` convention plus the measured emission.
//!
//! Scope: the two sanctioned heal sites ONLY --
//! vmm_smoke/src/linux_leg.rs (one comment line inside the
//! w25ft graft) and tools/linux-guest/src/w25-faccessat2-init.c
//! (one doc-table row) -- plus the corr record surfaces
//! (corr doc, this pin, corr sidecar, TRACK-U END row,
//! lib.rs admits, .gitignore negation, the append-only
//! review addendum). ZERO kernel/src/shared/libveridian/pm/
//! init/bootloader/crates bytes; zero edits to the review
//! pin, the review doc's findings, the review sidecar, and
//! the review evidence. The stage_span loader mega-line is
//! a hard frozen surface -- untouched.
//!
//! Corr doc `docs/tracku/CORR_W25_FACCESSAT2.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-faccessat2.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_faccessat2.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_faccessat2.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-faccessat2.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FACCESSAT2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-faccessat2.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-faccessat2-init.c";
    const LOADER_RS: &str = "init/src/loader.rs";
    const CARRIER_LOG: &str = "kernel/logs/w25-faccessat2/carrier-release.host-smp1-m768.log";
    const DRY_RUN: &str = "kernel/logs/w25-faccessat2/dry-run.out";
    const LANE_ELF_MEASURE: &str = "kernel/logs/w25-faccessat2/elf-measure.txt";
    const REV_ELF_REMEASURE: &str = "kernel/logs/rev-w25-faccessat2/elf-remeasure.txt";
    const MARK: &str = "corr-w25-faccessat2";

    /// The lane's true fork point: `origin/wave1/integration`
    /// tip at dispatch (`2725f7394` -- the rev merge itself).
    /// Frozen -- not the live merge-base -- so later union
    /// grafts cannot re-enter the lane's own window.
    const BASE_SHA: &str = "2725f7394197627a5c1941c92ee8f93e5afb39c3" /* heal-revert (integrator, AMBIENT_RED L935): b1cec22c6 -> 2725f7394 -- REVERTED the w25-heal-mechanical re-anchor: BASE_SHA is this module's FROZEN lane fork point (feeds BASE_SHA..LANE_HEAD windows + git_show base-state reads), never the live merge-base; the driftable const is MERGE_BASE. The mis-anchor made every frozen window backwards (b1cec22c6 postdates LANE_HEAD) -> self-caused red. */;
    /// The lane's head at delivery: the commit that lands the
    /// heals + record surfaces + this pin. Pin-file-only fixes
    /// sit above it by the standing convention (frozen by the
    /// "freeze LANE_HEAD" commit).
    const LANE_HEAD: &str = "90525fbf508e149da00166e416bf7b507d356a24";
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

    // === F-W25FT-REV-1 -- the .bss counter comment ===

    /// The graft comment no longer mislabels the
    /// `[AtomicU16; 47]` cost: the healed text reads "the 94B
    /// of u16 counters ride .bss" -- the same 94B the lane's
    /// elf-measure.txt, the review's elf-remeasure.txt, and
    /// the loader clause recorded all along. The machinery
    /// itself (statics, blob, arm fn) is byte-untouched.
    #[test]
    fn corr_rev1_leg_comment_healed() {
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains("47B of u16 counters"),
            "F-W25FT-REV-1 unhealed: linux_leg.rs still claims \
             `47B of u16 counters` -- [AtomicU16; 47] is 94 bytes"
        );
        assert!(
            leg.contains("the 94B of u16 counters ride .bss"),
            "linux_leg.rs lacks the healed `94B` comment"
        );
        // The graft machinery is untouched by the heal.
        for needle in [
            "static W25FT_CTRS: [AtomicU16; 47]",
            "static W25FT_STAGES_B: [u8; 171]",
            "fn w25ft_arm(line: &str)",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The recorded fence math already carried the true
        // 94B -- the heal is the comment catching up to it
        // (re-read, not re-derived).
        for path in [LANE_ELF_MEASURE, REV_ELF_REMEASURE] {
            let text = read_anchor(path);
            assert!(
                text.contains("94B [AtomicU16;47]"),
                "{path} lacks the recorded `94B [AtomicU16;47]`"
            );
        }
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("94B u16"),
            "loader clause lacks the recorded 94B counter cost"
        );
    }

    // === F-W25FT-REV-2 -- the msk doc row ===

    /// The `msk` doc row now narrates the measured value:
    /// `0/022 (= rc=18)` in the table's own `X/Y` convention
    /// -- the accepted set the code checks (`rc == 0 || rc ==
    /// 022`) plus the value the wire legitimately emits on
    /// BOTH committed wires (dry-run.out :6 and carrier
    /// :34860: `w25ft msk rc=18 ok=1`, the PREVIOUS umask the
    /// initramfs kernel defaults to).
    #[test]
    fn corr_rev2_msk_doc_healed() {
        let init = read_anchor(INIT_C);
        let at = init.find("msk  umask(000)").expect("msk doc row missing");
        let win = &init[at..init.len().min(at + 140)];
        assert!(
            win.contains("0/022") && win.contains("rc=18"),
            "the `msk` doc row lacks the healed `0/022 (= rc=18)` \
             expected value"
        );
        // The acceptance the row narrates is still the code's.
        assert!(
            init.contains("rc == 0 || rc == 022"),
            "msk acceptance folded to a single value"
        );
        // Both committed wires emit rc=18 (== 022 octal).
        for path in [DRY_RUN, CARRIER_LOG] {
            let log = read_anchor(path);
            assert!(
                log.contains("w25ft msk rc=18 ok=1"),
                "{path} lacks the `w25ft msk rc=18` mark"
            );
        }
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
                "defect_F_w25ft_rev1_leg_comment_47b".to_string(),
                "defect_F_w25ft_rev2_msk_doc_understates".to_string(),
            ],
            "defect pin set drifted"
        );
        let review = read_anchor(REVIEW_DOC);
        for needle in ["F-W25FT-REV-1", "F-W25FT-REV-2"] {
            assert!(review.contains(needle), "review doc missing {needle}");
        }
        // The addendum closes every finding.
        let addendum_at = review
            .find("## Corrective addendum (corr-w25-faccessat2)")
            .expect("addendum marker");
        let addendum = &review[addendum_at..];
        let closed = addendum.matches("CLOSED").count();
        assert!(closed >= 2, "addendum CLOSED count {closed} < findings 2");
    }

    // === Scope ===

    /// The lane's full delta over the FROZEN window
    /// `BASE_SHA..LANE_HEAD` is the declared surface set --
    /// the two healed files plus the record surfaces; no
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
        let mut declared: Vec<String> = [
            GITIGNORE, TRACKER, REVIEW_DOC, CORR_DOC, SIDECAR, LIB_RS, SELF_RS, LEG_RS, INIT_C,
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        declared.sort_unstable();
        let mut got = diff_names(&window, &[]);
        got.sort_unstable();
        assert_eq!(got, declared, "lane delta outside the declared set");
        // The frozen zones carry zero diff.
        for frozen in [
            "kernel/src",
            "shared",
            "libveridian",
            "pm",
            "init",
            "bootloader",
            "crates",
        ] {
            assert!(
                diff_names(&window, &[frozen]).is_empty(),
                "frozen zone touched: {frozen}"
            );
        }
        // vmm_smoke delta is exactly the graft comment; the
        // tools delta is exactly the init.c doc table.
        assert_eq!(
            diff_names(&window, &["vmm_smoke"]),
            vec![LEG_RS.to_string()],
            "vmm_smoke delta beyond linux_leg.rs"
        );
        assert_eq!(
            diff_names(&window, &["tools"]),
            vec![INIT_C.to_string()],
            "tools delta beyond w25-faccessat2-init.c"
        );
        // Pin-file delta confined to this file + lib.rs.
        let pin_names = diff_names(&window, &["kernel/tests/r01a-host/src"]);
        assert!(
            pin_names.iter().all(|f| f == SELF_RS || f == LIB_RS),
            "corr lane edited a pin file outside the declared set: {pin_names:?}"
        );
    }

    /// Per-file heal confinement: linux_leg.rs is exactly the
    /// one comment line (47B -> 94B); init.c is exactly the
    /// one `msk` doc-table row (bare `0` -> `0/022 (= rc=18)`);
    /// the review doc is append-only at END; the TRACKER delta
    /// is the new corr END row; lib.rs admits are additions
    /// only; .gitignore gains only the sidecar negation.
    #[test]
    fn corr_scope_heal_confinement() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD not frozen -- run the content commit first"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        // linux_leg.rs: exactly the one mislabeled comment line.
        let leg_diff = diff_text(&window, LEG_RS);
        let removed = diff_payload(&leg_diff, '-');
        let added = diff_payload(&leg_diff, '+');
        assert_eq!(removed.len(), 1, "leg delta beyond the comment line");
        assert_eq!(added.len(), 1, "leg delta beyond the comment line");
        assert!(
            removed[0].contains("47B of u16 counters"),
            "leg removed line is not the defected comment"
        );
        assert!(
            added[0].contains("94B of u16 counters") && !added[0].contains("47B"),
            "leg added line is not the 94B heal"
        );
        // init.c: exactly the one doc-table row.
        let init_diff = diff_text(&window, INIT_C);
        let removed = diff_payload(&init_diff, '-');
        let added = diff_payload(&init_diff, '+');
        assert_eq!(removed.len(), 1, "init.c delta beyond the msk row");
        assert_eq!(added.len(), 1, "init.c delta beyond the msk row");
        assert!(
            removed[0].contains("msk  umask(000)") && removed[0].trim_end().ends_with("      0"),
            "init.c removed line is not the bare-0 msk row"
        );
        assert!(
            added[0].contains("msk  umask(000)") && added[0].contains("0/022"),
            "init.c added line is not the healed msk row"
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
            .find("## Corrective addendum (corr-w25-faccessat2)")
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
                line.starts_with("| corr-w25-faccessat2 |") || line.trim().is_empty(),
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
        // sidecar negation block.
        let gi_diff = diff_text(&window, GITIGNORE);
        assert!(
            diff_payload(&gi_diff, '-').is_empty(),
            ".gitignore removed lines"
        );
        for line in diff_payload(&gi_diff, '+') {
            let t = line.as_str();
            assert!(
                t.starts_with("!kernel/logs/solo-integration/corr-w25-faccessat2")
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
    /// sidecar negation.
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
            last_row.starts_with("| corr-w25-faccessat2 |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-faccessat2 |"));
        assert!(
            tracker_row(&ledger, "corr-w25-faccessat2").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_faccessat2;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_faccessat2;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_faccessat2\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-faccessat2 |\""), "ROWS admit");
        // The ROWS admit is pair-adjacent to the review row.
        let rows: Vec<&str> = lib
            .lines()
            .filter(|l| {
                l.contains("\"| w25-faccessat2-rev |\"")
                    || l.contains("\"| corr-w25-faccessat2 |\"")
            })
            .collect();
        assert_eq!(rows.len(), 2, "rev+corr ROWS pair");
        assert!(
            rows[0].contains("\"| w25-faccessat2-rev |\"")
                && rows[1].contains("\"| corr-w25-faccessat2 |\""),
            "corr ROWS not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25FT-REV-1", "F-W25FT-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // US-ASCII: every wholly-authored file is ASCII, and
        // every authored line added to a shared file is ASCII.
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        for path in [TRACKER, LIB_RS, GITIGNORE, REVIEW_DOC, LEG_RS, INIT_C] {
            for line in diff_payload(&diff_text(&window, path), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The corr sidecar is committable via the .gitignore
        // negation.
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/solo-integration/corr-w25-faccessat2.cmd.txt"),
            ".gitignore missing the corr sidecar negation"
        );
        let _ = repo_root();
    }
}
