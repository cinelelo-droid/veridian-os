//! Phase 24.3 — `SYS_DEVICE_CLAIM` behavioral pins (R0.8 §2 / R0_E1
//! §3.7 row 70).
//!
//! REAL behavioral tests over the path-included `CapabilitySpace`: the
//! claim op runs end-to-end against the authored `CLAIM_TEST_DEVICE_TREE`
//! inventory — decode, SystemManager gate, §2.6 lifecycle matrix, atomic
//! window install under the `BROKER_FACING` anchor, ownership + binding
//! publication, generation allocation, and the anchor-revoke cascade.
//!
//! Fixture semantics that matter for fidelity:
//! - the caller root cap and the target CNode cap are stamped
//!   `Capability::for_object` (generation-exact, like production mints) —
//!   `root_profile` and `cap_usable` both resolve real generations.
//! - every test re-seats `ownership::reset_ownership()` so the claim
//!   generation allocator restarts at 1 and no cross-test record leaks.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        CapabilitySpace, ClaimError, ClaimTarget, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE,
        decode_claim_target,
    };
    use crate::mm::pmm::PMM;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        AUTHORITY_RECORD_NAMESPACE, AuthorityGrantClass, AuthorityRecord,
        DECLARED_DEVICE_NAMESPACE, DeviceId, DeviceScope, DeviceTree, DeviceType, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership::{self, ClaimRecordState, pack_owner_root};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// Mirror of the wiring.rs authored device (id 0): one MMIO page,
    /// one ISA singleton, no DMA scope — install window = IoMem +
    /// Interrupt + VirtioDevice handle (3 caps).
    const DEV0_MMIO_PHYS: u64 = 0xFE80_0000;
    const DEV0_IRQ: u16 = 11;
    /// Device id 1 adds a DMA scope — window = IoMem + Authority +
    /// handle (3 caps).
    const DEV1_MMIO_PHYS: u64 = 0xFE81_0000;
    /// A PCI-BDF device so namespace-0 claims resolve.
    const PCI_BDF_ID: u64 = (0x40 << 16) | (0x12 << 11) | (3 << 8);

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

    /// The claim inventory: two declared platform devices, one PCI
    /// device, one VmHosting authority record.
    fn authored_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 0),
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
        let dev1_id = DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 1);
        tree.register_device(
            PlatformDevice::new(
                dev1_id,
                DeviceType::Generic(0x11),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(DEV1_MMIO_PHYS, 0x1000) // 26.5: one-page claimable shape
            .expect("mmio window")
            .with_dma_scope(DeviceScope::exact(dev1_id)),
        )
        .expect("dev1 registers");
        tree.register_device(
            PlatformDevice::new(
                DeviceId::pci(PciBdf::new(0, 0x40, 0x12, 3).expect("bdf")),
                DeviceType::Generic(0x12),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(0xFE82_0000, 0x1000)
            .expect("mmio window"),
        )
        .expect("pci device registers");
        tree.register_authority_record(AuthorityRecord::new(
            0,
            AuthorityGrantClass::VmHosting,
        ))
        .expect("authority record registers");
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

    /// SystemManager caller root; `cdt_capacity` lets one test starve
    /// the CDT deterministically for the mid-install rollback pin.
    fn fresh_space(cdt_capacity: usize) -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(cdt_capacity);
        PMM.lock().reset();
        ownership::reset_ownership();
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
        // Generation-exact self cap — production callers carry the
        // stamped generation (profile lookup is (id, gen)-exact).
        let caller_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);
        space
            .test_insert_cap(root, 0, caller_cap.clone())
            .expect("root self cap");
        (space, root, caller_cap)
    }

    /// A Minimal-profile CSpace root the claim may target — the
    /// driver-domain root shape. Returns `(cnode_id, cptr_in_caller)`.
    fn add_target_root(space: &mut CapabilitySpace, caller_root: u64) -> (u64, u64) {
        let target = space.test_create_cnode(4).expect("target CNode");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        space
            .register_root_profile(target_handle, RootCspaceProfile::Minimal)
            .expect("target profile registers");
        let cptr = 10;
        space
            .test_insert_cap(
                caller_root,
                cptr,
                Capability::for_object(CapType::CNode, CapRights::ALL, target_handle),
            )
            .expect("target CNode cap in caller root");
        (target, cptr as u64)
    }

    fn device0() -> DeviceId {
        DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 0)
    }

    // ── Decode pins (pure) ──────────────────────────────────────────

    /// Bits 55:48 are reserved-zero; namespaces ≥3 are out of contract.
    #[test]
    fn decode_rejects_reserved_bits_and_unknown_namespaces() {
        assert_eq!(
            decode_claim_target(packed(1, 0) | (1 << 48)),
            Err(ClaimError::Invalid(
                "claim target reserved bits 55:48 are non-zero"
            ))
        );
        assert_eq!(
            decode_claim_target(packed(3, 0)),
            Err(ClaimError::Invalid("claim target namespace is unknown"))
        );
        assert_eq!(
            decode_claim_target(packed(255, 0)),
            Err(ClaimError::Invalid("claim target namespace is unknown"))
        );
    }

    /// A PCI id with non-contract bits (bits 0..8 or 24..47 set) is
    /// malformed, not "device not found" — fail closed at decode.
    #[test]
    fn decode_rejects_malformed_pci_id() {
        assert!(matches!(
            decode_claim_target(packed(0, PCI_BDF_ID | 0x1)),
            Err(ClaimError::Invalid(_))
        ));
        assert!(matches!(
            decode_claim_target(packed(0, PCI_BDF_ID | (1 << 24))),
            Err(ClaimError::Invalid(_))
        ));
        // The dev/fn fields are masked at extraction, so the full
        // 24-bit bus.dev.fn space decodes (bits 0:8 stay zero by
        // construction); id bits above 23 remain non-contract.
        assert_eq!(
            decode_claim_target(packed(0, 0xFF_FF00)),
            Ok(ClaimTarget::Device(DeviceId::pci(
                PciBdf::new(0, 0xFF, 0x1F, 7).unwrap()
            )))
        );
    }

    #[test]
    fn decode_accepts_all_three_namespaces() {
        assert_eq!(
            decode_claim_target(packed(0, PCI_BDF_ID)),
            Ok(ClaimTarget::Device(DeviceId::pci(
                PciBdf::new(0, 0x40, 0x12, 3).unwrap()
            )))
        );
        assert_eq!(
            decode_claim_target(packed(1, 7)),
            Ok(ClaimTarget::Device(DeviceId::platform(
                DECLARED_DEVICE_NAMESPACE,
                7
            )))
        );
        assert_eq!(decode_claim_target(packed(2, 0)), Ok(ClaimTarget::Authority(0)));
    }

    // ── Gate + lifecycle pins ───────────────────────────────────────

    /// §2.4: the caller gate is the SystemManager root profile — a
    /// Minimal root gets CLAIM_INVALID, not a generic plumbing error.
    #[test]
    fn claim_rejects_non_systemmanager_caller() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space(2048);
        let minimal_root = space.test_create_cnode(4).expect("minimal root");
        let minimal_handle = space
            .test_handle_for(CapType::CNode, minimal_root)
            .expect("handle");
        space
            .register_root_profile(minimal_handle, RootCspaceProfile::Minimal)
            .expect("minimal profile");
        let minimal_cap = Capability::for_object(CapType::CNode, CapRights::ALL, minimal_handle);
        let err = space
            .device_claim(&minimal_cap, packed(1, 0), 0, 0, 0, 5)
            .expect_err("Minimal caller must not claim");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_CLAIM_INVALID
        );
        let _ = (root, caller_cap);
    }

    /// §2.2/access field: only 0/1 are contract encodings.
    #[test]
    fn claim_rejects_out_of_contract_access() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, _root, caller_cap) = fresh_space(2048);
        let (_target, cptr) = add_target_root(&mut space, _root);
        let err = space
            .device_claim(&caller_cap, packed(1, 0), cptr, 0, 2, 5)
            .expect_err("access=2 is out of contract");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_CLAIM_INVALID
        );
    }

    /// An absent inventory record is DEVICE_UNKNOWN — for a platform id
    /// nobody declared, an authority-record id, and a PCI BDF.
    #[test]
    fn claim_reports_unknown_records() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space(2048);
        let (_target, cptr) = add_target_root(&mut space, root);
        for target in [
            packed(1, 99),
            packed(2, 99),
            packed(0, (0x80 << 16) | (4 << 11) | (1 << 8)),
        ] {
            let err = space
                .device_claim(&caller_cap, target, cptr, 0, 0, 5)
                .expect_err("absent record must be DEVICE_UNKNOWN");
            assert_eq!(
                err.as_return_code(),
                crate::syscall::SYS_ERR_DEVICE_UNKNOWN,
                "target {target:#x}"
            );
        }
    }

    /// Target-CNode plumbing failures map to u64::MAX (cptr names an
    /// empty slot); a resolved CNode that is NOT a registered CSpace
    /// root maps to CLAIM_INVALID (no contract-defined OwningRoot).
    #[test]
    fn claim_distinguishes_plumbing_from_non_root_target() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space(2048);
        // cptr 10 is empty in the caller root.
        let err = space
            .device_claim(&caller_cap, packed(1, 0), 10, 0, 0, 5)
            .expect_err("empty cptr must fail");
        assert_eq!(err.as_return_code(), u64::MAX);

        // A CNode with no registered root profile.
        let bare = space.test_create_cnode(4).expect("bare cnode");
        let bare_handle = space
            .test_handle_for(CapType::CNode, bare)
            .expect("bare handle");
        space
            .test_insert_cap(
                root,
                10,
                Capability::for_object(CapType::CNode, CapRights::ALL, bare_handle),
            )
            .expect("bare cnode cap");
        let err = space
            .device_claim(&caller_cap, packed(1, 0), 10, 0, 0, 5)
            .expect_err("non-root target must fail");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_CLAIM_INVALID
        );
    }

    /// Occupied window slots and occupied/unusable anchor slots are the
    /// ABI row's "bad slot window / unusable anchor slot" → CLAIM_INVALID.
    #[test]
    fn claim_rejects_occupied_window_and_anchor() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space(2048);
        let (target, cptr) = add_target_root(&mut space, root);
        // Occupy window slot 1 in the target.
        space
            .test_insert_cap(
                target,
                1,
                Capability::new(CapType::Endpoint, CapRights::ALL, 1),
            )
            .expect("occupant");
        let err = space
            .device_claim(&caller_cap, packed(1, 0), cptr, 0, 0, 5)
            .expect_err("occupied window slot must fail");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_CLAIM_INVALID
        );
        // Occupy the anchor slot in the caller root; a second claim at a
        // different base still fails on the anchor.
        space
            .test_insert_cap(
                root,
                5,
                Capability::new(CapType::Endpoint, CapRights::ALL, 2),
            )
            .expect("anchor occupant");
        let err = space
            .device_claim(&caller_cap, packed(1, 0), cptr, 8, 0, 5)
            .expect_err("occupied anchor slot must fail");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_CLAIM_INVALID
        );
    }

    // ── Install semantics ───────────────────────────────────────────

    /// The happy path: §2.2 window order, anchor placement, ownership
    /// record, and a cap binding on EVERY installed identity.
    #[test]
    fn claim_installs_window_under_anchor() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space(2048);
        let (target, cptr) = add_target_root(&mut space, root);
        let claim_gen = space
            .device_claim(&caller_cap, packed(1, 0), cptr, 0, 0, 5)
            .expect("claim succeeds");
        assert_eq!(claim_gen, 1, "first claim generation starts at 1");

        // §2.2 window order: IoMem, Interrupt, DeviceHandle.
        let mmio = space.test_slot_cap(target, 0).expect("IoMem cap");
        assert_eq!(mmio.cap_type, CapType::IoMem);
        let irq = space.test_slot_cap(target, 1).expect("Interrupt cap");
        assert_eq!(irq.cap_type, CapType::Interrupt);
        assert_eq!(
            irq.object_ref,
            (DEV0_IRQ as u64) << 16 | DEV0_IRQ as u64,
            "singleton encoding (end<<16|start)"
        );
        let handle = space.test_slot_cap(target, 2).expect("device handle");
        assert_eq!(handle.cap_type, CapType::VirtioDevice);

        // Anchor: Authority(BROKER_FACING) at the caller's anchor slot.
        let anchor = space.test_slot_cap(root, 5).expect("anchor cap");
        assert_eq!(anchor.cap_type, CapType::Authority);
        assert_eq!(anchor.object_ref, 3, "BROKER_FACING grant class");
        assert_eq!(anchor.rights, CapRights::RW);

        // Ownership: live record keyed to the TARGET's root handle.
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        assert_eq!(
            ownership::claim_state(&device0()),
            Some(ClaimRecordState::Live)
        );
        assert_eq!(
            ownership::owner_of(&device0()),
            Some((
                claim_gen,
                pack_owner_root(target_handle.id, target_handle.generation)
            ))
        );

        // Every installed cap + the anchor binds (device, gen).
        for cap in [mmio, irq, handle, anchor] {
            assert_eq!(
                ownership::binding_of(cap.cdt_node, cap.cdt_gen),
                Some((device0(), claim_gen)),
                "cap {:?} must carry the claim binding",
                cap.cap_type
            );
        }
    }

    /// A DMA-scoped device installs the DEVICE_DMA authority in the
    /// contract order: IoMem, Authority(2), DeviceHandle.
    #[test]
    fn claim_installs_dma_authority() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space(2048);
        let (target, cptr) = add_target_root(&mut space, root);
        space
            .device_claim(&caller_cap, packed(1, 1), cptr, 0, 0, 5)
            .expect("claim succeeds");
        assert_eq!(
            space.test_slot_cap(target, 0).map(|c| c.cap_type),
            Some(CapType::IoMem)
        );
        let dma = space.test_slot_cap(target, 1).expect("dma authority");
        assert_eq!(dma.cap_type, CapType::Authority);
        assert_eq!(dma.object_ref, 2, "DEVICE_DMA grant class");
        assert_eq!(
            space.test_slot_cap(target, 2).map(|c| c.cap_type),
            Some(CapType::VirtioDevice)
        );
        assert_eq!(
            ownership::claim_state(&DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 1)),
            Some(ClaimRecordState::Live)
        );
    }

    /// A namespace-2 authority-record claim installs exactly the
    /// record's grant-class cap — an authority record is not a device
    /// (no handle, no MMIO).
    #[test]
    fn authority_record_claim_installs_only_the_grant_cap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space(2048);
        let (target, cptr) = add_target_root(&mut space, root);
        space
            .device_claim(&caller_cap, packed(2, 0), cptr, 0, 0, 5)
            .expect("authority claim succeeds");
        let cap = space.test_slot_cap(target, 0).expect("authority cap");
        assert_eq!(cap.cap_type, CapType::Authority);
        assert_eq!(cap.object_ref, 1, "VM_HOSTING grant class");
        assert!(space.test_slot_cap(target, 1).is_none(), "window is exactly one cap");
        assert_eq!(
            ownership::claim_state(&DeviceId::platform(AUTHORITY_RECORD_NAMESPACE, 0)),
            Some(ClaimRecordState::Live)
        );
    }

    /// A namespace-0 PCI-BDF target resolves the declared PCI device.
    #[test]
    fn pci_bdf_target_resolves() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space(2048);
        let (target, cptr) = add_target_root(&mut space, root);
        space
            .device_claim(&caller_cap, packed(0, PCI_BDF_ID), cptr, 0, 0, 5)
            .expect("pci claim succeeds");
        assert_eq!(
            space.test_slot_cap(target, 0).map(|c| c.cap_type),
            Some(CapType::IoMem)
        );
        assert_eq!(
            space.test_slot_cap(target, 1).map(|c| c.cap_type),
            Some(CapType::VirtioDevice),
            "no declared IRQ or DMA scope — handle follows the MMIO cap"
        );
    }

    /// §2.6: a second claim against a live generation is CLAIMED —
    /// under any root, and a same-root duplicate is CLAIMED too.
    #[test]
    fn reclaim_while_live_is_claimed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space(2048);
        let (_target, cptr) = add_target_root(&mut space, root);
        space
            .device_claim(&caller_cap, packed(1, 0), cptr, 0, 0, 5)
            .expect("first claim");
        // Same root, different window/anchor — still CLAIMED.
        let err = space
            .device_claim(&caller_cap, packed(1, 0), cptr, 8, 0, 6)
            .expect_err("same-root duplicate is CLAIMED");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_CLAIMED
        );
        // A different target root — still CLAIMED.
        let (_target2, cptr2) = add_target_root2(&mut space, root);
        let err = space
            .device_claim(&caller_cap, packed(1, 0), cptr2, 0, 0, 6)
            .expect_err("cross-root duplicate is CLAIMED");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_CLAIMED
        );
    }

    fn add_target_root2(space: &mut CapabilitySpace, caller_root: u64) -> (u64, u64) {
        let target = space.test_create_cnode(4).expect("target2 CNode");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target2 handle");
        space
            .register_root_profile(target_handle, RootCspaceProfile::Minimal)
            .expect("target2 profile");
        space
            .test_insert_cap(
                caller_root,
                11,
                Capability::for_object(CapType::CNode, CapRights::ALL, target_handle),
            )
            .expect("target2 cap");
        (target, 11)
    }

    /// §2.6 Revoked path: anchor-revoke releases the caps; the 24.5c
    /// lifecycle coupling then resolves the claim — cap-death
    /// confirmed and no DMA surface to contain — so the record is
    /// released (Revoked = its absence) and the next claim mints a
    /// FRESH generation.
    #[test]
    fn reclaim_after_release_installs_next_generation() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space(2048);
        let (target, cptr) = add_target_root(&mut space, root);
        let gen1 = space
            .device_claim(&caller_cap, packed(1, 0), cptr, 0, 0, 5)
            .expect("first claim");

        // ADR-0011 release path: revoking the anchor cascades the whole
        // claim generation out of the target CNode; the post-sweep
        // resolution releases the ownership record (§4.2 — dev0
        // declares no DMA scope, so containment is vacuously confirmed).
        space
            .revoke_cap_in_slot(root, 5)
            .expect("anchor revoke succeeds");
        for slot in 0..3 {
            assert!(
                space.test_slot_cap(target, slot).is_none(),
                "window slot {slot} must be swept"
            );
        }
        assert!(space.test_slot_cap(root, 5).is_none(), "anchor swept");

        assert_eq!(
            ownership::claim_state(&device0()),
            None,
            "the lifecycle coupling released the record at anchor death"
        );

        let gen2 = space
            .device_claim(&caller_cap, packed(1, 0), cptr, 0, 0, 5)
            .expect("re-claim after release");
        assert_eq!(gen2, gen1 + 1, "fresh generation — never aliases the old");
    }

    /// Indeterminate and Failed are typed and terminal for the call.
    #[test]
    fn claim_fails_closed_on_lifecycle_tombstones() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space(2048);
        let (target, cptr) = add_target_root(&mut space, root);
        let claim_gen = space
            .device_claim(&caller_cap, packed(1, 0), cptr, 0, 0, 5)
            .expect("first claim");
        assert!(ownership::mark_claim_indeterminate(&device0(), claim_gen));
        let err = space
            .device_claim(&caller_cap, packed(1, 0), cptr, 8, 0, 6)
            .expect_err("indeterminate blocks re-claim");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_INDETERMINATE
        );
        assert!(ownership::mark_claim_failed(&device0(), claim_gen));
        let err = space
            .device_claim(&caller_cap, packed(1, 0), cptr, 8, 0, 6)
            .expect_err("failed is terminal");
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_DEVICE_FAILED
        );
    }

    /// §2.3 atomicity: starve the CDT so the LAST window derive fails —
    /// the unwind must leave zero observable state: no window caps, no
    /// anchor, no ownership record, no bindings, and the device remains
    /// claimable.
    #[test]
    fn mid_install_failure_rolls_back_everything() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        // Fixture consumes 2 CDT nodes (self cap + target cap). The claim
        // needs 1 (anchor) + 3 (window derives) — capacity 5 lets the
        // anchor and two window caps land, then starves the last derive.
        let (mut space, root, caller_cap) = fresh_space(5);
        let (target, cptr) = add_target_root(&mut space, root);
        let cdt_nodes_before = CDT.lock().count();
        let err = space
            .device_claim(&caller_cap, packed(1, 0), cptr, 0, 0, 5)
            .expect_err("starved CDT must fail the install");
        assert_eq!(err.as_return_code(), u64::MAX, "plumbing band");

        for slot in 0..3 {
            assert!(
                space.test_slot_cap(target, slot).is_none(),
                "no partial window at slot {slot}"
            );
        }
        assert!(
            space.test_slot_cap(root, 5).is_none(),
            "anchor swept by the rollback"
        );
        assert_eq!(
            ownership::claim_state(&device0()),
            None,
            "no ownership record may survive the unwind"
        );

        // Zero-leak unwind: the cascade freed exactly the nodes the
        // failed install consumed — anchor + two landed derives — so the
        // allocated-node count returns to the pre-claim value. Both
        // bookkeeping tables are untouched.
        assert_eq!(
            CDT.lock().count(),
            cdt_nodes_before,
            "unwind leaks no CDT nodes"
        );
        // 38.1: the binding table grew to cover the 192-mint bound
        // (A-38-1 chunk claims mint up to MAX_CLAIM_IOMEM_MINTS caps).
        assert_eq!(ownership::claim_capacity_free(), (64, 256));
    }
}
