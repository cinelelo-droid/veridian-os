//! Lane `corr/class-3-r3` (r_class3_r3_corr): the corrective closing
//! REVIEW-CLASS3-R2 (`docs/reviews/REVIEW-CLASS3-R2.md`, verdict REVISE
//! 0c/0M/1m/2n on merged base `7a5712d4`, review branch
//! `rev/class-3-r2` @935d5b73). Doc `docs/corr/CLASS3-R3-CORRECTIVE.md`;
//! commit `class3-r3-corr: ×N`.
//!
//! R-CLASS3-R2-1 (m) — CLOSED: the sweep's `dying && Inactive` reap
//!      arm is now committed-gated —
//!      `Some(entry) if entry.tcb.dying && entry.tcb.state ==
//!      ThreadState::Inactive && *committed =>` — so a deleter's T2
//!      mark + the victim's own tick-park can no longer manufacture
//!      the reap shape over a still-speculative record inside the
//!      mark→erase span. Skipping is always correct: the deleter's
//!      own erase+release (or a refusal's restore) drains the
//!      speculative row.
//! R-CLASS3-R2-2 (n) — CLOSED: `release_pending_exit` is keyed on the
//!      occupant triple `(idx, vspace, vspace_generation)` — the same
//!      identity the reaper's consume and the fail-closed restores
//!      key on — so a recycled index's fresh speculative record
//!      survives the stale drain across the erase→release gap. The
//!      door call passes the erased occupant's captured
//!      `(vspace_root, vspace_generation)`; the exit-failure rollback
//!      passes the exit's own `(own_vspace, own_vspace_generation)`.
//! R-CLASS3-R2-3 (n) — CLOSED: `match reaping`'s `true` arm now stamps
//!      `KILLED | EXIT_REASON_KERNEL_TEARDOWN` inside the same
//!      CQ+THREADS erase hold (the stamp-then-erase shape intact).
//!      `record_exit_status` is first-terminal-wins, so the reaper
//!      stamp is a no-op whenever the victim's EXITED/FAULTED record
//!      already stands and covers exactly the commit→stamp window
//!      where a reaper erase wins the race.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const DOC: &str = "docs/corr/CLASS3-R3-CORRECTIVE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class3-r3-corr.cmd.txt";
    const REVIEW: &str = "docs/reviews/REVIEW-CLASS3-R2.md";
    const DEFECT_PINS: &str = "kernel/tests/r01a-host/src/r_class3_r2_rev1.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// R-CLASS3-R2-1 (fix truth): the `dying && Inactive` arm consults
    /// `*committed`; the ungated form is gone; the `!dying &&` sibling,
    /// the `None if *committed` incumbent arm, and the conservative
    /// `_ => None` skip are intact.
    #[test]
    fn r2_1_sweep_arm_committed_gated() {
        let sched = read_anchor(SCHED);
        let sweep = sched
            .find("let due: [(usize, crate::mm::address::PhysAddr, u64, bool); 8] = {")
            .expect("sweep due-snapshot gone");
        let tail = &sched[sweep..];
        assert!(
            tail.contains(
                "Some(entry) if entry.tcb.dying && entry.tcb.state == ThreadState::Inactive && *committed =>"
            ),
            "committed gate missing from the dying+Inactive reap arm"
        );
        assert!(
            !tail.contains(
                "Some(entry) if entry.tcb.dying && entry.tcb.state == ThreadState::Inactive =>"
            ),
            "ungated dying+Inactive reap arm resurfaced"
        );
        assert!(
            tail.contains("Some(entry) if !entry.tcb.dying && *committed => Some(None)"),
            "stale-committed drain arm gone"
        );
        assert!(
            tail.contains("None if *committed => Some(None)"),
            "committed-gated erased-incumbent arm gone"
        );
        assert!(tail.contains("_ => None"), "conservative skip arm gone");
        // The fix is marked at the mechanism.
        assert!(
            tail.contains("class3-r3-corr (R-CLASS3-R2-1)"),
            "the committed-gate comment moved"
        );
    }

    /// R-CLASS3-R2-2 (fix truth): `release_pending_exit` takes the
    /// occupant triple and clears only the matching row; both call
    /// sites pass a recorded identity — the door erase the captured
    /// `erased_vspace`/`erased_vspace_gen`, the exit-failure rollback
    /// `own_vspace`/`own_vspace_generation`; zero idx-only call sites
    /// survive in the kernel.
    #[test]
    fn r2_2_release_occupant_keyed() {
        let sched = read_anchor(SCHED);
        let f = flat(&sched);
        assert!(
            f.contains(
                "pubfnrelease_pending_exit(thread_idx:usize,vspace:crate::mm::address::PhysAddr,vspace_generation:u64,){\
                 letmuttable=PENDING_EXIT_VSPACES.lock();\
                 forslotintable.iter_mut(){ifslot.0==thread_idx&&slot.1==vspace&&slot.2==vspace_generation{*slot=(usize::MAX,crate::mm::address::PhysAddr::ZERO,0,false);}}}"
            ),
            "release_pending_exit lost its keyed-take body"
        );
        assert!(
            !f.contains("ifslot.0==thread_idx{*slot=(usize::MAX"),
            "idx-scoped clear predicate resurfaced"
        );
        // The door call keys the erased occupant's captured identity.
        assert_eq!(
            sched
                .matches("release_pending_exit(thread_idx, erased_vspace, erased_vspace_gen);")
                .count(),
            1,
            "door release call-site census drifted"
        );
        let imp = sched.find("fn delete_thread_impl(").unwrap();
        let tail = &sched[imp..];
        assert!(
            tail.contains("let erased_vspace = entry.tcb.vspace_root;")
                && tail.contains("let erased_vspace_gen = entry.tcb.vspace_generation;"),
            "the erased occupant's vspace identity is no longer captured pre-erase"
        );
        let none_free = tail.find("*thread = None;").unwrap();
        let gate = tail.find("if !reaping {").unwrap();
        let rel = tail
            .find("release_pending_exit(thread_idx, erased_vspace, erased_vspace_gen);")
            .unwrap();
        assert!(
            none_free < gate && gate < rel,
            "erase < !reaping < keyed-release ordering moved"
        );
        // The exit-failure rollback keys the exit's own identity.
        let sc = read_anchor(SYSCALL);
        let arm = &sc[sc.find("SYS_PROCESS_EXIT").unwrap()..sc.find("SYS_TCB_DELETE").unwrap()];
        assert!(
            arm.contains(
                "scheduler::release_pending_exit(\n                        self_idx,\n                        own_vspace,\n                        own_vspace_generation,"
            ),
            "exit-failure rollback no longer passes the exit's own (vspace, gen)"
        );
        assert_eq!(
            sc.matches("release_pending_exit(").count(),
            1,
            "a second release site surfaced in the syscall file"
        );
        // The host mock mirrors the keyed predicate.
        let lib = flat(&read_anchor(LIB_RS));
        assert!(
            lib.contains(
                "pubfnrelease_pending_exit(thread_idx:usize,vspace:crate::mm::address::PhysAddr,vspace_generation:u64,)"
            ) && lib.contains("ifslot.0==thread_idx&&slot.1==vspace&&slot.2==vspace_generation{"),
            "lib.rs mock release lost the keyed mirror"
        );
    }

    /// R-CLASS3-R2-3 (fix truth): `match reaping`'s `true` arm stamps
    /// `KILLED | EXIT_REASON_KERNEL_TEARDOWN` inside the same erase
    /// hold — stamp-then-erase intact — and `record_exit_status`
    /// stays first-terminal-wins so the reaper stamp never overwrites
    /// a standing EXITED/FAULTED record.
    #[test]
    fn r2_3_reaper_stamps_in_erase_hold() {
        let sched = read_anchor(SCHED);
        let imp = sched.find("fn delete_thread_impl(").unwrap();
        let tail = &sched[imp..];
        let m = tail.find("match reaping {").expect("match reaping arm");
        let reaper_stamp = tail[m..]
            .find("true => record_exit_status(")
            .expect("reaper stamp arm gone");
        let door_stamp = tail[m..]
            .find("false => record_exit_status(")
            .expect("door stamp arm gone");
        let erase = tail[m..]
            .find("*thread = None;")
            .expect("the erase moved");
        assert!(
            reaper_stamp < erase && door_stamp < erase,
            "stamp-then-erase broken — a kill stamp escaped the hold"
        );
        assert!(
            tail[m..m + 600].contains("EXIT_REASON_KERNEL_TEARDOWN"),
            "reaper stamp lost the kernel-teardown reason"
        );
        assert!(
            tail[m..m + 600].contains("EXIT_CLASS_KILLED << 32"),
            "reaper stamp lost the KILLED class"
        );
        // First-terminal-wins is what makes the reaper stamp safe —
        // the standing record is final.
        let rec_fn = sched.find("pub fn record_exit_status(").unwrap();
        let rec_end = sched[rec_fn..]
            .find("\n}\n")
            .map(|e| rec_fn + e)
            .unwrap_or(sched.len());
        assert!(
            sched[rec_fn..rec_end].contains("First-terminal-wins"),
            "record_exit_status lost first-terminal-wins — the reaper stamp could overwrite EXITED"
        );
        // The reaper's erase still routes through the stamping impl.
        let r = sched.find("fn reap_exited_thread(").unwrap();
        let rend = sched.find("fn clear_last_switched_out(").unwrap();
        assert!(
            sched[r..rend].contains("delete_thread_reaping(thread_idx, Some(thread_generation))"),
            "reaper's erase no longer routes through the stamping impl"
        );
    }

    /// The `match reaping` stamp-then-erase shape stays intact: exactly
    /// one `if !reaping {` site remains (the keyed-release gate), and
    /// both match arms stamp inside the hold ahead of `*thread = None`.
    #[test]
    fn stamp_then_erase_shape_intact() {
        let sched = read_anchor(SCHED);
        assert_eq!(
            sched.matches("if !reaping {").count(),
            1,
            "a second !reaping gate resurfaced"
        );
        assert_eq!(
            sched.matches("match reaping {").count(),
            1,
            "match reaping census drifted"
        );
        let imp = sched.find("fn delete_thread_impl(").unwrap();
        let tail = &sched[imp..];
        let m = tail.find("match reaping {").unwrap();
        let end = tail[m..].find("}").unwrap_or(usize::MAX);
        let block = &tail[m..m + end.min(700)];
        assert!(
            block.contains("true => record_exit_status(")
                && block.contains("false => record_exit_status("),
            "a reaping arm stopped stamping inside the match"
        );
    }

    /// Every re-aimed surface carries the lane marker — defect pins
    /// flipped to fixed truth, keyed-call/keyed-body needles re-derived,
    /// and the kernel/src LoC recount cells re-based to 149,582.
    #[test]
    fn reaim_markers_planted() {
        for file in [
            "kernel/tests/r01a-host/src/r_class3_r2_rev1.rs",
            "kernel/tests/r01a-host/src/r_class3_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_class3_r1_rev1.rs",
            "kernel/tests/r01a-host/src/r_class3_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_class3_rev1.rs",
            "kernel/tests/r01a-host/src/r_i_rev1.rs",
            "kernel/tests/r01a-host/src/r_i_rev2.rs",
            "kernel/tests/r01a-host/src/r_i_rev3.rs",
            "kernel/tests/r01a-host/src/r_i1_corr2.rs",
            "kernel/tests/r01a-host/src/r_i2_corr.rs",
            "kernel/tests/r01a-host/src/r_arch_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_arch_rev1.rs",
            "kernel/tests/r01a-host/src/r_tcb_audit1.rs",
            "kernel/tests/r01a-host/src/r_exit_status_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_exit_status_r2_corr.rs",
            "kernel/tests/r01a-host/src/r19_reclaim_a1.rs",
            "kernel/tests/r01a-host/src/r21_2.rs",
        ] {
            assert!(
                read_anchor(file).contains("Re-aim (class3-r3-corr)"),
                "{file} missing the Re-aim (class3-r3-corr) marker"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("Re-aim (class3-r3-corr)"),
            "lib.rs missing the lane re-aim marker"
        );
    }

    /// The recount cells bind the new kernel/src truth — the
    /// central table reports 149_631 (+62 for the three fixes). /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */
    /// (Kept off the central-table helpers so the census-users pin
    /// stays put.)
    #[test]
    fn recount_cells_rebased() {
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"recount:kernel_loc\" => \"151_270\"") /* Re-aim (w1-reclaim-thread) */, /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "central recount:kernel_loc not re-based to 151_270" /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            lib.contains("\"recount:kernel_loc\" => \"151_585\"") /* Re-aim (w1-reclaim-thread) */, /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "central recount:kernel_loc not re-based to 151_585" /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        );
    }

    /// Deliverables: corrective doc, review cross-ref, ledger row,
    /// sidecar, END decl.
    #[test]
    fn deliverables_present() {
        let doc = read_anchor(DOC);
        for k in [
            "R-CLASS3-R2-1",
            "R-CLASS3-R2-2",
            "R-CLASS3-R2-3",
            "CLOSED",
            "EXIT_REASON_KERNEL_TEARDOWN",
        ] {
            assert!(doc.contains(k), "corrective doc missing {k}");
        }
        let rep = read_anchor(REVIEW);
        for k in ["R-CLASS3-R2-1", "R-CLASS3-R2-2", "R-CLASS3-R2-3"] {
            assert!(rep.contains(k), "review missing {k}");
        }
        let t = read_anchor(TRACK_U);
        assert!(
            t.contains("| class3-r3-corr |"),
            "class3-r3-corr ledger row missing"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
    }

    #[test]
    fn own_mod_declared_once_at_end() {
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_class3_r3_corr;").count(),
            1,
            "r_class3_r3_corr declared != 1 time"
        );
        let last_mod = lib.lines().filter(|l| l.starts_with("pub mod ")).last().unwrap();
        assert!(
            last_mod == "pub mod r_class3_r3_corr;" || crate::successor_admits(last_mod),
            "r_class3_r3_corr is not the END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_class3_r3_corr"),
            "MODS missing r_class3_r3_corr"
        );
        assert!(
            successor_admits("| class3-r3-corr |"),
            "ROWS missing | class3-r3-corr |"
        );
    }
}
