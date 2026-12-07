//! Phase 36.3 (A-36-2, ABI row 77): `SYS_INTERRUPT_MSI_BIND` kernel
//! side — the claim-authorized mint door, the kernel-owned IRTE band
//! allocator, the reserved IDT vector band, and the authored-entry
//! encode shape.
//!
//! Pins below, in contract order:
//!
//!   * **Door refusal matrix** — `IrAbsent` (no unit / non-Intel cover /
//!     IR unarmed / no IR table), `BandExhausted` (IRTE band or the
//!     16-vector MSI band), `KindAbsent` (record declares no MSI/MSI-X
//!     source), `Unknown` (dead claim target), `Invalid` (index bound /
//!     occupied destination slot / duplicate (claim, index)), and the
//!     `CapPlumbing` → `u64::MAX` plumbing band verbatim — the
//!     `device_cfg` owner-gate shape preserved (P36-R3: never a
//!     compat-format fallback).
//!   * **Mint path** — singleton `Interrupt` cap as CDT child of the
//!     handle edge + `bind_cap` claim linkage; registry entry carries
//!     `irq == vector` + `msi == Some(route)`; `irq_ack_allowed`
//!     admits the minted cap; teardown frees vector + band + binding.
//!   * **`IrteBand`** — top-down free-list over `[base, entries)`,
//!     empty on `include_all`-shaped units, never reaches the
//!     sid-indexed parked slots.
//!   * **`MsiVectorSet`** — lowest-free allocation over 152..=167,
//!     exhaustion refusal, free-and-realloc.
//!   * **Encode shapes** — `encode_irte_authored` ≡ `encode_irte_fixed`
//!     (`SVT=ALL`/`SQ=FULL` vs the real sid, P=1, vector+dest fields),
//!     `encode_remappable_msi_address` bit-exact layout.
//!   * **Source pins** — row-77 twin constants, the dispatch arm,
//!     the IRQ_ACK band branch, the IDT stub band, the door + shim.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        CapabilitySpace, MsiBindError, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE,
    };
    use crate::iommu::{IommuBackendKind, IommuUnit};
    use crate::mm::address::PhysAddr;
    use crate::pci::device::Bdf;
    use crate::pci::ecam;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DeviceId, DeviceTree, DeviceType, IommuIrState, PciMsiCapabilityEvidence, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership::{self, ClaimRecordState};
    use crate::source_pins::read_anchor;
    use crate::syscall::{
        self, BoundInterrupt, MsiRoute, BOUND_INTERRUPTS, MSI_VECTOR_BASE,
        MSI_VECTOR_COUNT, MSI_VECTOR_TOP,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    // ── fixtures (the r34_2 claim convention, trimmed) ────────────

    /// The MSI-capable claimed endpoint.
    const MSI_BDF: (u8, u8, u8) = (0, 5, 0);
    /// The INTx-only claimed endpoint (kind-absent fixture).
    const INTX_BDF: (u8, u8, u8) = (0, 6, 0);
    /// An MSI-capable endpoint whose MSI declaration lives in the
    /// §1.2 resource list rather than the PM-2 link — the kind-level
    /// (not per-index) check must still mint.
    const MSI_RES_BDF: (u8, u8, u8) = (0, 7, 0);
    /// A declared-but-unclaimed endpoint.
    const FREE_BDF: (u8, u8, u8) = (0, 8, 0);

    const BASE_SLOT: u64 = 10;
    const NOTIF_SLOT: u64 = 40;
    const OUT_SLOT: u64 = 44;
    const ANCHOR_SLOT: u64 = 60;
    const TARGET_CPTR: u64 = 70;

    fn pci_bdf((bus, device, function): (u8, u8, u8)) -> PciBdf {
        PciBdf::new(0, bus, device, function).expect("pci bdf")
    }

    fn kernel_bdf((bus, device, function): (u8, u8, u8)) -> Bdf {
        Bdf {
            segment: 0,
            bus,
            device,
            function,
        }
    }

    fn dev(bdf: (u8, u8, u8)) -> DeviceId {
        DeviceId::Pci(pci_bdf(bdf))
    }

    fn claim_target(bdf: (u8, u8, u8)) -> u64 {
        ((bdf.0 as u64) << 16) | ((bdf.1 as u64) << 11) | ((bdf.2 as u64) << 8)
    }

    /// plat-wire: the cap-header evidence the enumeration carries —
    /// MSI at 0x50, MSI-X at 0xB0 (the offsets the door's kind check
    /// consumes; a declaration without covering evidence mints
    /// nothing).
    const MSI_EVIDENCE: PciMsiCapabilityEvidence = PciMsiCapabilityEvidence {
        msi_offset: Some(0x50),
        msix_offset: Some(0xB0),
        list_malformed: false,
    };

    /// Inventory: three declared endpoints — PM-2 MSI-X, INTx-only, and
    /// MSI-via-resources — plus the free endpoint. Every MSI-class
    /// declaration authors its covering evidence (plat-wire: the
    /// door mints on real evidence only).
    fn msi_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                dev(MSI_BDF),
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsiX {
                    bdf: pci_bdf(MSI_BDF),
                    table_entry: 0,
                },
            )
            .try_with_msi_capability(MSI_EVIDENCE)
            .unwrap(),
        )
        .unwrap();
        tree.register_device(
            PlatformDevice::new(
                dev(INTX_BDF),
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 7 },
            )
            .try_with_irq_source(InterruptSource::LegacyIsaLine { line: 7 })
            .unwrap(),
        )
        .unwrap();
        let res_record = PlatformDevice::new(
            dev(MSI_RES_BDF),
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(0),
            InterruptSource::LegacyIsaLine { line: 9 },
        )
        .try_with_evidence_irq_source(
            InterruptSource::PciMsiX {
                bdf: pci_bdf(MSI_RES_BDF),
                table_entry: 3,
            },
            MSI_EVIDENCE,
        )
        .unwrap();
        tree.register_device(res_record).unwrap();
        tree.register_device(
            PlatformDevice::new(
                dev(FREE_BDF),
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsi {
                    bdf: pci_bdf(FREE_BDF),
                    message: 0,
                },
            )
            .try_with_msi_capability(MSI_EVIDENCE)
            .unwrap(),
        )
        .unwrap();
        Box::leak(Box::new(tree))
    }

    /// A covering Intel unit — `ir_on` toggles the §5.4 arming,
    /// `band` the door-visible `[base, entries)` tail.
    fn install_covering_unit(
        ir_on: bool,
        table_installed: bool,
        band_base: u32,
        band_entries: u32,
        include_all: bool,
    ) {
        crate::iommu::test_reset_iommu_manager();
        let mut unit =
            IommuUnit::new(IommuBackendKind::IntelVtd, 0, 0xFED9_0000, include_all);
        unit.add_scope_device(kernel_bdf(MSI_BDF));
        unit.add_scope_device(kernel_bdf(INTX_BDF));
        unit.add_scope_device(kernel_bdf(MSI_RES_BDF));
        unit.add_scope_device(kernel_bdf(FREE_BDF));
        if ir_on {
            unit.ir = IommuIrState::enabled(&[0x28, 0x30, 0x38, 0x40])
                .expect("ir state");
        }
        if table_installed {
            unit.tables.intel_ir = Some(crate::iommu::tables::IntelIrTable {
                base: PhysAddr::new(0xDEAD_0000),
                size_sel: 7,
            });
        }
        unit.irte_band =
            crate::iommu::intel_ir::IrteBand::new(band_base, band_entries);
        crate::iommu::test_install_iommu_unit(unit);
    }

    /// The shared-state surface a pin mutates — reset on entry and exit.
    ///
    /// Re-aim (s06/r01a-lo): the MSI bind door now validates the requested
    /// table index against the function's declared MSI/MSI-X vector count,
    /// read through the bounded ECAM door (kernel/src/cap/space.rs:5650-5689).
    /// The fixture must seed that config space like its sibling r36_4
    /// (r36_4.rs:89-116); without it every bind earned
    /// Invalid("MSI table index exceeds the function's declared vector count").
    const ECAM_BASE: u64 = 0xE000_0000;

    fn ecam_phys((_bus, device, function): (u8, u8, u8), offset: u16) -> u64 {
        ECAM_BASE + ((device as u64) << 15) + ((function as u64) << 12) + offset as u64
    }

    fn seed_shadow(phys: u64, value: u32) {
        let mut shadow = ecam::ECAM_TEST_SHADOW.lock();
        if let Some(entry) = shadow.iter_mut().find(|e| e.0 == phys) {
            entry.1 = value;
        } else {
            shadow.push((phys, value)).expect("shadow slot");
        }
    }

    fn install_door_mcfg() {
        let mut entries = heapless::Vec::new();
        entries
            .push(crate::acpi::mcfg::McfgEntry {
                base_address: ECAM_BASE,
                segment_group: 0,
                start_bus: 0,
                end_bus: 0xff,
            })
            .expect("one mcfg entry");
        ecam::install_door_mcfg(&crate::acpi::mcfg::McfgTable { entries });
    }

    /// MSI MMC=5 -> 32 vectors; MSI-X table size 3 -> 4 vectors. The door
    /// takes the max over every covering declaration.
    fn seed_msi_caps(bdf: (u8, u8, u8)) {
        seed_shadow(ecam_phys(bdf, 0x50), 5 << 17);
        seed_shadow(ecam_phys(bdf, 0xB0), 3 << 16);
    }

    struct MsiFixture;
    impl MsiFixture {
        fn setup() -> Self {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = Some(msi_tree());
            *BOUND_INTERRUPTS.lock() = [const { None }; 16];
            for vector in MSI_VECTOR_BASE..MSI_VECTOR_TOP {
                crate::syscall::msi_vector_free(vector);
            }
            crate::iommu::test_reset_iommu_manager();
            CDT.lock().init(2048);
            install_door_mcfg();
            ecam::ECAM_TEST_SHADOW.lock().clear();
            seed_msi_caps(MSI_BDF);
            seed_msi_caps(MSI_RES_BDF);
            MsiFixture
        }
    }
    impl Drop for MsiFixture {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
            *BOUND_INTERRUPTS.lock() = [const { None }; 16];
            for vector in MSI_VECTOR_BASE..MSI_VECTOR_TOP {
                crate::syscall::msi_vector_free(vector);
            }
            crate::iommu::test_reset_iommu_manager();
            ecam::ECAM_TEST_SHADOW.lock().clear();
        }
    }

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

    /// Caller (SystemManager) root + the claim's target (Minimal) root;
    /// `device_claim` mints the claim's plan into the target root. The
    /// door then runs AS the target root — `owner_of` packs it.
    fn claim_space() -> (Box<CapabilitySpace>, u64, Capability, u64, ObjectHandle) {
        setup_usable_ram();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(8).expect("root CNode");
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
        let target = space.test_create_cnode(8).expect("target CNode");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        space
            .register_root_profile(target_handle, RootCspaceProfile::Minimal)
            .expect("target profile");
        space
            .test_insert_cap(
                root,
                TARGET_CPTR as usize,
                Capability::for_object(CapType::CNode, CapRights::ALL, target_handle),
            )
            .expect("target cap in caller root");
        (space, root, caller_cap, target, target_handle)
    }

    /// Drive the real `device_claim` on `bdf` — the handle lands in
    /// the target root (bare records mint plan = [Interrupt?…,
    /// DeviceHandle]; see each fixture's record shape).
    fn claim(
        space: &mut CapabilitySpace,
        caller_cap: &Capability,
        bdf: (u8, u8, u8),
        base_slot: u64,
        anchor_slot: u64,
    ) -> u32 {
        let claim_gen = space
            .device_claim(
                caller_cap,
                claim_target(bdf),
                TARGET_CPTR,
                base_slot,
                0,
                anchor_slot,
            )
            .expect("claim succeeds");
        assert_eq!(
            ownership::claim_state(&dev(bdf)),
            Some(ClaimRecordState::Live),
            "claim must publish a live record"
        );
        claim_gen
    }

    /// The handle slot inside a claim window — bare records mint plan
    /// [DeviceHandle]; ISA-sourced records mint [Interrupt, Handle].
    const HANDLE_BARE: u64 = 0;
    const HANDLE_AFTER_INTX: u64 = 1;

    fn install_notification(space: &mut CapabilitySpace, root: u64, slot: usize) {
        space
            .test_create_notification(root, slot)
            .expect("notification install");
    }

    fn bind(
        space: &mut CapabilitySpace,
        target_handle: ObjectHandle,
        handle_slot: u64,
        notif_slot: u64,
        out_slot: u64,
        table_index: u64,
    ) -> Result<crate::cap::space::MsiBindOutcome, MsiBindError> {
        space.interrupt_msi_bind(
            target_handle,
            handle_slot,
            table_index,
            notif_slot,
            0xABCD,
            out_slot,
        )
    }

    // ── Refusal matrix ────────────────────────────────────────────

    /// IR unarmed / no unit: the door names the refusal —
    /// `SYS_ERR_MSI_IR_ABSENT`, never a compat fallback (P36-R3).
    #[test]
    fn r36_3_ir_absent_no_unit_and_unarmed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target, target_handle) = claim_space();
        claim(&mut space, &caller_cap, MSI_BDF, BASE_SLOT, ANCHOR_SLOT);
        install_notification(&mut space, target, NOTIF_SLOT as usize);
        // The claim mints the tagged handle at BASE_SLOT (bare record →
        // plan = [DeviceHandle]).
        let handle_slot = BASE_SLOT + HANDLE_BARE;

        // No unit at all → IrAbsent.
        let err = bind(&mut space, target_handle, handle_slot, NOTIF_SLOT, OUT_SLOT, 0)
            .expect_err("no covering unit refuses");
        assert_eq!(err, MsiBindError::IrAbsent);
        assert_eq!(err.as_return_code(), crate::syscall::SYS_ERR_MSI_IR_ABSENT);

        // Covered but IR never armed → IrAbsent.
        install_covering_unit(false, true, 0xFC, 0x100, false);
        let err = bind(&mut space, target_handle, handle_slot, NOTIF_SLOT, OUT_SLOT, 0)
            .expect_err("IR-unarmed unit refuses");
        assert_eq!(err, MsiBindError::IrAbsent);

        // IR armed but no IR table → IrAbsent.
        install_covering_unit(true, false, 0xFC, 0x100, false);
        let err = bind(&mut space, target_handle, handle_slot, NOTIF_SLOT, OUT_SLOT, 0)
            .expect_err("IR armed without a table refuses");
        assert_eq!(err, MsiBindError::IrAbsent);
    }

    /// The refusal matrix's remaining named rows: kind-absent, index
    /// bound, occupied out-slot, and the `u64::MAX` plumbing polarity
    /// for authority/dead-cap failures.
    #[test]
    fn r36_3_refusal_matrix() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target, target_handle) = claim_space();
        claim(&mut space, &caller_cap, MSI_BDF, BASE_SLOT, ANCHOR_SLOT);
        claim(&mut space, &caller_cap, INTX_BDF, BASE_SLOT + 16, ANCHOR_SLOT + 1);
        install_notification(&mut space, target, NOTIF_SLOT as usize);
        install_covering_unit(true, true, 0xFC, 0x100, false);

        // The INTx claim mints [Interrupt, DeviceHandle] — handle at
        // window base + 1.
        let intx_handle = BASE_SLOT + 16 + HANDLE_AFTER_INTX;
        let err = bind(&mut space, target_handle, intx_handle, NOTIF_SLOT, OUT_SLOT, 0)
            .expect_err("INTx-only record refuses by name");
        assert_eq!(err, MsiBindError::KindAbsent);
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_MSI_KIND_ABSENT
        );

        // table_index bound — refused before any state moves.
        let err = bind(&mut space, target_handle, BASE_SLOT, NOTIF_SLOT, OUT_SLOT, 0x800)
            .expect_err("out-of-band index refuses");
        assert!(matches!(err, MsiBindError::Invalid(_)));
        assert_eq!(err.as_return_code(), crate::syscall::SYS_ERR_CLAIM_INVALID);

        // Occupied destination slot.
        let err = bind(&mut space, target_handle, BASE_SLOT, NOTIF_SLOT, NOTIF_SLOT, 0)
            .expect_err("occupied out slot refuses");
        assert!(matches!(err, MsiBindError::Invalid(_)));

        // Plumbing polarity — the device_cfg shape:
        // not a device handle, missing WRITE, unbound cap, foreign
        // owner — all u64::MAX.
        let err = bind(&mut space, target_handle, NOTIF_SLOT, OUT_SLOT, OUT_SLOT + 1, 0)
            .expect_err("a notification cap is not a device handle");
        assert_eq!(err.as_return_code(), u64::MAX);

        let thin = Capability::for_object(
            CapType::VirtioDevice,
            CapRights::READ,
            crate::cap::capability::ObjectHandle {
                id: 0,
                generation: 0,
            },
        );
        space
            .test_insert_cap(target, 90, thin)
            .expect("thin handle installs");
        let err = bind(&mut space, target_handle, 90, NOTIF_SLOT, OUT_SLOT + 1, 0)
            .expect_err("a WRITE-less handle refuses");
        assert_eq!(err.as_return_code(), u64::MAX);

        // A second (foreign) root can never mint on the claim.
        let foreign = space.test_create_cnode(8).expect("foreign root");
        let foreign_handle = space
            .test_handle_for(CapType::CNode, foreign)
            .expect("foreign handle");
        space
            .register_root_profile(foreign_handle, RootCspaceProfile::Minimal)
            .expect("foreign profile");
        // Same slot numbers hold no handle in the foreign root.
        let err = bind(&mut space, foreign_handle, BASE_SLOT, NOTIF_SLOT, OUT_SLOT, 0)
            .expect_err("foreign root refuses");
        assert_eq!(err.as_return_code(), u64::MAX);
    }

    /// The mint path end-to-end: route authored, cap singleton-bound,
    /// registry entry claim-keyed, ack gate open, teardown releases
    /// vector + band + binding.
    #[test]
    fn r36_3_mint_path_and_teardown() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target, target_handle) = claim_space();
        let claim_gen = claim(&mut space, &caller_cap, MSI_BDF, BASE_SLOT, ANCHOR_SLOT);
        install_notification(&mut space, target, NOTIF_SLOT as usize);
        install_covering_unit(true, true, 0xFC, 0x100, false);

        let outcome = bind(
            &mut space,
            target_handle,
            BASE_SLOT + HANDLE_BARE,
            NOTIF_SLOT,
            OUT_SLOT,
            2,
        )
            .expect("mint succeeds");
        // Top-down band alloc on [0xFC, 0x100): index 255.
        assert_eq!(outcome.irte_index, 0xFF);
        assert_eq!(outcome.vector, MSI_VECTOR_BASE);
        assert_eq!(
            outcome.message_addr,
            crate::intel_encoding::encode_remappable_msi_address(0xFF, false)
        );
        assert_eq!(outcome.message_data, 0);

        // The minted cap: Interrupt singleton == vector, CDT child of
        // the handle edge, claim-bound.
        let minted = space
            .test_slot_cap(target, OUT_SLOT as usize)
            .expect("minted cap present");
        assert_eq!(minted.cap_type, CapType::Interrupt);
        assert_eq!(minted.interrupt_singleton_line(), Some(MSI_VECTOR_BASE));
        let handle = space
            .test_slot_cap(target, (BASE_SLOT + HANDLE_BARE) as usize)
            .expect("handle cap");
        assert_ne!(minted.cdt_node, handle.cdt_node);
        assert_eq!(
            ownership::binding_of(minted.cdt_node, minted.cdt_gen),
            Some((dev(MSI_BDF), claim_gen)),
            "the minted cap rides the claim"
        );

        // Registry: irq == vector, msi route recorded, claim-keyed.
        let bound = {
            let registry = BOUND_INTERRUPTS.lock();
            registry
                .iter()
                .flatten()
                .find(|b| b.irq == MSI_VECTOR_BASE)
                .cloned()
                .expect("binding recorded")
        };
        assert_eq!(bound.claim, Some((dev(MSI_BDF), claim_gen)));
        assert_eq!(
            bound.msi,
            Some(MsiRoute {
                unit_index: 0,
                irte_index: 0xFF,
                table_index: 2,
                table_base: 0xDEAD_0000,
                vector: MSI_VECTOR_BASE,
                // a-class2-corr (F-CLASS-2-2): the mint's owner
                // generation — a fresh band's first alloc stamps 1.
                irte_owner_tag: 1,
            })
        );
        assert!(crate::syscall::irq_ack_allowed(&bound, &minted));
        assert!(crate::syscall::msi_rearm(MSI_VECTOR_BASE));
        assert_eq!(crate::syscall::msi_vector_allocated_count(), 1);

        // Duplicate (claim, table_index) refuses.
        let err = bind(
            &mut space,
            target_handle,
            BASE_SLOT + HANDLE_BARE,
            NOTIF_SLOT,
            OUT_SLOT + 1,
            2,
        )
        .expect_err("duplicate table index refuses");
        assert!(matches!(err, MsiBindError::Invalid(_)));

        // A distinct table index mints a second vector.
        let second = bind(
            &mut space,
            target_handle,
            BASE_SLOT + HANDLE_BARE,
            NOTIF_SLOT,
            OUT_SLOT + 1,
            3,
        )
        .expect("second index mints");
        assert_eq!(second.vector, MSI_VECTOR_BASE + 1);
        assert_eq!(second.irte_index, 0xFE);

        // Claim-death teardown: both bindings evict, vectors + band
        // indices return to circulation.
        let evicted = crate::syscall::unbind_irq_lines_for_claim(dev(MSI_BDF), claim_gen);
        let mut evicted = evicted.as_slice().to_vec();
        evicted.sort_unstable();
        assert_eq!(evicted, vec![MSI_VECTOR_BASE, MSI_VECTOR_BASE + 1]);
        assert_eq!(crate::syscall::msi_vector_allocated_count(), 0);
        assert!(BOUND_INTERRUPTS
            .lock()
            .iter()
            .all(Option::is_none));
    }

    /// Vector-band exhaustion: 16 distinct table indices mint the whole
    /// band; the 17th refuses `BandExhausted`.
    #[test]
    fn r36_3_vector_band_exhaustion() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target, target_handle) = claim_space();
        claim(&mut space, &caller_cap, MSI_BDF, BASE_SLOT, ANCHOR_SLOT);
        install_notification(&mut space, target, NOTIF_SLOT as usize);
        // Deep band — the vector band is what exhausts first.
        install_covering_unit(true, true, 0x80, 0x100, false);

        for i in 0..MSI_VECTOR_COUNT {
            let outcome = bind(
                &mut space,
                target_handle,
                BASE_SLOT + HANDLE_BARE,
                NOTIF_SLOT,
                OUT_SLOT + u64::from(i),
                u64::from(i),
            )
            .expect("band mint");
            assert_eq!(outcome.vector, MSI_VECTOR_BASE + i);
        }
        assert_eq!(
            crate::syscall::msi_vector_allocated_count(),
            MSI_VECTOR_COUNT
        );
        let err = bind(
            &mut space,
            target_handle,
            BASE_SLOT + HANDLE_BARE,
            NOTIF_SLOT,
            OUT_SLOT + u64::from(MSI_VECTOR_COUNT),
            u64::from(MSI_VECTOR_COUNT),
        )
        .expect_err("band exhausted refuses by name");
        assert_eq!(err, MsiBindError::BandExhausted);
        assert_eq!(
            err.as_return_code(),
            crate::syscall::SYS_ERR_MSI_BAND_EXHAUSTED
        );
    }

    /// IRTE-band exhaustion: a 1-slot band refuses the second bind by
    /// name (the `include_all` zero-band is the same refusal — the unit
    /// never reaches a compat-format fallback).
    #[test]
    fn r36_3_irte_band_exhaustion_and_empty_band() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target, target_handle) = claim_space();
        claim(&mut space, &caller_cap, MSI_BDF, BASE_SLOT, ANCHOR_SLOT);
        install_notification(&mut space, target, NOTIF_SLOT as usize);

        // One-slot band: first mint lands, second refuses.
        install_covering_unit(true, true, 0xFF, 0x100, false);
        bind(
            &mut space,
            target_handle,
            BASE_SLOT + HANDLE_BARE,
            NOTIF_SLOT,
            OUT_SLOT,
            0,
        )
        .expect("first mint lands");
        let err = bind(
            &mut space,
            target_handle,
            BASE_SLOT + HANDLE_BARE,
            NOTIF_SLOT,
            OUT_SLOT + 1,
            1,
        )
        .expect_err("second mint on a 1-slot band refuses");
        assert_eq!(err, MsiBindError::BandExhausted);

        // include_all-shaped unit: the band is empty by construction —
        // the same named refusal, no compat substitute.
        install_covering_unit(true, true, 0x7FF, 0x100, true);
        let err = bind(
            &mut space,
            target_handle,
            BASE_SLOT + HANDLE_BARE,
            NOTIF_SLOT,
            OUT_SLOT + 2,
            5,
        )
        .expect_err("include_all empty band refuses by name");
        assert_eq!(err, MsiBindError::BandExhausted);
    }

    /// The resources-list MSI declaration mints too — kind-level, not
    /// PM-2-only.
    #[test]
    fn r36_3_resources_list_msi_declaration_mints() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target, target_handle) = claim_space();
        claim(&mut space, &caller_cap, MSI_RES_BDF, BASE_SLOT, ANCHOR_SLOT);
        install_notification(&mut space, target, NOTIF_SLOT as usize);
        install_covering_unit(true, true, 0xFC, 0x100, false);

        // PM-2 is INTx but the resources list carries only the MSI-X
        // source — the plan mints just [DeviceHandle] (MSI/MSI-X
        // sources deliver no cap from the claim, §5); the kind check
        // still sees the resource declaration.
        let outcome = bind(
            &mut space,
            target_handle,
            BASE_SLOT + HANDLE_BARE,
            NOTIF_SLOT,
            OUT_SLOT,
            3,
        )
        .expect("resources-declared MSI mints");
        assert_eq!(outcome.irte_index, 0xFF);
        assert_eq!(outcome.vector, MSI_VECTOR_BASE);
    }

    /// Reap frees a dead-notification MSI binding's route + vector —
    /// the `reap_dead_bound_interrupts` MSI leg.
    #[test]
    fn r36_3_dead_notification_reap_releases_route() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = MsiFixture::setup();
        let (mut space, _root, caller_cap, target, target_handle) = claim_space();
        let claim_gen = claim(&mut space, &caller_cap, MSI_BDF, BASE_SLOT, ANCHOR_SLOT);
        install_notification(&mut space, target, NOTIF_SLOT as usize);
        install_covering_unit(true, true, 0xFC, 0x100, false);

        bind(
            &mut space,
            target_handle,
            BASE_SLOT + HANDLE_BARE,
            NOTIF_SLOT,
            OUT_SLOT,
            0,
        )
        .expect("mint");
        assert_eq!(crate::syscall::msi_vector_allocated_count(), 1);

        // Kill the notification's edge — the binding is undeliverable.
        {
            let notif = space
                .test_slot_cap(target, NOTIF_SLOT as usize)
                .expect("notification cap");
            CDT.lock().revoke(notif.cdt_node);
        }
        let evicted = crate::syscall::reap_dead_bound_interrupts();
        assert_eq!(evicted.as_slice(), &[MSI_VECTOR_BASE]);
        assert_eq!(crate::syscall::msi_vector_allocated_count(), 0);
        assert!(BOUND_INTERRUPTS.lock().iter().all(Option::is_none));
        // Band index released back.
        let _ = claim_gen;
    }

    // ── `IrteBand` pure pins ──────────────────────────────────────

    #[test]
    fn r36_3_irte_band_top_down_and_sid_guard() {
        use crate::intel_ir::IrteBand;
        // QEMU q35 shape: sel 7 → 256 entries, sids ≤ 251 → band 252..255.
        let mut band = IrteBand::new(252, 256);
        assert_eq!(band.capacity(), 4);
        assert_eq!(band.remaining(), 4);
        // Top-down free-list.
        assert_eq!(band.alloc(), Some(255));
        assert_eq!(band.alloc(), Some(254));
        assert_eq!(band.alloc(), Some(253));
        assert_eq!(band.alloc(), Some(252));
        assert_eq!(band.alloc(), None, "exhausted band refuses");
        // The sid-indexed park can never be in the band.
        assert!(!band.contains(0x18));
        assert!(!band.is_allocated(0x18));
        band.free(0x18); // out-of-band free is a no-op
        assert_eq!(band.remaining(), 0);
        band.free(255);
        assert_eq!(band.alloc(), Some(255), "freed slot returns to the top");
        // include_all shape: base lands past the table → empty band.
        let mut full = IrteBand::new(0x800, 0x800);
        assert_eq!(full.capacity(), 0);
        assert_eq!(full.alloc(), None);
        // 64-slot bitmap clamp.
        let wide = IrteBand::new(0, 4096);
        assert_eq!(wide.capacity(), 64);
    }

    // ── Vector-set pure pins ──────────────────────────────────────

    #[test]
    fn r36_3_msi_vector_set_shape() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = MsiFixture::setup();
        assert_eq!(MSI_VECTOR_BASE, 152);
        assert_eq!(MSI_VECTOR_COUNT, 16);
        assert_eq!(MSI_VECTOR_TOP, 168);
        // Above the IOAPIC ceiling, below the IPI cluster (250..=254).
        assert!(MSI_VECTOR_TOP <= 250);
        let mut allocated = heapless::Vec::<u16, 16>::new();
        for _ in 0..MSI_VECTOR_COUNT {
            allocated
                .push(crate::syscall::msi_vector_alloc().expect("band alloc"))
                .unwrap();
        }
        assert_eq!(crate::syscall::msi_vector_alloc(), None);
        // Lowest-free order: alloc filled 152..=167 ascending.
        assert_eq!(
            allocated.as_slice(),
            &(152..=167u16).collect::<Vec<u16>>()[..]
        );
        crate::syscall::msi_vector_free(153);
        assert_eq!(crate::syscall::msi_vector_alloc(), Some(153));
        // Out-of-band frees are no-ops.
        crate::syscall::msi_vector_free(0);
        crate::syscall::msi_vector_free(200);
        assert_eq!(crate::syscall::msi_vector_alloc(), None);
        assert!(crate::syscall::msi_rearm(152));
        assert!(!crate::syscall::msi_rearm(0));
    }

    // ── Encode-shape pins ─────────────────────────────────────────

    #[test]
    fn r36_3_encode_irte_authored_shape() {
        use crate::intel_encoding::*;
        // A-36-2 authored ≡ fixed-delivery shape on the real sid.
        let [lo, hi] = encode_irte_authored(0x18, 152, 0);
        assert_eq!([lo, hi], encode_irte_fixed(0x18, 152, 0));
        assert_ne!(lo & IRTE_P, 0, "present");
        assert_eq!((lo & IRTE_VECTOR_MASK) >> IRTE_VECTOR_SHIFT, 152);
        assert_eq!((lo >> IRTE_DEST_ID_SHIFT) & 0xffff_ffff, 0);
        // Edge + physical + fixed delivery + not posted.
        assert_eq!(lo & IRTE_TRIGGER_LEVEL, 0);
        assert_eq!(lo & IRTE_DEST_LOGICAL, 0);
        assert_eq!(lo & IRTE_POSTED, 0);
        assert_eq!((lo >> IRTE_DLM_SHIFT) & 7, u64::from(IRTE_DLM_FIXED));
        // hi: sid verbatim, SVT=ALL, SQ=FULL.
        assert_eq!(hi & IRTE_SID_MASK, 0x18);
        assert_eq!((hi >> IRTE_SVT_SHIFT) & 3, u64::from(IRTE_SVT_ALL));
        assert_eq!((hi >> IRTE_SQ_SHIFT) & 3, u64::from(IRTE_SQ_FULL));
        // Parked attach entry differs on vector only — the authored
        // payload never collides with the park.
        let [park_lo, _] = encode_irte_fixed(0x18, 0xFD, 0);
        assert_ne!(
            (lo & IRTE_VECTOR_MASK),
            (park_lo & IRTE_VECTOR_MASK),
            "authored vector band is distinct from the attach park"
        );
        // Remappable address shape: 0xFEE-head, format bit set, index
        // bits 4:0..19 packed.
        let addr = encode_remappable_msi_address(0xFF, false);
        assert_eq!(addr & 0xFEE0_0000, 0xFEE0_0000);
        assert_ne!(addr & (1 << 4), 0, "interrupt-format bit set");
        assert_eq!((addr >> 5) & 0x7fff, 0xFF & 0x7fff);
        assert_eq!(addr & (1 << 3), 0, "subhandle-valid clear");
        assert_eq!(VTD_IR_MSI_DATA, 0);
    }

    // ── Source pins ───────────────────────────────────────────────

    /// Row 77 + the SYS_ERR_MSI_* band in BOTH twins, the dispatch arm,
    /// the IRQ_ACK band branch, the IDT stub band, the door, the shim.
    #[test]
    fn r36_3_row77_source_wiring() {
        let shared = read_anchor("shared/src/syscall_abi.rs");
        for needle in [
            "pub const SYS_INTERRUPT_MSI_BIND: u64 = 77;",
            "SYS_ERR_MSI_IR_ABSENT",
            "SYS_ERR_MSI_BAND_EXHAUSTED",
            "SYS_ERR_MSI_KIND_ABSENT",
            "SYS_ERR_MSI_IR_ABSENT: u64 = u64::MAX - 16",
            "SYS_ERR_MSI_BAND_EXHAUSTED: u64 = u64::MAX - 17",
            "SYS_ERR_MSI_KIND_ABSENT: u64 = u64::MAX - 18",
        ] {
            assert!(
                shared.contains(needle),
                "shared twin missing `{needle}`"
            );
        }
        let abi = read_anchor("kernel/src/syscall/abi.rs");
        for needle in [
            "pub const SYS_INTERRUPT_MSI_BIND: u64 = 77;",
            "SYS_ERR_MSI_IR_ABSENT",
            "pub const MSI_VECTOR_BASE",
            "pub const MSI_VECTOR_COUNT",
            "pub struct MsiRoute",
            "pub msi: Option<MsiRoute>",
        ] {
            assert!(abi.contains(needle), "kernel twin missing `{needle}`");
        }
        let dispatch = read_anchor("kernel/src/syscall/mod.rs");
        for needle in [
            "SYS_INTERRUPT_MSI_BIND =>",
            "interrupt_msi_bind(",
            "MSI_VECTOR_BASE && irq < abi::MSI_VECTOR_TOP",
            "re-armed",
            "reap_dead_bound_interrupts",
        ] {
            assert!(dispatch.contains(needle), "dispatch missing `{needle}`");
        }
        let idt = read_anchor("kernel/src/arch/x86_64/idt.rs");
        for needle in ["152..=167 =>", "isr_152", "isr_167", "msi_stubs"] {
            assert!(idt.contains(needle), "idt missing `{needle}`");
        }
        let space = read_anchor("kernel/src/cap/space.rs");
        for needle in [
            "pub(crate) fn interrupt_msi_bind",
            "enum MsiBindError",
            "IrAbsent",
            "BandExhausted",
            "KindAbsent",
            "msi_bind_route",
            "insert_derived_cap",
            "bind_cap",
        ] {
            assert!(space.contains(needle), "cap/space missing `{needle}`");
        }
        let iommu = read_anchor("kernel/src/iommu/mod.rs");
        for needle in [
            "pub fn msi_bind_route",
            "pub fn release_msi_route",
            "pub irte_band",
        ] {
            assert!(iommu.contains(needle), "iommu/mod missing `{needle}`");
        }
        let vtd = read_anchor("kernel/src/iommu/intel_vtd.rs");
        for needle in [
            "pub fn program_msi_irte",
            "fn unprogram_msi_irte",
            "IRTE authored",
            "iec_invalidate_irte",
        ] {
            assert!(vtd.contains(needle), "intel_vtd missing `{needle}`");
        }
        let enc = read_anchor("kernel/src/iommu/intel_encoding.rs");
        assert!(enc.contains("pub const fn encode_irte_authored"));
        let ir = read_anchor("kernel/src/iommu/intel_ir.rs");
        assert!(ir.contains("pub struct IrteBand"));
        let shim = read_anchor("libveridian/src/syscalls.rs");
        for needle in [
            "pub fn interrupt_msi_bind",
            "SYS_INTERRUPT_MSI_BIND",
            "inout(\"r10\") badge",
            "lateout(\"r8\") data",
        ] {
            assert!(shim.contains(needle), "libveridian missing `{needle}`");
        }
    }

    /// The refuse-never-compat invariant (P36-R3): no path in the door
    /// mints a compatibility-format MSI address (0xFEE_0000 dest-mode
    /// head is only ever remappable-formatted via `encode_remappable_*`).
    #[test]
    fn r36_3_no_compat_format_fallback() {
        let space = read_anchor("kernel/src/cap/space.rs");
        let door = {
            let at = space
                .find("pub(crate) fn interrupt_msi_bind")
                .expect("door present");
            &space[at..at + space[at..].find("\n    /// MSI-bind unwind helper").unwrap_or(20_000)]
        };
        assert!(
            !door.contains("0xFEE0_0000"),
            "the door never hand-encodes a compat MSI address"
        );
        assert!(door.contains("encode_remappable_msi_address"));
        // The outcome carries exactly the remappable pair.
        assert!(door.contains("message_addr"));
        assert!(door.contains("VTD_IR_MSI_DATA"));
    }
}
