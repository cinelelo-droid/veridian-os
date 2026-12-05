//! Phase 21.4a — F-21-2-1 corrective evidence.
//!
//! The defect: `reschedule_current_inner` published the migration message
//! (`PUSH_MAILBOXES[dst]` + preemption IPI) *before* the outgoing thread's
//! deferred register save ran inside `switch_to`. The destination could
//! `switch_to` a context that was never written (r01c2 `-smp 4` crashed
//! #PF RIP=0x600000002 / executing inside the `THREADS` array).
//!
//! The fix (ruling: publish-after-save): the migration decision stages the
//! message in `CoreQueue.staged_migration`; the post-save hook
//! `clear_last_switched_out` — which runs strictly after `switch_to` on
//! every entry path (execute_switch tail, fresh-thread trampolines,
//! syscall fastpath) — performs the mailbox enqueue + IPI. Publication is
//! the release edge; the destination needs no extra gate.
//!
//! Two layers of evidence:
//!  1. a state-machine model of the staged-slot discipline, built on
//!     production `placement::MigrationMessage` values;
//!  2. source pins binding the model to the production code: stage site,
//!     publish site (post flag-clear), and every revert path's cancel.

#[cfg(test)]
mod tests {
    use crate::placement::MigrationMessage;

    /// Mirror of the production staged slot (`CoreQueue.staged_migration`)
    /// plus the destination mailbox, for one source cpu.
    struct StagedSlot {
        staged: Option<MigrationMessage>,
        published: Vec<MigrationMessage>,
    }

    impl StagedSlot {
        fn new() -> Self {
            Self {
                staged: None,
                published: Vec::new(),
            }
        }

        /// `reschedule_current_inner`: the decision stages, never publishes.
        fn stage(&mut self, message: MigrationMessage) {
            assert!(self.staged.is_none(), "one staged migration per cpu");
            self.staged = Some(message);
        }

        /// `clear_last_switched_out`: publish only when this call cleared
        /// the pending-save flag of the staged owner — i.e. the save this
        /// cpu owed that thread just completed.
        fn save_completed(&mut self, idx: usize) {
            match self.staged {
                Some(m) if m.tcb_id == idx => {
                    let m = self.staged.take().expect("staged");
                    self.published.push(m);
                }
                _ => {}
            }
        }

        /// `rollback_timed_out_migration` / the do_switch-None revert:
        /// cancel a still-staged message so it can never publish.
        fn cancel_staged(&mut self, thread_idx: usize, sequence: u64) {
            if matches!(self.staged, Some(m) if m.tcb_id == thread_idx && m.sequence == sequence) {
                self.staged = None;
            }
        }
    }

    fn msg(tcb: usize, src: usize, dst: usize, seq: u64) -> MigrationMessage {
        let m = MigrationMessage::for_tcb(tcb, 1, src, dst, seq);
        assert!(m.checksum_is_valid());
        m
    }

    #[test]
    fn f_21_2_1_staged_message_cancelled_on_rollback_never_publishes() {
        let mut slot = StagedSlot::new();
        let message = msg(7, 0, 3, 1);
        slot.stage(message);

        // Timeout rollback reverts the decision while still staged.
        slot.cancel_staged(7, message.sequence);

        // The post-save hook then runs (the switch still happened) — it
        // must find nothing to publish.
        slot.save_completed(7);
        assert!(slot.published.is_empty(), "cancelled message published");
        assert!(slot.staged.is_none());

        // A second save completion changes nothing.
        slot.save_completed(7);
        assert!(slot.published.is_empty());
    }

    #[test]
    fn f_21_2_1_publish_requires_matching_save_completion() {
        let mut slot = StagedSlot::new();
        let message = msg(9, 1, 2, 4);
        slot.stage(message);

        // A save completion for a *different* thread (the previous
        // switch's outgoing, or a same-idx re-pick) must not publish.
        slot.save_completed(3);
        assert!(slot.published.is_empty(), "published before its save");
        assert!(slot.staged.is_some(), "unrelated completion drained slot");

        // The staged owner's own save completion publishes exactly once.
        slot.save_completed(9);
        assert_eq!(slot.published.len(), 1);
        assert_eq!(slot.published[0], message);
        assert!(slot.staged.is_none());

        // No double publish on later completions.
        slot.save_completed(9);
        assert_eq!(slot.published.len(), 1);
    }

    #[test]
    fn f_21_2_1_cancel_is_sequence_scoped() {
        let mut slot = StagedSlot::new();
        let message = msg(5, 2, 0, 8);
        slot.stage(message);

        // A rollback naming a stale sequence must not cancel a newer
        // staged message for the same thread.
        slot.cancel_staged(5, message.sequence - 1);
        assert!(slot.staged.is_some(), "stale-sequence rollback cancelled");
        slot.cancel_staged(6, message.sequence);
        assert!(slot.staged.is_some(), "wrong-thread rollback cancelled");

        slot.cancel_staged(5, message.sequence);
        assert!(slot.staged.is_none());
        slot.save_completed(5);
        assert!(slot.published.is_empty());
    }

    /// Extract a top-level function body: from `fn NAME` to the first
    /// line that is exactly `}` — these files keep top-level fns at
    /// column 0.
    fn fn_body<'a>(src: &'a str, name: &str) -> &'a str {
        let start = src.find(name).unwrap_or_else(|| panic!("{name} not found"));
        let rest = &src[start..];
        let end = rest
            .find("\n}\n")
            .map(|i| i + 3)
            .or_else(|| rest.rfind('}').map(|i| i + 1))
            .expect("fn end");
        &rest[..end]
    }

    #[test]
    fn f_21_2_1_publish_after_save_source_pins() {
        let sched_src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");

        // 1. The running-thread migration decision stages; it must not
        //    publish anywhere in reschedule_current_inner.
        let reschedule = fn_body(&sched_src, "fn reschedule_current_inner");
        assert!(
            reschedule.contains("staged_migration = Some(message)"),
            "decision does not stage"
        );
        assert!(
            !reschedule.contains("enqueue_remote_ready"),
            "running-thread path still publishes pre-save"
        );

        // 2. The only publish of a staged message lives in
        //    clear_last_switched_out, strictly after the pending-save flag
        //    clear that witnesses the durable save.
        let clear = fn_body(&sched_src, "fn clear_last_switched_out");
        let flag_clear = clear
            .find("switch_out_pending = None")
            .expect("pending-save flag clear");
        let take = clear
            .find("staged_migration")
            .expect("staged take");
        let publish = clear
            .find("enqueue_remote_ready(message)")
            .expect("staged publish");
        assert!(
            flag_clear < take && take < publish,
            "publish must follow the save-completion flag clear"
        );
        assert!(
            clear.contains("m.tcb_id == idx"),
            "publish is keyed to the thread whose save completed"
        );

        // 3. execute_switch itself must not publish — it runs the
        //    deferred save, it is not the post-save point.
        let exec = fn_body(&sched_src, "fn execute_switch");
        assert!(
            !exec.contains("enqueue_remote_ready"),
            "execute_switch publishes"
        );

        // 4. Every revert cancels: the timeout rollback clears a matching
        //    staged message before restoring source placement.
        let rollback = fn_body(&sched_src, "fn rollback_timed_out_migration");
        let cancel = rollback
            .find("staged_migration = None")
            .expect("staged cancel in timeout rollback");
        let restore = rollback
            .find("push_ready_back_inner")
            .expect("source restore");
        assert!(cancel < restore, "cancel precedes source re-queue");

        // 5. The defensive do_switch-None revert in reschedule cancels too.
        let revert = reschedule
            .find("pending.is_none() && q.staged_migration.is_some()")
            .expect("staged revert guard");
        let staged_cancel = reschedule[revert..]
            .find("staged_migration = None")
            .map(|i| revert + i)
            .expect("staged cancel on revert");
        let rb = reschedule[revert..]
            .find("rollback_remote_migration")
            .map(|i| revert + i)
            .expect("migration rollback on revert");
        assert!(staged_cancel < rb);

        // 6. Direct-publish callers for already-Ready threads remain:
        //    affinity, explicit migrate, steal — plus the post-save hook.
        //    Exactly four call sites, none in reschedule/do_switch.
        let calls = sched_src.matches("enqueue_remote_ready(").count();
        assert_eq!(calls, 5, "decl + 4 publish sites");
        let affinity = fn_body(&sched_src, "fn set_affinity");
        assert!(affinity.contains("without_interrupts"));
        assert!(affinity.contains("set_affinity_inner(thread_idx, affinity_mask, expected_generation)"));
        let affinity = fn_body(&sched_src, "fn set_affinity_inner");
        assert!(
            affinity.contains("entry.tcb.is_migrating"),
            "affinity must reject an in-flight (staged) migration"
        );
    }

    /// Verification surfaced a second, pre-existing defect: idle threads
    /// (idx < CORE_QUEUE_COUNT) carry `affinity_mask = u64::MAX`, so the
    /// PULL_TASK steal path could migrate one off its home CPU while the
    /// home CPU's unconditional `idle_idx` fallback re-picked it —
    /// `do_switch_inner` exempts idx<4 from the migrated check — letting
    /// two CPUs restore one saved `switch_ctx` onto a single kernel stack
    /// (observed in the r01c2 log as a staged `tcb_id=0` message).
    /// Every remote admission funnels through `begin_remote_migration`;
    /// the idle guard must live there.
    #[test]
    fn idle_threads_never_enter_remote_migration() {
        let sched_src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");

        let begin = fn_body(&sched_src, "fn begin_remote_migration");
        let guard = begin
            .find("thread_idx < CORE_QUEUE_COUNT")
            .expect("idle guard missing from remote admission");
        let lock = begin
            .find(".try_lock()")
            .expect("tcb lock");
        assert!(begin[..lock].contains("THREADS[thread_idx]"));
        assert!(begin[lock..].contains(".ok_or(\"migration candidate TCB is busy\")?"));
        assert!(guard < lock, "idle guard must precede the TCB lock");

        // The steal path admits through the same funnel — the guard
        // therefore covers it without a second check.
        let pull = fn_body(&sched_src, "fn handle_pull_task_ipi");
        assert!(
            pull.contains("begin_remote_migration"),
            "steal bypasses the admission funnel"
        );
    }
}
