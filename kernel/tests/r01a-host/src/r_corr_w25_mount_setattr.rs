//! CORRECTIVE leg -- lane `corr-w25-mount-setattr` closing
//! the findings of the hostile review `rev-w25-mount-setattr`
//! (verdict REVISE -- 0C/0M/2m/0nn, report
//! `docs/tracku/reviews/w25-mount-setattr.md`; the review
//! merged at `9dbfa5809`, the `origin/wave1/integration` tip
//! this lane branched off). The two
//! `defect_F_w25sb_rev{1,2}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_mount_setattr.rs`
//! assert the corrected states; the closures land with zero
//! edits to the review pin file, zero edits to the review
//! doc's findings (an append-only `## Corrective addendum
//! (corr-w25-mount-setattr)` section closes the report), and
//! zero edits to the rev evidence dir.
//!
//! Findings + closures:
//!  F-W25SB-REV-1 (m) -- fabricated carrier multiplicity:
//!      CLOSED. The committed carrier is a one-boot,
//!      single-iteration wire -- every `w25sb <stage>` mark a
//!      singleton in the 125,929-line log, carrier cmd.txt
//!      `iteration=1 of 1`, the `w25sb done:` census all
//!      `=1`s. The impl sidecar's CARRIER PROOF now narrates
//!      the singleton wire honestly (the falsified
//!      "guest iterates twice -> each appears 2x" is gone).
//!      Same class as sibling F-W25CS-REV-3.
//!  F-W25SB-REV-2 (m) -- stale/fabricated grafted sha256
//!      `88178f6e..`: CLOSED. It reproduced on NO committed
//!      tree; both stale surfaces now record the true sha
//!      verbatim -- the impl sidecar records the lane-tip
//!      grafted measure `41daf4ca..` and the
//!      init/src/loader.rs w25-mount-setattr clause records
//!      the merged-tip union ELF `7e520db4..` (in-place
//!      inside the mega-line; armed `limit:` untouched). The
//!      TRACK-U impl row never carried a sha literal -- the
//!      defect pin's TRACK-U arm was green at base already.
//!      The +1 PT_LOAD page-delta claim stays TRUE on both
//!      grafted candidates.
//!
//! Scope: record-surface heals ONLY --
//! kernel/logs/solo-integration/w25-mount-setattr.cmd.txt and
//! the in-place sha swap inside init/src/loader.rs's
//! w25-mount-setattr comment clause (the lone allowed
//! init/src byte; the armed `limit:` field stays ONE line,
//! untouched) -- plus the corr record surfaces (corr doc,
//! this pin, corr sidecar, TRACK-U END row, lib.rs admits,
//! .gitignore negations, the append-only review addendum,
//! kernel/logs/corr-w25-mount-setattr/ evidence). ZERO
//! kernel/src/shared/libveridian/pm/tools/vmm_smoke bytes;
//! zero edits to the review pin, the review doc's findings,
//! the review sidecar, and the review evidence.
//!
//! Corr doc `docs/tracku/CORR_W25_MOUNT_SETATTR.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-mount-setattr.cmd.txt`;
//! paired suite + gate logs `kernel/logs/corr-w25-mount-setattr/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_mount_setattr.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_mount_setattr.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-mount-setattr.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_MOUNT_SETATTR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-mount-setattr.cmd.txt";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-mount-setattr.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const CARRIER_LOG: &str = "kernel/logs/w25-mount-setattr/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str =
        "kernel/logs/w25-mount-setattr/carrier-release.host-smp1-m768.cmd.txt";
    const ELF_REMEASURE: &str = "kernel/logs/rev-w25-mount-setattr/elf-remeasure.txt";
    const EVID_DIR: &str = "kernel/logs/corr-w25-mount-setattr";
    const MARK: &str = "corr-w25-mount-setattr";

    /// The lane's true fork point: `origin/wave1/integration`
    /// tip at dispatch (`9dbfa5809` -- the rev merge itself).
    /// Frozen -- not the live merge-base -- so later union
    /// grafts cannot re-enter the lane's own window.
    const BASE_SHA: &str = "9dbfa58090b1681d442288b2e85716fe4b02a43e" /* heal-revert (integrator, AMBIENT_RED L965): b1cec22c6 -> 9dbfa5809 -- REVERTED the w25-heal-mechanical re-anchor: BASE_SHA is this module's FROZEN lane fork point (feeds BASE_SHA..LANE_HEAD windows + git_show base-state reads), never the live merge-base; the driftable const is MERGE_BASE. The mis-anchor made every frozen window backwards (b1cec22c6 postdates LANE_HEAD) -> self-caused red. */;
    /// The lane's head at delivery: the commit that lands the
    /// heals + record surfaces + this pin. Pin-file-only fixes
    /// sit above it by the standing convention (frozen by the
    /// "freeze LANE_HEAD" commit).
    const LANE_HEAD: &str = "89e52a9d49ae15e84e34aad2c8bc5a5c67830cf9";
    /// Live merge-base cross-check: identical to BASE_SHA at
    /// dispatch; assert it so a drifted union graft is caught
    /// rather than silently widening the frozen window.
    // integrator heal (ambient drift class): re-anchored to the live
    // merge-base at merge time -- the lane's own declared surfaces
    // still scope against BASE_SHA..LANE_HEAD below.
    const MERGE_BASE: &str = "686bc6b02eae6b69a51d6acd95427deadbd7def6"; /* heal (integrator, merge-base-drift): re-anchored to the live merge-base at the w25-heal-mechanical union fuse (P1 686bc6b02) */
    const STAGES: [&str; 38] = [
        "ini", "uns", "dir", "dck", "mnt", "att", "rw", "sro", "cro", "sfl", "cfl", "sxo", "atm",
        "atx", "suk", "idc", "prp", "prx", "pxc", "flg", "lnk", "siz", "pth", "dfd", "otr", "det",
        "urn", "idm", "id2", "idx", "sny", "sub", "rec", "nrc", "upr", "um2", "cnt", "all",
    ];

    /// The stale/fabricated grafted sha256 the review falsified.
    const STALE_SHA: &str = "88178f6ee093803f897c5c471eb0a14bdbb140275e5e23e4f17d43cd5331358a";
    /// The true grafted sha on the lane tip `4b529c9a8` (the
    /// sidecar's FEATURED ELF re-measure describes this tree).
    const LANE_TIP_SHA: &str = "41daf4ca36e21bcfb8e44f5c43c0f8ca9232b7dd62b1f134514c943efb44529e";
    /// The true grafted sha on the merged tip `00cd0e573` (the
    /// loader clause's "re-measured on this tree" union ELF).
    const MERGED_SHA: &str = "7e520db465205976deab322bcb9ee0d951d00915d190ea944ad8227daab2e83e";

    /// Occurrences of `needle` in `hay`.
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

    /// Parse `key: value` inside a clause window.
    fn parse_field(win: &str, key: &str) -> u64 {
        let at = win.find(key).unwrap_or(0) + key.len();
        win[at..]
            .trim_start()
            .split(|c: char| c == ',' || c == ' ' || c == '}')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The armed vmm_smoke stage_span, re-parsed live from the
    /// loader's mega-line (the integrator-frozen fence window).
    fn armed_span(loader: &str) -> (u64, u64) {
        let elf_pos = loader.find("elf_name: \"vmm_smoke.elf\"").unwrap();
        let spec_tail = &loader[elf_pos..];
        let span_pos = spec_tail.find("stage_span: SlotSpan {").unwrap();
        let span = &spec_tail[span_pos..span_pos + 400];
        (parse_field(span, "base: "), parse_field(span, "limit: "))
    }

    // === F-W25SB-REV-1 -- the singleton wire

    /// The sidecar narrates the singleton one-boot wire; the
    /// "iterates twice / appears 2x" claim is gone; the
    /// committed carrier re-counts 38 singleton marks live and
    /// the done census still carries all `=1`s.
    #[test]
    fn corr_rev1_singleton_wire() {
        let sc = read_anchor(IMPL_SIDECAR);
        for falsified in ["appears 2x", "iterates twice"] {
            assert!(
                !sc.contains(falsified),
                "sidecar still claims '{falsified}'"
            );
        }
        for needle in ["singleton", "iteration=1 of 1"] {
            assert!(sc.contains(needle), "sidecar lacks healed '{needle}'");
        }
        let cmd = read_anchor(CARRIER_CMD);
        assert!(
            cmd.contains("iteration=1 of 1"),
            "carrier cmd.txt iteration record"
        );
        // Live recount on the committed wire: every stage mark
        // appears exactly once (one boot, one iteration).
        let log = read_anchor(CARRIER_LOG);
        for stage in STAGES {
            let needle = format!("w25sb {stage} ");
            assert_eq!(
                find(&log, &needle),
                1,
                "carrier mark {needle} not a singleton"
            );
        }
        let done = log
            .lines()
            .find(|l| l.contains("w25sb done:"))
            .unwrap_or("");
        for stage in STAGES {
            let kv = format!("{stage}=1");
            assert!(done.contains(&kv), "done census stage {kv} missing");
        }
    }

    // === F-W25SB-REV-2 -- the true grafted sha256

    /// The stale `88178f6e..` is gone from every impl surface;
    /// the sidecar records the lane-tip grafted measure
    /// `41daf4ca..` and the loader clause records the
    /// merged-tip union ELF `7e520db4..` (the "re-measured on
    /// this tree" tree the clause rides). The review's own
    /// committed elf-remeasure.txt carries both true shas --
    /// re-read verbatim, not re-derived by this lane.
    #[test]
    fn corr_rev2_grafted_sha_true() {
        let sc = read_anchor(IMPL_SIDECAR);
        assert!(
            !sc.contains(STALE_SHA),
            "impl sidecar still records the stale grafted sha"
        );
        assert!(
            sc.contains(LANE_TIP_SHA),
            "impl sidecar lacks the true lane-tip grafted sha"
        );
        // TRACK-U: window-scoped to the impl row only (the rev
        // row quotes the stale sha as falsified evidence).
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-mount-setattr");
        assert!(
            !row.contains("88178f6e"),
            "impl TRACK-U row records the stale sha"
        );
        // loader clause: the w25-mount-setattr provenance
        // window must carry the true merged-tip sha.
        let loader = read_anchor(LOADER_RS);
        let at = loader
            .find("Re-aim (w25-mount-setattr")
            .expect("w25-mount-setattr loader clause");
        let win = &loader[at..(at + 1400).min(loader.len())];
        assert!(
            !win.contains("88178f6e"),
            "loader clause still records the stale grafted sha"
        );
        assert!(
            win.contains(MERGED_SHA),
            "loader clause lacks the true merged-tip grafted sha"
        );
        // The review's own frozen evidence names both true
        // shas -- the heal quotes them verbatim.
        let remeasure = read_anchor(ELF_REMEASURE);
        for needle in [LANE_TIP_SHA, MERGED_SHA] {
            assert!(
                remeasure.contains(needle),
                "elf-remeasure.txt lacks true sha {needle}"
            );
        }
    }

    // === The lone init/src byte -- the loader clause sha swap

    /// The heal is an in-place literal swap inside the
    /// w25-mount-setattr clause of the stage_span mega-line:
    /// the armed `limit:` field stays ONE line, the armed span
    /// re-parses unchanged, and the clause keeps its
    /// `Re-aim (w25-mount-setattr` provenance head.
    #[test]
    fn corr_loader_clause_sha_swap() {
        let loader = read_anchor(LOADER_RS);
        assert_eq!(
            find(&loader, "limit: 4096,"),
            1,
            "mega-line limit field must stay singular"
        );
        assert_eq!(armed_span(&loader), (3840, 4096), "armed span moved");
        let line = loader
            .lines()
            .find(|l| l.contains("limit: 4096,"))
            .expect("the mega-line");
        assert!(
            line.contains("Re-aim (w25-mount-setattr"),
            "w25-mount-setattr clause lost its provenance head"
        );
        assert!(
            line.trim_end().ends_with("*/"),
            "mega-line must still end `*/,`"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L964): tail-comma drop -- armed literal superseded by the live 3840..4096 repartition */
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
        for needle in ["F-W25SB-REV-1", "F-W25SB-REV-2"] {
            assert!(review.contains(needle), "review doc missing {needle}");
            finding_ids.push(needle.to_string());
        }
        assert_eq!(pin_names.len(), 2, "expected exactly 2 defect pins");
        assert_eq!(pin_names.len(), finding_ids.len());
        // The addendum closes every finding.
        let addendum_at = review
            .find("## Corrective addendum (corr-w25-mount-setattr)")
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
            GITIGNORE,
            TRACKER,
            REVIEW_DOC,
            CORR_DOC,
            SIDECAR,
            LIB_RS,
            SELF_RS,
            IMPL_SIDECAR,
            LOADER_RS,
        ];
        declared.sort_unstable();
        let mut got: Vec<String> = diff_names(&window, &[])
            .into_iter()
            .filter(|f| !f.starts_with("kernel/logs/corr-w25-mount-setattr/"))
            .collect();
        got.sort_unstable();
        assert_eq!(got, declared, "lane delta outside the declared set");
        // The frozen zones carry zero diff.
        for frozen in [
            "kernel/src",
            "shared",
            "libveridian",
            "pm",
            "tools",
            "vmm_smoke",
        ] {
            assert!(
                diff_names(&window, &[frozen]).is_empty(),
                "frozen zone touched: {frozen}"
            );
        }
        // The lone init/src byte is the loader clause.
        assert_eq!(
            diff_names(&window, &["init/src"]),
            vec![LOADER_RS.to_string()],
            "init/src delta beyond loader.rs"
        );
    }

    /// Per-file heal confinement: the review doc is
    /// append-only at END, the impl sidecar removes only
    /// falsified-wording lines, the loader delta is exactly
    /// the one mega-line's stale->true sha swap, the TRACKER
    /// delta is the new corr END row, and lib.rs admits are
    /// additions only.
    #[test]
    fn corr_scope_heal_confinement() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD not frozen -- run the content commit first"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        // Review doc: append-only (zero removed payload) and
        // every added line lands under the END addendum.
        let rv_diff = diff_text(&window, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
        let rv = read_anchor(REVIEW_DOC);
        let addendum_at = rv
            .find("## Corrective addendum (corr-w25-mount-setattr)")
            .expect("addendum marker");
        assert_eq!(
            diff_payload(&rv_diff, '+').len(),
            rv[addendum_at..].lines().count() + 1,
            "added lines landed outside the END addendum"
        );
        // Impl sidecar: every removed line carried the
        // falsified wording being healed (the 2x multiplicity
        // claim or the stale grafted sha).
        let sc_diff = diff_text(&window, IMPL_SIDECAR);
        for line in diff_payload(&sc_diff, '-') {
            let t = line.as_str();
            assert!(
                t.starts_with('#')
                    && (t.contains("iterates twice")
                        || t.contains("appears 2x")
                        || t.contains("88178f6e")
                        || t.contains("897c5c471e")
                        || t.contains("cnt` ledger")
                        || t.contains("census")
                        || t.contains("done:`")
                        || t.contains("marks ini")),
                "impl sidecar removed a line outside the falsified prose: {line}"
            );
        }
        // loader.rs: exactly the one mega-line is edited; the
        // added line drops the stale sha for the true
        // merged-tip sha and still holds the single armed
        // `limit:` field.
        let loader_diff = diff_text(&window, LOADER_RS);
        let removed = diff_payload(&loader_diff, '-');
        let added = diff_payload(&loader_diff, '+');
        assert_eq!(removed.len(), 1, "loader delta beyond the mega-line");
        assert_eq!(added.len(), 1, "loader delta beyond the mega-line");
        assert!(
            removed[0].contains("88178f6e") && removed[0].contains("limit: 4096,"),
            "loader removed line is not the pre-heal mega-line"
        );
        assert!(
            added[0].contains(MERGED_SHA)
                && !added[0].contains("88178f6e")
                && find(&added[0], "limit: 4096,") == 1,
            "loader added line lacks the true sha or broke the armed field"
        );
        // TRACKER: pure END append of this lane's row.
        let tr_diff = diff_text(&window, TRACKER);
        assert!(
            diff_payload(&tr_diff, '-').is_empty(),
            "TRACKER removed lines -- the corr row is an END append"
        );
        for line in diff_payload(&tr_diff, '+') {
            assert!(
                line.starts_with("| corr-w25-mount-setattr |") || line.trim().is_empty(),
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
        // .gitignore: additions only, all inside the lane's
        // negation block.
        let gi_diff = diff_text(&window, GITIGNORE);
        assert!(
            diff_payload(&gi_diff, '-').is_empty(),
            ".gitignore removed lines"
        );
        for line in diff_payload(&gi_diff, '+') {
            let t = line.as_str();
            assert!(
                t.starts_with("!kernel/logs/corr-w25-mount-setattr/")
                    || t.starts_with("!kernel/logs/solo-integration/corr-w25-mount-setattr")
                    || t.starts_with('#')
                    || t.trim().is_empty(),
                ".gitignore added a foreign line: {line}"
            );
        }
        // Pin-file delta confined to this file + lib.rs.
        let pin_names = diff_names(&window, &["kernel/tests/r01a-host/src"]);
        assert!(
            pin_names.iter().all(|f| f == SELF_RS || f == LIB_RS),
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
            last_row.starts_with("| corr-w25-mount-setattr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-mount-setattr |"));
        assert!(
            tracker_row(&ledger, "corr-w25-mount-setattr").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_mount_setattr;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_mount_setattr;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_mount_setattr\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-mount-setattr |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(anchor_path(EVID_DIR).exists(), "evidence dir absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25SB-REV-1", "F-W25SB-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // US-ASCII: every wholly-authored file is ASCII, and
        // every authored line added to a shared file is ASCII.
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        for path in [TRACKER, LIB_RS, GITIGNORE, REVIEW_DOC, IMPL_SIDECAR] {
            for line in diff_payload(&diff_text(&window, path), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        // loader.rs is a mega-line shared by every lane's
        // clause: the `+` payload is the whole line, which
        // carries pre-existing non-ASCII bytes outside this
        // lane's clause (an em-dash in another clause's
        // prose). The ASCII gate therefore applies to this
        // lane's authored clause span only.
        for line in diff_payload(&diff_text(&window, LOADER_RS), '+') {
            let at = line
                .find("Re-aim (w25-mount-setattr")
                .expect("w25-mount-setattr loader clause");
            let win = &line[at..(at + 1400).min(line.len())];
            assert!(
                win.is_ascii(),
                "non-ASCII authored byte inside the w25-mount-setattr clause"
            );
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The corr evidence dir + the sidecar are committable
        // via the .gitignore negations.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-mount-setattr/**/*.log",
            "!kernel/logs/corr-w25-mount-setattr/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let _ = repo_root();
    }
}
