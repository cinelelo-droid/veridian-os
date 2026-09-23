//! Phase 24.4 — the R0.8 ownership gates (contract §1.3/§1.4/§5).
//!
//! Behavioral pins over the path-included `CapabilitySpace`:
//! - RETYPE→IoMem over a *declared* MMIO window requires the caller's
//!   root to own the device under the live claim generation; undeclared
//!   foreign ranges are unaffected (row 3 / INV-DD-12).
//! - COPY/MINT/MOVE of a bound device-resource cap stays inside its
//!   OwningRoot's CSpace — a registered-root destination resolves its
//!   own root, an interior CNode resolves the caller's (rows 7/21/22).
//! - IPC deposit applies the identical rule to `receiver_root` and
//!   rebinds each deposited child (rows 1/33/34, F-23-01).
//! - `interrupt_singleton_line` carries the §5 singleton rule the
//!   INTERRUPT_BIND/IRQ_ACK dispatch arms enforce.
//! - VIRTIO_BIND is claim-equivalent: it records ownership under a fresh
//!   generation keyed to the destination root and binds the minted
//!   handle (row 47).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::pci::device::Bdf;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DECLARED_DEVICE_NAMESPACE, DeviceId, DeviceTree, DeviceType, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership::{self, ClaimRecordState, pack_owner_root};
    use crate::virtio::handoff::{register_device, reset_devices};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// Mirror of the wiring.rs authored device (id 0): one MMIO page at
    /// `0xFE80_0000`, one ISA singleton, no DMA scope.
    const DEV0_MMIO_PHYS: u64 = 0xFE80_0000;
    const DEV0_IRQ: u16 = 11;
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
        handle: crate::cap::capability::ObjectHandle,
    ) {
        space
            .test_insert_cap(
                root,
                slot,
                Capability::for_object(CapType::CNode, CapRights::ALL, handle),
            )
            .expect("self cap");
    }

    // ── Gate (a): RETYPE→IoMem declared-range (row 3 / §1.3) ────────

    /// A declared-window retype from a root that does NOT own the
    /// device fails closed — the untyped's watermark never moves.
    #[test]
    fn retype_iomem_over_declared_window_rejected_for_non_owner() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _h) = add_root(&mut space, root, 10);
        claim_dev0(&mut space, &caller_cap, cptr);
        // `root` (SystemManager) does not own dev0 — `target` does.
        let ut = install_foreign_untyped(&mut space, root, 30, DEV0_MMIO_PHYS, 20);
        let root_handle = crate::cnode_h(&space, root);
        let err = space
            .retype_into_slot(
                root_handle,
                crate::untyped_h(&space, ut),
                CapRights::ALL,
                40,
                CapType::IoMem,
                12,
                1,
                space.test_untyped_cap_edge(ut))
            .expect_err("declared-window retype must be owner-gated");
        assert!(
            err.contains("declared device window"),
            "gate error text, got: {err}"
        );
        let _ = target;
    }

    /// The OwningRoot itself may retype over its declared window — the
    /// SystemManager claims dev0 into its own root, then retypes.
    #[test]
    fn retype_iomem_over_declared_window_allowed_for_owner() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        // Self-claim: target cptr 0 is the root's own self cap — the
        // window lands at slots 10.. and `root` becomes OwningRoot.
        let claim_gen = space
            .device_claim(&caller_cap, packed(1, 0), 0, 10, 0, 5)
            .expect("self-claim dev0");
        assert_eq!(claim_gen, 1);
        let ut = install_foreign_untyped(&mut space, root, 30, DEV0_MMIO_PHYS, 20);
        let root_handle = crate::cnode_h(&space, root);
        space
            .retype_into_slot(
                root_handle,
                crate::untyped_h(&space, ut),
                CapRights::ALL,
                40,
                CapType::IoMem,
                12,
                1,
                space.test_untyped_cap_edge(ut))
            .expect("owner may retype over its declared window");
    }

    /// Undeclared foreign ranges are unaffected by the gate (INV-DD-12)
    /// — the same retype that a pre-gate kernel allowed still succeeds
    /// with the inventory populated.
    #[test]
    fn retype_iomem_undeclared_foreign_range_unaffected() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (_t, cptr, _h) = add_root(&mut space, root, 10);
        claim_dev0(&mut space, &caller_cap, cptr);
        let ut = install_foreign_untyped(&mut space, root, 30, UNDECLARED_PHYS, 20);
        let root_handle = crate::cnode_h(&space, root);
        space
            .retype_into_slot(
                root_handle,
                crate::untyped_h(&space, ut),
                CapRights::ALL,
                40,
                CapType::IoMem,
                12,
                1,
                space.test_untyped_cap_edge(ut))
            .expect("undeclared range stays retype-legal");
    }

    /// Once the live generation ends the gate closes again — a retype
    /// over the declared window after release is rejected even by the
    /// former owner.
    #[test]
    fn retype_iomem_over_declared_window_rejected_after_release() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let claim_gen = space
            .device_claim(&caller_cap, packed(1, 0), 0, 10, 0, 5)
            .expect("self-claim dev0");
        assert!(ownership::release_ownership(&device0(), claim_gen));
        let ut = install_foreign_untyped(&mut space, root, 30, DEV0_MMIO_PHYS, 20);
        let root_handle = crate::cnode_h(&space, root);
        space
            .retype_into_slot(
                root_handle,
                crate::untyped_h(&space, ut),
                CapRights::ALL,
                40,
                CapType::IoMem,
                12,
                1,
                space.test_untyped_cap_edge(ut))
            .expect_err("no live generation — the declared window is gated again");
    }

    // ── Gate (b): COPY/MINT/MOVE ownership (rows 7/21/22 / §1.4) ────

    /// Legal intra-domain COPY: the owner copies its bound IoMem cap
    /// inside its own root — the derived child keeps the binding.
    #[test]
    fn copy_bound_cap_within_owning_root_rebinds_child() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, 7, target_handle);
        // Bound IoMem at target slot 0 → copy into slot 20 via self cap.
        space
            .copy_cap_to_cnode_slot(target, 0, 7, 20)
            .expect("intra-domain copy is legal");
        let child = space.test_slot_cap(target, 20).expect("copied cap");
        assert_eq!(
            ownership::binding_of(child.cdt_node, child.cdt_gen),
            Some((device0(), claim_gen)),
            "the derived child keeps the device binding"
        );
    }

    /// MINT under the same rule — a rights-reduced derivation also
    /// propagates the binding to the child.
    #[test]
    fn mint_bound_cap_within_owning_root_rebinds_child() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, 7, target_handle);
        space
            .mint_cap_to_cnode_slot(target, 0, 7, 20, CapRights::RW, 0)
            .expect("intra-domain mint is legal");
        let child = space.test_slot_cap(target, 20).expect("minted cap");
        assert_eq!(child.cap_type, CapType::IoMem);
        assert_eq!(
            ownership::binding_of(child.cdt_node, child.cdt_gen),
            Some((device0(), claim_gen)),
            "the minted child keeps the device binding"
        );
    }

    /// The launder scenario the gate exists for: a bound cap that lands
    /// in a NON-owner root cannot be delegated further — the bound cap
    /// is recognized wherever it sits.
    #[test]
    fn copy_bound_cap_from_non_owning_root_rejected() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _th) = add_root(&mut space, root, 10);
        let (other, _cp2, other_handle) = add_root(&mut space, root, 11);
        claim_dev0(&mut space, &caller_cap, cptr);
        let bound = space.test_slot_cap(target, 0).expect("bound IoMem");
        // Simulate a laundered cap present in `other`'s root.
        space
            .test_insert_cap(other, 0, bound)
            .expect("laundered cap insert");
        install_self_cap(&mut space, other, 7, other_handle);
        space
            .copy_cap_to_cnode_slot(other, 0, 7, 20)
            .expect_err("delegation outside the owning root fails closed");
    }

    /// §1.4's literal reading: an owner cannot push a bound cap into a
    /// DIFFERENT registered root — the destination's root is itself, not
    /// the caller's CSpace.
    #[test]
    fn copy_bound_cap_into_other_registered_root_rejected() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _th) = add_root(&mut space, root, 10);
        let (other, _cp2, other_handle) = add_root(&mut space, root, 11);
        claim_dev0(&mut space, &caller_cap, cptr);
        // `target` (the owner) holds a CNode cap to `other`'s root at
        // slot 8 — copying the bound cap there would install it in
        // `other`'s domain.
        space
            .test_insert_cap(
                target,
                8,
                Capability::for_object(CapType::CNode, CapRights::ALL, other_handle),
            )
            .expect("foreign root cap in owner space");
        space
            .copy_cap_to_cnode_slot(target, 0, 8, 20)
            .expect_err("destination root is `other`, not the owner — reject");
        assert!(
            space.test_slot_cap(other, 20).is_none(),
            "nothing may land in the foreign root"
        );
    }

    /// MOVE under the identical rule — legal inside the owning root,
    /// rejected from a non-owning root.
    #[test]
    fn move_bound_cap_stays_inside_owning_root() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let (other, _cp2, other_handle) = add_root(&mut space, root, 11);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, 7, target_handle);
        // Legal: move the bound handle cap within the owner's root.
        space
            .move_cap_between_slots(target, 2, 7, 20)
            .expect("intra-domain move is legal");
        let moved = space.test_slot_cap(target, 20).expect("moved cap");
        assert_eq!(moved.cap_type, CapType::VirtioDevice);
        assert_eq!(
            ownership::binding_of(moved.cdt_node, moved.cdt_gen),
            Some((device0(), claim_gen)),
            "the binding travels with the moved cap"
        );
        // Rejected: a bound cap laundered into `other` cannot move on.
        let bound = space.test_slot_cap(target, 0).expect("bound IoMem");
        space
            .test_insert_cap(other, 0, bound)
            .expect("laundered cap insert");
        install_self_cap(&mut space, other, 7, other_handle);
        space
            .move_cap_between_slots(other, 0, 7, 21)
            .expect_err("move outside the owning root fails closed");
    }

    /// A bound cap whose generation went stale (device released and
    /// re-claimed at a new generation) is not delegable even inside the
    /// owning root — `bound_gen != live_gen` fails closed.
    #[test]
    fn copy_bound_cap_with_stale_generation_rejected() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, 7, target_handle);
        // Simulate reclaim: release gen, grant a fresh generation to the
        // same owner — the installed cap's binding is now stale.
        assert!(ownership::release_ownership(&device0(), claim_gen));
        let claim_gen2 = ownership::allocate_claim_generation().expect("fresh gen");
        ownership::grant_ownership(
            device0(),
            claim_gen2,
            pack_owner_root(target_handle.id, target_handle.generation),
        )
        .expect("re-grant");
        space
            .copy_cap_to_cnode_slot(target, 0, 7, 20)
            .expect_err("stale-generation binding must not delegate");
    }

    /// An unbound cap is not a device-resource cap — delegation is
    /// unaffected by the gate.
    #[test]
    fn unbound_cap_delegation_unaffected() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        claim_dev0(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, target, 7, target_handle);
        space
            .test_insert_cap(
                target,
                15,
                Capability::new(CapType::Endpoint, CapRights::ALL, 99),
            )
            .expect("plain endpoint");
        space
            .copy_cap_to_cnode_slot(target, 15, 7, 20)
            .expect("unbound caps delegate freely");
    }

    // ── Gate (c): IPC deposit ownership (rows 1/33/34 / §1.4 C1) ────

    /// A bound cap deposits into the receiver's CSpace only when the
    /// receiver root is the OwningRoot — the deposited child rebinds.
    #[test]
    fn ipc_deposit_bound_cap_only_into_owning_root() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, target_handle) = add_root(&mut space, root, 10);
        let (other, _cp2, other_handle) = add_root(&mut space, root, 11);
        let claim_gen = claim_dev0(&mut space, &caller_cap, cptr);
        let bound = space.test_slot_cap(target, 0).expect("bound IoMem");

        // Non-owner receiver — rejected pre-commit, nothing deposited.
        let caps = [Some(bound.clone()), None, None];
        space
            .deposit_ipc_caps_transactional(other_handle, &caps, 1)
            .expect_err("deposit into a non-owning root fails closed");

        // Owner receiver — deposits and the child keeps the binding.
        let (slots, n) = space
            .deposit_ipc_caps_transactional(target_handle, &caps, 1)
            .expect("deposit into the owning root is legal");
        assert_eq!(n, 1);
        let deposited = space
            .test_slot_cap(target, slots[0] as usize)
            .expect("deposited cap");
        assert_eq!(
            ownership::binding_of(deposited.cdt_node, deposited.cdt_gen),
            Some((device0(), claim_gen)),
            "the deposited child keeps the device binding"
        );
    }

    /// An unbound cap transfers freely — the IPC gate does not change
    /// the pre-existing path.
    #[test]
    fn ipc_deposit_unbound_cap_unaffected() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _th) = add_root(&mut space, root, 10);
        let (other, _cp2, other_handle) = add_root(&mut space, root, 11);
        claim_dev0(&mut space, &caller_cap, cptr);
        install_self_cap(&mut space, other, 7, other_handle);
        let plain = Capability::for_object(
            CapType::CNode,
            CapRights::ALL,
            space
                .test_handle_for(CapType::CNode, target)
                .expect("target handle"),
        );
        let caps = [Some(plain), None, None];
        space
            .deposit_ipc_caps_transactional(other_handle, &caps, 1)
            .expect("unbound caps deposit freely");
    }

    // ── Gate (d): §5 singleton rule (rows 32/36) ─────────────────────

    /// The helper both dispatch arms consult: `start == end` yields the
    /// line, a multi-line range yields `None` — the claim's encoding is
    /// the only legal bind/ack shape.
    #[test]
    fn interrupt_singleton_line_accepts_only_singletons() {
        let singleton = Capability::new(CapType::Interrupt, CapRights::ALL, (11u64 << 16) | 11);
        assert_eq!(singleton.interrupt_singleton_line(), Some(11));
        let range = Capability::new(CapType::Interrupt, CapRights::ALL, (7u64 << 16) | 3);
        assert_eq!(range.interrupt_singleton_line(), None);
        // The boot-installed global cap is a range — it must be
        // mint-subdivided before bind/ack (contract's prescribed path).
        let global = Capability::new(CapType::Interrupt, CapRights::ALL, 0xFF0000);
        assert_eq!(global.interrupt_singleton_line(), None);
        // Line 0 encodes as object_ref 0 — still a legal singleton.
        let line0 = Capability::new(CapType::Interrupt, CapRights::ALL, 0);
        assert_eq!(line0.interrupt_singleton_line(), Some(0));
    }

    // ── Gate (e): VIRTIO_BIND ownership (row 47 / §1.3) ─────────────

    /// VIRTIO_BIND is claim-equivalent: ownership lands on the device
    /// under a fresh generation keyed to the destination root, and the
    /// installed handle carries the binding.
    #[test]
    fn virtio_bind_records_ownership_and_binds_cap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let handle = register_device(
            crate::virtio_tests::handoff::create_mock_device(),
            crate::virtio_tests::handoff::create_mock_authority(),
            crate::virtio_tests::handoff::create_broker_mmio_grant(),
            VIRTIO_DEV_BDF,
        )
        .expect("device registration");
        // Bind into the caller's own root (self cap at slot 0, dest 20).
        space
            .bind_virtio_to_cnode_slot(
                crate::cnode_h(&space, root),
                0,
                20,
                handle,
                CapRights::RW | CapRights::REVOKE,
            )
            .expect("virtio bind");
        let root_handle = crate::cnode_h(&space, root);
        assert_eq!(
            ownership::owner_of(&virtio_device_id()),
            Some((1, pack_owner_root(root_handle.id, root_handle.generation))),
            "bind records ownership under a fresh generation"
        );
        let cap = space.test_slot_cap(root, 20).expect("installed handle");
        assert_eq!(cap.cap_type, CapType::VirtioDevice);
        assert_eq!(
            ownership::binding_of(cap.cdt_node, cap.cdt_gen),
            Some((virtio_device_id(), 1)),
            "the bound handle carries the device binding"
        );
        let _ = caller_cap;
    }

    /// A second bind against an already-recorded device fails closed —
    /// the row's "owned by another root" plus §1.5's one-live-generation
    /// exclusivity (same-root repeats are equally impossible).
    #[test]
    fn virtio_bind_rejects_already_owned_device() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, _caller_cap) = fresh_space();
        let h1 = register_device(
            crate::virtio_tests::handoff::create_mock_device(),
            crate::virtio_tests::handoff::create_mock_authority(),
            crate::virtio_tests::handoff::create_broker_mmio_grant(),
            VIRTIO_DEV_BDF,
        )
        .expect("first registration");
        let h2 = register_device(
            crate::virtio_tests::handoff::create_mock_device(),
            crate::virtio_tests::handoff::create_mock_authority(),
            crate::virtio_tests::handoff::create_broker_mmio_grant(),
            VIRTIO_DEV_BDF,
        )
        .expect("second registration (same BDF, distinct handle)");
        let root_handle = crate::cnode_h(&space, root);
        space
            .bind_virtio_to_cnode_slot(
                root_handle,
                0,
                20,
                h1,
                CapRights::RW | CapRights::REVOKE,
            )
            .expect("first bind records ownership");
        space
            .bind_virtio_to_cnode_slot(
                root_handle,
                0,
                21,
                h2,
                CapRights::RW | CapRights::REVOKE,
            )
            .expect_err("a recorded device cannot be bound again");
        // And the mint-once latch is untouched by the ownership reject —
        // h2's entry stays bindable for a post-release world.
    }
}
