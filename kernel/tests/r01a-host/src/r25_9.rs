//! Phase 25.9 / R0.7 (GAP-25-10, P25-R8, DQ-25-7): host pins for the
//! polled VT-d hardware-fault drain.
//!
//! Covered here (the MMIO walker `intel_vtd::drain_unit_faults` is
//! hardware-gated; everything it composes is pinned pure):
//!   - FRCD→`DmaFault` translation per fault class (translation /
//!     interrupt-remap / scalable-PASID), incl. the attachment-id shape
//!     (`DeviceAttachmentId::from_device_id`, packed BDF + 1).
//!   - DID→domain resolution: `context_domain_did` (root+context
//!     presence) and `CapabilitySpace::dma_domain_by_iommu_did`, incl.
//!     the unknown-DID path that must keep a kernel-level record, never
//!     panic.
//!   - Drain budgets: `drain_order` bounded by `FAULT_DRAIN_PASS_BUDGET`
//!     (residue deferred to the next pass) and `DomainDrainBudget`
//!     bounded by `FAULT_DRAIN_DOMAIN_BUDGET` (overflow marks, does not
//!     flood).
//!   - FSTS acknowledge ordering: `fsts_ack_mask` never acks PPF while
//!     a pending record remains (no lost faults) and the release word
//!     is the W1C F bit alone (no double-acked records).
//!   - Idempotent re-poll: a second pass over the same pending set
//!     produces the same order, and the drained delivery couples to
//!     `dma_domain_process_fault` quarantine (P25-R8).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::DmaDomainLifecycle;
    use crate::intel_encoding::{
        decode_frcd, encode_frcd_release, FRCD_AT_SHIFT, FRCD_F, FRCD_FR_SHIFT, FRCD_PP,
        FRCD_PV_SHIFT, FRCD_T, FSTS_IQE, FSTS_ITE, FSTS_PFO, FSTS_PPF, VTD_CE_DID_SHIFT,
        VTD_CE_P, VTD_FR_ADDR_BEYOND_MGAW, VTD_FR_IR_ENTRY_P, VTD_FR_PASID_ENTRY_P,
    };
    use crate::iommu_fault::{
        self as drain, DomainDrainBudget, VtdFaultClass, FAULT_DRAIN_DOMAIN_BUDGET,
        FAULT_DRAIN_PASS_BUDGET,
    };
    use crate::platform::broker::authority::DeviceAttachmentId;
    use crate::platform::device_tree::{AuthorityGrantClass, DeviceId};
    use crate::platform::interrupt::PciBdf;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    // ── fixtures (r06_iommu_a4 pattern) ─────────────────────────────────

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        crate::cap::cdt::CDT.lock().init(2048);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(root, 0, Capability::new(CapType::CNode, CapRights::ALL, root))
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    fn create_dma_domain(space: &mut CapabilitySpace, root: u64, dma_slot: usize) -> u64 {
        space
            .test_install_authority_cap(
                crate::cnode_h(space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        space
            .dma_domain_create(crate::cnode_h(space, root), dest_cptr(4), 2, dma_slot)
            .expect("dma domain")
    }

    /// FRCD pair carrying a recorded fault (`hi` keeps F set like the
    /// hardware leaves it).
    const fn frcd(reason: u8, sid: u16, iova: u64, read_type: bool, at: u8) -> (u64, u64) {
        (
            iova & !0xFFF,
            FRCD_F
                | if read_type { FRCD_T } else { 0 }
                | ((at as u64) << FRCD_AT_SHIFT)
                | ((reason as u64) << FRCD_FR_SHIFT)
                | sid as u64,
        )
    }

    /// A legacy-mode context entry pair present under `did`.
    const fn context_pair(did: u16) -> (u64, u64) {
        (VTD_CE_P | 0x1000, (did as u64) << VTD_CE_DID_SHIFT)
    }

    const ROOT_PRESENT: u64 = 1 | 0x9000; // P | CTP
    const ROOT_ABSENT: u64 = 0;

    // ── FRCD→DmaFault translation, per fault class ──────────────────────

    #[test]
    fn translation_fault_maps_to_class_and_fields() {
        let sid: u16 = 0x0043; // bus 0, dev 8, fn 3
        let (lo, hi) = frcd(VTD_FR_ADDR_BEYOND_MGAW, sid, 0xdead_f000, true, 0);
        let rec = decode_frcd(lo, hi);
        assert!(rec.present);
        assert_eq!(drain::classify_reason(rec.reason), VtdFaultClass::Translation);

        let fault = drain::fault_record_to_dma(&rec, 0);
        // Packed reason: FR verbatim in [7:0], T at [8], class 0 at [34:32].
        assert_eq!(fault.reason & 0xff, VTD_FR_ADDR_BEYOND_MGAW as u64);
        assert_eq!((fault.reason >> 8) & 1, 1);
        assert_eq!(fault.reason >> 32, 0);
        assert_eq!(fault.iova, 0xdead_f000);
        // Attachment id is the segment-qualified packed BDF + 1 shape so
        // the logged fault matches attached_devices tokens.
        let expected = DeviceAttachmentId::from_device_id(DeviceId::Pci(
            PciBdf::new(0, 0, 8, 3).unwrap(),
        ))
        .unwrap()
        .get();
        assert_eq!(fault.device_attachment_id, expected);
        assert_eq!(expected, (8 << 3 | 3) + 1);
    }

    #[test]
    fn interrupt_remap_fault_carries_class_one() {
        let (lo, hi) = frcd(VTD_FR_IR_ENTRY_P, 0x1205, 0, false, 0);
        let rec = decode_frcd(lo, hi);
        assert_eq!(drain::classify_reason(rec.reason), VtdFaultClass::InterruptRemap);
        let fault = drain::fault_record_to_dma(&rec, 0);
        assert_eq!(fault.reason >> 32, 1);
        // T=0 → write request; bit 8 stays clear.
        assert_eq!((fault.reason >> 8) & 1, 0);
    }

    #[test]
    fn scalable_pasid_fault_carries_class_two_and_pasid() {
        let (lo, hi) = frcd(VTD_FR_PASID_ENTRY_P, 0xffff, 0x4000, true, 2);
        let hi = hi | FRCD_PP | ((7u64) << FRCD_PV_SHIFT);
        let rec = decode_frcd(lo, hi);
        assert_eq!(drain::classify_reason(rec.reason), VtdFaultClass::ScalablePasid);
        let fault = drain::fault_record_to_dma(&rec, 0);
        assert_eq!(fault.reason >> 32, 2);
        assert_eq!((fault.reason >> 11) & 1, 1); // PP preserved
        assert_eq!((fault.reason >> 12) & 0xF_FFFF, 7); // PV preserved
        assert_eq!((fault.reason >> 9) & 0x3, 2); // AT preserved
    }

    #[test]
    fn classify_reason_boundaries() {
        assert_eq!(drain::classify_reason(0x1f), VtdFaultClass::Translation);
        assert_eq!(drain::classify_reason(0x20), VtdFaultClass::InterruptRemap);
        assert_eq!(drain::classify_reason(0x2f), VtdFaultClass::InterruptRemap);
        assert_eq!(drain::classify_reason(0x30), VtdFaultClass::Translation);
        assert_eq!(drain::classify_reason(0x3f), VtdFaultClass::Translation);
        assert_eq!(drain::classify_reason(0x40), VtdFaultClass::ScalablePasid);
        assert_eq!(drain::classify_reason(0x5b), VtdFaultClass::ScalablePasid);
        assert_eq!(drain::classify_reason(0x80), VtdFaultClass::ScalablePasid);
        assert_eq!(drain::classify_reason(0xff), VtdFaultClass::ScalablePasid);
    }

    // ── DID→domain resolution ───────────────────────────────────────────

    #[test]
    fn context_domain_did_requires_present_entries() {
        let (ce_lo, ce_hi) = context_pair(0x1e);
        assert_eq!(drain::context_domain_did(ROOT_PRESENT, ce_lo, ce_hi), Some(0x1e));
        // Root not present → request never resolved through a domain.
        assert_eq!(drain::context_domain_did(ROOT_ABSENT, ce_lo, ce_hi), None);
        // Context entry not present (already re-pointed to blocked) → None.
        assert_eq!(drain::context_domain_did(ROOT_PRESENT, 0, ce_hi), None);
    }

    #[test]
    fn did_resolves_to_domain_object_and_unknown_did_is_none() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root) = fresh_space();
        let domain_id = create_dma_domain(&mut space, root, 5);

        // The attach lane materializes `iommu_domain`; bind it directly.
        space.dma_domain_object_mut(domain_id).unwrap().iommu_domain = Some(0x11);

        assert_eq!(space.dma_domain_by_iommu_did(0x11), Some(domain_id));
        // Unknown DID → kernel-level record path; must not panic.
        assert_eq!(space.dma_domain_by_iommu_did(0x22), None);
    }

    // ── drain ordering + budgets ────────────────────────────────────────

    #[test]
    fn drain_order_starts_at_oldest_and_wraps() {
        let pending = [0u16, 1, 3, 5];
        // FRI = oldest pending record: pass starts there, wraps modulo NFR.
        let order = drain::drain_order(3, 8, &pending);
        assert_eq!(order.as_slice(), &[3, 5, 0, 1]);
        // FRI naming no pending index starts at the first ≥ FRI.
        let order = drain::drain_order(2, 8, &pending);
        assert_eq!(order.as_slice(), &[3, 5, 0, 1]);
        // FRI out of range clamps to the first pending index.
        let order = drain::drain_order(7, 8, &pending);
        assert_eq!(order.as_slice(), &[0, 1, 3, 5]);
    }

    #[test]
    fn drain_order_respects_pass_budget() {
        let pending: [u16; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
        let order = drain::drain_order(0, 16, &pending);
        assert_eq!(order.len(), FAULT_DRAIN_PASS_BUDGET);
        assert_eq!(order.as_slice(), &pending[..FAULT_DRAIN_PASS_BUDGET]);
        // The walker defers the residue; PPF stays set for the next pass.
        assert_eq!(pending.len() - order.len(), 4);
    }

    #[test]
    fn drain_order_is_idempotent_across_repolls() {
        let pending = [1u16, 4, 6];
        let first = drain::drain_order(4, 8, &pending);
        let second = drain::drain_order(4, 8, &pending);
        assert_eq!(first, second);
        assert_eq!(first.as_slice(), &[4, 6, 1]);
    }

    #[test]
    fn domain_budget_marks_rather_than_floods() {
        let mut budget = DomainDrainBudget::new();
        for _ in 0..FAULT_DRAIN_DOMAIN_BUDGET {
            assert!(budget.admit(7));
        }
        // Past the bound: still consumed by the walker, only marked.
        assert!(!budget.admit(7));
        // A different domain is independently bounded.
        assert!(budget.admit(9));
    }

    // ── FSTS acknowledge ordering ───────────────────────────────────────

    #[test]
    fn ppf_is_not_acked_while_pending_remains() {
        let fsts = FSTS_PPF | FSTS_IQE;
        // Residue pending → PPF must survive so the next pass resumes.
        assert_eq!(drain::fsts_ack_mask(fsts, true), FSTS_IQE);
        // Fully consumed → PPF is acked with the rest.
        assert_eq!(drain::fsts_ack_mask(fsts, false), FSTS_PPF | FSTS_IQE);
    }

    #[test]
    fn status_errors_are_acked_but_reserved_bits_never_written() {
        let fsts = FSTS_PFO | FSTS_ITE | (1 << 30);
        let ack = drain::fsts_ack_mask(fsts, true);
        assert_eq!(ack, FSTS_PFO | FSTS_ITE);
        // The W1C word touches only fault-status bits — bit 30 is never
        // written back (a record is acked exactly once, nothing extra).
        assert_eq!(ack & (1 << 30), 0);
    }

    #[test]
    fn frcd_release_is_the_w1c_f_bit_alone() {
        assert_eq!(encode_frcd_release(), FRCD_F);
    }

    // ── delivered fault couples to quarantine (P25-R8) ──────────────────

    #[test]
    fn drained_fault_quarantines_domain_at_budget() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root) = fresh_space();
        let domain_id = create_dma_domain(&mut space, root, 5);
        space.dma_domain_object_mut(domain_id).unwrap().iommu_domain = Some(3);

        // What drain_unit_faults delivers for a resolved record.
        let sid: u16 = (0 << 8) | (17 << 3) | 1;
        let (lo, hi) = frcd(VTD_FR_ADDR_BEYOND_MGAW, sid, 0xbeef_0000, false, 0);
        let fault = drain::fault_record_to_dma(&decode_frcd(lo, hi), 0);
        space.dma_domain_process_fault(
            domain_id,
            fault.reason,
            fault.iova,
            fault.device_attachment_id,
        );

        let domain = space.dma_domain_object(domain_id).unwrap();
        // Default quarantine budget is 1: first drained fault quarantines.
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Quarantined);
        assert_eq!(domain.fault_count, 1);
        assert_eq!(domain.fault_log.len(), 1);
        assert_eq!(
            domain.fault_log[0].reason & 0xff,
            VTD_FR_ADDR_BEYOND_MGAW as u64
        );
        assert_eq!(domain.fault_log[0].iova, 0xbeef_0000);
        let expected = DeviceAttachmentId::from_device_id(DeviceId::Pci(
            PciBdf::new(0, 0, 17, 1).unwrap(),
        ))
        .unwrap()
        .get();
        assert_eq!(domain.fault_log[0].device_attachment_id, expected);
    }

    #[test]
    fn unresolved_did_delivers_nothing_to_domains() {
        let _g = TEST_LOCK.lock().unwrap();
        let (mut space, root) = fresh_space();
        let domain_id = create_dma_domain(&mut space, root, 5);
        space.dma_domain_object_mut(domain_id).unwrap().iommu_domain = Some(9);

        // The walker's unknown-DID arm: resolution fails → kernel-level
        // record only; no domain is touched.
        assert_eq!(space.dma_domain_by_iommu_did(0x7f), None);
        let domain = space.dma_domain_object(domain_id).unwrap();
        assert_eq!(domain.fault_count, 0);
        assert_eq!(domain.lifecycle, DmaDomainLifecycle::Created);
    }
}
