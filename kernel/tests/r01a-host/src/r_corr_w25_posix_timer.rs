//! CORRECTIVE leg -- lane `corr-w25-posix-timer` closing the
//! six findings of the hostile review `rev-w25-posix-timer`
//! (verdict REVISE -- 0c/0M/1m/5n, report
//! `docs/reviews/REVIEW-W25-POSIX-TIMER.md`, merged at
//! `abdd9f93c`; the review's own merge `a64f08bb9` and the
//! integrator heal `c48301e43` are ancestors of this
//! branch). The `defect_{m,n}_w25tm_rev{1..6}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_posix_timer.rs`
//! assert the corrected states. Zero edits to the review pin
//! file and zero edits to the review doc's findings (an
//! append-only `## Corrective addendum (corr-w25-posix-timer)`
//! section closes the report).
//!
//! Findings + closures:
//!  F-W25TM-REV-1 (m) -- seventeen of nineteen checked marks
//!      emitted their counted mark BEFORE the check they
//!      recorded (13 rc marks + the dng/rep/neg/nvr verdict
//!      marks; only dlv/odv checked first), while five
//!      surfaces claimed emit-after-check and the ENOSYS
//!      bound predicted the wrong census. CLOSED by real
//!      fix: every checked mark now emits behind its own
//!      check in `w25-posix-timer-init.c` (the dlv/odv shape
//!      everywhere -- `fail(&ln, "<s>")` inside the abort
//!      branch before the success emit). Happy-path wire
//!      bytes are byte-identical (every recorded rc=0 is
//!      still true at the new emission point), so the frozen
//!      carrier stays the evidence, the five claim surfaces
//!      are TRUE again kept verbatim, and a -ENOSYS `cre`
//!      now really does leave the census at zero armed
//!      stages. The review's dispositions name this fix the
//!      prescribed remedy and require no carrier re-run.
//!  F-W25TM-REV-2 (n) -- the windows were quoted as the wait
//!      budgets ("hold ~85ms so several expirations" /
//!      "85ms masked window coalesced" / "~95ms of live
//!      deliveries"; real spans ~3,640 masked guest-ms, 364 x
//!      10ms, and ~3,603 guest-ms a<b) and `gto`'s comment
//!      called timer_getoverrun "the same overrun count" (it
//!      reads the LATEST delivery's residue -- 3). CLOSED:
//!      init.c + the lane sidecar + the lane doc + the impl
//!      pin header + the TRACK-U row now name the
//!      flush-dominated guest-ms spans with the figures as
//!      budgets, and `gto` is the live latest-delivery read.
//!      The defect pin's doc-side re-anchor asserts the buggy
//!      literal's PRESENCE while its FIXED clause asserts the
//!      same literal's ABSENCE -- unsatisfiable-by-construction
//!      (the F-W25MQ-REV-2 / m-AM34-1 self-contradiction
//!      class): the honest fix lands the pin's red on that
//!      doc re-anchor. Classified integrator-owned in the
//!      corr doc + sidecar + TRACK-U row, never edited.
//!  F-W25TM-REV-3 (n) -- route-2's computed delivery verdict
//!      (COOKIE_B si_value + sno/code) was discarded on all
//!      71 repeating hits, and "si_code -2 on every delivery"
//!      was over-broad. CLOSED: `w25tm_ok_rep` AND-folds each
//!      route-2 hit's siginfo verdict inside the handler and
//!      feeds `rep`'s ok= (the emitted bytes stay identical
//!      since every recorded verdict was ok -- a wrong
//!      COOKIE_B would now fail the leg), and the doc's claim
//!      is re-scoped to the two siginfo-reported route-1
//!      deliveries.
//!  F-W25TM-REV-4 (n) -- stale comments: init.c "one-shot
//!      60ms" + the impl pin's "60ms out" (the real nvr arm
//!      is `it_value.tv_sec = 60` SECONDS) and linux_leg.rs
//!      "emit from inside the guest's signal handler" (the
//!      handler is memory-only; guest main emits). CLOSED:
//!      all three sites match the code -- both linux_leg.rs
//!      sites fixed, and the impl pin's loose "land on the
//!      wire from inside the delivery" line reworded to the
//!      same snapshot shape.
//!  F-W25TM-REV-5 (n) -- the unexercised posix-timer surface
//!      was named nowhere. CLOSED: the lane doc's
//!      "Unexercised surface" section names SIGEV_THREAD_ID,
//!      CLOCK_REALTIME, TIMER_ABSTIME, disarm-by-zero
//!      it_value, getoverrun's 0 path, SIGEV_NONE,
//!      NULL-sigevent (the SIGALRM default), and the one-shot
//!      re-arm variants verbatim.
//!  F-W25TM-REV-6 (n) -- merge `a64f08bb9`'s linux_leg.rs
//!      folded ~70 `}` closers; healed at `c48301e43` before
//!      the reviewed tip. CLOSED by verification on this
//!      tree: the heal subject, the x2 union arms (w25tm
//!      ini/all + w25ac fil/arm + w25ax kid), both done
//!      prints, and the naive brace delta are re-derived.
//!
//! Corr doc `docs/tracku/CORR_W25_POSIX_TIMER.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-posix-timer.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-posix-timer/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_posix_timer.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_posix_timer.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_posix_timer.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-POSIX-TIMER.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_POSIX_TIMER.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-posix-timer.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_POSIX_TIMER.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-posix-timer.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-posix-timer/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-posix-timer-init.c";
    const LOADER_RS: &str = "init/src/loader.rs";
    const MARK: &str = "corr-w25-posix-timer";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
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

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..HEAD");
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

    /// `git` output helper for rev lookups.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    // === F-W25TM-REV-1: every checked mark emits behind its
    //        own check (the dlv/odv shape everywhere), the
    //        five claim surfaces stay verbatim (now TRUE),
    //        and the frozen carrier is still the evidence.

    /// Re-derived by real fix: all thirteen rc-checked marks
    /// emit after their `fail(&ln, "<s>")` abort branch and
    /// the four verdict marks (dng/rep/neg/nvr) emit after
    /// their verdict checks -- emit-before-check count is
    /// zero. The dlv/odv controls keep their check-first
    /// shape. The five emit-after-check claims are retained
    /// verbatim (they are now true), and the ENOSYS bound
    /// text is retained (now true: a `fail cre` posts no
    /// counted `w25tm cre ` mark, so the census records zero
    /// armed stages). The recorded carrier stays honest
    /// verbatim -- zero `w25tm fail` marks and every mark
    /// line still byte-present in the frozen log.
    #[test]
    fn corr_rev1_emit_after_check_everywhere() {
        let c = read_anchor(INIT_C);
        for (emit, check) in [
            ("w25tm ins rc=", "fail(&ln, \"ins\")"),
            ("w25tm cre rc=", "fail(&ln, \"cre\")"),
            ("w25tm arm rc=", "fail(&ln, \"arm\")"),
            ("w25tm gta rc=", "fail(&ln, \"gta\")"),
            ("w25tm gtz rc=", "fail(&ln, \"gtz\")"),
            ("w25tm blk rc=", "fail(&ln, \"blk\")"),
            ("w25tm rm2 rc=", "fail(&ln, \"rm2\")"),
            ("w25tm unb rc=", "fail(&ln, \"unb\")"),
            ("w25tm gto rc=", "fail(&ln, \"gto\")"),
            ("w25tm del rc=", "fail(&ln, \"del\")"),
            ("w25tm cr2 rc=", "fail(&ln, \"cr2\")"),
            ("w25tm rp2 rc=", "fail(&ln, \"rp2\")"),
            ("w25tm dl2 rc=", "fail(&ln, \"dl2\")"),
            ("w25tm dng n=", "fail(&ln, \"dng\")"),
            ("w25tm rep n=", "fail(&ln, \"rep\")"),
            ("w25tm neg n=", "fail(&ln, \"neg\")"),
            ("w25tm nvr fz=", "if (!ok_nvr)"),
        ] {
            let ei = line_idx(&c, emit);
            let ci = line_idx(&c, check);
            assert!(ei > ci, "{emit} still emits before {check}");
        }
        // The clean controls keep their shape.
        assert!(line_idx(&c, "if (w25tm_hit[1] < 1)") < line_idx(&c, "w25tm dlv sig="));
        assert!(line_idx(&c, "if (w25tm_hit[1] < 2)") < line_idx(&c, "w25tm odv sig="));
        // The claim surfaces stand verbatim -- now true.
        assert!(c.contains("mark emits only after its own rc"));
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("emits its counted mark only after its rc"));
        let sc = read_anchor(LANE_SIDECAR);
        assert!(sc.contains("emits only after its own rc check"));
        let pin = read_anchor(IMPL_PIN);
        assert!(pin.contains("emits ONLY after its stage's rc check"));
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-posix-timer");
        assert!(row.contains("emits ONLY after its rc check"));
        // The ENOSYS bound text stands -- now true.
        assert!(doc.contains("census recording zero armed stages"));
        assert!(pin.contains("records zero armed stages"));
        // The frozen carrier is still the evidence: zero fail
        // marks and the verbatim mark chain intact.
        let log = read_anchor(LOG);
        assert_eq!(log.matches("w25tm fail").count(), 0);
        for needle in [
            "w25tm all ins=1 cre=1 arm=1 gta=1 dlv=1 hdl=1 gtz=1 blk=1 rm2=1 unb=1 odv=1 gto=1 del=1 dng=1 cr2=1 rp2=1 rep=1 dl2=1 neg=1 nvr=1 ok=1",
            "w25tm done: ini=1 ins=1 cre=1 arm=1 gta=1 dlv=1 hdl=1 gtz=1 blk=1 rm2=1 unb=1 odv=1 gto=1 del=1 dng=1 cr2=1 rp2=1 rep=1 dl2=1 neg=1 nvr=1 all=1",
        ] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
    }

    // === F-W25TM-REV-2: the windows are named as
    //        flush-dominated guest-ms spans with the wait
    //        arguments as budgets; getoverrun is the live
    //        latest-delivery read. The defect pin's doc
    //        re-anchor asserts the buggy literal's PRESENCE
    //        where its FIXED clause asserts ABSENCE -- the
    //        unsatisfiable-by-construction class (integrator-
    //        owned; the frozen review pin file is never
    //        edited).

    /// Re-derived: the code comment keeps the honest "hold
    /// ~85ms" budget wording but drops the
    /// budget-attribution clause; the sidecar keeps the
    /// "85ms masked window" label while naming the real
    /// ~3,640 guest-ms span; the doc names the ~3,603
    /// guest-ms rep span and drops the "~95ms of live
    /// deliveries" phrasing; `gto` is the live
    /// latest-delivery overrun read everywhere. The
    /// contradictory doc-side needle pair is recorded
    /// verbatim in the corr doc + sidecar so the pin's red
    /// class is named.
    #[test]
    fn corr_rev2_windows_named_flush_dominated() {
        let c = read_anchor(INIT_C);
        assert!(c.contains("hold ~85ms"), "budget wording drifted");
        assert!(!c.contains("hold ~85ms so several expirations"));
        assert!(c.contains("wait budget") && c.contains("3,640"));
        assert!(c.contains("3,603"));
        assert!(c.contains("LATEST delivery"));
        assert!(!c.contains("read of the same overrun count"));
        let sc = read_anchor(LANE_SIDECAR);
        assert!(sc.contains("85ms masked window"));
        assert!(!sc.contains("85ms masked window coalesced"));
        assert!(sc.contains("3,640"));
        let doc = read_anchor(LANE_DOC);
        assert!(!doc.contains("~95ms of live deliveries"));
        assert!(doc.contains("3,603"));
        assert!(doc.contains("LATEST delivery"));
        let pin = read_anchor(IMPL_PIN);
        assert!(pin.contains("wait budget") && pin.contains("3,640"));
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-posix-timer");
        assert!(row.contains("wait budget") && row.contains("3,640"));
        // The frozen carrier stays the evidence for the real
        // numbers: odv's latched 364 and gto's live 3.
        let log = read_anchor(LOG);
        let odv = log
            .lines()
            .find(|l| l.contains("w25tm odv sig="))
            .expect("odv line");
        assert!(odv.contains("ovr=364"), "odv overrun not 364");
        let gto = log
            .lines()
            .find(|l| l.contains("w25tm gto rc="))
            .expect("gto line");
        assert!(gto.contains("gto=3"), "gto live read not 3");
        // The pin-shape class is named on the corr surfaces.
        let corr = read_anchor(CORR_DOC);
        assert!(
            corr.contains("unsatisfiable-by-construction") || corr.contains("unsatisfiable by"),
            "corr doc does not name the pin-shape class"
        );
        let side = read_anchor(SIDECAR);
        assert!(
            side.contains("unsatisfiable"),
            "sidecar does not classify the pin-shape red"
        );
    }

    // === F-W25TM-REV-3: the route-2 siginfo verdict is
    //        latched (AND-folded into rep's ok=) and the doc
    //        claim is scoped to the reported deliveries.

    /// Re-derived: the handler's route-2 branch folds each
    /// hit's siginfo verdict into `w25tm_ok_rep` (the latch
    /// is declared, primed before the route arm, and folded
    /// into `rep`'s ok=), and the doc no longer claims
    /// si_code on every delivery.
    #[test]
    fn corr_rev3_route2_verdict_latched() {
        let c = read_anchor(INIT_C);
        assert!(c.contains("w25tm_ok_dlv, w25tm_ok_odv, w25tm_ok_rep"));
        let h_at = c.find("route == 2").expect("route-2 branch missing");
        let region = &c[h_at..h_at + 400];
        assert!(region.contains("w25tm_tn = now"));
        assert!(region.contains("w25tm_ok_rep &= ok"));
        // The latch is primed before route 2 arms and folded
        // into rep's verdict.
        assert!(line_idx(&c, "w25tm_ok_rep = 1") < line_idx(&c, "w25tm_route = 2"));
        assert!(
            c.contains("w25tm_hit[2] >= 2 && w25tm_tn >= w25tm_t0 &&\n              w25tm_ok_rep")
        );
        let doc = read_anchor(LANE_DOC);
        assert!(!doc.contains("every delivery"));
        assert!(doc.contains("siginfo-reported delivery"));
    }

    // === F-W25TM-REV-4: the three stale comments match the
    //        code they describe.

    /// Re-derived: init.c's nvr header says 60 SECONDS (the
    /// real `it_value.tv_sec = 60` arm is re-anchored), the
    /// impl pin header says 60 SECONDS out and its delivery
    /// line names the snapshot shape, and both linux_leg.rs
    /// sites credit guest main with printing dlv/hdl/odv from
    /// the handler's memory-only snapshots.
    #[test]
    fn corr_rev4_comments_match_code() {
        let c = read_anchor(INIT_C);
        assert!(c.contains("its.it_value.tv_sec = 60"));
        assert!(!c.contains("one-shot 60ms"));
        assert!(c.contains("one-shot 60 SECONDS"));
        let pin = read_anchor(IMPL_PIN);
        assert!(!pin.contains("60ms out"));
        assert!(!pin.contains("60ms "));
        assert!(pin.contains("60 SECONDS out"));
        assert!(!pin.contains("land on\n//! the wire from inside the delivery"));
        let leg = read_anchor(LEG_RS);
        assert!(!leg.contains("emit from inside the guest's signal handler"));
        assert!(leg.contains("printed by guest main"));
        assert!(leg.contains("memory-only"));
    }

    // === F-W25TM-REV-5: the lane doc names the unexercised
    //        posix-timer surface verbatim.

    /// Re-derived: the doc carries an "Unexercised surface"
    /// section naming every headline op the review listed.
    #[test]
    fn corr_rev5_unexercised_surface_named() {
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("Unexercised surface"));
        for op in [
            "SIGEV_THREAD_ID",
            "CLOCK_REALTIME",
            "TIMER_ABSTIME",
            "SIGEV_NONE",
            "sigevent",
            "SIGALRM",
            "disarm-by-zero",
            "re-arm",
        ] {
            assert!(doc.contains(op), "doc omits unexercised {op}");
        }
    }

    // === F-W25TM-REV-6: the merge-heal state is verified on
    //        this tree (healed at c48301e43, guarded by the
    //        defect pin).

    /// Re-derived: the heal commit is in history, the union
    /// carries every w25tm + w25ac + w25ax arm at both scan
    /// sites, both done prints exist, and the file is not
    /// folded again (naive brace delta inside the guard).
    #[test]
    fn corr_rev6_merge_heal_integrity_verified() {
        let subject = git_out(&["log", "-1", "--format=%s", "c48301e43"]);
        assert!(subject.contains("re-resolve linux_leg.rs"));
        let leg = read_anchor(LEG_RS);
        for needle in [
            "w25tm ini ",
            "w25tm all ",
            "w25ac fil ",
            "w25ac arm ",
            "w25ax kid ",
        ] {
            let arm = format!("contains(\"{needle}\")");
            assert_eq!(
                leg.matches(&arm).count(),
                2,
                "union arm {needle:?} not at both sites"
            );
        }
        assert!(leg.contains("w25ac done:"));
        assert!(leg.contains("w25tm done:"));
        let opens = leg.matches('{').count() as i64;
        let closes = leg.matches('}').count() as i64;
        assert!(
            (opens - closes).abs() <= 2,
            "linux_leg.rs brace delta {opens}-{closes} looks folded again"
        );
    }

    // === The six defect pins + finding ids are intact; the
    //        addendum closes exactly the six findings
    //        append-only.

    /// The six `defect_{m,n}_w25tm_revN` pin names exist
    /// verbatim in the frozen review pin file, the six finding
    /// ids exist in the review doc, the append-only corrective
    /// addendum marks every finding CLOSED with the "Defect
    /// pins:" paragraph present, and the doc's pre-addendum
    /// text is byte-identical to the merge-base's (zero edits
    /// to the findings).
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25tm_rev1_emit_before_check_everywhere",
            "defect_n_w25tm_rev2_window_phrasing_underestimates",
            "defect_n_w25tm_rev3_route2_siginfo_unverified",
            "defect_n_w25tm_rev4_stale_comments",
            "defect_n_w25tm_rev5_unexercised_surface_unnamed",
            "defect_n_w25tm_rev6_merge_heal_integrity",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25TM-REV-1",
            "F-W25TM-REV-2",
            "F-W25TM-REV-3",
            "F-W25TM-REV-4",
            "F-W25TM-REV-5",
            "F-W25TM-REV-6",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-posix-timer)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            6,
            "the addendum must close exactly the six findings"
        );
        assert!(addendum.contains("Defect pins:"));
        // Append-only: the pre-addendum text is identical to
        // the merge-base's whole doc.
        let base = "d6297e9ad504b848aee8bed7129738a34ffc2fb2"; /* heal (w25-heal-mechanical, AMBIENT_RED L970): merge_base() -> d6297e9ad -- frozen base: live merge-base moved past the lane cut */
        let orig = git_out(&["show", &format!("{base}:{REVIEW_DOC}")]);
        let prefix = doc
            .split("## Corrective addendum (corr-w25-posix-timer)")
            .next()
            .unwrap();
        assert_eq!(
            orig.trim_end(),
            prefix.trim_end(),
            "the review doc's findings text was edited"
        );
    }

    // === Scope guard: the lane delta carries exactly the
    //        declared surfaces.

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`/`shared`/`libveridian` bytes; `init` is
    /// exactly the loader.rs provenance append; `vmm_smoke` is
    /// exactly the F-4 linux_leg.rs comment surface; `tools`
    /// is exactly the F-1/F-2/F-3 site
    /// `w25-posix-timer-init.c`; the frozen review pin file is
    /// byte-identical; the review doc carries only the
    /// append-only addendum; every other touched path is a
    /// declared record surface.
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for dir in ["kernel/src", "shared", "libveridian"] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        assert_eq!(
            diff_names(&base, &["init"]),
            vec![LOADER_RS.to_string()],
            "init delta must be exactly the loader.rs provenance"
        );
        assert_eq!(
            diff_names(&base, &["vmm_smoke"]),
            vec![LEG_RS.to_string()],
            "vmm_smoke delta must be exactly the F-4 comment site"
        );
        assert_eq!(
            diff_names(&base, &["tools"]),
            vec![INIT_C.to_string()],
            "tools delta must be exactly the F-1/F-2/F-3 site"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        let declared = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/reviews/REVIEW-W25-POSIX-TIMER.md",
            "docs/tracku/CORR_W25_POSIX_TIMER.md",
            "docs/tracku/W25_POSIX_TIMER.md",
            "kernel/logs/solo-integration/corr-w25-posix-timer.cmd.txt",
            "kernel/logs/solo-integration/w25-posix-timer.cmd.txt",
            "kernel/tests/r01a-host/src/lib.rs",
            IMPL_PIN,
            SELF_RS,
            INIT_C,
            LEG_RS,
            LOADER_RS,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str())
                    || f.starts_with("kernel/logs/corr-w25-posix-timer/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc, sidecar, US-ASCII on every authored file, the
    /// review addendum marked, and the `.gitignore` negations
    /// for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-posix-timer |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-posix-timer |"));
        assert!(
            tracker_row(&ledger, "w25-posix-timer").is_ascii()
                && tracker_row(&ledger, "corr-w25-posix-timer").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_posix_timer;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_posix_timer;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_posix_timer\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-posix-timer |\""), "ROWS admit");
        // Sorted MODS insert between the posix-mq and pthread
        // corr mods.
        let prev = line_idx(&lib, "\"r_corr_w25_posix_mq\"");
        let mine = line_idx(&lib, "\"r_corr_w25_posix_timer\"");
        let next = line_idx(&lib, "\"r_corr_w25_pthread\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: after the rev row, before the
        // next impl row.
        let rev_row = line_idx(&lib, "\"| w25-posix-timer-rev |\"");
        let corr_row = line_idx(&lib, "\"| corr-w25-posix-timer |\"");
        let pl_row = line_idx(&lib, "\"| w25-process-lifecycle |\"");
        assert!(
            rev_row < corr_row && corr_row < pl_row,
            "ROWS insert not pair-adjacent"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25TM-REV-1",
            "F-W25TM-REV-2",
            "F-W25TM-REV-3",
            "F-W25TM-REV-4",
            "F-W25TM-REV-5",
            "F-W25TM-REV-6",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on the surfaces this lane authors
        // end-to-end (TRACKER/LEG_RS/LOADER_RS/LIB carry
        // pre-existing non-ASCII elsewhere; the row-level
        // asserts above cover this lane's authored rows).
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            SIDECAR,
            LANE_SIDECAR,
            INIT_C,
            IMPL_PIN,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-posix-timer/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-posix-timer/**/*.log",
            "!kernel/logs/corr-w25-posix-timer/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
