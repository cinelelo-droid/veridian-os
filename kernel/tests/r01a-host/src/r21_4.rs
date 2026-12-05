//! Phase 21.4a — F-21-2-1 corrective evidence.
//!
//! The defect: `reschedule_current_inner` published the migration message
//! (`PUSH_MAILBOXES[dst]` + preemption IPI) *before* the outgoing thread's
//! deferred register save ran inside `switch_to`. The destination could
//! `switch_to` a context that was never written (r01c2 `-smp 4` crashed
//! #PF RIP=0x600000002 / executing inside the `THREADS` array).
//!
//! The fix (ruling: publish-after-save): the decision retains a pending
//! migration target while the outgoing thread is fenced. The epoch-matched
//! post-save completion calls the ordinary generation-exact Ready migration
//! path; no mailbox publication happens in the running-thread decision.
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
        let reschedule = fn_body(&sched_src, "fn reschedule_current_inner");
        assert!(reschedule.contains("pending_migration_target = Some(target_cpu)"));
        assert!(reschedule.contains("begin_switch_out_locked(entry, cur_idx, cpu, target)"));
        assert!(!reschedule.contains("enqueue_remote_ready("));
        assert!(!reschedule.contains("migrate_thread_core("));

        let begin = fn_body(&sched_src, "fn begin_switch_out_locked");
        assert!(begin.contains("entry.tcb.state = ThreadState::SwitchingOut"));
        assert!(begin.contains("entry.tcb.switch_out = Some(switch)"));
        let wrapper = fn_body(&sched_src, "fn complete_switch_out_record(");
        assert!(wrapper.contains("without_interrupts"));
        assert!(wrapper.contains("complete_switch_out_record_inner(record)"));
        let complete = fn_body(&sched_src, "fn complete_switch_out_record_inner");
        let generation = complete.find("entry.tcb.generation != record.identity.generation").unwrap();
        let epoch = complete[generation..].find("switch.epoch == record.epoch").unwrap() + generation;
        let durable = complete.find("entry.tcb.state = lifetime::complete_switch_out(switch)").unwrap();
        let clear_active = complete.find("entry.tcb.active_on_cpu = None").unwrap();
        let request = complete.find("entry.tcb.pending_migration_target.take()").unwrap();
        let migrate = complete.find("migrate_thread_core(").unwrap();
        assert!(generation < epoch && epoch < durable && durable < clear_active);
        assert!(clear_active < request && request < migrate);
        assert!(complete[request..migrate].contains("drop(queue)"));
        assert!(complete[migrate..].contains("Some(record.identity.generation)"));

        let clear = fn_body(&sched_src, "fn clear_last_switched_out");
        assert!(clear.contains("LAST_SWITCHED_OUT[cpu].take()"));
        assert!(clear.contains("complete_switch_out_record(record)"));
        let exec = fn_body(&sched_src, "fn execute_switch");
        assert!(!exec.contains("enqueue_remote_ready("));
        let save = exec.find("Context::switch_to(old_ctx, new_ctx)").unwrap();
        let complete = exec.rfind("clear_last_switched_out()").unwrap();
        assert!(save < complete, "completion follows the architectural save");

        let switch = fn_body(&sched_src, "fn do_switch_inner");
        assert!(switch.contains("cancel_switch_out_locked(entry)"));
        let cancel = fn_body(&sched_src, "fn cancel_switch_out_locked");
        assert!(cancel.contains("entry.tcb.switch_out.take()"));
        assert!(cancel.contains("entry.tcb.switch_out_pending = None"));
        let rollback = fn_body(&sched_src, "fn rollback_timed_out_migration");
        assert!(rollback.find("staged_migration = None").unwrap()
            < rollback.find("push_ready_back_inner").unwrap());
        assert!(rollback.contains("entry.tcb.generation != generation"));

        // The completed thread now takes the ordinary Ready migration path.
        assert_eq!(sched_src.matches("enqueue_remote_ready(").count(), 4);
        let migrate = fn_body(&sched_src, "fn migrate_thread_core_inner");
        assert!(migrate.contains("entry.tcb.state != ThreadState::Ready"));
        assert!(migrate.contains("entry.tcb.active_on_cpu.is_some()"));
        assert!(migrate.find("begin_remote_migration(").unwrap()
            < migrate.find("enqueue_remote_ready(message)").unwrap());
        let affinity = fn_body(&sched_src, "fn set_affinity");
        assert!(affinity.contains("without_interrupts"));
        let affinity = fn_body(&sched_src, "fn set_affinity_inner");
        assert!(affinity.contains("entry.tcb.is_migrating"));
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
