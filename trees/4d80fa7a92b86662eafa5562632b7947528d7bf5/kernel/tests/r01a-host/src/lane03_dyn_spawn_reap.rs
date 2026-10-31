//! Lane-03 (proc-ipc) — dynamic-spawn kill/reap lifecycle pins.
//!
//! The spawn service (`init/src/main.rs` spawn-srv) kills a `run`-
//! spawned component with `SYS_TCB_DELETE` and then revokes the row's
//! cap roots. These tests pin the kernel-side contract that sequence
//! relies on, against the production `cap::space` code mounted in this
//! crate plus the host scheduler mirror:
//!
//! 1. `delete_thread` releases every dead TCB-object binding naming the
//!    deleted thread — generation-exactly, so a binding stamped for the
//!    old generation dies while a binding stamped for a recycled
//!    occupant survives (`unbind_tcb_objects_for_thread`).
//! 2. A deleted thread that was the last tenant of a registered VSpace
//!    leaves a `(idx, generation, vspace)` pending-exit record for the
//!    reaper — and a shared VSpace leaves none.
//! 3. Pending-exit records are generation-exact: releasing with a stale
//!    generation is a no-op; a recycled index's newer record survives.
//! 4. An unbound TCB object rebinds to the slot's next generation — the
//!    `SYS_TCB_CREATE` reuse the spawn service's `tcb_warm` path needs.
//!
//! Natural-exit arm (the component calls `SYS_PROCESS_EXIT` itself; no
//! `kill` is ever issued):
//! 5. The exit path's own pending-exit record must not be duplicated by
//!    the reaper-side `delete_thread` (`!pending_exit_names` guard) — a
//!    double record would wedge the table against a recycled slot.
//! 6. After the reaper's delete, the supervisor's retained TCB cap
//!    resolves a dead live-binding — the sweep's dead-probe verdict —
//!    while the object stays re-bindable for the row's next generation.
//!
//! 7. `SYS_PROCESS_EXIT` destroys the child CSpace through
//!    `destroy_cspace_self_exit`: a root CNode still named by the
//!    supervisor's mint-root cap is RETAINED (never a refusal) — the
//!    dying process cannot drop a cap it does not own, and the init-side
//!    revoke finishes the free. The strict destroy entry keeps refusing.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{self, CapabilitySpace, CAP_SPACE};
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::{pmm::PMM, vmm};
    use crate::sched::scheduler::{
        self, TestTcb, ThreadEntry, CURRENT_THREAD_IDX, MAX_THREADS, THREADS,
    };

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    /// Usable-RAM window the retype path requires
    /// (`is_address_in_usable_ram` consults BOOT_INFO).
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
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    /// Fresh GLOBAL CapabilitySpace with a single self-cap root; the TCB
    /// object must land in the global registry so the production
    /// `with_tcb_object_mut` / unbind sweep see it.
    fn fresh_global_root() -> u64 {
        CDT.lock().init(2048);
        PMM.lock().reset();
        let mut space = CAP_SPACE.lock();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        *space = EMPTY;
        let root = space.test_create_cnode(6).expect("root cnode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        drop(space);
        root
    }

    /// Clear the shared thread table + the current-runner marker.
    fn clear_threads() {
        for idx in 0..MAX_THREADS {
            *THREADS[idx].lock() = None;
        }
        *CURRENT_THREAD_IDX.lock() = None;
    }

    /// Install a thread occupant at `idx` stamped with `generation`,
    /// optionally naming `vspace`.
    fn install_thread(idx: usize, generation: u64, vspace: u64) {
        let mut tcb = TestTcb::new();
        tcb.generation = generation;
        tcb.vspace_root = PhysAddr::new(vspace);
        *THREADS[idx].lock() = Some(ThreadEntry { tcb });
    }

    /// Retype a TCB object out of a fresh untyped into `root:9` and bind
    /// it to scheduler slot `idx` (stamps the resident generation).
    /// Returns the full-rights TCB capability.
    fn install_bound_tcb(root: u64, idx: usize) -> Capability {
        setup_usable_ram();
        let ut_id = {
            let mut space = CAP_SPACE.lock();
            let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 20, 5);
            let handle = space.alloc_untyped(ut).expect("alloc untyped");
            space
                .test_insert_cap(
                    root,
                    3,
                    Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
                )
                .expect("untyped cap");
            handle.id
        };
        let cap = CAP_SPACE
            .lock()
            .retype_into_slot(root, ut_id, CapRights::ALL, 9, CapType::Tcb, 11, 1)
            .expect("tcb retype");
        space::with_tcb_object_mut(&cap, |o| o.bind_thread(idx))
            .expect("bind tcb object");
        cap
    }

    /// Bind-state probe for `cap`'s TCB object.
    fn tcb_binding(cap: &Capability) -> Option<(usize, u64)> {
        space::with_tcb_object_mut(cap, |o| o.bound_thread()).expect("tcb object")
    }

    #[test]
    fn delete_thread_unbinds_dead_generation_tcb_object() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fresh_global_root();
        clear_threads();
        scheduler::reset_pending_exits();
        install_thread(4, 9, 0);
        let cap = install_bound_tcb(root, 4);
        assert_eq!(tcb_binding(&cap), Some((4, 9)));

        scheduler::delete_thread(4).expect("delete_thread");
        assert_eq!(
            tcb_binding(&cap),
            None,
            "the dead generation's TCB binding must be released"
        );
        assert!(
            THREADS[4].lock().is_none(),
            "the scheduler slot is freed for recycling"
        );
    }

    #[test]
    fn unbind_sweep_is_generation_exact_on_recycled_slot() {
        // A stale (idx, old_gen) binding is tombstoned by the sweep even
        // after the slot hosts a new-generation occupant, while a binding
        // stamped for the NEW generation on the same index survives —
        // the alias case a naive idx-only sweep would kill.
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fresh_global_root();
        clear_threads();
        scheduler::reset_pending_exits();
        install_thread(4, 9, 0);
        let stale_cap = install_bound_tcb(root, 4);
        assert_eq!(tcb_binding(&stale_cap), Some((4, 9)));

        // Recycle the slot: gen-10 occupant + its own bound TCB object.
        install_thread(4, 10, 0);
        let ut_id2 = {
            let mut space = CAP_SPACE.lock();
            // Second untyped must sit INSIDE the usable window
            // (0xA0_0000..0xC0_0000) or retype_into_slot refuses it.
            let ut = UntypedMemory::new_owned(PhysAddr::new(0xA8_0000), 20, 5);
            let h = space.alloc_untyped(ut).expect("alloc untyped 2");
            space
                .test_insert_cap(
                    root,
                    4,
                    Capability::for_object(CapType::Untyped, CapRights::ALL, h),
                )
                .expect("untyped cap 2");
            h.id
        };
        let live_cap = CAP_SPACE
            .lock()
            .retype_into_slot(root, ut_id2, CapRights::ALL, 10, CapType::Tcb, 11, 1)
            .expect("second tcb retype");
        space::with_tcb_object_mut(&live_cap, |o| o.bind_thread(4)).expect("bind live");
        assert_eq!(tcb_binding(&live_cap), Some((4, 10)));

        // The sweep tombstones ONLY the dead generation's binding.
        space::unbind_tcb_objects_for_thread(4);
        assert_eq!(tcb_binding(&stale_cap), None, "stale-gen binding released");
        assert_eq!(
            tcb_binding(&live_cap),
            Some((4, 10)),
            "live occupant's binding survives the sweep"
        );
        clear_threads();
    }

    #[test]
    fn unbound_tcb_object_rebinds_for_next_generation() {
        // The spawn service's `tcb_warm` respawn path: after the kill
        // sweep the retained TCB object must accept a binding to the
        // recycled slot's new generation (SYS_TCB_CREATE's reuse arm).
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fresh_global_root();
        clear_threads();
        scheduler::reset_pending_exits();
        install_thread(4, 9, 0);
        let cap = install_bound_tcb(root, 4);
        scheduler::delete_thread(4).expect("delete");
        assert_eq!(tcb_binding(&cap), None);

        install_thread(4, 10, 0);
        space::with_tcb_object_mut(&cap, |o| o.bind_thread(4)).expect("rebind");
        assert_eq!(tcb_binding(&cap), Some((4, 10)));
        clear_threads();
    }

    #[test]
    fn delete_records_pending_exit_for_last_tenant_vspace() {
        // Kill-side reclamation: a deleted thread that was the last
        // tenant of a registered VSpace leaves a generation-stamped
        // pending-exit record for the reaper.
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _root = fresh_global_root();
        clear_threads();
        scheduler::reset_pending_exits();
        let vspace = PhysAddr::new(0x0600_0000);
        assert!(vmm::register_vspace(
            vspace,
            crate::cap::capability::OWNER_ROOT_NONE
        ));
        install_thread(4, 9, vspace.as_u64());

        scheduler::delete_thread(4).expect("delete");
        assert!(
            scheduler::pending_exit_names(vspace),
            "killed last tenant must record the doomed VSpace"
        );
        // Generation-exact: a wrong-generation release is a no-op.
        scheduler::release_pending_exit(4, 8);
        assert_eq!(scheduler::pending_exit_count(), 1);
        scheduler::release_pending_exit(4, 9);
        assert_eq!(scheduler::pending_exit_count(), 0);
        clear_threads();
    }

    #[test]
    fn delete_skips_pending_exit_when_vspace_shared() {
        // A second live tenant keeps the VSpace out of the reaper —
        // destroy while referenced would free a live address space.
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _root = fresh_global_root();
        clear_threads();
        scheduler::reset_pending_exits();
        let vspace = PhysAddr::new(0x0601_0000);
        assert!(vmm::register_vspace(
            vspace,
            crate::cap::capability::OWNER_ROOT_NONE
        ));
        install_thread(4, 9, vspace.as_u64());
        install_thread(5, 3, vspace.as_u64());

        scheduler::delete_thread(4).expect("delete");
        assert!(
            !scheduler::pending_exit_names(vspace),
            "shared VSpace must not be pending-exit recorded"
        );
        assert_eq!(scheduler::pending_exit_count(), 0);
        clear_threads();
    }

    #[test]
    fn delete_skips_pending_exit_for_unregistered_vspace() {
        // A VSpace the destroy path already owns (or a never-registered
        // root) must not consume a bounded reaper slot.
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _root = fresh_global_root();
        clear_threads();
        scheduler::reset_pending_exits();
        install_thread(4, 9, 0x7777_0000); // never registered

        scheduler::delete_thread(4).expect("delete");
        assert_eq!(scheduler::pending_exit_count(), 0);
        clear_threads();
    }

    #[test]
    fn pending_exit_release_is_generation_exact() {
        // Same index, two generations: releasing the older record must
        // leave the newer occupant's record intact (and vice versa).
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _root = fresh_global_root();
        clear_threads();
        scheduler::reset_pending_exits();

        assert!(scheduler::record_pending_exit(4, 9, PhysAddr::new(0xA000)));
        assert!(scheduler::record_pending_exit(4, 10, PhysAddr::new(0xB000)));
        assert_eq!(scheduler::pending_exit_count(), 2);
        scheduler::release_pending_exit(4, 9);
        assert_eq!(scheduler::pending_exit_count(), 1);
        assert!(
            scheduler::pending_exit_names(PhysAddr::new(0xB000)),
            "newer record survived the stale-generation release"
        );
        assert!(!scheduler::pending_exit_names(PhysAddr::new(0xA000)));
        clear_threads();
    }

    #[test]
    fn pending_exit_table_full_refuses() {
        // Bounded fail-closed: the 9th record refuses; both release
        // orders reopen capacity generation-exactly.
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _root = fresh_global_root();
        clear_threads();
        scheduler::reset_pending_exits();
        for i in 0..8usize {
            assert!(scheduler::record_pending_exit(
                4 + i,
                100 + i as u64,
                PhysAddr::new(0x7000_0000 + i as u64)
            ));
        }
        assert!(!scheduler::record_pending_exit(4, 200, PhysAddr::new(0x7000_0100)));
        scheduler::release_pending_exit(4, 100);
        assert!(scheduler::record_pending_exit(4, 200, PhysAddr::new(0x7000_0100)));
        clear_threads();
    }

    /// Natural-exit ordering pin: `SYS_PROCESS_EXIT` writes the
    /// pending-exit record BEFORE the thread dies, so when the reaper
    /// side runs `delete_thread`, the last-tenant block must NOT append
    /// a duplicate record — the `!pending_exit_names(vspace)` guard is
    /// what stands between a clean reaper slot and a stale (idx, gen)
    /// record that would wedge a recycled slot forever.
    #[test]
    fn exit_path_delete_does_not_double_record_pending_exit() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _root = fresh_global_root();
        clear_threads();
        scheduler::reset_pending_exits();
        let vspace = PhysAddr::new(0x0602_0000);
        assert!(vmm::register_vspace(
            vspace,
            crate::cap::capability::OWNER_ROOT_NONE
        ));
        install_thread(4, 9, vspace.as_u64());

        // The SYS_PROCESS_EXIT arm records the doomed VSpace first,
        // then the thread blocks Inactive; the reaper's trailing
        // delete_thread is the only deletion the row model sees.
        assert!(scheduler::record_pending_exit(4, 9, vspace));
        assert_eq!(scheduler::pending_exit_count(), 1);
        scheduler::delete_thread(4).expect("reaper-side delete");
        assert_eq!(
            scheduler::pending_exit_count(),
            1,
            "the exit path's own record must not be duplicated by delete"
        );
        scheduler::release_pending_exit(4, 9);
        assert_eq!(scheduler::pending_exit_count(), 0);
        clear_threads();
    }

    /// The observable contract init's spawn-srv sweep rides on: after a
    /// self-exited thread is reaped (record pending exit → delete_thread,
    /// exactly what `reap_exited_thread` does), the supervisor's retained
    /// TCB *cap* resolves a dead live-binding — `bound_thread_live_idx`
    /// returns None, which is what every `SYS_TCB_*` verb (the row's
    /// `tcb_set_priority` probe included) reduces to — while the TCB
    /// *object* survives, still re-bindable for the row's next generation.
    #[test]
    fn exit_reaped_thread_dead_to_supervisor_probe_but_rebindable() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = fresh_global_root();
        clear_threads();
        scheduler::reset_pending_exits();
        let vspace = PhysAddr::new(0x0603_0000);
        assert!(vmm::register_vspace(
            vspace,
            crate::cap::capability::OWNER_ROOT_NONE
        ));
        install_thread(4, 9, vspace.as_u64());
        let cap = install_bound_tcb(root, 4);
        assert_eq!(tcb_binding(&cap), Some((4, 9)));

        // Natural-exit sequence: the record exists (SYS_PROCESS_EXIT),
        // the reaper deletes — no SYS_TCB_DELETE from the supervisor.
        assert!(scheduler::record_pending_exit(4, 9, vspace));
        scheduler::delete_thread(4).expect("reaper delete");

        // The probe init's sweep performs: the dead generation's
        // binding is gone — dead means reap.
        let live = space::with_tcb_object_mut(&cap, |o| o.bound_thread_live_idx())
            .expect("tcb object present");
        assert_eq!(live, None, "dead thread must fail the binding probe");
        // Object retained (scheduler-managed): rebinds generation-exact.
        install_thread(4, 10, 0);
        space::with_tcb_object_mut(&cap, |o| o.bind_thread(4)).expect("rebind");
        assert_eq!(tcb_binding(&cap), Some((4, 10)));
        clear_threads();
    }

    /// LANE-03 self-exit teardown pin: the spawn service's mint-root cap
    /// (init slot 250+row*10) necessarily keeps the child's root CNode
<<<<<<< HEAD
    /// referenced — a cap the dying process cannot drop. The strict
    /// destroy entry still refuses on it (B-3 contract), while
    /// `destroy_cspace_self_exit` commits the teardown, counts the root
    /// retained, and leaves the object for the supervisor's later
    /// revoke — the `spawn_reap_row` cnode_revoke in init — to finish.
=======
    /// referenced — a cap the dying process cannot drop. Post-LANE-11,
    /// both destroy entries commit the teardown and count the root
    /// retained (refusing post-preflight stranded an immortal zombie);
    /// `destroy_cspace_self_exit` on the retained root is idempotent,
    /// and the object is left for the supervisor's later revoke — the
    /// `spawn_reap_row` cnode_revoke in init — to finish.
>>>>>>> fc3b4b3
    #[test]
    fn self_exit_destroy_retains_supervisor_referenced_root() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        CDT.lock().init(2048);
        let mut space = Box::new(CapabilitySpace::new());
        // Supervisor cspace (init stand-in) and the child's root CNode.
        let sup = space.test_create_cnode(6).expect("supervisor cnode");
        let child = space.test_create_cnode(6).expect("child cnode");
        space
            .test_insert_cap(
                sup,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, sup),
            )
            .expect("supervisor self cap");
        // The supervisor's mint root naming the child CSpace — this is
        // the external reference the strict destroy refuses on.
        space
            .test_insert_cap(
                sup,
                7,
                Capability::new(CapType::CNode, CapRights::ALL, child),
            )
            .expect("supervisor mint root to child");
        space
            .test_insert_cap(
                child,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, child),
            )
            .expect("child self cap");

<<<<<<< HEAD
        // Strict contract unchanged: a foreign-referenced root refuses.
        assert_eq!(
            space.destroy_cspace(child),
            Err("root CNode still referenced after teardown"),
            "strict destroy keeps refusing a supervisor-pinned root"
=======
        // LANE-11 contract: a foreign-referenced root is RETAINED, not
        // refused — post-preflight Err would strand an immortal zombie.
        // The strict and self-exit entries share that semantics.
        let strict_report = space
            .destroy_cspace(child)
            .expect("strict destroy retains a supervisor-pinned root");
        assert!(
            strict_report.retained >= 1,
            "strict destroy counts the retained root"
>>>>>>> fc3b4b3
        );
        // Refusal already tore down the tree contents but the child
        // root object survives (still referenced) — the self-exit entry
        // must commit anyway and count the root retained.
        let report = space
            .destroy_cspace_self_exit(child)
            .expect("self-exit destroy commits");
        assert!(
            space.cnode(child).is_some(),
            "referenced root CNode retained, not freed under the cap"
        );
        assert!(report.retained >= 1, "retained root is counted");

        // The supervisor's revoke (spawn_reap_row's cnode_revoke) drops
        // the last reference; the object is then reclaimable.
        space.cnode_mut(sup).unwrap().remove(7);
        let _ = space.orphan_sweep(usize::MAX);
        assert!(
            space.cnode(child).is_none(),
            "root frees once the supervisor cap is gone"
        );
    }
}
