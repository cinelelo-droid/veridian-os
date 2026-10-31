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

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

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
                root,
                ut_handle.id,
                CapRights::ALL,
                2,
                CapType::Frame,
                12,
                1,
            )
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
        // L13-6: generation-exact owner stamp for the mirror record.
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("live root handle");
        vmm::register_vspace(vspace, root_handle);
        let mut pt = PageTableManager::new_for_process(vspace);
        pt.map_page(va, frame_phys);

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
        vmm::destroy_vspace(vspace, &mut space);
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
        let (mut space, _root) = fresh_space();

        let vspace = PhysAddr::new(0x0301_0000);
        let stack_phys = PhysAddr::new(0x0088_8000);
        let stack_va = 0x0000_7F00_0000u64;
        vmm::register_vspace(vspace, crate::cap::capability::OWNER_ROOT_NONE);
        let mut pt = PageTableManager::new_for_process(vspace);
        pt.map_page(VirtAddr::new(stack_va), stack_phys);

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
        vmm::destroy_vspace(vspace, &mut space);
        scheduler::delete_thread(5).expect("delete_thread");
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
        vmm::register_vspace(vspace2, crate::cap::capability::OWNER_ROOT_NONE);
        PageTableManager::new_for_process(vspace2)
            .map_page(VirtAddr::new(stack2_va), stack2_phys);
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
        scheduler::delete_thread(6).expect("lone-thread delete");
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

    /// C2-N1 (elevated): a frame mapped into a LIVE-but-unregistered
    /// VSpace must be RETAINED, never freed under a still-live PTE —
    /// and once the owner genuinely dies, `destroy_vspace`'s record
    /// sweep retires the mapping record so the deferred free converges
    /// through the orphan drain.
    /// Mutation criterion: restore the dead-owner record drop in
    /// `unmap_frame_translations` → the revoke frees F while the
    /// untracked VSpace still translates it (the asserts below fail).
    #[test]
    fn unregistered_live_vspace_owner_retains_frame_until_swept() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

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
                root,
                ut_handle.id,
                CapRights::ALL,
                2,
                CapType::Frame,
                12,
                1,
            )
            .expect("retype frame");
        let frame_id = frame_cap.object_ref;
        let frame_phys = space
            .frame_object(frame_id)
            .expect("frame object")
            .phys_base();

        // The C2-N1 shape: a LIVE VSpace that never reached
        // CREATED_VSPACES (loader/component-built address spaces on the
        // pre-fix kernel). F is genuinely mapped into it.
        let vspace = PhysAddr::new(0x0303_0000);
        let va = VirtAddr::new(0x0000_0040_0000);
        assert!(!vmm::vspace_is_registered(vspace));
        PageTableManager::new_for_process(vspace).map_page(va, frame_phys);
        // L13-6: the mapping's mapper stamp is generation-exact.
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("live root handle");
        space
            .frame_object_mut(frame_id)
            .expect("frame object mut")
            .add_mapping(vspace, va.as_u64(), 0x1, root_handle);

        // Revoke the only frame cap: the mapping record's owner is
        // unregistered — unprovable — so the frame MUST be retained, not
        // freed under the live translation.
        space
            .revoke_cap_in_slot(root, 2)
            .expect("revoke frame cap");
        assert!(
            space.frame_object(frame_id).is_some(),
            "C2-N1: a frame mapped into an untracked VSpace is retained, \
             never freed under a live translation"
        );
        assert_eq!(
            PageTableManager::new_for_process(vspace).translate(va),
            Some(frame_phys),
            "the unregistered VSpace still translates the retained frame"
        );

        // The owner genuinely dies: `destroy_vspace` retires its mapping
        // records, then the orphan sweep's retry frees F exactly once.
        vmm::destroy_vspace(vspace, &mut space);
        assert!(
            PageTableManager::new_for_process(vspace)
                .translate(va)
                .is_none(),
            "the translation died with the tables"
        );
        let _ = space.orphan_sweep(usize::MAX);
        assert!(
            space.frame_object(frame_id).is_none(),
            "after the record sweep the deferred free converges"
        );
        space.destroy_cspace(root).expect("destroy root");
        let log = PMM.lock().take_free_log();
        assert_eq!(
            log.iter()
                .filter(|(addr, order, _)| *addr == PhysAddr::new(0xA0_0000) && *order == 5)
                .count(),
            1,
            "U's range returns exactly once — {log:?}"
        );
    }

    /// C2-N1 source gate: every production VSpace producer registers the
    /// address space, the syscall path rolls back instead of leaking an
    /// untracked VSpace, `destroy_vspace` sweeps stale frame-mapping
    /// records at teardown, and `unmap_frame_translations` retains —
    /// never silently drops — a record whose owner is unregistered.
    /// Mutation criterion: remove any producer's registration, the
    /// rollback, the sweep call, or restore the silent drop → the
    /// matching assert fails.
    #[test]
    fn c2n1_production_wiring_is_pinned_by_source() {
        let vmm_src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/mm/vmm.rs"
        ))
        .expect("read mm/vmm.rs");
        assert!(
            vmm_src.contains("pub fn register_vspace"),
            "vmm.rs must export register_vspace for non-syscall producers"
        );
        let dv = vmm_src.find("pub fn destroy_vspace").expect("destroy_vspace");
        let window = &vmm_src[dv..(dv + 12000).min(vmm_src.len())];
        assert!(
            window.contains("drop_dead_vspace_records"),
            "destroy_vspace must sweep stale frame-mapping records"
        );

        let loader_src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/loader/mod.rs"
        ))
        .expect("read loader/mod.rs");
        assert!(
            loader_src.contains("register_vspace(pml4_frame"),
            "init's VSpace must be registered at spawn"
        );

        let consumer_src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/component/consumer.rs"
        ))
        .expect("read component/consumer.rs");
        assert!(
            consumer_src.contains("register_vspace(vspace"),
            "component VSpaces must be registered at spawn"
        );

        let syscall_src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/syscall/mod.rs"
        ))
        .expect("read syscall/mod.rs");
        let create = syscall_src
            .find("SYS_VSPACE_CREATE =>")
            .expect("SYS_VSPACE_CREATE arm");
        let window = &syscall_src[create..(create + 2000).min(syscall_src.len())];
        assert!(
            window.contains("if !register_created_vspace"),
            "a full registry must roll the new VSpace back, not leak it untracked"
        );

        let space_src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/cap/space.rs"
        ))
        .expect("read cap/space.rs");
        let uft = space_src
            .find("fn unmap_frame_translations")
            .expect("unmap_frame_translations");
        let window = &space_src[uft..(uft + 4000).min(space_src.len())];
        // L13-2: the live-record check is now a held walk pin — a refused
        // pin covers unregistered (unprovable), mid-teardown AND
        // saturated records, and closes the check-then-walk TOCTOU the
        // bare `vspace_live` read left open. The retain verdict is
        // unchanged: refuse → return false before any record drop.
        let gate = window
            .find("if !crate::mm::vmm::pin_vspace_walk(m.vspace_root) {")
            .expect("unregistered/tearing-down owner gate (walk pin)");
        let arm = &window[gate..];
        let retain = arm
            .find("return false")
            .expect("refused pin retains the frame");
        let unpin = arm
            .find("unpin_vspace_walk")
            .expect("the walk releases its pin");
        let drop = arm.find("remove_mapping_exact");
        assert!(
            retain < unpin && drop.map_or(true, |d| d > unpin),
            "the refused-pin arm must RETAIN before any record drop, and              the pin must release before the drop runs"
        );
    }

    /// NEW-2 source gate: the production `destroy_vspace` calls
    /// `cap_owns_phys` before the leaf free and never holds PMM across
    /// the walk; the production `delete_thread` consults
    /// `vspace_is_registered` before the stack unmap/free. The host
    /// model mirrors those bodies verbatim — this gate pins the real
    /// wiring so the mirror cannot silently drift.
    /// Mutation criterion: drop the production check/skip → the source
    /// assertions fail even though the model tests still pass.
    #[test]
    fn new2_production_wiring_is_pinned_by_source() {
        let vmm_src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/mm/vmm.rs"
        ))
        .expect("read mm/vmm.rs");
        let dv = vmm_src.find("pub fn destroy_vspace").expect("destroy_vspace");
<<<<<<< HEAD
        // LANE-09 r5 widened the window: the shared-leaf skip set grew
        // (phys-keyed exec-mailbox arm) and the destroy marker now
        // carries the PMM free-frame counter + reclaim report.
        let window = &vmm_src[dv..(dv + 12000).min(vmm_src.len())];
=======
        // Lane-05 r5 widened the window again: the kernel-owned shared-page
        // exemption grew to cover the two GCP frames (exec mailbox + pull
        // stage) — reclaiming them stranded a live wire page under the PMM.
        let window = &vmm_src[dv..(dv + 10000).min(vmm_src.len())];
>>>>>>> 01abcbbd0 (feat(lane05): FILE_PULL guest->host over COM2 — mounted-VRD1FS readback proven byte-exact (round 5))
        let check = window.find("cap_owns_phys").expect("cap-owned leaf check");
        let leaf_free = window
            .find("pmm.lock().free(leaf_phys")
            .expect("leaf free");
        assert!(
            check < leaf_free,
            "the cap-owns check precedes the leaf free in destroy_vspace"
        );
        // Lane-05 round-5: the GCP shared frames (mailbox + pull stage) are
        // PMM-owned, not cap-owned — only an explicit VA exemption keeps a
        // dying VSpace from handing the live wire page back to the PMM.
        let gcp_skip = window
            .find("GCP_PULL_STAGE_USER_VA")
            .expect("gcp shared-page reclaim exemption");
        assert!(
            gcp_skip < leaf_free,
            "the GCP shared-page skip precedes the leaf free in destroy_vspace"
        );
        assert!(
            !window.contains("let mut pmm = PMM.lock();"),
            "PMM must not be held across the walk (CAP_SPACE → PMM order)"
        );

        let sched_src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/sched/scheduler.rs"
        ))
        .expect("read sched/scheduler.rs");
        let dt = sched_src.find("pub fn delete_thread").expect("delete_thread");
        // L13-2 widened the window: the walk-pin version of the guard adds
        // pin/unpin pairs ahead of the free site. Widened again post-L07
        // (the dead-endpoint sweep grew the body past 12000 chars).
        let window = &sched_src[dt..(dt + 16000).min(sched_src.len())];
        // L13-2: the dead-VSpace check is now a held walk pin — it subsumes
        // the liveness read AND keeps the tables live across the unmap.
        let dead_check = window
            .find("pin_vspace_walk")
            .expect("dead-vspace check (walk pin)");
        let stack_free = window
            .find("PMM.lock().free(stack_phys")
            .expect("stack free");
        assert!(
            dead_check < stack_free,
            "delete_thread pins the vspace before freeing the stack"
        );
    }
}
