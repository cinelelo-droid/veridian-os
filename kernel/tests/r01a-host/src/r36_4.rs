//! Phase 36.4 — the vmm MSI/MSI-X passthrough (A-36-2's vmm half plus
//! the architect-ruled bounded `SYS_DEVICE_CFG` extension):
//!
//!   * **The bounded second cfg-write target** — `device_cfg` writes
//!     reach the walked MSI-X (`0x11`) cap's message-control dword on
//!     claimed devices only, claim-authority gated exactly like
//!     `PCI_COMMAND`, the value masked to Enable (dword bit 31) +
//!     Function Mask (bit 30) (`MSIX_MSG_CTRL_DOOR_MASK`), RMW
//!     preserving id/next/table-size, journaled.
//!   * **`door_msix_cap_offset`** — the door's own read-only cap walk:
//!     the MSI-X offset or `None` on absent cap / malformed chain /
//!     loop / 32 hops.
//!   * **cfgshadow authored caps (36.4 / DQ-33-4's cap half closed)** —
//!     MSI/MSI-X stay in the served chain (`hidden_caps` empty), the
//!     authored list records the write-policy surfaces; MSI
//!     programmable fields shadow-commit (`MsiProgrammed`), the MSI-X
//!     msg-ctrl dword forwards through the door write
//!     (`MsixMcForwarded`), and every other byte of either span drops
//!     `ReadOnly`.
//!   * **The `Msi` model** — per-vector `bind` (row 77 through
//!     `PtDoor::interrupt_msi_bind`) → `program` (the guest's vector)
//!     → `notify` (badge → `VM_INJECT` of the guest vector) → `ack`
//!     (binding re-arm); an unprogrammed bound badge is evidence
//!     (`Unprogrammed`), never a fabricated injection.
//!   * **Source pins** — the twin `MSIX_MSG_CTRL_DOOR_MASK`
//!     constants, the ecam walk/write legs, the space arm + journal,
//!     the libveridian shim, the `PtDoor` surface, the leg prints.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        CapabilitySpace, ClaimError, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE,
    };
    use crate::mm::pmm::PMM;
    use crate::pci::device::Bdf;
    use crate::pci::ecam;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DECLARED_DEVICE_NAMESPACE, DeviceId, DeviceTree, DeviceType, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::ownership;
    use crate::source_pins::read_anchor;
    use crate::syscall as abi;
    use crate::vmm_pt::cfgshadow::{
        CfgShadow, DropClass, WriteVerdict, BAR_COUNT, SLOT_COUNT,
    };
    use crate::vmm_pt::msi::{Msi, MsiError, NotifyOutcome};
    use crate::vmm_pt::{DoorEvent, PtDoor};
    use crate::virtio::handoff::{register_device, reset_devices};
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    // ── kernel-side fixtures (r32_1 convention, trimmed) ──────────

    const ECAM_BASE: u64 = 0xE000_0000;
    /// The claimed MSI-X endpoint (working-handle pin).
    const CLAIMED_BDF: PciBdf = match PciBdf::new(0, 0, 4, 0) {
        Ok(b) => b,
        Err(_) => panic!("in-range bdf"),
    };
    const BAR_PHYS: u64 = 0xFE84_4000;
    /// The MSI-X cap offset the pinned chain lands on.
    const MSIX_OFF: u16 = 0xE0;

    fn dev_bdf(b: PciBdf) -> Bdf {
        Bdf {
            segment: b.segment(),
            bus: b.bus(),
            device: b.device(),
            function: b.function(),
        }
    }

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
    }

    fn pci_claim_id(bdf: PciBdf) -> u64 {
        ((bdf.bus() as u64) << 16)
            | ((bdf.device() as u64) << 11)
            | ((bdf.function() as u64) << 8)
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

    fn ecam_phys(bdf: PciBdf, offset: u16) -> u64 {
        ECAM_BASE
            + ((bdf.device() as u64) << 15)
            + ((bdf.function() as u64) << 12)
            + offset as u64
    }

    fn seed_shadow(phys: u64, value: u32) {
        let mut shadow = ecam::ECAM_TEST_SHADOW.lock();
        if let Some(entry) = shadow.iter_mut().find(|e| e.0 == phys) {
            entry.1 = value;
        } else {
            shadow.push((phys, value)).expect("shadow slot");
        }
    }

    fn shadow_get(phys: u64) -> Option<u32> {
        ecam::ECAM_TEST_SHADOW
            .lock()
            .iter()
            .find(|e| e.0 == phys)
            .map(|e| e.1)
    }

    /// The claimed endpoint's cap chain: `0x34 → 0xC8 (PM) → 0xE0
    /// (MSI-X) → 0`. Re-aim (a-pci-corr): F-PCI-1-2's Status.CapList
    /// gate means the walk engages only when the status word declares
    /// a list — seed it (dword at 0x04 = status<<16 | command).
    fn seed_msix_chain(bdf: PciBdf) {
        seed_shadow(ecam_phys(bdf, 0x04), 0x0010_0000);
        seed_shadow(ecam_phys(bdf, 0x34), 0x0000_00C8);
        seed_shadow(ecam_phys(bdf, 0xC8), 0x0000_E001);
        seed_shadow(ecam_phys(bdf, MSIX_OFF), 0x0000_0011);
    }

    fn authored_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                DeviceId::Pci(CLAIMED_BDF),
                DeviceType::Generic(0x30),
                DeviceCapabilities::from_bits(0),
                InterruptSource::PciMsiX {
                    bdf: CLAIMED_BDF,
                    table_entry: 1,
                },
            )
            .try_with_mmio_window(BAR_PHYS, 0x1000)
            .expect("mmio window"),
        )
        .expect("endpoint registers");
        tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 0),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(0xFE85_0000, 0x1000)
            .expect("platform mmio window"),
        )
        .expect("platform device registers");
        Box::leak(Box::new(tree))
    }

    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
            reset_devices();
            ecam::ECAM_TEST_SHADOW.lock().clear();
            ecam::reset_door_mcfg();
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

    fn fresh_space() -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        ecam::reset_door_mcfg();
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

    fn register_virtio(pci: PciBdf) -> u64 {
        let mut dev = create_mock_device();
        dev.bdf = dev_bdf(pci);
        register_device(
            dev,
            create_mock_authority(),
            create_broker_mmio_grant(),
            dev_bdf(pci),
        )
        .expect("virtio entry registers")
    }

    fn window_cap(
        space: &CapabilitySpace,
        cnode: u64,
        base: u64,
        cap_type: CapType,
    ) -> (u64, Capability) {
        for slot in base..base + 6 {
            if let Some(cap) = space.test_slot_cap(cnode, slot as usize) {
                if cap.cap_type == cap_type {
                    return (slot, cap);
                }
            }
        }
        panic!("no {:?} cap in the claim window", cap_type);
    }

    /// A claimed MSI-X endpoint with a live working handle.
    fn claimed_device() -> (Box<CapabilitySpace>, u64, u64) {
        let (mut space, root, caller_cap) = fresh_space();
        install_door_mcfg();
        register_virtio(CLAIMED_BDF);
        space
            .device_claim(
                &caller_cap,
                packed(0, pci_claim_id(CLAIMED_BDF)),
                0,
                10,
                0,
                30,
            )
            .expect("claim succeeds");
        let (handle_slot, _) = window_cap(&space, root, 10, CapType::VirtioDevice);
        (space, root, handle_slot)
    }

    // ── kernel-side pins: the bounded second target ───────────────

    /// The MSI-X msg-ctrl write is a masked RMW on the cap's base
    /// dword: Enable + Function Mask commit; id, `next`, and the
    /// read-only table-size field are preserved verbatim.
    #[test]
    fn r36_4_msix_mc_write_is_masked_rmw_on_the_cap_dword() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, handle_slot) = claimed_device();
        let root_h = crate::cnode_h(&*space, root);
        seed_msix_chain(CLAIMED_BDF);

        // Table-size field sits in the low half — seed a nonzero size.
        seed_shadow(ecam_phys(CLAIMED_BDF, MSIX_OFF), 0x0007_0011);
        assert_eq!(
            space.device_cfg(
                root_h,
                handle_slot,
                u64::from(MSIX_OFF),
                abi::DEVICE_CFG_DIR_WRITE,
                0xC000_0000,
            ),
            Ok(0),
            "Enable + Function Mask commit through the door"
        );
        let committed = shadow_get(ecam_phys(CLAIMED_BDF, MSIX_OFF)).expect("shadow write");
        assert_eq!(
            committed, 0xC007_0011,
            "RMW: (cur & !mask) | (value & mask) — id/next/size preserved"
        );

        // Clearing both bits the same way.
        assert_eq!(
            space.device_cfg(
                root_h,
                handle_slot,
                u64::from(MSIX_OFF),
                abi::DEVICE_CFG_DIR_WRITE,
                0,
            ),
            Ok(0)
        );
        assert_eq!(
            shadow_get(ecam_phys(CLAIMED_BDF, MSIX_OFF)),
            Some(0x0007_0011)
        );
    }

    /// The extension's refusal matrix: off-target offsets (PCI_COMMAND
    /// stays the ONLY other write), a chain carrying no `0x11`, and
    /// values outside the two-bit mask — all `Invalid`, nothing
    /// written.
    #[test]
    fn r36_4_msix_mc_write_refusals_are_typed_and_write_nothing() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, handle_slot) = claimed_device();
        let root_h = crate::cnode_h(&*space, root);
        seed_msix_chain(CLAIMED_BDF);

        for (offset, value, why) in [
            (u64::from(MSIX_OFF) + 4, 0x8000_0000u64, "the table-BIR dword refuses"),
            (u64::from(MSIX_OFF) + 8, 0x8000_0000, "the PBA dword refuses"),
            (0xC8u64, 0x8000_0000, "a non-MSI-X cap's base refuses"),
            (u64::from(MSIX_OFF), 0x8000_0001, "an off-mask bit refuses"),
            (u64::from(MSIX_OFF), 0x0001_0000, "a table-size bit refuses"),
        ] {
            assert!(
                matches!(
                    space.device_cfg(
                        root_h,
                        handle_slot,
                        offset,
                        abi::DEVICE_CFG_DIR_WRITE,
                        value,
                    ),
                    Err(ClaimError::Invalid(_))
                ),
                "{why} must refuse Invalid"
            );
        }
        assert_eq!(
            shadow_get(ecam_phys(CLAIMED_BDF, MSIX_OFF)),
            Some(0x0000_0011),
            "no refused call wrote the shadow"
        );

        // No MSI-X cap in the chain — the same offset is refused.
        seed_shadow(ecam_phys(CLAIMED_BDF, 0xC8), 0x0000_0001); // PM next = 0
        assert!(
            matches!(
                space.device_cfg(
                    root_h,
                    handle_slot,
                    u64::from(MSIX_OFF),
                    abi::DEVICE_CFG_DIR_WRITE,
                    0x8000_0000,
                ),
                Err(ClaimError::Invalid(_))
            ),
            "no 0x11 cap in the walked chain refuses"
        );
    }

    /// The claim-authority gate is identical to PCI_COMMAND's: a
    /// foreign root's copied handle and a dead claim generation both
    /// refuse on the plumbing band.
    #[test]
    fn r36_4_msix_mc_write_is_claim_authority_gated() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, handle_slot) = claimed_device();
        let root_h = crate::cnode_h(&*space, root);
        seed_msix_chain(CLAIMED_BDF);

        let other = space.test_create_cnode(6).expect("other CNode");
        let other_h = space
            .test_handle_for(CapType::CNode, other)
            .expect("other handle");
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::CNode, CapRights::ALL, other),
            )
            .expect("other cnode cap");
        space
            .test_copy_cap(root, handle_slot, 3, 6)
            .expect("handle copy into other");
        assert!(
            matches!(
                space.device_cfg(
                    other_h,
                    6,
                    u64::from(MSIX_OFF),
                    abi::DEVICE_CFG_DIR_WRITE,
                    0x8000_0000,
                ),
                Err(ClaimError::CapPlumbing(_))
            ),
            "a foreign root's copied handle refuses"
        );

        // Dead generation: anchor revoke kills every claim cap's edge.
        space.revoke_cap_in_slot(root, 30).expect("anchor revoke");
        assert!(
            matches!(
                space.device_cfg(
                    root_h,
                    handle_slot,
                    u64::from(MSIX_OFF),
                    abi::DEVICE_CFG_DIR_WRITE,
                    0x8000_0000,
                ),
                Err(ClaimError::CapPlumbing(_))
            ),
            "a dead claim generation refuses"
        );
    }

    /// `door_msix_cap_offset` — the door's own bounded cap walk:
    /// finds the `0x11` cap, `Ok(None)` on absent / looped /
    /// header-pointing / 32-hop chains. Re-aim (a-mm-rrc-corr): the
    /// walk returns `Result` — `Ok` asserts the walk ran; a transient
    /// ECAM refusal is `Err`, never a fabricated `None`.
    #[test]
    fn r36_4_door_msix_cap_offset_walk() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        install_door_mcfg();
        let bdf = dev_bdf(CLAIMED_BDF);

        // The pinned chain: 0x34 → PM@0xC8 → MSI-X@0xE0 → 0.
        seed_msix_chain(CLAIMED_BDF);
        assert_eq!(ecam::door_msix_cap_offset(bdf), Ok(Some(MSIX_OFF)));

        // Empty chain (CAP_PTR 0).
        ecam::ECAM_TEST_SHADOW.lock().clear();
        assert_eq!(ecam::door_msix_cap_offset(bdf), Ok(None));

        // A chain with no 0x11 — PM only. Re-aim (a-pci-corr): CapList
        // set so the None still comes from the chain, not the gate.
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_shadow(ecam_phys(CLAIMED_BDF, 0x04), 0x0010_0000);
        seed_shadow(ecam_phys(CLAIMED_BDF, 0x34), 0x0000_00C8);
        seed_shadow(ecam_phys(CLAIMED_BDF, 0xC8), 0x0000_0001);
        assert_eq!(ecam::door_msix_cap_offset(bdf), Ok(None));

        // A self-loop on a non-MSI-X cap — terminates as None.
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_shadow(ecam_phys(CLAIMED_BDF, 0x04), 0x0010_0000);
        seed_shadow(ecam_phys(CLAIMED_BDF, 0x34), 0x0000_00E0);
        seed_shadow(ecam_phys(CLAIMED_BDF, MSIX_OFF), 0x0000_E001);
        assert_eq!(ecam::door_msix_cap_offset(bdf), Ok(None));

        // A pointer into the header — bounded refusal.
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_shadow(ecam_phys(CLAIMED_BDF, 0x04), 0x0010_0000);
        seed_shadow(ecam_phys(CLAIMED_BDF, 0x34), 0x0000_0020);
        assert_eq!(ecam::door_msix_cap_offset(bdf), Ok(None));

        // F-PCI-1-2's gate itself: CapList clear → the 0x34 pointer
        // is never trusted even when seeded.
        ecam::ECAM_TEST_SHADOW.lock().clear();
        seed_shadow(ecam_phys(CLAIMED_BDF, 0x04), 0x0000_0000);
        seed_shadow(ecam_phys(CLAIMED_BDF, 0x34), 0x0000_00E0);
        seed_shadow(ecam_phys(CLAIMED_BDF, MSIX_OFF), 0x0000_0011);
        assert_eq!(ecam::door_msix_cap_offset(bdf), Ok(None));
    }

    // ── pt-model pins: the authored surfaces + the Msi model ─────

    /// The e1000-class 256 B image (r32_3 shape): PM@0xC8 → MSI@0xD0
    /// (64-bit msg_ctrl) → MSI-X@0xE0 → end.
    fn e1000_image() -> [u8; 256] {
        let mut img = [0u8; 256];
        fn dw(img: &mut [u8; 256], off: usize, v: u32) {
            img[off..off + 4].copy_from_slice(&v.to_le_bytes());
        }
        dw(&mut img, 0x00, 0x100E_8086);
        dw(&mut img, 0x04, 0x0230_0007);
        dw(&mut img, 0x08, 0x0200_0003);
        dw(&mut img, 0x10, 0xC10A_0000);
        dw(&mut img, 0x3C, 0x0000_0105);
        img[0x34] = 0xC8;
        img[0xC8] = 0x01;
        img[0xC9] = 0xD0;
        dw(&mut img, 0xCA, 0x0000_2022);
        img[0xD0] = 0x05;
        img[0xD1] = 0xE0;
        dw(&mut img, 0xD2, 0x0080_0080);
        img[0xE0] = 0x11;
        img[0xE1] = 0x00;
        dw(&mut img, 0xE2, 0x0000_0000);
        dw(&mut img, 0xE4, 0x0000_0001);
        dw(&mut img, 0xE8, 0x0000_0801);
        img
    }

    /// A journaling door mock for the pt model.
    struct MockDoor {
        log: Vec<DoorEvent>,
        cfg: [u8; 256],
        cfg_reads: usize,
        /// The authored pair `interrupt_msi_bind` answers with.
        bind_answer: (u32, u32),
        /// Set when the bind must refuse with a code.
        refuse_bind: Option<u64>,
    }

    impl MockDoor {
        fn new(cfg: [u8; 256]) -> Self {
            Self {
                log: Vec::new(),
                cfg,
                cfg_reads: 0,
                bind_answer: (0xFEE0_0000 | (0xFF << 5) | (1 << 4), 0),
                refuse_bind: None,
            }
        }
        fn action_log(&self) -> &[DoorEvent] {
            &self.log[self.cfg_reads.min(self.log.len())..]
        }
    }

    impl PtDoor for MockDoor {
        fn device_cfg_read(&mut self, offset: u16) -> Result<u32, u64> {
            self.log.push(DoorEvent::CfgRead { offset });
            self.cfg_reads += 1;
            let o = usize::from(offset);
            Ok(u32::from_le_bytes(self.cfg[o..o + 4].try_into().unwrap()))
        }
        fn device_cfg_write_command(&mut self, command: u16) -> Result<(), u64> {
            self.log.push(DoorEvent::CfgWriteCommand { command });
            Ok(())
        }
        fn device_cfg_write_msix_mc(&mut self, offset: u16, mc: u32) -> Result<(), u64> {
            self.log.push(DoorEvent::CfgWriteMsixMc { offset, mc });
            Ok(())
        }
        fn interrupt_msi_bind(
            &mut self,
            table_index: u64,
            notification: u64,
            badge: u64,
            out_slot: u64,
        ) -> Result<(u32, u32), u64> {
            self.log.push(DoorEvent::InterruptMsiBind {
                table_index,
                notification,
                badge,
                out_slot,
            });
            match self.refuse_bind {
                Some(code) => Err(code),
                None => Ok(self.bind_answer),
            }
        }
        fn gmem_map_iomem(&mut self, iomem: u64, gpa: u64, perms: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::GmemMapIoMem { iomem, gpa, perms });
            Ok(())
        }
        fn gmem_unmap(&mut self, gpa: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::GmemUnmap { gpa });
            Ok(())
        }
        fn dma_domain_create(&mut self, authority: u64) -> Result<u64, u64> {
            self.log.push(DoorEvent::DmaDomainCreate { authority });
            Err(0xDEAD)
        }
        fn dma_map(
            &mut self,
            domain: u64,
            iova: u64,
            frame: u64,
            len: u64,
            _p: u64,
        ) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaMap { domain, iova, frame, len });
            Err(0xDEAD)
        }
        fn dma_unmap(&mut self, domain: u64, iova: u64, len: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaUnmap { domain, iova, len });
            Err(0xDEAD)
        }
        fn dma_attach(&mut self, domain: u64, device: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaAttach { domain, device });
            Err(0xDEAD)
        }
        fn dma_detach(&mut self, domain: u64, device: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaDetach { domain, device });
            Err(0xDEAD)
        }
        fn dma_quiesce(&mut self, domain: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaQuiesce { domain });
            Err(0xDEAD)
        }
        fn interrupt_bind(&mut self, irq: u64, notification: u64, badge: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::InterruptBind {
                irq,
                notification,
                badge,
            });
            Err(0xDEAD)
        }
        fn irq_ack(&mut self, irq: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::IrqAck { irq });
            Ok(())
        }
        fn vm_inject(&mut self, vector: u8) -> Result<(), u64> {
            self.log.push(DoorEvent::VmInject { vector });
            Ok(())
        }
        fn frame_free(&mut self, frame: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::FrameFree { frame });
            Ok(())
        }
        fn anchor_revoke(&mut self, anchor: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::AnchorRevoke { anchor });
            Ok(())
        }
    }

    fn shadow_build(door: &mut MockDoor) -> CfgShadow {
        let declared = [0u32; SLOT_COUNT];
        CfgShadow::build(door, declared).expect("shadow builds")
    }

    /// The authored chain (36.4): every walked cap served, the authored
    /// list carries the message-signaled write surfaces, the write
    /// policy splits MSI-program / msg-ctrl-forward / read-only.
    #[test]
    fn r36_4_shadow_authored_caps_and_write_policy() {
        let mut door = MockDoor::new(e1000_image());
        let mut shadow = shadow_build(&mut door);

        assert_eq!(shadow.capabilities(), &[0xC8, 0xD0, 0xE0]);
        assert_eq!(shadow.hidden_caps(), &[] as &[u8]);
        assert_eq!(
            shadow.authored_caps(),
            &[(0xD0, 0x05), (0xE0, 0x11)],
            "MSI + MSI-X authored, walk order"
        );

        // MSI programmable fields shadow-commit.
        assert_eq!(
            shadow.write(&mut door, 0xD4, 4, 0xFEE0_0000),
            Ok(WriteVerdict::MsiProgrammed { cap: 0xD0 })
        );
        assert_eq!(shadow.read(0xD4, 4), Ok(0xFEE0_0000));
        // The 64-bit cap's msg-data dword is at cap+12.
        assert_eq!(
            shadow.write(&mut door, 0xD0 + 0x0C, 2, 0x0060),
            Ok(WriteVerdict::MsiProgrammed { cap: 0xD0 })
        );
        assert_eq!(shadow.read(0xD0 + 0x0C, 2), Ok(0x0060));
        // An MSI read-only byte (cap byte0 = id) drops, no door call.
        assert_eq!(
            shadow.write(&mut door, 0xD0, 1, 0xFF),
            Ok(WriteVerdict::Dropped {
                class: DropClass::ReadOnly
            })
        );

        // MSI-X msg-ctrl dword — the bounded door write.
        assert_eq!(
            shadow.write(&mut door, 0xE0, 4, 0xC000_0000),
            Ok(WriteVerdict::MsixMcForwarded {
                cap: 0xE0,
                mc: 0xC000_0000
            })
        );
        assert!(
            door.action_log()
                .iter()
                .any(|e| matches!(
                    e,
                    DoorEvent::CfgWriteMsixMc {
                        offset: 0xE0,
                        mc: 0xC000_0000
                    }
                )),
            "the msg-ctrl write rode the door"
        );
        assert_eq!(shadow.read(0xE0, 4), Ok(0xC000_0011));
        // MSI-X table-BIR / PBA dwords — read-only drops.
        assert_eq!(
            shadow.write(&mut door, 0xE4, 4, 0xFFFF_FFFF),
            Ok(WriteVerdict::Dropped {
                class: DropClass::ReadOnly
            })
        );
        assert_eq!(
            shadow.write(&mut door, 0xE8, 4, 0xFFFF_FFFF),
            Ok(WriteVerdict::Dropped {
                class: DropClass::ReadOnly
            })
        );
        // A msg-ctrl write reaching no permitted bit drops too.
        assert_eq!(
            shadow.write(&mut door, 0xE0, 2, 0xFFFF),
            Ok(WriteVerdict::Dropped {
                class: DropClass::ReadOnly
            })
        );
        assert_eq!(shadow.drops().count(DropClass::ReadOnly), 4);
    }

    /// The `Msi` model's full chain on the door surface: bind mints
    /// through row 77 and records the authored pair; program records
    /// the guest vector; notify maps the badge to `VM_INJECT` of the
    /// guest vector; ack re-arms the binding on the minted cap.
    #[test]
    fn r36_4_msi_model_bind_program_notify_ack() {
        let mut door = MockDoor::new(e1000_image());
        let mut msi = Msi::new();

        let (addr, data) = msi
            .bind(&mut door, 1, 112, 1 << 41, 131)
            .expect("bind mints");
        assert_eq!(addr, door.bind_answer.0);
        assert_eq!(data, door.bind_answer.1);
        assert!(msi.is_bound(1));
        assert_eq!(msi.authored(1), Some(door.bind_answer));
        assert_eq!(msi.cap_slot(1), Some(131));
        assert!(
            door.log.iter().any(|e| matches!(
                e,
                DoorEvent::InterruptMsiBind {
                    table_index: 1,
                    notification: 112,
                    badge: 0x200_0000_0000,
                    out_slot: 131,
                }
            )),
            "the bind rode row 77 through the door"
        );

        // program records the guest vector and returns the authored
        // pair to publish.
        assert_eq!(msi.program(1, 0x60), Some(door.bind_answer));
        assert_eq!(msi.program(9, 0x60), None, "unbound index");

        // notify: badge hit on a bound+programmed route injects the
        // guest vector — never the authored pair's kernel encoding.
        let mut outcomes = [NotifyOutcome::Unprogrammed { table_index: 0 }; 4];
        let n = msi
            .notify(&mut door, 1 << 41, &mut outcomes)
            .expect("notify");
        assert_eq!(n, 1);
        assert_eq!(
            outcomes[0],
            NotifyOutcome::Injected {
                table_index: 1,
                vector: 0x60
            }
        );
        assert!(
            door.log.iter().any(|e| matches!(
                e,
                DoorEvent::VmInject { vector: 0x60 }
            )),
            "the guest's programmed vector was injected"
        );

        // A badge on an unprogrammed route — evidence, no injection.
        msi.bind(&mut door, 2, 112, 1 << 42, 132).expect("second bind");
        let n = msi
            .notify(&mut door, 1 << 42, &mut outcomes)
            .expect("notify");
        assert_eq!(n, 1);
        assert_eq!(outcomes[0], NotifyOutcome::Unprogrammed { table_index: 2 });
        assert_eq!(
            door.log
                .iter()
                .filter(|e| matches!(e, DoorEvent::VmInject { .. }))
                .count(),
            1,
            "no fabricated injection for the unprogrammed route"
        );

        // No badge — notify is a no-op.
        let n = msi.notify(&mut door, 0, &mut outcomes).expect("notify");
        assert_eq!(n, 0);

        // ack on the minted cap = the binding's re-arm.
        assert_eq!(msi.ack(&mut door, 1), Some(Ok(())));
        assert!(
            door.log
                .iter()
                .any(|e| matches!(e, DoorEvent::IrqAck { irq: 131 }))
        );
        assert_eq!(msi.ack(&mut door, 9), None, "unbound index");
    }

    /// The bind refusal surfaces the door's code verbatim.
    #[test]
    fn r36_4_msi_model_bind_refusal_carries_the_door_code() {
        let mut door = MockDoor::new(e1000_image());
        door.refuse_bind = Some(abi::SYS_ERR_MSI_IR_ABSENT);
        let mut msi = Msi::new();
        let err = msi
            .bind(&mut door, 0, 112, 1 << 40, 130)
            .expect_err("the refusal carries through");
        assert_eq!(
            err,
            MsiError::Bind {
                code: abi::SYS_ERR_MSI_IR_ABSENT
            }
        );
        assert!(!msi.is_bound(0), "a refused bind records nothing");
    }

    // ── source pins ───────────────────────────────────────────────

    /// The wiring: the twin `MSIX_MSG_CTRL_DOOR_MASK` constants, the
    /// ecam walk/write legs, the space arm + journal, the libveridian
    /// shim, the `PtDoor`/`DoorEvent` surface, the leg prints.
    #[test]
    fn r36_4_source_wiring() {
        let shared = read_anchor("shared/src/syscall_abi.rs");
        for needle in [
            "MSIX_MSG_CTRL_DOOR_MASK: u64 = 0xC000_0000",
            "MSI-X message-control",
        ] {
            assert!(shared.contains(needle), "shared twin missing `{needle}`");
        }
        let abi_f = read_anchor("kernel/src/syscall/abi.rs");
        for needle in [
            "MSIX_MSG_CTRL_DOOR_MASK: u64 = 0xC000_0000",
            "MSI-X message-control",
        ] {
            assert!(abi_f.contains(needle), "kernel twin missing `{needle}`");
        }
        let ecam_f = read_anchor("kernel/src/pci/ecam.rs");
        for needle in [
            "pub fn door_msix_cap_offset",
            "pub fn door_cfg_write_msix_mc",
            "MSIX_MSG_CTRL_DOOR_MASK",
        ] {
            assert!(ecam_f.contains(needle), "ecam missing `{needle}`");
        }
        let space = read_anchor("kernel/src/cap/space.rs");
        for needle in [
            "door_msix_cap_offset",
            "MSIX_MSG_CTRL_DOOR_MASK",
            "msix mc bdf=",
            "door_cfg_write_msix_mc",
        ] {
            assert!(space.contains(needle), "cap/space missing `{needle}`");
        }
        let shim = read_anchor("libveridian/src/syscalls.rs");
        for needle in [
            "pub fn device_cfg_write_msix_mc",
            "DEVICE_CFG_DIR_WRITE",
        ] {
            assert!(shim.contains(needle), "libveridian missing `{needle}`");
        }
        let pt = read_anchor("vmm_smoke/src/pt/mod.rs");
        for needle in [
            "pub mod msi",
            "fn device_cfg_write_msix_mc",
            "fn interrupt_msi_bind",
            "CfgWriteMsixMc",
            "InterruptMsiBind",
        ] {
            assert!(pt.contains(needle), "pt/mod missing `{needle}`");
        }
        let shadow_f = read_anchor("vmm_smoke/src/pt/cfgshadow.rs");
        for needle in [
            "CAP_ID_MSI",
            "CAP_ID_MSIX",
            "MSIX_MC_DOOR_MASK",
            "MsiProgrammed",
            "MsixMcForwarded",
            "authored_caps",
            "msi_dword_mask",
        ] {
            assert!(shadow_f.contains(needle), "cfgshadow missing `{needle}`");
        }
        let msi_f = read_anchor("vmm_smoke/src/pt/msi.rs");
        for needle in [
            "pub struct Msi",
            "pub fn bind",
            "pub fn program",
            "pub fn notify",
            "pub fn ack",
            "MAX_MSI_ROUTES",
        ] {
            assert!(msi_f.contains(needle), "pt/msi missing `{needle}`");
        }
        let leg = read_anchor("vmm_smoke/src/pt_leg.rs");
        for needle in [
            "pt msi vblk msix arm",
            // 38.2: the chain walk is the shared `dev_cap_walk` — the
            // vblk label still emits `pt msi vblk chain cap@…:…`.
            "dev_cap_walk(handle, \"msi vblk\")",
            "\" chain \"",
            "pt msi inject index=",
            "pt msi e1000 cap addr write verdict=",
            "device_cfg_write_msix_mc",
        ] {
            assert!(leg.contains(needle), "pt_leg missing `{needle}`");
        }
    }
}
