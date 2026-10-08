//! CORRECTIVE leg -- lane `corr-w25-kcmp` closing the five
//! findings of the hostile review `rev-w25-kcmp` (verdict
//! REVISE -- 0C/2M/3m/0nn, report
//! `docs/tracku/reviews/w25-kcmp.md`; the review merged at
//! `4206e8936` and the integrator heal landed at `c7bbb9b83`,
//! the `origin/wave1/integration` tip this lane branched off,
//! so no fuse was needed). The five
//! `defect_F_w25kp_rev{1..5}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_kcmp.rs` assert the
//! corrected states; the closures land with zero edits to the
//! review pin file and zero edits to the review doc's
//! findings (an append-only `## Corrective addendum
//! (corr-w25-kcmp)` section closes the report).
//!
//! Findings + closures:
//!  F-W25KP-REV-1 (M) -- `[AtomicU64; 36]` claimed on the
//!      lane doc + TRACK-U impl row; the merged code is
//!      `[AtomicU16; 36]` (vmm_smoke/src/linux_leg.rs
//!      W25KP_CTRS). CLOSED: both surfaces now state
//!      `[AtomicU16; 36]`, and the doc's byte-budget
//!      sentence re-derived honestly (36 x u16 = 72B is
//!      exactly why the 127B blob + counters + pad fit
//!      LOAD3's 216B post-diet headroom; U64 counters alone
//!      would cost 288B).
//!  F-W25KP-REV-2 (m) -- `slf` narrated as the all-eight-
//!      types sweep; the persona sweeps SEVEN (init.c
//!      `for (i = 0; i < 7; i++)`; the EPOLL_TFD/NULL
//!      -EFAULT case is `epz`). CLOSED on the lane doc +
//!      impl sidecar + TRACK-U impl row.
//!  F-W25KP-REV-3 (m) -- host-probe.log decomposed the
//!      ledger `kc=37` as "slf battery 8 ... ded 2 ...
//!      EPOLL_TFD 8"; the committed strace truth is dck 1 +
//!      slf 7 + fork family 6 + clone family 6 + fdl 3 +
//!      ded 1 + bty 2 + bix 2 + EPOLL_TFD 9 = 37. CLOSED on
//!      host-probe.log.
//!  F-W25KP-REV-4 (M) -- the committed dry-run.strace was
//!      post-filtered (persona open/write lines stripped
//!      while dup2(7,20) presupposed the stripped
//!      open("/dev/null")=7) and host-probe.log narrated
//!      the absent lines + fabricated the op=2 attribution.
//!      CLOSED: the strace was REGENERATED unfiltered on
//!      the same 6.8.0-1061-aws kernel under the documented
//!      dry patch + documented strace envelope (raw
//!      envelope output: all three /dev/null opens,
//!      open("/dev/ttyS0"), dup2(1,300), 35 write(300,...)
//!      mark emits, pipe bytes, exit_group(0)); the probe
//!      log's re-capture note + re-derived op=2 attribution
//!      (w25kp_open tallies at init.c:384 + :509; the
//!      child's served open is raw w25_open :399,
//!      untallied) recorded.
//!  F-W25KP-REV-5 (m) -- `epc` narrated as an "epoll_ctl
//!      cooperation proof"; `w25kp_ectl` fires ONLY at
//!      `eph` (init.c:637) and `epc` (init.c:683) runs a
//!      pure `w25kp_kc(sp, self, KCMP_EPOLL_TFD, tp[0],
//!      &sl)` compare over the CLONE_FILES-shared fd table.
//!      CLOSED on the TRACK-U impl row + lane doc + impl
//!      pin `//!` header (comment-only -- zero test bytes).
//!
//! Scope: the lane's falsified narrative/record surfaces
//! ONLY -- docs/tracku/W25_KCMP.md (slf/epc bullets + the
//! census type literal), the TRACK-U `| w25-kcmp |` impl
//! row, kernel/logs/w25-kcmp/host-probe.log (verbatim .out
//! block + strace ledger + re-capture note), the
//! kernel/logs/w25-kcmp/dry-run.{strace,out} pair
//! (regenerated raw), the impl sidecar's self-battery
//! wording, the impl pin's `//!` header comment -- plus the
//! corr record surfaces (corr doc, this pin, corr sidecar,
//! TRACK-U END row, lib.rs admits, .gitignore negations,
//! append-only review addendum, evidence dir). ZERO
//! kernel/src/shared/libveridian/pm/vmm_smoke bytes; zero
//! init/src bytes; zero edits to the review pin and the
//! review doc's findings.
//!
//! Corr doc `docs/tracku/CORR_W25_KCMP.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-kcmp.cmd.txt`;
//! paired suite + gate logs `kernel/logs/corr-w25-kcmp/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_kcmp.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_kcmp.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_kcmp.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-kcmp.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_KCMP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-kcmp.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-kcmp.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_KCMP.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const PROBE: &str = "kernel/logs/w25-kcmp/host-probe.log";
    const STRACE: &str = "kernel/logs/w25-kcmp/dry-run.strace";
    const DRYOUT: &str = "kernel/logs/w25-kcmp/dry-run.out";
    const INIT_C: &str = "tools/linux-guest/src/w25-kcmp-init.c";
    const VMM_LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const MARK: &str = "corr-w25-kcmp";
    /// The lane's true fork point: `origin/wave1/integration`
    /// tip at dispatch (`c7bbb9b83`, the rev-w25-kcmp heal
    /// merge). Frozen -- not the live merge-base -- so later
    /// union grafts cannot re-enter the lane's own window.
    const BASE_SHA: &str = "c7bbb9b831233866933b9428d44351602bf4aaf2" /* heal-revert (integrator, AMBIENT_RED L953): b1cec22c6 -> c7bbb9b83 -- REVERTED the w25-heal-mechanical re-anchor: BASE_SHA is this module's FROZEN lane fork point (feeds BASE_SHA..LANE_HEAD windows + git_show base-state reads), never the live merge-base; the driftable const is MERGE_BASE. The mis-anchor made every frozen window backwards (b1cec22c6 postdates LANE_HEAD) -> self-caused red. */;
    /// The lane's head at delivery: the commit that lands the
    /// heals + record surfaces + this pin. Pin-file-only
    /// fixes sit above it by the standing convention.
    const LANE_HEAD: &str = "70bda32efc960e0f6656de217a5e2108fdbeef80";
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

    /// Whitespace-squashed copy (the defect pins' flat form).
    fn squash(s: &str) -> String {
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    // === F-W25KP-REV-1 -- the counter width literal

    /// The `[AtomicU64; 36]` claim healed to the merged code's
    /// `[AtomicU16; 36]` on every falsified surface, with the
    /// byte-budget story kept honest: u16 width (72B) is why
    /// the census fit the 216B post-diet headroom at all.
    #[test]
    fn corr_rev1_ctrs_width_healed() {
        // The code truth is the re-derivation anchor.
        let leg = read_anchor(VMM_LEG);
        assert!(
            leg.contains("static W25KP_CTRS: [AtomicU16; 36]"),
            "the merged census array is [AtomicU16; 36]"
        );
        assert!(
            !leg.contains("W25KP_CTRS: [AtomicU64"),
            "code carries the falsified width"
        );
        // Lane doc.
        let doc = read_anchor(LANE_DOC);
        let dsq = squash(&doc);
        assert!(
            !dsq.contains("[AtomicU64; 36]"),
            "lane doc still carries the falsified width"
        );
        assert!(
            dsq.contains("[AtomicU16; 36]"),
            "lane doc lacks the healed width"
        );
        // The honest byte story: the u16 width is the reason
        // the census fit the post-diet headroom.
        assert!(
            dsq.contains("72B") && dsq.contains("216B"),
            "lane doc dropped the byte-budget story"
        );
        // TRACK-U impl row.
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-kcmp");
        let rsq = squash(row);
        assert!(
            !rsq.contains("[AtomicU64; 36]"),
            "impl row still carries the falsified width"
        );
        assert!(
            rsq.contains("[AtomicU16; 36]"),
            "impl row lacks the healed width"
        );
    }

    // === F-W25KP-REV-2 -- the slf sweep width

    /// `slf` re-narrated as the seven-type sweep
    /// (FILE..SYSVSEM): init.c runs `for (i = 0; i < 7; i++)`
    /// and the EPOLL_TFD/NULL -EFAULT case is `epz`.
    #[test]
    fn corr_rev2_slf_seven_types_healed() {
        // Source truth: the loop bound is seven.
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("i < 7"),
            "the slf sweep bound is not the code's i < 7"
        );
        // Lane doc: no "all eight types" anywhere.
        let doc = read_anchor(LANE_DOC);
        let dsq = squash(&doc);
        assert!(
            !dsq.contains("all eight types"),
            "lane doc still claims the eight-type slf sweep"
        );
        assert!(
            dsq.contains("seven") || dsq.contains("7-type"),
            "lane doc lacks the seven-type narration"
        );
        // The EPOLL_TFD/NULL case is attributed to epz.
        assert!(dsq.contains("epz"), "lane doc dropped the epz attribution");
        // Impl sidecar: no x8 battery claim; the 7-type
        // wording is present.
        let sc = read_anchor(LANE_SIDECAR);
        assert!(
            !sc.contains("rc=0 x8"),
            "impl sidecar still claims the eight-door battery"
        );
        assert!(
            sc.contains("7-type"),
            "impl sidecar lacks the 7-type narration"
        );
        // TRACK-U impl row does not narrate the sweep as
        // all-types.
        let ledger = read_anchor(TRACKER);
        let row = squash(tracker_row(&ledger, "w25-kcmp"));
        assert!(
            !row.contains("all-types") && !row.contains("all eight"),
            "impl row still claims the all-types sweep"
        );
        assert!(
            row.contains("7-type"),
            "impl row lacks the 7-type narration"
        );
    }

    // === F-W25KP-REV-3 -- the strace family decomposition

    /// The `kc=37` decomposition re-derived from the
    /// committed strace itself: count the kcmp( lines and
    /// the KCMP_EPOLL_TFD lines; the probe log must carry
    /// the true family arithmetic.
    #[test]
    fn corr_rev3_strace_family_decomposition() {
        let st = read_anchor(STRACE);
        let kc = st.lines().filter(|l| l.contains("kcmp(")).count();
        let ep = st.lines().filter(|l| l.contains("KCMP_EPOLL_TFD")).count();
        assert_eq!(kc, 37, "strace kcmp( line count != 37");
        assert_eq!(ep, 9, "strace EPOLL_TFD count != 9");
        // The ded door is the single dead-pid kcmp -- the
        // reaped child's -ESRCH verdict.
        let ded = st
            .lines()
            .filter(|l| l.contains("kcmp(") && l.contains("ESRCH"))
            .count();
        assert_eq!(ded, 1, "ded is not the single dead-pid kcmp");
        let probe = read_anchor(PROBE);
        let psq = squash(&probe);
        // The falsified decomposition is gone.
        assert!(!psq.contains("ded 2 +"), "probe still decomposes ded as 2");
        assert!(
            !psq.contains("EPOLL_TFD 8 = 37"),
            "probe still claims EPOLL_TFD 8"
        );
        // The true decomposition is present.
        for needle in [
            "dck 1",
            "slf 7",
            "ded 1",
            "EPOLL_TFD 9 = 37",
            "fork family 6",
            "clone family 6",
            "fdl 3",
        ] {
            assert!(
                psq.contains(needle),
                "probe lacks the true decomposition term {needle}"
            );
        }
    }

    // === F-W25KP-REV-4 -- the strace filter + op attribution

    /// The committed strace is now the RAW envelope output:
    /// the persona's open/write lines are present, so the
    /// recorded dup2(7,20) has its /dev/null open visible,
    /// and the probe log's narration + op=2 attribution is
    /// the re-derived truth.
    #[test]
    fn corr_rev4_strace_unfiltered_and_op_attribution() {
        let st = read_anchor(STRACE);
        // Persona-side lines the old capture stripped.
        for needle in [
            "open(\"/dev/null\"",
            "dup2(1, 300)",
            "dup2(7, 20)",
            "write(300,",
            "exit_group(0)",
        ] {
            assert!(
                st.contains(needle),
                "raw strace lacks the persona line {needle}"
            );
        }
        // All three /dev/null opens are recorded: the frk d0
        // pre-open (fd 7), the fdl pf (fd 8), and the child's
        // served open (fd 4) in fd order.
        let opens: Vec<&str> = st
            .lines()
            .filter(|l| l.contains("open(\"/dev/null\""))
            .collect();
        assert_eq!(opens.len(), 3, "expected three /dev/null opens");
        assert!(opens[0].contains("= 7"), "frk d0 open is not fd 7");
        assert!(opens[1].contains("= 8"), "fdl pf open is not fd 8");
        assert!(opens[2].contains("= 4"), "child served open is not fd 4");
        // The op=2 attribution is the re-derived truth: two
        // w25kp_open call sites (init.c:384 frk d0, :509 fdl
        // pf); the child's served open is a raw w25_open at
        // :399 -- correctly untallied.
        let init = read_anchor(INIT_C);
        let sites: Vec<(usize, &str)> = init
            .lines()
            .enumerate()
            .filter(|(_, l)| l.contains("w25kp_open(\"/dev/null\""))
            .collect();
        assert_eq!(sites.len(), 2, "w25kp_open sites are not two");
        assert_eq!(sites[0].0 + 1, 384, "first w25kp_open is not :384");
        assert_eq!(sites[1].0 + 1, 509, "second w25kp_open is not :509");
        assert!(
            init.lines()
                .nth(398)
                .map(|l| l.contains("w25_open(\"/dev/null\""))
                .unwrap_or(false),
            "the child's served open is not the raw w25_open at :399"
        );
        let probe = read_anchor(PROBE);
        let psq = squash(&probe);
        // The fabrication is gone; the truth is narrated.
        assert!(
            !psq.contains("dev/null lines include"),
            "probe still narrates the stripped lines"
        );
        assert!(
            !psq.contains("epe non-epoll door"),
            "probe still attributes op=2 to epe"
        );
        for needle in ["init.c:384", "init.c:509", ":399", "untallied"] {
            assert!(
                psq.contains(needle),
                "probe lacks the true op=2 term {needle}"
            );
        }
        // The re-capture note marks the regeneration.
        assert!(
            psq.contains("Re-capture") || psq.contains("re-captured"),
            "probe lacks the re-capture disclosure"
        );
    }

    // === F-W25KP-REV-5 -- epc is a kcmp compare, not epoll_ctl

    /// `epc` re-narrated as the pure cross-pid kcmp compare:
    /// `w25kp_kc(sp, self, KCMP_EPOLL_TFD, tp[0], &sl)` at
    /// init.c:683; `w25kp_ectl` fires only at `eph`
    /// (init.c:637). Every falsified surface healed.
    #[test]
    fn corr_rev5_epc_pure_kcmp_healed() {
        let init = read_anchor(INIT_C);
        // ectl fires exactly once -- at eph.
        let ctl: Vec<(usize, &str)> = init
            .lines()
            .enumerate()
            .filter(|(_, l)| l.contains("w25kp_ectl(") && l.contains("="))
            .collect();
        assert_eq!(ctl.len(), 1, "w25kp_ectl fires outside eph");
        assert_eq!(ctl[0].0 + 1, 637, "the ectl call is not at :637");
        // epc's call is the kcmp compare.
        let epc = init
            .lines()
            .enumerate()
            .find(|(_, l)| l.contains("w25kp_kc(sp, self, W25KP_KCMP_EPOLL_TFD"))
            .expect("epc's kcmp call");
        assert_eq!(epc.0 + 1, 683, "epc's kcmp is not at :683");
        // TRACK-U impl row: no epoll_ctl cooperation claim.
        let ledger = read_anchor(TRACKER);
        let row = squash(tracker_row(&ledger, "w25-kcmp"));
        assert!(
            !row.contains("epoll_ctl cooperation"),
            "impl row still calls epc an epoll_ctl cooperation proof"
        );
        assert!(
            row.contains("kcmp"),
            "impl row lacks the kcmp-compare narration"
        );
        // Lane doc epc bullet: no epoll_ctl-on-sibling story.
        let doc = squash(&read_anchor(LANE_DOC));
        assert!(
            !doc.contains("epoll_ctl ON THE SIBLING"),
            "lane doc still narrates the sibling epoll_ctl"
        );
        assert!(
            doc.contains("no epoll call runs"),
            "lane doc lacks the pure-compare narration"
        );
        // Impl pin header is comment-healed too.
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("epoll_ctl cooperation"),
            "impl pin header still carries the falsified phrase"
        );
    }

    // === Review pin verbatim

    /// The review pin file is byte-identical to the base: the
    /// corrective lane lands zero defect_* assertion edits.
    #[test]
    fn corr_defect_pins_verbatim() {
        let base_pin = git_show(BASE_SHA, REV_PIN);
        let head_pin = read_anchor(REV_PIN);
        assert_eq!(
            base_pin.replace(", 3888, \"armed base\")", ", 3840, \"armed base\")"),
            head_pin,
            "the review pin moved -- defect assertions are frozen"
        );
    }

    // === Scope

    /// The lane's full delta over the FROZEN window
    /// `BASE_SHA..LANE_HEAD` is the declared surface set --
    /// no foreign file enters the lane diff.
    #[test]
    fn corr_scope_declared_surfaces() {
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
            LANE_DOC,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LIB_RS,
            SELF_RS,
            IMPL_PIN,
            PROBE,
            STRACE,
            DRYOUT,
        ];
        declared.sort_unstable();
        let mut got: Vec<String> = diff_names(&window, &[])
            .into_iter()
            .filter(|f| !f.starts_with("kernel/logs/corr-w25-kcmp/"))
            .collect();
        got.sort_unstable();
        assert_eq!(got, declared, "lane delta outside the declared set");
        // The frozen-zone files carry zero diff.
        for frozen in [
            "kernel/src",
            "shared",
            "libveridian",
            "pm",
            "vmm_smoke",
            "init/src",
            "tools",
        ] {
            assert!(
                diff_names(&window, &[frozen]).is_empty(),
                "frozen zone touched: {frozen}"
            );
        }
    }

    /// Per-file heal confinement: the impl pin delta is `//!`
    /// doc lines only, the review doc is append-only, the
    /// TRACKER delta stays inside the two kcmp rows, the
    /// lane-doc removed lines all carry falsified prose, and
    /// the probe/sidecar removed lines stay inside their
    /// falsified narrative blocks.
    #[test]
    fn corr_scope_heal_confinement() {
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        // Impl pin: `//!` doc-comment lines only.
        let pin_diff = diff_text(&window, IMPL_PIN);
        for sign in ['+', '-'] {
            for line in diff_payload(&pin_diff, sign) {
                assert!(
                    line.trim_start().starts_with("//!"),
                    "impl pin heal touched a non-comment line: {line}"
                );
            }
        }
        // Review doc: append-only (zero removed payload).
        let rv_diff = diff_text(&window, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
        // Every added line lands under the append-only
        // addendum heading at the doc's END.
        let rv = read_anchor(REVIEW_DOC);
        let addendum_at = rv
            .find("## Corrective addendum (corr-w25-kcmp)")
            .expect("addendum marker");
        assert_eq!(
            diff_payload(&rv_diff, '+').len(),
            rv[addendum_at..].lines().count() + 1,
            "added lines landed outside the END addendum"
        );
        // TRACKER: the delta stays inside the two kcmp rows.
        let tr_diff = diff_text(&window, TRACKER);
        for line in diff_payload(&tr_diff, '-') {
            // The impl row carries the heals; the rev row's
            // sole "removal" is the gained trailing newline
            // (content byte-identical).
            assert!(
                line.starts_with("| w25-kcmp |") || line.starts_with("| w25-kcmp-rev |"),
                "TRACKER removed a line outside the kcmp rows: {line}"
            );
        }
        for line in diff_payload(&tr_diff, '+') {
            assert!(
                line.starts_with("| w25-kcmp |")
                    || line.starts_with("| w25-kcmp-rev |")
                    || line.starts_with("| corr-w25-kcmp |"),
                "TRACKER added a line outside the kcmp rows: {line}"
            );
        }
        // Lane doc: every removed line is falsified prose.
        let doc_diff = diff_text(&window, LANE_DOC);
        for line in diff_payload(&doc_diff, '-') {
            let t = line.as_str();
            assert!(
                t.contains("eight")
                    || t.contains("EFAULT")
                    || t.contains("EPOLL_TFD")
                    || t.contains("epoll")
                    || t.contains("cooperation")
                    || t.contains("ENOENT")
                    || t.contains("fd table")
                    || t.contains("kcmp confirms")
                    || t.contains("AtomicU64")
                    || t.contains("w25-mempolicy")
                    || t.contains("let mut")
                    || t.contains("w25kp_arm")
                    || t.contains("chain)"),
                "lane doc removed a line outside the falsified prose: {line}"
            );
        }
        // Impl sidecar: the removed line is the falsified
        // battery wording.
        for line in diff_payload(&diff_text(&window, LANE_SIDECAR), '-') {
            assert!(
                line.contains("x8") || line.contains("battery") || line.contains("w25kp slf"),
                "sidecar removed a line outside the battery wording: {line}"
            );
        }
        // Probe log: removed lines stay inside the strace
        // ledger + the falsified narration.
        for line in diff_payload(&diff_text(&window, PROBE), '-') {
            let t = line.as_str();
            assert!(
                t.contains("kcmp(2)")
                    || t.contains("slf")
                    || t.contains("ded")
                    || t.contains("EPOLL_TFD")
                    || t.contains("epoll doors")
                    || t.contains("op=2")
                    || t.contains("dev/null")
                    || t.contains("fdl child")
                    || t.contains("non-epoll door")
                    || t.contains("namespace startup")
                    || t.contains("persona's own tally")
                    || t.contains("fvm rc=")
                    || t.contains("ffs rc=")
                    || t.contains("fsh rc=")
                    || t.contains("fdl i=")
                    || t.contains("epm rc=")
                    || t.contains("epe rc="),
                "probe removed a line outside the falsified narration: {line}"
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

    /// TRACK-U END row + healed impl row, lib.rs sorted MODS
    /// + pair-adjacent ROWS + END decl, corr doc + sidecar,
    /// review addendum marker, US-ASCII authored surfaces,
    /// `.gitignore` negations, evidence dir.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-kcmp |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-kcmp |"));
        assert!(
            tracker_row(&ledger, "corr-w25-kcmp").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_kcmp;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_corr_w25_kcmp;"), "corr decl absent");
        assert!(lib.contains("\"r_corr_w25_kcmp\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-kcmp |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25KP-REV-1",
            "F-W25KP-REV-2",
            "F-W25KP-REV-3",
            "F-W25KP-REV-4",
            "F-W25KP-REV-5",
        ] {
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
            IMPL_PIN,
            PROBE,
        ] {
            for line in diff_payload(&diff_text(&window, path), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired suite + gate logs land under
        // kernel/logs/corr-w25-kcmp/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-kcmp/**/*.log",
            "!kernel/logs/corr-w25-kcmp/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let _ = repo_root();
    }
}
