//! CORRECTIVE leg -- lane `corr-w25-mempolicy-home` closing
//! the findings of the hostile review
//! `rev-w25-mempolicy-home` (verdict REVISE -- 0C/0M/0m/2nn,
//! report `docs/tracku/reviews/w25-mempolicy-home.md`; the
//! review merged at `b8e1c55b3`, the
//! `origin/wave1/integration` tip this lane branched off).
//! The two `defect_F_w25mh_rev{1,2}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_mempolicy_home.rs`
//! assert the corrected states; the closures land with zero
//! edits to the review pin file, zero edits to the review
//! doc's findings (an append-only `## Corrective addendum
//! (corr-w25-mempolicy-home)` section closes the report),
//! and zero edits to the rev evidence dir.
//!
//! Findings + closures (both nn, narrative surfaces only; the
//! review's mechanism verdict was SOUND):
//!  F-W25MH-REV-1 (nn) -- the lane doc's census-graft
//!      paragraph presented the superseded pre-heal measure
//!      (the w25-faccessat2-tip pair, 193->193 PT_LOAD,
//!      demand 212->212) as the lane tip and named `w25ft`
//!      the graft's predecessor where the committed tree's
//!      `w25pw` census sits immediately before `w25hn`.
//!      CLOSED: the doc, the impl sidecar FENCE block, and
//!      the TRACK-U impl row now record the healed-tip
//!      measure (BASELINE sha256 `1da3267b..` 193 PT_LOAD
//!      (163+18+12) demand 212 -> GRAFTED sha256
//!      `1db528ca..` 194 PT_LOAD (164+18+12) demand 213,
//!      DELTA +1 page, +43 headroom) and the `w25pw`
//!      predecessor; the pre-heal pair is marked superseded
//!      provenance only (verbatim in
//!      kernel/logs/w25-mempolicy-home/elf-measure.txt under
//!      "Prior measures (superseded on rebase)").
//!  F-W25MH-REV-2 (nn) -- the doc's wire-order chain seated
//!      `prc` inside the ENOENT bullet ahead of `mix`; the
//!      wire (W25HN_STAGES_B, the carrier log,
//!      host-probe.log) emits `prc` AFTER `mix` (position 30
//!      of 37). CLOSED: `prc` sits in its true wire seat on
//!      every surface that enumerates the marks -- the doc
//!      gives it a bullet strictly after `mix` and the
//!      TRACK-U impl row re-seats the pair; the sidecar
//!      probe block + host-probe.log already listed it
//!      correctly (verified, untouched).
//!
//! Scope: the lane's own record surfaces ONLY --
//! `docs/tracku/W25_MEMPOLICY_HOME.md` (graft paragraph +
//! mark chain), the impl sidecar text, the TRACK-U
//! `| w25-mempolicy-home |` row text, and ONE grafted clause
//! comment in `init/src/loader.rs` (clause text only -- the
//! armed `base: 3840`/`limit: 4096` literals and the
//! `limit:` line shape untouched) -- plus the corr record
//! surfaces (corr doc, this pin, corr sidecar, TRACK-U END
//! row, lib.rs admits, .gitignore negations, the append-only
//! review addendum, the corr evidence dir). ZERO
//! kernel/src/shared/libveridian/pm/tools/vmm_smoke/
//! bootloader/crates bytes beyond the loader clause comment;
//! zero edits to the review pin, the review doc's findings,
//! the review sidecar, and the review evidence.
//!
//! Corr doc `docs/tracku/CORR_W25_MEMPOLICY_HOME.md`;
//! sidecar `kernel/logs/solo-integration/
//! corr-w25-mempolicy-home.cmd.txt`; evidence
//! `kernel/logs/corr-w25-mempolicy-home/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_mempolicy_home.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_mempolicy_home.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-mempolicy-home.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_MEMPOLICY_HOME.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-mempolicy-home.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W25_MEMPOLICY_HOME.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-mempolicy-home.cmd.txt";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ELF_MEASURE: &str = "kernel/logs/w25-mempolicy-home/elf-measure.txt";
    const PROBE_LOG: &str = "kernel/logs/w25-mempolicy-home/host-probe.log";
    const CARRIER_LOG: &str = "kernel/logs/w25-mempolicy-home/carrier-release.host-smp1-m768.log";
    const EVID_DIR: &str = "kernel/logs/corr-w25-mempolicy-home";
    const EVID_MANIFEST: &str = "kernel/logs/corr-w25-mempolicy-home/MANIFEST.txt";
    const MARK: &str = "corr-w25-mempolicy-home";

    /// The lane's true fork point: `origin/wave1/integration`
    /// tip at dispatch (`b8e1c55b3` -- the rev merge itself).
    /// Frozen -- not the live merge-base -- so later union
    /// grafts cannot re-enter the lane's own window.
    const BASE_SHA: &str = "b8e1c55b3f35821e28f0006a0e72dfe0f2303315" /* heal-revert (integrator, AMBIENT_RED L961): b1cec22c6 -> b8e1c55b3 -- REVERTED the w25-heal-mechanical re-anchor: BASE_SHA is this module's FROZEN lane fork point (feeds BASE_SHA..LANE_HEAD windows + git_show base-state reads), never the live merge-base; the driftable const is MERGE_BASE. The mis-anchor made every frozen window backwards (b1cec22c6 postdates LANE_HEAD) -> self-caused red. */;
    /// The lane's head at delivery: the commit that lands the
    /// heals + record surfaces + this pin. Pin-file-only
    /// fixes sit above it by the standing convention (frozen
    /// by the "freeze LANE_HEAD" commit).
    const LANE_HEAD: &str = "19983ffaa016d830c1819f1e177739cbb70aefaa";
    /// Live merge-base cross-check: BASE_SHA at dispatch;
    /// re-anchored to the fuse parent `ecefc4818` (the true
    /// P1 of this lane's union merge `a4483279b` -- the live
    /// integration tip at fuse time; `a83d9fa47` names only
    /// the intermediate parent one union step earlier, when
    /// corr-w25-epoll-pwait2 landed) so a drifted union graft
    /// is still caught rather than silently widening the
    /// frozen window.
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

    /// Occurrences of `needle` in `hay` (byte-index list).
    fn sites(hay: &str, needle: &str) -> Vec<usize> {
        hay.match_indices(needle).map(|(i, _)| i).collect()
    }

    // === F-W25MH-REV-1 -- the stale graft narrative ===

    /// The graft narrative now records the HEALED-tip measure
    /// on every surface that carried the superseded pair, and
    /// names the `w25pw` census the graft's true immediate
    /// predecessor. The stale literals the defect pin hunts
    /// are gone from the lane doc and the TRACK-U impl row;
    /// the pre-heal pair survives only as labeled provenance
    /// (sidecar + elf-measure.txt). The healed figures are
    /// re-derived against the committed surfaces, not
    /// trusted: the loader clause armed them, elf-measure.txt
    /// recorded the re-measure, linux_leg.rs seats
    /// `w25hn_arm` strictly after `w25pw_arm` at both uart
    /// sites, and the committed carrier wire prints
    /// `w25pw done:` before `w25hn done:`.
    #[test]
    fn corr_rev1_stale_graft_narrative_healed() {
        let doc = read_anchor(LANE_DOC);
        // Stale literals absent from the lane doc (the defect
        // pin's own needles, re-asserted).
        for stale in [
            "b2c17f4f",
            "2fd1f03f",
            "+44 headroom",
            "after `w25ft_arm`",
            "strictly after `w25ft done:`",
        ] {
            assert!(
                !doc.contains(stale),
                "F-W25MH-REV-1 unhealed: doc still carries `{stale}`"
            );
        }
        // Healed figures + predecessor + superseded marking.
        for healed in [
            "1da3267b",
            "1db528ca",
            "194 PT_LOAD",
            "demand 212 -> 213",
            "+43 headroom",
            "after `w25pw_arm`",
            "strictly after `w25pw done:`",
            "superseded provenance",
        ] {
            assert!(doc.contains(healed), "doc lacks healed `{healed}`");
        }
        // TRACK-U impl row: the stale predecessor phrasings
        // are gone; the w25pw seat is narrated.
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-mempolicy-home");
        assert!(!row.is_empty(), "impl TRACK-U row absent");
        assert!(
            !row.contains("after w25ft_arm") && !row.contains("after w25ft's"),
            "impl row still names w25ft the predecessor"
        );
        assert!(
            row.contains("w25pw_arm") && row.contains("w25pw's"),
            "impl row lacks the w25pw predecessor phrasing"
        );
        // Impl sidecar: healed FENCE block + superseded
        // provenance label + the w25pw predecessor.
        let sc = read_anchor(LANE_SIDECAR);
        for needle in [
            "1da3267b",
            "1db528ca",
            "194 PT_LOAD (164+18+12) demand 213",
            "+43 headroom",
            "Superseded provenance",
            "after `w25pw_arm`",
            "after `w25pw done:`",
        ] {
            assert!(sc.contains(needle), "impl sidecar lacks `{needle}`");
        }
        // elf-measure.txt: the healed re-measure is recorded
        // and the pre-heal pairs are labeled superseded.
        let em = read_anchor(ELF_MEASURE);
        for needle in ["1da3267b", "1db528ca", "194 PT_LOAD", "superseded"] {
            assert!(em.contains(needle), "elf-measure.txt lacks `{needle}`");
        }
        // The armed clause carries the healed figures + the
        // corr graft comment.
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "1da3267b",
            "1db528ca",
            "(194 PT_LOAD 164+18+12, demand 213)",
            "+43 headroom",
            "heal (corr-w25-mempolicy-home",
        ] {
            assert!(loader.contains(needle), "loader.rs lacks `{needle}`");
        }
        // Re-derive the predecessor truth on the committed
        // leg: `w25hn_arm` is bare-called strictly after
        // `w25pw_arm` at BOTH uart sites, and the `w25hn
        // done:` print lands strictly after `w25pw done:`.
        let leg = read_anchor(LEG_RS);
        let pw_calls = sites(&leg, "w25pw_arm(uart.line");
        let hn_calls = sites(&leg, "w25hn_arm(uart.line");
        assert_eq!(pw_calls.len(), 2, "w25pw_arm uart call sites drifted");
        assert_eq!(hn_calls.len(), 2, "w25hn_arm uart call sites drifted");
        for (p, h) in pw_calls.iter().zip(hn_calls.iter()) {
            assert!(p < h && h - p < 200, "w25hn_arm not paired after w25pw_arm");
        }
        let pw_done = leg
            .find("print(\"w25pw done:\")")
            .expect("w25pw done print");
        let hn_done = leg
            .find("print(\"w25hn done:\")")
            .expect("w25hn done print");
        assert!(pw_done < hn_done, "done prints not w25pw-then-w25hn");
        // The committed carrier wire carries the same order.
        let carrier = read_anchor(CARRIER_LOG);
        let pw_wire = carrier.find("w25pw done:").expect("carrier w25pw done");
        let hn_wire = carrier.find("w25hn done:").expect("carrier w25hn done");
        assert!(pw_wire < hn_wire, "carrier wire not w25pw-then-w25hn");
    }

    // === F-W25MH-REV-2 -- the `prc` wire seat ===

    /// `prc` sits in its true wire seat -- strictly after
    /// `mix` -- on every surface that enumerates the marks.
    /// The seat is re-derived against the committed truth:
    /// W25HN_STAGES_B orders `... led mix prc ord ...`, the
    /// carrier wire emits `w25hn mix` before `w25hn prc`, and
    /// host-probe.log's P-table lists `P mix` before `P prc`.
    #[test]
    fn corr_rev2_prc_wire_seat_healed() {
        let doc = read_anchor(LANE_DOC);
        // The defect pin's own window: no `prc` between the
        // ENOENT-family opener and the `mix` bullet.
        let eno = doc
            .find("`unm` fully unmapped")
            .expect("ENOENT family bullet");
        let mix_pos = doc.find("`mix`").expect("`mix` bullet");
        assert!(eno < mix_pos, "ENOENT bullet must precede `mix`");
        assert!(
            doc[eno..mix_pos].find("`prc`").is_none(),
            "F-W25MH-REV-2 unhealed: `prc` still seats inside the \
             ENOENT bullet ahead of `mix`"
        );
        // The healed `prc` bullet exists strictly after `mix`.
        let prc_pos = doc
            .find("`prc` process-scope BIND")
            .expect("healed `prc` bullet absent");
        assert!(mix_pos < prc_pos, "`prc` bullet not seated after `mix`");
        assert!(
            doc.contains("order strictly after `mix`"),
            "doc lacks the wire-order re-seat note"
        );
        // TRACK-U impl row: `mix` precedes `prc`.
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-mempolicy-home");
        let (rm, rp) = (
            row.find("`mix`").expect("row `mix`"),
            row.find("`prc`").expect("row `prc`"),
        );
        assert!(rm < rp, "impl row seats `prc` ahead of `mix`");
        // Re-derive the wire truth on the committed surfaces.
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("led mix prc ord"),
            "W25HN_STAGES_B no longer orders mix -> prc"
        );
        let carrier = read_anchor(CARRIER_LOG);
        let (cm, cp) = (
            carrier.find("w25hn mix ").expect("carrier `w25hn mix`"),
            carrier.find("w25hn prc ").expect("carrier `w25hn prc`"),
        );
        assert!(cm < cp, "carrier wire emits `prc` before `mix`");
        // The surfaces the review verified as already correct
        // still seat `prc` after `mix`.
        let probe = read_anchor(PROBE_LOG);
        let (pm, pp) = (
            probe.find("P mix ").expect("probe `P mix`"),
            probe.find("P prc ").expect("probe `P prc`"),
        );
        assert!(pm < pp, "host-probe.log seats `prc` before `mix`");
        let sc = read_anchor(LANE_SIDECAR);
        let (sm, sp) = (
            sc.find("mix rc=-95").expect("sidecar `mix` mark"),
            sc.find("P prc rc=-2").expect("sidecar `P prc` mark"),
        );
        assert!(sm < sp, "impl sidecar seats `prc` before `mix`");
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
                "defect_F_w25mh_rev1_stale_graft_narrative".to_string(),
                "defect_F_w25mh_rev2_prc_wire_seat".to_string(),
            ],
            "defect pin set drifted"
        );
        let review = read_anchor(REVIEW_DOC);
        for needle in ["F-W25MH-REV-1", "F-W25MH-REV-2"] {
            assert!(review.contains(needle), "review doc missing {needle}");
        }
        // The addendum closes every finding.
        let addendum_at = review
            .find("## Corrective addendum (corr-w25-mempolicy-home)")
            .expect("addendum marker");
        let addendum = &review[addendum_at..];
        let closed = addendum.matches("CLOSED").count();
        assert!(closed >= 2, "addendum CLOSED count {closed} < findings 2");
    }

    // === Scope ===

    /// The lane's full delta over the FROZEN window
    /// `BASE_SHA..LANE_HEAD` is the declared surface set --
    /// the healed record files plus the corr surfaces; no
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
            GITIGNORE,
            TRACKER,
            REVIEW_DOC,
            CORR_DOC,
            SIDECAR,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            LANE_SIDECAR,
            LOADER_RS,
            EVID_MANIFEST,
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
            "bootloader",
            "crates",
            "vmm_smoke",
            "tools",
        ] {
            assert!(
                diff_names(&window, &[frozen]).is_empty(),
                "frozen zone touched: {frozen}"
            );
        }
        // init/ delta is exactly the loader clause comment.
        assert_eq!(
            diff_names(&window, &["init"]),
            vec![LOADER_RS.to_string()],
            "init delta beyond loader.rs"
        );
        // Pin-file delta confined to this file + lib.rs.
        let pin_names = diff_names(&window, &["kernel/tests/r01a-host/src"]);
        assert!(
            pin_names.iter().all(|f| f == SELF_RS || f == LIB_RS),
            "corr lane edited a pin file outside the declared set: {pin_names:?}"
        );
        // kernel/logs delta confined to the two sidecars +
        // the evidence manifest (the paired-suite tails land
        // above LANE_HEAD as declared gate evidence).
        let log_names = diff_names(&window, &["kernel/logs"]);
        assert!(
            log_names
                .iter()
                .all(|f| f == LANE_SIDECAR || f == SIDECAR || f == EVID_MANIFEST),
            "kernel/logs delta outside the declared set: {log_names:?}"
        );
    }

    /// Per-file heal confinement: the lane doc drops only the
    /// stale graft-measure lines and the early-seated `prc`
    /// clause; the impl sidecar drops only the stale
    /// FENCE/CENSUS lines; the TRACKER delta is the rewritten
    /// impl row plus the appended corr END row; the loader
    /// delta is additions-only comment graft inside the
    /// lane's own clause; the review doc is append-only at
    /// END; lib.rs admits are additions only; .gitignore
    /// gains only the lane's negations.
    #[test]
    fn corr_scope_heal_confinement() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD not frozen -- run the content commit first"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        // Lane doc: every removed line sits in one of the two
        // defect regions (the early `prc` seat or the stale
        // graft measure).
        let doc_diff = diff_text(&window, LANE_DOC);
        let doc_removed_tokens = [
            "`prc`",
            "process-scope",
            "policy never attaches",
            "w25ft",
            "FEATURED",
            "RUSTFLAGS",
            "DDENV",
            "b2c17f4f",
            "GRAFTED",
            "2fd1f03f",
            "demand 212",
            "+44",
            "limit: 4096",
        ];
        for line in diff_payload(&doc_diff, '-') {
            assert!(
                doc_removed_tokens.iter().any(|t| line.contains(t)),
                "lane doc removed a line outside the defect regions: {line}"
            );
        }
        // Impl sidecar: removed lines confined to the stale
        // FENCE/CENSUS text.
        let sc_diff = diff_text(&window, LANE_SIDECAR);
        let sc_removed_tokens = [
            "w25ft",
            "FEATURED",
            "b2c17f4f",
            "2fd1f03f",
            "DELTA 0",
            "LOAD2",
            "LOAD1 slack",
            "+44",
            "w25-faccessat2",
        ];
        for line in diff_payload(&sc_diff, '-') {
            assert!(
                sc_removed_tokens.iter().any(|t| line.contains(t)),
                "sidecar removed a line outside the defect regions: {line}"
            );
        }
        // TRACKER: exactly the rewritten impl row removed;
        // added lines are the healed impl row + the corr END
        // row (+ blank).
        let tr_diff = diff_text(&window, TRACKER);
        for line in diff_payload(&tr_diff, '-') {
            assert!(
                line.starts_with("| w25-mempolicy-home |"),
                "TRACKER removed a foreign line: {line}"
            );
        }
        for line in diff_payload(&tr_diff, '+') {
            assert!(
                line.starts_with("| w25-mempolicy-home |")
                    || line.starts_with("| w25-mempolicy-home-corr |")
                    || line.trim().is_empty(),
                "TRACKER added a line outside the lane rows: {line}"
            );
        }
        // Loader: additions only -- the grafted clause
        // comment; zero armed bytes.
        let ld_diff = diff_text(&window, LOADER_RS);
        assert!(
            diff_payload(&ld_diff, '-').is_empty(),
            "loader.rs removed lines -- the graft is comment-append only"
        );
        let added = diff_payload(&ld_diff, '+');
        assert!(
            !added.is_empty()
                && added[0]
                    .trim_start()
                    .starts_with("/* heal (corr-w25-mempolicy-home")
                && added[added.len() - 1].trim_end().ends_with("*/"),
            "loader.rs added lines are not the corr clause comment"
        );
        for line in &added {
            for armed in [
                "base: 3840",
                "limit: 4096",
                "stage_span",
                "elf_name",
                "domain_stack_pages",
                "grant_untyped",
                "untyped_source",
                "claim_span",
                "reserved_slot",
            ] {
                assert!(
                    !line.contains(armed),
                    "loader.rs graft touched an armed surface: {line}"
                );
            }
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
            .find("## Corrective addendum (corr-w25-mempolicy-home)")
            .expect("addendum marker");
        assert_eq!(
            diff_payload(&rv_diff, '+').len(),
            rv[addendum_at..].lines().count() + 1,
            "added lines landed outside the END addendum"
        );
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
                t.starts_with("!kernel/logs/corr-w25-mempolicy-home")
                    || t.starts_with("!kernel/logs/solo-integration/corr-w25-mempolicy-home")
                    || t.starts_with('#')
                    || t.trim().is_empty(),
                ".gitignore added a foreign line: {line}"
            );
        }
    }

    // === Lane bookkeeping ===

    /// TRACK-U END row, lib.rs sorted MODS + pair-adjacent
    /// ROWS + END decl, corr doc + sidecar + evidence dir,
    /// review addendum marker, US-ASCII authored surfaces,
    /// the `.gitignore` negations.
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
            last_row.starts_with("| w25-mempolicy-home-corr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| w25-mempolicy-home-corr |"));
        assert!(
            tracker_row(&ledger, "w25-mempolicy-home-corr").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        // The corr row seats pair-adjacent after the review
        // row in the impl->rev->corr family group.
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| {
                l.starts_with("| w25-mempolicy-home |")
                    || l.starts_with("| w25-mempolicy-home-rev |")
                    || l.starts_with("| w25-mempolicy-home-corr |")
            })
            .collect();
        assert_eq!(rows.len(), 3, "impl+rev+corr ledger rows");
        assert!(
            rows[0].starts_with("| w25-mempolicy-home |")
                && rows[1].starts_with("| w25-mempolicy-home-rev |")
                && rows[2].starts_with("| w25-mempolicy-home-corr |"),
            "ledger rows not in impl->rev->corr order"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_mempolicy_home;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_mempolicy_home;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_mempolicy_home\""), "MODS admit");
        assert!(
            lib.contains("\"| w25-mempolicy-home-corr |\""),
            "ROWS admit"
        );
        // The ROWS admit is pair-adjacent to the review row.
        let rows: Vec<&str> = lib
            .lines()
            .filter(|l| {
                l.contains("\"| w25-mempolicy-home-rev |\"")
                    || l.contains("\"| w25-mempolicy-home-corr |\"")
            })
            .collect();
        assert_eq!(rows.len(), 2, "rev+corr ROWS pair");
        assert!(
            rows[0].contains("\"| w25-mempolicy-home-rev |\"")
                && rows[1].contains("\"| w25-mempolicy-home-corr |\""),
            "corr ROWS not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(anchor_path(EVID_DIR).is_dir(), "evidence dir absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25MH-REV-1", "F-W25MH-REV-2"] {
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
            LANE_SIDECAR,
            LOADER_RS,
        ] {
            for line in diff_payload(&diff_text(&window, path), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The corr surfaces are committable via the
        // .gitignore negations.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-mempolicy-home/**/*.log",
            "!kernel/logs/corr-w25-mempolicy-home/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-mempolicy-home.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing `{needle}`");
        }
        let _ = repo_root();
    }
}
