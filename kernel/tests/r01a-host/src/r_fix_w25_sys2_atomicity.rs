//! FIX leg -- lane `w25-sys2-atomicity` (branched off
//! `origin/wave1/integration` tip `b3b345ca5`): three P1
//! commit-then-fallible-effect defects in the syscall
//! dispatcher close here. Same class in all three -- an
//! index-only effect is ordered wrong against the
//! generation-checked commit it names, so a slot recycled
//! inside the window takes (or loses) the stale effect.
//!
//!  F-SYS2-1 (P1, SYS_TCB_SUSPEND arm +
//!      sched/scheduler.rs): the door unlinked the target
//!      from every IPC queue BEFORE `suspend_thread` -- a
//!      stale-generation refusal still destroyed the
//!      waiter's queue position -- and the unlink itself
//!      was index-only, so a slot recycled between the
//!      cap probe and the unlink lost the new
//!      incarnation's wait. FIX: `suspend_thread` commits
//!      first (generation-checked, fallible); on `Ok` the
//!      door unlinks through the new
//!      `remove_thread_from_ipc_queues_if_generation`,
//!      which re-verifies the incumbent generation before
//!      sweeping. The same pin rides suspend's own
//!      post-hold unlink (`unlink_ipc_gen` capture) and
//!      both of `delete_thread_impl`'s purges (the
//!      `dead_generation` pin it already captured).
//!  F-SYS2-5 (P1, 21 commit->unblock sites + 4 refused-
//!      sender sweeps): every IPC commit path that wakes a
//!      peer called index-only `unblock_thread` -- between
//!      the generation-checked commit and the wake the
//!      slot can recycle and the stale wake lands on the
//!      wrong incarnation. FIX: all 21 sites call
//!      `unblock_thread_if_generation` threading the
//!      committed peer's generation (the reply leg's
//!      `ReplyLeg::Delivered` now carries the generation
//!      out so its settle wakes pin too); the four
//!      `refused_senders` sweeps -- which dequeue by index
//!      and hold no generation -- wake through the new
//!      `unblock_thread_if_pending_send_error`, which
//!      re-verifies the per-incarnation stamp the sweep
//!      itself installed inside the same THREADS hold that
//!      flips Ready (`unblock_thread_inner_pred`'s `admit`
//!      gate, ordered between the gen re-check and the
//!      dying gate).
//!  F-SYS2-6 (P1, SYS_VSPACE_MAP_ANON Err arm): the arm
//!      freed the data frame on ANY `map_page` error, but
//!      `"map shootdown failed; mapping rolled back"`
//!      leaves a possibly-live stale remote TLB leaf to
//!      `phys` -- freeing hands a translatable page to the
//!      next owner. FIX: the arm classifies via
//!      `map_page_err_unproven_shootdown` -- the shootdown
//!      string plus every unrecognized error classifies
//!      uncertain (fail-closed retain); proven-safe errors
//!      (the pre-leaf-publish set) free as before. The
//!      uncertain arm retains the frame and tombstones the
//!      vspace registration (`note_vspace_destroyed`) --
//!      the F-DMA-1/3/4 quarantine mirror: frames
//!      retained, space flagged, error returned.
//!
//! Evidence ceiling (honest bound): the pins assert the
//! fixed sequencing on source plus the full-crate
//! `cargo check -p veridian-kernel` compile and the
//! abi-freeze gate; no QEMU leg is in this lane's grant.
//! The generation re-check and the queue unlink are
//! split-lock (CAP_SPACE post-hold discipline) -- the
//! residual check->unlink gap is disclosed in the lane
//! doc. Two abi.rs notification-door wakes stay
//! index-only (out of grant; disclosed, not converted).
//!
//! kernel/src grant: syscall/mod.rs (suspend arm ordering,
//! 25 wake sites, ReplyLeg gen tuple, MAP_ANON classify,
//! `map_page_err_unproven_shootdown`), sched/scheduler.rs
//! (the two new pinned doors, `unblock_thread_inner_pred`,
//! the suspend/delete unlink guards). Lane doc
//! `docs/tracku/FIX_W25_SYS2_ATOMICITY.md`; sidecar
//! `kernel/logs/solo-integration/fix-w25-sys2-atomicity.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_sys2_atomicity.rs";
    /// The lane's own content head -- pins diff the literal
    /// lane window `b3b345ca5..LANE_HEAD`, never a moving
    /// HEAD or a merge-base.
    const LANE_HEAD: &str = "f5cfae907f2ec7a6f1145e733cfcbe41218c1166";
    const BASE: &str = "b3b345ca5";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const SCHED_RS: &str = "kernel/src/sched/scheduler.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_SYS2_ATOMICITY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-sys2-atomicity.cmd.txt";
    const MARK: &str = "sys2-atomicity";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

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

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-SYS2-1: suspend commits before the unlink; the
    //        unlink is generation-pinned.

    /// The SYS_TCB_SUSPEND arm suspends first, then unlinks
    /// on success through the generation-pinned door -- the
    /// index-only pre-suspend sweep is gone.
    #[test]
    fn f_sys2_1_suspend_commits_before_unlink() {
        let sys = flat(&read_anchor(SYSCALL_RS));
        let arm_at = sys.find("SYS_TCB_SUSPEND=>{").expect("suspend arm gone");
        let arm = &sys[arm_at..(arm_at + 2600).min(sys.len())];
        let susp = arm
            .find("scheduler::suspend_thread(target_idx,Some(target_gen))")
            .expect("the suspend call moved");
        let unlink = arm
            .find("remove_thread_from_ipc_queues_if_generation(target_idx,target_gen")
            .expect("the gen-pinned post-suspend unlink missing");
        assert!(
            susp < unlink,
            "the unlink no longer rides the post-commit generation pin"
        );
        assert!(
            !arm.contains("cap::space::remove_thread_from_ipc_queues(target_idx)"),
            "the index-only pre-suspend unlink survives"
        );
    }

    /// The pinned door re-verifies the incumbent generation
    /// before the cap-space sweep, and both in-scheduler
    /// sweeps (suspend's post-hold unlink, delete's two
    /// purges) ride their captured generation.
    #[test]
    fn f_sys2_1_unlink_generation_pinned() {
        let sched = flat(&read_anchor(SCHED_RS));
        assert!(
            sched.contains(
                "pubfnremove_thread_from_ipc_queues_if_generation(thread_idx:usize,generation:u64)"
            ),
            "the gen-pinned unlink door moved"
        );
        let door_at = sched
            .find("pubfnremove_thread_from_ipc_queues_if_generation")
            .unwrap();
        let door = &sched[door_at..(door_at + 1500).min(sched.len())];
        assert!(
            door.contains("entry.tcb.generation==generation"),
            "the door no longer re-verifies the incarnation"
        );
        assert!(
            door.contains("crate::cap::space::remove_thread_from_ipc_queues(thread_idx);"),
            "the door lost its sweep delegate"
        );
        // suspend_thread's own post-hold unlink is gen-guarded:
        // the blocked arm captures the incumbent's generation
        // beside `unlink_ipc_waiter`, the sweep re-checks it.
        let susp_at = sched.find("pubfnsuspend_thread(").unwrap();
        let susp = &sched[susp_at..(susp_at + 6000).min(sched.len())];
        assert!(susp.contains("unlink_ipc_waiter=true;"));
        assert!(
            susp.contains("unlink_ipc_gen=entry.tcb.generation;"),
            "the unlink lost its incarnation capture"
        );
        assert!(
            susp.contains("entry.tcb.generation==unlink_ipc_gen"),
            "the post-hold unlink lost its incarnation re-check"
        );
        // delete_thread_impl's two purge legs ride the
        // tombstoned incarnation beside the six pre-existing
        // `generation == dead_generation` arm reads.
        assert_eq!(
            sched
                .matches("entry.tcb.generation==dead_generation")
                .count(),
            8,
            "a delete-side purge lost its dead-incarnation pin"
        );
    }

    // === F-SYS2-5: every commit->unblock wake is pinned --
    //        by generation or by the refused-stamp admit gate.

    /// Zero index-only `unblock_thread(` in syscall/mod.rs;
    /// the 21 commit wakes are gen-pinned and the four
    /// refused-sender sweeps ride the stamp-pinned door.
    #[test]
    fn f_sys2_5_zero_bare_commit_unblock() {
        let sys = flat(&read_anchor(SYSCALL_RS));
        assert_eq!(
            sys.matches("scheduler::unblock_thread(").count(),
            0,
            "an index-only commit->unblock wake survives"
        );
        for (needle, want) in [
            (
                "scheduler::unblock_thread_if_generation(receiver.idx,receiver.generation);",
                2usize,
            ),
            (
                "scheduler::unblock_thread_if_generation(sender_idx,sender.generation);",
                8,
            ),
            ("scheduler::unblock_thread_if_generation(rx_idx,rx_gen);", 2),
            ("scheduler::unblock_thread_if_generation(tx_idx,tx_gen);", 7),
            ("scheduler::unblock_thread_if_generation(next_idx,next_gen);", 1),
            ("scheduler::unblock_thread_if_generation(sender_idx,sender_gen);", 1),
            (
                "scheduler::unblock_thread_if_pending_send_error(refused_idx,SYS_ERR_IPC_NO_RECV_SLOTS);",
                4,
            ),
        ] {
            let got = sys.matches(needle).count();
            assert_eq!(got, want, "commit-wake site census drifted: {needle}");
        }
        // The reply verdict carries the generation out of the
        // commit -- every Delivered settle wake pins.
        assert!(
            sys.contains("Delivered(usize,u64),"),
            "the reply verdict lost its generation"
        );
        assert_eq!(
            sys.matches("ReplyLeg::Delivered(tx_idx,tx_gen)").count(),
            3,
            "a Delivered arm dropped the generation"
        );
    }

    /// The stamp-pinned door exists and its admit predicate
    /// sits between the generation re-check and the dying
    /// gate inside the pred inner.
    #[test]
    fn f_sys2_5_stamped_door_and_admit_gate() {
        let sched = flat(&read_anchor(SCHED_RS));
        assert!(
            sched.contains(
                "pubfnunblock_thread_if_pending_send_error(thread_idx:usize,expected_error:u64)"
            ),
            "the stamp-pinned door moved"
        );
        assert!(
            sched.contains("tcb.pending_send_error==Some(expected_error)"),
            "the door lost its stamp re-check"
        );
        let pred_at = sched.find("fnunblock_thread_inner_pred(").unwrap();
        let pred = &sched[pred_at..(pred_at + 4000).min(sched.len())];
        let gen_at = pred
            .find("entry.tcb.generation!=expected_gen")
            .expect("the incarnation re-check moved");
        let admit_at = pred
            .find("if!admit(&entry.tcb){break;}")
            .expect("the admit gate moved");
        let dying_at = pred
            .find("ifentry.tcb.dying{break;}")
            .expect("the dying gate moved");
        assert!(
            gen_at < admit_at && admit_at < dying_at,
            "admit gate ordering drifted (gen < admit < dying)"
        );
        // The index-only inner delegates to the pred inner --
        // callers keep the pre-existing doors.
        assert!(sched.contains("unblock_thread_inner_pred(thread_idx,expected_generation,|_|true)"));
    }

    // === F-SYS2-6: the MAP_ANON Err arm classifies --
    //        uncertain retains the frame and quarantines the
    //        vspace; proven-safe frees as before.

    #[test]
    fn f_sys2_6_uncertain_err_retains_and_quarantines() {
        let sys = flat(&read_anchor(SYSCALL_RS));
        let anon_at = sys.find("SYS_VSPACE_MAP_ANON=>{").expect("anon arm gone");
        let anon = &sys[anon_at..(anon_at + 16000).min(sys.len())];
        let err_arm = anon
            .find("ifletErr(map_err)=vmm.map_page(VirtAddr::new(v),phys,pte_flags)")
            .expect("the classified Err arm moved");
        let tail = &anon[err_arm..];
        let cls = tail
            .find("map_page_err_unproven_shootdown(map_err)")
            .expect("the error classifier call missing");
        let quar = tail
            .find("note_vspace_destroyed(caller_root,caller_gen)")
            .expect("the vspace quarantine tombstone missing");
        let free = tail
            .find("PMM.lock().free(phys,0)")
            .expect("the proven-safe free moved");
        let rb = tail
            .find("rollback(mapped,&mutvmm)")
            .expect("the rollback moved");
        assert!(
            cls < quar && quar < free && free < rb,
            "the Err arm's classify->quarantine/free ordering drifted"
        );
        // The classifier names the uncertain string (the literal
        // sits in the MAP_ERR_SHOOTDOWN_UNPROVEN const beside the
        // proven-safe set), and defaults unrecognized errors to
        // retain (fail-closed).
        let clsfn_at = sys
            .find("fnmap_page_err_unproven_shootdown(err:&'staticstr)->bool")
            .expect("the classifier moved");
        let clsfn = &sys[clsfn_at..(clsfn_at + 1600).min(sys.len())];
        assert!(
            sys.contains("\"mapshootdownfailed;mappingrolledback\""),
            "the shootdown error literal moved"
        );
        assert!(
            clsfn.contains("MAP_ERR_PROVEN_SAFE"),
            "the proven-safe set dropped out of the classifier"
        );
        assert!(
            clsfn.contains("err==MAP_ERR_SHOOTDOWN_UNPROVEN||!MAP_ERR_PROVEN_SAFE.contains(&err)"),
            "the classifier lost its fail-closed default"
        );
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3
    //        admits, lane doc + sidecar exist, authored
    //        surfaces US-ASCII, scope guard.

    /// kernel/src bytes are limited to the two grant files;
    /// the seven sibling pins re-aimed for the fixed shapes
    /// sit in the declared list beside the ABI-freeze
    /// amendment records; zero production bytes elsewhere;
    /// every authored file on a declared surface.
    #[test]
    fn fix_scope_defect_sites_only() {
        let base = BASE;
        let mut ksrc = diff_names(base, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![SCHED_RS.to_string(), SYSCALL_RS.to_string()],
            "kernel/src delta beyond the grant: {ksrc:?}"
        );
        // Zero production bytes outside kernel/src.
        for dir in ["shared", "libveridian", "init", "pm", "tools", "vmm_smoke"] {
            let names = diff_names(base, &[dir]);
            assert!(names.is_empty(), "lane authored {dir} bytes: {names:?}");
        }
        // The TRACKER delta adds only this lane's END row.
        let range = format!("{base}..{LANE_HEAD}");
        for l in git(&["diff", "-U0", range.as_str(), "--", TRACKER]).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| w25-sys2-atomicity |"),
                        "TRACKER delta touched another row: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces: the
        // grant pair, the records surfaces, and the seven
        // sibling pins whose pre-fix-shape needles were
        // re-aimed (each carries a `Re-aim (w25-sys2-atomicity)`
        // tag -- see the lane doc's re-aim table).
        let declared = [
            SCHED_RS,
            SYSCALL_RS,
            TRACKER,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            SIDECAR,
            ".gitignore",
            "docs/ring0/ABI-FREEZE-1.0.md",
            "conformance/abi-freeze-1.0.manifest.txt",
            "kernel/tests/r01a-host/src/r_sched_audit1.rs",
            "kernel/tests/r01a-host/src/r_ipc_rev1.rs",
            "kernel/tests/r01a-host/src/r_ipc_audit1.rs",
            "kernel/tests/r01a-host/src/r_rev_ipc_fase3.rs",
            "kernel/tests/r01a-host/src/r_ipc_fase3.rs",
            "kernel/tests/r01a-host/src/r_ulib_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_w1_reclaim_thread.rs",
        ];
        for f in diff_names(base, &["."]) {
            if f.starts_with("kernel/logs/fix-w25-sys2-atomicity/") {
                continue;
            }
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-sys2-atomicity |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, "w25-sys2-atomicity");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_sys2_atomicity;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_sys2_atomicity;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_sys2_atomicity\""), "MODS admit");
        assert!(lib.contains("\"| w25-sys2-atomicity |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_w25_irq_kick_wedge" <
        // "r_fix_w25_sys2_atomicity" < "r_fix_vmm_destroy"
        // (the w25 family block).
        let mine = line_idx(&lib, "\"r_fix_w25_sys2_atomicity\"");
        let prev = line_idx(&lib, "\"r_fix_w25_irq_kick_wedge\"");
        let next = line_idx(&lib, "\"r_fix_vmm_destroy\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| corr-w25-syncfs |" <
        // "| w25-sys2-atomicity |" < "| w25-syslog-kmsg |".
        let my_row = line_idx(&lib, "\"| w25-sys2-atomicity |\"");
        let prev_row = line_idx(&lib, "\"| corr-w25-syncfs |\"");
        let next_row = line_idx(&lib, "\"| w25-syslog-kmsg |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let doc = read_anchor(LANE_DOC);
        for id in ["F-SYS2-1", "F-SYS2-5", "F-SYS2-6", MARK] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_w25_sys2_atomicity") || l.contains(MARK))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
