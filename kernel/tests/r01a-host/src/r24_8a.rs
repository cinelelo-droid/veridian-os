//! Phase 24.8a — corrective pins for the merged Phase-24 audits
//! (REVIEW-EXTERNAL-PHASE24-FIDELITY-2026-09-19.md F-1/F-2/F-5 +
//! REVIEW-EXTERNAL-PHASE24-ADVERSARIAL-2026-09-19.md F-3/F-4/F-6).
//!
//! Behavioral pins over the path-included `CapabilitySpace`:
//! - F-1 (fidelity): RETYPE→IoMem over a covered declared window
//!   installs a cap *bound* to each covered `(DeviceId,
//!   claim_generation)` in the claim's `DeviceBindingTable` — confined
//!   by INV-DD-3 delegation gates, killed by INV-DD-4 revoke cascades.
//!   Undeclared ranges stay unbound (INV-DD-12).
//! - F-2 (fidelity): `dest_cnode_root_packed` resolves the destination
//!   CNode's OWN owning root — an interior CNode physically inside
//!   another domain's CSpace attributes to that domain's registered
//!   root; unattributable (shared across several foreign roots) fails
//!   closed. Same-CSpace interior delegation is unchanged.
//! - F-3 (adversarial): declared MMIO windows are 4 KiB-aligned,
//!   nonzero, page-multiple (non-pow2 multiples declare but cannot
//!   claim — the claim plan's pow2 gate); the map path guards
//!   alignment at the syscall arm and masks phys at the PTE write.
//! - F-4 (adversarial): a resolved cap must be live — edge-dead
//!   ("corpse") and object-dead caps resolve as empty on the
//!   cptr-walk the metadata verbs funnel through.
//! - F-5 (fidelity): the claim-installed `DeviceHandle` is stamped
//!   R|W|G|V (§4 row 13), matching the `SYS_VIRTIO_BIND` mint.
//! - F-6 (adversarial): `SYS_VIRTIO_BIND` carries the §2.4
//!   SystemManager-profile gate — claim-equivalent.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        CapabilitySpace, ClaimError, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE,
    };
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::pci::device::Bdf;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DECLARED_DEVICE_NAMESPACE, DeviceId, DeviceTree, DeviceType, MmioWindow, PlatformDevice,
    };
    use crate::platform::error::PlatformError;
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership::{self, ClaimPhase, ClaimRecordState, pack_owner_root};
    use crate::virtio::handoff::{register_device, reset_devices};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// Mirror of the wiring.rs authored device (id 0): one MMIO page at
    /// `0xFE80_0000`, one ISA singleton, no DMA scope.
    const DEV0_MMIO_PHYS: u64 = 0xFE80_0000;
    const DEV0_IRQ: u16 = 11;
    /// Second declared device (id 1): one MMIO page at `0xFE81_0000`.
    const DEV1_MMIO_PHYS: u64 = 0xFE81_0000;
    const DEV1_IRQ: u16 = 12;
    /// A foreign range NO record declares (IOAPIC window) — INV-DD-12.
    const UNDECLARED_PHYS: u64 = 0xFEC0_0000;
    /// The mock virtio device's PCI identity (Bdf 0000:00:04.0).
    const VIRTIO_DEV_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    };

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
        tree.register_device(
            PlatformDevice::new(
                device1(),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
                InterruptSource::LegacyIsaLine { line: DEV1_IRQ },
            )
            .try_with_mmio_window(DEV1_MMIO_PHYS, 0x1000)
            .expect("mmio window")
            .try_with_irq_source(InterruptSource::LegacyIsaLine { line: DEV1_IRQ })
            .expect("irq source"),
        )
        .expect("dev1 registers");
        Box::leak(Box::new(tree))
    }

    /// Resets the global claim tables and the test inventory when the
    /// test ends — claim-installed bindings and ownership records are
    /// residue no other test may observe (a later fixture's `CDT.init`
    /// recycles node identities, so a stale binding key could alias a
    /// fresh cap). Declared after the harness lock so it drops while
    /// the lock is still held, even on panic.
    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
        }
    }

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
    }

    fn device0() -> DeviceId {
        DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 0)
    }

    fn device1() -> DeviceId {
        DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 1)
    }

    fn virtio_device_id() -> DeviceId {
        DeviceId::pci(PciBdf::new(0, 0, 4, 0).expect("bdf"))
    }

    /// SystemManager caller root (self cap at slot 0) plus a reset
    /// ownership/binding table and the authored inventory.
    fn fresh_space() -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        reset_devices();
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

    /// A Minimal-profile CSpace root reachable from `caller_root` at
    /// `cptr` — radix 6 so the window, helper caps, and the IPC deposit
    /// scan (which starts at slot 16) all fit. Returns
    /// `(cnode_id, cptr, root_handle)`.
    fn add_root(
        space: &mut CapabilitySpace,
        caller_root: u64,
        cptr: usize,
    ) -> (u64, u64, ObjectHandle) {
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

    /// Claim dev0 into `target` through `caller_cap`; installs the
    /// window at slots 0.. and the anchor at `caller_root` slot 5.
    /// Returns the claim generation.
    fn claim_dev0(
        space: &mut CapabilitySpace,
        caller_cap: &Capability,
        target_cptr: u64,
    ) -> u32 {
        space
            .device_claim(caller_cap, packed(1, 0), target_cptr, 0, 0, 5)
            .expect("claim dev0")
    }

    /// Install a foreign (non-RAM) untyped cap over `base` into `root`
    /// slot `slot`; returns the untyped registry id.
    fn install_foreign_untyped(
        space: &mut CapabilitySpace,
        root: u64,
        slot: usize,
        base: u64,
        size_bits: u8,
    ) -> u64 {
        let ut = UntypedMemory::new_foreign(PhysAddr::new(base), size_bits);
        let handle = space.alloc_untyped(ut).expect("alloc foreign untyped");
        space
            .test_insert_cap(
                root,
                slot,
                Capability::for_object(CapType::Untyped, CapRights::ALL, handle),
            )
            .expect("untyped cap");
        handle.id
    }

    /// Give `root` a generation-exact self cap at `slot`.
    fn install_self_cap(
        space: &mut CapabilitySpace,
        root: u64,
        slot: usize,
        handle: ObjectHandle,
    ) {
        space
            .test_insert_cap(
                root,
                slot,
                Capability::for_object(CapType::CNode, CapRights::ALL, handle),
            )
            .expect("self cap");
    }

    /// Retype a 4 KiB IoMem cap out of `ut` (foreign untyped over
    /// `base`) into `root` slot `dest`.
    fn retype_iomem(
        space: &mut CapabilitySpace,
        root: u64,
        ut: u64,
        dest: u64,
    ) -> Capability {
        let root_handle = crate::cnode_h(space, root);
        space
            .retype_into_slot(
                root_handle,
                crate::untyped_h(space, ut),
                CapRights::ALL,
                dest,
                CapType::IoMem,
                12,
                1,
                space.test_untyped_cap_edge(ut))
            .expect("IoMem retype")
    }

    // ── F-1: retype-minted IoMem caps are bound (§1.3/INV-DD-3/4) ────

    /// The winning shape: the OwningRoot retypes over its declared
    /// window and the installed cap enters the binding table under the
    /// live claim generation — same carrier the claim path uses.
    #[test]
    fn r24_8a_retype_iomem_over_owned_window_installs_bound_cap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let claim_gen = space
            .device_claim(&caller_cap, packed(1, 0), 0, 10, 0, 5)
            .expect("self-claim dev0");
        let ut = install_foreign_untyped(&mut space, root, 30, DEV0_MMIO_PHYS, 20);
        let cap = retype_iomem(&mut space, root, ut, 40);
        assert_eq!(cap.cap_type, CapType::IoMem);
        assert_eq!(
            ownership::binding_of(cap.cdt_node, cap.cdt_gen),
            Some((device0(), claim_gen)),
            "retype cap over a covered declared window is bound to the live claim"
        );
    }

    /// INV-DD-4: the bound retype cap dies with the claim — anchor
    /// revoke kills the claim, `kill_claim_edges` reaches the bound
    /// edge wherever it sits, the corpse resolves nothing.
    #[test]
    fn r24_8a_bound_retype_cap_dies_on_anchor_revoke() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        space
            .device_claim(&caller_cap, packed(1, 0), 0, 10, 0, 5)
            .expect("self-claim dev0");
        let ut = install_foreign_untyped(&mut space, root, 30, DEV0_MMIO_PHYS, 20);
        let cap = retype_iomem(&mut space, root, ut, 40);
        assert_eq!(
            ownership::bindings_of(cap.cdt_node, cap.cdt_gen).len(),
            1,
            "precondition: cap bound to dev0's claim"
        );

        space
            .revoke_cap_in_slot(root, 5)
            .expect("anchor revoke");

        assert_eq!(
            ownership::binding_of(cap.cdt_node, cap.cdt_gen),
            None,
            "the binding is dropped with the claim"
        );
        assert!(
            space.lookup_slot_cap(root, 40).is_none(),
            "the corpse cap resolves nothing after the cascade"
        );
        assert!(
            !space.cap_usable(&cap),
            "use-side liveness sees the dead edge"
        );
        assert_eq!(
            ownership::claim_state(&device0()),
            None,
            "claim released once every bound cap is dead"
        );
    }

    /// INV-DD-3: the bound retype cap is confined to its OwningRoot —
    /// delegation into a foreign registered root rejects, delegation
    /// inside the owning root rebinds the child.
    #[test]
    fn r24_8a_bound_retype_cap_delegation_confined() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let claim_gen = space
            .device_claim(&caller_cap, packed(1, 0), 0, 10, 0, 5)
            .expect("self-claim dev0");
        let (other, other_cptr, other_handle) = add_root(&mut space, root, 14);
        let ut = install_foreign_untyped(&mut space, root, 30, DEV0_MMIO_PHYS, 20);
        let cap = retype_iomem(&mut space, root, ut, 40);

        // Foreign registered root — the destination's own root is
        // `other`, not the owner.
        space
            .copy_cap_to_cnode_slot(root, 40, other_cptr, 20)
            .expect_err("bound retype cap cannot leave the owning root");
        assert!(
            space.test_slot_cap(other, 20).is_none(),
            "nothing landed in the foreign root"
        );

        // Same-CSpace derivation — legal, child keeps the binding.
        space
            .copy_cap_to_cnode_slot(root, 40, 0, 41)
            .expect("intra-domain copy is legal");
        let child = space.test_slot_cap(root, 41).expect("copied cap");
        assert_eq!(
            ownership::binding_of(child.cdt_node, child.cdt_gen),
            Some((device0(), claim_gen)),
            "the derived child keeps the device binding"
        );
        let _ = other_handle;
    }

    /// INV-DD-12: an undeclared foreign range stays retype-legal and
    /// installs an UNBOUND cap — the gate does not touch it.
    #[test]
    fn r24_8a_retype_iomem_undeclared_stays_unbound() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        space
            .device_claim(&caller_cap, packed(1, 0), 0, 10, 0, 5)
            .expect("self-claim dev0");
        let (other, other_cptr, _oh) = add_root(&mut space, root, 14);
        let ut = install_foreign_untyped(&mut space, root, 30, UNDECLARED_PHYS, 20);
        let cap = retype_iomem(&mut space, root, ut, 40);
        assert!(
            ownership::bindings_of(cap.cdt_node, cap.cdt_gen).is_empty(),
            "undeclared range installs no binding"
        );
        // Delegation is unaffected — the gate sees no binding.
        space
            .copy_cap_to_cnode_slot(root, 40, other_cptr, 20)
            .expect("unbound cap delegates freely");
        assert!(space.test_slot_cap(other, 20).is_some());
    }

    /// Carrier semantics: one edge bound to two claims — `bind_cap`
    /// admits the second device, `note_bound_cap_use` edges BOTH
    /// claims Active, delegation rebinds every binding, `unbind_cap`
    /// releases them all.
    #[test]
    fn r24_8a_multi_binding_edge_carrier_semantics() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let g0 = claim_dev0(&mut space, &caller_cap, cptr);
        let g1 = space
            .device_claim(&caller_cap, packed(1, 1), cptr, 4, 0, 6)
            .expect("claim dev1");
        install_self_cap(&mut space, target, 7, target_handle);
        let bound = space.test_slot_cap(target, 0).expect("bound IoMem");

        // Second binding on the same edge — multi-device coverage.
        ownership::bind_cap(bound.cdt_node, bound.cdt_gen, device1(), g1)
            .expect("second device binding on one edge");
        assert_eq!(
            ownership::bindings_of(bound.cdt_node, bound.cdt_gen).len(),
            2,
            "the edge carries both claims"
        );

        // First use edges EVERY bound claim, not just the first.
        ownership::note_bound_cap_use(bound.cdt_node, bound.cdt_gen);
        assert_eq!(
            ownership::phase_of(&device0(), g0),
            Some(ClaimPhase::Active),
            "dev0's claim activated"
        );
        assert_eq!(
            ownership::phase_of(&device1(), g1),
            Some(ClaimPhase::Active),
            "dev1's claim activated"
        );

        // Delegation inside the owning root rebinds the whole set.
        space
            .copy_cap_to_cnode_slot(target, 0, 7, 20)
            .expect("multi-bound cap delegates inside its owning root");
        let child = space.test_slot_cap(target, 20).expect("child cap");
        assert_eq!(
            ownership::bindings_of(child.cdt_node, child.cdt_gen).len(),
            2,
            "the child carries both bindings"
        );

        // Sweep: one unbind releases every claim the edge named.
        assert!(ownership::unbind_cap(child.cdt_node, child.cdt_gen));
        assert!(
            ownership::bindings_of(child.cdt_node, child.cdt_gen).is_empty(),
            "the child edge released all bindings"
        );
        assert!(
            ownership::binding_of(bound.cdt_node, bound.cdt_gen).is_some(),
            "the parent's bindings survive the child's sweep"
        );
    }

    /// The delegation gate checks EVERY bound claim, not the first:
    /// an edge additionally bound to a device owned by another root is
    /// not delegable even inside the first claim's owning root.
    #[test]
    fn r24_8a_multi_binding_gate_checks_every_claim() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let (other, other_cptr, other_handle) = add_root(&mut space, root, 11);
        let g0 = claim_dev0(&mut space, &caller_cap, cptr);
        // `other` owns dev1 — a foreign-root claim the edge gets
        // pinned to (the launder shape the gate must see).
        let g_other = space
            .device_claim(&caller_cap, packed(1, 1), other_cptr, 0, 0, 6)
            .expect("claim dev1 for other");
        install_self_cap(&mut space, target, 7, target_handle);
        let bound = space.test_slot_cap(target, 0).expect("bound IoMem");
        ownership::bind_cap(bound.cdt_node, bound.cdt_gen, device1(), g_other)
            .expect("foreign-owned binding pinned to the edge");
        assert_eq!(
            ownership::binding_of(bound.cdt_node, bound.cdt_gen),
            Some((device0(), g0)),
            "the first binding still names dev0"
        );
        space
            .copy_cap_to_cnode_slot(target, 0, 7, 20)
            .expect_err("a foreign-owned member claim confines the edge");
        let _ = other_handle;
    }

    // ── F-2: destination CNode's own root (§1.4) ────────────────────

    /// The hole the ruling names: a bound cap deposited into an
    /// interior CNode that is physically inside ANOTHER domain's
    /// CSpace attributes to that domain — the owner ≠ destination
    /// root, delegation rejected.
    #[test]
    fn r24_8a_bound_cap_into_foreign_interior_cnode_rejected() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _target_handle) = add_root(&mut space, root, 10);
        let (other, _oc, _other_handle) = add_root(&mut space, root, 11);
        claim_dev0(&mut space, &caller_cap, cptr);
        // `interior` lives inside `other`'s CSpace — `other` can walk
        // into it. `target` holds a cap to it (the handed-over interior
        // CNode cap the audit cites).
        let interior = space.test_create_cnode(4).expect("interior CNode");
        let interior_h = space
            .test_handle_for(CapType::CNode, interior)
            .expect("interior handle");
        let interior_cap = Capability::for_object(CapType::CNode, CapRights::ALL, interior_h);
        space
            .test_insert_cap(other, 6, interior_cap.clone())
            .expect("interior in foreign tree");
        space
            .test_insert_cap(target, 9, interior_cap)
            .expect("owner holds a cap to the foreign interior");
        space
            .copy_cap_to_cnode_slot(target, 0, 9, 3)
            .expect_err("bound cap into a foreign interior fails closed");
        assert!(
            space.test_slot_cap(interior, 3).is_none(),
            "nothing landed in the foreign-reachable interior"
        );
    }

    /// The legitimate case stays legal: an interior CNode reachable
    /// only inside the caller's own CSpace still attributes to the
    /// caller's root — intra-domain copy rebinds.
    #[test]
    fn r24_8a_bound_cap_into_own_interior_cnode_allowed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _target_handle) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr);
        let interior = space.test_create_cnode(4).expect("interior CNode");
        let interior_h = space
            .test_handle_for(CapType::CNode, interior)
            .expect("interior handle");
        space
            .test_insert_cap(
                target,
                9,
                Capability::for_object(CapType::CNode, CapRights::ALL, interior_h),
            )
            .expect("interior in own tree");
        space
            .copy_cap_to_cnode_slot(target, 0, 9, 3)
            .expect("same-CSpace interior delegation is legal");
        let child = space.test_slot_cap(interior, 3).expect("deposited cap");
        assert_eq!(
            ownership::binding_of(child.cdt_node, child.cdt_gen),
            Some((device0(), claim_gen)),
            "the child stays bound inside the owning root"
        );
    }

    /// Ambiguity fails closed: an interior CNode reachable from TWO
    /// foreign registered roots attributes to neither — delegation is
    /// rejected outright.
    #[test]
    fn r24_8a_bound_cap_into_shared_interior_fails_closed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _target_handle) = add_root(&mut space, root, 10);
        let (other, _oc, _oh) = add_root(&mut space, root, 11);
        let (third, _tc, _th) = add_root(&mut space, root, 12);
        claim_dev0(&mut space, &caller_cap, cptr);
        let interior = space.test_create_cnode(4).expect("interior CNode");
        let interior_h = space
            .test_handle_for(CapType::CNode, interior)
            .expect("interior handle");
        let interior_cap = Capability::for_object(CapType::CNode, CapRights::ALL, interior_h);
        space
            .test_insert_cap(other, 6, interior_cap.clone())
            .expect("interior in first foreign tree");
        space
            .test_insert_cap(third, 6, interior_cap.clone())
            .expect("interior in second foreign tree");
        space
            .test_insert_cap(target, 9, interior_cap)
            .expect("owner holds a cap to the shared interior");
        let err = space
            .copy_cap_to_cnode_slot(target, 0, 9, 3)
            .expect_err("shared interior is unattributable — fail closed");
        assert!(
            err.contains("multiple CSpace roots"),
            "attribution must be unambiguous, got: {err}"
        );
    }

    /// MOVE under the identical rule — a bound cap moved into a
    /// foreign interior node rejects before the slot moves.
    #[test]
    fn r24_8a_move_bound_cap_into_foreign_interior_rejected() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _th) = add_root(&mut space, root, 10);
        let (other, _oc, _oh) = add_root(&mut space, root, 11);
        claim_dev0(&mut space, &caller_cap, cptr);
        let interior = space.test_create_cnode(4).expect("interior CNode");
        let interior_h = space
            .test_handle_for(CapType::CNode, interior)
            .expect("interior handle");
        let interior_cap = Capability::for_object(CapType::CNode, CapRights::ALL, interior_h);
        space
            .test_insert_cap(other, 6, interior_cap.clone())
            .expect("interior in foreign tree");
        space
            .test_insert_cap(target, 9, interior_cap)
            .expect("owner holds a cap to the foreign interior");
        space
            .move_cap_between_slots(target, 2, 9, 3)
            .expect_err("move into a foreign interior fails closed");
        assert!(
            space.test_slot_cap(target, 2).is_some(),
            "the bound cap never left its slot"
        );
    }

    // ── F-3: IoMem window shape (declare + claim + map) ─────────────

    /// Declare-time shape: unaligned base or non-page-multiple length
    /// fails closed; nonzero page-multiples (incl. non-pow2) declare.
    #[test]
    fn r24_8a_mmio_window_shape_validation() {
        assert_eq!(
            MmioWindow::new(0xFE80_0800, 0x1000).unwrap_err(),
            PlatformError::InvalidProperty,
            "unaligned base rejected"
        );
        assert_eq!(
            MmioWindow::new(0xFE80_0000, 0x800).unwrap_err(),
            PlatformError::InvalidProperty,
            "sub-page length rejected"
        );
        assert_eq!(
            MmioWindow::new(0xFE80_0000, 0x1800).unwrap_err(),
            PlatformError::InvalidProperty,
            "non-multiple length rejected"
        );
        assert_eq!(
            MmioWindow::new(0xFE80_0000, 0).unwrap_err(),
            PlatformError::EmptyInterval,
            "zero length still EmptyInterval"
        );
        // Non-pow2 page multiples are legal shapes at declare time.
        let window = MmioWindow::new(0xFE80_0000, 0x3000).expect("3-page window declares");
        assert_eq!(window.len(), 0x3000);
    }

    /// 33.3 lifted the pow2 gate: a declarable 3-page (non-pow2)
    /// window now mints three per-page `size_bits == 12` IoMem caps.
    /// An unaligned window still never reaches the plan at all.
    #[test]
    fn r24_8a_claim_mints_unmappable_shape_as_pages() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        reset_devices();
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                device0(),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
                InterruptSource::LegacyIsaLine { line: DEV0_IRQ },
            )
            .try_with_mmio_window(DEV0_MMIO_PHYS, 0x3000)
            .expect("non-pow2 page-multiple declares"),
        )
        .expect("dev0 registers");
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(Box::leak(Box::new(tree)));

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
        space
            .device_claim(&caller_cap, packed(1, 0), 0, 10, 0, 5)
            .expect("a page-multiple window claims (33.3: pow2 gate lifted)");
        // Three per-page IoMem caps in declared order, then the
        // handle (the fixture's record carries no IRQ source).
        for p in 0..3usize {
            let cap = space
                .test_slot_cap(root, 10 + p)
                .expect("per-page IoMem cap");
            assert_eq!(cap.cap_type, CapType::IoMem);
            let frame = space
                .frame_object(cap.object_ref)
                .expect("claim-minted frame");
            assert_eq!(frame.size_bits(), crate::syscall::FRAME_OBJECT_SIZE_BITS_4K);
            assert_eq!(
                frame.phys_base().as_u64(),
                DEV0_MMIO_PHYS + p as u64 * 0x1000
            );
        }
        assert_eq!(
            space.test_slot_cap(root, 13).map(|c| c.cap_type),
            Some(CapType::VirtioDevice),
            "the device handle trails the page run"
        );
    }

    /// The map path guards alignment at the syscall arm and masks the
    /// phys field at the PTE write — low bits can never contaminate
    /// PTE flags. Source pin (the map path itself needs a live
    /// VSpace + page tables — no host fixture).
    #[test]
    fn r24_8a_map_path_phys_alignment_guards_wired() {
        let vmm = crate::source_pins::read_anchor("kernel/src/mm/vmm.rs");
        let flat: String = vmm.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            flat.contains("phys.as_u64()&0xFFF!=0"),
            "vmm.rs: map_page_no_flush must reject an unaligned phys base"
        );
        assert!(
            flat.contains("pt.entries[pt_idx]=(phys.as_u64()&PTE_ADDR_MASK)|flags.bits()"),
            "vmm.rs: the PTE write must mask phys to the address field"
        );
        let dispatch = crate::source_pins::read_anchor("kernel/src/syscall/mod.rs");
        let dflat: String = dispatch.chars().filter(|c| !c.is_whitespace()).collect();
        // G8: the guard strengthened to the frame's own granularity —
        // the mask is (1<<size_bits)-1, which covers the 4 KiB case and
        // refuses a sub-2 MiB-aligned huge base.
        assert!(
            dflat.contains("frame_phys.as_u64()&((1u64<<frame_obj.size_bits())-1)!=0"),
            "mod.rs: SYS_VSPACE_MAP_FRAME must guard frame phys alignment"
        );
    }

    // ── F-4: resolved-cap liveness on metadata verbs ────────────────

    /// A cap whose CDT edge died after install is a corpse in its
    /// slot: the cptr walk resolves NOTHING for it (the liveness check
    /// inside `lookup_slot_cap` every metadata verb funnels through),
    /// and `cap_usable` agrees — `kill_claim_edges` corpses can never
    /// resolve.
    #[test]
    fn r24_8a_corpse_cap_never_resolves() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let ut = install_foreign_untyped(&mut space, root, 30, UNDECLARED_PHYS, 20);
        let cap = retype_iomem(&mut space, root, ut, 40);
        assert!(
            space.lookup_slot_cap(root, 40).is_some(),
            "precondition: the live cap resolves"
        );
        // Kill the edge out from under the slot — the Phase-A corpse
        // shape (sweep has not run; the cap object still names a live
        // frame). The installed cap's stamped edge is the real kill
        // point (the constructor copy carries no edge).
        let stored = space.test_slot_cap(root, 40).expect("installed cap");
        CDT.lock().revoke(stored.cdt_node);
        assert!(
            space.lookup_slot_cap(root, 40).is_none(),
            "an edge-dead cap resolves exactly like an empty slot"
        );
        assert!(
            !space.cap_usable(&stored),
            "use-side liveness sees the dead edge"
        );
        let _ = caller_cap;
        let _ = cap;
    }

    /// The walk-level pin: a dead interior CNode cap terminates the
    /// walk — deeper cptrs resolve nothing through the corpse.
    #[test]
    fn r24_8a_dead_intermediate_cnode_stops_walk() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _caller_cap) = fresh_space();
        let interior = space.test_create_cnode(4).expect("interior CNode");
        let interior_h = space
            .test_handle_for(CapType::CNode, interior)
            .expect("interior handle");
        let interior_cap = Capability::for_object(CapType::CNode, CapRights::ALL, interior_h);
        space
            .test_insert_cap(root, 9, interior_cap.clone())
            .expect("interior in root");
        assert!(
            space.lookup_slot_cap(root, 9).is_some(),
            "precondition: interior cap resolves"
        );
        let stored = space.test_slot_cap(root, 9).expect("installed interior cap");
        CDT.lock().revoke(stored.cdt_node);
        assert!(
            space.lookup_slot_cap(root, 9).is_none(),
            "an edge-dead CNode cap resolves nothing"
        );
    }

    // ── F-5: claim DeviceHandle rights (§4 row 13) ──────────────────

    /// The claim-installed VirtioDevice handle carries the fixed
    /// R|W|G|V mask — identical to the SYS_VIRTIO_BIND mint — not ALL.
    #[test]
    fn r24_8a_claim_device_handle_rights_fixed_rwgv() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _th) = add_root(&mut space, root, 10);
        claim_dev0(&mut space, &caller_cap, cptr);
        // dev0: IoMem@0, Interrupt@1, DeviceHandle@2.
        let handle = space.test_slot_cap(target, 2).expect("device handle cap");
        assert_eq!(handle.cap_type, CapType::VirtioDevice);
        assert_eq!(
            handle.rights,
            CapRights::RWG | CapRights::REVOKE,
            "claim-installed handle is stamped R|W|G|V (§4 row 13)"
        );
        assert!(
            !handle.has_right(CapRights::EXECUTE),
            "EXECUTE is never legal on the device handle"
        );
    }

    // ── F-6: VIRTIO_BIND SystemManager gate (§2.4 hardening) ────────

    /// Claim-equivalence: the caller root must carry the SystemManager
    /// profile — a Minimal domain cannot bind a handoff-table device.
    #[test]
    fn r24_8a_virtio_bind_requires_system_manager_profile() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _caller_cap) = fresh_space();
        let (other, _oc, other_handle) = add_root(&mut space, root, 11);
        install_self_cap(&mut space, other, 0, other_handle);
        let handle = register_device(
            crate::virtio_tests::handoff::create_mock_device(),
            crate::virtio_tests::handoff::create_mock_authority(),
            crate::virtio_tests::handoff::create_broker_mmio_grant(),
            VIRTIO_DEV_BDF,
        )
        .expect("device registration");
        let err = space
            .bind_virtio_to_cnode_slot(
                crate::cnode_h(&space, other),
                0,
                20,
                handle,
                CapRights::RW | CapRights::REVOKE,
            )
            .expect_err("Minimal root cannot virtio-bind");
        assert!(
            err.contains("SystemManager"),
            "the §2.4 gate fires, got: {err}"
        );
        // The gate fires BEFORE ownership/latch mutation — a retry
        // from a privileged root still binds.
        space
            .bind_virtio_to_cnode_slot(
                crate::cnode_h(&space, root),
                0,
                20,
                handle,
                CapRights::RW | CapRights::REVOKE,
            )
            .expect("SystemManager caller binds");
        let root_handle = crate::cnode_h(&space, root);
        assert_eq!(
            ownership::owner_of(&virtio_device_id()),
            Some((1, pack_owner_root(root_handle.id, root_handle.generation))),
            "ownership lands under the destination root"
        );
    }
}
