//! Phase 26.10 lane (p26/o-qi) — intremap=on cascade fix pins.
//!
//! Defect 1: once GCMD.QIE is armed, QEMU 6.2 ignores register-based
//! CCMD/IVA/IOTLB writes ("Queued Invalidation enabled, should not use
//! register-based invalidation") — spec-consistent — so `run_invalidate_plan`
//! timed out on every post-arm invalidation. The fix routes the context-cache
//! + IOTLB descriptors through the unit's invalidation queue on QI-armed
//! units and keeps the register interface for QI-absent ones. These pins lock
//! the descriptor bit layouts (§6.5.2.2-3), the ring wrap/tail advance, the
//! drain-wait timeout classification, and the per-unit backend dispatch.
//!
//! Defect 2: `boot_selftest`'s attach leg returned early without
//! `release_provisioned`, detonating the DriverSession drop-bomb
//! ("dropped without being revoked" → FATAL halt). Pins lock every
//! post-provision early return to a preceding release.

#[cfg(test)]
mod tests {
    use crate::intel_encoding;
    use crate::source_pins::read_anchor;

    /// §6.5.2.2 cc_inv_dsc: qw0 type=0x1, granularity at [5:4]
    /// (01b global / 10b domain / 11b device), DID at [31:16],
    /// SID at [47:32], FM at [49:48]; qw1 is reserved-zero.
    /// Reserved fields [15:6] + [63:50] (QEMU
    /// VTD_CC_INV_DESC_LO_RSVD = 0xfffc00000000ffc0) must read back 0.
    #[test]
    fn cc_invalidate_descriptor_layout() {
        assert_eq!(
            intel_encoding::encode_qi_cc_global(),
            intel_encoding::QI_CC_TYPE | intel_encoding::QI_CC_GRAN_GLOBAL
        );
        assert_eq!(
            intel_encoding::encode_qi_cc_global() & 0xfffc_0000_0000_ffc0,
            0,
            "cc global qw0 touched a reserved bit"
        );
        let domain = intel_encoding::encode_qi_cc_domain(0x1234);
        assert_eq!(
            domain,
            intel_encoding::QI_CC_TYPE
                | intel_encoding::QI_CC_GRAN_DOMAIN
                | (0x1234u64 << 16)
        );
        assert_eq!(domain & 0xfffc_0000_0000_ffc0, 0);
        let device = intel_encoding::encode_qi_cc_device(0xffff, 0xabcd, 0x3);
        assert_eq!(
            device,
            intel_encoding::QI_CC_TYPE
                | intel_encoding::QI_CC_GRAN_DEVICE
                | (0xffffu64 << 16)
                | (0xabcdu64 << 32)
                | (0x3u64 << 48)
        );
        // FM is a 2-bit field — a wider fm must not spill into bit 50+.
        assert_eq!(device & 0xfffc_0000_0000_ffc0, 0);
        assert_eq!(
            intel_encoding::encode_qi_cc_device(0, 0, 0xff),
            intel_encoding::encode_qi_cc_device(0, 0, 0x3)
        );
    }

    /// §6.5.2.3 iotlb_inv_dsc: qw0 type=0x2, granularity [5:4]
    /// (01b global / 10b domain / 11b page), DW bit 6, DR bit 7,
    /// DID [31:16]; reserved [15:8] + [63:32] must read back 0
    /// (QEMU VTD_IOTLB_INV_DESC_LO_RSVD = 0xffffffff0000ff00). qw1 is 0
    /// for global/domain and carries the IVA-register layout verbatim
    /// (ADDR [63:12], IH bit 6, AM [5:0]) for page-selective.
    #[test]
    fn iotlb_invalidate_descriptor_layout() {
        let (g_lo, g_hi) = intel_encoding::encode_qi_iotlb_global(true, true);
        assert_eq!(
            g_lo,
            intel_encoding::QI_IOTLB_TYPE
                | intel_encoding::QI_IOTLB_GRAN_GLOBAL
                | intel_encoding::QI_IOTLB_DW
                | intel_encoding::QI_IOTLB_DR
        );
        assert_eq!(g_hi, 0);
        let (d_lo, d_hi) = intel_encoding::encode_qi_iotlb_domain(0x1234, true, false);
        assert_eq!(
            d_lo,
            intel_encoding::QI_IOTLB_TYPE
                | intel_encoding::QI_IOTLB_GRAN_DOMAIN
                | intel_encoding::QI_IOTLB_DR
                | (0x1234u64 << 16),
            "DR without DW, DID at [31:16]"
        );
        assert_eq!(d_hi, 0);
        assert_eq!(d_lo & 0xffff_ffff_0000_ff00, 0, "iotlb qw0 reserved bits");
        // Drain flags track the unit's CAP.DRD/DWD — cleared when absent.
        let (d_lo2, _) = intel_encoding::encode_qi_iotlb_domain(1, false, false);
        assert_eq!(
            d_lo2,
            intel_encoding::QI_IOTLB_TYPE
                | intel_encoding::QI_IOTLB_GRAN_DOMAIN
                | (1u64 << 16)
        );
        // Page-selective: qw1 is the encode_iva output verbatim.
        let iva = intel_encoding::encode_iva(0x1000_0000_0000, 0x12, false);
        let (p_lo, p_hi) = intel_encoding::encode_qi_iotlb_page(0x55, false, true, iva);
        assert_eq!(
            p_lo,
            intel_encoding::QI_IOTLB_TYPE
                | intel_encoding::QI_IOTLB_GRAN_PAGE
                | intel_encoding::QI_IOTLB_DW
                | (0x55u64 << 16)
        );
        assert_eq!(p_hi, iva, "page qw1 must equal the IVA register value");
        assert_eq!(p_lo & 0xffff_ffff_0000_ff00, 0);
    }

    /// §10.4.7-8: IQH/IQT are byte offsets — descriptor index is the
    /// register value >> 4, and indices wrap at QI_QUEUE_ENTRIES
    /// (QEMU rejects IQT ≥ queue size, so the tail value must wrap
    /// before it reaches 256 descriptors).
    #[test]
    fn qi_ring_position_helpers_wrap() {
        assert_eq!(intel_encoding::qi_iqh_index(0), 0);
        assert_eq!(intel_encoding::qi_iqh_index(0x10), 1);
        assert_eq!(intel_encoding::qi_iqh_index(255 << 4), 255);
        assert_eq!(
            intel_encoding::qi_iqh_index(256 << 4),
            0,
            "IQH byte offset wraps into the 256-entry ring"
        );
        assert_eq!(intel_encoding::qi_iqt_tail(0), 0);
        assert_eq!(intel_encoding::qi_iqt_tail(1), 0x10);
        assert_eq!(intel_encoding::qi_iqt_tail(255), 255 << 4);
        assert_eq!(
            intel_encoding::qi_iqt_tail(256),
            0,
            "IQT tail index wraps at the ring size"
        );
        assert_eq!(intel_encoding::qi_iqt_tail(300), 44 << 4);
    }

    /// The submit path: descriptors land at IQH-derived indices with
    /// per-index wrap, a drain Wait follows, IQT announces tail+1 wrapped,
    /// and the completion poll fails closed to HardwareTimeout.
    #[test]
    fn qi_submit_sync_shape() {
        let vtd = read_anchor("kernel/src/iommu/intel_vtd.rs");
        for needle in [
            "fn qi_submit_sync(",
            "let head = qi_iqh_index(regs.read32(VT_D_IQH_REG));",
            "let index = (head + i) & MASK;",
            "let wait_index = (head + descs.len()) & MASK;",
            "encode_qi_wait_sw(invq.status_base.as_u64(), MARKER)",
            "regs.write32(VT_D_IQT_REG, qi_iqt_tail(head + descs.len() + 1));",
            "write_volatile(status, 0)",
            "Err(IommuError::HardwareTimeout)",
        ] {
            assert!(vtd.contains(needle), "intel_vtd.rs missing {needle}");
        }
        // The status marker must be nonzero — a 0 marker aliases the
        // zeroed status page and fakes completion.
        let marker = vtd
            .find("const MARKER: u32 = 0x")
            .map(|o| o + "const MARKER: u32 = 0x".len())
            .expect("MARKER const missing");
        let literal_end = vtd[marker..].find(';').map(|o| marker + o).unwrap();
        let value =
            u64::from_str_radix(&vtd[marker..literal_end].replace('_', ""), 16).unwrap();
        assert!(value != 0, "QI wait status marker must be nonzero");
        // IEC submits stay on the shared submit path.
        assert!(
            vtd.contains("qi_submit_sync(regs, invq, &[(iec_qw0, 0)])"),
            "qi_iec_sync must delegate to qi_submit_sync"
        );
    }

    /// Backend dispatch: on a QI-armed unit (`intel_invq` installed only
    /// after GSTS.QIES latches) `run_invalidate_plan` routes through the
    /// ring; a QI-absent unit keeps the register-based CCMD/IOTLB path —
    /// it is the only invalidation interface it has.
    #[test]
    fn invalidate_plan_dispatches_qi_vs_register() {
        let vtd = read_anchor("kernel/src/iommu/intel_vtd.rs");
        for needle in [
            "fn run_invalidate_plan_qi(",
            "if let Some(invq) = invq {",
            "return run_invalidate_plan_qi(regs, caps, &invq, plan);",
            "encode_qi_cc_global()",
            "encode_qi_cc_domain(did)",
            "encode_qi_iotlb_page(did, caps.caps.drain_read, caps.caps.drain_write, iva)",
            "encode_qi_iotlb_domain(did, caps.caps.drain_read, caps.caps.drain_write)",
            "encode_qi_iotlb_global(caps.caps.drain_read, caps.caps.drain_write)",
        ] {
            assert!(vtd.contains(needle), "intel_vtd.rs missing {needle}");
        }
        // The QI arm sits BEFORE the register-window guards — a QI-armed
        // unit must not be refused for register offsets it never touches.
        let plan = vtd.find("fn run_invalidate_plan(").unwrap();
        let dispatch = vtd[plan..]
            .find("if let Some(invq) = invq")
            .map(|o| plan + o)
            .unwrap();
        let guard = vtd[plan..]
            .find("caps.caps.iva_offset == 0")
            .map(|o| plan + o)
            .unwrap();
        assert!(
            dispatch < guard,
            "QI dispatch must precede the register-window guards"
        );
        // The register path survives below the dispatch for QI-absent
        // units (CCMD write + IOTLB poll still present).
        let register_arm = &vtd[guard..plan + 4000.min(vtd.len() - plan)];
        assert!(register_arm.contains("regs.write64(VT_D_CCMD_REG, ccmd)"));
        assert!(register_arm.contains("caps.caps.iotlb_offset"));
        // Every call site passes the unit's intel_invq — nothing may
        // silently fall back to None.
        assert!(
            vtd.matches("tables.intel_invq").count() >= 8,
            "every invalidate/IEC site must read the unit's intel_invq"
        );
    }

    /// 26.10b: every early return after `provision_device` succeeds ends
    /// the ProvisionedState session via `release_provisioned` — the
    /// DriverSession Drop panics otherwise. Pin the per-arm order
    /// (release precedes return) and the full call count.
    #[test]
    fn boot_selftest_releases_provisioned_session_on_all_early_returns() {
        let src = read_anchor("kernel/src/virtio/boot_selftest.rs");
        for reason in [
            "broker deliver_mmio FAILED",
            "broker receive_mmio FAILED",
            "reason=mem-id",
            "reason=dom-id",
            "reason=att-id",
            "reason=identity",
            "reason=auth",
            "reason={}\", reason);",
            "reason=domain",
            "reason=attach-context",
            "reason=register",
        ] {
            let print = src
                .find(reason)
                .unwrap_or_else(|| panic!("boot_selftest.rs missing {reason}"));
            let window = &src[print..(print + 800).min(src.len())];
            let release = window
                .find("broker.release_provisioned(broker_session);")
                .unwrap_or_else(|| panic!("{reason} arm missing release_provisioned"));
            let ret = window
                .find("return;")
                .unwrap_or_else(|| panic!("{reason} arm missing return"));
            assert!(
                release < ret,
                "{reason}: release_provisioned must precede the early return"
            );
        }
        // Every call site releases — success path included (12 total).
        assert!(
            src.matches("broker.release_provisioned(broker_session)")
                .count()
                >= 12,
            "all post-provision exits must release the session"
        );
    }
}
