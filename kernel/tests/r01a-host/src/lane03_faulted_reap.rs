//! Lane-03 (proc-ipc) — reap audit pins for parked `Faulted` threads.
//!
//! `park_unhandled_user_thread` (kernel/src/arch/x86_64/interrupts.rs)
//! parks a ring-3 faulting thread as `ThreadState::Faulted`. These tests
//! pin the audit conclusions about what such a thread does — and does not
//! — block:
//!
//! 1. `process_exit_gate_accepts_faulted_sibling` — a Faulted sibling
//!    sharing the family's CSpace must be deletable by
//!    `process_exit_shared_sibling_gate` (production delete_thread routes
//!    Faulted through the pass-through arm; it is never a Running/Ready
//!    refusal), so a parked faulted sibling does not block family exit.
//! 2. `process_exit_gate_accepts_faulted_cross_vspace_sibling` — same
//!    guarantee for a Faulted cross-VSpace CSpace sharer (the B-4 escape
//!    class a live sibling would be).
//! 3. `pending_exit_table_ignores_faulted_sibling` — the 8-slot
//!    pending-exit table is per exiting thread only; a Faulted sibling
//!    consumes no slot and the exiting thread still records/reaps.
//! 4. `delete_thread_on_faulted_succeeds` — the host-mirrored delete path
//!    reclaims a Faulted thread (production frees the scheduler slot and
//!    the provisioned user stack; the kernel stack is the static per-slot
//!    array, reclaimed by slot reuse).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{process_exit_shared_sibling_gate, CapabilitySpace, CAP_SPACE};
    use crate::mm::address::PhysAddr;
    use crate::sched::scheduler::{
        self, CURRENT_THREAD_IDX, ThreadEntry, TestTcb, THREADS,
    };
    use crate::sched::tcb::ThreadState;
    use crate::vm;

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    /// Fresh global cap space with a root CNode (radix 6) + self-cap.
    /// `CapabilitySpace` is ~2.5 MB — `Box::new(EMPTY)` materializes the
    /// const on the test thread's stack, which is at LLVM's mercy;
    /// `*space = EMPTY` on the CAP_SPACE static memcpys from rodata
    /// instead (the same pattern lane03_ipc_stale_queue uses).
    fn fresh_space() -> u64 {
        CDT.lock().init(2048);
        vm::reset_vm_authorities();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = CAP_SPACE.lock();
        *space = EMPTY;
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        root
    }

    /// Install a deterministic thread table for the sibling-gate tests.
    fn install_threads() {
        for idx in 0..scheduler::MAX_THREADS {
            *THREADS[idx].lock() = Some(ThreadEntry { tcb: TestTcb::new() });
        }
    }

    fn set_thread_vspace_cspace(idx: usize, vspace: u64, cspace: u64) {
        scheduler::with_tcb_mut(idx, |tcb| {
            tcb.vspace_root = PhysAddr::new(vspace);
            tcb.cspace_root = Some(Capability::new(CapType::CNode, CapRights::ALL, cspace));
        })
        .expect("valid thread index");
    }

    fn set_thread_state(idx: usize, state: ThreadState) {
        scheduler::with_tcb_mut(idx, |tcb| tcb.state = state)
            .expect("valid thread index");
    }

    fn set_current_thread(idx: usize) {
        *CURRENT_THREAD_IDX.lock() = Some(idx);
    }

    #[test]
    fn process_exit_gate_accepts_faulted_sibling() {
        // Same VSpace + same CSpace sibling parked as Faulted: the gate's
        // delete_thread must succeed (Faulted is a pass-through state, not
        // Running/Ready), so the family's exit is not refused.
        let _g = TEST_LOCK.lock().unwrap();
        install_threads();
        set_current_thread(0);
        let root = fresh_space();

        set_thread_vspace_cspace(0, 0x1000, root);
        set_thread_vspace_cspace(1, 0x1000, root);
        set_thread_state(1, ThreadState::Faulted);

        let result = process_exit_shared_sibling_gate(0, root, PhysAddr::new(0x1000));
        assert_eq!(result, Ok(()), "parked faulted sibling must not block exit");
    }

    #[test]
    fn process_exit_gate_accepts_faulted_cross_vspace_sibling() {
        // The B-4 escape class: sibling on a DIFFERENT VSpace but the SAME
        // CSpace, parked Faulted — must still be stopped, not block.
        let _g = TEST_LOCK.lock().unwrap();
        install_threads();
        set_current_thread(0);
        let root = fresh_space();

        set_thread_vspace_cspace(0, 0x1000, root);
        set_thread_vspace_cspace(1, 0x2000, root);
        set_thread_state(1, ThreadState::Faulted);

        let result = process_exit_shared_sibling_gate(0, root, PhysAddr::new(0x1000));
        assert_eq!(result, Ok(()), "cross-vspace faulted sharer must not block exit");
    }

    #[test]
    fn pending_exit_table_ignores_faulted_sibling() {
        // A parked Faulted sibling occupies no pending-exit slot; the
        // exiting thread's record is unaffected by sibling state.
        // NOTE: thread index 0 is the table's empty-slot marker — the
        // exiting thread uses index 2 (index 0 never exits in production).
        let _g = TEST_LOCK.lock().unwrap();
        install_threads();
        set_current_thread(2);
        scheduler::reset_pending_exits();
        let root = fresh_space();

        set_thread_vspace_cspace(2, 0x1000, root);
        set_thread_vspace_cspace(1, 0x1000, root);
        set_thread_state(1, ThreadState::Faulted);

        assert!(scheduler::record_pending_exit(2, 7, PhysAddr::new(0x1000), None));
        assert_eq!(scheduler::pending_exit_count(), 1);
        scheduler::release_pending_exit(2, 7);
        assert_eq!(scheduler::pending_exit_count(), 0);
    }

    #[test]
    fn delete_thread_on_faulted_succeeds() {
        // Direct delete of a Faulted thread (the supervisor reap path):
        // the facade mirrors production's pass-through arm — no queue
        // removal needed, slot teardown proceeds.
        let _g = TEST_LOCK.lock().unwrap();
        install_threads();
        set_current_thread(0);
        set_thread_state(1, ThreadState::Faulted);

        assert_eq!(scheduler::delete_thread(1), Ok(()));
    }
}
