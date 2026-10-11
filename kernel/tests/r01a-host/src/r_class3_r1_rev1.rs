//! Lane `rev/class-3-r1` (r_class3_r1_rev1): the independent hostile
//! REVIEW of the merged class3-r1 corrective — `a06165bf`
//! `class3-r1-corr: ×1` at merges `869172d9`/`bbc9a93d` on
//! `hoplite/parion-f1e092d0`. Report `docs/reviews/REVIEW-CLASS3-R1.md`;
//! verdict REVISE 0c/0M/1m/1n; commit `class3-r1-rev-1: ×N`.
//!
//! Verified at mechanism level (pins bind the SOUND shapes so a
//! regression flips them): the pending-exit release is door-only
//! (`if !reaping`); both committed-refusal gates precede the erase;
//! `reap_exited_thread` leg order is destroy < erase < resolved <
//! keyed consume with the consume inside `if resolved`; the sweep
//! passes full record identity; every `slot.0 == thread_idx` consume
//! is fully keyed; tmpfs CREATE-existing scrubs the resident extent
//! before truncating; the int4 group count is a checked add.
//!
//! Filed (pins bind the DEFECT truth at review HEAD so a corrective
//! flips them):
//! R-CLASS3-R1-1 (m): the erased-incumbent re-drive arm is bare
//!      `None => Some(None)` — no `*committed` guard — while the door
//!      erase's `release_pending_exit` runs AFTER `*thread = None`
//!      (uart poll + per-core FPU sweep between), so a racing sweep
//!      destroy-drives a still-speculative record in the gap. The
//!      sibling `!dying && *committed` arm shows the guard exists —
//!      the `None` arm lacks it. `mark_dying_commit_pending_exit`'s
//!      idx-scoped commit loop (`slot.3 = true` for every
//!      `slot.0 == thread_idx`) is the second-order promoter.
//! R-CLASS3-R1-2 (n): the `!dying && *committed` drain arm is
//!      self-defeated by the fail-closed restore
//!      `was_dying || pending_exit_committed` (census 6) — a refused
//!      door delete inside the stale-committed window leaves
//!      `dying=true` on the innocent occupant, disqualifying the drain
//!      (`dying && non-Inactive` -> `_ => None`).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const MICROTENSOR: &str = "llm_agent/src/microtensor.rs";
    const REPORT_MD: &str = "docs/reviews/REVIEW-CLASS3-R1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class3-r1-rev-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// R-CLASS3-R1-1 (defect truth, half 1): the door erase frees the
    /// slot BEFORE releasing the record — `*thread = None` precedes
    /// `release_pending_exit` inside `delete_thread_impl`, and the
    /// release stays door-only (`if !reaping`). A corrective that
    /// makes erase+release atomic (release before the `None` write or
    /// under the hold) flips this pin.
    #[test]
    fn r1_rev_release_runs_post_erase_gap() {
        let sched = read_anchor(SCHED);
        assert_eq!(
            sched
                .matches("release_pending_exit(thread_idx, erased_vspace, erased_vspace_gen);") // Re-aim (class3-r3-corr): keyed call
                .count(),
            1,
            "release_pending_exit call-site census drifted"
        );
        // Re-aim (exit-status-r2-corr): 2 -> 1 — F-ES1R1-1 moved the
        // KILLED stamp inside the erase hold under `match reaping`
        // (stamp-then-erase); the release gate is now the only
        // `if !reaping` site. The ordering asserts below still bind
        // the defect shape (erase < release).
        assert_eq!(sched.matches("if !reaping {").count(), 1);
        let imp = sched.find("fn delete_thread_impl(").unwrap();
        let tail = &sched[imp..];
        let none_free = tail.find("*thread = None;").unwrap();
        let gate = tail.find("if !reaping {").unwrap();
        let rel = tail
            .find("release_pending_exit(thread_idx, erased_vspace, erased_vspace_gen);") // Re-aim (class3-r3-corr): keyed call
            .unwrap();
        assert!(
            none_free < gate && gate < rel,
            "defect shape changed: erase < !reaping < release no longer holds"
        );
        // The committed refusals stay AHEAD of the erase — the door
        // release can still only ever see uncommitted leftovers.
        assert_eq!(
            tail.matches("if !reaping && pending_exit_committed(thread_idx) {")
                .count(),
            2,
            "committed-refusal gate census drifted (expect preflight + authoritative)"
        );
        let first_refusal = tail
            .find("if !reaping && pending_exit_committed(thread_idx) {")
            .unwrap();
        assert!(
            first_refusal < none_free,
            "committed refusal moved behind the slot free"
        );
    }

    /// R-CLASS3-R1-1 (defect truth, half 2) — REVISED at
    /// class3-r2-corr: the sweep's erased-incumbent re-drive arm is
    /// now `None if *committed => Some(None)` — gated on the record's
    /// committed field, the same predicate as the `!dying &&
    /// *committed` sibling. The bare arm was the defect; this pin now
    /// binds the guarded shape.
    #[test]
    fn r1_rev_none_redrive_arm_unguarded() {
        let sched = read_anchor(SCHED);
        let sweep = sched
            .find("let due: [(usize, crate::mm::address::PhysAddr, u64, bool); 8] = {")
            .expect("sweep due-snapshot gone");
        let tail = &sched[sweep..];
        // Re-aim (class3-r2-corr): the arm is committed-gated; the
        // bare `None => Some(None)` form is the defect and is gone.
        assert!(
            tail.contains("None if *committed => Some(None)"),
            "erased-incumbent committed-gated re-drive arm gone"
        );
        assert!(
            !tail.contains("None => Some(None)"),
            "unguarded erased-incumbent arm resurfaced"
        );
        assert!(
            tail.contains("Some(entry) if !entry.tcb.dying && *committed => Some(None)"),
            "stale-committed re-drive arm gone"
        );
        // Second-order: the commit loop still promotes EVERY record
        // naming the index — an uncommitted survivor gets promoted by
        // the recycled occupant's own commit.
        let mark = sched.find("fn mark_dying_commit_pending_exit(").unwrap();
        let mtail = &sched[mark..];
        let loop_pos = mtail.find("slot.0 == thread_idx").unwrap();
        let set_pos = mtail.find("slot.3 = true;").unwrap();
        assert!(loop_pos < set_pos && set_pos - loop_pos < 400);
    }

    /// R-CLASS3-R1-2 (defect truth) — REVISED at class3-r2-corr: the
    /// fail-closed restore is now occupant-keyed at every refusal arm
    /// (census 6): `entry.tcb.generation == dead_generation &&
    /// was_dying` applies the saved flag only while the marked
    /// incarnation still owns the slot, and `pending_exit_committed_for`
    /// keys the committed consult to the occupant's (vspace,
    /// vspace_generation) — a recycled occupant inherits a clean flag.
    #[test]
    fn r2_mark_restore_or_s_committed_bit() {
        let sched = read_anchor(SCHED);
        // Re-aim (class3-r2-corr): re-derived onto the occupant-keyed
        // restore; the idx-only `was_dying || pending_exit_committed`
        // form was the defect and is gone.
        assert_eq!(
            sched
                .matches("entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)")
                .count(),
            6,
            "conditional-restore census drifted"
        );
        assert_eq!(
            sched
                .matches("was_dying || pending_exit_committed(thread_idx)")
                .count(),
            0,
            "idx-only committed restore resurfaced"
        );
        let sweep = sched
            .find("for (idx, vspace, vspace_gen, committed) in due.iter()")
            .unwrap();
        let tail = &sched[sweep..];
        assert!(tail.contains("_ => None"), "conservative skip arm gone");
        assert!(
            tail.contains("entry.tcb.dying && entry.tcb.state == ThreadState::Inactive"),
            "dying+Inactive reap probe gone"
        );
    }

    /// Verified (sound shapes — regression flips): inside
    /// `reap_exited_thread` the order is destroy < conditional erase <
    /// resolved classify < keyed consume behind `if resolved`; the
    /// still-active early return precedes the erase; "thread not found"
    /// counts as already-erased; both log arms are honest.
    #[test]
    fn r1_leg_order_and_keyed_consume_hold() {
        let sched = read_anchor(SCHED);
        let r = sched.find("fn reap_exited_thread(").unwrap();
        let tail = &sched[r..];
        let destroy = tail.find("destroy_vspace(vspace, vspace_gen)").unwrap();
        let del = tail
            .find("if let Some(thread_generation) = incumbent_generation")
            .unwrap();
        let res = tail.find("let resolved =").unwrap();
        let gate = tail.find("if resolved {").unwrap();
        let consume = tail
            .find("slot.0 == thread_idx && slot.1 == vspace && slot.2 == vspace_gen")
            .unwrap();
        assert!(destroy < del && del < res && res < gate && gate < consume);
        let active = tail
            .find("\"cannot destroy the active VSpace\" | \"cannot destroy a VSpace active on a CPU\"")
            .unwrap();
        assert!(active < del);
        assert!(tail.contains("Ok(()) | Err(\"thread not found\") => {}"));
        assert!(tail.contains("RETAINED — partial destroy, bounded"));
        assert!(tail.contains("dropped — destroy settled"));
        // Exactly one consume site, fully keyed.
        let mut off = 0usize;
        let mut n = 0usize;
        while let Some(p) = tail[off..].find("slot.0 == thread_idx") {
            assert!(
                tail[off + p..].starts_with(
                    "slot.0 == thread_idx && slot.1 == vspace && slot.2 == vspace_gen"
                ),
                "idx-only pending-exit consume resurfaced"
            );
            n += 1;
            off += p + 1;
        }
        assert_eq!(n, 1);
    }

    /// Verified: tmpfs CREATE-existing scrubs `[..len]` BEFORE
    /// truncating; the `fill(0)` census is exactly 2; the int4 group
    /// count is a checked add with no surviving plain form.
    #[test]
    fn r2r3_verified_shapes_hold() {
        let t = read_anchor(TMPFS);
        assert_eq!(
            t.matches("arena.release(f)")
                .count(),
            2
        );
        let arm = t.find("Existing name").unwrap();
        let fill = t[arm..]
            .find("arena.release(f)")
            .unwrap();
        let lenz = t[arm..].find("files[f].len = 0;").unwrap();
        assert!(fill < lenz);
        let mt = read_anchor(MICROTENSOR);
        assert!(mt.contains("let padded = k.checked_add(group_size - 1)?;"));
        assert_eq!(mt.matches("k + group_size - 1").count(), 0);
    }

    /// Deliverables: report, ledger row, sidecar, END decl.
    #[test]
    fn deliverables_present() {
        let rep = read_anchor(REPORT_MD);
        for k in ["R-CLASS3-R1-1", "R-CLASS3-R1-2", "REVISE"] {
            assert!(rep.contains(k), "report missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t
            .lines()
            .filter(|l| l.starts_with("| ") && l.contains('`'))
            .last()
            .expect("no ledger rows");
        assert!(
            last.contains("| class3-r1-rev-1 |") || successor_admits("| class3-r1-rev-1 |"),
            "class3-r1-rev-1 ledger row missing from END"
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
            lib.matches("pub mod r_class3_r1_rev1;").count(),
            1,
            "r_class3_r1_rev1 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_class3_r1_rev1;" || crate::successor_admits(last_mod),
            "r_class3_r1_rev1 is not the END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_class3_r1_rev1"),
            "MODS missing r_class3_r1_rev1"
        );
        assert!(
            successor_admits("| class3-r1-rev-1 |"),
            "ROWS missing | class3-r1-rev-1 |"
        );
    }
}

// Re-aim (u42): release delegates full-page scrubbing and ownership
// return to the actual storage.rs arena before file metadata changes.
