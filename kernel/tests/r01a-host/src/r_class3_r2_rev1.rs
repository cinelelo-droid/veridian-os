//! Lane `rev/class-3-r2` (r_class3_r2_rev1): the independent hostile
//! REVIEW of the merged class3-r2 corrective — range
//! `a672c18a..42cd8536` merged at `e8b13956` on `hoplite/parion-f1e092d0`
//! (the merged tree also carries the exit-status-1 kill-stamp gate).
//! Report `docs/reviews/REVIEW-CLASS3-R2.md`; verdict REVISE
//! 0c/0M/1m/2n; commit `class3-r2-rev-1: ×N`.
//!
//! Verified at mechanism level (pins bind the SOUND shapes so a
//! regression flips them): the erased-incumbent arm is `None if
//! *committed => Some(None)` with the bare form gone; `*committed`'s
//! provenance is the locked `due` snapshot destructured per row; both
//! committed refusals precede `*thread = None` and the door-only
//! release follows it; all six restores are occupant-keyed on
//! `dead_generation` + `pending_exit_committed_for`; the reap leg
//! order is destroy < still-active return < conditional erase <
//! resolved < keyed consume.
//!
//! Filed (pins bind the DEFECT truth at review HEAD so a corrective
//! flips them):
//! R-CLASS3-R2-1 (m): the committed guard stops one arm short — the
//!      `dying && Inactive` sweep arm does NOT consult `*committed`,
//!      and a deleter's T2 mark + the victim's own tick-park
//!      (reschedule_current_inner's marked-Running→Inactive arm)
//!      manufactures that shape over a still-speculative record inside
//!      the mark→erase span — the same speculative-destroy hazard as
//!      R-CLASS3-R1-1 through a wider pre-erase window.
//! R-CLASS3-R2-2 (n): the post-erase `release_pending_exit` is
//!      unconditional and idx-scoped — a recycled occupant's fresh
//!      record minted inside the erase→release gap is eaten by the
//!      stale release (committed exit record-less → vspace leak +
//!      permanent wedge); practically unreachable.
//! R-CLASS3-R2-3 (n): a reaper erase winning the R2-1 race leaves the
//!      victim exit-status-silent — `if !reaping` skips the door's
//!      KILLED stamp and the victim's own EXITED never ran.
//!
//! Re-aim (class3-r3-corr): all three filed defects CLOSED on
//! `corr/class-3-r3` — the defect pins below now bind the FIXED truth
//! (committed-gated `dying && Inactive` sweep arm, occupant-keyed
//! release, reaper-side KILLED stamp inside the erase hold).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const REPORT_MD: &str = "docs/reviews/REVIEW-CLASS3-R2.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class3-r2-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Verified (R-CLASS3-R1-1 closure): the erased-incumbent arm is
    /// committed-gated, the bare form is gone, and the `!dying`
    /// sibling + conservative skip are intact. `*committed` is in
    /// scope — destructured from the locked `due` snapshot — so a
    /// stale read delays one pass at most (commits are monotone).
    #[test]
    fn r2_verified_none_arm_committed_gated() {
        let sched = read_anchor(SCHED);
        let sweep = sched
            .find("let due: [(usize, crate::mm::address::PhysAddr, u64, bool); 8] = {")
            .expect("sweep due-snapshot gone");
        let tail = &sched[sweep..];
        assert!(
            tail.contains("for (idx, vspace, vspace_gen, committed) in due.iter()"),
            "due row destructure gone — committed provenance changed"
        );
        assert!(
            tail.contains("None if *committed => Some(None)"),
            "committed-gated erased-incumbent arm gone"
        );
        assert!(
            !tail.contains("None => Some(None)"),
            "unguarded erased-incumbent arm resurfaced"
        );
        assert!(
            tail.contains("Some(entry) if !entry.tcb.dying && *committed => Some(None)"),
            "stale-committed drain arm gone"
        );
        assert!(tail.contains("_ => None"), "conservative skip arm gone");
    }

    /// Verified (ordering): both committed refusals precede
    /// `*thread = None`; the door-only release follows it; the merged
    /// kill-stamp gate did not disturb the order; the consume keys the
    /// full (idx, vspace, gen) identity.
    #[test]
    fn r2_verified_ordering_and_keyed_consume() {
        let sched = read_anchor(SCHED);
        let imp = sched.find("fn delete_thread_impl(").unwrap();
        let tail = &sched[imp..];
        assert_eq!(
            tail.matches("if !reaping && pending_exit_committed(thread_idx) {")
                .count(),
            2,
            "committed-refusal gate census drifted (expect preflight + authoritative)"
        );
        let first_refusal = tail
            .find("if !reaping && pending_exit_committed(thread_idx) {")
            .unwrap();
        let none_free = tail.find("*thread = None;").unwrap();
        let rel_gate = tail.find("if !reaping {").unwrap();
        let rel = tail
            .find("release_pending_exit(thread_idx, erased_vspace, erased_vspace_gen);")
            .unwrap(); // Re-aim (class3-r3-corr): keyed release call
        assert!(
            first_refusal < none_free && none_free < rel_gate && rel_gate < rel,
            "refusal < erase < !reaping < release order broken"
        );
        // Re-aim (merge exit-status-r2-corr + class3-r2-rev-1): the
        // kill-stamp leg moved to `match reaping` (stamp-then-erase) —
        // only the release gate keeps the `if !reaping` shape.
        assert_eq!(sched.matches("if !reaping {").count(), 1);
        let r = sched.find("fn reap_exited_thread(").unwrap();
        let rtail = &sched[r..];
        let destroy = rtail.find("destroy_vspace(vspace, vspace_gen)").unwrap();
        let del = rtail
            .find("if let Some(thread_generation) = incumbent_generation")
            .unwrap();
        let res = rtail.find("let resolved =").unwrap();
        let gate = rtail.find("if resolved {").unwrap();
        let consume = rtail
            .find("slot.0 == thread_idx && slot.1 == vspace && slot.2 == vspace_gen")
            .unwrap();
        assert!(destroy < del && del < res && res < gate && gate < consume);
        let active = rtail
            .find("\"cannot destroy the active VSpace\" | \"cannot destroy a VSpace active on a CPU\"")
            .unwrap();
        assert!(active < del, "still-active refusal must precede the erase");
    }

    /// Verified (R-CLASS3-R1-2 closure): all six restores are
    /// occupant-keyed; `dead_generation` is bound in
    /// `delete_thread_impl` scope; `pending_exit_committed_for` keys
    /// the (idx, vspace, gen) triple; the idx-only restore form is
    /// gone; generation mint is globally monotone (no alias).
    #[test]
    fn r2_verified_occupant_keyed_restores() {
        let sched = read_anchor(SCHED);
        let imp = sched.find("fn delete_thread_impl(").unwrap();
        let tail = &sched[imp..sched.find("fn reap_exited_thread(").unwrap()];
        assert!(
            tail.contains("dead_generation = entry.tcb.generation;"),
            "dead_generation capture gone"
        );
        assert_eq!(
            tail.matches(
                "entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)"
            )
            .count(),
            6,
            "occupant-keyed restore census drifted"
        );
        assert_eq!(
            tail.matches("was_dying || pending_exit_committed(thread_idx)")
                .count(),
            0,
            "idx-only committed restore resurfaced"
        );
        assert_eq!(
            sched.matches("fn pending_exit_committed_for(").count(),
            1,
            "committed_for defined != 1"
        );
        let cf = sched.find("fn pending_exit_committed_for(").unwrap();
        let cf_end = sched[cf..]
            .find("\n}")
            .map(|e| cf + e)
            .unwrap_or(sched.len());
        let ctail = &sched[cf..cf_end];
        assert!(
            ctail.contains("*idx == thread_idx")
                && ctail.contains("*vs == vspace")
                && ctail.contains("== vspace_generation")
                && ctail.contains("&& *committed"),
            "committed_for no longer keys the (idx, vspace, gen) triple"
        );
        let tcb = read_anchor(TCB);
        assert!(
            tcb.contains("NEXT_GENERATION.fetch_add(1"),
            "generation mint no longer globally monotone"
        );
    }

    /// Verified (exit order): record → destroy_cspace → commit →
    /// EXITED stamp → block — the commit is indivisible with the
    /// dying mark under one THREADS hold.
    #[test]
    fn r2_verified_exit_order_and_commit_atomicity() {
        let sc = read_anchor(SYSCALL);
        let record = sc.find("scheduler::record_pending_exit(").unwrap();
        let destroy = sc.find("destroy_cspace(").unwrap();
        let commit = sc
            .find("scheduler::mark_dying_commit_pending_exit(")
            .unwrap();
        let status = sc.find("scheduler::record_exit_status(").unwrap();
        let block = sc.find("block_current(ThreadState::Inactive)").unwrap();
        assert!(
            record < destroy && destroy < commit && commit < status && status < block,
            "SYS_PROCESS_EXIT order drifted"
        );
        let sched = read_anchor(SCHED);
        let m = sched.find("fn mark_dying_commit_pending_exit(").unwrap();
        let mtail = &sched[m..];
        let mark = mtail.find("entry.tcb.dying = true;").unwrap();
        let commit_loop = mtail.find("slot.3 = true;").unwrap();
        assert!(
            mark < commit_loop && commit_loop - mark < 600,
            "dying-mark/committed promotion no longer in one critical section"
        );
    }

    /// R-CLASS3-R2-1 — Re-aim (class3-r3-corr): CLOSED, the sweep's
    /// `dying && Inactive` arm now also requires `*committed`.
    /// Skipping is always correct there: uncommitted+dying+Inactive
    /// only arises from the deleter-mark transient, and the deleter's
    /// own erase+release (or a refusal's restore) drains the
    /// speculative row. The premise machinery asserts stay.
    #[test]
    fn r2r1_reap_probe_ignores_committed() {
        let sched = read_anchor(SCHED);
        let sweep = sched
            .find("let due: [(usize, crate::mm::address::PhysAddr, u64, bool); 8] = {")
            .unwrap();
        let tail = &sched[sweep..];
        // Re-aim (class3-r3-corr): bound at the fixed truth — the arm
        // is committed-gated and the ungated form is gone.
        assert!(
            tail.contains(
                "Some(entry) if entry.tcb.dying && entry.tcb.state == ThreadState::Inactive && *committed =>"
            ),
            "committed gate missing from the dying+Inactive arm"
        );
        assert!(
            !tail.contains(
                "Some(entry) if entry.tcb.dying && entry.tcb.state == ThreadState::Inactive =>"
            ),
            "ungated dying+Inactive reap arm resurfaced"
        );
        // Premise machinery: the deleter mark, the !dying pick filter,
        // and the marked-Running→Inactive park arm.
        let imp = sched.find("fn delete_thread_impl(").unwrap();
        let mtail = &sched[imp..];
        assert!(
            mtail.contains("entry.tcb.dying = true;"),
            "deleter's T2 mark gone"
        );
        let pick = sched.find("fn pick_next_inner(").unwrap();
        let ptail = &sched[pick..];
        assert!(
            ptail.contains("!entry.tcb.dying"),
            "pick filter on dying gone"
        );
        let resched = sched.find("fn reschedule_current_inner(").unwrap();
        let rtail = &sched[resched..resched + 6000.min(sched.len() - resched)];
        let park = rtail
            .find("if entry.tcb.dying {\n                        entry.tcb.state = ThreadState::Inactive;")
            .expect("marked-Running→Inactive park arm gone");
        assert!(park > 0);
    }

    /// R-CLASS3-R2-2 — Re-aim (class3-r3-corr): CLOSED.
    /// `release_pending_exit` is keyed on the occupant triple
    /// `(idx, vspace, vspace_generation)` — the same identity the
    /// reaper's consume keys — and the door call passes the erased
    /// occupant's captured `(vspace_root, vspace_generation)`, so a
    /// recycled index's fresh speculative record survives the stale
    /// drain across the erase→release gap.
    #[test]
    fn r2r2_release_idx_scoped_unconditional() {
        let sched = read_anchor(SCHED);
        let rel = sched.find("pub fn release_pending_exit(").unwrap();
        let rel_end = sched[rel..]
            .find("\n}\n")
            .map(|e| rel + e)
            .unwrap_or(sched.len());
        let body = &sched[rel..rel_end];
        // Re-aim (class3-r3-corr): bound at the fixed truth — the
        // release keys the full occupant triple; the bare idx-scoped
        // predicate is the defect shape.
        assert!(
            body.contains(
                "if slot.0 == thread_idx && slot.1 == vspace && slot.2 == vspace_generation {"
            ),
            "release lost its (idx, vspace, vspace_generation) occupant key"
        );
        assert!(
            !body.contains("if slot.0 == thread_idx {"),
            "idx-scoped release predicate resurfaced"
        );
        let imp = sched.find("fn delete_thread_impl(").unwrap();
        let tail = &sched[imp..];
        let none_free = tail.find("*thread = None;").unwrap();
        let rel_call = tail
            .find("release_pending_exit(thread_idx, erased_vspace, erased_vspace_gen);")
            .unwrap(); // Re-aim (class3-r3-corr): keyed release call
        assert!(none_free < rel_call, "release no longer trails the erase");
    }

    /// R-CLASS3-R2-3 — Re-aim (class3-r3-corr): CLOSED. `match
    /// reaping`'s `true` arm now stamps `KILLED |
    /// EXIT_REASON_KERNEL_TEARDOWN` inside the same erase hold — the
    /// mechanism admits it because `record_exit_status` is
    /// first-terminal-wins, so the reaper stamp is a no-op whenever
    /// the victim's own EXITED/FAULTED already stands, and covers
    /// exactly the commit→stamp window where the reaper erase wins.
    #[test]
    fn r2r3_reaper_erase_skips_kill_stamp() {
        let sched = read_anchor(SCHED);
        // Re-aim (merge exit-status-r2-corr): stamp-then-erase — the
        // KILLED stamp is the `false` arm of `match reaping`, still
        // reaper-exempt, now inside the erase hold.
        let imp = sched.find("fn delete_thread_impl(").unwrap();
        let tail = &sched[imp..];
        let m = tail.find("match reaping {").expect("match reaping arm");
        let door_stamp = tail[m..]
            .find("false => record_exit_status(")
            .expect("door stamp arm");
        let reaper_stamp = tail[m..]
            .find("true => record_exit_status(")
            .expect("reaper stamp arm"); // Re-aim (class3-r3-corr)
        let erase = tail[m..].find("*thread = None;").unwrap_or(usize::MAX);
        assert!(
            door_stamp < erase && reaper_stamp < erase,
            "stamp-then-erase broken — a kill stamp escaped the erase hold"
        );
        assert!(
            tail[m..m + 600].contains("EXIT_REASON_KERNEL_TEARDOWN"),
            "reaper stamp lost the kernel-teardown reason"
        );
        // The reaper's erase routes through the stamping impl —
        // `delete_thread_reaping` calls delete_thread_impl(…, true, 0).
        let r = sched.find("fn reap_exited_thread(").unwrap();
        let rend = sched.find("fn clear_last_switched_out(").unwrap();
        let rtail = &sched[r..rend];
        assert!(
            rtail.contains("delete_thread_reaping(thread_idx, Some(thread_generation))"),
            "reaper's erase no longer routes through the stamping impl"
        );
    }

    /// Deliverables: report, ledger row, sidecar, END decl.
    #[test]
    fn deliverables_present() {
        let rep = read_anchor(REPORT_MD);
        for k in ["R-CLASS3-R2-1", "R-CLASS3-R2-2", "R-CLASS3-R2-3", "REVISE"] {
            assert!(rep.contains(k), "report missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t
            .lines()
            .filter(|l| l.starts_with("| ") && l.contains('`'))
            .last()
            .expect("no ledger rows");
        assert!(
            last.contains("| class3-r2-rev-1 |") || successor_admits("| class3-r2-rev-1 |"),
            "class3-r2-rev-1 ledger row missing from END"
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
            lib.matches("pub mod r_class3_r2_rev1;").count(),
            1,
            "r_class3_r2_rev1 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_class3_r2_rev1;" || crate::successor_admits(last_mod),
            "r_class3_r2_rev1 is not the END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_class3_r2_rev1"),
            "MODS missing r_class3_r2_rev1"
        );
        assert!(
            successor_admits("| class3-r2-rev-1 |"),
            "ROWS missing | class3-r2-rev-1 |"
        );
    }
}
