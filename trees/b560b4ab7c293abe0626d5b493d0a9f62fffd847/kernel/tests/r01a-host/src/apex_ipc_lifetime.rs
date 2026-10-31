#[cfg(test)]
mod tests {
    use crate::ipc::endpoint::IpcEndpoint;
    use crate::sched::scheduler::{THREADS, TestTcb, ThreadEntry};
    use crate::sched::tcb::ThreadState;

    // THREADS is a process-global scheduler table shared with the cap/lane03
    // tests — serialise on the suite-wide gate for the whole test body.
    fn install(states: &[ThreadState]) {
        for slot in &THREADS {
            *slot.lock() = None;
        }
        for (idx, state) in states.iter().enumerate() {
            let mut tcb = TestTcb::new();
            tcb.state = *state;
            tcb.generation = 10 + idx as u64;
            *THREADS[idx].lock() = Some(ThreadEntry { tcb });
        }
    }

    #[test]
    fn receiver_woken_before_dequeue_is_not_delivered() {
        let _suite = crate::test_sync::lock();
        install(&[ThreadState::BlockedOnReceive; 2]);
        let mut ep = IpcEndpoint::new();
        ep.push_recv(0);
        ep.push_recv(1);
        THREADS[0].lock().as_mut().unwrap().tcb.state = ThreadState::Ready;
        assert_eq!(ep.pop_recv().map(|p| p.idx), Some(1));
        assert!(ep.pop_recv().is_none());
        assert_eq!(THREADS[0].lock().as_ref().unwrap().tcb.state, ThreadState::Ready);
    }

    #[test]
    fn sender_woken_before_dequeue_is_not_delivered() {
        let _suite = crate::test_sync::lock();
        install(&[ThreadState::BlockedOnSend; 2]);
        let mut ep = IpcEndpoint::new();
        ep.push_send(0);
        ep.push_send(1);
        THREADS[0].lock().as_mut().unwrap().tcb.state = ThreadState::Ready;
        assert_eq!(ep.pop_send().map(|p| p.idx), Some(1));
        assert!(ep.pop_send().is_none());
    }

    #[test]
    fn delete_unlinks_middle_receiver_before_slot_reuse() {
        let _suite = crate::test_sync::lock();
        install(&[ThreadState::BlockedOnReceive; 3]);
        let mut ep = IpcEndpoint::new();
        for idx in 0..3 {
            ep.push_recv(idx);
        }
        THREADS[1].lock().as_mut().unwrap().tcb.dying = true;
        assert!(ep.remove_thread(1));
        let mut replacement = TestTcb::new();
        replacement.generation = 99;
        *THREADS[1].lock() = Some(ThreadEntry { tcb: replacement });
        assert_eq!(ep.pop_recv().map(|p| p.idx), Some(0));
        assert_eq!(ep.pop_recv().map(|p| p.idx), Some(2));
        assert!(ep.pop_recv().is_none());
        assert_eq!(THREADS[1].lock().as_ref().unwrap().tcb.generation, 99);
    }

    #[test]
    fn faulted_receiver_is_dropped_without_waking_it() {
        let _suite = crate::test_sync::lock();
        install(&[ThreadState::BlockedOnReceive; 2]);
        let mut ep = IpcEndpoint::new();
        ep.push_recv(0);
        ep.push_recv(1);
        THREADS[0].lock().as_mut().unwrap().tcb.state = ThreadState::Faulted;
        assert_eq!(ep.pop_recv().map(|p| p.idx), Some(1));
        assert_eq!(THREADS[0].lock().as_ref().unwrap().tcb.state, ThreadState::Faulted);
    }

    #[test]
    fn fault_report_sender_stays_deliverable_while_parked() {
        let _suite = crate::test_sync::lock();
        install(&[ThreadState::BlockedOnSend]);
        let mut ep = IpcEndpoint::new();
        ep.push_send(0);
        THREADS[0].lock().as_mut().unwrap().tcb.state = ThreadState::Faulted;
        let peer = ep.pop_send().expect("queued fault report");
        assert_eq!((peer.idx, peer.generation), (0, 10));
        assert_eq!(THREADS[0].lock().as_ref().unwrap().tcb.state, ThreadState::Faulted);
    }

    #[test]
    fn fastpath_drops_receiver_that_is_no_longer_waiting() {
        let _suite = crate::test_sync::lock();
        install(&[ThreadState::BlockedOnReceive; 2]);
        let mut ep = IpcEndpoint::new();
        ep.push_recv(0);
        ep.push_recv(1);
        let peer = {
            let mut guard = THREADS[0].lock();
            let entry = guard.as_mut().unwrap();
            entry.tcb.state = ThreadState::Ready;
            ep.pop_recv_already_locked(0, entry)
        };
        assert!(peer.is_none());
        assert_eq!(ep.pop_recv().map(|p| p.idx), Some(1));
    }

    #[test]
    fn fastpath_drops_sender_that_is_no_longer_waiting() {
        let _suite = crate::test_sync::lock();
        install(&[ThreadState::BlockedOnSend; 2]);
        let mut ep = IpcEndpoint::new();
        ep.push_send(0);
        ep.push_send(1);
        let peer = {
            let mut guard = THREADS[0].lock();
            let entry = guard.as_mut().unwrap();
            entry.tcb.state = ThreadState::Ready;
            ep.pop_send_already_locked(0, entry)
        };
        assert!(peer.is_none());
        assert_eq!(ep.pop_send().map(|p| p.idx), Some(1));
    }
}
