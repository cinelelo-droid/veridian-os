//! Lane `rev/class-3-r3` (r_class3_r3_rev1): the independent hostile
//! REVIEW of the merged class3-r3 corrective — range
//! `7a5712d4..63f5f09c` merged at `1f1c19de` on
//! `hoplite/parion-f1e092d0`. Report
//! `docs/reviews/REVIEW-CLASS3-R3.md`; verdict SOUND 0c/0M/0m/2n;
//! commit `class3-r3-rev-1: ×N`.
//!
//! Verified at mechanism level (pins bind the SOUND shapes so a
//! regression flips them): the `dying && Inactive` sweep arm is
//! committed-gated with `*committed` destructured from the locked
//! `due` snapshot (staleness bounded to one pass — `committed` is
//! monotone, `slot.3` only ever flips to `true`); the erase captures
//! the occupant's (vspace_root, vspace_generation) inside the hold
//! ahead of `*thread = None` and the post-erase release keys that
//! triple — both call sites pass a recorded identity and no idx-only
//! caller survives; `match reaping`'s `true` arm stamps
//! `KILLED | EXIT_REASON_KERNEL_TEARDOWN` inside the erase hold ahead
//! of the slot clear, and `record_exit_status` stays
//! first-terminal-wins so the stamp cannot overwrite a standing
//! EXITED/FAULTED.
//!
//! Filed (pins bind the DEFECT truth at review HEAD so a corrective
//! flips them):
//! R-CLASS3-R3-1 (n): the corrective's drain claim overstates on the
//!      refuse arm — "a refusal's occupant-keyed restore drains the
//!      speculative row" is wrong: the restores touch only `dying`.
//!      A deleter marking mid-record→commit whose victim tick-parks
//!      Inactive BEFORE the deleter's erase reaches the authoritative
//!      gates can be refused there (e.g. `switch_out_pending` still
//!      Some on the just-parked victim) — the restore leaves an
//!      Inactive thread that never resumes (its commit/rollback never
//!      runs) and a speculative row with no drain: every sweep arm
//!      requires `*committed`, and no `release_pending_exit` executes
//!      before the erase. Bounded (one 8-slot row + the half-exited
//!      corpse; self-heals if the index recycles into a later exit,
//!      whose idx-scoped commit promotes the stale row for the
//!      reaper). Strictly better than the speculative destroy it
//!      replaced.
//! R-CLASS3-R3-2 (n): the gate inherits the pre-existing
//!      snapshot-vs-live split — `*committed` is read from `due` while
//!      the incumbent probe reads live THREADS state. A consumed row's
//!      stale committed=true can pair with a recycled dying+Inactive
//!      occupant minted inside the snapshot→probe window: the reaper
//!      erase revalidates generation (bounds the alias to a thread
//!      already being deleted) but stamps TEARDOWN over its deleter's
//!      reason and — taking the reaping path — skips the keyed
//!      release of that occupant's own speculative record. Requires
//!      consume + recycle + configure + mark + park inside ~two lock
//!      ops: practically unreachable.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const IRQ: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const REPORT_MD: &str = "docs/reviews/REVIEW-CLASS3-R3.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class3-r3-rev-1.cmd.txt";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// R-CLASS3-R2-1 — verified CLOSED: the `dying && Inactive` arm
    /// consults `*committed`, destructured from the `due` snapshot
    /// taken under `PENDING_EXIT_VSPACES.lock()`; the ungated form is
    /// gone and all sibling arms keep their gates.
    #[test]
    fn verified_sweep_arm_committed_gated() {
        let sched = read_anchor(SCHED);
        let sweep = sched
            .find("let due: [(usize, crate::mm::address::PhysAddr, u64, bool); 8] = {")
            .expect("sweep due-snapshot gone");
        let tail = &sched[sweep..];
        assert!(
            tail.contains("let table = PENDING_EXIT_VSPACES.lock();"),
            "due snapshot no longer taken under the table lock"
        );
        assert!(
            tail.contains("for (idx, vspace, vspace_gen, committed) in due.iter()"),
            "committed is no longer destructured from the due row — provenance changed"
        );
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
    }

    /// Staleness bound: `committed` is monotone — the commit path
    /// writes only `slot.3 = true` and the only writers of `false` are
    /// row clears (release / consume / table init). A stale-false
    /// snapshot delays at most one sweep pass.
    #[test]
    fn verified_committed_monotone() {
        let sched = read_anchor(SCHED);
        let m = sched.find("fn mark_dying_commit_pending_exit(").unwrap();
        let mtail = &sched[m..m + 1200.min(sched.len() - m)];
        assert!(
            mtail.contains("slot.3 = true;"),
            "commit no longer flips the record's committed bit"
        );
        assert!(
            !mtail.contains("slot.3 = false"),
            "an un-commit path appeared — committed is no longer monotone"
        );
    }

    /// R-CLASS3-R2-2 — verified CLOSED: the release keys the full
    /// occupant triple; the door erase captures the erased
    /// occupant's identity inside the hold BEFORE `*thread = None`
    /// and releases on it; the exit-failure rollback passes its own
    /// recorded identity; no idx-scoped call survives kernel-wide.
    #[test]
    fn verified_release_occupant_keyed() {
        let sched = read_anchor(SCHED);
        let f = flat(&sched);
        assert!(
            f.contains(
                "pubfnrelease_pending_exit(thread_idx:usize,vspace:crate::mm::address::PhysAddr,vspace_generation:u64,){"
            ),
            "release_pending_exit signature lost the occupant triple"
        );
        assert!(
            f.contains(
                "ifslot.0==thread_idx&&slot.1==vspace&&slot.2==vspace_generation{*slot=(usize::MAX,crate::mm::address::PhysAddr::ZERO,0,false);}"
            ),
            "release no longer clears on the full (idx, vspace, gen) identity"
        );
        assert!(
            !f.contains("ifslot.0==thread_idx{*slot=(usize::MAX"),
            "idx-scoped release predicate resurfaced"
        );
        let imp = sched.find("fn delete_thread_impl(").unwrap();
        let tail = &sched[imp..];
        let cap = tail.find("let erased_vspace = entry.tcb.vspace_root;").unwrap();
        let none_free = tail.find("*thread = None;").unwrap();
        let gate = tail.find("if !reaping {").unwrap();
        let rel = tail
            .find("release_pending_exit(thread_idx, erased_vspace, erased_vspace_gen);")
            .unwrap();
        assert!(
            cap < none_free && none_free < gate && gate < rel,
            "capture < erase < !reaping < keyed-release ordering moved"
        );
        // Exactly two kernel call sites, both keyed.
        let sc = read_anchor(SYSCALL);
        assert!(
            sc.contains("scheduler::release_pending_exit(")
                && sc.contains("own_vspace_generation,"),
            "exit-failure rollback no longer keyed on the exit's own identity"
        );
        assert_eq!(
            sched.matches("release_pending_exit(thread_idx").count()
                + sc.matches("release_pending_exit(").count(),
            2,
            "release_pending_exit call-site census drifted — a third caller surfaced"
        );
        // The host mock mirrors the keyed predicate.
        let lib = flat(&read_anchor(LIB_RS));
        assert!(
            lib.contains("ifslot.0==thread_idx&&slot.1==vspace&&slot.2==vspace_generation{"),
            "lib.rs mock release lost the keyed mirror"
        );
    }

    /// R-CLASS3-R2-3 — verified CLOSED: the reaper erase stamps
    /// `KILLED | EXIT_REASON_KERNEL_TEARDOWN` inside the same
    /// CQ+THREADS hold ahead of `*thread = None`, keyed on
    /// `dead_generation` captured with the T2 mark, and
    /// `record_exit_status` stays first-terminal-wins so the stamp is
    /// a no-op whenever the victim's own EXITED/FAULTED stands.
    #[test]
    fn verified_reaper_stamp_in_hold() {
        let sched = read_anchor(SCHED);
        let imp = sched.find("fn delete_thread_impl(").unwrap();
        let tail = &sched[imp..];
        let m = tail.find("match reaping {").expect("match reaping arm");
        let reaper_stamp = tail[m..].find("true => record_exit_status(").expect("reaper stamp arm");
        let door_stamp = tail[m..].find("false => record_exit_status(").expect("door stamp arm");
        let erase = tail[m..].find("*thread = None;").expect("the erase moved");
        assert!(
            reaper_stamp < erase && door_stamp < erase,
            "a kill stamp escaped the erase hold — stamp-then-erase broken"
        );
        let block = &tail[m..m + 700];
        assert!(
            block.contains("EXIT_CLASS_KILLED << 32")
                && block.contains("EXIT_REASON_KERNEL_TEARDOWN")
                && block.contains("dead_generation"),
            "reaper stamp lost its (idx, dead_generation, KILLED|TEARDOWN) shape"
        );
        // First-terminal-wins is what makes the stamp safe.
        let rec = sched.find("pub fn record_exit_status(").unwrap();
        let rec_end = sched[rec..].find("\n}\n").map(|e| rec + e).unwrap_or(sched.len());
        assert!(
            sched[rec..rec_end].contains("First-terminal-wins")
                && sched[rec..rec_end].contains("return;"),
            "record_exit_status lost first-terminal-wins — the reaper stamp could overwrite EXITED"
        );
        // The reaper still routes through the stamping impl.
        assert!(
            sched.contains("delete_thread_impl(thread_idx, expected_generation, true, 0)"),
            "delete_thread_reaping no longer routes through the stamping impl"
        );
        let r = sched.find("fn reap_exited_thread(").unwrap();
        let rend = sched.find("fn clear_last_switched_out(").unwrap();
        assert!(
            sched[r..rend].contains("delete_thread_reaping(thread_idx, Some(thread_generation))"),
            "reaper's erase lost its generation revalidation"
        );
    }

    /// Ordering + write-site census at merged truth: exit order is
    /// record → destroy_cspace → commit → EXITED → block; the
    /// kernel-wide `record_exit_status(` census is 12 (scheduler 9 —
    /// def + door + reaper + fault-park + self-test×5 — mod.rs 2,
    /// interrupts.rs 1).
    #[test]
    fn verified_exit_order_and_write_census() {
        let sc = read_anchor(SYSCALL);
        let record = sc.find("scheduler::record_pending_exit(").unwrap();
        let destroy = sc.find("destroy_cspace(").unwrap();
        let commit = sc.find("scheduler::mark_dying_commit_pending_exit(").unwrap();
        let status = sc.find("scheduler::record_exit_status(").unwrap();
        let block = sc.find("block_current(ThreadState::Inactive)").unwrap();
        assert!(
            record < destroy && destroy < commit && commit < status && status < block,
            "SYS_PROCESS_EXIT order drifted — the commit→stamp window moved"
        );
        assert_eq!(read_anchor(SCHED).matches("record_exit_status(").count(), 9);
        assert_eq!(sc.matches("record_exit_status(").count(), 2);
        assert_eq!(read_anchor(IRQ).matches("record_exit_status(").count(), 1);
    }

    /// R-CLASS3-R3-1 (n) — defect pin: on a REFUSED erase the
    /// speculative row has no drain. The restores only write `dying`
    /// (six occupant-keyed sites, none releases); no
    /// `release_pending_exit` executes inside delete_thread_impl
    /// before `*thread = None`; and every sweep arm requires
    /// `*committed`, so a speculative row paired with a
    /// parked-forever incumbent is stranded until a retried door
    /// delete lands. A corrective that adds a drain flips this pin.
    #[test]
    fn residual_r3_1_refuse_strands_speculative_row() {
        let sched = read_anchor(SCHED);
        let imp = sched.find("fn delete_thread_impl(").unwrap();
        let tail = &sched[imp..];
        let none_free = tail.find("*thread = None;").unwrap();
        assert!(
            !tail[..none_free].contains("release_pending_exit("),
            "a pre-erase release appeared — R-CLASS3-R3-1's drain gap closed"
        );
        assert_eq!(
            tail.matches(
                "entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)"
            )
            .count(),
            6,
            "occupant-keyed restore census drifted"
        );
        // The producer machinery the strand needs still stands: the
        // marked-Running→Inactive park arm.
        let resched = sched.find("fn reschedule_current_inner(").unwrap();
        let rtail = &sched[resched..resched + 6000.min(sched.len() - resched)];
        assert!(
            rtail.contains(
                "if entry.tcb.dying {\n                        entry.tcb.state = ThreadState::Inactive;"
            ),
            "the tick-park arm (R-CLASS3-R3-1's producer) moved"
        );
        // And the sweep has no uncommitted-drain arm.
        let sweep = sched
            .find("let due: [(usize, crate::mm::address::PhysAddr, u64, bool); 8] = {")
            .unwrap();
        let stail = &sched[sweep..];
        assert!(
            stail.contains("None if *committed => Some(None)")
                && stail.contains("Some(entry) if !entry.tcb.dying && *committed => Some(None)"),
            "an uncommitted-record sweep arm appeared — the residual's premise moved"
        );
    }

    /// R-CLASS3-R3-2 (n) — defect pin: the gate reads `committed` from
    /// the `due` snapshot while the incumbent probe and generation are
    /// read live — the snapshot→probe window is the alias surface the
    /// review documents (a stale committed row can pair a recycled
    /// dying+Inactive occupant with a reaper-path erase that skips the
    /// keyed release). Revalidating the row under the THREADS probe
    /// hold would close it.
    #[test]
    fn residual_r3_2_due_snapshot_vs_live_incumbent() {
        let sched = read_anchor(SCHED);
        let sweep = sched
            .find("let due: [(usize, crate::mm::address::PhysAddr, u64, bool); 8] = {")
            .unwrap();
        let tail = &sched[sweep..];
        let probe = tail.find("let incumbent = {").expect("incumbent probe gone");
        assert!(
            tail[..probe].contains("for (idx, vspace, vspace_gen, committed) in due.iter()"),
            "committed is no longer read off the snapshot row"
        );
        assert!(
            tail[probe..].contains("Some(Some(entry.tcb.generation))"),
            "the incumbent probe no longer reads generation live"
        );
    }

    /// Merged-truth cells the corrective re-derived: kernel/src LoC
    /// 149_631 (+62), u64::MAX census 1219, write-site census 12, and /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */
    /// the ABI §13 record-class row covering the SYS_PROCESS_EXIT
    /// body-sha drift (keyed release call — wire unchanged). (Kept off
    /// the central-table helpers so the census-users pin stays put.)
    #[test]
    fn merged_truth_cells_bind() {
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"recount:kernel_loc\" => \"151_270\"") /* Re-aim (w1-reclaim-thread) */, /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "central recount:kernel_loc drifted from 151_270" /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            lib.contains("\"recount:kernel_loc\" => \"151_585\"") /* Re-aim (w1-reclaim-thread) */, /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
            "central recount:kernel_loc drifted from 151_585" /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        );
        assert!(
            // Re-aim (merge wave-a-c4): choreo u64::MAX sites travel
            // init -> bootcheck (+7) — merged truth is 1226.
            // Re-aim (registry-lease): +3 tombstone/door verdict sites
            // -> 1229.
            // Re-aim (wave-a-c5): parked arm + registry twin moved
            // init -> bootcheck; -4 net -> 1226 merged.
            // Re-aim (pm-domain): door sites init -> pm (+36 net) -> 1250.
            // Re-aim (pm-failure-domain): watch sentinel + wrapper doc
            // (+2) -> 1252.
            // Re-aim (pm-failure-domain-r1): +1 — the delete's result
            // is now tested (`!= u64::MAX`) instead of swallowed -> 1253.

            read_anchor("kernel/tests/r01a-host/src/r_class_audit2.rs")
                .contains("count_in(&SCOPE, \"u64::MAX\"), 1265 /* Re-aim (merge-w2-vcpu-sregs-72): +1 MAX plumbing */") /* Re-aim (corr-probe-death-siblings): -3 — retired probe/sweep sentinels */ /* Re-aim (pm-internals-r1-corr): +1 — checked rollback delete sentinel (F-PMINT-8) */ /* Re-aim (uart-rx-r1): +3 — gauntlet demote failure checks */ /* Re-aim (cnode-gates-d1): +6 — SYS_TCB_MIGRATE arm fail-closed exits */, // Re-aim (pm-failure-domain-r3): +1 presence-oracle sentinel // Re-aim (pm-failure-domain-r2): +3 probe arm/classify sentinels // Re-aim (pm-failure-domain-r1): +1 tested-delete sentinel // Re-aim (pm-failure-domain): watch's live-sentinel poll + runtime doc // Re-aim (pm-domain): door sites moved to pm (+36 net) // Re-aim (spawn-runv): +1 codec-test dirty-tail field
            "u64::MAX census cell drifted from 1265"
                .contains("count_in(&SCOPE, \"u64::MAX\"), 1272") /* Re-aim (w2-sharedframe-d1): +8 — A-D1-1 door sentinels */ /* Re-aim (corr-probe-death-siblings): -3 — retired probe/sweep sentinels */ /* Re-aim (pm-internals-r1-corr): +1 — checked rollback delete sentinel (F-PMINT-8) */ /* Re-aim (uart-rx-r1): +3 — gauntlet demote failure checks */ /* Re-aim (cnode-gates-d1): +6 — SYS_TCB_MIGRATE arm fail-closed exits */, // Re-aim (pm-failure-domain-r3): +1 presence-oracle sentinel // Re-aim (pm-failure-domain-r2): +3 probe arm/classify sentinels // Re-aim (pm-failure-domain-r1): +1 tested-delete sentinel // Re-aim (pm-failure-domain): watch's live-sentinel poll + runtime doc // Re-aim (pm-domain): door sites moved to pm (+36 net) // Re-aim (spawn-runv): +1 codec-test dirty-tail field

        );
        assert!(
            read_anchor("kernel/tests/r01a-host/src/r_exit_status_r2_corr.rs")
                .contains("assert_eq!(total, 12"),
            "record_exit_status write-site census drifted from 12"
        );
        let freeze = read_anchor(FREEZE_DOC);
        assert!(
            freeze.contains("| class3-r3-corr (R-CLASS3-R2-1/-2/-3) | corr/class-3-r3 |"),
            "ABI §13 record-class row for class3-r3-corr missing"
        );
        assert!(
            freeze.contains("§8 record-class"),
            "the class3-r3 amendment lost its record-class justification"
        );
        let man = read_anchor(MANIFEST);
        assert!(
            man.contains("body SYS_PROCESS_EXIT sha256:")
                && man.contains("class3-r3-corr (R-CLASS3-R2-1/-2/-3)"),
            "manifest missing the amended SYS_PROCESS_EXIT body row or the amendment"
        );
    }

    /// Deliverables: the review report, the ledger row at END, the
    /// sidecar with gate tails, the END decl, and successor_admits
    /// membership.
    #[test]
    fn deliverables_present() {
        let rep = read_anchor(REPORT_MD);
        for k in [
            "R-CLASS3-R3-1",
            "R-CLASS3-R3-2",
            "SOUND",
            "REVIEW-CLASS3-R2",
            "CLASS3-R3-CORRECTIVE",
        ] {
            assert!(rep.contains(k), "review report missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| class3-r3-rev-1 |") || successor_admits(last),
            "class3-r3-rev-1 is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_class3_r3_rev1;").count(),
            1,
            "r_class3_r3_rev1 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_class3_r3_rev1;"
                || successor_admits(last_mod.trim()),
            "r_class3_r3_rev1 is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_class3_r3_rev1"),
            "MODS missing r_class3_r3_rev1"
        );
        assert!(
            successor_admits("| class3-r3-rev-1 |"),
            "ROWS missing | class3-r3-rev-1 |"
        );
    }
}
