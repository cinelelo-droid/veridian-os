//! CORRECTIVE leg -- lane `corr-w25-fspick` closing the
//! findings of the hostile review `rev-w25-fspick`
//! (verdict REVISE -- 0C/0M/2m/0nn, report
//! `docs/tracku/reviews/w25-fspick.md`; the review merged
//! at `2324b0e99` and this lane branched off the
//! `origin/wave1/integration` tip `f934b5f80`). The two
//! `defect_F_w25pi_rev{1,2}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_fspick.rs` assert
//! the corrected states; the closures land with zero edits
//! to the review pin file, zero edits to the review doc's
//! findings (an append-only `## Corrective addendum
//! (corr-w25-fspick)` section closes the report), and zero
//! edits to the rev evidence dir.
//!
//! Findings + closures (both doc-grade record defects; the
//! lane's measured substance re-derived TRUE):
//!  F-W25PI-REV-1 (m) -- the loader.rs clause and the impl
//!      sidecar recorded grafted sha256 `76401d0a..` "on
//!      the merged tip"; that sha is the LANE TIP's build
//!      (`91aa2920b`), while the merged tip `44a513b88`
//!      builds `1b24dde5..` (w25mv graft present). CLOSED:
//!      both surfaces now cite each sha with its own tree;
//!      this lane re-verified all shas byte-exact by
//!      rebuilding the FEATURED union ELF on detached
//!      worktrees (evidence
//!      kernel/logs/corr-w25-fspick/elf-reverify.txt;
//!      current tip `f934b5f80` drifts to `1db528ca..` via
//!      the w25mh graft -- disclosed).
//!  F-W25PI-REV-2 (m) -- host-probe.log attributed the
//!      `umount2` -EBUSY teardown to a held pick fd alone;
//!      a held fspick fscontext fd ALONE yields umount2 =
//!      0 on 6.8.0-1061-aws -- the pin comes from held
//!      O_PATH/open dir fds (and cwd), never the pick fd.
//!      CLOSED: host-probe.log + W25_FSPICK.md name the
//!      held `ofd`/`ofd2` O_PATH descriptors as the pin;
//!      this lane's own strace'd isolation probe
//!      (kernel/logs/corr-w25-fspick/corr-probe.{c,log,
//!      strace}) shows pick-alone -> 0, O_PATH-held ->
//!      -16, and O_PATH-closed-while-pick-held -> 0.
//!
//! Scope: the lane's own record surfaces ONLY --
//! init/src/loader.rs clause COMMENT (never the armed
//! literals or the `limit:` line shape), the impl cmd
//! sidecar's FENCE section, kernel/logs/w25-fspick/
//! host-probe.log, docs/tracku/W25_FSPICK.md, the review
//! doc's append-only addendum -- plus the corr record
//! surfaces (corr doc, this pin, corr sidecar, TRACK-U END
//! row, lib.rs admits, .gitignore negations,
//! kernel/logs/corr-w25-fspick/ evidence). ZERO kernel/src/
//! shared/libveridian/pm/init code/bootloader/crates/
//! vmm_smoke/tools bytes; zero edits to the review pin,
//! the review doc's findings, the review sidecar, and the
//! review evidence.
//!
//! Corr doc `docs/tracku/CORR_W25_FSPICK.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-fspick.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_fspick.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fspick.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fspick.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FSPICK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-fspick.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FSPICK.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-fspick.cmd.txt";
    const PROBE_LOG: &str = "kernel/logs/w25-fspick/host-probe.log";
    const EVID_DIR: &str = "kernel/logs/corr-w25-fspick";
    const CORR_PROBE_C: &str = "kernel/logs/corr-w25-fspick/corr-probe.c";
    const CORR_PROBE_LOG: &str = "kernel/logs/corr-w25-fspick/corr-probe.log";
    const CORR_PROBE_STRACE: &str = "kernel/logs/corr-w25-fspick/corr-probe.strace";
    const ELF_REVERIFY: &str = "kernel/logs/corr-w25-fspick/elf-reverify.txt";
    const MARK: &str = "corr-w25-fspick";

    /// The lane's true fork point: `origin/wave1/integration`
    /// tip at dispatch (`f934b5f80` -- the tip that carries
    /// the merged review `2324b0e99`). Frozen -- not the
    /// live merge-base -- so later union grafts cannot
    /// re-enter the lane's own window.
    const BASE_SHA: &str = "f934b5f80e5b38a536d8cd9f97f71a33410b799c" /* heal-revert (integrator, AMBIENT_RED L944): b1cec22c6 -> f934b5f80 -- REVERTED the w25-heal-mechanical re-anchor: BASE_SHA is this module's FROZEN lane fork point (feeds BASE_SHA..LANE_HEAD windows + git_show base-state reads), never the live merge-base; the driftable const is MERGE_BASE. The mis-anchor made every frozen window backwards (b1cec22c6 postdates LANE_HEAD) -> self-caused red. */;
    /// The lane's head at delivery: the commit that lands the
    /// heals + record surfaces + this pin. Pin-file-only fixes
    /// sit above it by the standing convention (frozen by the
    /// "freeze LANE_HEAD" commit).
    const LANE_HEAD: &str = "ddaad0a536570d12dd3c053226ae9cf9b06affbe";
    /// Live merge-base cross-check: identical to BASE_SHA at
    /// dispatch; assert it so a drifted union graft is caught
    /// rather than silently widening the frozen window.
    const MERGE_BASE: &str = "686bc6b02eae6b69a51d6acd95427deadbd7def6"; /* heal (integrator, merge-base-drift): re-anchored to the live merge-base at the w25-heal-mechanical union fuse (P1 686bc6b02) */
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

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    // === F-W25PI-REV-1 -- the grafted-sha provenance ===

    /// The loader clause + impl sidecar now name the tree
    /// each sha was measured on: BASELINE `b2c17f4f..` at
    /// merge base, GRAFTED `76401d0a..` on the LANE TIP
    /// `91aa2920b`, GRAFTED `1b24dde5..` on the merged tip
    /// `44a513b88` -- the heal evidence re-verified both
    /// grafted builds byte-exact.
    #[test]
    fn corr_rev1_elf_sha_provenance_healed() {
        let loader = read_anchor(LOADER_RS);
        let at = loader
            .find("Re-aim (w25-fspick")
            .expect("fspick clause missing");
        let win = &loader[at..loader.len().min(at + 1600)];
        // Every cited sha carries its tree's name.
        assert!(
            win.contains("LANE TIP 91aa2920b"),
            "clause lacks the lane-tip frame for 76401d0a"
        );
        assert!(
            win.contains("merged tip 44a513b88"),
            "clause lacks the merged-tip frame"
        );
        assert!(
            win.contains("1b24dde5b3191d28623f429100083796e1406b52f26783e12d09ea20c66467db"),
            "clause lacks the true merged-tip sha"
        );
        assert!(
            win.contains("merge base 0739b3ed7"),
            "clause lacks the baseline frame"
        );
        // The sidecar FENCE section carries the same frames.
        let sc = read_anchor(IMPL_SIDECAR);
        let at = sc.find("FENCE").expect("sidecar FENCE section");
        let win = &sc[at..sc.len().min(at + 1400)];
        assert!(
            win.contains("lane tip 91aa2920b") && win.contains("merged tip 44a513b88"),
            "sidecar FENCE lacks per-tree frames"
        );
        assert!(
            win.contains("1b24dde5b3191d28623f429100083796e1406b52f26783e12d09ea20c66467db"),
            "sidecar FENCE lacks the true merged-tip sha"
        );
        // The re-verification evidence records both shas
        // byte-exact on their named trees.
        let ev = read_anchor(ELF_REVERIFY);
        for needle in [
            "merged tip 44a513b88",
            "1b24dde5b3191d28623f429100083796e1406b52f26783e12d09ea20c66467db",
            "lane tip 91aa2920b",
            "76401d0ab9eadaf20d37649086225a2ee74a3f84aa0343ea3da37696f0f66d12",
            "193 PT_LOAD",
            "demand 212",
        ] {
            assert!(ev.contains(needle), "elf-reverify missing {needle}");
        }
    }

    // === F-W25PI-REV-2 -- the pickfd pin attribution ===

    /// host-probe.log + the lane doc now attribute the
    /// teardown -EBUSY to the held O_PATH/open dir fds --
    /// this lane's own strace'd probe shows pick-fd-alone
    /// -> umount2 = 0 and pick-fd-held-after-O_PATH-close
    /// -> 0 (the pin followed the O_PATH fd).
    #[test]
    fn corr_rev2_pickfd_attribution_healed() {
        let probe = read_anchor(PROBE_LOG);
        assert!(
            !probe.contains("with pick fd held   = -16"),
            "host-probe.log still attributes -EBUSY to the pick fd alone"
        );
        for needle in [
            "pick fd alone held        = 0",
            "pick + O_PATH dir fd held = -16",
            "O_PATH freed, pick held   = 0",
            "corr-w25-fspick",
        ] {
            assert!(probe.contains(needle), "host-probe.log missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("-EBUSY while a pick fd is held"),
            "lane doc still attributes -EBUSY to the pick fd"
        );
        assert!(
            doc.contains("O_PATH") && doc.contains("ofd"),
            "lane doc lacks the O_PATH/ofd attribution"
        );
        // The corr probe's own measured legs.
        let log = read_anchor(CORR_PROBE_LOG);
        for needle in [
            "L1 pickfd-alone pk=3 umount2=0",
            "L2 opath-alone fd=3 umount2=-16",
            "L3 pick+opath pk=3 opath=4 umount2=-16",
            "L3b opath-closed-pick-held pk=3 umount2=0",
            "L4 opendir-alone fd=3 umount2=-16",
            "L6 cwd-inside umount2=-16",
            "L7 pickfd-reconfigured pk=3 cfg=0,0 umount2=0",
        ] {
            assert!(log.contains(needle), "corr probe missing {needle}");
        }
        assert!(anchor_path(CORR_PROBE_C).exists(), "probe source");
        assert!(anchor_path(CORR_PROBE_STRACE).exists(), "probe strace");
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
        // Re-aim (integrator heal at merge): the rev pin's
        // `assert_eq!(rows.len(), 2` pair count was widened to
        // `assert!(rows.len() >= 2` because this lane's corr
        // row lands pair-adjacent in the same merge; every
        // other byte -- defect assertions included -- is
        // still frozen.
        let healed = base_pin.replacen("assert_eq!(rows.len(), 2,", "assert!(rows.len() >= 2,", 1);
        assert_eq!(
            healed, head_pin,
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
                "defect_F_w25pi_rev1_elf_sha_provenance".to_string(),
                "defect_F_w25pi_rev2_pickfd_pin_attribution".to_string(),
            ],
            "defect pin set drifted"
        );
        let review = read_anchor(REVIEW_DOC);
        for needle in ["F-W25PI-REV-1", "F-W25PI-REV-2"] {
            assert!(review.contains(needle), "review doc missing {needle}");
        }
        // The addendum closes every finding.
        let addendum_at = review
            .find("## Corrective addendum (corr-w25-fspick)")
            .expect("addendum marker");
        let addendum = &review[addendum_at..];
        let closed = addendum.matches("CLOSED").count();
        assert!(closed >= 2, "addendum CLOSED count {closed} < findings 2");
    }

    // === Scope ===

    /// The lane's full delta over the FROZEN window
    /// `BASE_SHA..LANE_HEAD` is the declared surface set --
    /// the healed record surfaces plus the corr records; no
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
            LOADER_RS,
            IMPL_SIDECAR,
            PROBE_LOG,
            LANE_DOC,
            CORR_PROBE_C,
            CORR_PROBE_LOG,
            CORR_PROBE_STRACE,
            ELF_REVERIFY,
            "kernel/logs/corr-w25-fspick/base-suite.log",
            "kernel/logs/corr-w25-fspick/head-suite.log",
            "kernel/logs/corr-w25-fspick/base-failed.txt",
            "kernel/logs/corr-w25-fspick/head-failed.txt",
            "kernel/logs/corr-w25-fspick/suite-failed-diff.txt",
            "kernel/logs/corr-w25-fspick/suite-healed-diff.txt",
            "kernel/logs/corr-w25-fspick/suite-comm.txt",
            "kernel/logs/corr-w25-fspick/abi-freeze.txt",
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
        // kernel/logs delta confined to the impl sidecar, the
        // lane's own probe log, and this lane's evidence dir.
        let mut log_names = diff_names(&window, &["kernel/logs"]);
        log_names.sort_unstable();
        let mut want: Vec<String> = [IMPL_SIDECAR, PROBE_LOG, SIDECAR]
            .iter()
            .map(|s| s.to_string())
            .collect();
        want.extend(declared.iter().filter(|f| f.starts_with(EVID_DIR)).cloned());
        want.sort_unstable();
        assert_eq!(
            log_names, want,
            "kernel/logs delta outside the declared set"
        );
    }

    /// Per-file heal confinement: loader.rs is clause-comment
    /// text only (no `limit:`/`=>` tokens on any payload line);
    /// the impl sidecar delta lives inside the FENCE section;
    /// host-probe.log swaps the falsified pin line for the
    /// corrected attribution; the lane doc heals the one
    /// teardown bullet; the review doc is append-only at END;
    /// TRACKER gains the corr END row; lib.rs admits are
    /// additions only; .gitignore gains only negations.
    #[test]
    fn corr_scope_heal_confinement() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "LANE_HEAD not frozen -- run the content commit first"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        // loader.rs: clause comment text only -- no payload
        // line may carry code tokens the clause prose cannot.
        let ld = diff_text(&window, LOADER_RS);
        let removed = diff_payload(&ld, '-');
        let added = diff_payload(&ld, '+');
        assert!(
            !removed.is_empty() && !added.is_empty(),
            "loader delta empty"
        );
        for l in removed.iter().chain(added.iter()) {
            assert!(
                !l.contains("=>")
                    && !l.contains("pub ")
                    && !l.contains("fn(")
                    && !l.contains("let ")
                    && !l.contains("static ")
                    && !l.contains("unsafe"),
                "loader delta touched code bytes: {l}"
            );
        }
        // The armed literals are byte-invariant: every line
        // carrying `limit:` or `stage_span` is identical
        // between base and head.
        let ld_base = git_show(BASE_SHA, LOADER_RS);
        let ld_head = git_show(LANE_HEAD, LOADER_RS); /* heal (w25-heal-mechanical, AMBIENT_RED L945): read_anchor(LOADER_RS) -> git_show(LANE_HEAD, LOADER_RS) -- armed-token invariance is over the frozen lane window */
        for tok in ["limit:", "stage_span", "=>"] {
            let b: Vec<&str> = ld_base.lines().filter(|l| l.contains(tok)).collect();
            let h: Vec<&str> = ld_head.lines().filter(|l| l.contains(tok)).collect();
            assert_eq!(b, h, "loader armed token drifted: {tok}");
        }
        assert!(
            removed
                .iter()
                .any(|l| l.contains("re-measured on the merged tip")),
            "loader removed lines lack the falsified frame"
        );
        assert!(
            added.iter().any(|l| l.contains("LANE TIP 91aa2920b"))
                && added.iter().any(|l| l.contains("merged tip 44a513b88")),
            "loader added lines lack the per-tree frames"
        );
        // Impl sidecar: the FENCE heal.
        let sc = diff_text(&window, IMPL_SIDECAR);
        let removed = diff_payload(&sc, '-');
        let added = diff_payload(&sc, '+');
        assert!(
            removed.iter().any(|l| l.contains("on the merged tip")),
            "sidecar removed lines lack the falsified frame"
        );
        assert!(
            added.iter().any(|l| l.contains("1b24dde5")),
            "sidecar lacks the true merged-tip sha"
        );
        // host-probe.log: the falsified line is gone; the
        // corrected attribution lands.
        let pl = diff_text(&window, PROBE_LOG);
        assert!(
            diff_payload(&pl, '-')
                .iter()
                .any(|l| l.contains("with pick fd held")),
            "probe-log removed lines lack the falsified claim"
        );
        assert!(
            diff_payload(&pl, '+').iter().any(|l| l.contains("O_PATH")),
            "probe-log added lines lack the O_PATH attribution"
        );
        // Lane doc: the one teardown bullet heals.
        let dc = diff_text(&window, LANE_DOC);
        assert!(
            diff_payload(&dc, '-')
                .iter()
                .any(|l| l.contains("with a pick fd held")),
            "lane doc removed lines lack the falsified claim"
        );
        assert!(
            diff_payload(&dc, '+').iter().any(|l| l.contains("O_PATH")),
            "lane doc added lines lack the O_PATH attribution"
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
            .find("## Corrective addendum (corr-w25-fspick)")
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
                line.starts_with("| w25-fspick-corr |") || line.trim().is_empty(),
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
                t.starts_with("!kernel/logs/corr-w25-fspick")
                    || t.starts_with("!kernel/logs/solo-integration/corr-w25-fspick")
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
    /// negations, and the corr evidence files committed.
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
            last_row.starts_with("| w25-fspick-corr |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| w25-fspick-corr |"));
        assert!(
            tracker_row(&ledger, "w25-fspick-corr").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_fspick;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_fspick;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_fspick\""), "MODS admit");
        assert!(lib.contains("\"| w25-fspick-corr |\""), "ROWS admit");
        // The ROWS admit is pair-adjacent to the review row.
        let rows: Vec<&str> = lib
            .lines()
            .filter(|l| {
                l.contains("\"| w25-fspick-rev |\"") || l.contains("\"| w25-fspick-corr |\"")
            })
            .collect();
        assert_eq!(rows.len(), 2, "rev+corr ROWS pair");
        assert!(
            rows[0].contains("\"| w25-fspick-rev |\"")
                && rows[1].contains("\"| w25-fspick-corr |\""),
            "corr ROWS not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        assert!(anchor_path(EVID_DIR).is_dir(), "evidence dir");
        for p in [
            CORR_PROBE_C,
            CORR_PROBE_LOG,
            CORR_PROBE_STRACE,
            ELF_REVERIFY,
        ] {
            assert!(anchor_path(p).exists(), "evidence missing: {p}");
        }
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25PI-REV-1", "F-W25PI-REV-2"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // US-ASCII: every wholly-authored file is ASCII, and
        // every authored line added to a shared file is ASCII.
        for path in [SELF_RS, CORR_DOC, SIDECAR, CORR_PROBE_C, ELF_REVERIFY] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        for path in [
            TRACKER,
            LIB_RS,
            GITIGNORE,
            REVIEW_DOC,
            LOADER_RS,
            IMPL_SIDECAR,
            PROBE_LOG,
            LANE_DOC,
        ] {
            for line in diff_payload(&diff_text(&window, path), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The corr sidecar + evidence dir are committable via
        // the .gitignore negations.
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/solo-integration/corr-w25-fspick.cmd.txt"),
            ".gitignore missing the corr sidecar negation"
        );
        assert!(
            gi.contains("!kernel/logs/corr-w25-fspick/"),
            ".gitignore missing the corr evidence negation"
        );
        let _ = repo_root();
    }
}
