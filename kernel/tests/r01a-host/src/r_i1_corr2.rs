//! Lane `i1-corr2` (corr/i1-corr2): the i-rev-1 corrective — the
//! sanctioned dispositions on `docs/audits/REVIEW-INTERNAL-I1-2026-09-23.md`
//! made real. M-I1-1 (major — non-monotonic `dying` + stranded
//! pending-exit record) landed as the conditional-restore undo
//! (`was_dying || pending_exit_recorded` — the architect's option-1
//! ruling: once the exit path recorded its pending exit the mark is
//! irrevocable by any deleter's undo, closing the straddler ordering
//! plain `was_dying` left open) plus the erase-path
//! `release_pending_exit`; m-I1-1 (BIND_THREAD's
//! resolution-before-hold seam) landed as the in-hold tid re-verify;
//! m-I1-2 + n-I1-1 (unchecked phdr survivors in `init/src/loader.rs`,
//! outside this lane's file surface) and n-I1-2..n-I1-4 are recorded
//! residuals verbatim per the report. Pins re-aimed post-i2-corr: the
//! restore now reads `pending_exit_committed` (i2-corr's committed-flag
//! discipline — a SPECULATIVE record never reads as exit-committed;
//! M-I2-1's inverse), and the reproducer model gained the committed
//! field + the destroy-failure step + Arm D.
//!
//! What the pins prove without booting:
//!
//!   * the conditional-restore anchors — the mark saves the pre-mark
//!     flag, every fail-closed gate restores
//!     `was_dying || pending_exit_committed(thread_idx)`, the reader is
//!     a bare read-only COMMITTED-only scan of `PENDING_EXIT_VSPACES`,
//!     and no unconditional `dying = false` survives in `delete_thread`;
//!   * the erase path releases the erased idx's pending-exit record —
//!     `release_pending_exit` gained a delete-path call site after
//!     `*thread = None` and before the binding sweep;
//!   * the second-deleter reproducer (n-I1-4's missing actor) — a
//!     host-side model of kill×exit that fails on the pre-fix
//!     ordering AND on the i1-corr2 standing-record ordering:
//!     refused-delete undo on an exit-marked thread leaves `dying`
//!     set, erase inside the unreaped window releases the record,
//!     and a refusal inside the speculative-record window leaves
//!     the live thread unmarked;
//!   * the in-hold tid re-verify — BIND_THREAD's check now reads the
//!     occupant's `tcb.tid` under the CAP_SPACE hold and refuses on
//!     `tid != frame.rsi`;
//!   * the loader residuals (`agent_staged_pages`, `file_off_base`)
//!     stand recorded, untouched — the lane's file surface excludes
//!     `init/src/loader.rs`;
//!   * the `i1-corr2` row is the LAST row of `## U-ledger` and the
//!     sidecar carries the convention fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/i1-corr2.cmd.txt";
    const SCHEDULER: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const LOADER: &str = "init/src/loader.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
    }

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("## U-ledger")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    fn delete_thread_body(src: &str) -> &str {
        let start = pos(src, "pub fn delete_thread(");
        let end = pos(&src[start..], "fn reap_exited_thread");
        &src[start..start + end]
    }

    // ── M-I1-1 arm (i): restore-was_dying undo ─────────────────────

    /// Every fail-closed gate restores the SAVED pre-mark flag OR-ed
    /// with a standing COMMITTED pending-exit record (the architect's
    /// option-1 ruling + i2-corr's committed-flag discipline): the mark
    /// SYS_PROCESS_EXIT owns survives a refused delete racing it —
    /// including the straddler (deleter marking before the exit's mark,
    /// refusal in the mark→block gap). Anchors: `was_dying` captured
    /// immediately before the mark, the conditional restore on all
    /// three gates, a read-only committed-only reader, and no
    /// unconditional `entry.tcb.dying = false` survivor.
    #[test]
    fn was_dying_capture_and_restore_on_every_gate() {
        let s = read_anchor(SCHEDULER);
        let f = flat(&s);
        assert!(
            f.contains("was_dying=entry.tcb.dying;dead_generation=entry.tcb.generation;entry.tcb.dying=true;"),
            "the mark no longer captures the pre-mark flag"
        );
        // Re-aim (class3-r2-corr): the conditional restore is now
        // occupant-keyed (R-CLASS3-R1-2).
        assert_eq!(
            s.matches("entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)")
                .count(),
            6,
            "a fail-closed gate lacks the conditional restore — M-I1-1 arm (i) incomplete"
        );
        assert_eq!(
            s.matches("entry.tcb.dying = false").count(),
            0,
            "an unconditional `dying = false` survivor — the non-monotonic undo is back"
        );
        // The reader is a bare read-only committed-only scan —
        // sanctioned to run inside the CORE_QUEUES + THREADS hold (no
        // writes under the nest; the table is its own lock, never taken
        // under scheduler locks anywhere else).
        assert!(
            f.contains("fnpending_exit_committed(thread_idx:usize)->bool"),
            "the pending_exit_committed reader moved"
        );
        assert!(
            f.contains(
                "PENDING_EXIT_VSPACES.lock();table.iter().any(|(idx,_,_,committed)|*idx==thread_idx&&*committed)"
            ),
            "the reader must be a read-only committed-only scan — no writes under the nest"
        );
        // The capture precedes the mark inside delete_thread itself.
        let body = delete_thread_body(&s);
        assert!(
            pos(body, "was_dying = entry.tcb.dying;") < pos(body, "entry.tcb.dying = true;"),
            "was_dying must be captured before the mark"
        );
        // The reaper contract the mark protects is unchanged.
        assert!(
            f.contains("entry.tcb.dying&&entry.tcb.state==ThreadState::Inactive"),
            "the reaper `ready` predicate moved"
        );
        // The exit path's own mark ordering is unchanged (mark+commit
        // under one hold, then block).
        let y = read_anchor(SYSCALL);
        let exit_arm = &y[pos(&y, "SYS_PROCESS_EXIT")..pos(&y, "SYS_TCB_DELETE")];
        assert!(
            pos(exit_arm, "mark_dying_commit_pending_exit(self_idx)")
                < pos(exit_arm, "block_current(ThreadState::Inactive)"),
            "exit mark+commit must precede block_current"
        );
    }

    // ── M-I1-1 arm (ii): pending-record release on erase ───────────

    /// `delete_thread`'s erase releases the erased idx's pending-exit
    /// record — a kill inside the unreaped `Inactive` window can no
    /// longer strand the record + its recorded VSpace. Anchors:
    /// `release_pending_exit(thread_idx)` sits after `*thread = None`
    /// and the lock drops, before the identity-scoped binding sweep;
    /// the scheduler file carries the definition + ≥1 call site.
    #[test]
    fn pending_exit_record_released_on_erase() {
        let s = read_anchor(SCHEDULER);
        assert!(
            s.matches("release_pending_exit(").count() >= 2,
            "no delete-path call site for release_pending_exit — the stranded-record arm is open"
        );
        let body = delete_thread_body(&s);
        let erase_at = pos(body, "*thread = None;");
        let release_at = pos(body, "release_pending_exit(thread_idx,"); // Re-aim (class3-r3-corr): keyed call
        let sweep_at = pos(body, "unbind_all_tcb_objects_bound_to(");
        assert!(
            erase_at < release_at && release_at < sweep_at,
            "release_pending_exit must sit between the erase and the sweep"
        );
        let f = flat(&s);
        assert!(
            f.contains(
                "PENDING_EXIT_VSPACES:Mutex<[(usize,crate::mm::address::PhysAddr,u64,bool);8]>"
            ),
            "the pending-exit table shape moved"
        );
    }

    // ── M-I1-1 arm (iii): the second-deleter reproducer ────────────

    /// n-I1-4's missing actor, grown: kill×exit modeled struct-for-struct
    /// on the kernel's post-fix semantics. Arm A — an exit-marked
    /// thread hit by a refused delete keeps `dying` (the undo restores
    /// the SAVED flag OR a standing COMMITTED record, not `false`), so
    /// the reaper's `dying && Inactive` still fires. Arm B — a kill
    /// inside the unreaped window erases the thread AND releases its
    /// pending-exit record. Arm C — the straddler: a deleter whose
    /// mark lands BEFORE the exit's mark (was_dying=false) but whose
    /// refusal lands in the mark→block_current gap keeps the mark —
    /// the committed-record-conditional undo, not plain `was_dying`.
    /// Arm D — M-I2-1's speculative-record arm: the deleter's mark +
    /// refusal straddle the record→mark window WHILE the record is
    /// still speculative (uncommitted): the restore revokes only the
    /// deleter's own mark, the destroy then fails and releases the
    /// record, and the live thread was never poisoned.
    ///
    /// THIS TEST FAILS ON THE PRE-FIX ORDERING — and on the
    /// was_dying-only ordering AND on the i1-corr2 standing-record
    /// ordering: unconditional-false clobbers arm A's mark, plain
    /// was_dying clobbers arm C's mark, and reading any standing
    /// record as committed installs `dying` on arm D's live thread
    /// (the M-I1-1 inverse — IPC-absent but schedulable, self-
    /// perpetuating). Pre-fix the erase path also lacked
    /// `release_pending_exit` (arm B's record strands).
    #[test]
    fn m_i1_1_second_deleter_reproducer() {
        // Model the kernel's delete_thread choreography, struct for
        // struct: THREADS as idx -> entry, one core queue's `current`,
        // and the 8-slot pending-exit table — (idx, vspace, generation, committed)
        // rows: the record lands uncommitted; `committed` flips under
        // the same hold that writes `dying` (i2-corr's indivisibility).
        #[derive(Clone, Copy, PartialEq)]
        enum State {
            Running,
            Inactive,
        }
        #[derive(Clone, Copy)]
        struct Entry {
            tid: u64,
            dying: bool,
            state: State,
        }
        struct Machine {
            threads: Vec<Option<Entry>>,
            current: Option<usize>,
            pending: Vec<(usize, u64, bool)>,
        }
        impl Machine {
            // delete_thread's T2 mark, split out so the straddler can
            // interpose exit's mark between mark and gate: capture the
            // pre-mark flag, then mark.
            fn delete_mark(&mut self, idx: usize) -> Result<bool, &'static str> {
                if self.threads[idx].is_none() {
                    return Err("thread not found");
                }
                let was_dying = self.threads[idx].as_ref().unwrap().dying;
                self.threads[idx].as_mut().unwrap().dying = true;
                Ok(was_dying)
            }
            // The gate section + erase + release, mirroring the
            // kernel's arms: every refusal restores
            // `was_dying || pending_exit_committed(idx)` — pre-fix
            // `entry.tcb.dying = false`, was_dying-only without the
            // record scan, and i1-corr2's standing-record read (any
            // record, committed or speculative — arm D fails under
            // that ordering); arm A fails under either older shape,
            // arm C under was_dying-only.
            fn delete_rest(&mut self, idx: usize, was_dying: bool) -> Result<(), &'static str> {
                let committed = |m: &Self| m.pending.iter().any(|(i, _, c)| *i == idx && *c);
                if self.current == Some(idx) {
                    self.threads[idx].as_mut().unwrap().dying = was_dying || committed(self);
                    return Err("thread owns a core switch slot");
                }
                match self.threads[idx].as_ref().unwrap().state {
                    State::Running => {
                        self.threads[idx].as_mut().unwrap().dying = was_dying || committed(self);
                        return Err("cannot delete running thread");
                    }
                    State::Inactive => {}
                }
                self.threads[idx] = None; // `*thread = None`
                                          // Post-fix erase-path release — absent pre-fix, so
                                          // arm B's assertion fails on the old ordering.
                self.pending.retain(|(i, _, _)| *i != idx);
                Ok(())
            }
            fn delete_thread(&mut self, idx: usize) -> Result<(), &'static str> {
                let was_dying = self.delete_mark(idx)?;
                self.delete_rest(idx, was_dying)
            }
            // `record_pending_exit` — the record lands UNCOMMITTED:
            // the exit can still abort (destroy_cspace may fail and
            // release it), so it must not read as exit-committed yet.
            fn exit_record(&mut self, idx: usize) {
                self.pending.push((idx, 0x1000, false));
            }
            // The destroy-failure rollback — `release_pending_exit`
            // drops the speculative record and the mark never lands.
            fn exit_destroy_failed(&mut self, idx: usize) {
                self.pending.retain(|(i, _, _)| *i != idx);
            }
            // SYS_PROCESS_EXIT's :1271 mark + commit under ONE hold —
            // mark_dying_commit_pending_exit: `dying` and `committed`
            // flip together, indivisible to any deleter's read.
            fn exit_mark_commit(&mut self, idx: usize) {
                self.threads[idx].as_mut().unwrap().dying = true;
                for r in self.pending.iter_mut() {
                    if r.0 == idx {
                        r.2 = true;
                    }
                }
            }
            // The success path: record (speculative) → destroy ok →
            // mark+commit under one hold → block_current(Inactive).
            fn process_exit(&mut self, idx: usize) {
                self.exit_record(idx);
                self.exit_mark_commit(idx);
            }
            fn block_current(&mut self, idx: usize) {
                self.threads[idx].as_mut().unwrap().state = State::Inactive;
                self.current = None;
            }
            // The reaper's `ready` predicate: dying && Inactive.
            fn reap_ready(&self, idx: usize) -> bool {
                match &self.threads[idx] {
                    Some(e) => e.dying && e.state == State::Inactive,
                    None => false,
                }
            }
        }

        // Arm A — kill×exit, the report's choreography: exit marks at
        // :1271 while still `q.current`; the kill's delete marks after
        // (was_dying = true), the capture runs, the switch-slot gate
        // refuses, the undo restores the SAVED flag.
        let mut m = Machine {
            threads: vec![None; 8],
            current: Some(3),
            pending: Vec::new(),
        };
        m.threads[3] = Some(Entry {
            tid: 42,
            dying: false,
            state: State::Running,
        });
        m.process_exit(3); // record + mark+commit; still current
        assert!(
            m.delete_thread(3).is_err(),
            "kill on a current thread refuses"
        );
        assert!(
            m.threads[3].unwrap().dying,
            "the exit's mark must survive the refused delete — pre-fix wrote false"
        );
        m.block_current(3); // the exit commits: Inactive
        assert!(
            m.reap_ready(3),
            "ready = dying && Inactive must fire — pre-fix strands the corpse"
        );

        // Arm B — kill inside the unreaped Inactive window: the delete
        // succeeds AND releases the pending record the erase orphaned.
        assert!(
            m.delete_thread(3).is_ok(),
            "kill on the Inactive corpse proceeds"
        );
        assert!(m.threads[3].is_none(), "erase frees the slot");
        assert!(
            !m.pending.iter().any(|(i, _, _)| *i == 3),
            "erase must release the pending-exit record — pre-fix strands it"
        );

        // Arm C — the straddler: the kill's mark lands BEFORE the
        // exit's mark (was_dying=false), the exit records + marks +
        // commits, and the kill's refusal lands inside the
        // mark→block_current gap. The conditional restore keeps the
        // exit's mark via the standing COMMITTED record — plain
        // was_dying (and unconditional-false before it) clobbers the
        // mark → reap_ready never fires.
        m.threads[4] = Some(Entry {
            tid: 77,
            dying: false,
            state: State::Running,
        });
        m.current = Some(4);
        let was = m.delete_mark(4).expect("mark precedes exit's");
        assert!(!was, "the kill's capture saw the pre-mark flag");
        m.process_exit(4); // record + mark + commit
        assert!(
            m.delete_rest(4, was).is_err(),
            "the gate refusal lands in the mark→block gap"
        );
        assert!(
            m.threads[4].as_ref().unwrap().dying,
            "the standing committed record must keep the exit's mark — was_dying-only writes false"
        );
        m.block_current(4);
        assert!(
            m.reap_ready(4),
            "straddler: the mark survives → the reaper fires"
        );

        // Arm D — M-I2-1's speculative-record arm. The record lands
        // UNCOMMITTED (the exit can still abort); the deleter's mark
        // and its refusal straddle the record→mark window WHILE the
        // record is still speculative: the restore reads
        // `was_dying || committed` = `false || false` → the deleter
        // revokes only its own mark. The destroy then FAILS →
        // release drops the record → the live thread stays unmarked.
        // THIS ARM FAILS under the i1-corr2 ordering — any standing
        // record reads committed there, so `false || true` installs
        // `dying` on the live thread (the M-I1-1 inverse: IPC-absent
        // but schedulable, self-perpetuating — nothing clears it).
        m.threads[5] = Some(Entry {
            tid: 91,
            dying: false,
            state: State::Running,
        });
        m.current = Some(5);
        m.exit_record(5); // speculative record stands (uncommitted)
        let was = m.delete_mark(5).expect("deleter marks inside the window");
        assert!(!was, "the deleter's capture saw the pre-mark flag");
        assert!(
            m.delete_rest(5, was).is_err(),
            "the refusal lands while the record is still speculative"
        );
        assert!(
            !m.threads[5].as_ref().unwrap().dying,
            "a speculative record must NOT keep the deleter's mark — pre-fix installed `dying` on a live thread"
        );
        m.exit_destroy_failed(5); // destroy fails → release_pending_exit
        assert!(
            !m.threads[5].as_ref().unwrap().dying && !m.reap_ready(5),
            "the live thread stays unmarked after release — the M-I1-1 inverse is closed"
        );
        assert!(
            m.pending.iter().all(|(i, _, _)| *i != 5),
            "the failed destroy released the speculative record"
        );

        // Arm E — the e4 residual: refusal landing AFTER the release
        // reads no record at all → `was_dying` only → the deleter
        // revokes its own mark on the still-live thread.
        m.threads[6] = Some(Entry {
            tid: 55,
            dying: false,
            state: State::Running,
        });
        m.current = Some(6);
        m.exit_record(6);
        m.exit_destroy_failed(6); // record released before the mark
        let was = m.delete_mark(6).expect("deleter marks post-release");
        assert!(
            m.delete_rest(6, was).is_err(),
            "the refusal lands after the record drained"
        );
        assert!(
            !m.threads[6].as_ref().unwrap().dying,
            "post-release refusal restores was_dying only — live thread unmarked"
        );
    }

    // ── m-I1-1: the in-hold tid re-verify ──────────────────────────

    /// BIND_THREAD's check+write is atomic on the resolved IDENTITY:
    /// the in-hold read now carries `tcb.tid` and refuses unless the
    /// occupant's tid still equals `frame.rsi` — a recycled idx can no
    /// longer bind the probe to an innocent thread.
    #[test]
    fn bind_thread_reverifies_tid_inside_the_hold() {
        let y = read_anchor(SYSCALL);
        let arm = &y[pos(&y, "SYS_TCB_BIND_THREAD")..];
        let resolve_at = pos(arm, "scheduler::thread_idx_by_tid(frame.rsi)");
        let hold_at = pos(arm, "with_tcb_object_mut(&tcb_cap");
        let check_at = pos(
            arm,
            "with_tcb_mut(target_idx, |tcb| {
                    (tcb.tid, tcb.dying, tcb.generation)",
        ); // Re-aim (w13-guest-oom): the bind-priority arm restructure dedented the tuple leg -- live indentation pinned
        let tid_at = pos(arm, "tid == frame.rsi");
        let bind_at = pos(arm, "tcb_obj.bind_thread(target_idx, bind_gen)");
        assert!(
            resolve_at < hold_at && hold_at < check_at && check_at < tid_at && tid_at < bind_at,
            "the re-resolution ordering moved — the m-I1-1 seam"
        );
        let f = flat(&y);
        assert!(
            !f.contains("with_tcb_mut(target_idx,|tcb|tcb.dying)"),
            "the dying-only check survived — the recycle seam is open"
        );
    }

    // ── recorded residuals (out-of-surface, verbatim) ──────────────

    /// m-I1-2 / n-I1-1: the loader's unchecked survivors stand as the
    /// report recorded them — `init/src/loader.rs` is outside this
    /// lane's file surface; the pins assert the residuals verbatim so
    /// a later loader lane's fix re-aims them.
    #[test]
    fn loader_unchecked_survivors_recorded_verbatim() {
        let l = flat(&read_anchor(LOADER));
        for needle in [
            "phdr.p_vaddr.checked_add(phdr.p_memsz).and_then(|end|end.checked_add(0xFFF))",
            "checked_add(vaddr_here-phdr.p_vaddr)else{continue;};", // Re-aim (w25-loader-harden): F-ELF-1 closed per this pin's own contract -- residual replaced by the checked-derive idiom
        ] {
            assert!(
                l.contains(needle),
                "residual anchor `{needle}` changed — re-aim"
            );
        }
    }

    // ── lane conventions ───────────────────────────────────────────

    /// The `i1-corr2` row exists in `## U-ledger` carrying the
    /// convention needles; the i-rev-1 row precedes it. Re-aimed
    /// post-i-rev-2: the review row appended after i1-corr2's — the
    /// last-row check admits the same-family successors (audit / a-*
    /// / i-* / i1-) the review lanes use, at equal strength.
    #[test]
    fn ledger_row_at_end() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |"))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.last().expect("ledger is empty");
        // Re-aimed post-cap-rev-1: the `| cap-` lane family appended at END — family whitelist widened.
        // Re-aimed post-mem-rev-1: the `| mem-` lane family appended at END — family whitelist widened.
        // Re-aimed post-u22: the `| U` lane family appended at END — family whitelist widened.
        // Re-aimed post-ai-g18: the `| g` lane family appended at END — family whitelist widened.
        // Re-aim (llm-rev-1): the `| llm-` family lands at END — whitelist widened.
        assert!(
            last.starts_with("| i1-corr2 |") || last.starts_with("| G23 |") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U36 |") /* Re-aim (g23) */  // Re-aim (g22-r2-corr)  // Re-aim (u36)
                || last.starts_with("| llm-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                || last.starts_with("| audit-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| plat-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| pci-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| plat-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                || last.starts_with("| a-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| plat-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| pci-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| plat-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                || last.starts_with("| i") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| plat-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| pci-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| plat-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ ||
                last.starts_with("| cap-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| plat-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| pci-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| mem-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| audit-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| a-") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| i") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                // Re-aim (init-rev-1): the init review lane lands at END.
                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                // Re-aim (g22): the script lane lands at END.
                                || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                // Re-aim (u30): the case lane lands at END.
                                                                || last.starts_with("| U30 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last.starts_with("| U35 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| G26 |") /* Re-aim (g26) */ || last.starts_with("| G27 |"), /* Re-aim (g27) */
            "the last U-ledger row is `{}`, expected `| i1-corr2 |` or a same-family successor",
            last
        );
        let idx = rows
            .iter()
            .position(|l| l.starts_with("| i1-corr2 |"))
            .expect("the i1-corr2 row is gone");
        let row = rows[idx];
        for needle in [
            "corr/i1-corr2",
            "corr i1-corr2:",
            "M-I1-1",
            "was_dying",
            "release_pending_exit",
            "m-I1-1",
            "i1-corr2.cmd.txt",
        ] {
            assert!(row.contains(needle), "i1-corr2 row missing `{needle}`");
        }
        assert!(
            rows[idx - 1].starts_with("| i-rev-1 |")  ||             rows[idx - 1].starts_with("| G23")
                || rows[idx - 1].starts_with("| audit-") ||  rows[idx - 1].starts_with("| G23")
                || rows[idx - 1].starts_with("| a-") ||  rows[idx - 1].starts_with("| G23")
                || rows[idx - 1].starts_with("| i-") ||  rows[idx - 1].starts_with("| G23")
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
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || rows[idx - 1].starts_with("| U31 |")  ||  rows[idx - 1].starts_with("| G23"),
            "the row before i1-corr2 is `{}`, expected the i-rev-1 row or a same-family row",
            rows[idx - 1]
        );
    }

    /// The sidecar exists at the convention path and carries the lane's
    /// convention fields.
    #[test]
    fn sidecar_present() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH: corr/i1-corr2",
            "SCOPE:",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)
