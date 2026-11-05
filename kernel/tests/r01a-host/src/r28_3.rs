//! Phase 28.3 (p28/c-f12) — F-12: `timer_queue` push sites re-arm the
//! LAPIC oneshot.
//!
//! The defect: `arm_ipc_timeout` pushed a `TimerEvent` but only
//! `schedule_next_timer` — which runs on scheduler passes (tick,
//! execute_switch, start) — ever programmed the LAPIC oneshot. A push
//! that became the nearest deadline while the hardware was masked
//! (`last_programmed_delay == 0`, e.g. an idle CPU with an empty queue)
//! or armed for a later instant was stranded until some unrelated
//! scheduler pass happened to run; the armed IPC deadline could never
//! lapse. The companion hole: `try_fastpath_lookup` never consulted
//! `frame.r15`, so an armed CALL/REPLY_RECV taking the fastpath got no
//! `TimerEvent` at all — and the fastpath resume path has no
//! `ipc_timed_out` check — a deadline that was never created can never
//! lapse.
//!
//! The fix: `push_timer_event` is the sole enqueue path — after the heap
//! push it re-programs the oneshot when the (post-push) queue head is
//! earlier than the armed instant or the hardware is masked; pops stay
//! unaided because `drain_expired_timer_events` only runs inside
//! `timer_tick`, which always re-arms via `schedule_next_timer` or the
//! switch it produces. The decision lives in `crate::timer_rearm` —
//! pure functions included into this harness so these pins exercise the
//! exact production logic. Evidence markers: `IPC_TIMEOUT_ARMED` on a
//! successful arm, `IPC_TIMEOUT_FIRED` when the drain collects the
//! lapsed waiter.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::timer_rearm::{armed_point, head_delay, head_needs_oneshot};

    const SCHEDULER: &str = "kernel/src/sched/scheduler.rs";
    const SCHED_MOD: &str = "kernel/src/sched/mod.rs";
    const FASTPATH: &str = "kernel/src/arch/x86_64/syscall.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice the FLATTENED source from `start_marker` to `end_marker`.
    /// Panics when either is absent — a moved anchor is a pin failure,
    /// never a silent pass.
    fn flat_between(src: &str, start_marker: &str, end_marker: &str) -> String {
        let f = flat(src);
        let start = f
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} not found"));
        let rest = &f[start..];
        let end = rest
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} not found after {start_marker}"));
        rest[..end].to_string()
    }

    /// Assert every token appears in `body` in order.
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    // ── Decision functions (production code, included by path) ────────

    /// `armed_point`: `last_programmed_delay == 0` is the masked state —
    /// `set_oneshot(0)` masks the LVT. Nonzero arms at
    /// `local_ticks + delay`, saturating.
    #[test]
    fn armed_point_truth_table() {
        assert_eq!(armed_point(100, 0), None, "masked timer has no armed point");
        assert_eq!(armed_point(0, 0), None);
        assert_eq!(armed_point(100, 25), Some(125));
        assert_eq!(armed_point(u64::MAX - 10, 100), Some(u64::MAX), "saturates");
    }

    /// `head_needs_oneshot`: the re-arm condition. Masked ⇒ always.
    /// Head strictly earlier than the armed instant ⇒ re-arm. Equal or
    /// later ⇒ the pending IRQ already covers it.
    #[test]
    fn head_needs_oneshot_truth_table() {
        // Masked hardware always needs arming once a head exists.
        assert!(head_needs_oneshot(5000, 100, 0));
        assert!(head_needs_oneshot(u64::MAX, u64::MAX - 1, 0));
        // Head earlier than the armed instant (t+100 armed; head t+50).
        assert!(head_needs_oneshot(150, 100, 100));
        // Head equal to the armed instant: the pending IRQ covers it.
        assert!(!head_needs_oneshot(200, 100, 100));
        // Head later than the armed instant: IRQ fires first, the tick
        // re-arms — do not disturb the programmed delay.
        assert!(!head_needs_oneshot(250, 100, 100));
        // Saturating armed point still orders correctly.
        assert!(!head_needs_oneshot(u64::MAX, u64::MAX - 10, 100));
    }

    /// `head_delay`: expired heads arm in 1µs (the drain runs on the
    /// very next tick — matches `schedule_next_timer`'s clamp); future
    /// heads program the delta.
    #[test]
    fn head_delay_clamp() {
        assert_eq!(head_delay(200, 100), 100);
        assert_eq!(head_delay(100, 100), 1, "expired head fires next tick");
        assert_eq!(head_delay(50, 100), 1, "past head fires next tick");
        assert_eq!(head_delay(u64::MAX, 0), u64::MAX);
    }

    // ── The re-arm protocol as a model ────────────────────────────────

    /// Minimal model of one core's `timer_queue` + oneshot, exercising
    /// the production decision functions the same way `push_timer_event`
    /// (push) and `timer_tick`/`schedule_next_timer` (IRQ fire → drain →
    /// re-arm to head) do. The invariant under test: a non-empty queue
    /// always implies an armed oneshot.
    struct Lane {
        local_ticks: u64,
        /// 0 = masked (mirrors `last_programmed_delay`).
        programmed: u64,
        queue: Vec<u64>,
    }

    impl Lane {
        fn new() -> Self {
            Self {
                local_ticks: 0,
                programmed: 0,
                queue: Vec::new(),
            }
        }

        fn head(&self) -> Option<u64> {
            self.queue.iter().copied().min()
        }

        /// Mirror of `push_timer_event`'s post-push re-arm.
        fn push(&mut self, deadline: u64) {
            self.queue.push(deadline);
            if let Some(head) = self.head() {
                if head_needs_oneshot(head, self.local_ticks, self.programmed) {
                    self.programmed = head_delay(head, self.local_ticks);
                }
            }
            self.assert_invariant();
        }

        /// Mirror of `timer_tick`: the IRQ lands at the armed instant,
        /// `local_ticks` advances by `last_programmed_delay`, expired
        /// events drain, then `schedule_next_timer`/`execute_switch`
        /// re-arms to the new head (or masks when empty).
        fn fire(&mut self) {
            let armed = armed_point(self.local_ticks, self.programmed)
                .expect("fire requires an armed timer");
            self.local_ticks = armed;
            self.queue.retain(|&d| d > self.local_ticks);
            self.programmed = match self.head() {
                Some(head) => head_delay(head, self.local_ticks),
                None => 0,
            };
            self.assert_invariant();
        }

        /// The pinned invariant: non-empty `timer_queue` ⇒ armed oneshot.
        fn assert_invariant(&self) {
            if self.head().is_some() {
                assert_ne!(
                    self.programmed, 0,
                    "non-empty timer_queue with masked oneshot — the F-12 freeze"
                );
            }
        }
    }

    /// Push-earlier re-arms: armed for t+5000, a t+100 deadline must
    /// re-program the oneshot to fire at the earlier instant.
    #[test]
    fn push_earlier_than_armed_reprograms() {
        let mut lane = Lane::new();
        lane.push(5000); // arms at 5000
        assert_eq!(lane.programmed, 5000);
        lane.local_ticks = 10;
        lane.push(110); // new head is earlier than the armed instant
        assert_eq!(
            lane.programmed, 100,
            "earlier head must re-program the oneshot"
        );
        lane.assert_invariant();
    }

    /// Push-later does not disturb the armed point: the pending IRQ
    /// fires first and the tick re-arms — the programmed delay is
    /// untouched.
    #[test]
    fn push_later_leaves_oneshot_alone() {
        let mut lane = Lane::new();
        lane.push(100);
        assert_eq!(lane.programmed, 100);
        lane.push(5000); // later than the armed instant
        assert_eq!(
            lane.programmed, 100,
            "a head later than the armed instant must not re-program"
        );
    }

    /// Disarmed push arms: an idle core (empty queue ⇒ masked oneshot)
    /// that takes a deadline must program the timer before it can halt.
    #[test]
    fn push_onto_masked_timer_arms() {
        let mut lane = Lane::new();
        lane.local_ticks = 400;
        lane.programmed = 0; // masked — the idle-with-empty-queue state
        lane.push(450);
        assert_eq!(lane.programmed, 50, "push onto masked timer must arm");
    }

    /// Expiry of the head re-arms to the next deadline: after the fire
    /// drains the expired head, the oneshot points at the remaining
    /// head — and at mask when the queue empties.
    #[test]
    fn head_expiry_rearms_to_next() {
        let mut lane = Lane::new();
        lane.push(100);
        lane.push(5000);
        lane.fire(); // IRQ at t=100 drains the t=100 event
        assert_eq!(lane.local_ticks, 100);
        assert_eq!(
            lane.programmed, 4900,
            "post-drain re-arm must target the next head"
        );
        lane.fire(); // drains t=5000, queue empties
        assert_eq!(lane.local_ticks, 5000);
        assert_eq!(lane.programmed, 0, "empty queue masks the oneshot");
        lane.assert_invariant();
    }

    /// Idle-block with a queued deadline arms before halt: a masked
    /// oneshot plus a deadline push is armed — the lane may halt only
    /// with the IRQ pending. Combined with the call-site pin (every
    /// switch re-arms via `schedule_next_timer`), this is the "idle-block
    /// with queued deadline arms before halt" invariant.
    #[test]
    fn deadline_push_after_idle_disarm_arms() {
        let mut lane = Lane::new();
        // CPU idled with an empty queue: schedule_next_timer masked it.
        lane.programmed = 0;
        lane.push(10_000);
        lane.assert_invariant();
        // A stale far arming is corrected too: armed at +1_000_000, a
        // +100 deadline must still pull the IRQ forward.
        lane.programmed = 1_000_000;
        lane.push(100);
        assert_eq!(lane.programmed, 100);
    }

    // ── Structural pins on the production call sites ──────────────────

    /// `push_timer_event` is the sole `timer_queue` enqueue path: every
    /// heap `push` in the scheduler lives inside the helper (the F-3
    /// saturation arm may retry once after evicting stale occupants),
    /// and the helper re-programs the oneshot under the caller's queue
    /// lock via the pinned decision functions.
    #[test]
    fn sole_enqueue_path_is_push_timer_event() {
        let sched = flat(&read_anchor(SCHEDULER));
        let helper = flat_between(
            &sched,
            "fnpush_timer_event(q:&mutCoreQueue,event:TimerEvent)",
            "pubfnarm_ipc_timeout",
        );
        // Every timer_queue.push in the scheduler must live inside the
        // helper — the F-3 saturation path retries once after evicting
        // stale occupants, so the count is 2+, never a site elsewhere.
        let total = sched.matches(".timer_queue.push(").count();
        let inside = helper.matches(".timer_queue.push(").count();
        // The drain retains current-owner and contended-TCB events;
        // neither retry creates a new deadline.
        let drain = flat_between(
            &sched,
            "pub(crate)fndrain_expired_timer_events(",
            "pubfnyield_now(",
        );
        let in_drain = drain.matches(".timer_queue.push(").count();
        assert!(
            inside == 2 && in_drain == 2 && total == inside + in_drain,
            "timer_queue.push sites must live in push_timer_event + the drain's deferred re-push (total={total}, inside={inside}, drain={in_drain})"
        );
        assert_in_order(
            &drain,
            &[
                "letSome(mutthread)=THREADS[thread_idx].try_lock()else{",
                "q.timer_queue.push(TimerEvent{deadline:evt_deadline,thread_idx,wait_seq:evt_wait_seq,generation:evt_generation,})",
                "break;",
            ],
        );
        assert_in_order(
            &helper,
            &[
                "q.timer_queue.push(event)?;",
                "q.timer_queue.peek()",
                "timer_rearm::head_needs_oneshot(head.deadline,q.local_ticks,q.last_programmed_delay)",
                "q.last_programmed_delay=delay;",
                "crate::arch::TimerImpl::set_oneshot(delay);",
            ],
        );
        // The self-test pushes go through the helper too — no raw push
        // remains outside it.
        let sched_mod = flat(&read_anchor(SCHED_MOD));
        assert_eq!(
            sched_mod.matches(".timer_queue.push(").count(),
            0,
            "kernel/src/sched/mod.rs must not push the timer queue directly"
        );
        assert_eq!(
            sched_mod.matches("scheduler::push_timer_event(").count(),
            3,
            "all self-test pushes route through push_timer_event"
        );
    }

    /// `arm_ipc_timeout` pushes through the helper (the re-arm edge),
    /// records `ipc_deadline`, and emits the IPC_TIMEOUT_ARMED evidence
    /// marker.
    #[test]
    fn arm_ipc_timeout_uses_enqueue_path_and_marks() {
        let body = flat_between(
            &read_anchor(SCHEDULER),
            // Re-aim (ipc-fase5): R15 redefined to an absolute instant —
            // the arm parameter is `deadline_us`, the `timeout_us` name
            // is revoked.
            "pubfnarm_ipc_timeout(deadline_us:u64,door:&'staticstr,ep:u64)",
            "pubfntake_ipc_timeout",
        );
        assert_in_order(
            &body,
            &[
                "push_timer_event(&mutq,TimerEvent{",
                "entry.tcb.ipc_deadline=deadline;",
                "entry.tcb.ipc_timed_out=false;",
                "IPC_TIMEOUT_ARMED",
            ],
        );
    }

    /// `timer_tick` drains expired events under the queue lock, emits
    /// the IPC_TIMEOUT_FIRED lapse marker once per freshly-lapsed
    /// waiter, and re-arms via `schedule_next_timer` when no switch is
    /// pending — the pop side of the invariant needs no push-site help.
    #[test]
    fn timer_tick_drain_fire_rearm_order() {
        let body = flat_between(
            &read_anchor(SCHEDULER),
            "pubfntimer_tick(_tick:u64)",
            "pubfnschedule_next_timer",
        );
        assert_in_order(
            &body,
            &[
                "drain_expired_timer_events(&mutq,",
                "pending=timer_tick_inner(&mutq,cpu,elapsed.saturating_sub(prior_tail_us));",
                "ifpending.is_none(){",
                "schedule_next_timer(&mutq);",
                "IPC_TIMEOUT_FIRED",
            ],
        );
        // The single pop site stays inside the drain.
        let sched = flat(&read_anchor(SCHEDULER));
        assert_eq!(
            sched.matches(".timer_queue.pop();").count(),
            1,
            "timer_queue.pop must live only inside drain_expired_timer_events"
        );
        let drain = flat_between(
            &sched,
            "fndrain_expired_timer_events(",
            "pub(crate)fnpush_timer_event",
        );
        assert!(drain.contains(".timer_queue.pop();"));
    }

    /// Every executed switch re-arms the oneshot before the CPU can
    /// halt — the "idle-block with a queued deadline" leg: `block_current`
    /// → switch → `schedule_next_timer`, and `schedule_next_timer` maps a
    /// non-empty queue to a nonzero delay (expired heads clamp to 1µs).
    #[test]
    fn every_switch_rearms_and_queue_nonempty_implies_delay() {
        let sched = flat(&read_anchor(SCHEDULER));
        let exec = flat_between(&sched, "fnexecute_switch(", "fninterrupts_enabled()");
        assert!(
            exec.contains("schedule_next_timer(&mutq);"),
            "execute_switch must re-arm the oneshot on every switch"
        );
        let sched_next = flat_between(
            &sched,
            "pubfnschedule_next_timer(q:&mutCoreQueue)",
            "///Drainexpiredtimerevents",
        );
        // Expired-or-future head ⇒ evt_delay >= 1 ⇒ delay != 0.
        assert_in_order(
            &sched_next,
            &[
                "letevt_delay=ifevt.deadline>q.local_ticks{evt.deadline-q.local_ticks}else{1};",
                "delay=evt_delay;",
                "q.last_programmed_delay=delay;",
                "crate::arch::TimerImpl::set_oneshot(delay);",
            ],
        );
    }

    /// The armed fastpath hole is closed: both `try_fastpath_lookup`
    /// arms (SYS_CALL=33, SYS_REPLY_RECV=34) decline `frame.r15 != 0`
    /// — the fastpath never pushes a TimerEvent and its resume path has
    /// no `ipc_timed_out` check, so an armed op must take the slowpath
    /// that arms the deadline.
    #[test]
    fn fastpath_declines_armed_ops() {
        let src = flat(&read_anchor(FASTPATH));
        // Slice the lookup fn body to end-of-file — both fastpath arms
        // live inside it.
        let body = &src[src
            .find("pubextern\"C\"fntry_fastpath_lookup")
            .expect("lookup fn")..];
        let call_arm = flat_between(&body, "frame.rax==33{", "}elseifframe.rax==34{");
        assert_in_order(
            &call_arm,
            &[
                "frame.r10!=0||frame.r9!=0{return0;",
                "frame.r15!=0{return0;}",
            ],
        );
        let reply_body = &body[body.find("}elseifframe.rax==34{").expect("reply arm")..];
        let gate_idx = reply_body
            .find("frame.r10!=0||frame.r9!=0{return0;}")
            .expect("r10/r9 gate");
        let r15_idx = reply_body
            .find("frame.r15!=0{return0;}")
            .expect("r15 decline in reply arm");
        assert!(
            r15_idx > gate_idx,
            "REPLY_RECV arm must decline r15 after the extra-words gate"
        );
    }

    /// The decision module is real production code: the kernel mounts
    /// it in `sched` and exports the three pinned functions as
    /// dependency-free `const fn`s.
    #[test]
    fn timer_rearm_module_surface() {
        let sched_mod = flat(&read_anchor(SCHED_MOD));
        assert!(sched_mod.contains("pubmodtimer_rearm;"));
        let src = flat(&read_anchor("kernel/src/sched/timer_rearm.rs"));
        for token in [
            "pubconstfnarmed_point(",
            "pubconstfnhead_needs_oneshot(",
            "pubconstfnhead_delay(",
        ] {
            assert!(src.contains(token), "timer_rearm missing {token}");
        }
        // No dependencies — the host harness includes the file
        // verbatim, so it must not reference other kernel modules.
        assert!(
            !src.contains("crate::") && !src.contains("super::"),
            "timer_rearm must stay dependency-free"
        );
    }
}
