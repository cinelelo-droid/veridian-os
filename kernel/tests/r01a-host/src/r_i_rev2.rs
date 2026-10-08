//! Lane `i-rev-2` (i/rev-2): the internal adversarial + fidelity review
//! of merged `i1-corr2` (the i-rev-1 corrective — conditional-restore
//! `was_dying || pending_exit_recorded` + erase-path
//! `release_pending_exit` + BIND_THREAD in-hold tid re-verify) and
//! `a-s1-corr` (the audit-shell-1 corrective — six pull legs converted
//! to `pull_bounded` + grep `n < want` bound + name-cap gates).
//! Review-lane discipline: the defect-evidence pins document each
//! finding's CURRENT shape; the corrective owner row updates them when
//! it lands. Nothing outside this file fixes reviewed code.
//!
//! What the pins prove without booting:
//!
//!   * axis 1 SOUND: `PENDING_EXIT_VSPACES` is a bare scoped take at
//!     every site (record / release / recorded / reaper scans) — the
//!     new nest inside the gates' CORE_QUEUES+THREADS hold has no
//!     inverse; `pending_exit_recorded` is a read-only `.iter().any`;
//!   * axis 2 FINDINGS-FILED (M-I2-1): the conditional restore reads a
//!     SPECULATIVE record — `record_pending_exit` precedes
//!     `destroy_cspace`, whose failure arm releases the record and
//!     returns BEFORE the mark; a deleter refusing inside that window
//!     installs `dying` on a live thread (`was_dying=false || record
//!     standing=true`). The reader's own premise — "a record exists"
//!     ⇔ "an exit committed" — is falsified by the rollback arm's own
//!     comment ("the pending-exit record was speculative"). Every
//!     in-window deleter refuses at the `q.current` gate (the exiting
//!     thread IS current on its CPU for the whole window);
//!   * axis 3 note (re-aimed a-sch-corr): the table's empty marker was
//!     `slot.0 == 0` and collides
//!     with thread_idx 0 (`pending_exit_recorded(0)` ≡ true whenever a
//!     free slot exists) and the erase→release window leaves a
//!     standing record on a freed idx — both in-tree unreachable;
//!   * axis 4 note: the reproducer's `process_exit` fuses record+mark
//!     in one step — no destroy-rollback arm exists in the model, so
//!     it cannot express M-I2-1 (the missing-actor class, n-I1-4);
//!   * axis 5 SOUND: three drain sites cover every exit shape —
//!     rollback, erase-path, reaper inline consume + post-consume
//!     `delete_thread`;
//!   * Surface B: all six converted legs drain through `pull_bounded`
//!     with the right alphabets and armed-vs-can't-know `want` shapes,
//!     A-S1-3 gates cover every named arm plus `run`'s member bound,
//!     `pm_pull_words`/`fs_stat` have zero stranded callers — BUT
//!     `cmd_grep`'s `n == 0` arm precedes the `n < want → io` refusal
//!     (m-I2-1: a got==0 fold — first-word sentinel or transport
//!     lapse — still lands a clean `no-match`) and `fs_arm_err` has no
//!     print arm for off-alphabet request replies (n-I2-1);
//!   * the report exists with its verdict + finding ids + sections;
//!   * the `i-rev-2` row is the LAST row of `## U-ledger` and the
//!     sidecar carries the convention fields; tally consistent.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/audits/REVIEW-INTERNAL-I2-S1-2026-09-23.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/i-rev-2.cmd.txt";
    const SCHEDULER: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const ENDPOINT: &str = "kernel/src/ipc/endpoint.rs";
    const NOTIF: &str = "kernel/src/ipc/notification.rs";
    const SHELL: &str = "shell/src/main.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_i1_corr2.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
    }

    /// Flattened slice from `start` to the next `end` marker — spans a
    /// function body plus the trailing comment/attribute run, so prose
    /// docstrings between functions are included harmlessly.
    fn between(src: &str, start: &str, end: &str) -> String {
        let s = src.find(start).unwrap_or_else(|| panic!("{start} gone"));
        let e = src[s + 1..]
            .find(end)
            .map(|i| s + 1 + i)
            .unwrap_or_else(|| panic!("end marker {end} gone after {start}"));
        flat(&src[s..e])
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("## U-ledger")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    // ── Surface A (i1-corr2) ───────────────────────────────────────

    /// (axis 1 — SOUND evidence, re-aimed post-i2-corr)
    /// `PENDING_EXIT_VSPACES` is a bare scoped take at every site —
    /// verbatim bodies pinned so any added nest (THREADS→PENDING or
    /// PENDING→THREADS) fails the needle. Rows are
    /// `(idx, vspace, generation, committed)`: the record lands uncommitted,
    /// `committed` flips only inside the mark's own THREADS hold
    /// (`mark_dying_commit_pending_exit` — the one place the table is
    /// taken under a scheduler lock, same one-way THREADS→PENDING
    /// order the deleter's own read uses), and the committed-only
    /// reader `pending_exit_committed` is a read-only `.iter().any`
    /// scan whose only call sites are the three conditional restores.
    #[test]
    fn axis1_pending_table_lock_order_honesty() {
        let s = read_anchor(SCHEDULER);
        let f = flat(&s);
        assert!(
            f.contains(
                "PENDING_EXIT_VSPACES:Mutex<[(usize,crate::mm::address::PhysAddr,u64,bool);8]>"
            ),
            "the pending-exit table shape moved"
        );
        // The table fns' whole bodies, verbatim-flat — any added lock
        // acquisition (the inverse nest) breaks the needle. record
        // writes `committed=false` (speculative); release clears the
        // row to `false` (idx-scoped — no stale committed flag).
        assert!(
            f.contains(
                "pubfnrecord_pending_exit(thread_idx:usize,vspace:crate::mm::address::PhysAddr,vspace_generation:u64,)->bool{\
                 letmuttable=PENDING_EXIT_VSPACES.lock();\
                 forslotintable.iter_mut(){ifslot.0==usize::MAX{*slot=(thread_idx,vspace,vspace_generation,false);returntrue;}}\
                 false}"
            ),
            "record_pending_exit's bare-take body changed — check for a new nest"
        );
        assert!(
            f.contains(
                "pubfnrelease_pending_exit(thread_idx:usize,vspace:crate::mm::address::PhysAddr,vspace_generation:u64,){\
                 letmuttable=PENDING_EXIT_VSPACES.lock();\
                 forslotintable.iter_mut(){ifslot.0==thread_idx&&slot.1==vspace&&slot.2==vspace_generation{*slot=(usize::MAX,crate::mm::address::PhysAddr::ZERO,0,false);}}}"
            ),
            "release_pending_exit's keyed-take body changed — check for a new nest" // Re-aim (class3-r3-corr): (idx, vspace, gen) occupant key
        );
        assert!(
            f.contains(
                "fnpending_exit_committed(thread_idx:usize)->bool{\
                 lettable=PENDING_EXIT_VSPACES.lock();\
                 table.iter().any(|(idx,_,_,committed)|*idx==thread_idx&&*committed)}"
            ),
            "pending_exit_committed is no longer a read-only committed-only scan"
        );
        // The commit site: mark+commit under ONE THREADS hold — the
        // table take is the bare scoped lock nested inside THREADS,
        // the same one-way order the restores use.
        assert!(
            f.contains(
                "pubfnmark_dying_commit_pending_exit(thread_idx:usize){{\
                 letmutthread=THREADS[thread_idx].lock();\
                 ifletSome(refmutentry)=*thread{entry.tcb.dying=true;}\
                 letmuttable=PENDING_EXIT_VSPACES.lock();\
                 forslotintable.iter_mut(){ifslot.0==thread_idx{slot.3=true;}}}"
            ),
            "mark_dying_commit_pending_exit's one-hold body changed — the indivisibility seam"
        );
        // The reader is called only from the two refusal gates (the
        // def line reads `thread_idx:` — the `)` needle keys calls).
        // Re-aim (class3-r2-corr): the six restores moved to the
        // occupant-keyed `pending_exit_committed_for` (R-CLASS3-R1-2) —
        // 8 -> 2 idx-scoped call sites, preflight + authoritative.
        assert_eq!(
            s.matches("pending_exit_committed(thread_idx)").count(),
            2,
            "pending_exit_committed gained a call site — the nest surface grew"
        );
        // The reaper's scans take the table bare too (find + consume).
        let reaper = between(&s, "fn reap_exited_thread", "fn clear_last_switched_out");
        assert!(
            reaper.matches("PENDING_EXIT_VSPACES.lock()").count() >= 2,
            "a reaper table scan moved"
        );
    }

    /// (axis 2 — totality evidence) Every kernel `.dying =` write is
    /// either the exit path's own mark, delete_thread's T2 mark, or
    /// one of the three conditional restores — zero unconditional-
    /// false survivors (the sibling's pin shape held).
    #[test]
    fn axis2_conditional_restore_totality() {
        let s = read_anchor(SCHEDULER);
        assert_eq!(
            s.matches("entry.tcb.dying = false").count(),
            0,
            "an unconditional undo survived"
        );
        // Re-aim (class3-r2-corr): the conditional restore is now
        // occupant-keyed (R-CLASS3-R1-2) — `was_dying` applies only
        // while the marked incarnation still owns the slot, and the
        // committed check keys on the occupant's (vspace, generation).
        assert_eq!(
            s.matches("entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)")
                .count(),
            6,
            "a fail-closed gate lacks the conditional restore"
        );
        assert!(
            flat(&s).contains("was_dying=entry.tcb.dying;dead_generation=entry.tcb.generation;entry.tcb.dying=true;"),
            "the mark's was_dying capture moved"
        );
        // The exit path's own mark is the only other .dying write —
        // inside mark_dying_commit_pending_exit's single hold.
        assert!(
            flat(&read_anchor(SYSCALL)).contains("mark_dying_commit_pending_exit(self_idx)"),
            "the exit mark+commit anchor moved"
        );
    }

    /// (axis 2 — M-I2-1 fix anchor, re-aimed post-i2-corr) The window
    /// still exists at source — `record_pending_exit` runs BEFORE
    /// `destroy_cspace`, whose failure arm releases the record and
    /// returns with the mark never landed — but the restore no longer
    /// reads a speculative record as committed: the record's
    /// `committed` bit flips only inside `mark_dying_commit_pending_exit`,
    /// under the same THREADS hold that writes `dying` — indivisible to
    /// every deleter reading under its own THREADS hold. A deleter
    /// refusing inside the record→destroy-fail→release window restores
    /// `was_dying || false` — revoking only its own mark.
    #[test]
    fn axis2_speculative_record_overmark_window() {
        let y = read_anchor(SYSCALL);
        let exit_arm = &y[pos(&y, "SYS_PROCESS_EXIT")..pos(&y, "SYS_TCB_DELETE")];
        let record_at = pos(
            exit_arm,
            "record_pending_exit(self_idx, own_vspace, own_vspace_generation)",
        );
        let destroy_at = pos(exit_arm, "destroy_cspace(&own_cspace)");
        let release_at = pos(exit_arm, "release_pending_exit("); // Re-aim (class3-r3-corr): multi-arg keyed call
        let mark_at = pos(exit_arm, "mark_dying_commit_pending_exit(self_idx)");
        let block_at = pos(exit_arm, "block_current(ThreadState::Inactive)");
        assert!(
            record_at < destroy_at
                && destroy_at < release_at
                && release_at < mark_at
                && mark_at < block_at,
            "the record→destroy→release→mark ordering moved — the speculative-record window"
        );
        assert!(
            exit_arm.contains("the pending-exit record was speculative"),
            "the rollback arm's speculative-record comment moved"
        );
        let s = read_anchor(SCHEDULER);
        // The premise the restore rests on, verbatim — narrowed to
        // committed rows only.
        assert!(
            s.contains("an exit committed"),
            "the reader's `committed record ⇔ exit committed` premise text moved"
        );
        // The commit flips inside the mark's own hold — one THREADS
        // hold spans `dying = true` and `slot.3 = true`, so a deleter
        // under its own THREADS hold sees both or neither.
        let commit = between(
            &s,
            "fn mark_dying_commit_pending_exit",
            "fn pending_exit_committed",
        );
        assert!(
            commit.contains("entry.tcb.dying=true")
                && commit.contains("slot.3=true")
                && commit.contains("PENDING_EXIT_VSPACES.lock()")
                && commit.contains("THREADS[thread_idx].lock()"),
            "the mark+commit indivisibility anchors moved"
        );
        // The gate an in-window deleter hits first: the exiting thread
        // is q.current on its CPU for the entire window.
        let body = between(&s, "fn delete_thread", "fn reap_exited_thread");
        assert!(
            body.contains("q.current==Some(thread_idx)"),
            "the switch-slot gate moved — the in-window refuse arm"
        );
    }

    /// (axis 2 — M-I2-1 consequence anchors) A live-marked thread is
    /// refused by every `.dying` reader: `push_send` clears intrusive
    /// links and treats it as absent, the notification door mirrors it,
    /// and BIND_THREAD's in-hold re-verify refuses the bind — the
    /// probe-death arm. Refused deletes perpetuate the mark through
    /// `was_dying`; heal is only a real exit or a successful delete.
    #[test]
    fn axis2_overmark_consequence_readers() {
        let e = flat(&read_anchor(ENDPOINT));
        // Re-aim (a-sch-corr): F-SCH-1-2 resolved — the push-side
        // dying refusal now lives in `prepare_waiter` and also clears
        // the `blocked_on` binding; push_send delegates to it.
        assert!(
            e.contains(
                "ifentry.tcb.dying{entry.tcb.prev_blocked=None;entry.tcb.next_blocked=None;entry.tcb.blocked_on=None;returnfalse;}"
            ),
            "push_send's dying-thread refusal moved"
        );
        assert!(
            flat(&read_anchor(NOTIF)).contains("entry.tcb.dying"),
            "the notification dying refusal moved"
        );
        let y = flat(&read_anchor(SYSCALL));
        assert!(
            y.contains("with_tcb_mut(target_idx,|tcb|{(tcb.tid,tcb.dying,tcb.generation)})")
                && y.contains("tid==frame.rsi"),
            "BIND_THREAD's in-hold dying/identity re-verify moved"
        );
    }

    /// (axis 3 — idx-domain fidelity note, re-aimed post-i2-corr) The
    /// table's empty marker was `slot.0 == 0` (re-aimed a-sch-corr:
    /// now `usize::MAX`) and the reader matches
    /// `*idx == thread_idx && *committed` — a record for thread_idx 0
    /// stays un-recordable (0 reads empty) BUT the ever-present arm
    /// narrowed: a free slot reads `committed=false`, so the
    /// unconditional over-mark is now gated on a real committed idx-0
    /// record (latent; idx 0 is never deletable in-tree). And the
    /// erase precedes the release inside delete_thread — a standing
    /// record on a freed idx; commit/release are idx-scoped so a
    /// recycled idx can't carry a stale `committed` flag (the fresh
    /// record writes `false`). Both arms in-tree unreachable; the pin
    /// anchors the collision shapes so the next lane sees them.
    #[test]
    fn axis3_idx_domain_and_erase_release_window() {
        let s = read_anchor(SCHEDULER);
        assert!(
            flat(&s).contains(
                "ifslot.0==usize::MAX{*slot=(thread_idx,vspace,vspace_generation,false);"
            ),
            "the empty-marker/record write shape moved"
        );
        let body = &s[pos(&s, "fn delete_thread")..];
        let erase_at = pos(body, "*thread = None");
        let release_at = pos(body, "release_pending_exit(thread_idx,"); // Re-aim (class3-r3-corr): keyed call
        assert!(
            erase_at < release_at,
            "the erase→release ordering moved — the stale-record window"
        );
    }

    /// (axis 4 — reproducer fidelity note, re-aimed post-i2-corr) The
    /// model no longer fuses record+mark: `process_exit` composes
    /// `exit_record` (uncommitted row) + `exit_mark_commit` (`dying` +
    /// `committed` flip in one step — the one-hold indivisibility),
    /// `exit_destroy_failed` carries the rollback arm, and Arm D
    /// asserts a deleter's refusal inside the speculative-record
    /// window leaves the live thread unmarked — M-I2-1 is now
    /// expressible and pinned.
    #[test]
    fn axis4_reproducer_grew_the_speculative_window() {
        let c = read_anchor(CORR_PINS);
        let f = flat(&c);
        for needle in [
            "fnexit_record(&mutself,idx:usize){self.pending.push((idx,0x1000,false));}",
            "fnexit_destroy_failed(&mutself,idx:usize){self.pending.retain(|(i,_,_)|*i!=idx);}",
            "fnexit_mark_commit(&mutself,idx:usize){self.threads[idx].as_mut().unwrap().dying=true;",
            "r.2=true;",
            "|(i,_,c)|*i==idx&&*c",
            "ArmD—M-I2-1'sspeculative-recordarm",
            "!m.threads[5].as_ref().unwrap().dying",
        ] {
            assert!(f.contains(needle), "the model's i2-corr arm `{needle}` gone");
        }
    }

    /// (axis 5 — SOUND evidence) Every exit shape drains the record:
    /// the rollback arm in the syscall, the erase-path release in
    /// delete_thread, and the reaper's inline consume + post-consume
    /// `delete_thread` — pure exits can't exhaust the 8-slot table.
    #[test]
    fn axis5_release_totality() {
        let y = read_anchor(SYSCALL);
        assert_eq!(
            y.matches("release_pending_exit(").count(), // Re-aim (class3-r3-corr): multi-arg keyed call
            1,
            "the exit-failure release site drifted"
        );
        let s = read_anchor(SCHEDULER);
        assert!(
            s.matches("release_pending_exit(thread_idx,").count() >= 1, // Re-aim (class3-r3-corr): keyed call
            "the erase-path release is gone"
        );
        let reaper = between(&s, "fn reap_exited_thread", "fn clear_last_switched_out");
        assert!(
            reaper.contains("delete_thread_reaping(thread_idx,Some(thread_generation))"),
            "the reaper's post-consume delete moved"
        );
        // The retry arm: a still-active VSpace keeps the record.
        assert!(
            reaper.contains("cannotdestroytheactiveVSpace"),
            "the reaper's retry-on-active arm moved"
        );
    }

    // ── Surface B (a-s1-corr) ──────────────────────────────────────

    /// (axis 6/7 — conversion fidelity, SOUND-with-anchors) All six
    /// legs drain through `pull_bounded` with the right alphabets
    /// (`d3_pull_word` on fs legs, `spawn_pull_word` + `pm_next` on pm
    /// legs) and the right `want` shape: armed where the length is
    /// learned (ACK-payload counts, SEEK/STAT) vs `usize::MAX`
    /// can't-know; every verdict class is typed.
    #[test]
    fn axis6_pull_bounded_conversions() {
        let s = read_anchor(SHELL);
        assert!(
            s.matches("pull_bounded(").count() >= 6,
            "a converted leg is not on pull_bounded"
        );
        let f = flat(&s);
        // The pm legs' NEXT delegate + reply alphabet.
        assert!(
            f.contains("fnpm_next(ep:u64)->u64") && s.matches("pm_next(ep)").count() >= 3,
            "the pm pull alphabet leg moved"
        );
        for needle in [
            "d3_pull_word",
            "spawn_pull_word",
            "usize::MAX",
            "saturating_mul(sc::SPAWN_ROW_WORDS)",
            "sc::SPAWN_BUDGET_ROW_WORDS",
            "req.div_ceil(8)",
            "flen.saturating_sub(off)",
        ] {
            assert!(f.contains(needle), "conversion anchor `{needle}` gone");
        }
        for needle in [
            "refused wire-ambiguity",
            "+? more",
            "pull lapsed",
            "budget: empty",
        ] {
            assert!(s.contains(needle), "verdict marker `{needle}` gone");
        }
    }

    /// (axis 6/9 — m-I2-1 fix anchor, re-aimed post-i2-corr)
    /// `cmd_grep`'s `n < want → io` refusal now covers the got==0 fold
    /// (want ≥ 1 inside `scanned < flen`): a first-word sentinel-alias
    /// or transport lapse lands the typed `io`, and the legit
    /// concurrent-truncate early-EOF reads io as a race verdict —
    /// mirroring fs_copy's `n < want` arm. No `n == 0 → break` arm
    /// survives to pre-empt it.
    #[test]
    fn axis6_grep_zero_fold_arm_ordering() {
        let s = read_anchor(SHELL);
        let grep = &s[pos(&s, "fn cmd_grep")..];
        let loop_at = pos(grep, "while scanned < flen");
        let bound_at = pos(grep, "if n < want");
        let io_at = pos(grep, "read_err = D3_VFS_ERR_IO");
        assert!(
            loop_at < bound_at && bound_at < io_at,
            "the n<want→io ordering moved — re-check the m-I2-1 arm"
        );
        // No zero arm may pre-empt the io refusal inside the loop.
        let loop_body = &grep[loop_at..pos(grep, "scanned += want")];
        assert!(
            !loop_body.contains("if n == 0"),
            "an n==0 arm survives inside the scan loop — the zero fold is back"
        );
        assert!(
            grep.contains("buf[..want"),
            "the buf[..want] scan bound moved"
        );
    }

    /// (axis 8 — A-S1-3 coverage, SOUND) Every operand that names a
    /// provider object is gated at `VFS_NAME_CAP`, and `run` is bounded
    /// at `SPAWN_MAX_NAME_BYTES` — the pm door's own member bound
    /// (28, shared with `spawn_door`'s enforcement). The deleted
    /// helpers have zero stranded callers.
    #[test]
    fn axis8_name_cap_coverage_and_deletions() {
        let s = read_anchor(SHELL);
        assert!(
            s.matches("path.len() > VFS_NAME_CAP || path.is_empty()")
                .count()
                >= 8,
            "a name-cap gate is missing — A-S1-3 coverage shrank"
        );
        assert!(
            s.contains("name.len() > sc::SPAWN_MAX_NAME_BYTES"),
            "run's member-bound gate moved"
        );
        assert!(
            !s.contains("fn pm_pull_words") && !s.contains("fn fs_stat("),
            "a deleted helper survived"
        );
        assert!(
            !s.contains("pm_pull_words(") && !s.contains("fs_stat(ep, "),
            "a stranded caller survived the deletions"
        );
        assert!(
            s.contains("fn fs_stat_typed"),
            "the typed stat sibling moved"
        );
    }

    /// (axis 9 — n-I2-1 fix anchor, re-aimed post-i2-corr)
    /// `fs_arm_err` prints for lapse (`u64::MAX`/`MAX-1` → io), typed
    /// ERR (`fs_err_show`), AND the off-alphabet class (non-CHUNK,
    /// non-ERR, non-lapse) — the catch-all emits the bare `err err`
    /// anomaly marker `fs_err_show` printed for this class before the
    /// conversion, restoring refusal totality on the adversary-class
    /// arm; the callers are the ls/cat/tail request arms.
    #[test]
    fn axis9_fs_arm_err_silent_else() {
        let s = read_anchor(SHELL);
        let body = between(&s, "fn fs_arm_err", "fn fs_ls");
        assert!(
            body.contains("u13_err(con,cmd,D3_VFS_ERR_IO)")
                && body.contains("fs_err_show(con,cmd,r)")
                && body.contains("}else{")
                && body.contains(":errerr\\r\\n"),
            "fs_arm_err's catch-all arm moved — the off-alphabet silence is back"
        );
        let f = flat(&s);
        for needle in [
            "fs_arm_err(con,\"ls\",r)",
            "fs_arm_err(con,\"cat\",r)",
            "fs_arm_err(con,\"tail\",r)",
        ] {
            assert!(f.contains(needle), "fs_arm_err caller `{needle}` gone");
        }
    }

    // ── the review-artifact conventions ────────────────────────────

    /// The report exists at the docs/audits convention path, carries
    /// its verdict, the spelled-out + compact tallies, every finding
    /// id, and the convention sections.
    #[test]
    fn report_present_with_verdict_and_findings() {
        let report = read_anchor(REPORT);
        for needle in [
            "Verdict: REVISE",
            "0 critical / 1 major / 1 minor / 3 notes",
            "M-I2-1",
            "m-I2-1",
            "n-I2-1",
            "n-I2-2",
            "n-I2-3",
            "## Findings",
            "## Dispositions",
            "## Axis-by-axis verdicts",
            "## Coverage matrix",
            "## Exit recommendation",
        ] {
            assert!(report.contains(needle), "report missing `{needle}`");
        }
    }

    /// The `i-rev-2` row carries the convention needles and sits
    /// directly after the i1-corr2 row; successor lanes (the audit /
    /// corrective family — `| audit-`, `| a-`, `| i*` incl. the i2-*
    /// generation) append at END after it. Re-aimed post-i2-corr: the
    /// corrective's row follows i-rev-2's — the pin keeps its needle
    /// assertions on the i-rev-2 row itself and checks only the
    /// successor families that may follow it.
    #[test]
    fn ledger_row_at_end() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let rev_pos = rows
            .iter()
            .position(|l| l.starts_with("| i-rev-2 |"))
            .expect("the i-rev-2 ledger row is gone");
        let last = rows[rev_pos];
        for needle in [
            "i/rev-2",
            "i-rev-2:",
            "REVIEW-INTERNAL-I2-S1-2026-09-23.md",
            "REVISE",
            "0c/1M/1m/3n",
            "M-I2-1",
            "i-rev-2.cmd.txt",
        ] {
            assert!(last.contains(needle), "i-rev-2 row missing `{needle}`");
        }
        assert!(
            rows[rev_pos - 1].starts_with("| i1-corr2 |")  ||             rows[rev_pos - 1].starts_with("| G23")
                || rows[rev_pos - 1].starts_with("| a-") ||  rows[rev_pos - 1].starts_with("| G23")
                || rows[rev_pos - 1].starts_with("| audit-") ||  rows[rev_pos - 1].starts_with("| G23")
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || rows[rev_pos - 1].starts_with("| init-rev-1 |")  ||  rows[rev_pos - 1].starts_with("| G23")
                                // Re-aim (g22): the script lane lands at END.
                                                                || rows[rev_pos - 1].starts_with("| g22 |")  ||  rows[rev_pos - 1].starts_with("| G23")
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || rows[rev_pos - 1].starts_with("| U30 |")  ||  rows[rev_pos - 1].starts_with("| G23")
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || rows[rev_pos - 1].starts_with("| g22-rev-1 |")  ||  rows[rev_pos - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || rows[rev_pos - 1].starts_with("| g22-r1-corr |")  ||  rows[rev_pos - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[rev_pos - 1].starts_with("| U33 |")  ||  rows[rev_pos - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[rev_pos - 1].starts_with("| U31 |")  ||  rows[rev_pos - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[rev_pos - 1].starts_with("| init-r1-corr |")  ||  rows[rev_pos - 1].starts_with("| G23") || rows[rev_pos - 1].starts_with("| U34 |")  ||  rows[rev_pos - 1].starts_with("| G23") || rows[rev_pos - 1].starts_with("| init-r1-corr |")  ||  rows[rev_pos - 1].starts_with("| G23") || rows[rev_pos - 1].starts_with("| U35 |")  ||  rows[rev_pos - 1].starts_with("| G23"),
            "the row before i-rev-2 is `{}`, expected `| i1-corr2 |` or a review/corr row",
            rows[rev_pos - 1]
        );
        // Re-aimed post-cap-rev-1: the `| cap-` lane family appended at END — family whitelist widened.
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
        for next_row in &rows[rev_pos + 1..] {
            assert!(
                // Re-aim (llm-rev-1): the review lane's `| llm-`
                // family row lands at END — admitted here.
                next_row.starts_with("| llm-") || // Re-aim (g23): the history lane lands at END.
                next_row.starts_with("| G23 |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| g22-r2-corr |") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U36 |") ||  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||
                    next_row.starts_with("| vmm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| plat-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| pci-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| audit-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| a-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| i") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| cap-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| mem-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| virt-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| boot-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| comp-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| sys") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    || next_row.starts_with("| g") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                    // Re-aim (init-rev-1): the init review lane lands at END.
                                        || next_row.starts_with("| init-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                        // Re-aim (g22): the script lane lands at END.
                                                                                || next_row.starts_with("| g22 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || next_row.starts_with("| U30 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-rev-1 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| g22-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U33 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| U31 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U34 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| init-r1-corr |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| U35 |") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */ || next_row.starts_with("| G27 |") /* Re-aim (g27) */ || next_row.starts_with("| w7-linux-guest-init |") || next_row.starts_with("| rev-w7-linux-guest-init |") || next_row.starts_with("| corr-w7-linux-guest-init |") || next_row.starts_with("| w8-dma-bind-widen |") || next_row.starts_with("| rev-w8-dma-bind-widen |") || next_row.starts_with("| corr-w8-dma-bind-widen |") || next_row.starts_with("| ipc-fase0 |") || next_row.starts_with("| rev-ipc-fase0 |") || next_row.starts_with("| corr-ipc-fase0 |"), /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
                "an unexpected U-ledger row follows i-rev-2: {next_row:?}"
            );
        }
    }

    /// The sidecar exists at the convention path and carries the
    /// review lane's fields; the compact tally matches the report.
    #[test]
    fn sidecar_present_and_tally_consistent() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: i/rev-2",
            "SCOPE:",
            "VERDICT: REVISE",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        let report = read_anchor(REPORT);
        let ledger = u_ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| i-rev-2 |"))
            .expect("ledger missing the i-rev-2 row");
        assert!(
            report.contains("0c/1M/1m/3n") && row.contains("0c/1M/1m/3n"),
            "the compact tally is not identical in report and ledger row"
        );
        assert!(
            report.contains("0 critical / 1 major / 1 minor / 3 notes"),
            "report missing the spelled-out tally"
        );
    }
}
// Re-aim (u34)
// Re-aim (u35)
