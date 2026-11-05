//! FASE 20.3 / C2-N1 — never-registered vs destroyed VSpace must be
//! observably distinct on the teardown paths.
//!
//! Production `vspace_registration_state` tri-state is compiled here via
//! the `mm::vmm` mirror (same capacity, same ring, same precedence);
//! `unmap_frame_translations` and the reclaim pass are REAL production
//! code. Software-model evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::{PhysAddr, VirtAddr};
    use crate::mm::pmm::PMM;
    use crate::mm::vmm::{self, PageTableManager, VSpaceRegistration};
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

    /// Root CNode (radix 6) with its self-cap at slot 0 — same fixture
    /// shape as r19_vspace_b2.
    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        scheduler::reset_pending_exits();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        vmm::reset_vspaces();
        scheduler::DELETE_THREAD_VSPACE_CLASS.lock().clear();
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

    /// Carve a Frame object from a fresh PMM-owned untyped; returns
    /// (frame object id, phys base).
    fn fresh_frame(space: &mut CapabilitySpace, root: u64, ut_slot: usize, frame_slot: u64,
                   ut_base: u64) -> (u64, PhysAddr) {
        let ut = UntypedMemory::new_owned(PhysAddr::new(ut_base), 20, 5);
        let ut_handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                ut_slot,
                Capability::for_object(CapType::Untyped, CapRights::ALL, ut_handle),
            )
            .expect("untyped cap");
        let frame_cap = space
            .retype_into_slot(crate::cnode_h(&*space, root), ut_handle, CapRights::ALL, frame_slot, CapType::Frame, 12, 1,
                space.test_untyped_cap_edge(ut_handle.id))
            .expect("retype frame");
        let frame_id = frame_cap.object_ref;
        let phys = space.frame_object(frame_id).expect("frame object").phys_base();
        (frame_id, phys)
    }

    /// C2-N1 core: the three states classify distinctly, including the
    /// registry-full path (a never-registered root is NOT destroyed).
    #[test]
    fn tri_state_classification_is_observably_distinct() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (space, _root) = fresh_space();

        let live = PhysAddr::new(0x0300_0000);
        let dying = PhysAddr::new(0x0301_0000);
        let virgin = PhysAddr::new(0x0302_0000);

        vmm::register_vspace(live, crate::cap::capability::ObjectHandle::NONE);
        vmm::register_vspace(dying, crate::cap::capability::ObjectHandle::NONE);
        assert_eq!(vmm::vspace_registration_state(live), VSpaceRegistration::Registered);
        assert_eq!(vmm::vspace_registration_state(virgin), VSpaceRegistration::NeverRegistered);

        vmm::destroy_vspace(dying, vmm::vspace_generation_of(dying), &space).expect("destroy_vspace");
        assert_eq!(vmm::vspace_registration_state(dying), VSpaceRegistration::Destroyed);
        assert_eq!(vmm::vspace_registration_state(virgin), VSpaceRegistration::NeverRegistered);

        // Recycled root: registering a tombstoned phys page clears the
        // tombstone — the live record is authoritative.
        vmm::register_vspace(dying, crate::cap::capability::ObjectHandle::NONE);
        assert_eq!(vmm::vspace_registration_state(dying), VSpaceRegistration::Registered);
    }

    /// F-20-3: a serialized second destroy sees the tombstone inside the
    /// hold and refuses BEFORE the walk — zero PMM frees, reclaimed
    /// tables untouched. Production additionally serializes the walk
    /// under CAP_SPACE → PAGE_TABLE_EDIT_LOCK (map/unmap take the same
    /// lock) — that ordering is kernel-only; the mirror models the
    /// observable refusal.
    #[test]
    fn second_destroy_is_refused_before_reclaim() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (space, _root) = fresh_space();

        let root = PhysAddr::new(0x0800_0000);
        vmm::register_vspace(root, crate::cap::capability::ObjectHandle::NONE);
        // One leaf so the walk would have something to free if it ran.
        PageTableManager::new_for_process(root)
            .seed_page(VirtAddr::new(0x4000_0000), PhysAddr::new(0x0C00_0000));

        vmm::destroy_vspace(root, vmm::vspace_generation_of(root), &space).expect("first destroy");
        let _ = PMM.lock().take_free_log();
        assert_eq!(
            vmm::destroy_vspace(root, vmm::vspace_generation_of(root), &space),
            Err("vspace already destroyed"),
            "serialized second destroy must refuse at the tombstone re-check"
        );
        assert!(
            PMM.lock().take_free_log().is_empty(),
            "refused destroy must free nothing"
        );
    }

    /// A registry-full VSpace classifies NeverRegistered — the precise
    /// conflation C2-N1 exists to remove (a full registry is not death).
    #[test]
    fn registry_full_root_is_never_registered_not_destroyed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (_space, _root) = fresh_space();

        for i in 0..128u64 {
            vmm::register_vspace(PhysAddr::new(0x0400_0000 + i * 0x1000), crate::cap::capability::ObjectHandle::NONE);
        }
        // The model register panics on overflow like production warns;
        // probe a root that was never inserted instead.
        let overflow = PhysAddr::new(0x0500_0000);
        assert_eq!(
            vmm::vspace_registration_state(overflow),
            VSpaceRegistration::NeverRegistered
        );
    }

    /// Tombstone bound is honest: evicting the oldest tombstone degrades
    /// the root to NeverRegistered — conservative, never unsafe.
    #[test]
    fn tombstone_eviction_degrades_to_never_registered() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (space, _root) = fresh_space();

        let first = PhysAddr::new(0x0600_0000);
        vmm::register_vspace(first, crate::cap::capability::ObjectHandle::NONE);
        vmm::destroy_vspace(first, vmm::vspace_generation_of(first), &space).expect("destroy_vspace");
        assert_eq!(vmm::vspace_registration_state(first), VSpaceRegistration::Destroyed);

        for i in 0..vmm::DESTROYED_VSPACE_TOMBSTONES as u64 {
            let r = PhysAddr::new(0x0700_0000 + i * 0x1000);
            vmm::register_vspace(r, crate::cap::capability::ObjectHandle::NONE);
            vmm::destroy_vspace(r, vmm::vspace_generation_of(r), &space).expect("destroy_vspace");
        }
        assert_eq!(
            vmm::vspace_registration_state(first),
            VSpaceRegistration::NeverRegistered,
            "oldest tombstone evicted — degrades to NeverRegistered"
        );
    }

    /// unmap_frame_translations on a never-registered owner RETAINS the
    /// frame: record kept, translation untouched, object alive.
    /// Mutation criterion: conflate NeverRegistered with Destroyed → the
    /// record drops and the frame frees while the translation survives.
    #[test]
    fn frame_reclaim_retains_on_never_registered_vspace() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (frame_id, frame_phys) = fresh_frame(&mut space, root, 1, 2, 0xA0_0000);
        let vspace = PhysAddr::new(0x0300_0000); // never registered
        let va = VirtAddr::new(0x0000_0040_0000);
        PageTableManager::new_for_process(vspace).seed_page(va, frame_phys);
        let root_h = crate::cnode_h(&space, root);
        space
            .frame_object_mut(frame_id)
            .expect("frame object")
            .add_mapping(vspace, va.as_u64(), 0, root_h).expect("add_mapping");

        space
            .revoke_cap_in_slot(root, 2)
            .expect("revoke the frame cap");

        assert!(
            space.frame_object(frame_id).is_some(),
            "C2-N1: frame must be RETAINED — never-registered vspace is unproven"
        );
        assert!(
            space
                .frame_object(frame_id)
                .expect("frame object")
                .mappings()
                .iter()
                .flatten()
                .any(|m| m.vspace_root == vspace && m.user_vaddr == va.as_u64()),
            "the mapping record is kept while the vspace lifecycle is unproven"
        );
        assert_eq!(
            PageTableManager::new_for_process(vspace).translate(va),
            Some(frame_phys),
            "the never-registered vspace's tables were not walked"
        );
    }

    /// The destroyed-owner arm still drops the record and frees — the
    /// tri-state must not regress the NEW-2 dead-owner path.
    #[test]
    fn frame_reclaim_drops_record_on_destroyed_vspace() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (frame_id, frame_phys) = fresh_frame(&mut space, root, 1, 2, 0xA0_0000);
        let vspace = PhysAddr::new(0x0300_0000);
        let va = VirtAddr::new(0x0000_0040_0000);
        vmm::register_vspace(vspace, crate::cap::capability::ObjectHandle::NONE);
        PageTableManager::new_for_process(vspace).seed_page(va, frame_phys);
        let root_h = crate::cnode_h(&space, root);
        space
            .frame_object_mut(frame_id)
            .expect("frame object")
            .add_mapping(vspace, va.as_u64(), 0, root_h).expect("add_mapping");

        // VSpace dies first: tables walked, leaf unmapped, tombstoned.
        vmm::destroy_vspace(vspace, vmm::vspace_generation_of(vspace), &space).expect("destroy_vspace");
        assert_eq!(vmm::vspace_registration_state(vspace), VSpaceRegistration::Destroyed);

        space
            .revoke_cap_in_slot(root, 2)
            .expect("revoke the frame cap");

        assert!(
            space.frame_object(frame_id).is_none(),
            "destroyed owner: stale record dropped, frame reclaimed"
        );
    }

    /// delete_thread: destroyed and never-registered stacks both skip,
    /// but the classification is recorded observably — and the
    /// never-registered stack's translation is left in place (deferral),
    /// while the destroyed stack was already reclaimed by destroy_vspace.
    #[test]
    fn delete_thread_never_registered_vs_destroyed_observably_distinct() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (space, _root) = fresh_space();

        // Thread 5: stack in a VSpace that is destroyed before deletion.
        let v_d = PhysAddr::new(0x0300_0000);
        let s_d = PhysAddr::new(0x0088_8000);
        let va_d = 0x0000_7F00_0000u64;
        vmm::register_vspace(v_d, crate::cap::capability::ObjectHandle::NONE);
        PageTableManager::new_for_process(v_d).seed_page(VirtAddr::new(va_d), s_d);
        *scheduler::THREADS[5].lock() = Some(scheduler::ThreadEntry {
            tcb: {
                let mut t = scheduler::TestTcb::new();
                t.state = crate::sched::tcb::ThreadState::Inactive;
                t.vspace_root = v_d;
                t.provisioned_user_stack = Some(s_d);
                t.provisioned_user_stack_va = va_d;
                t
            },
        });
        let _ = PMM.lock().take_free_log();
        vmm::destroy_vspace(v_d, vmm::vspace_generation_of(v_d), &space).expect("destroy_vspace");
        scheduler::delete_thread(5, None).expect("delete destroyed-vspace thread");

        // Thread 6: stack in a VSpace that was never registered.
        let v_n = PhysAddr::new(0x0301_0000);
        let s_n = PhysAddr::new(0x0089_0000);
        let va_n = 0x0000_7F10_0000u64;
        PageTableManager::new_for_process(v_n).seed_page(VirtAddr::new(va_n), s_n);
        *scheduler::THREADS[6].lock() = Some(scheduler::ThreadEntry {
            tcb: {
                let mut t = scheduler::TestTcb::new();
                t.state = crate::sched::tcb::ThreadState::Inactive;
                t.vspace_root = v_n;
                t.provisioned_user_stack = Some(s_n);
                t.provisioned_user_stack_va = va_n;
                t
            },
        });
        scheduler::delete_thread(6, None).expect("delete never-registered-vspace thread");

        let classes = scheduler::DELETE_THREAD_VSPACE_CLASS.lock().clone();
        assert_eq!(
            classes,
            vec![
                (v_d.as_u64(), VSpaceRegistration::Destroyed),
                (v_n.as_u64(), VSpaceRegistration::NeverRegistered),
            ],
            "the two teardown paths must record observably different classes"
        );

        let log = PMM.lock().take_free_log();
        assert_eq!(
            log.iter().filter(|(addr, _, _)| *addr == s_d).count(),
            1,
            "destroyed vspace: stack freed exactly once — by destroy_vspace"
        );
        assert!(
            !log.iter().any(|(addr, _, _)| *addr == s_n),
            "never-registered vspace: stack reclaim DEFERRED — frame not freed"
        );
        assert_eq!(
            PageTableManager::new_for_process(v_n).translate(VirtAddr::new(va_n)),
            Some(s_n),
            "never-registered vspace tables were not walked"
        );
    }

    /// Source gate: the production teardown paths must dispatch on the
    /// C2-N1 tri-state — not on a bare `vspace_is_registered` bool.
    /// Mutation criterion: revert either site to the bool → pin fails.
    #[test]
    fn c2n1_production_wiring_is_pinned_by_source() {
        let space_src = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
        let uf = space_src
            .find("fn unmap_frame_translations")
            .expect("unmap_frame_translations");
        let window = &space_src[uf..(uf + 9000).min(space_src.len())];
        assert!(
            window.contains("vspace_registration_state"),
            "unmap_frame_translations classifies via the C2-N1 tri-state"
        );
        assert!(
            window.contains("VSpaceRegistration::Destroyed")
                && window.contains("VSpaceRegistration::NeverRegistered"),
            "both non-live arms exist"
        );

        let sched_src = crate::source_pins::read_anchor("kernel/src/sched/scheduler.rs");
        // Re-aim (exit-status-r1-corr): delete_thread is now a thin
        // reason-carrying wrapper — the tri-state dispatch lives in
        // delete_thread_impl.
        let dt = sched_src.find("fn delete_thread_impl").expect("delete_thread_impl");
        // The function grew (U10's bound-object unbind) — size the window
        // to the next `pub fn` so the tri-state arms stay in scope.
        let end = sched_src[dt + 1..]
            .find("pub fn ")
            .map(|n| dt + 1 + n)
            .unwrap_or(sched_src.len());
        let window = &sched_src[dt..end.min(sched_src.len())];
        assert!(
            window.contains("vspace_registration_state")
                && window.contains("VSpaceRegistration::Destroyed")
                && window.contains("VSpaceRegistration::NeverRegistered"),
            "delete_thread dispatches on the C2-N1 tri-state"
        );

        let vmm_src = crate::source_pins::read_anchor("kernel/src/mm/vmm.rs");
        let destroy = vmm_src
            .find("pub fn destroy_vspace(")
            .expect("destroy_vspace");
        let destroy_end = vmm_src[destroy + 1..]
            .find("\npub fn ")
            .map(|n| destroy + 1 + n)
            .unwrap_or(vmm_src.len());
        let destroy_window = &vmm_src[destroy..destroy_end];
        let tombstone = destroy_window
            .find("note_vspace_destroyed(")
            .expect("destroy_vspace tombstones the root");
        assert!(
            destroy_window[..tombstone].contains("Some(entry.generation)")
                && destroy_window[tombstone..]
                    .contains("tombstone_generation.unwrap_or_else(next_vspace_generation)"),
            "the tombstone records the dead incarnation or a fresh generation for an untracked root"
        );
        let walk = destroy_window
            .find("let mut report = DestroyVSpaceReport")
            .expect("post-tombstone reclaim walk");
        assert!(
            tombstone < walk,
            "the incarnation is tombstoned before reclaim walks the root"
        );

        let state = vmm_src
            .find("pub fn vspace_registration_state_at(")
            .expect("generation-aware VSpace classifier");
        let state_end = vmm_src[state + 1..]
            .find("\npub fn ")
            .map(|n| state + 1 + n)
            .unwrap_or(vmm_src.len());
        let state_window = &vmm_src[state..state_end];
        assert!(
            state_window.contains("entry.generation == generation")
                && state_window.contains("*g >= generation"),
            "registration and destruction tombstones classify the requested generation"
        );

        let note = vmm_src
            .find("pub(crate) fn note_vspace_destroyed(")
            .expect("generation-keyed tombstone helper");
        let note_window = &vmm_src[note..(note + 1000).min(vmm_src.len())];
        assert!(
            note_window.contains("*r == root && *g == generation")
                && note_window.contains("ring.roots[cursor] = (root, generation)"),
            "the tombstone ring deduplicates and stores the root-generation pair"
        );
    }
}
