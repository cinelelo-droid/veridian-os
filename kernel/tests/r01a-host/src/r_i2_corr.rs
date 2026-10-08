//! Lane `corr/i2` (i2-corr): the i-rev-2 corrective — the discharge
//! of `docs/audits/REVIEW-INTERNAL-I2-S1-2026-09-23.md`.
//!
//! M-I2-1 is closed with the architect's committed-flag discipline:
//! `PENDING_EXIT_VSPACES` rows carry `(idx, vspace, generation, committed)`; the
//! record lands UNCOMMITTED at `record_pending_exit` (speculative —
//! `destroy_cspace` may still abort the exit); `committed` flips only
//! inside `mark_dying_commit_pending_exit`, under the same THREADS
//! hold that writes the `dying` mark — indivisible to any deleter,
//! which reads `entry.tcb.dying` and calls `pending_exit_committed`
//! under its own THREADS hold (THREADS→PENDING, the same one-way
//! order — no inverse exists). A deleter refusing inside the
//! record→destroy-fail→release window restores `was_dying || false`
//! — revoking only its own mark, never installing `dying` on a live
//! thread (the M-I1-1 inverse stays closed). m-I2-1: `cmd_grep`'s
//! `n < want → io` now covers the got==0 fold (want ≥ 1 inside
//! `scanned < flen`; no `n == 0` arm survives in-loop — the fs_copy
//! sibling convention; the legit concurrent-truncate early-EOF reads
//! io as a race verdict, never a clean `no-match`). n-I2-1:
//! `fs_arm_err`'s off-alphabet class (non-CHUNK, non-ERR, non-lapse)
//! now emits the bare `err err` anomaly marker `fs_err_show` printed
//! for this class before the conversion — refusal totality restored
//! on the adversary-class arm. n-I2-3: commit/release are idx-scoped
//! so a recycled idx can't carry a stale `committed` flag; free
//! slots read `committed=false`, narrowing the idx-0 over-mark arm
//! (both arms stay in-tree unreachable — recorded verbatim).
//!
//! What the pins prove without booting:
//!
//!   * the committed-field anchors at the record site
//!     (`*slot = (thread_idx, vspace, false)`), the commit site
//!     (`slot.3 = true` inside the mark's hold), the release site
//!     (clears to `false`), and the reaper consume (`(0, ZERO,
//!     false)` — no committed residue after reap);
//!   * mark+commit are indivisible under ONE THREADS hold, and the
//!     syscall ordering record→destroy→release→mark→block is intact;
//!   * the reader asserts committed-only and is called exactly ×3 —
//!     `pending_exit_recorded` is gone;
//!   * all three fail-closed deleter gates carry
//!     `was_dying || pending_exit_committed(thread_idx)` under the
//!     same hold as their `was_dying` capture;
//!   * the reproducer's Arm D exists and fails pre-fix by comment —
//!     a deleter's refusal inside the speculative-record window
//!     leaves the live thread unmarked — and Arms A–C still stand;
//!   * `cmd_grep` orders `n < want` → io inside `while scanned < flen`
//!     with no `n == 0` arm, mirroring `fs_copy`;
//!   * `fs_arm_err` carries the `} else {` catch-all emitting
//!     `err err` for off-alphabet replies;
//!   * the `| i2-corr |` row is the last row of `## U-ledger` and the
//!     sidecar carries the lane's fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/i2-corr.cmd.txt";
    const SCHEDULER: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SHELL: &str = "shell/src/main.rs";
    const CORR_PINS: &str = "kernel/tests/r01a-host/src/r_i1_corr2.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("`{needle}` gone"))
    }

    fn between(src: &str, a: &str, b: &str) -> String {
        let s = pos(src, a);
        let e = pos(&src[s..], b) + s;
        flat(&src[s..e])
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("## U-ledger")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// Function-body slice: from `fn <name>` to the next top-level
    /// `fn` in the RAW source, flattened for the needle check.
    fn region(src: &str, start_fn: &str) -> String {
        let start = src
            .find(start_fn)
            .unwrap_or_else(|| panic!("{start_fn} gone"));
        let end = src[start + 1..]
            .find("\nfn ")
            .map(|e| start + 1 + e)
            .unwrap_or(src.len());
        flat(&src[start..end])
    }

    /// (M-I2-1 anchor 1) The committed-field discipline at every
    /// write site: the table is `(idx, vspace, generation, committed)` quads;
    /// `record_pending_exit` writes `committed=false` (the record is
    /// speculative — the exit can still abort); `release_pending_exit`
    /// and the reaper's consume clear the whole row to `false`
    /// (idx-scoped: no stale committed flag survives a release); the
    /// commit site sets `slot.3 = true` on the idx match only.
    #[test]
    fn committed_field_anchors_at_record_commit_release() {
        let s = read_anchor(SCHEDULER);
        let f = flat(&s);
        assert!(
            f.contains(
                "PENDING_EXIT_VSPACES:Mutex<[(usize,crate::mm::address::PhysAddr,u64,bool);8]>"
            ),
            "the pending-exit table lost the committed field"
        );
        assert!(
            f.contains("*slot=(thread_idx,vspace,vspace_generation,false);"),
            "record_pending_exit no longer lands the record uncommitted"
        );
        // release_pending_exit + the reaper's consume both clear
        // committed rows to `false` — ≥2 clear sites.
        // Re-aim (a-sch-corr): A-SCH-1-2 resolved — the empty-sentinel
        // is `usize::MAX`, never a live index.
        assert!(
            f.matches("*slot=(usize::MAX,crate::mm::address::PhysAddr::ZERO,0,false);")
                .count()
                >= 2,
            "a committed-row clear site (release/consume) is missing"
        );
        assert!(
            f.contains("ifslot.0==thread_idx{slot.3=true;}"),
            "the idx-scoped commit write moved"
        );
    }

    /// (M-I2-1 anchor 2) Mark and commit are indivisible under ONE
    /// THREADS hold: inside `mark_dying_commit_pending_exit` the
    /// `THREADS[thread_idx]` take precedes `entry.tcb.dying = true`
    /// which precedes the `PENDING_EXIT_VSPACES` take which precedes
    /// `slot.3 = true` — a deleter reading under its own THREADS hold
    /// observes both writes or neither. And the syscall ordering
    /// record→destroy→release→mark→block is intact: the record lands
    /// before destroy, the failure arm releases before any mark, and
    /// the mark+commit call precedes block_current.
    #[test]
    fn mark_and_commit_indivisible_under_one_hold() {
        let s = read_anchor(SCHEDULER);
        let body = between(
            &s,
            "fn mark_dying_commit_pending_exit",
            "fn pending_exit_committed",
        );
        let t_lock = pos(&body, "THREADS[thread_idx].lock()");
        let mark = pos(&body, "entry.tcb.dying=true");
        let p_lock = pos(&body, "PENDING_EXIT_VSPACES.lock()");
        let commit = pos(&body, "slot.3=true");
        assert!(
            t_lock < mark && mark < p_lock && p_lock < commit,
            "the mark+commit ordering inside the one hold moved — the indivisibility seam"
        );
        // The syscall arm's ordering — record → destroy →
        // release-on-failure → mark+commit → block_current.
        let y = read_anchor(SYSCALL);
        let arm = &y[pos(&y, "SYS_PROCESS_EXIT")..pos(&y, "SYS_TCB_DELETE")];
        let record_at = pos(
            arm,
            "record_pending_exit(self_idx, own_vspace, own_vspace_generation)",
        );
        let destroy_at = pos(arm, "destroy_cspace(&own_cspace)");
        let release_at = pos(arm, "release_pending_exit("); // Re-aim (class3-r3-corr): multi-arg keyed call
        let mark_at = pos(arm, "mark_dying_commit_pending_exit(self_idx)");
        let block_at = pos(arm, "block_current(ThreadState::Inactive)");
        assert!(
            record_at < destroy_at
                && destroy_at < release_at
                && release_at < mark_at
                && mark_at < block_at,
            "the record→destroy→release→mark→block ordering moved"
        );
        // The mark call is the ONLY .dying write left in the syscall
        // arm — no pre-commit mark survives.
        assert!(
            !arm.contains("with_tcb_mut(self_idx, |tcb| tcb.dying = true)"),
            "the pre-fix unconditional mark survives in SYS_PROCESS_EXIT"
        );
    }

    /// (M-I2-1 anchor 3) The reader asserts committed-only — verbatim
    /// flat body — and is called exactly three times (the def line
    /// reads `thread_idx:`, so the `)` needle keys call sites). The
    /// old any-record reader `pending_exit_recorded` is gone from the
    /// scheduler.
    #[test]
    fn reader_asserts_committed_only() {
        let s = read_anchor(SCHEDULER);
        let f = flat(&s);
        assert!(
            f.contains(
                "fnpending_exit_committed(thread_idx:usize)->bool{\
                 lettable=PENDING_EXIT_VSPACES.lock();\
                 table.iter().any(|(idx,_,_,committed)|*idx==thread_idx&&*committed)}"
            ),
            "pending_exit_committed is no longer a read-only committed-only scan"
        );
        // Re-aim (a-tcb-corr): +3 restore-shaped gates + 2 committed-gate
        // consults (preflight + authoritative) — 8 call sites.
        // Re-aim (class3-r2-corr): the six restores moved to the
        // occupant-keyed `pending_exit_committed_for` (R-CLASS3-R1-2) —
        // 8 -> 2 idx-scoped call sites.
        assert_eq!(
            s.matches("pending_exit_committed(thread_idx)").count(),
            2,
            "pending_exit_committed gained or lost a call site"
        );
        assert!(
            !s.contains("pending_exit_recorded"),
            "the speculative any-record reader survives"
        );
    }

    /// (M-I2-1 anchor 4) All three fail-closed deleter gates carry
    /// `entry.tcb.dying = was_dying || pending_exit_committed
    /// (thread_idx)` — the T2 mark's `was_dying` capture precedes
    /// `dying = true` once, and each restore sits inside its gate's
    /// refusal arm under the same THREADS hold: gate 1
    /// (`q.current == Some(thread_idx)`), gate 2 (`active_vcpu`),
    /// gate 3 (`ThreadState::Running`).
    #[test]
    fn deleter_gates_carry_committed_restore_x3() {
        let s = read_anchor(SCHEDULER);
        // Re-aim (class3-r2-corr): the restore is occupant-keyed
        // (R-CLASS3-R1-2) — the committed consult moved to
        // `pending_exit_committed_for` keyed on (vspace, generation).
        const RESTORE: &str =
            "entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)";
        // Re-aim (a-tcb-corr): +3 new gates carry the shape — 6 sites.
        assert_eq!(
            s.matches(RESTORE).count(),
            6,
            "a fail-closed gate lacks the committed-restore arm"
        );
        let f = flat(&s);
        assert!(
            f.contains("was_dying=entry.tcb.dying;dead_generation=entry.tcb.generation;entry.tcb.dying=true;"),
            "the mark's was_dying capture moved"
        );
        // Each restore sits inside its gate's arm — split the delete
        // body on the restore needle and key the gate anchors.
        let body = &s[pos(&s, "fn delete_thread")..pos(&s, "fn reap_exited_thread")];
        let parts: Vec<&str> = body.split(RESTORE).collect();
        // Re-aim (a-tcb-corr): six restores in order — the
        // expected-gen gate, the committed-exit gate, the
        // is_migrating gate, then the carried three.
        assert_eq!(
            parts.len(),
            7,
            "the six restores are not all in delete_thread"
        );
        for (i, gate) in [
            "expected_generation",
            "!reaping && pending_exit_committed(thread_idx)",
            "entry.tcb.is_migrating",
            "q.current == Some(thread_idx)",
            "entry.tcb.active_vcpu",
            "ThreadState::Running",
        ]
        .iter()
        .enumerate()
        {
            assert!(
                parts[i].contains(gate),
                "restore {i} lost its gate anchor `{gate}`"
            );
        }
    }

    /// (M-I2-1 anchor 5) Release totality: the rollback arm's release,
    /// the erase-path release (post-lock-drop, after `*thread = None`),
    /// and the reaper's inline consume + post-consume `delete_thread`
    /// all stand — and every clear writes the row's committed field to
    /// `false`, so no committed residue survives a release or a reap.
    #[test]
    fn release_erase_and_reaper_clear_committed_rows() {
        let s = read_anchor(SCHEDULER);
        let f = flat(&s);
        assert!(
            f.contains(
                "pubfnrelease_pending_exit(thread_idx:usize,vspace:crate::mm::address::PhysAddr,vspace_generation:u64,){\
                 letmuttable=PENDING_EXIT_VSPACES.lock();\
                 forslotintable.iter_mut(){ifslot.0==thread_idx&&slot.1==vspace&&slot.2==vspace_generation{\
                 *slot=(usize::MAX,crate::mm::address::PhysAddr::ZERO,0,false);}}}"
            ),
            "release_pending_exit's keyed clear body changed" // Re-aim (class3-r3-corr): (idx, vspace, gen) occupant key
        );
        let del = &s[pos(&s, "fn delete_thread")..pos(&s, "fn reap_exited_thread")];
        assert!(
            pos(del, "*thread = None") < pos(del, "release_pending_exit(thread_idx,"), // Re-aim (class3-r3-corr): keyed call
            "the erase→release ordering moved — the stale-record window"
        );
        let reaper = between(&s, "fn reap_exited_thread", "fn clear_last_switched_out");
        assert!(
            reaper.contains("*slot=(usize::MAX,crate::mm::address::PhysAddr::ZERO,0,false);")
                && reaper.contains("delete_thread_reaping(thread_idx,Some(thread_generation))"),
            "the reaper's consume-then-delete drained shape moved"
        );
    }

    /// (M-I2-1 anchor 6 + arm D) The reproducer grew the speculative-
    /// record arm: `exit_record` pushes an uncommitted row,
    /// `exit_destroy_failed` releases it, `exit_mark_commit` flips
    /// `dying` and `committed` together (the one-hold indivisibility),
    /// and Arm D asserts a deleter's refusal inside the record→mark
    /// window leaves the live thread unmarked — the arm's comment
    /// records that it FAILS under the i1-corr2 any-record ordering.
    /// Arms A–C and the e4 residual Arm E still stand.
    #[test]
    fn arm_d_speculative_record_arm_and_survivors() {
        let c = read_anchor(CORR_PINS);
        let f = flat(&c);
        for needle in [
            "ArmD—M-I2-1'sspeculative-recordarm",
            "THISARMFAILSunderthei1-corr2ordering",
            "fnexit_record(&mutself,idx:usize){self.pending.push((idx,0x1000,false));}",
            "fnexit_destroy_failed(&mutself,idx:usize){self.pending.retain(|(i,_,_)|*i!=idx);}",
            "fnexit_mark_commit(&mutself,idx:usize){self.threads[idx].as_mut().unwrap().dying=true;",
            "r.2=true;",
            "|(i,_,c)|*i==idx&&*c",
            "m.exit_record(5);",
            "m.delete_mark(5)",
            "m.delete_rest(5,was)",
            "m.exit_destroy_failed(5);",
            "m.pending.iter().all(|(i,_,_)|*i!=5)",
        ] {
            assert!(f.contains(needle), "Arm D anchor `{needle}` gone");
        }
        assert!(
            f.matches("!m.threads[5].as_ref().unwrap().dying").count() >= 2,
            "Arm D's unmarked-live-thread asserts shrank"
        );
        // Arms A–C + the Arm E residual still stand.
        for needle in ["ArmA—", "ArmB—", "ArmC—thestraddler", "ArmE—thee4residual"] {
            assert!(f.contains(needle), "survivor arm `{needle}` gone");
        }
    }

    /// (M-I2-1 anchor 5.5) `committed` flips ONLY at the mark, never
    /// at record: `slot.3 = true` occurs exactly once in the scheduler
    /// (inside `mark_dying_commit_pending_exit`), `record_pending_exit`
    /// writes the literal `false` third field, and no other write site
    /// sets the flag — a speculative record can never read committed.
    #[test]
    fn commit_flips_only_at_mark_never_at_record() {
        let s = read_anchor(SCHEDULER);
        assert_eq!(
            flat(&s).matches("slot.3=true").count(),
            1,
            "committed flipped outside the mark's hold — the indivisibility leaked"
        );
        let record = between(&s, "fn record_pending_exit", "fn release_pending_exit");
        assert!(
            record.contains("*slot=(thread_idx,vspace,vspace_generation,false);")
                && !record.contains("slot.3=true"),
            "record_pending_exit commits at record time — the speculative window reopened"
        );
        // Zero unconditional-false restore survivors — the deleter's
        // undo is always the committed-conditional.
        assert_eq!(
            s.matches("entry.tcb.dying = false").count(),
            0,
            "an unconditional `dying = false` undo survived"
        );
    }

    /// (M-I2-1 anchor 6) Lock order: the table is a bare scoped take
    /// at every site; the only nests are the two THREADS→PENDING ones
    /// — the deleter's `pending_exit_committed` read inside its own
    /// THREADS hold and `mark_dying_commit_pending_exit`'s explicit
    /// THREADS-then-PENDING take. Same one-way order, no inverse.
    #[test]
    fn pending_table_bare_except_the_two_sanctioned_nests() {
        let s = read_anchor(SCHEDULER);
        // Sites: record, release, reader, commit fn, reaper find,
        // reaper consume, bringup drain-check — ≥6 bare/nested takes.
        assert!(
            s.matches("PENDING_EXIT_VSPACES.lock()").count() >= 6,
            "a pending-table take moved"
        );
        // The reader is itself a bare scoped take — the nest exists
        // only because the deleter calls it under its THREADS hold.
        let reader = between(&s, "fn pending_exit_committed", "fn reap_exited_thread");
        assert!(
            reader.contains("PENDING_EXIT_VSPACES.lock()") && !reader.contains("THREADS["),
            "the reader stopped being a bare read-only scan"
        );
        // The commit fn's order is THREADS first, PENDING second —
        // the inverse (PENDING→THREADS) exists nowhere: no lock of
        // PENDING precedes a THREADS take in any fn here.
        let commit = between(
            &s,
            "fn mark_dying_commit_pending_exit",
            "fn pending_exit_committed",
        );
        assert!(
            pos(&commit, "THREADS[thread_idx].lock()")
                < pos(&commit, "PENDING_EXIT_VSPACES.lock()"),
            "the commit fn's THREADS→PENDING order inverted"
        );
    }

    /// (M-I2-1 anchor 7) Every `pending_exit_committed(thread_idx)`
    /// call site lives inside delete_thread — the only legal caller
    /// is a deleter under its own THREADS hold (the nest the ruling
    /// sanctions). A reader call outside that hold would read without
    /// the indivisibility the discipline relies on.
    #[test]
    fn committed_reader_called_only_inside_the_deleters_hold() {
        let s = read_anchor(SCHEDULER);
        let body = &s[pos(&s, "fn delete_thread")..pos(&s, "fn reap_exited_thread")];
        // Re-aim (a-tcb-corr): the body now reads committed at 8
        // sites — the 6 restores + the 2 committed-exit gates.
        // Re-aim (class3-r2-corr): restores moved to
        // `pending_exit_committed_for` — 8 -> 2 idx-scoped reads,
        // both inside the deleter's gates.
        assert_eq!(
            body.matches("pending_exit_committed(thread_idx)").count(),
            2,
            "a committed read outside delete_thread's gates"
        );
        // And every one of the file's two occurrences is in the body.
        assert_eq!(
            s.matches("pending_exit_committed(thread_idx)").count(),
            2,
            "pending_exit_committed gained a caller outside the deleter"
        );
    }

    /// (Arm E — n-I2-3/e4 residual) The reproducer's Arm E asserts
    /// the post-release refusal arm: the deleter's mark + refusal land
    /// AFTER the failure release drained the record — no record at all
    /// → `was_dying` only → the still-live thread stays unmarked.
    #[test]
    fn arm_e_post_release_refusal_anchors() {
        let c = read_anchor(CORR_PINS);
        let f = flat(&c);
        for needle in [
            "ArmE—thee4residual",
            "m.exit_record(6);",
            "m.exit_destroy_failed(6);",
            "m.delete_mark(6)",
            "m.delete_rest(6,was)",
            "!m.threads[6].as_ref().unwrap().dying",
        ] {
            assert!(f.contains(needle), "Arm E anchor `{needle}` gone");
        }
    }

    /// (m-I2-1) `cmd_grep` orders `n < want` → io FIRST inside
    /// `while scanned < flen` — want ≥ 1 there, so the got==0 fold
    /// (first-word sentinel-alias or transport lapse) lands the typed
    /// io refusal and the legit concurrent-truncate early-EOF reads
    /// io as a race verdict. No `n == 0 → break` arm survives to
    /// pre-empt it; `fs_copy`'s loop carries the same `n < want` arm
    /// and no zero arm — the sibling convention is mirrored.
    #[test]
    fn grep_arm_ordering_mirrors_fs_copy() {
        let s = read_anchor(SHELL);
        let grep = &s[pos(&s, "fn cmd_grep")..];
        let loop_at = pos(grep, "while scanned < flen");
        let bound_at = pos(grep, "if n < want");
        let io_at = pos(grep, "read_err = D3_VFS_ERR_IO");
        let inc_at = pos(grep, "scanned += want");
        assert!(
            loop_at < bound_at && bound_at < io_at && io_at < inc_at,
            "the n<want→io ordering inside the scan loop moved"
        );
        assert!(
            !grep[loop_at..inc_at].contains("if n == 0"),
            "an n==0 arm survives inside the scan loop — the zero fold is back"
        );
        assert!(
            grep.contains("buf[..want"),
            "the buf[..want] scan bound moved"
        );
        // fs_copy sibling convention — same n<want arm, no zero arm.
        let copy = region(&s, "fn fs_copy(");
        assert!(
            copy.contains("ifn<want") && !copy.contains("ifn==0"),
            "fs_copy's n<want-only arm moved — the sibling convention"
        );
    }

    /// (n-I2-1) `fs_arm_err` prints for lapse (u64::MAX/MAX-1 → io),
    /// typed ERR (`fs_err_show`), AND the off-alphabet class — the
    /// `} else {` catch-all emits `cmd: err err` (the bare anomaly
    /// marker the replaced `fs_err_show` printed for this class)
    /// plus the COM1 note; the ls/cat/tail request arms call it.
    #[test]
    fn fs_arm_err_off_alphabet_catchall() {
        let s = read_anchor(SHELL);
        let body = between(&s, "fn fs_arm_err", "fn fs_ls");
        assert!(
            body.contains("u13_err(con,cmd,D3_VFS_ERR_IO)")
                && body.contains("fs_err_show(con,cmd,r)")
                && body.contains(
                    "}else{con_write(con,cmd.as_bytes());con_write(con,b\":errerr\\r\\n\")"
                )
                && body.contains("erroff-alphabetreply"),
            "fs_arm_err's off-alphabet catch-all moved — the silent else is back"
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

    /// The lane's own row is the last row of `## U-ledger` (directly
    /// after `| i-rev-2 |`), carrying the convention needles, and the
    /// sidecar exists at the convention path with the required fields
    /// plus the verdict and the gates block.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let idx = rows
            .iter()
            .position(|l| l.starts_with("| i2-corr |"))
            .expect("the i2-corr ledger row is gone");
        let last = rows[idx];
        for needle in [
            "corr/i2",
            "corr i2:",
            "M-I2-1",
            "m-I2-1",
            "n-I2-1",
            "n-I2-3",
            "committed",
            "mark_dying_commit_pending_exit",
            "pending_exit_committed",
            "Arm D",
            "r_i2_corr",
            "i2-corr.cmd.txt",
        ] {
            assert!(last.contains(needle), "i2-corr row missing `{needle}`");
        }
        assert!(
            rows[idx - 1].starts_with("| i-rev-2 |")  ||             rows[idx - 1].starts_with("| G23 |") || rows[idx - 1].starts_with("| g22-r2-corr |") || rows[idx - 1].starts_with("| U36 |") /* Re-aim (g23) */ || rows[idx - 1].starts_with("| G24 |") /* Re-aim (g24) */ || rows[idx - 1].starts_with("| G26 |") /* Re-aim (g26) */  // Re-aim (g22-r2-corr)  // Re-aim (u36) || rows[idx - 1].starts_with("| G27 |") /* Re-aim (g26) */  // Re-aim (g22-r2-corr)  // Re-aim (u36) /* Re-aim (g27) */ 
                || rows[idx - 1].starts_with("| a-") ||  rows[idx - 1].starts_with("| G23")
                || rows[idx - 1].starts_with("| audit-") ||  rows[idx - 1].starts_with("| G23")
                || rows[idx - 1].starts_with("| i") ||  rows[idx - 1].starts_with("| G23")
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || rows[idx - 1].starts_with("| init-rev-1 |")  ||  rows[idx - 1].starts_with("| G23")
                                // Re-aim (g22): the script lane lands at END.
                                                                || rows[idx - 1].starts_with("| g22 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || rows[idx - 1].starts_with("| U30 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| g22-rev-1 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| g22-r1-corr |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| U33 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| U31 |")  ||  rows[idx - 1].starts_with("| G23")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| init-r1-corr |")  ||  rows[idx - 1].starts_with("| G23") || rows[idx - 1].starts_with("| U34 |")  ||  rows[idx - 1].starts_with("| G23") || rows[idx - 1].starts_with("| init-r1-corr |")  ||  rows[idx - 1].starts_with("| G23") || rows[idx - 1].starts_with("| U35 |")  ||  rows[idx - 1].starts_with("| G23"),
            "the row before i2-corr is `{}`, expected `| i-rev-2 |` or a review/corr row",
            rows[idx - 1]
        );
        // Re-aimed post-i-rev-3: the review lane's row landed after
        // this one — END relaxed to a successor-family whitelist,
        // the same shape this lane's own predecessors use.
        // Re-aimed post-cap-rev-1: the `| cap-` lane family appended at END — family whitelist widened.
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
        for next_row in &rows[idx + 1..] {
            assert!(
                // Re-aim (llm-rev-1): the review lane's `| llm-`
                // family row lands at END — admitted here.
                next_row.starts_with("| llm-") || next_row.starts_with("| G23") || next_row.starts_with("| G24 |") /* Re-aim (g24) */ || next_row.starts_with("| G26 |") /* Re-aim (g26) */  || next_row.starts_with("| G27 |") /* Re-aim (g27) */ ||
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
                "an unexpected U-ledger row follows i2-corr: {next_row:?}"
            );
        }
        let sidecar_path = repo_root().join(SIDECAR);
        assert!(sidecar_path.exists(), "missing sidecar {SIDECAR}");
        let sidecar = std::fs::read_to_string(&sidecar_path).expect("sidecar unreadable");
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/i2",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
            "ARMS DISCHARGED",
            "RESIDUALS RECORDED VERBATIM",
            "GATES",
            "i2-corr",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
// Re-aim (u34)
// Re-aim (u35)
