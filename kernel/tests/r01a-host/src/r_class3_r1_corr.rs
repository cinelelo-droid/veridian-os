//! Lane `corr/class-3-r1` (r_class3_r1_corr): the corrective closing
//! `docs/reviews/REVIEW-CLASS3.md` (rev/class-3, REVISE 0c/0M/1m/3n).
//! Report `docs/corr/CLASS3-R1-CORRECTIVE.md`; commit
//! `class3-r1-corr: ×N`.
//!
//! R-CLASS3-1 (the minor): F-C3B-1's retained pending-exit record was
//!      dead code — `delete_thread_impl`'s unconditional
//!      `release_pending_exit` fired inside the reaper's own erase,
//!      BEFORE the `resolved` gate, so the record dropped on exactly
//!      the partial-destroy path it was meant to outlive, and the
//!      sweep's dying+Inactive probe could never re-drive a record
//!      whose slot already read `None`. Now: the release arm is
//!      `if !reaping` (door-facing erases only — a committed record
//!      already refuses door erases, so only speculative leftovers
//!      drain there); the reaper's erase runs ONLY when the sweep
//!      probed a dying+Inactive incumbent (`Option<u64>` identity);
//!      the consume keys on the full (idx, vspace, vspace_gen)
//!      identity; and the sweep re-drives destroy-only (probe
//!      `Some(None)`) when the incumbent is erased or the record is a
//!      stale committed one naming a recycled, non-dying occupant.
//!      Both directions: fully-resolved ⇒ released; partial destroy
//!      ⇒ retained AND re-driveable until the tombstone refusal
//!      converges it.
//! R-CLASS3-2: tmpfs CREATE-on-existing scrubs the resident extent
//!      (`fill(0)` over `[..len]`) BEFORE truncating — a
//!      write-100 → CREATE → write-10 → DELETE no longer leaves
//!      bytes 10..100 resident.
//! R-CLASS3-3: `from_int4_parts`' group count is
//!      `k.checked_add(group_size - 1)?` — the last plain add beside
//!      the checked site can't wrap `groups` to 0.
//! R-CLASS3-4: the window was real (idx-only consume between the
//!      delete and the gate could clear a recycled index's fresh
//!      record) — closed by the keyed consume above.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const TMPFS: &str = "tmpfs/src/main.rs";
    const MICROTENSOR: &str = "llm_agent/src/microtensor.rs";
    const REPORT_MD: &str = "docs/corr/CLASS3-R1-CORRECTIVE.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/class3-r1-corr.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// R-CLASS3-1 (release direction): the pending-exit release inside
    /// `delete_thread_impl` is gated to the door-facing path — the
    /// reaper's own erase must not drop the record before `resolved`
    /// classifies the destroy.
    #[test]
    fn r1_release_gated_to_door_path() {
        let sched = read_anchor(SCHED);
        assert_eq!(
            sched
                .matches("release_pending_exit(thread_idx, erased_vspace, erased_vspace_gen);") // Re-aim (class3-r3-corr): keyed call
                .count(),
            1,
            "release_pending_exit call-site census drifted"
        );
        let impl_start = sched.find("fn delete_thread_impl(").unwrap();
        let gate = sched
            .find("if !reaping {")
            .expect("release arm lost its !reaping gate");
        let rel = sched
            .find("release_pending_exit(thread_idx, erased_vspace, erased_vspace_gen);") // Re-aim (class3-r3-corr): keyed call
            .unwrap();
        assert!(
            impl_start < gate && gate < rel,
            "release arm escaped delete_thread_impl"
        );
        assert!(
            rel - gate < 200,
            "release_pending_exit no longer inside the !reaping arm"
        );
        // The door-facing release is safe BECAUSE committed records
        // refuse door erases upstream — the refusal checks stay.
        assert!(
            sched.contains("pending_exit_committed(thread_idx)"),
            "committed-record door refusal gone"
        );
    }

    /// R-CLASS3-1 (retain direction): inside `reap_exited_thread` the
    /// order is destroy → conditional erase → resolved-classify →
    /// keyed consume — and the consume sits behind `if resolved`, so
    /// a partial destroy retains the record.
    #[test]
    fn r1_retain_then_consume_both_directions() {
        let sched = read_anchor(SCHED);
        let r = sched.find("fn reap_exited_thread(").unwrap();
        let tail = &sched[r..];
        let destroy = tail
            .find("destroy_vspace(vspace, vspace_gen)")
            .expect("record-identity destroy call gone");
        let del = tail
            .find("if let Some(thread_generation) = incumbent_generation")
            .expect("conditional erase leg gone");
        let res = tail.find("let resolved =").unwrap();
        let gate = tail.find("if resolved {").unwrap();
        let consume = tail
            .find("slot.0 == thread_idx && slot.1 == vspace && slot.2 == vspace_gen")
            .expect("keyed consume gone");
        assert!(
            destroy < del && del < res && res < gate && gate < consume,
            "reap leg order drifted: destroy < erase < resolved < consume"
        );
        // Retained/partial log arm survives and is honest again.
        assert!(tail.contains("RETAINED — partial destroy, bounded"));
        assert!(tail.contains("dropped — destroy settled"));
        // The erase is identity-scoped and "thread not found" still
        // counts as already-erased so the resolved gate keeps the
        // record's fate.
        assert!(tail.contains("delete_thread_reaping(thread_idx, Some(thread_generation))"));
        assert!(tail.contains("Ok(()) | Err(\"thread not found\") => {}"));
        // A still-active destroy returns early WITHOUT touching the
        // record — the retry arm precedes the erase leg.
        let active = tail
            .find("\"cannot destroy the active VSpace\" | \"cannot destroy a VSpace active on a CPU\"")
            .expect("active-retry arm gone");
        assert!(active < del, "active retry moved after the erase leg");
    }

    /// R-CLASS3-1 (re-drive): the sweep hands the full record identity
    /// to the reaper and re-drives destroy-only when the incumbent is
    /// already erased (`None => Some(None)`) or is a recycled live
    /// occupant named by a stale COMMITTED record
    /// (`!dying && *committed => Some(None)`); a live occupant's own
    /// uncommitted record is never driven.
    #[test]
    fn r1_sweep_redrives_retained_records() {
        let sched = read_anchor(SCHED);
        assert!(
            sched.contains("let due: [(usize, crate::mm::address::PhysAddr, u64, bool); 8] = {")
        );
        assert!(sched.contains("for (idx, vspace, vspace_gen, committed) in due.iter()"));
        // Re-aim (class3-r2-corr): R-CLASS3-R1-1 gated the
        // erased-incumbent arm on `*committed` — the bare
        // `None => Some(None)` form is the defect, gone on purpose.
        assert!(
            sched.contains("None if *committed => Some(None)"),
            "erased-incumbent re-drive arm gone"
        );
        assert!(
            !sched.contains("None => Some(None)"),
            "unguarded erased-incumbent arm resurfaced"
        );
        assert!(
            sched.contains("Some(entry) if !entry.tcb.dying && *committed => Some(None)"),
            "stale-committed re-drive arm gone"
        );
        assert!(sched.contains("entry.tcb.dying && entry.tcb.state == ThreadState::Inactive"));
        assert!(
            sched.contains("reap_exited_thread(*idx, incarnation, *vspace, *vspace_gen)"),
            "sweep no longer passes record identity"
        );
        assert!(sched.contains("incumbent_generation: Option<u64>"));
    }

    /// R-CLASS3-4: every consume in the record table keys on the full
    /// (idx, vspace, vspace_gen) identity — no bare idx-scoped clear
    /// can hit a recycled index's fresh record.
    #[test]
    fn r1_consume_keyed_on_full_identity() {
        let sched = read_anchor(SCHED);
        let r = sched.find("fn reap_exited_thread(").unwrap();
        let tail = &sched[r..];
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
        assert_eq!(n, 1, "expected exactly one keyed consume site");
        // The cleared slot still writes the usize::MAX sentinel.
        assert!(
            sched.contains("*slot = (usize::MAX, crate::mm::address::PhysAddr::ZERO, 0, false);")
        );
    }

    /// R-CLASS3-2: the CREATE-existing arm scrubs the resident extent
    /// before truncating — same `fill(0)` mechanism as the DELETE arm.
    #[test]
    fn r2_tmpfs_create_scrubs_before_truncate() {
        let t = read_anchor(TMPFS);
        assert_eq!(
            t.matches("arena.release(f)")
                .count(),
            2,
            "expected scrub fills on CREATE-existing AND DELETE arms"
        );
        let arm = t.find("Existing name").expect("CREATE-existing arm gone");
        let fill = t[arm..]
            .find("arena.release(f)")
            .unwrap();
        let lenz = t[arm..].find("files[f].len = 0;").unwrap();
        assert!(fill < lenz, "truncate precedes the extent scrub");
    }

    /// R-CLASS3-3: the group count inside the Option-returning
    /// `from_int4_parts` is checked — no plain `k + group_size - 1`.
    #[test]
    fn r3_int4_group_count_checked() {
        let mt = read_anchor(MICROTENSOR);
        assert!(
            mt.contains("let padded = k.checked_add(group_size - 1)?;"),
            "checked group-count add gone"
        );
        assert_eq!(
            mt.matches("k + group_size - 1").count(),
            0,
            "unchecked group-count add resurfaced"
        );
    }

    /// Deliverables: report, ledger row, sidecar, END decl.
    #[test]
    fn deliverables_present() {
        let rep = read_anchor(REPORT_MD);
        for k in ["R-CLASS3-1", "R-CLASS3-2", "R-CLASS3-3", "R-CLASS3-4"] {
            assert!(rep.contains(k), "report missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t
            .lines()
            .filter(|l| l.starts_with("| ") && l.contains('`'))
            .last()
            .expect("no ledger rows");
        assert!(
            last.contains("| class3-r1-corr |") || successor_admits("| class3-r1-corr |"),
            "class3-r1-corr ledger row missing from END"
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
            lib.matches("pub mod r_class3_r1_corr;").count(),
            1,
            "r_class3_r1_corr declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_class3_r1_corr;" || crate::successor_admits(last_mod),
            "r_class3_r1_corr is not the END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_class3_r1_corr"),
            "MODS missing r_class3_r1_corr"
        );
        assert!(
            successor_admits("| class3-r1-corr |"),
            "ROWS missing | class3-r1-corr |"
        );
    }
}

// Re-aim (u42): release delegates full-page scrubbing and ownership
// return to the actual storage.rs arena before file metadata changes.
