//! Lane `corr/class-3-r2` (r_class3_r2_corr): the corrective closing
//! REVIEW-CLASS3-R1 (`docs/reviews/REVIEW-CLASS3-R1.md`, verdict REVISE
//! 0c/0M/1m/1n). Doc `docs/corr/CLASS3-R2-CORRECTIVE.md`; commit
//! `class3-r2-corr: ×N`.
//!
//! R-CLASS3-R1-1 (m) — CLOSED: the sweep's erased-incumbent re-drive
//!      arm is now `None if *committed => Some(None)` — the same
//!      `*committed` predicate as the `!dying && *committed` sibling.
//!      A `None` probe inside the door erase's post-`None` /
//!      pre-release gap can pair with a still-SPECULATIVE record; the
//!      bare arm destroy-drove it, tearing down a live-but-inactive
//!      shared VSpace while the exit was still abortable. Uncommitted
//!      leftovers are drained by the door's own post-erase
//!      `release_pending_exit`, not the sweep.
//! R-CLASS3-R1-2 (n) — CLOSED: the six fail-closed `dying` restores
//!      are occupant-keyed — `entry.tcb.dying = (entry.tcb.generation
//!      == dead_generation && was_dying) ||
//!      pending_exit_committed_for(thread_idx,
//!      entry.tcb.vspace_root, entry.tcb.vspace_generation)` — so a
//!      stale committed record from a freed occupant cannot poison
//!      `dying` on the recycled occupant (the `!dying && *committed`
//!      drain arm stays effective). `was_dying` applies only while the
//!      marked incarnation still owns the slot; the committed consult
//!      keys on the occupant's (vspace, vspace_generation) — a record
//!      minted from the exiting thread's own vspace identity.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const DOC: &str = "docs/corr/CLASS3-R2-CORRECTIVE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class3-r2-corr.cmd.txt";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// R-CLASS3-R1-1 (fix truth): the erased-incumbent arm is
    /// `None if *committed => Some(None)` — committed-gated like its
    /// sibling; the bare `None => Some(None)` form is gone from the
    /// sweep. The door release still runs post-erase and door-only —
    /// the correct drain for uncommitted leftovers.
    #[test]
    fn r1_redrive_arm_committed_gated() {
        let sched = read_anchor(SCHED);
        let sweep = sched
            .find("let due: [(usize, crate::mm::address::PhysAddr, u64, bool); 8] = {")
            .expect("sweep due-snapshot gone");
        let tail = &sched[sweep..];
        assert_eq!(
            tail.matches("None if *committed => Some(None)").count(),
            1,
            "the committed-gated erased-incumbent arm is not unique/present"
        );
        assert_eq!(
            tail.matches("None => Some(None)").count(),
            0,
            "the unguarded erased-incumbent arm resurfaced"
        );
        assert!(
            tail.contains("Some(entry) if !entry.tcb.dying && *committed => Some(None)"),
            "stale-committed re-drive arm gone"
        );
        assert!(
            tail.contains(
                "Some(entry) if entry.tcb.dying && entry.tcb.state == ThreadState::Inactive"
            ),
            "dying+Inactive reap arm gone"
        );
        assert!(tail.contains("_ => None"), "conservative skip arm gone");
        // The gap the review described is unchanged and now harmless:
        // erase precedes the door-only release.
        let imp = sched.find("fn delete_thread_impl(").unwrap();
        let dtail = &sched[imp..];
        let none_free = dtail.find("*thread = None;").unwrap();
        let gate = dtail.find("if !reaping {").unwrap();
        let rel = dtail
            .find("release_pending_exit(thread_idx, erased_vspace, erased_vspace_gen);") // Re-aim (class3-r3-corr): keyed call
            .unwrap();
        assert!(
            none_free < gate && gate < rel,
            "erase < !reaping < release ordering moved"
        );
        assert_eq!(
            sched
                .matches("release_pending_exit(thread_idx, erased_vspace, erased_vspace_gen);") // Re-aim (class3-r3-corr): keyed call
                .count(),
            1
        );
        // Re-aim (merge exit-status-r1): second `if !reaping` gate is the
        // r1 non-reaper KILLED stamp (F-ES1-2).
        // Re-aim (merge exit-status-r2-corr): stamp-then-erase turned the
        // kill-stamp leg into a `match reaping` arm — back to one gate.
        assert_eq!(sched.matches("if !reaping {").count(), 1);
    }

    /// R-CLASS3-R1-2 (fix truth): all six fail-closed restores are
    /// occupant-keyed; zero survivors of the idx-only
    /// `was_dying || pending_exit_committed(thread_idx)` form.
    #[test]
    fn r2_restore_occupant_keyed_x6() {
        let sched = read_anchor(SCHED);
        assert_eq!(
            sched
                .matches("entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)")
                .count(),
            6,
            "occupant-keyed restore census drifted"
        );
        let f = flat(&sched);
        assert_eq!(
            f.matches(
                "entry.tcb.dying=(entry.tcb.generation==dead_generation&&was_dying)||pending_exit_committed_for(thread_idx,entry.tcb.vspace_root,entry.tcb.vspace_generation,);"
            )
            .count(),
            6,
            "full occupant-keyed restore census drifted"
        );
        assert_eq!(
            sched
                .matches("was_dying || pending_exit_committed(thread_idx)")
                .count(),
            0,
            "idx-only committed restore resurfaced"
        );
        assert_eq!(sched.matches("entry.tcb.dying = false").count(), 0);
    }

    /// `pending_exit_committed_for` is defined once, keys the full
    /// record identity `(idx, vspace, vspace_gen)` plus `committed`,
    /// and is called exactly at the six restore sites — the idx-scoped
    /// reader keeps only its two refusal-gate callers.
    #[test]
    fn committed_for_keys_full_record_identity() {
        let sched = read_anchor(SCHED);
        let f = flat(&sched);
        assert_eq!(sched.matches("fn pending_exit_committed_for(").count(), 1);
        // Call sites are multi-line — count the flat `_(thread_idx,`
        // prefix (the def's first arg is `thread_idx: usize`).
        assert_eq!(
            f.matches("pending_exit_committed_for(thread_idx,").count(),
            6,
            "pending_exit_committed_for call-site census drifted"
        );
        assert!(
            f.contains(
                "fnpending_exit_committed_for(thread_idx:usize,vspace:crate::mm::address::PhysAddr,vspace_generation:u64,)"
            ),
            "pending_exit_committed_for signature moved"
        );
        assert!(
            f.contains("*idx==thread_idx&&*vs==vspace&&*r#gen==vspace_generation&&*committed"),
            "the occupant-keyed scan loosened its identity key"
        );
        // The idx-scoped reader survives only at the two refusal gates.
        assert_eq!(
            sched.matches("pending_exit_committed(thread_idx)").count(),
            2,
            "idx-scoped committed reader census drifted"
        );
        assert_eq!(
            sched
                .matches("if !reaping && pending_exit_committed(thread_idx) {")
                .count(),
            2,
            "committed-refusal gate census drifted"
        );
        // The mark's capture precedes the mark; the idx-scoped commit
        // promotion (`slot.3 = true` per matching idx) is unchanged —
        // benign post-gate since destroys are identity-pinned.
        assert!(
            f.contains("was_dying=entry.tcb.dying;dead_generation=entry.tcb.generation;entry.tcb.dying=true;"),
            "the mark's was_dying/dead_generation capture moved"
        );
        let mark = sched.find("fn mark_dying_commit_pending_exit(").unwrap();
        let mtail = &sched[mark..];
        let loop_pos = mtail.find("slot.0 == thread_idx").unwrap();
        let set_pos = mtail.find("slot.3 = true;").unwrap();
        assert!(loop_pos < set_pos && set_pos - loop_pos < 400);
    }

    /// The lib.rs harness mock mirrors the occupant-keyed restore and
    /// carries `pending_exit_committed_for`.
    #[test]
    fn mock_parity_occupant_keyed() {
        let l = read_anchor(LIB_RS);
        let f = flat(&l);
        assert!(
            f.contains(
                "entry.tcb.dying=(entry.tcb.generation==dead_generation&&was_dying)||pending_exit_committed_for(thread_idx,entry.tcb.vspace_root,entry.tcb.vspace_generation,)"
            ),
            "the mock delete gate lost the occupant-keyed restore"
        );
        assert!(
            f.contains("pubfnpending_exit_committed_for("),
            "the mock lacks pending_exit_committed_for"
        );
    }

    /// Prior-lane re-aims landed with `Re-aim (class3-r2-corr)`
    /// markers on every pin that bound the old shapes.
    #[test]
    fn re_aims_landed() {
        for file in [
            "kernel/tests/r01a-host/src/r_class3_r1_rev1.rs",
            "kernel/tests/r01a-host/src/r_class3_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_i_rev2.rs",
            "kernel/tests/r01a-host/src/r_i_rev1.rs",
            "kernel/tests/r01a-host/src/r_i1_corr2.rs",
            "kernel/tests/r01a-host/src/r_i2_corr.rs",
            "kernel/tests/r01a-host/src/r_i_rev3.rs",
            "kernel/tests/r01a-host/src/r_mem_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_tcb_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_tcb_rev1.rs",
            "kernel/tests/r01a-host/src/r_tcb_audit1.rs",
            "kernel/tests/r01a-host/src/r_sched_audit1.rs",
            "kernel/tests/r01a-host/src/r_virt_corr.rs",
            "kernel/tests/r01a-host/src/r_sch_r1_corr.rs",
        ] {
            assert!(
                read_anchor(file).contains("Re-aim (class3-r2-corr)"),
                "{file} missing the Re-aim (class3-r2-corr) marker"
            );
        }
        // No `||`-joined historical disjunct was added — the lane adds
        // zero assert bodies carrying ALL of `Re-aim (`, `||`,
        // `.contains(` (the disjunct-admission census stays 17).
    }

    /// Deliverables: corrective doc, ledger END row, sidecar, END decl.
    #[test]
    fn deliverables_present() {
        let doc = read_anchor(DOC);
        for k in [
            "R-CLASS3-R1-1",
            "R-CLASS3-R1-2",
            "None if *committed => Some(None)",
            "pending_exit_committed_for",
        ] {
            assert!(doc.contains(k), "corrective doc missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t
            .lines()
            .filter(|l| l.starts_with("| ") && l.contains('`'))
            .last()
            .expect("no ledger rows");
        // Re-aim (class3-r2-rev-1): successor ledger rows may sit past
        // END — admit them through the union.
        assert!(
            // Re-aim (merge exit-status-r2-corr): later lanes append below;
            // presence is the invariant, last-ness belongs to the newest row.
            t.contains("| class3-r2-corr |"),
            "class3-r2-corr ledger row missing"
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
            lib.matches("pub mod r_class3_r2_corr;").count(),
            1,
            "r_class3_r2_corr declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_class3_r2_corr;" || crate::successor_admits(last_mod),
            "r_class3_r2_corr is not the END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_class3_r2_corr"),
            "MODS missing r_class3_r2_corr"
        );
        assert!(
            successor_admits("| class3-r2-corr |"),
            "ROWS missing | class3-r2-corr |"
        );
    }
}
