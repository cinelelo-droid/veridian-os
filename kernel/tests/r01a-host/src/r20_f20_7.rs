//! FASE 20.6f / F-20-7 — notification queue lifecycle.
//!
//! `Notification` is REAL production code (ipc::notification via
//! #[path]); the THREADS table is the host mirror. Software-model
//! evidence: queue linkage and consume semantics only.
//!
//! Two defect classes fixed:
//!   * two-hold signal→wait: a second signaler interleaving between the
//!     holds re-enqueued a popped waiter with a 0-bit wake;
//!   * missing T2 dying filters on push_wait/pop_wait.

#[cfg(test)]
mod tests {
    use crate::ipc::notification::{Notification, SignalConsume};
    use crate::sched::scheduler::{TestTcb, ThreadEntry, THREADS};
    use crate::sched::tcb::ThreadState;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    fn install_thread(index: usize) {
        *THREADS[index].lock() = Some(ThreadEntry {
            tcb: TestTcb::new(),
        });
    }

    fn reset() {
        for slot in &THREADS {
            *slot.lock() = None;
        }
    }

    fn state(index: usize) -> Option<ThreadState> {
        THREADS[index].lock().as_ref().map(|e| e.tcb.state)
    }

    fn links(index: usize) -> (Option<usize>, Option<usize>) {
        THREADS[index]
            .lock()
            .as_ref()
            .map(|e| (e.tcb.prev_blocked, e.tcb.next_blocked))
            .unwrap_or((None, None))
    }

    /// signal_and_consume returns the popped waiter AND its word in one
    /// call — the second signaler sees an empty queue and only sets bits.
    #[test]
    fn signal_and_consume_atomic_pop_and_word() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install_thread(i);
        }
        let mut n = Notification::new();
        assert_eq!(n.wait(0), None);
        assert_eq!(n.wait(1), None);
        assert_eq!(state(0), Some(ThreadState::BlockedOnNotification));
        assert_eq!(state(1), Some(ThreadState::BlockedOnNotification));

        // First signal: pops head waiter 0 and hands it the merged word.
        assert_eq!(
            n.signal_and_consume(0b101),
            // Re-aim (corr-ipc-fase4): F-IPC4-REV-2 -- the consulted
            // primitive returns the SignalConsume class, not a bare
            // Option; a queue pop is QueueWaiter.
            SignalConsume::QueueWaiter {
                thread_idx: 0,
                /* Re-aim (w25-ipc-signal-gen): F-IPC-1 -- the
                // delivery carries the generation pop_wait captured
                // (0 on a fresh fixture TCB). */
                generation: 0,
                word: 0b101
            }
        );

        // Second signal (the interleaving that used to re-enqueue W):
        // queue still holds waiter 1 — it is popped with its own word.
        assert_eq!(
            n.signal_and_consume(0b010),
            SignalConsume::QueueWaiter {
                thread_idx: 1,
                // Re-aim (w25-ipc-signal-gen): pop-captured generation.
                generation: 0,
                word: 0b010
            }
        );

        // Third signal with an empty queue: bits accrue, no waiter.
        assert_eq!(n.signal_and_consume(0b1000), SignalConsume::Idle);
        assert_eq!(n.wait(2), Some(0b1000));

        // Neither popped waiter retained queue links.
        assert_eq!(links(0), (None, None));
        assert_eq!(links(1), (None, None));
    }

    /// A waiter that consumed bits==0 can never be produced: consume
    /// only runs when word != 0, and a popped waiter is handed the
    /// nonzero word in the same operation.
    #[test]
    fn signal_and_consume_never_delivers_zero() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        install_thread(0);
        let mut n = Notification::new();
        assert_eq!(n.wait(0), None);
        // signal(0) sets no bits — the waiter stays queued.
        assert_eq!(n.signal(0), None);
        assert_eq!(n.signal_and_consume(0), SignalConsume::Idle);
        assert_eq!(state(0), Some(ThreadState::BlockedOnNotification));
        // A real signal delivers it.
        assert_eq!(
            n.signal_and_consume(1),
            SignalConsume::QueueWaiter {
                thread_idx: 0,
                // Re-aim (w25-ipc-signal-gen): pop-captured generation.
                generation: 0,
                word: 1
            }
        );
    }

    /// T2 parity: a dying waiter is never enqueued and never delivered.
    #[test]
    fn dying_waiters_are_filtered_on_push_and_pop() {
        let _serial = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset();
        for i in 0..3 {
            install_thread(i);
        }
        let mut n = Notification::new();

        // Dying thread refuses enqueue and keeps clean links.
        THREADS[0].lock().as_mut().unwrap().tcb.dying = true;
        assert_eq!(n.wait(0), None); // wait() marks state then pushes
        // push_wait refused: the queue is empty, so signal finds no waiter.
        assert_eq!(n.signal_and_consume(0xF), SignalConsume::Idle);
        assert_eq!(links(0), (None, None));
        // The bits accrued; a live waiter consumes them.
        assert_eq!(n.wait(1), Some(0xF));

        // Dying head is skipped on pop: waiters 1(dying) then 2(live).
        let mut n2 = Notification::new();
        assert_eq!(n2.wait(1), None);
        assert_eq!(n2.wait(2), None);
        THREADS[1].lock().as_mut().unwrap().tcb.dying = true;
        assert_eq!(
            n2.signal_and_consume(0xA),
            SignalConsume::QueueWaiter {
                thread_idx: 2,
                // Re-aim (w25-ipc-signal-gen): pop-captured generation.
                generation: 0,
                word: 0xA
            }
        );
        // The dying thread was unlinked as a side effect.
        assert_eq!(links(1), (None, None));
        assert_eq!(links(2), (None, None));
    }
}
