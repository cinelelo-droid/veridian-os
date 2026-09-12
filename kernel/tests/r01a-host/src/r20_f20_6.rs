//! FASE 20.6f / F-20-6 — drain-and-fail on endpoint/notification free.
//!
//! `IpcEndpoint`, `Notification`, and `CapabilitySpace` (including
//! `free_residual_object`) are REAL production code via #[path]; the
//! THREADS table and `wake_with_object_destroyed`/`unblock_thread` are
//! the host mirror. Software-model evidence: drain linkage + flags.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::CapabilitySpace;
    use crate::cap::cdt::CDT;
    use crate::mm::pmm::PMM;
    use crate::mm::vmm;
    use crate::sched::scheduler::{self, TestTcb, ThreadEntry, THREADS};
    use crate::sched::tcb::ThreadState;

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn install_thread(index: usize, state: ThreadState) {
        let mut t = TestTcb::new();
        t.state = state;
        *THREADS[index].lock() = Some(ThreadEntry { tcb: t });
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
        CDT.lock().init(2048);
        PMM.lock().reset();
        scheduler::reset_pending_exits();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        vmm::reset_vspaces();
        for slot in &THREADS {
            *slot.lock() = None;
        }
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        (space, root)
    }

    fn tcb_flag(idx: usize) -> bool {
        THREADS[idx]
            .lock()
            .as_ref()
            .map(|e| e.tcb.ipc_object_destroyed)
            .unwrap_or(false)
    }
    fn tcb_state(idx: usize) -> Option<ThreadState> {
        THREADS[idx].lock().as_ref().map(|e| e.tcb.state)
    }

    /// Endpoint destroy drains both queues: each waiter is unlinked,
    /// flagged, and transitioned Blocked→Ready — never a lost wakeup.
    #[test]
    fn endpoint_destroy_wakes_queued_waiters_with_destroyed_flag() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        install_thread(0, ThreadState::BlockedOnSend);
        install_thread(1, ThreadState::BlockedOnReceive);
        let ep_id = space.test_create_endpoint(root, 2).expect("endpoint");

        // Queue waiters on the REAL endpoint object.
        {
            let ep = space.endpoint_mut(ep_id).expect("endpoint object");
            ep.push_send(0);
            ep.push_recv(1);
        }

        // Revoke the only cap → object free → drain.
        let (_removed, _retained) = space
            .revoke_cap_in_slot(root, 2)
            .expect("revoke endpoint");

        assert!(tcb_flag(0), "send waiter must carry the destroyed flag");
        assert!(tcb_flag(1), "recv waiter must carry the destroyed flag");
        assert_eq!(tcb_state(0), Some(ThreadState::Ready));
        assert_eq!(tcb_state(1), Some(ThreadState::Ready));
        assert_eq!(
            THREADS[0].lock().as_ref().unwrap().tcb.next_blocked,
            None,
            "drained waiter is unlinked"
        );
    }

    /// Notification destroy drains its wait queue the same way.
    #[test]
    fn notification_destroy_wakes_waiter_with_destroyed_flag() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        install_thread(2, ThreadState::BlockedOnNotification);
        let notif_id = space
            .test_create_notification(root, 3)
            .expect("notification");

        {
            let notif = space
                .notification_mut(notif_id)
                .expect("notification object");
            // wait() with empty word enqueues + marks the thread.
            assert_eq!(notif.wait(2), None);
        }

        let (_removed, _retained) = space
            .revoke_cap_in_slot(root, 3)
            .expect("revoke notification");

        assert!(tcb_flag(2), "notification waiter must carry the flag");
        assert_eq!(tcb_state(2), Some(ThreadState::Ready));
    }

    /// An empty endpoint destroys cleanly (no waiters → no wakes).
    #[test]
    fn empty_endpoint_destroy_is_clean() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        install_thread(0, ThreadState::Ready);
        space.test_create_endpoint(root, 2).expect("endpoint");
        space
            .revoke_cap_in_slot(root, 2)
            .expect("revoke endpoint");
        assert!(!tcb_flag(0), "unrelated thread must not be flagged");
        assert_eq!(tcb_state(0), Some(ThreadState::Ready));
    }
}
