//! FASE 19.16b / NEW-2 (§19.C2) — `destroy_vspace` must never PMM-free a
//! cap-owned leaf, and `delete_thread` must not re-free a provisioned
//! stack whose VSpace already died.
//!
//! Production `destroy_vspace` (real page-table derefs) is not compiled
//! on host — the harness's `mm::vmm` model mirrors the leaf rule
//! verbatim (`cap_owns_phys` is REAL production code, compiled here).
//! Software-model evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::{PhysAddr, VirtAddr};
    use crate::mm::pmm::PMM;
    use crate::mm::vmm::{self, PageTableManager};
    use crate::sched::scheduler;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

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

    /// Root CNode (radix 6) with its self-cap at slot 0.
    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        scheduler::reset_pending_exits();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        vmm::reset_vspaces();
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

    /// NEW-2 primary: a delegated Frame mapped into a VSpace that dies
    /// while the Frame still lives (surviving foreign cap) must NOT be
    /// PMM-freed by `destroy_vspace` — the cap owner manages the page.
    /// Mutation criterion: remove the `cap_owns_phys` leaf check — F's
    /// phys appears in the free log and the parent's later range free
    /// double-frees it.
    #[test]
    fn delegated_frame_mapped_into_a_dying_vspace_is_not_pmm_freed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        // U: PMM-owned untyped at 0xA0_0000; F: a Frame carved from it.
        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 20, 5);
        let ut_handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle),
            )
            .expect("untyped cap");
        let frame_cap = space
            .retype_into_slot(
                crate::cnode_h(&*space, root),
                ut_handle,
                CapRights::ALL,
                2,
                CapType::Frame,
                12,
                1,
                space.test_untyped_cap_edge(ut_handle.id))
            .expect("retype frame");
        let frame_id = frame_cap.object_ref;
        let frame_phys = space
            .frame_object(frame_id)
            .expect("frame object")
            .phys_base();
        assert_eq!(frame_phys, PhysAddr::new(0xA0_0000));

        // A second CSpace keeps an independent cap to F (survives the
        // mapper's death — `test_insert_cap` gives it its own edge).
        let root2 = space.test_create_cnode(6).expect("second root");
        space
            .test_insert_cap(
                root2,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root2),
            )
            .expect("root2 self cap");
        space
            .test_insert_cap(
                root2,
                1,
                Capability::for_object(
                    CapType::Frame,
                    CapRights::ALL,
                    ObjectHandle {
                        id: frame_id,
                        generation: frame_cap.object_gen,
                    },
                ),
            )
            .expect("independent frame cap in root2");

        // The mapper's VSpace V: registered, with F mapped at `va`.
        let vspace = PhysAddr::new(0x0300_0000);
        let va = VirtAddr::new(0x0000_0040_0000);
        vmm::register_vspace(vspace, crate::cnode_h(&*space, root));
        let mut pt = PageTableManager::new_for_process(vspace);
        pt.seed_page(va, frame_phys);

        // The mapper exits: its frame cap dies, F survives via root2.
        space
            .revoke_cap_in_slot(root, 2)
            .expect("revoke the mapper's frame cap");
        assert!(
            space.frame_object(frame_id).is_some(),
            "F survives — referenced by root2's cap"
        );

        // Destroy the dying VSpace — cap-owned leaves are never freed.
        let _ = PMM.lock().take_free_log();
        vmm::destroy_vspace(vspace, vmm::vspace_generation_of(vspace), &space).expect("destroy_vspace");
        let log = PMM.lock().take_free_log();
        assert!(
            !log.iter().any(|(addr, _, _)| *addr == frame_phys),
            "NEW-2: a cap-owned leaf must never reach the PMM — got {log:?}"
        );
        assert!(
            !vmm::vspace_is_registered(vspace),
            "the vspace record is released"
        );

        // The surviving owner revokes: F frees once (recorded unmap is a
        // dead-vspace drop, no PMM), then U's whole range frees once —
        // no order-0 alias of frame_phys anywhere.
        space
            .revoke_cap_in_slot(root2, 1)
            .expect("revoke the surviving frame cap");
        assert!(space.frame_object(frame_id).is_none(), "F freed");
        space.destroy_cspace(root).expect("destroy root");
        let log = PMM.lock().take_free_log();
        let ut_base = PhysAddr::new(0xA0_0000);
        assert_eq!(
            log.iter()
                .filter(|(addr, _, _)| *addr == ut_base)
                .count(),
            1,
            "U's range returns exactly once — {log:?}"
        );
        assert!(
            !log.iter()
                .any(|(addr, order, _)| *addr == frame_phys && *order == 0),
            "frame_phys was never order-0 freed — {log:?}"
        );
    }

    /// NEW-2 secondary (same root): a provisioned user stack is a present
    /// leaf — `destroy_vspace` frees it once, and `delete_thread` must
    /// NOT walk freed tables or free the page again.
    /// Mutation criterion: remove the vspace-dead skip in delete_thread
    /// → the stack phys appears twice in the free log.
    #[test]
    fn provisioned_stack_freed_exactly_once() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (space, _root) = fresh_space();

        let vspace = PhysAddr::new(0x0301_0000);
        let stack_phys = PhysAddr::new(0x0088_8000);
        let stack_va = 0x0000_7F00_0000u64;
        vmm::register_vspace(vspace, crate::cap::capability::ObjectHandle::NONE);
        let mut pt = PageTableManager::new_for_process(vspace);
        pt.seed_page(VirtAddr::new(stack_va), stack_phys);

        // A thread with a provisioned stack in that VSpace.
        *scheduler::THREADS[5].lock() = Some(scheduler::ThreadEntry {
            tcb: {
                let mut t = scheduler::TestTcb::new();
                t.state = crate::sched::tcb::ThreadState::Inactive;
                t.vspace_root = vspace;
                t.provisioned_user_stack = Some(stack_phys);
                t.provisioned_user_stack_va = stack_va;
                t
            },
        });

        // Reaper order: destroy_vspace frees every non-cap leaf (the
        // stack included), then delete_thread runs — and must skip.
        let _ = PMM.lock().take_free_log();
        vmm::destroy_vspace(vspace, vmm::vspace_generation_of(vspace), &space).expect("destroy_vspace");
        scheduler::delete_thread(5, None).expect("delete_thread");
        let stack_frees = PMM
            .lock()
            .take_free_log()
            .iter()
            .filter(|(addr, _, _)| *addr == stack_phys)
            .count();
        assert_eq!(stack_frees, 1, "the stack page frees exactly once");

        // Complement — lone-thread kill with a LIVE vspace: delete_thread
        // unmaps and frees the stack itself, exactly once.
        let vspace2 = PhysAddr::new(0x0302_0000);
        let stack2_phys = PhysAddr::new(0x0089_0000);
        let stack2_va = 0x0000_7F10_0000u64;
        vmm::register_vspace(vspace2, crate::cap::capability::ObjectHandle::NONE);
        PageTableManager::new_for_process(vspace2)
            .seed_page(VirtAddr::new(stack2_va), stack2_phys);
        *scheduler::THREADS[6].lock() = Some(scheduler::ThreadEntry {
            tcb: {
                let mut t = scheduler::TestTcb::new();
                t.state = crate::sched::tcb::ThreadState::Inactive;
                t.vspace_root = vspace2;
                t.provisioned_user_stack = Some(stack2_phys);
                t.provisioned_user_stack_va = stack2_va;
                t
            },
        });
        let _ = PMM.lock().take_free_log();
        scheduler::delete_thread(6, None).expect("lone-thread delete");
        let log = PMM.lock().take_free_log();
        assert_eq!(
            log.iter()
                .filter(|(addr, _, _)| *addr == stack2_phys)
                .count(),
            1,
            "live-vspace path frees the stack once — {log:?}"
        );
        assert!(
            PageTableManager::new_for_process(vspace2)
                .translate(VirtAddr::new(stack2_va))
                .is_none(),
            "the live-vspace path unmaps the stack VA"
        );
    }

    #[test]
    fn thread_creation_admission_serializes_with_teardown() {
        let vmm = crate::source_pins::read_anchor("kernel/src/mm/vmm.rs");
        let start = vmm.find("pub fn vspace_thread_admission_begin(").unwrap();
        let end = start + vmm[start..].find("\n}").unwrap();
        let begin = &vmm[start..end];
        let edit = begin.find("PAGE_TABLE_EDIT_LOCK.lock()").unwrap();
        let live = begin.find("match vspace_registration_state(root)").unwrap();
        let mark = begin.find("mark_vspace_bind_pending(root)").unwrap();
        assert!(edit < live && live < mark);
        assert!(begin.contains("VSpaceRegistration::Destroyed => return false"));
        assert!(begin.contains("NeverRegistered if root == kernel_root_pml4()"));

        let destroy = vmm.find("pub fn destroy_vspace(").unwrap();
        let body = &vmm[destroy..];
        assert!(body.find("if vspace_bind_is_pending(root)").unwrap()
            < body.find("note_vspace_destroyed(").unwrap());

        let sched = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
        let create = sched.find("pub fn create_user_thread(").unwrap();
        let end = create + sched[create..].find("/// G-19-1").unwrap();
        let body = &sched[create..end];
        let admission = body.find("vspace_thread_admission_begin(vspace)").unwrap();
        let publish = body.find("*THREADS[idx].lock() = Some(ThreadEntry").unwrap();
        assert!(admission < publish);
        assert!(body[publish..].contains("vspace_thread_admission_end(vspace)"));
    }

    /// NEW-2 source gate: `destroy_vspace` skips capability-owned leaves
    /// and locks PMM only for individual frees. `delete_thread` skips a
    /// destroyed VSpace and retains stacks when lifecycle or shootdown
    /// completion is unproven.
    /// Mutation criterion: drop the production check/skip → the source
    /// assertions fail even though the model tests still pass.
    #[test]
    fn new2_production_wiring_is_pinned_by_source() {
        let vmm_src = crate::source_pins::read_anchor("kernel/src/mm/vmm.rs");
        let dv = vmm_src.find("pub fn destroy_vspace").expect("destroy_vspace");
        // Re-aim (a-mm-corr): the F-MM-1-9 entry gate + the atomic
        // live-set consult grew the body ahead of the leaf free —
        // widen the window so it still covers it.
        let window = &vmm_src[dv..(dv + 14000).min(vmm_src.len())];
        let leaf = window
            .find("let leaf_phys = PhysAddr::new(leaf & PTE_ADDR_MASK);")
            .expect("4 KiB leaf");
        let leaf_window = &window[leaf..];
        let check = leaf_window
            .find("cap_space.cap_owns_phys(leaf_phys)")
            .expect("cap-owned leaf check");
        let leaf_free = leaf_window
            .find("pmm.lock().free(leaf_phys, 0)")
            .expect("4 KiB leaf free");
        assert!(
            check < leaf_free,
            "cap-owned 4 KiB leaves are not freed by destroy_vspace"
        );
        assert!(window.contains("let pmm = &PMM;"), "PMM is locked per free");
        assert!(
            !window.contains("let mut pmm = PMM.lock();"),
            "PMM must not be held across the walk (CAP_SPACE → PMM order)"
        );

        let sched_src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
        let inner = sched_src
            .find("fn delete_thread_impl_inner(")
            .expect("delete_thread_impl_inner");
        let end = sched_src[inner..]
            .find("\npub fn fastpath_switch(")
            .map(|n| inner + n)
            .expect("end of delete_thread_impl_inner");
        let window = &sched_src[inner..end];
        // C2-N1 classifies the exact VSpace incarnation before dispatch.
        let dead_check = window
            .find("vspace_registration_state_at(vspace_root, vspace_gen)")
            .expect("generation-exact C2-N1 registration check");
        let dispatch = window
            .find("match registration {")
            .expect("VSpace registration dispatch");
        let destroyed = dispatch
            + window[dispatch..]
                .find("VSpaceRegistration::Destroyed")
                .expect("destroyed VSpace arm");
        let never_registered = destroyed
            + window[destroyed..]
                .find("VSpaceRegistration::NeverRegistered")
                .expect("unproven VSpace arm");
        let registered = never_registered
            + window[never_registered..]
                .find("VSpaceRegistration::Registered")
                .expect("live VSpace arm");
        let stack_free = window.find("free(stack_phys, 0)").expect("stack free");
        assert!(
            dead_check < dispatch
                && dispatch < destroyed
                && destroyed < never_registered
                && never_registered < registered
                && registered < stack_free,
            "delete_thread only reclaims a stack for a live VSpace"
        );
        let non_live_arms = &window[destroyed..registered];
        assert!(
            non_live_arms.contains("reclaim DEFERRED")
                && !non_live_arms.contains("unmap_page(")
                && !non_live_arms.contains("free(stack_phys"),
            "dead or unproven VSpaces are skipped without walking or freeing the stack"
        );

        let shootdown_failure = window
            .find("Err(crate::mm::vmm::UnmapError::ShootdownFailed")
            .expect("stack unmap shootdown failure arm");
        let shootdown_retry = shootdown_failure
            + window[shootdown_failure..]
                .find("PageTableManager::retry_vspace_shootdown")
                .expect("stack shootdown retry");
        let retained = shootdown_retry
            + window[shootdown_retry..stack_free]
                .find("stack frame NOT reclaimed")
                .expect("failed shootdown retains the stack frame");
        assert!(
            shootdown_failure < shootdown_retry
                && shootdown_retry < retained
                && retained < stack_free,
            "an unproven shootdown retains the stack instead of returning it to PMM"
        );
    }
}
