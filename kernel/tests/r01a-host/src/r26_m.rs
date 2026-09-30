//! Phase 26 M — domain-exit teardown pins (the
//! `root CNode still referenced after teardown` defect lane).
//!
//! The defect surfaced on every tcg_driver TCG boot: the driver reached
//! its terminal stage and called `SYS_PROCESS_EXIT`, and the destroy's
//! Phase-4 check reported the root still referenced, so the exit refused
//! and the dead thread's `hlt` loop took the ring-3 #GP the logs showed.
//! The surviving reference was never a claim edge — the exit teardown
//! already runs the full OwningRoot claim sweep — it was the SPAWNER's
//! bookkeeping cap: `spawn_driver_domain` retypes the child root CNode
//! into init's own root at `spec.cnode_slot`, and that edge lives on
//! init's derivation node, outside the destroyed tree, so neither the
//! tree revoke nor the claim sweep ever reached it.
//!
//! The fix adds a `sever_inbound_root_edges` mode to the reclaim pass,
//! used only by the domain-death entries (`destroy_cspace` — the
//! `SYS_PROCESS_EXIT` route — and `destroy_cspace_handle` — spawn
//! rollback): a refused exit wedges a thread with no live cspace, so a
//! live edge into a dead domain's root is dead authority and gets
//! revoked with everything else the sweep collects. The strict
//! `destroy_cspace` entry keeps the fail-closed refuse for callers that
//! can still be told "handle it first".
//!
//! These pins drive the REAL `destroy_cspace*`/`device_claim` paths
//! (r26_j fixture shape — dev0 mirrors the TCG test device's MMIO +
//! ISA-11 declaration):
//!
//! * exit-mode destroy severs the foreign root cap, sweeps its slot,
//!   frees the root, and resolves the dead OwningRoot's claim — the
//!   bound IRQ line dies with it (kill_claim_edges runs on the exit
//!   path);
//! * severance cascades through the foreign edge's own descendants —
//!   a cap derived from the bookkeeping cap into a second foreign
//!   CSpace dies with it;
//! * the strict entry is unchanged: a live foreign root cap still
//!   refuses `destroy_cspace` and the claim record stays `Live`
//!   awaiting a real teardown.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::mm::pmm::PMM;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DeviceId, DeviceTree, DeviceType, PlatformDevice, DECLARED_DEVICE_NAMESPACE,
    };
    use crate::platform::interrupt::InterruptSource;
    use crate::platform::ownership::{self, ClaimRecordState};
    use crate::source_pins::read_anchor;
    use crate::syscall::{BoundInterrupt, BOUND_INTERRUPTS};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// dev0 mirrors the TCG test device: one MMIO window + one ISA
    /// line — the claim window is `[IoMem@0, Interrupt@1,
    /// VirtioDevice@2]`.
    const DEV0_MMIO_PHYS: u64 = 0xFE80_0000;
    const DEV0_IRQ: u16 = 11;
    const IRQ_BADGE: u64 = 0x246C;

    /// Window layout inside the target root (claim `base_slot = 0`).
    const IRQ_CAP_SLOT: usize = 1;
    const NOTIF_SLOT: usize = 8;
    /// The spawner's bookkeeping slot — init's `spec.cnode_slot` shape.
    const BOOKKEEPING_SLOT: usize = 10;
    const ANCHOR_SLOT: u64 = 5;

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

    fn authored_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                device0(),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
                InterruptSource::LegacyIsaLine { line: DEV0_IRQ },
            )
            .try_with_mmio_window(DEV0_MMIO_PHYS, 0x1000)
            .expect("mmio window")
            .try_with_irq_source(InterruptSource::LegacyIsaLine { line: DEV0_IRQ })
            .expect("irq source"),
        )
        .expect("dev0 registers");
        Box::leak(Box::new(tree))
    }

    /// Claim-installed bindings, ownership records, the test
    /// inventory, the bound-IRQ registry, and any deferred domain
    /// reclaim are residue no later test may observe.
    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
            *BOUND_INTERRUPTS.lock() = [const { None }; 16];
            CapabilitySpace::test_clear_pending_reclaim();
        }
    }

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
    }

    fn device0() -> DeviceId {
        DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 0)
    }

    /// SystemManager caller root (self cap at slot 0), reset claim
    /// tables, authored inventory, empty bound-IRQ registry, clear
    /// reclaim queue.
    fn fresh_space() -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        *BOUND_INTERRUPTS.lock() = [const { None }; 16];
        CapabilitySpace::test_clear_pending_reclaim();
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(authored_tree());
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        space
            .register_root_profile(root_handle, RootCspaceProfile::SystemManager)
            .expect("profile registers");
        let caller_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);
        space
            .test_insert_cap(root, 0, caller_cap.clone())
            .expect("root self cap");
        (space, root, caller_cap)
    }

    /// A Minimal-profile driver-domain root the caller keeps a
    /// bookkeeping cap to at `cptr` — the `retype_cnode_into` shape
    /// whose edge lives on the CALLER's derivation node, outside the
    /// child's tree.
    fn add_root(
        space: &mut CapabilitySpace,
        caller_root: u64,
        cptr: usize,
    ) -> (u64, u64, crate::cap::capability::ObjectHandle) {
        let target = space.test_create_cnode(6).expect("target CNode");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        space
            .register_root_profile(target_handle, RootCspaceProfile::Minimal)
            .expect("target profile registers");
        space
            .test_insert_cap(
                caller_root,
                cptr,
                Capability::for_object(CapType::CNode, CapRights::ALL, target_handle),
            )
            .expect("target CNode cap in caller root");
        (target, cptr as u64, target_handle)
    }

    fn claim_dev0(
        space: &mut CapabilitySpace,
        caller_cap: &Capability,
        cptr: u64,
        anchor_slot: u64,
    ) -> u32 {
        space
            .device_claim(caller_cap, packed(1, 0), cptr, 0, 0, anchor_slot)
            .expect("claim dev0")
    }

    /// Mirror of the SYS_INTERRUPT_BIND arm: record the line under the
    /// claim key the presented Interrupt cap's binding carries.
    fn bind_line(
        space: &CapabilitySpace,
        target: u64,
        notif: &Capability,
    ) -> BoundInterrupt {
        let irq_cap = space
            .test_slot_cap(target, IRQ_CAP_SLOT)
            .expect("delivered Interrupt singleton");
        let claim = ownership::binding_of(irq_cap.cdt_node, irq_cap.cdt_gen);
        let bound = BoundInterrupt {
            irq: DEV0_IRQ,
            notification: notif.clone(),
            badge: IRQ_BADGE,
            claim,
                msi: None,
                handler: None,
        };
        let mut registry = BOUND_INTERRUPTS.lock();
        let slot = registry
            .iter_mut()
            .find(|slot| slot.is_none())
            .expect("registry slot");
        *slot = Some(bound.clone());
        bound
    }

    fn registry_has(irq: u16) -> bool {
        BOUND_INTERRUPTS
            .lock()
            .iter()
            .flatten()
            .any(|bound| bound.irq == irq)
    }

    /// The defect's exact shape, end to end: a domain with a live claim
    /// dies, the exit-mode destroy severs the spawner's inbound edge,
    /// and teardown completes — zero dangling CSpace-root references,
    /// the claim resolved, its bound line unbound.
    #[test]
    fn r26_m_exit_destroy_severs_foreign_root_cap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, BOOKKEEPING_SLOT);
        claim_dev0(&mut space, &caller_cap, cptr, ANCHOR_SLOT);

        // Driver-local notification + bind under the claim — the IRQ
        // binding the exit teardown must sweep (the claim's OwningRoot
        // is the destroyed root).
        space
            .test_create_notification(target, NOTIF_SLOT)
            .expect("notification");
        let notif = space.test_slot_cap(target, NOTIF_SLOT).expect("notif cap");
        let bound = bind_line(&space, target, &notif);
        assert_eq!(bound.claim, Some((device0(), 1)));

        // Precondition: the bookkeeping cap is a live reference to the
        // destroyed root — the strict path would refuse on it.
        assert!(space.object_referenced(CapType::CNode, target_handle));

        space
            .destroy_cspace_on_exit(target)
            .expect("exit-mode destroy completes");

        // The pin: zero dangling CSpace-root references — the spawner's
        // slot is swept and the root object is freed.
        assert!(
            space.test_slot_cap(root, BOOKKEEPING_SLOT).is_none(),
            "the severed bookkeeping cap is collected by the sweep"
        );
        assert!(
            !space.object_referenced(CapType::CNode, target_handle),
            "no live cap names the destroyed root"
        );
        assert!(
            space
                .test_handle_for(CapType::CNode, target)
                .is_none(),
            "the root CNode object itself is freed"
        );

        // The exit teardown runs the same claim machinery the
        // anchor-revoke path runs: the dead OwningRoot's bound edges —
        // including the broker anchor in the CALLER's space — are
        // revoked, the claim record is released (re-claimable), and the
        // line bound under it leaves the registry.
        assert!(
            space.test_slot_cap(root, ANCHOR_SLOT as usize).is_none(),
            "the claim's BROKER_FACING anchor is severed from the caller root"
        );
        assert_eq!(
            ownership::claim_state(&device0()),
            None,
            "driver death resolves the claim — released and re-claimable"
        );
        assert!(
            !registry_has(DEV0_IRQ),
            "kill_claim_edges unbound the line on the exit path"
        );
    }

    /// Severance is a CDT operation: a cap derived from the bookkeeping
    /// cap into a second foreign CSpace dies with its parent edge —
    /// the revoke cascades, the sweep collects both corpses.
    #[test]
    fn r26_m_exit_destroy_cascades_through_derived_root_caps() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _caller_cap) = fresh_space();
        let (target, _cptr, _target_handle) = add_root(&mut space, root, BOOKKEEPING_SLOT);

        // A second foreign CSpace holding a DERIVED copy of the
        // bookkeeping cap — the "cap minted into ANOTHER domain's
        // space" edge the defect hypothesis named.
        let second = space.test_create_cnode(5).expect("second foreign CNode");
        let source = space
            .test_slot_cap(root, BOOKKEEPING_SLOT)
            .expect("bookkeeping cap");
        let mut derived = source.mint(CapRights::ALL, 0).expect("mint derived cap");
        let (node, edge_gen) =
            CapabilitySpace::test_derive_cdt_node(source.cdt_node, source.cdt_gen)
                .expect("derive child edge");
        derived.cdt_node = node;
        derived.cdt_gen = edge_gen;
        space
            .test_insert_cap(second, 3, derived)
            .expect("derived cap in second CSpace");

        space
            .destroy_cspace_on_exit(target)
            .expect("exit-mode destroy completes");

        assert!(
            space.test_slot_cap(root, BOOKKEEPING_SLOT).is_none(),
            "the bookkeeping cap is swept"
        );
        assert!(
            space.test_slot_cap(second, 3).is_none(),
            "the derived cap's edge died with its parent and was swept"
        );
        assert!(
            space.test_handle_for(CapType::CNode, target).is_none(),
            "the root CNode object is freed"
        );
    }

    /// The strict destroy entry is unchanged: a live foreign cap naming
    /// the root still refuses fail-closed, nothing inbound is severed,
    /// and the claim record stays `Live` awaiting a real teardown.
    /// This keeps the B-3 error-path coverage the latch-release pin
    /// exercises reachable.
    #[test]
    fn r26_m_strict_destroy_still_refuses_foreign_root_cap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, BOOKKEEPING_SLOT);
        claim_dev0(&mut space, &caller_cap, cptr, ANCHOR_SLOT);

        let result = space.destroy_cspace(target);
        assert_eq!(
            result,
            Err("root CNode still referenced after teardown"),
            "strict destroy refuses on the live inbound edge"
        );

        // The foreign cap was not severed — the refuse leaves it live.
        assert!(
            space.object_referenced(CapType::CNode, target_handle),
            "strict mode does not sever the inbound edge"
        );
        // The refused path does not resolve claims: the record stays
        // Live so the caller can retry after dropping its handle.
        assert_eq!(
            ownership::claim_state(&device0()),
            Some(ClaimRecordState::Live),
            "a refused teardown leaves the claim record for retry"
        );
        // The root object itself survives a refused destroy.
        assert!(
            space
                .test_handle_for(CapType::CNode, target)
                .is_some(),
            "the root CNode is not freed on refusal"
        );
    }

    /// Source pin — the sever is scoped to the domain-death entries.
    /// If the flag or the on-exit routing ever moves, this fails where
    /// the TCG log can only stall at the exit refuse.
    #[test]
    fn r26_m_exit_entries_route_through_severing_destroy() {
        let space_src = read_anchor("kernel/src/cap/space.rs");
        assert!(
            space_src.contains("sever_inbound_root_edges"),
            "the reclaim scope carries the severance mode"
        );
        assert!(
            space_src.contains("destroy_cspace_on_exit"),
            "the domain-death entry exists"
        );
        let syscall_src = read_anchor("kernel/src/syscall/mod.rs");
        assert!(
            syscall_src.contains("crate::cap::space::destroy_cspace(&own_cspace)"),
            "SYS_PROCESS_EXIT routes through the severing entry"
        );
    }
}
