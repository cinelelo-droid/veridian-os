//! LANE-11 — exec-loader teardown: host tests for the TCB-binding
//! release path that makes exec bank windows reusable.
//!
//! Pinned contracts:
//! 1. `unbind_tcbs_of_thread` releases every TCB-object binding naming
//!    the deleted thread index — the only release point for a
//!    scheduler-managed TCB object, required because `alloc_slot`
//!    recycles scheduler indices and `SYS_TCB_CREATE` refuses a bound
//!    object.
//! 2. Bindings to OTHER thread indices are untouched — a supervisor
//!    holding TCB caps for several live children must never lose the
//!    still-live ones.
//! 3. The sweep is idempotent — a second call finds nothing to release.
//! 4. The pure exec-side bank model (`execproto::ExecBankTable`) is
//!    exercised in `init/tests/exec-loader-host`; here the kernel half.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::{CAP_SPACE, CapabilitySpace};
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    /// Fake a Usable boot region covering the test untyped bases (the
    /// retype path consults `is_address_in_usable_ram`).
    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xB0_0000,
            size: 0x40_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    /// Install a fresh root CNode + one TCB object in the global space,
    /// optionally bound to `bound_idx`. `ut_slot` picks the root slot
    /// receiving the untyped cap so several TCBs can coexist in one
    /// root. Returns (tcb cap, tcb object id).
    fn fresh_bound_tcb(
        root: u64,
        ut_slot: usize,
        slot: usize,
        bound_idx: Option<usize>,
    ) -> (Capability, u64) {
        setup_usable_ram();
        let ut_id = {
            let mut space = CAP_SPACE.lock();
            let ut = UntypedMemory::new_owned(PhysAddr::new(0xB0_0000), 20, 5);
            let handle = space.alloc_untyped(ut).expect("alloc untyped");
            space
                .test_insert_cap(
                    root,
                    ut_slot,
                    Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
                )
                .expect("untyped cap");
            handle.id
        };
        let tcb_cap = CAP_SPACE
            .lock()
            .retype_into_slot(root, ut_id, CapRights::ALL, slot as u64, CapType::Tcb, 11, 1)
            .expect("tcb retype");
        let tcb_id = tcb_cap.object_ref;
        if let Some(idx) = bound_idx {
            crate::cap::space::with_tcb_object_mut(&tcb_cap, |o| o.bind_thread(idx))
                .expect("bind tcb object");
        }
        (tcb_cap, tcb_id)
    }

    /// The facade `THREADS` table is shared across every host suite —
    /// an earlier test may leave a resident TestTcb at an index this
    /// suite wants dead. `free_slot` makes the "dead index" state
    /// explicit (the `*thread = None` a real delete performs); the
    /// L13-5 generation probe must find the slot empty to release.
    fn free_slot(idx: usize) {
        let _ = crate::sched::scheduler::THREADS[idx].lock().take();
    }

    /// A reset global space holding one fresh root CNode — the unbind
    /// sweep walks the whole TCB registry, so every test starts from an
    /// empty space to keep its release counts authoritative.
    fn fresh_root() -> u64 {
        crate::cap::cdt::CDT.lock().init(2048);
        crate::mm::pmm::PMM.lock().reset();
        let mut space = CAP_SPACE.lock();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        *space = EMPTY;
        space.test_create_cnode(6).expect("root CNode")
    }

    #[test]
    fn unbind_tcbs_of_thread_releases_the_dead_binding() {
        let _g = TEST_LOCK.lock().unwrap();
        free_slot(7);
        let root = fresh_root();
        let (_cap, tcb_id) = fresh_bound_tcb(root, 10, 40, Some(7));

        assert_eq!(
            CAP_SPACE
                .lock()
                .unbind_tcbs_of_thread(7),
            1,
            "one binding naming idx 7 released"
        );
        assert_eq!(
            CAP_SPACE.lock().tcb(tcb_id).and_then(|o| o.bound_thread_idx()),
            None,
            "tcb object is unbound and re-bindable"
        );
    }

    #[test]
    fn unbind_tcbs_of_thread_leaves_foreign_bindings_alone() {
        let _g = TEST_LOCK.lock().unwrap();
        // A live foreign thread: the binding must survive the sweep —
        // a supervisor holding TCB caps for several live children must
        // never lose the still-live ones when one dies. (The facade's
        // TestTcb generation is 0, so a resident TestTcb reads as a
        // live (idx, 0) pair to the L13-5 probe.)
        {
            use crate::sched::scheduler::{ThreadEntry, TestTcb, THREADS};
            *THREADS[6].lock() = Some(ThreadEntry {
                tcb: TestTcb::new(),
            });
        }
        free_slot(7);
        let root = fresh_root();
        let (_cap_dead, _dead_id) = fresh_bound_tcb(root, 10, 41, Some(7));
        let (_cap_live, live_id) = fresh_bound_tcb(root, 11, 42, Some(6));

        let released = CAP_SPACE.lock().unbind_tcbs_of_thread(7);
        assert_eq!(released, 1, "only the dead idx-7 binding is released");
        assert_eq!(
            CAP_SPACE.lock().tcb(live_id).and_then(|o| o.bound_thread_idx()),
            Some(6),
            "the LIVE idx-6 binding survives untouched"
        );
        // L13-5 exactness: the surviving pair still resolves live —
        // it only stays while idx 6 hosts the generation stamped at
        // bind time.
        assert_eq!(
            CAP_SPACE
                .lock()
                .tcb(live_id)
                .and_then(|o| o.bound_thread().map(|(i, _)| i)),
            Some(6),
            "the surviving pair still names the live thread"
        );
        let _ = crate::sched::scheduler::THREADS[6].lock().take();
    }

    #[test]
    fn unbind_tcbs_of_thread_is_idempotent() {
        let _g = TEST_LOCK.lock().unwrap();
        free_slot(11);
        let root = fresh_root();
        let (_cap, _id) = fresh_bound_tcb(root, 10, 43, Some(11));

        assert_eq!(CAP_SPACE.lock().unbind_tcbs_of_thread(11), 1);
        assert_eq!(
            CAP_SPACE.lock().unbind_tcbs_of_thread(11),
            0,
            "second sweep is a no-op"
        );
        // A never-bound index also releases nothing.
        assert_eq!(CAP_SPACE.lock().unbind_tcbs_of_thread(99), 0);
    }

    #[test]
    fn delete_thread_releases_the_binding_end_to_end() {
        // The production ordering contract on the host facade: the
        // supervisor retains the TCB cap, the child dies, and
        // `delete_thread` itself releases the binding — the next
        // `SYS_TCB_CREATE` on the same cap may then bind a fresh
        // generation (the exec bank window reuse path).
        let _g = TEST_LOCK.lock().unwrap();
        {
            use crate::sched::scheduler::{ThreadEntry, TestTcb, THREADS};
            *THREADS[5].lock() = Some(ThreadEntry {
                tcb: TestTcb::new(),
            });
        }
        let root = fresh_root();
        let (_cap, tcb_id) = fresh_bound_tcb(root, 10, 40, Some(5));

        crate::sched::scheduler::delete_thread(5).expect("delete idx 5");
        assert_eq!(
            CAP_SPACE.lock().tcb(tcb_id).and_then(|o| o.bound_thread_idx()),
            None,
            "delete_thread released the binding for the freed index"
        );
    }

    #[test]
    fn unbind_then_rebind_round_trip() {
        // The exec reuse contract end to end: after the dead child's
        // binding is released, the retained TCB object binds a fresh
        // scheduler index — what `SYS_TCB_CREATE` does on respawn.
        let _g = TEST_LOCK.lock().unwrap();
        free_slot(7);
        let root = fresh_root();
        let (cap, tcb_id) = fresh_bound_tcb(root, 10, 44, Some(7));

        CAP_SPACE.lock().unbind_tcbs_of_thread(7);
        crate::cap::space::with_tcb_object_mut(&cap, |o| o.bind_thread(12))
            .expect("rebind after unbind");
        assert_eq!(
            CAP_SPACE.lock().tcb(tcb_id).and_then(|o| o.bound_thread_idx()),
            Some(12),
            "the same TCB object hosts the next generation's binding"
        );
    }
}
