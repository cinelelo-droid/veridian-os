//! Phase 25.8 — interrupt-remapping data model + attach gate pins (R0.7
//! GAP-25-3, ruling P25-R5, DQ-25-8).
//!
//! REAL behavioral coverage:
//! - Source-id→IRTE indexing (direct-mapped: index == VT-d source-id)
//!   and IRTA table sizing (`ir_table_size_sel`/`ir_table_order`) against
//!   `intel_encoding`'s `irta_entry_count`.
//! - The `intel_ir::IrEnable` §5.4 state machine on synthetic registers:
//!   IRTA→SIRTP→IRTPS→IRE→IRES ordering, GCMD desired-state composition,
//!   ECAP.IR-absent refusal before any write, and both poll timeouts.
//! - `IommuIrState` attach verdicts (enabled+programmed → proceed;
//!   absent → refused; enabled but wrong source-id → refused).
//! - The `dma_domain_attach_device` gate re-pointed (B1 harness shape):
//!   the same verdicts observed through the real syscall path.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::DmaDomainError;
    use crate::intel_encoding::{
        GCMD_IRE, GCMD_SIRTP, GCMD_SRTP, GSTS_IRES, GSTS_IRTPS, encode_irte_fixed,
        encode_irta, irte_present, irte_source_id, irte_sq, irte_svt, irta_entry_count,
        vtd_source_id, IRTE_SQ_FULL, IRTE_SVT_ALL,
    };
    use crate::intel_ir::{
        IRTE_ATTACH_DEST, IRTE_ATTACH_VECTOR, IR_TABLE_MAX_SID, IR_TABLE_MAX_SIZE_SEL,
        IrEnable, IrEnableError, IrEnableStage, IrRegs, ir_table_order, ir_table_size_sel,
        irte_index,
    };
    use crate::pci::device::Bdf;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::broker::DeviceBroker;
    use crate::platform::device_tree::{
        AuthorityGrantClass, DeviceId, DeviceScope, DeviceTree, DeviceType, IommuIrState,
        IommuUnit, IommuUnitId, IrAttachDeny, PlatformDevice, MAX_UNIT_IR_SIDS,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::platform::wiring::PHASE2_BROKER;
    use crate::virtio::handoff::register_device;
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    // ── IRTE indexing + table sizing ──────────────────────────────────

    /// Direct-mapped indexing: the IRTE index IS the VT-d source-id
    /// (bus<<8 | dev<<3 | fn). A source-id within the table resolves to
    /// itself; beyond it fails closed with `None`.
    #[test]
    fn irte_index_is_direct_mapped_source_id() {
        // 00:06.0 → 0x30; index == sid inside a 256-entry table.
        let sid = vtd_source_id(0, 6, 0);
        assert_eq!(sid, 0x30);
        assert_eq!(irte_index(sid, 256), Some(0x30));
        // Multi-field split: bus 0x03 dev 0x10 fn 2 → 0x382; in-range for
        // a 1024-entry table, beyond a 512-entry one.
        let sid = vtd_source_id(3, 0x10, 2);
        assert_eq!(sid, 0x382);
        assert_eq!(irte_index(sid, 1024), Some(0x382));
        assert_eq!(irte_index(sid, 512), None);
        // The boundary slot resolves; one past the table does not.
        assert_eq!(irte_index(2047, 2048), Some(2047));
        assert_eq!(irte_index(2048, 2048), None);
        assert_eq!(irte_index(u16::MAX, 2048), None);
    }

    /// `ir_table_size_sel` picks the smallest IRTA size covering the
    /// largest covered source-id, and `ir_table_order` matches the
    /// byte extent — both agreeing with `irta_entry_count`.
    #[test]
    fn ir_table_sizing_covers_largest_sid_and_order() {
        // max_sid 0 → smallest table (2 entries); sel formula agreement.
        for (max_sid, sel) in [(0u16, 0u8), (1, 0), (2, 1), (7, 2), (255, 7), (256, 8)] {
            assert_eq!(ir_table_size_sel(max_sid), Some(sel), "max_sid={max_sid}");
            let entries = irta_entry_count(sel);
            assert!(max_sid as u32 <= entries - 1);
            if sel > 0 {
                assert!(irta_entry_count(sel - 1) <= max_sid as u32);
            }
        }
        // The phase ceiling: 2048 entries (S=10); beyond refuses.
        assert_eq!(ir_table_size_sel(2047), Some(10));
        assert_eq!(IR_TABLE_MAX_SIZE_SEL, 10);
        assert_eq!(IR_TABLE_MAX_SID, 2047);
        assert_eq!(ir_table_size_sel(2048), None);
        assert_eq!(ir_table_size_sel(u16::MAX), None);

        // Order: ≤128 entries fit one page; each size step doubles pages.
        for sel in 0..=IR_TABLE_MAX_SIZE_SEL {
            let entries = irta_entry_count(sel) as u64;
            let bytes = entries * 16;
            let pages = bytes.div_ceil(4096);
            assert_eq!(1u64 << ir_table_order(sel), pages, "sel={sel}");
        }
    }

    /// The attach-time entry shape: present, fixed delivery, full SID
    /// verification (SVT=ALL/SQ=FULL), parked payload — decode-verified
    /// against the encoders' field extraction.
    #[test]
    fn attach_irte_shape_decodes_source_binding() {
        let sid = vtd_source_id(0, 0x18, 3);
        let [lo, hi] = encode_irte_fixed(sid, IRTE_ATTACH_VECTOR, IRTE_ATTACH_DEST);
        assert!(irte_present(lo));
        assert_eq!(irte_source_id(hi), sid);
        assert_eq!(irte_svt(hi), IRTE_SVT_ALL);
        assert_eq!(irte_sq(hi), IRTE_SQ_FULL);
        // DQ-25-8 parked payload: provisional fixed delivery to the BSP —
        // the MSI-config lane owns the real vector (remappable-format
        // address written per §5.3); compat-format stays refused (CFI=0).
        assert_eq!(IRTE_ATTACH_VECTOR, 0xFD);
        assert_eq!(IRTE_ATTACH_DEST, 0);
        assert_eq!(lo >> 16 & 0xff, IRTE_ATTACH_VECTOR as u64);
        assert_eq!(lo >> 32, IRTE_ATTACH_DEST as u64);
    }

    // ── §5.4 enable state machine on synthetic registers ──────────────

    #[derive(Debug, PartialEq, Eq)]
    enum Op {
        Irta(u64),
        Gcmd(u32),
        GstsRead(u32),
    }

    /// Synthetic DMAR register surface: `read_gsts` latches IRTPS/IRES
    /// `*_delay` reads after the command bit was written (`None` = the
    /// status bit never latches — hardware-timeout model).
    struct SynthRegs {
        ops: Vec<Op>,
        gsts: u32,
        sirtp_seen: bool,
        ire_seen: bool,
        irtps_reads: usize,
        ires_reads: usize,
        irtps_delay: Option<usize>,
        ires_delay: Option<usize>,
    }

    impl SynthRegs {
        fn new(irtps_delay: Option<usize>, ires_delay: Option<usize>) -> Self {
            Self {
                ops: Vec::new(),
                gsts: 0,
                sirtp_seen: false,
                ire_seen: false,
                irtps_reads: 0,
                ires_reads: 0,
                irtps_delay,
                ires_delay,
            }
        }
    }

    impl IrRegs for SynthRegs {
        fn write_irta(&mut self, value: u64) {
            self.ops.push(Op::Irta(value));
        }
        fn write_gcmd(&mut self, value: u32) {
            if value & GCMD_SIRTP != 0 && !self.sirtp_seen {
                self.sirtp_seen = true;
            }
            if value & GCMD_IRE != 0 && !self.ire_seen {
                self.ire_seen = true;
            }
            self.ops.push(Op::Gcmd(value));
        }
        fn read_gsts(&mut self) -> u32 {
            if self.sirtp_seen {
                self.irtps_reads += 1;
                if let Some(d) = self.irtps_delay {
                    if self.irtps_reads > d {
                        self.gsts |= GSTS_IRTPS;
                    }
                }
            }
            if self.ire_seen {
                self.ires_reads += 1;
                if let Some(d) = self.ires_delay {
                    if self.ires_reads > d {
                        self.gsts |= GSTS_IRES;
                    }
                }
            }
            self.ops.push(Op::GstsRead(self.gsts));
            self.gsts
        }
    }

    const IRTA: u64 = encode_irta(0x1234_5000, 7, false);

    /// §5.4 ordering: IRTA write precedes SIRTP; IRE issues only after
    /// IRTPS latches; the desired-state GCMD accumulates each committed
    /// bit so the final mask carries SRTP|SIRTP|IRE for later writes.
    #[test]
    fn ir_enable_sequence_orders_register_ops() {
        let mut regs = SynthRegs::new(Some(2), Some(1));
        let mut m = IrEnable::begin(true, IRTA, GCMD_SRTP, 64).expect("begin");
        assert_eq!(m.stage(), IrEnableStage::WriteIrta);
        assert_eq!(m.run(&mut regs), Ok(()));

        // Exact op order: IRTA, SIRTP write, polls, IRE write, polls.
        let kinds: Vec<&'static str> = regs
            .ops
            .iter()
            .map(|op| match op {
                Op::Irta(_) => "irta",
                Op::Gcmd(_) => "gcmd",
                Op::GstsRead(_) => "gsts",
            })
            .collect();
        assert_eq!(kinds[0], "irta");
        assert_eq!(kinds[1], "gcmd");
        let ire_pos = kinds.iter().rposition(|k| *k == "gcmd").unwrap();
        // 3 IRTPS polls (delay=2) then the IRE write; 2 IRES polls.
        assert_eq!(ire_pos, 1 + 3 + 1);
        assert_eq!(*kinds.last().unwrap(), "gsts");

        assert_eq!(regs.ops[0], Op::Irta(IRTA));
        assert_eq!(regs.ops[1], Op::Gcmd(GCMD_SRTP | GCMD_SIRTP));
        assert_eq!(regs.ops[ire_pos], Op::Gcmd(GCMD_SRTP | GCMD_SIRTP | GCMD_IRE));
        assert_eq!(m.gcmd_mask(), GCMD_SRTP | GCMD_SIRTP | GCMD_IRE);
        assert_eq!(m.stage(), IrEnableStage::Enabled);
    }

    /// ECAP.IR=0 refuses before any register write — the fail-closed
    /// precondition the caller's `caps.interrupt_remap` supplies.
    #[test]
    fn ir_enable_absent_capability_writes_nothing() {
        let regs = SynthRegs::new(Some(0), Some(0));
        assert_eq!(
            IrEnable::begin(false, IRTA, GCMD_SRTP, 64).map(|_| ()),
            Err(IrEnableError::InterruptRemapAbsent)
        );
        assert!(regs.ops.is_empty());
    }

    /// A SIRTP that never latches fails at IRTPS — IRE is never issued.
    #[test]
    fn ir_enable_sirtp_timeout_never_issues_ire() {
        let mut regs = SynthRegs::new(None, Some(0));
        let mut m = IrEnable::begin(true, IRTA, GCMD_SRTP, 5).expect("begin");
        assert_eq!(m.run(&mut regs), Err(IrEnableError::SirtpTimeout));
        assert_eq!(m.stage(), IrEnableStage::Failed);
        assert!(regs.ops.iter().all(|op| !matches!(op, Op::Gcmd(v) if v & GCMD_IRE != 0)));
    }

    /// An IRE that never latches fails at IRES — the unit stays absent.
    #[test]
    fn ir_enable_ire_timeout() {
        let mut regs = SynthRegs::new(Some(0), None);
        let mut m = IrEnable::begin(true, IRTA, GCMD_SRTP, 5).expect("begin");
        assert_eq!(m.run(&mut regs), Err(IrEnableError::IreTimeout));
        assert_eq!(m.stage(), IrEnableStage::Failed);
        assert_eq!(m.error(), Some(IrEnableError::IreTimeout));
    }

    // ── Published IR state + §5.1 verdicts ────────────────────────────

    /// `IommuIrState` is the gate's evidence carrier: absent denies;
    /// enabled-without-the-source-id denies; enabled+programmed proceeds.
    #[test]
    fn unit_ir_state_attach_verdicts() {
        let sid = vtd_source_id(0, 6, 0);
        assert_eq!(
            IommuIrState::absent().attach_verdict(sid),
            Err(IrAttachDeny::NotEnabled)
        );

        // Enabled but a *different* source-id is programmed → refused.
        let other = vtd_source_id(0, 7, 0);
        let wrong = IommuIrState::enabled(&[other]).unwrap();
        assert!(wrong.is_enabled());
        assert_eq!(
            wrong.attach_verdict(sid),
            Err(IrAttachDeny::SourceIdNotProgrammed)
        );

        let programmed = IommuIrState::enabled(&[sid]).unwrap();
        assert_eq!(programmed.attach_verdict(sid), Ok(()));

        // note_sid is idempotent and bounded — overflow refuses rather
        // than truncating the programmed set.
        let mut state = IommuIrState::enabled(&[]).unwrap();
        for i in 0..MAX_UNIT_IR_SIDS {
            state.note_sid(i as u16).unwrap();
        }
        state.note_sid(0).unwrap(); // repeat is a no-op, still at bound
        assert!(matches!(
            state.note_sid(MAX_UNIT_IR_SIDS as u16),
            Err(crate::platform::error::PlatformError::IommuCapacityExceeded)
        ));
    }

    /// `DeviceTree::set_unit_ir` publishes onto a registered record —
    /// the install-path plumbing the production publish step uses.
    #[test]
    fn device_tree_publishes_unit_ir_state() {
        let mut tree = DeviceTree::<512>::new();
        let id = DeviceId::Pci(PciBdf::new(0, 0, 6, 0).unwrap());
        let unit = IommuUnit::new(IommuUnitId::new(1), DeviceScope::exact(id));
        tree.register_iommu(unit).unwrap();

        // Registration default is absent — the gate fails closed until
        // the manager's program outcome is published.
        let before = tree.iommu_unit(IommuUnitId::new(1)).unwrap();
        assert!(!before.ir().is_enabled());

        let sid = vtd_source_id(0, 6, 0);
        tree.set_unit_ir(IommuUnitId::new(1), IommuIrState::enabled(&[sid]).unwrap())
            .unwrap();
        let after = tree.iommu_unit(IommuUnitId::new(1)).unwrap();
        assert_eq!(after.ir().attach_verdict(sid), Ok(()));

        // Unknown unit ids refuse the publish (no phantom state).
        assert!(tree
            .set_unit_ir(IommuUnitId::new(99), IommuIrState::absent())
            .is_err());
    }

    // ── Gate re-point through the real syscall path ───────────────────

    const BDF_DEV: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 6,
        function: 0,
    };
    const PCI_DEV: PciBdf = match PciBdf::new(0, 0, 6, 0) {
        Ok(b) => b,
        Err(_) => panic!("invalid BDF"),
    };
    const DEV_SID: u16 = vtd_source_id(0, 6, 0);
    const OTHER_SID: u16 = vtd_source_id(0, 7, 0);

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        crate::cap::cdt::CDT.lock().init(2048);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root, destination)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    fn pci_device(id: DeviceId) -> PlatformDevice {
        let DeviceId::Pci(bdf) = id else {
            panic!("pci device id required")
        };
        PlatformDevice::new(
            id,
            DeviceType::Generic(0),
            DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
            InterruptSource::PciMsi { bdf, message: 0 },
        )
        .with_dma_scope(DeviceScope::exact(id))
    }

    /// One inventory: the attach device covered by a unit whose published
    /// IR state the caller controls (`None` = IR-absent record).
    fn set_ir_device_tree(sids: Option<&[u16]>) {
        let mut tree = DeviceTree::<512>::new();
        let id = DeviceId::Pci(PCI_DEV);
        tree.register_device(pci_device(id)).unwrap();
        let unit = match sids {
            Some(sids) => IommuUnit::new(IommuUnitId::new(1), DeviceScope::exact(id))
                .with_ir_enabled(sids)
                .unwrap(),
            None => IommuUnit::new(IommuUnitId::new(1), DeviceScope::exact(id)),
        };
        tree.register_iommu(unit).unwrap();
        *crate::cap::space::B1_TEST_DEVICE_TREE.lock() = Some(Box::leak(Box::new(tree)));
    }

    fn reset_fixtures() {
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        for slot in table.iter_mut() {
            *slot = None;
        }
        drop(table);
        *PHASE2_BROKER.lock() = None;
        *crate::cap::space::B1_TEST_DEVICE_TREE.lock() = None;
    }

    fn install_broker() {
        let manifest = Box::leak(Box::new({
            let mut tree = DeviceTree::<512>::new();
            tree.register_device(pci_device(DeviceId::Pci(PCI_DEV))).unwrap();
            tree
        }));
        *PHASE2_BROKER.lock() = Some(DeviceBroker::new(manifest));
    }

    fn virtio_handle_for(bdf: Bdf) -> u64 {
        let mut dev = create_mock_device();
        dev.bdf = bdf;
        let auth = create_mock_authority();
        let grant = create_broker_mmio_grant();
        register_device(dev, auth, grant, bdf).expect("register virtio device")
    }

    /// Drive the real `dma_domain_attach_device` gate for the fixture
    /// device: returns the verdict the §5.1 gate produced.
    fn attach_verdict(sids: Option<&[u16]>) -> Result<(), DmaDomainError> {
        reset_fixtures();
        set_ir_device_tree(sids);

        let (mut space, root, dest) = fresh_space();
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        space
            .dma_domain_create(crate::cnode_h(&*space, root), dest_cptr(4), 2, 5)
            .unwrap();
        let handle = virtio_handle_for(BDF_DEV);
        space
            .test_insert_cap(
                dest,
                6,
                Capability::new(CapType::VirtioDevice, CapRights::READ, handle),
            )
            .unwrap();
        install_broker();
        space.dma_domain_attach_device(
            crate::cnode_h(&*space, root),
            dest_cptr(5),
            dest_cptr(6),
        )
    }

    /// IR-absent unit (registration default) → the gate refuses — the
    /// pre-25.8 polarity preserved as a state verdict.
    #[test]
    fn attach_gate_refuses_ir_absent_unit() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let res = attach_verdict(None);
        assert!(
            matches!(res, Err(DmaDomainError::UnsupportedBackend(_))),
            "{res:?}"
        );
    }

    /// IR enabled + the device's source-id IRTE programmed → attach
    /// proceeds through the re-pointed gate.
    #[test]
    fn attach_gate_proceeds_when_ir_enabled_and_programmed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let res = attach_verdict(Some(&[DEV_SID]));
        assert_eq!(res, Ok(()));
    }

    /// IR enabled but the programmed set names a *different* source-id —
    /// refused (a mismatched IRTE never passes).
    #[test]
    fn attach_gate_refuses_wrong_source_id() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let res = attach_verdict(Some(&[OTHER_SID]));
        assert!(
            matches!(res, Err(DmaDomainError::UnsupportedBackend(_))),
            "{res:?}"
        );
    }

    /// Enabled with an empty programmed set is likewise refused — the
    /// gate needs both halves of §5.1, enablement alone is not enough.
    #[test]
    fn attach_gate_refuses_enabled_without_entry() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let res = attach_verdict(Some(&[]));
        assert!(
            matches!(res, Err(DmaDomainError::UnsupportedBackend(_))),
            "{res:?}"
        );
    }
}
