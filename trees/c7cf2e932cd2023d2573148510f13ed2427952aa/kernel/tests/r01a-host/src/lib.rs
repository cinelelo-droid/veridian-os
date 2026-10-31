//! Deterministic host tests for R0.1A kernel invariants.
//!
//! Production modules are imported by path. The small scheduler and spin
//! facades only provide the dependency boundary needed by IPC/CDT tests.

extern crate self as spin;

use core::ops::{Deref, DerefMut};

pub struct Mutex<T>(std::sync::Mutex<T>);

impl<T> Mutex<T> {
    pub const fn new(value: T) -> Self {
        Self(std::sync::Mutex::new(value))
    }

    pub fn lock(&self) -> MutexGuard<'_, T> {
        MutexGuard(self.0.lock().expect("host harness mutex poisoned"))
    }

    pub fn try_lock(&self) -> Option<MutexGuard<'_, T>> {
        self.0.try_lock().ok().map(MutexGuard)
    }
}

pub struct MutexGuard<'a, T>(std::sync::MutexGuard<'a, T>);

impl<T> Deref for MutexGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T> DerefMut for MutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

pub mod cap {
    #[path = "../../../../src/cap/capability.rs"]
    pub mod capability;
    #[path = "../../../../src/cap/cdt.rs"]
    pub mod cdt;
}

pub mod sched {
    pub mod tcb {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum ThreadState {
            Inactive,
            Ready,
            Running,
            BlockedOnSend,
            BlockedOnReceive,
        }
    }

    pub mod scheduler {
        use crate::ipc::message::MessageRegisters;
        use crate::sched::tcb::ThreadState;
        use crate::Mutex;

        pub const MAX_THREADS: usize = 8;

        pub struct TestTcb {
            pub prev_blocked: Option<usize>,
            pub next_blocked: Option<usize>,
            pub ipc_message: MessageRegisters,
            pub ipc_badge: u64,
            pub state: ThreadState,
        }

        impl TestTcb {
            pub fn new() -> Self {
                Self {
                    prev_blocked: None,
                    next_blocked: None,
                    ipc_message: MessageRegisters::empty(),
                    ipc_badge: 0,
                    state: ThreadState::Ready,
                }
            }
        }

        pub struct ThreadEntry {
            pub tcb: TestTcb,
        }

        pub static THREADS: [Mutex<Option<ThreadEntry>>; MAX_THREADS] =
            [const { Mutex::new(None) }; MAX_THREADS];
    }
}

pub mod ipc {
    #[path = "../../../../src/ipc/message.rs"]
    pub mod message;
    #[path = "../../../../src/ipc/endpoint.rs"]
    pub mod endpoint;
}

#[path = "../../../src/sched/placement.rs"]
pub mod placement;

#[path = "../../../src/mm/tlb_targets.rs"]
pub mod tlb_targets;

#[cfg(test)]
mod tests {
    use super::cap::capability::{CapRights, CapType, Capability};
    use super::cap::cdt::CapDerivationTree;
    use super::ipc::endpoint::{IpcEndpoint, ReceiveResult, SendResult};
    use super::ipc::message::MessageRegisters;
    use super::sched::scheduler::{TestTcb, ThreadEntry, THREADS};
    use super::sched::tcb::ThreadState;
    use super::{placement, tlb_targets};

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn reset_threads() {
        for slot in &THREADS {
            *slot.lock() = None;
        }
    }

    fn install_thread(index: usize) {
        *THREADS[index].lock() = Some(ThreadEntry { tcb: TestTcb::new() });
    }

    #[test]
    fn cap_rights_cannot_be_amplified_and_require_grant() {
        let no_grant = Capability::new(CapType::Endpoint, CapRights::READ, 0x10);
        assert!(no_grant.mint(CapRights::ALL, 0x55).is_none());

        let parent = Capability::new(CapType::Endpoint, CapRights::READ | CapRights::GRANT, 0x10);
        let child = parent.mint(CapRights::ALL, 0x55).expect("parent grants");
        assert_eq!(child.rights.bits(), (CapRights::READ | CapRights::GRANT).bits());
        assert!(!child.has_right(CapRights::WRITE));
        assert_eq!(CapRights::from_bits(u32::MAX).bits(), CapRights::ALL.bits());
    }

    #[test]
    fn cdt_revoke_invalidates_descendants_and_stale_nodes() {
        let mut cdt = CapDerivationTree::new();
        cdt.init(8);
        let root = cdt.create_root().expect("root");
        let child = cdt.derive(root).expect("child");
        let grandchild = cdt.derive(child).expect("grandchild");
        assert_eq!(cdt.depth(grandchild), 2);

        cdt.revoke(child);
        assert!(cdt.is_valid(root));
        assert!(!cdt.is_valid(child));
        assert!(!cdt.is_valid(grandchild));
        assert!(cdt.derive(child).is_none());
        assert_eq!(cdt.count(), 1);
    }

    #[test]
    fn ipc_endpoint_preserves_fifo_queue_links_and_message_badge() {
        let _serial = TEST_LOCK.lock().expect("test lock");
        reset_threads();
        for index in 0..4 {
            install_thread(index);
        }
        let mut endpoint = IpcEndpoint::new();

        assert!(matches!(endpoint.send(0, MessageRegisters::one_word(7, 10), 0xA0), SendResult::Blocked));
        assert!(matches!(endpoint.send(1, MessageRegisters::one_word(8, 20), 0xB0), SendResult::Blocked));
        assert!(matches!(endpoint.send(2, MessageRegisters::one_word(9, 30), 0xC0), SendResult::Blocked));
        assert_eq!(THREADS[1].lock().as_ref().unwrap().tcb.state, ThreadState::BlockedOnSend);
        assert!(endpoint.remove_thread(1));

        match endpoint.receive(3) {
            ReceiveResult::Received { sender_idx, message } => {
                assert_eq!(sender_idx, 0);
                assert_eq!(message.info.label, 7);
                assert_eq!(message.words[0], 10);
                assert_eq!(message.badge, 0xA0);
            }
            ReceiveResult::Blocked => panic!("first sender should be queued"),
        }
        match endpoint.receive(3) {
            ReceiveResult::Received { sender_idx, message } => {
                assert_eq!(sender_idx, 2);
                assert_eq!(message.info.label, 9);
                assert_eq!(message.badge, 0xC0);
            }
            ReceiveResult::Blocked => panic!("third sender should remain queued"),
        }
        assert_eq!(endpoint.send_head(), None);
        assert_eq!(THREADS[1].lock().as_ref().unwrap().tcb.prev_blocked, None);
        assert_eq!(THREADS[1].lock().as_ref().unwrap().tcb.next_blocked, None);
    }

    #[test]
    fn ipc_receiver_queue_delivers_without_leaving_a_stale_link() {
        let _serial = TEST_LOCK.lock().expect("test lock");
        reset_threads();
        install_thread(0);
        install_thread(1);
        let mut endpoint = IpcEndpoint::new();

        assert!(matches!(endpoint.receive(1), ReceiveResult::Blocked));
        assert_eq!(THREADS[1].lock().as_ref().unwrap().tcb.state, ThreadState::BlockedOnReceive);
        match endpoint.send(0, MessageRegisters::one_word(4, 99), 0x77) {
            SendResult::Delivered { receiver_idx, delivered_msg } => {
                assert_eq!(receiver_idx, 1);
                assert_eq!(delivered_msg.badge, 0x77);
                assert_eq!(delivered_msg.words[0], 99);
            }
            SendResult::Blocked => panic!("receiver should be queued"),
        }
        assert_eq!(endpoint.recv_head(), None);
        assert_eq!(THREADS[1].lock().as_ref().unwrap().tcb.prev_blocked, None);
        assert_eq!(THREADS[1].lock().as_ref().unwrap().tcb.next_blocked, None);
    }

    #[test]
    fn scheduler_placement_rejects_duplicate_or_invalid_cpu_locations() {
        assert!(placement::placement_is_valid(None, None));
        assert!(placement::placement_is_valid(Some(0), None));
        assert!(placement::placement_is_valid(None, Some(3)));
        assert!(!placement::placement_is_valid(Some(0), Some(0)));
        assert!(!placement::placement_is_valid(Some(4), None));
        assert!(!placement::placement_is_valid(None, Some(4)));
    }

    #[test]
    fn tlb_targets_exclude_local_cpu_and_untracked_bits() {
        let mask = (1u64 << 0) | (1u64 << 2) | (1u64 << 7) | (1u64 << 12);
        assert_eq!(tlb_targets::remote_shootdown_targets(mask, 2), (1 << 0) | (1 << 7));
        assert_eq!(tlb_targets::remote_shootdown_targets(mask, 9), (1 << 0) | (1 << 2) | (1 << 7));
    }
}
