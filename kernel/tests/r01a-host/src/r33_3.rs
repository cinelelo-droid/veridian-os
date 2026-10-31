//! Phase 33.3 — the e1000 driver-coherence surface (ratified DQ
//! dispositions, plan row 33.3):
//!
//! - **DQ-33-3(a)** — a multi-page `MmioWindow` mints `len/4096`
//!   per-page `size_bits == 12` IoMem caps in declared order
//!   (contiguous slots); the claim refuses only when the program's
//!   page count exceeds the grown claim budget (bound honesty — never
//!   a silently truncated window set).
//! - **DQ-33-2** — an I/O BAR stays `BarIo`-recorded, un-mirrored, and
//!   its shadow dword is read-only: a guest write drops without a door
//!   call and without touching the image. Pin comment of record: the
//!   Linux `e1000e` probe calls `pci_enable_device_mem()` /
//!   `pci_request_selected_regions()` on `IORESOURCE_MEM` bars only —
//!   the I/O BAR is never enabled, so the honest deny covers the real
//!   driver's program.
//! - **DQ-33-4(a)** — `cfgshadow` splices MSI (`0x05`) and MSI-X
//!   (`0x11`) out of the guest-visible cap chain (`CapHidden`
//!   journal), curates BAR1/BAR3 unassigned (all-zero reads, never a
//!   fabricated extent), and serves PCI_EXP real-and-read-only.
//!   **36.4 (A-36-2) closed the cap half**: MSI/MSI-X are authored
//!   caps — the walked chain serves verbatim and the authored-write
//!   policy owns their registers; BAR curation stands.
//! - **P33-R4** — a guest write probing a curated BAR's span counts
//!   under `DropClass::Excised`; an authored MSI/MSI-X cap's
//!   non-writable fields drop `ReadOnly` (36.4).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        CapabilitySpace, ClaimError, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE,
    };
    use crate::mm::pmm::PMM;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DECLARED_DEVICE_NAMESPACE, DeviceId, DeviceTree, DeviceType, MmioWindow, PlatformDevice,
    };
    use crate::platform::error::PlatformError;
    use crate::platform::interrupt::InterruptSource;
    use crate::platform::ownership;
    use crate::vmm_pt::barmirror::BarMirror;
    use crate::vmm_pt::cfgshadow::{
        CfgShadow, DropClass, WriteVerdict, BAR_COUNT, SLOT_COUNT,
    };
    use crate::vmm_pt::{
        ClaimedWindow, DoorEvent, PtDoor, GMAP_RW, INVENTORY_MAX_MMIO, MAX_CLAIM_WINDOWS,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;
    use crate::syscall::SYS_ERR_VM_INVALID;

    // ── claim-side helpers (r26_5 idiom, self-contained) ───────────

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

    fn tree_with_window(id: u64, phys: u64, len: u64) -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(DECLARED_DEVICE_NAMESPACE, id),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(phys, len)
            .expect("window declares"),
        )
        .expect("device registers");
        Box::leak(Box::new(tree))
    }

    fn fresh_space_with(tree: &'static DeviceTree<512>) -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(tree);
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

    // ── pt-model fixture (r32_3 idiom, extended for the curated
    //    program + a mid-chain PCI_EXP cap) ─────────────────────────

    /// Guest MMIO aperture the pins validate against.
    const APERTURE: crate::vmm_pt::barmirror::Aperture =
        crate::vmm_pt::barmirror::Aperture {
            lo: 0xC000_0000,
            hi: 0xFE00_0000,
        };

    /// The REAL e1000 BAR program (r32-4 probe log): BAR0 mem32
    /// 128 KiB, BAR1 mem32 128 KiB, BAR2 io@0x6060, BAR3 mem32 16 KiB
    /// (the MSI-X window BAR).
    const BAR0_PHYS: u64 = 0xC10A_0000;
    const BAR1_PHYS: u64 = 0xC108_0000;
    const BAR3_PHYS: u64 = 0xC10C_0000;
    /// DDENV-install slot of the claim's first IoMem cap (the model's
    /// numbering — slots are arbitrary here).
    const SLOT_MMIO0: u64 = 40;

    /// The e1000-class image extended with a MID-CHAIN PCI_EXP cap
    /// between MSI and MSI-X — the authored chain keeps every walked
    /// cap guest-reachable; MSI/MSI-X are the authored-write surfaces.
    fn curated_e1000_image() -> [u8; 256] {
        let mut img = [0u8; 256];
        fn dw(img: &mut [u8; 256], off: usize, v: u32) {
            img[off..off + 4].copy_from_slice(&v.to_le_bytes());
        }
        dw(&mut img, 0x00, 0x100E_8086);
        dw(&mut img, 0x04, 0x0230_0007);
        dw(&mut img, 0x08, 0x0200_0003);
        dw(&mut img, 0x10, BAR0_PHYS as u32); // BAR0 mem32
        dw(&mut img, 0x14, BAR1_PHYS as u32); // BAR1 mem32 (curated)
        dw(&mut img, 0x18, 0x0000_6061); // BAR2 io base 0x6060
        dw(&mut img, 0x1C, BAR3_PHYS as u32); // BAR3 mem32 (curated)
        dw(&mut img, 0x3C, 0x0000_0105);
        img[0x34] = 0xC8;
        // PM @0xC8 → MSI @0xD0.
        img[0xC8] = 0x01;
        img[0xC9] = 0xD0;
        dw(&mut img, 0xCA, 0x0000_2022);
        // MSI @0xD0 → PCI_EXP @0xE0. msg_ctrl 0x0080: 64-bit addressing
        // → the cap spans 14 bytes [0xD0, 0xDE).
        img[0xD0] = 0x05;
        img[0xD1] = 0xE0;
        dw(&mut img, 0xD2, 0x0080_0080);
        // PCI_EXP @0xE0 → MSI-X @0xF0 (capability version in [0xE2]).
        img[0xE0] = 0x10;
        img[0xE1] = 0xF0;
        dw(&mut img, 0xE2, 0x0000_8C12);
        // MSI-X @0xF0 → end. msg_ctrl=0, table BIR=3 @0, PBA BIR=3 @0x400.
        img[0xF0] = 0x11;
        img[0xF1] = 0x00;
        dw(&mut img, 0xF2, 0x0000_0000);
        dw(&mut img, 0xF4, 0x0000_0003);
        dw(&mut img, 0xF8, 0x0000_0403);
        img
    }

    /// The curated declaration the real e1000 program uses (DQ-33-4):
    /// BAR0's real 128 KiB is advertised; BAR1 + BAR3 are unassigned;
    /// BAR2 (I/O) advertises nothing. Index 6 is the authored ROM
    /// row (38.2) — absent here.
    fn curated_declared_len() -> [u32; SLOT_COUNT] {
        [0x2_0000, 0, 0, 0, 0, 0, 0]
    }

    /// A journaling door mock (r32_3 idiom, trimmed).
    struct MockDoor {
        log: Vec<DoorEvent>,
        cfg: [u8; 256],
        committed: Vec<(u64, u64)>,
        cfg_reads: usize,
    }

    impl MockDoor {
        fn new(cfg: [u8; 256]) -> Self {
            Self {
                log: Vec::new(),
                cfg,
                committed: Vec::new(),
                cfg_reads: 0,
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
            Ok((0xFEE0_0000, 0))
        }
        fn gmem_map_iomem(&mut self, iomem: u64, gpa: u64, perms: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::GmemMapIoMem { iomem, gpa, perms });
            self.committed.push((gpa, 0x1000));
            Ok(())
        }
        fn gmem_unmap(&mut self, gpa: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::GmemUnmap { gpa });
            match self.committed.iter().position(|&(lo, l)| lo == gpa && l == 0x1000) {
                Some(i) => {
                    self.committed.remove(i);
                    Ok(())
                }
                None => Err(SYS_ERR_VM_INVALID),
            }
        }
        fn dma_domain_create(&mut self, authority: u64) -> Result<u64, u64> {
            self.log.push(DoorEvent::DmaDomainCreate { authority });
            Err(SYS_ERR_VM_INVALID)
        }
        fn dma_map(&mut self, domain: u64, iova: u64, frame: u64, len: u64, _p: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaMap { domain, iova, frame, len });
            Err(SYS_ERR_VM_INVALID)
        }
        fn dma_unmap(&mut self, domain: u64, iova: u64, len: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaUnmap { domain, iova, len });
            Err(SYS_ERR_VM_INVALID)
        }
        fn dma_attach(&mut self, domain: u64, device: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaAttach { domain, device });
            Err(SYS_ERR_VM_INVALID)
        }
        fn dma_detach(&mut self, domain: u64, device: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaDetach { domain, device });
            Err(SYS_ERR_VM_INVALID)
        }
        fn dma_quiesce(&mut self, domain: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::DmaQuiesce { domain });
            Err(SYS_ERR_VM_INVALID)
        }
        fn interrupt_bind(&mut self, irq: u64, notification: u64, badge: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::InterruptBind { irq, notification, badge });
            Err(SYS_ERR_VM_INVALID)
        }
        fn irq_ack(&mut self, irq: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::IrqAck { irq });
            Err(SYS_ERR_VM_INVALID)
        }
        fn vm_inject(&mut self, vector: u8) -> Result<(), u64> {
            self.log.push(DoorEvent::VmInject { vector });
            Err(SYS_ERR_VM_INVALID)
        }
        fn frame_free(&mut self, frame: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::FrameFree { frame });
            Err(SYS_ERR_VM_INVALID)
        }
        fn anchor_revoke(&mut self, anchor: u64) -> Result<(), u64> {
            self.log.push(DoorEvent::AnchorRevoke { anchor });
            Err(SYS_ERR_VM_INVALID)
        }
    }

    // ── DQ-33-3(a): multi-page mint ────────────────────────────────

    /// `len = 0x2000` mints exactly two per-page `size_bits == 12`
    /// IoMem caps at consecutive slots in declared order, then the
    /// device handle — the map-arm shape the guest can actually serve.
    #[test]
    fn r33_3_multi_page_window_mints_per_page_caps() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(31, 0xFE40_0000, 0x2000));
        space
            .device_claim(&caller_cap, packed(1, 31), 0, 10, 0, 30)
            .expect("two-page window claims");
        for p in 0..2u64 {
            let cap = space
                .test_slot_cap(root, (10 + p) as usize)
                .expect("per-page cap installed");
            assert_eq!(cap.cap_type, CapType::IoMem);
            let frame = space
                .frame_object(cap.object_ref)
                .expect("claim-minted frame");
            assert_eq!(frame.size_bits(), crate::syscall::FRAME_OBJECT_SIZE_BITS_4K);
            assert_eq!(frame.phys_base().as_u64(), 0xFE40_0000 + p * 0x1000);
        }
        assert_eq!(
            space.test_slot_cap(root, 12).map(|c| c.cap_type),
            Some(CapType::VirtioDevice),
            "the device handle trails the page run"
        );
    }

    /// The 33.3 claim-budget refusal: a window needing more pages than
    /// `MAX_CLAIM_IOMEM_PAGES` fails the WHOLE claim — nothing minted,
    /// nothing bound, DEVICE_FAILED (never a truncated window set).
    #[test]
    fn r33_3_over_budget_window_refuses_whole_claim() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        // 5 MiB window: {21,21} + 256×12 = 258 mints > 192 — the
        // A-38-1 chunk bound still holds a ceiling.
        let (mut space, root, caller_cap) =
            fresh_space_with(tree_with_window(32, 0xFE40_0000, 0x50_0000));
        assert_eq!(
            space.device_claim(&caller_cap, packed(1, 32), 0, 10, 0, 30),
            Err(ClaimError::Failed)
        );
        for slot in 10..14usize {
            assert!(
                space.test_slot_cap(root, slot).is_none(),
                "no caps minted on a refused claim"
            );
        }
        assert!(
            space.test_slot_cap(root, 30).is_none(),
            "the anchor does not survive a refused claim"
        );
    }

    /// Bound honesty at declaration: a non-page-multiple length and a
    /// zero length still cannot even declare — `MmioWindow`'s contract
    /// is unchanged (the claim's `len % 4096 != 0` belt re-check is
    /// unreachable through the honest path).
    #[test]
    fn r33_3_non_page_multiple_and_zero_len_still_refuse() {
        assert_eq!(
            MmioWindow::new(0xFE40_0000, 0x1800).unwrap_err(),
            PlatformError::InvalidProperty
        );
        assert_eq!(
            MmioWindow::new(0xFE40_0000, 0).unwrap_err(),
            PlatformError::EmptyInterval
        );
        assert_eq!(
            MmioWindow::new(0xFE40_0800, 0x1000).unwrap_err(),
            PlatformError::InvalidProperty,
            "unaligned base refuses at declaration"
        );
        let plan = crate::source_pins::read_anchor("kernel/src/cap/space.rs");
        assert!(
            plan.contains(crate::current_value("belt:claim_budget")) /* Re-aim (succ-table): exact at merged truth via the central table */, /* Re-aim (m38-2): budget aliases the shared contract */
            "the A-38-1 chunk budget covers the ptgpu program"
        );
        assert!(
            plan.contains(crate::current_value("belt:window_mintable")) /* Re-aim (succ-table): exact at merged truth via the central table */, /* Re-aim (m38-2): the page-multiple belt now routes through ddenv::window_mintable */
            "the restrict is lifted to page-multiples, not deleted"
        );
    }

    /// Claim-set bound consistency: `MAX_CLAIM_WINDOWS` (the vmm
    /// ClaimSet capacity) covers the authored inventory bound — under
    /// DDENV v2 (38.2) the ClaimSet holds window RECORDS, one per
    /// declared window, so the honest bound is `INVENTORY_MAX_MMIO`
    /// records (the e1000's 3 + headroom), not the mint count.
    #[test]
    fn r33_3_claim_set_bound_covers_real_program() {
        assert!(
            MAX_CLAIM_WINDOWS >= INVENTORY_MAX_MMIO,
            "the ClaimSet must hold every authored window record"
        );
        let src = crate::source_pins::read_anchor("kernel/src/platform/ownership.rs");
        assert!(
            src.contains("MAX_DEVICE_BINDINGS: usize = 256"),
            "the device-binding journal covers the A-38-1 mint bound"
        );
    }

    // ── DQ-33-4(a): curated excision ───────────────────────────────

    /// 36.4 (A-36-2): the walked chain serves verbatim — MSI and
    /// MSI-X are authored caps (no splice), the authored list records
    /// their (offset, id) write-policy surfaces, and a kept
    /// non-message cap stays real-and-read-only.
    #[test]
    fn r33_3_authored_caps_stay_in_chain() {
        let mut door = MockDoor::new(curated_e1000_image());
        let mut shadow = CfgShadow::build(&mut door, curated_declared_len()).expect("builds");

        // Guest-visible chain: PM @0xC8 → MSI @0xD0 → PCI_EXP @0xE0 →
        // MSI-X @0xF0 → 0 — every walked cap, nothing hidden.
        assert_eq!(shadow.capabilities(), &[0xC8, 0xD0, 0xE0, 0xF0]);
        assert_eq!(shadow.hidden_caps(), &[] as &[u8]);
        assert_eq!(
            shadow.authored_caps(),
            &[(0xD0, 0x05), (0xF0, 0x11)],
            "MSI + MSI-X authored"
        );
        assert_eq!(shadow.msix_cap(), Some(0xF0), "walked evidence kept");
        // The served links are the real ones — verbatim.
        assert_eq!(shadow.read(0x34, 1), Ok(0xC8), "CAP_PTR unchanged");
        assert_eq!(shadow.read(0xC9, 1), Ok(0xD0), "PM's next is the real MSI");
        assert_eq!(shadow.read(0xD1, 1), Ok(0xE0), "MSI's next is the real PCI_EXP");
        assert_eq!(shadow.read(0xE1, 1), Ok(0xF0), "PCI_EXP's next is the real MSI-X");
        // PCI_EXP content served real-and-read-only.
        assert_eq!(shadow.read(0xE0, 4), Ok(0x8C12_F010));
        assert_eq!(
            shadow.write(&mut door, 0xE0, 4, 0xDEAD_BEEF),
            Ok(WriteVerdict::Dropped {
                class: DropClass::ReadOnly
            }),
            "a kept cap is read-only"
        );
        // The authored caps' bytes read real.
        assert_eq!(shadow.read(0xD0, 4), Ok(0x0080_E005));
        assert_eq!(shadow.read(0xF0, 4), Ok(0x0000_0011));
    }

    /// The authored-write policy (36.4): MSI programmable fields
    /// shadow-commit (`MsiProgrammed`); the MSI-X msg-ctrl dword's
    /// Enable/FunctionMask forward through the bounded door write
    /// (`MsixMcForwarded`); every other byte in either span drops
    /// `ReadOnly`.
    #[test]
    fn r33_3_authored_cap_writes_program_or_forward() {
        let mut door = MockDoor::new(curated_e1000_image());
        let mut shadow = CfgShadow::build(&mut door, curated_declared_len()).expect("builds");

        // MSI msg-ctrl dword — the MME bits the write sets are in the
        // writable mask; shadowed into the image.
        assert_eq!(
            shadow.write(&mut door, 0xD0, 4, 0x0070_0000),
            Ok(WriteVerdict::MsiProgrammed { cap: 0xD0 })
        );
        // MSI message-address dword — fully writable.
        assert_eq!(
            shadow.write(&mut door, 0xD4, 4, 0xFEE0_0000),
            Ok(WriteVerdict::MsiProgrammed { cap: 0xD0 })
        );
        assert_eq!(shadow.read(0xD4, 4), Ok(0xFEE0_0000));
        // MSI-X msg-ctrl dword — Enable set forwards through the door.
        assert_eq!(
            shadow.write(&mut door, 0xF0, 4, 0x8000_0000),
            Ok(WriteVerdict::MsixMcForwarded {
                cap: 0xF0,
                mc: 0x8000_0000
            })
        );
        assert_eq!(shadow.read(0xF0, 4), Ok(0x8000_0011));
        assert!(
            door.action_log().iter().any(|e| matches!(
                e,
                DoorEvent::CfgWriteMsixMc {
                    offset: 0xF0,
                    mc: 0x8000_0000
                }
            )),
            "the msg-ctrl write rode the door"
        );
        // MSI-X PBA dword (cap+8) — real-and-read-only.
        assert_eq!(
            shadow.write(&mut door, 0xF8, 4, 0xAAAA_AAAA),
            Ok(WriteVerdict::Dropped {
                class: DropClass::ReadOnly
            })
        );
        // A byte write reaching no writable bit (MSI cap byte0 = id) —
        // dropped ReadOnly, no door call spent.
        assert_eq!(
            shadow.write(&mut door, 0xD0, 1, 0xFF),
            Ok(WriteVerdict::Dropped {
                class: DropClass::ReadOnly
            })
        );
        assert_eq!(shadow.drops().count(DropClass::ReadOnly), 2);
        assert_eq!(
            door.action_log()
                .iter()
                .filter(|e| matches!(e, DoorEvent::CfgWriteMsixMc { .. }))
                .count(),
            1,
            "only the msg-ctrl write reached the door"
        );
    }

    /// The curated BAR program (DQ-33-4): BAR1 + BAR3 read all-zero
    /// exactly like unimplemented BARs — never a fabricated extent —
    /// and a guest write to either drops under `Excised`. BAR0's
    /// unmap-first reprogram is preserved.
    #[test]
    fn r33_3_curated_bars_read_zero_and_writes_drop() {
        let mut door = MockDoor::new(curated_e1000_image());
        let mut shadow = CfgShadow::build(&mut door, curated_declared_len()).expect("builds");

        // Unassigned reads — the real bases never leak.
        assert_eq!(shadow.read(0x14, 4), Ok(0), "BAR1 reads unassigned");
        assert_eq!(shadow.read(0x1C, 4), Ok(0), "BAR3 reads unassigned");
        // The decoded record still knows the truth (evidence honesty).
        assert_eq!(shadow.bar_base(1), BAR1_PHYS);
        assert_eq!(shadow.bar_base(3), BAR3_PHYS);

        for off in [0x14u16, 0x1C] {
            assert_eq!(
                shadow.write(&mut door, off, 4, 0xFFFF_FFFF),
                Ok(WriteVerdict::Dropped {
                    class: DropClass::Excised
                }),
                "a curated BAR refuses even the size-probe write"
            );
        }
        assert_eq!(shadow.drops().count(DropClass::Excised), 2);

        // BAR0's program path is intact: probe advertises the real
        // 128 KiB extent, then the guest's rewrite lands.
        assert_eq!(
            shadow.write(&mut door, 0x10, 4, 0xFFFF_FFFF),
            Ok(WriteVerdict::BarProbe { bar: 0 })
        );
        assert_eq!(
            shadow.read(0x10, 4),
            Ok(0xFFFE_0000),
            "BAR0 advertises its real ~(128 KiB - 1) mask"
        );
        assert_eq!(
            shadow.write(&mut door, 0x10, 4, 0xD000_0000),
            Ok(WriteVerdict::BarProgram {
                bar: 0,
                base: 0xD000_0000
            }),
            "BAR0's reprogram still emits the mirror cue"
        );
    }

    // ── DQ-33-2: I/O BAR deny-and-document ─────────────────────────

    /// The I/O BAR serves its real dword read-only; a guest dword
    /// write is a `ReadOnly` drop — no door call, no image mutation.
    /// (Pin comment: Linux `e1000e` never enables this BAR —
    /// `pci_enable_device_mem()` claims `IORESOURCE_MEM` windows only.)
    #[test]
    fn r33_3_io_bar_real_dword_read_only() {
        let mut door = MockDoor::new(curated_e1000_image());
        let mut shadow = CfgShadow::build(&mut door, curated_declared_len()).expect("builds");
        assert_eq!(
            shadow.read(0x18, 4),
            Ok(0x0000_6061),
            "the shadow serves BAR2's real dword (io base 0x6060)"
        );
        let before = door.action_log().len();
        assert_eq!(
            shadow.write(&mut door, 0x18, 4, 0x0000_7001),
            Ok(WriteVerdict::Dropped {
                class: DropClass::ReadOnly
            }),
            "the write is denied, not shadowed, not forwarded"
        );
        assert_eq!(shadow.read(0x18, 4), Ok(0x0000_6061), "image intact");
        assert_eq!(door.action_log().len(), before, "no door call");
        // The mirror refuses it too — IoBarUnmirrored (DQ-32-10 kept).
        let windows = e1000_windows();
        let mut m = BarMirror::new(&shadow, &windows);
        assert_eq!(
            m.program(&mut door, 2, 0xC000_1000, APERTURE),
            Err(crate::vmm_pt::barmirror::MirrorError::IoBarUnmirrored { bar: 2 })
        );
    }

    // ── DQ-33-3(a) vmm side: the ≥32-page mirror span ──────────────

    /// The real BAR0 claim window — under DDENV v2 (38.2) ONE
    /// record carrying the 32-chunk extent (`chunk_count` 32 at
    /// SLOT_MMIO0); BAR0's phys is 4 KiB-chunked, so the leaf
    /// program stays 32 per-chunk maps.
    fn e1000_windows() -> [ClaimedWindow; 4] {
        let mut w = [ClaimedWindow {
            phys_base: 0,
            len: 0,
            cap_slot: 0,
            chunk_count: 0,
        }; 4];
        w[0] = ClaimedWindow {
            phys_base: BAR0_PHYS,
            len: 0x2_0000,
            cap_slot: SLOT_MMIO0,
            chunk_count: 32,
        };
        w
    }

    /// A ≥32-page mirror span: the whole real BAR0 extent binds, and
    /// `program` maps every page in window order with consecutive GPAs.
    #[test]
    fn r33_3_mirror_binds_full_128kib_span() {
        let mut door = MockDoor::new(curated_e1000_image());
        let shadow = CfgShadow::build(&mut door, curated_declared_len()).expect("builds");
        let mut m = BarMirror::new(&shadow, &e1000_windows());
        assert_eq!(m.leaf_count(0), 32, "the whole real extent binds");
        m.program(&mut door, 0, 0xD000_0000, APERTURE)
            .expect("mirror programs");
        let maps: Vec<&DoorEvent> = door
            .action_log()
            .iter()
            .filter(|e| matches!(e, DoorEvent::GmemMapIoMem { .. }))
            .collect();
        assert_eq!(maps.len(), 32);
        for (p, ev) in maps.iter().enumerate() {
            let DoorEvent::GmemMapIoMem { iomem, gpa, perms } = ev else {
                unreachable!()
            };
            assert_eq!(*iomem, SLOT_MMIO0 + p as u64);
            assert_eq!(*gpa, 0xD000_0000 + p as u64 * 0x1000);
            assert_eq!(*perms, GMAP_RW);
        }
        assert_eq!(m.installed_gpa(0), Some(0xD000_0000));
        // Unmap-first reprogram preserved on the grown span.
        m.program(&mut door, 0, 0xD100_0000, APERTURE)
            .expect("reprogram converges");
        assert_eq!(m.installed_gpa(0), Some(0xD100_0000));
    }
}
