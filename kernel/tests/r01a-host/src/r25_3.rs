//! Phase 25.3 — CAP/ECAP capability probing pins (R0.7 DQ-25-9,
//! P25-R2/R4; audit GAP-25-11).
//!
//! REAL coverage of the pure probe/policy surface
//! (`kernel/src/iommu/intel_caps.rs`, mounted below as `crate::intel_caps`):
//! - CAP/ECAP decode on the QEMU-composed register values (same vectors
//!   the 25.2 golden tests pin) — SAGAW, ND→DID width, PSI, NFR, FRO,
//!   IRO, IR, ECS/SMTS.
//! - AW selection: narrowest SAGAW-advertised AGAW not exceeding the
//!   unit's reported MGAW; `None` when no legal AGAW exists.
//! - The fault-record window is FRO-derived (`frcd_offset`), never the
//!   legacy hardcoded 0x40/0x48 which collides with FEADDR/FEUADDR.
//! - ECS is *recorded-not-enabled*: the probe surfaces ECS/SMTS as data
//!   and returns a legacy context-entry AW regardless (P25-R2).

#[cfg(test)]
mod tests {
    use crate::intel_caps::{MAX_AW, VtdUnitCaps, agaw_guest_width, probe, select_aw};
    use crate::intel_encoding::{
        agaw_width, decode_caps, frcd_reg_offset, VT_D_FEADDR_REG, VT_D_FEUADDR_REG,
    };

    /// CAP as QEMU composes it for a 48-bit-MGAW unit:
    /// ESRTPS|DRAIN(R+W)|MAMV=18|PSI|SSLPS(34:35)|FRO=0x22|MGAW=48|SAGAW
    /// 39+48|ND=6.
    const QEMU_CAP: u64 = 0x80D2_008C_222F_0606;
    /// ECAP default: QI | IRO=0xF0 | PT.
    const QEMU_ECAP: u64 = 0xF42;
    /// ECAP with interrupt remapping: + IR | MHMV=0xF.
    const QEMU_ECAP_IR: u64 = 0xF00F4A;
    /// ECAP with scalable-mode reporting: + SMTS|SRS|SSTS.
    const QEMU_ECAP_SM: u64 = 0x0000_4800_8000_0F42;
    /// ECAP carrying only the legacy ECS bit (24) — recorded, not enabled.
    const QEMU_ECAP_ECS: u64 = QEMU_ECAP | (1 << 24);

    /// Build a CAP word from the fields the probe consumes.
    fn cap(nd: u8, sagaw: u8, mgaw: u8, fro: u16, nfr_minus1: u8, psi: bool) -> u64 {
        (nd as u64 & 0x7)
            | ((sagaw as u64 & 0x1f) << 8)
            | (((mgaw as u64).max(1) - 1) << 16)
            | ((fro as u64 & 0x3ff) << 24)
            | ((nfr_minus1 as u64) << 40)
            | if psi { 1 << 39 } else { 0 }
    }

    // --- CAP/ECAP decode of the QEMU-composed values ----------------------------

    #[test]
    fn qemu_cap_decodes_all_probed_fields() {
        let caps = decode_caps(QEMU_CAP, QEMU_ECAP);
        // ND=6 -> 16-bit DID space; the P25-R4 domain-scoped invalidation bound.
        assert_eq!(caps.did_width, 16);
        assert_eq!(caps.did_max, 0xFFFF);
        // SAGAW 39+48-bit AGAWs; MGAW=48.
        assert_eq!(caps.sagaw, 0b0_0110);
        assert_eq!(caps.mgaw, 48);
        // PSI present (P25-R4 page-selective invalidation is legal).
        assert!(caps.psi);
        // NFR=0 encoded count-1 -> a single FRCD record.
        assert_eq!(caps.fault_regs, 1);
        // FRO=0x22 -> FRCD block at 0x220 — NOT the legacy 0x40.
        assert_eq!(caps.frcd_offset, 0x220);
        // IRO=0xF -> IVA at 0xF0, IOTLB-invalidate at 0xF8.
        assert_eq!(caps.iva_offset, 0xF0);
        assert_eq!(caps.iotlb_offset, 0xF8);
        // DRAIN bits: QEMU advertises both read and write drain.
        assert!(caps.drain_read);
        assert!(caps.drain_write);
        // No IR, no scalable on the default ECAP.
        assert!(!caps.interrupt_remap);
        assert!(!caps.scalable);
        // Pass-through translation type + page-walk coherency absent/QI present.
        assert!(caps.passthrough);
    }

    #[test]
    fn qemu_ecap_variants_surface_ir_and_scalable() {
        // IR flag surfaced for 25.8's gate; EIM decodes independently.
        let ir = decode_caps(QEMU_CAP, QEMU_ECAP_IR);
        assert!(ir.interrupt_remap);
        assert!(!ir.eim);

        // SMTS -> scalable recorded (never enabled — P25-R2).
        let sm = decode_caps(QEMU_CAP, QEMU_ECAP_SM);
        assert!(sm.scalable);
    }

    // --- Probe: cached snapshot + AW selection ---------------------------------

    #[test]
    fn probe_caches_raw_and_decoded_state() {
        let unit = probe(QEMU_CAP, QEMU_ECAP).expect("qemu caps must probe");
        assert_eq!(unit.cap, QEMU_CAP);
        assert_eq!(unit.ecap, QEMU_ECAP);
        // Legacy ECS not advertised on the default ECAP.
        assert!(!unit.ecs);
        // Narrowest SAGAW AGAW <= MGAW: SAGAW={39,48}, MGAW=48 -> AW=1 (39).
        assert_eq!(unit.aw, 1);
        assert_eq!(agaw_width(unit.aw), 39);
    }

    #[test]
    fn select_aw_is_narrowest_legal_agaw() {
        // SAGAW={30,39,48}, MGAW=48 -> AW=0 (30-bit), the narrowest legal.
        let caps = decode_caps(cap(0, 0b0_0111, 48, 0x22, 0, false), 0);
        assert_eq!(select_aw(&caps), Some(0));

        // SAGAW={48} alone -> AW=2.
        let caps = decode_caps(cap(0, 0b0_0100, 48, 0x22, 0, false), 0);
        assert_eq!(select_aw(&caps), Some(2));

        // SAGAW={57,64}, MGAW=57 -> AW=3 (57 <= 57; 64 excluded by MGAW).
        let caps = decode_caps(cap(0, 0b1_1000, 57, 0x22, 0, false), 0);
        assert_eq!(select_aw(&caps), Some(3));

        // SAGAW={64}, MGAW=64 -> AW=4 (the MAX_AW bound).
        let caps = decode_caps(cap(0, 0b1_0000, 64, 0x22, 0, false), 0);
        assert_eq!(select_aw(&caps), Some(4));
        assert_eq!(agaw_guest_width(4), 64);
    }

    #[test]
    fn select_aw_rejects_when_no_legal_agaw() {
        // SAGAW advertises only widths above MGAW -> no legal AGAW.
        let caps = decode_caps(cap(0, 0b1_0000, 48, 0x22, 0, false), 0);
        assert_eq!(select_aw(&caps), None);
        assert!(probe(cap(0, 0b1_0000, 48, 0x22, 0, false), 0).is_none());

        // SAGAW=0 -> no AGAW at all; the unit cannot translate.
        let caps = decode_caps(cap(0, 0, 48, 0x22, 0, false), 0);
        assert_eq!(select_aw(&caps), None);
        assert!(probe(cap(0, 0, 48, 0x22, 0, false), 0).is_none());
    }

    // --- FRO-derived fault-record window (the 0x40/0x48 defect fix) ------------

    #[test]
    fn frcd_window_is_capability_derived_not_hardcoded() {
        let unit = probe(QEMU_CAP, QEMU_ECAP).expect("qemu caps must probe");
        // FRCD0 lives at FRO*16 = 0x220; the legacy 0x40/0x48 is FEADDR/FEUADDR.
        assert_eq!(unit.frcd_offset(0), Some(0x220));
        assert_ne!(unit.caps.frcd_offset, VT_D_FEADDR_REG);
        assert_ne!(unit.caps.frcd_offset, VT_D_FEUADDR_REG);
        // Record 0 offset matches the encoding-layer helper on the raw CAP.
        assert_eq!(unit.frcd_offset(0), Some(frcd_reg_offset(QEMU_CAP, 0)));
        // NFR=1 -> index 1 is out of the probed window.
        assert_eq!(unit.frcd_offset(1), None);
    }

    #[test]
    fn frcd_window_scales_with_nfr() {
        // NFR=4 encoded as count-1=3; records stride 16 bytes from FRO*16.
        let unit = probe(cap(0, 0b0_0110, 48, 0x22, 3, false), 0).expect("probe");
        assert_eq!(unit.caps.fault_regs, 4);
        assert_eq!(unit.frcd_offset(0), Some(0x220));
        assert_eq!(unit.frcd_offset(3), Some(0x220 + 3 * 16));
        assert_eq!(unit.frcd_offset(4), None);
    }

    // --- DID width bound for P25-R4 --------------------------------------------

    #[test]
    fn did_width_bounds_domain_invalidation() {
        // ND=0 -> 4-bit DIDs: 0..=15 encodable, 16+ not.
        let unit = probe(cap(0, 0b0_0100, 48, 0x22, 0, false), 0).expect("probe");
        assert_eq!(unit.caps.did_width, 4);
        assert_eq!(unit.caps.did_max, 15);
        assert!(unit.did_supported(15));
        assert!(!unit.did_supported(16));

        // QEMU ND=6 -> full 16-bit DID space.
        let unit = probe(QEMU_CAP, QEMU_ECAP).expect("qemu caps must probe");
        assert!(unit.did_supported(0xFFFF));
    }

    // --- ECS recorded-not-enabled (P25-R2) --------------------------------------

    #[test]
    fn ecs_is_recorded_never_enabled() {
        // Legacy ECS bit surfaces on the snapshot's `ecs` field...
        let unit = probe(QEMU_CAP, QEMU_ECAP_ECS).expect("probe");
        assert!(unit.ecs);
        assert!(!unit.caps.scalable); // SMTS stays clear — ECS != SMTS.

        // ...and SMTS lands on `caps.scalable`; neither selects a mode —
        // the probe still returns a legacy context-entry AW (0..=4).
        let unit = probe(QEMU_CAP, QEMU_ECAP_SM).expect("probe");
        assert!(unit.caps.scalable);
        assert!(!unit.ecs);
        assert!(unit.aw <= MAX_AW);
    }

    #[test]
    fn probe_is_total_over_register_pairs() {
        // Degenerate CAP=0: SAGAW=0 -> no legal AGAW -> fail closed.
        assert!(probe(0, 0).is_none());
        // Garbage SAGAW with MGAW=1 (encoded 0 -> width 1): still closed.
        assert!(probe(cap(0, 0x1f, 0, 0, 0, false), u64::MAX).is_none());
    }

    #[test]
    fn vtd_unit_caps_is_copy_for_per_unit_caching() {
        // The snapshot is plain data — `IommuUnit` stores it by value and
        // decision paths copy it out without locks or MMIO (DQ-25-9).
        let unit: VtdUnitCaps = probe(QEMU_CAP, QEMU_ECAP_IR).expect("probe");
        let copied = unit;
        assert_eq!(copied, unit);
        assert!(copied.caps.interrupt_remap);
    }
}
