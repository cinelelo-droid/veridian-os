//! FASE 19.8 / R-19-3 — one reclaim trigger: `revoke_cap_in_slot` collects
//! the caps its sweep removes and runs the shared best-effort reclaim
//! pass (Phase B, §3.4/§3.6).
//!
//! Phase A (authority removal) is unconditional; Phase B never fails the
//! revoke — a non-eligible object is retained, not an error. Software
//! model evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{
        CapRights, CapType, Capability, ObjectHandle,
    };
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::cap::untyped::UntypedMemory;
    use crate::dma_domain::DmaDomainError;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::sched::scheduler;
    use crate::vm::{self, GmemBackendState, VmBackendState, VmmBackend};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    use crate::platform::device_tree::AuthorityGrantClass;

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

    /// Bootstrap untyped at `root[1]` (ALL rights, `new_owned`).
    fn install_untyped(space: &mut CapabilitySpace, root: u64) -> u64 {
        let ut = UntypedMemory::new_owned(PhysAddr::new(0xA0_0000), 16, 4);
        let handle = space.alloc_untyped(ut).expect("alloc untyped");
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("untyped cap");
        handle.id
    }

    /// F-3: the last valid `DmaDomain` cap being revoked must reclaim the
    /// domain object — the contract's designated destruction trigger
    /// (R0.6 §2.6, R-16-2). Before 19.8 the revoke reclaimed nothing and
    /// the domain leaked forever.
    #[test]
    fn revoke_of_the_last_domain_cap_reclaims_the_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (domain_id, _gen) = space
            .test_create_dma_domain(root, 2)
            .expect("create domain");
        space
            .dma_domain_quiesce(crate::cnode_h(&*space, root), 2)
            .expect("quiesce domain");

        // The revoke must succeed AND reclaim the object.
        let domain_handle = space
            .test_handle_for(CapType::DmaDomain, domain_id)
            .expect("live domain handle");
        assert!(space.revoke_cap_in_slot(root, 2).is_ok());
        assert!(
            space.dma_domain_object(domain_id).is_none(),
            "F-3: revoking the last domain cap must reclaim the domain"
        );
        // REV-06: the stale handle is generation-dead — not referenced.
        assert!(!space.object_referenced(CapType::DmaDomain, domain_handle));
    }

    /// A domain still named by a second, independent valid cap (separate
    /// CDT root in a foreign CNode) survives the revoke untouched.
    #[test]
    fn revoke_of_a_non_last_cap_reclaims_nothing() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let foreign = space.test_create_cnode(4).expect("foreign CNode");

        let (domain_id, generation) = space
            .test_create_dma_domain(root, 2)
            .expect("create domain");
        // Independent cap: a fresh CDT root edge, not a child of root[2]'s
        // node — revoking the subtree leaves this edge valid.
        space
            .test_insert_cap(
                foreign,
                0,
                Capability::for_object(
                    CapType::DmaDomain,
                    CapRights::DMA_DOMAIN_FAMILY,
                    ObjectHandle {
                        id: domain_id,
                        generation,
                    },
                ),
            )
            .expect("independent foreign domain cap");

        assert!(space.revoke_cap_in_slot(root, 2).is_ok());
        assert!(
            space.dma_domain_object(domain_id).is_some(),
            "non-last revoke must reclaim nothing"
        );
        assert!(space.object_referenced(
            CapType::DmaDomain,
            space
                .test_handle_for(CapType::DmaDomain, domain_id)
                .expect("live domain handle")
        ));
    }

    /// REV-04 (19.10): a non-last revoke must not even *queue* the domain
    /// — the surviving valid cap means the authority is alive, so the
    /// object is neither pin-classified/enqueued nor quiesced by the next
    /// drain. Removing the valid-reference-before-enqueue guard makes the
    /// drain flip the lifecycle to `Quiesced` — this test catches it.
    #[test]
    fn non_last_active_domain_is_not_queued_or_quiesced_after_next_drain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        // Parent cap P at root[2]; derived child C at root[3].
        let (domain_id, _gen) = space
            .test_create_dma_domain(root, 2)
            .expect("create domain");
        space
            .mint_cap_to_cnode_slot(root, 2, 0, 3, CapRights::DMA_DOMAIN_FAMILY, 0)
            .expect("mint child cap");

        // Revoke the child — the parent cap keeps the domain authorized.
        let (_, retained) = space
            .revoke_cap_in_slot(root, 3)
            .expect("revoke child");
        assert_eq!(retained, 0, "a still-authorized domain is not a retention");
        assert_eq!(
            CapabilitySpace::pending_reclaim_len(),
            0,
            "REV-04: a domain with a live cap never enters the quiesce queue"
        );
        assert_eq!(
            space.dma_domain_object(domain_id).unwrap().lifecycle,
            crate::dma_domain::DmaDomainLifecycle::Created
        );

        // The next drain must leave the domain's lifecycle untouched —
        // without the ref-check-first, a queued entry would have been
        // quiesced here.
        space.drain_pending_reclaim_for();
        assert_eq!(
            space.dma_domain_object(domain_id).unwrap().lifecycle,
            crate::dma_domain::DmaDomainLifecycle::Created,
            "the drain must not quiesce a still-authorized domain"
        );
    }

    /// Phase A/B (§3.4): revoke NEVER fails because the object is not
    /// teardown-eligible — a non-Quiesced domain loses its cap
    /// unconditionally and is retained for later (19.9 kernel quiesce),
    /// without being burned into Quarantined.
    #[test]
    fn revoke_never_fails_because_an_object_is_not_teardown_eligible() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let (domain_id, _gen) = space
            .test_create_dma_domain(root, 2)
            .expect("create domain");
        // Deliberately NOT quiesced.

        assert!(
            space.revoke_cap_in_slot(root, 2).is_ok(),
            "Phase A: authority removal is unconditional"
        );
        let domain = space
            .dma_domain_object(domain_id)
            .expect("retained domain stays in the registry");
        assert_eq!(
            domain.lifecycle,
            crate::dma_domain::DmaDomainLifecycle::Created,
            "retained, not quarantined — no containment failure happened"
        );
    }

    /// The candidate list is bounded at 256; overflow truncates and the
    /// revoke still succeeds — a bookkeeping vector must never veto
    /// authority removal.
    #[test]
    fn revoke_succeeds_when_the_candidate_list_overflows() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let ut_id = install_untyped(&mut space, root);
        let ep_cap = space
            .retype_into_slot(crate::cnode_h(&*space, root), crate::untyped_h(&*space, ut_id), CapRights::ALL, 2, CapType::Endpoint, 6, 1,
                space.test_untyped_cap_edge(ut_id))
            .expect("retype endpoint");
        let ep_id = ep_cap.object_ref;

        // A wide destination CNode (radix 9 = 512 slots) reachable via
        // root[3]; mint 300 children of the endpoint cap into it.
        let wide = space.test_create_cnode(9).expect("wide CNode");
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::CNode, CapRights::ALL, wide),
            )
            .expect("wide cnode cap");
        for slot in 0..300usize {
            space
                .mint_cap_to_cnode_slot(root, 2, 3, slot, CapRights::ALL, 0)
                .expect("mint child");
        }

        // Revoking the endpoint cap kills the whole subtree: ~301 dead
        // caps, over the 256 bound — the revoke must still succeed.
        // REV-09: truncated candidates are counted retained (A-19-5).
        let (_, retained) = space
            .revoke_cap_in_slot(root, 2)
            .expect("candidate-list overflow truncates; it never fails the revoke");
        assert!(
            retained > 0,
            "REV-09: omitted candidates are retained work, never silent"
        );
        assert!(
            !space.test_endpoint_exists(ep_id),
            "the object itself is still reclaimed"
        );
    }

    /// REV-03 (ruling 10): a DISTINCT object scanned after the candidate
    /// bound is omitted entirely — it gets no reclaim and no queue work,
    /// but the omission must be counted (`retained > 0`), flagged as
    /// orphan work, and recovered by a later drain's generic sweep.
    /// Removing the drain-side orphan sweep must strand the domain.
    #[test]
    fn overflow_omits_distinct_domain_but_drain_recovers_it() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        let ut_id = install_untyped(&mut space, root);
        let ep_cap = space
            .retype_into_slot(crate::cnode_h(&*space, root), crate::untyped_h(&*space, ut_id), CapRights::ALL, 2, CapType::Endpoint, 6, 1,
                space.test_untyped_cap_edge(ut_id))
            .expect("retype endpoint");

        // Wide destination (radix 9 = 512 slots): 256 endpoint children —
        // with the ep cap itself they exactly fill the 256-entry
        // candidate list before the domain is ever scanned.
        let wide = space.test_create_cnode(9).expect("wide CNode");
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::CNode, CapRights::ALL, wide),
            )
            .expect("wide cnode cap");
        for slot in 0..256usize {
            space
                .mint_cap_to_cnode_slot(root, 2, 3, slot, CapRights::ALL, 0)
                .expect("mint child");
        }

        // A DISTINCT `Created` DmaDomain inside the revoked subtree, at a
        // slot that scans after the 256 entry bound: a derived child edge
        // of the endpoint cap's node placed at wide[400].
        let ep = space.test_slot_cap(root, 2).expect("ep cap");
        let (dnode, dgen) = CapabilitySpace::test_derive_cdt_node(ep.cdt_node, ep.cdt_gen)
            .expect("child edge under the ep subtree");
        let dhandle = space.test_alloc_dma_domain().expect("alloc domain");
        let mut dcap = Capability::for_object(
            CapType::DmaDomain,
            CapRights::DMA_DOMAIN_FAMILY,
            dhandle,
        );
        dcap.cdt_node = dnode;
        dcap.cdt_gen = dgen;
        space
            .test_insert_cap(wide, 400, dcap)
            .expect("domain child cap at a late slot");

        let (domain_id, _) = (dhandle.id, dhandle.generation);

        let (_, retained) = space
            .revoke_cap_in_slot(root, 2)
            .expect("revoke succeeds — Phase A is unconditional");
        assert!(
            retained >= 1,
            "the omitted domain is counted retained (A-19-5 complete)"
        );
        assert!(
            CapabilitySpace::test_orphan_work_pending(),
            "REV-03: the truncation flagged generic orphan work"
        );
        assert!(
            space.dma_domain_object(domain_id).is_some(),
            "omitted — the domain received no reclaim work this pass"
        );

        // Drain 1: the generic sweep finds the orphan domain — it is
        // Created, so it enqueues for the deferred quiesce.
        space.drain_pending_reclaim_for();
        assert_eq!(
            CapabilitySpace::pending_reclaim_len(),
            1,
            "the sweep recovered the omitted domain into the queue"
        );
        assert!(space.dma_domain_object(domain_id).is_some());

        // Drain 2: quiesce + free — the orphan is recovered.
        let freed = space.drain_pending_reclaim_for();
        assert!(freed >= 1);
        assert!(
            space.dma_domain_object(domain_id).is_none(),
            "drain-side orphan progress reclaimed the omitted domain"
        );
    }

    /// §3.11.2: revoking the root's self-cap must not free the CNode the
    /// current thread is still running under — the RECLAIM of that object
    /// is refused; the revoke itself stands.
    #[test]
    fn revoke_of_the_root_self_cap_retains_the_root_cnode() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        assert!(space.revoke_cap_in_slot(root, 0).is_ok());
        assert!(
            space.test_slot_cap(root, 0).is_none(),
            "the self-cap edge is revoked"
        );
        assert!(
            space.cnode(root).is_some(),
            "§3.11.2: the caller's root CNode object is retained"
        );
    }

    /// §3.10: `SYS_PROCESS_EXIT` records the pending-exit entry BEFORE the
    /// destroy attempt; a refused destroy must release it, not leak the
    /// slot — while a successful destroy keeps it for the post-switch
    /// reaper. The behavioral half runs the real record → destroy →
    /// release sequence against the real reclaim pass; the failed destroy
    /// also proves full rollback (cspace + caps intact).
    ///
    /// HOST GAP, stated honestly: the production `SYS_PROCESS_EXIT`
    /// dispatch arm is unreachable on host (`syscall/mod.rs` is not
    /// mounted), so the arm's call order is pinned by the source gate at
    /// the end — the behavioral half covers the functions, not the arm.
    /// Mutation criterion: dropping the error-path release leaves
    /// `count == 1`; releasing unconditionally drops it on success too.
    #[test]
    fn pending_exit_released_on_destroy_failure() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        // The protocol: record → destroy fails (TCB cap installed → A3
        // refuse) → release → table empty.
        let vspace = PhysAddr::new(0xDEAD_0000);
        assert!(scheduler::record_pending_exit(3, vspace, 0));
        assert_eq!(scheduler::pending_exit_count(), 1);

        let ut_id = install_untyped(&mut space, root);
        space
            .retype_into_slot(
                crate::cnode_h(&*space, root),
                crate::untyped_h(&*space, ut_id),
                CapRights::ALL,
                2,
                CapType::Tcb,
                11,
                1,
                space.test_untyped_cap_edge(ut_id),
            )
            .expect("retype live TCB");
        let tcb_cap = space.test_slot_cap(root, 2).expect("live TCB cap");
        assert!(space.cap_usable(&tcb_cap), "fixture TCB cap is live");
        assert!(
            space.destroy_cspace(root).is_err(),
            "a TCB-bearing CSpace refuses destroy (the error path §3.10 fixes)"
        );
        // Re-aim (class3-r3-corr): release keys (idx, vspace, gen).
        scheduler::release_pending_exit(3, vspace, 0);
        assert_eq!(scheduler::pending_exit_count(), 0);

        // Rollback evidence: the failed destroy consumed nothing — the
        // cspace and its caps are all still live.
        assert!(
            space.test_slot_cap(root, 2).is_some(),
            "the failed destroy left the tcb cap installed"
        );
        assert!(
            space.test_slot_cap(root, 0).is_some(),
            "the failed destroy left the root cspace intact"
        );

        // Complement: on SUCCESS the record is kept for the reaper — it is
        // NOT released. A clean second cspace proves the pairing is
        // error-path-specific, not unconditional.
        let root2 = space.test_create_cnode(6).expect("second root");
        space
            .test_insert_cap(
                root2,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root2),
            )
            .expect("second self cap");
        let vspace2 = PhysAddr::new(0xBEEF_0000);
        assert!(scheduler::record_pending_exit(4, vspace2, 0));
        assert!(space.destroy_cspace(root2).is_ok());
        assert_eq!(
            scheduler::pending_exit_count(),
            1,
            "a successful destroy keeps the pending record for the reaper"
        );
        scheduler::release_pending_exit(4, vspace2, 0); // Re-aim (class3-r3-corr): keyed release

        // Source gate: in the real dispatch, record precedes destroy and
        // release sits on destroy's error path.
        let src = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
        let arm = src.find("SYS_PROCESS_EXIT =>").expect("exit arm");
        let window = &src[arm..(arm + 6000).min(src.len())];
        let record = window.find("record_pending_exit").expect("record call");
        let destroy = window.find("destroy_cspace").expect("destroy call");
        let release = window
            .find("release_pending_exit")
            .expect("release on the error path");
        assert!(
            record < destroy && destroy < release,
            "SYS_PROCESS_EXIT order: record → destroy → release-on-error"
        );
    }

    /// F-4 + §8.3-12: when the CDT is exhausted, `dma_domain_create` fails
    /// at the derive step AND the registry slot it allocated is cleared —
    /// a later create reuses slot 1. Mutation criterion: removing the
    /// `self.dma_domains[...].object = None` rollback leaves a corpse —
    /// the retry gets id 2 and the assertion fails.
    #[test]
    fn dma_domain_create_cdt_exhaustion_rolls_back_registry() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());

        // CDT capacity exactly fits the setup edges: self-cap(1) +
        // dest-cnode cap(1) + authority edge(1) + sacrificial cap(1) = 4 —
        // the create's derive finds no free node.
        setup_usable_ram();
        CDT.lock().init(4);
        PMM.lock().reset();
        scheduler::reset_pending_exits();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap"); // node 1
        let dest = space.test_create_cnode(5).expect("dest CNode");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::ALL, dest),
            )
            .expect("dest cnode cap"); // node 2
        space
            .test_install_authority_cap(crate::cnode_h(&*space, root), 2, 4, AuthorityGrantClass::VmHosting)
            .expect("authority install");
        // A sacrificial edge — freed later to give the retry a node.
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("sacrificial cap"); // node 4 — budget exhausted

        // cptr encoding: root radix 6 → `cnode_cptr | (slot << 6)`.
        let auth_cptr = 2 | (4u64 << 6);
        let err = space
            .dma_domain_create(crate::cnode_h(&*space, root), auth_cptr, 2, 5)
            .expect_err("CDT exhausted — derive must fail");
        assert!(
            matches!(err, DmaDomainError::CapSpace(_)),
            "the derive failure surfaces as CapSpace, got {err:?}"
        );
        assert!(
            space.dma_domain_object(1).is_none(),
            "the allocated registry slot was rolled back"
        );

        // Free one node and retry — a leaked corpse would force id 2.
        space
            .revoke_cap_in_slot(root, 3)
            .expect("revoke the sacrificial cap");
        let id = space
            .dma_domain_create(crate::cnode_h(&*space, root), auth_cptr, 2, 5)
            .expect("create succeeds once a node is free");
        assert_eq!(id, 1, "the rolled-back slot is reused, not leaked");
        assert!(space.dma_domain_object(1).is_some());
    }

    fn install_authority(space: &mut CapabilitySpace, root: u64, slot: usize) {
        space
            .test_install_authority_cap(crate::cnode_h(&*space, root), 0, slot, AuthorityGrantClass::VmHosting)
            .expect("authority install");
    }

    /// NEW-1 (19.10 regression): a still-referenced vCPU skipped by the
    /// generic `object_referenced_valid` gate must have its park-gate
    /// `dying` latch released — the per-arm unlatches are dead code
    /// without it. Mutation criterion: remove the unlatch from the
    /// generic skip → `dying` stays set and `vcpu_pause` fails with
    /// `VcpuDying`.
    #[test]
    fn revoke_of_a_non_last_vcpu_cap_leaves_it_runnable() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        install_authority(&mut space, root, 1);
        space
            .vm_create(
                crate::cnode_h(&*space, root),
                1,
                0,
                2,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("vm create");
        space.vcpu_create(crate::cnode_h(&*space, root), 2, 0, 3).expect("vcpu 0");
        let vm_id = space.test_slot_cap(root, 2).expect("vm cap").object_ref;
        let vcpu_id = space
            .vm_object(vm_id)
            .expect("vm")
            .vcpu_table[0]
            .expect("table slot");

        // A second CSpace holds a second cap to the same vCPU.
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
                root,
                4,
                Capability::new(CapType::CNode, CapRights::ALL, root2),
            )
            .expect("root2 cnode cap in root");
        // The surviving cap needs an INDEPENDENT edge — a minted cap's
        // edge is a child of the revoked edge and would die with it.
        // `test_insert_cap` gives root2's copy its own root edge, the
        // honest shape of independently-minted cross-CSpace delegation.
        let vcap_gen = space
            .test_slot_cap(root, 3)
            .expect("vcpu cap")
            .object_gen;
        space
            .test_insert_cap(
                root2,
                1,
                Capability::for_object(
                    CapType::Vcpu,
                    CapType::Vcpu.family_mask(),
                    ObjectHandle {
                        id: vcpu_id,
                        generation: vcap_gen,
                    },
                ),
            )
            .expect("independent vcpu cap in root2");

        assert!(
            space.object_referenced_valid(
                CapType::Vcpu,
                ObjectHandle {
                    id: vcpu_id,
                    generation: vcap_gen,
                },
            ),
            "root2's cap references the vcpu"
        );
        // Revoking THIS space's cap is a non-last revoke: the park gate
        // latched `dying`, the generic referenced-skip must unlatch it.
        space
            .revoke_cap_in_slot(root, 3)
            .expect("non-last revoke");

        let vcpu = space.vcpu_object(vcpu_id).expect("vcpu survives");
        assert!(
            !vcpu.latch.lock().dying,
            "NEW-1: the referenced vCPU's dying latch was released"
        );
        let _ = vcpu;
        assert!(
            space.vcpu_pause(crate::cnode_h(&*space, root2), 1).is_ok(),
            "SYS_VCPU_PAUSE through the surviving cap succeeds — not VcpuDying"
        );
        static RUNNER_CELL: core::sync::atomic::AtomicU64 =
            core::sync::atomic::AtomicU64::new(0);
        let mut active = vm::ActiveVcpuGuard::new(&RUNNER_CELL, 0);
        assert!(
            space.vcpu_run_prepare(crate::cnode_h(&*space, root2), 1, &mut active).is_ok(),
            "the run-prepare path resolves — the vCPU is runnable"
        );
    }

    /// NEW-1 Vm twin: a revoked subtree containing the Vm + vCPU caps,
    /// while a foreign CSpace keeps its own caps to both — the generic
    /// skip must unlatch EVERY vcpu in the surviving Vm's table.
    /// Mutation criterion: remove the Vm-table unlatch → the parked
    /// vCPUs stay dying and pause/run refuse them.
    #[test]
    fn revoke_of_vm_subtree_unlatches_every_vcpu_when_a_vm_cap_survives() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        install_authority(&mut space, root, 1);
        // Child cnode holding the whole VM family. NOTE: nested cptr
        // addressing needs remaining bits to recurse — cn1's slot 0 is
        // unaddressable as a source (`4 | (0 << 6)` resolves to the cn1
        // cap itself), so the family starts at slot 1.
        let cn1 = space.test_create_cnode(5).expect("family cnode");
        space
            .test_insert_cap(
                root,
                4,
                Capability::new(CapType::CNode, CapRights::ALL, cn1),
            )
            .expect("cn1 cap in root");
        space
            .vm_create(
                crate::cnode_h(&*space, root),
                1,
                4,
                1,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("vm create into cn1[1]");
        space
            .vcpu_create(crate::cnode_h(&*space, root), 4 | (1 << 6), 4, 2)
            .expect("vcpu 0 into cn1[2]");
        space
            .vcpu_create(crate::cnode_h(&*space, root), 4 | (1 << 6), 4, 3)
            .expect("vcpu 1 into cn1[3]");
        let vm_id = space.test_slot_cap(cn1, 1).expect("vm cap").object_ref;
        let vcpu0 = space.vm_object(vm_id).expect("vm").vcpu_table[0].expect("v0");
        let vcpu1 = space.vm_object(vm_id).expect("vm").vcpu_table[1].expect("v1");

        // The foreign cspace keeps its own caps to the Vm and both vCPUs.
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
                root,
                5,
                Capability::new(CapType::CNode, CapRights::ALL, root2),
            )
            .expect("root2 cnode cap in root");
        space
            .mint_cap_to_cnode_slot(root, 4 | (1 << 6), 5, 1, CapRights::ALL, 0)
            .expect("mint vm cap into root2");
        space
            .mint_cap_to_cnode_slot(root, 4 | (2 << 6), 5, 2, CapRights::ALL, 0)
            .expect("mint vcpu0 cap into root2");
        space
            .mint_cap_to_cnode_slot(root, 4 | (3 << 6), 5, 3, CapRights::ALL, 0)
            .expect("mint vcpu1 cap into root2");

        // Revoke the family subtree: Vm + both vCPU caps die here, but
        // all three objects stay referenced through root2.
        space
            .revoke_cap_in_slot(root, 4)
            .expect("revoke the family subtree");

        for (id, tag) in [(vcpu0, "vcpu0"), (vcpu1, "vcpu1")] {
            let vcpu = space.vcpu_object(id).unwrap_or_else(|| panic!("{tag} alive"));
            assert!(
                !vcpu.latch.lock().dying,
                "NEW-1: {tag}'s dying latch was released by the generic skip"
            );
        }
        assert!(
            space.vcpu_pause(crate::cnode_h(&*space, root2), 2).is_ok()
                && space.vcpu_pause(crate::cnode_h(&*space, root2), 3).is_ok(),
            "both vCPUs pause through the surviving caps — runnable"
        );
    }
}
