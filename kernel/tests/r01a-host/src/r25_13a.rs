//! Phase 25.13a (R0.7, internal-audit corrective): host pins for the
//! VT-d register-encoding fixes — every constant here is re-derived
//! from the spec (rev 3.0, D51397-010), not from the code under test.
//!
//! Covered:
//!   - IOTLB DR/DW at spec positions 49/48 (F-1): §10.4.8.1 Figure
//!     10-50 places drain-reads at bit 49 and drain-writes at bit 48.
//!     The pre-fix constants sat at 59/58 — inside the RsvdZ/IAIG
//!     region — so a DRD/DWD=1 unit (QEMU advertises both) never
//!     received its mandatory drains. Recomputed golden vectors are
//!     pinned absolutely.
//!   - IAIG readback decode at [58:57] (F-6): QEMU writes the
//!     *performed* granularity back at n<<57
//!     (VTD_TLB_{GLOBAL,DSI,PSI}_FLUSH_A); the old 3<<56 mask decoded
//!     those same hardware values as 2/0/2 — the 25.11 log's
//!     `iaig` anomalies. The pin drives the QEMU-observed readbacks.
//!   - Requests never set the IAIG field: the encoders' domain/page
//!     forms keep [58:57] clear so a write can't be misread as a
//!     performed-granularity report.
//!   - GCMD desired-state composition (F-2): `gcmd_write` implements
//!     §10.4.4's serialized recipe `(GSTS & 0x96FFFFFF) | new` — latched
//!     enables (TE/EAFL/QIE/IRE/CFI) carry forward, one-shot commands
//!     (SRTP/SFL/WBF/SIRTP) don't. The pinned case is the audit's: an
//!     attach-time SRTP on an IR-armed unit (IRES|IRTPS latched) must
//!     still request IRE.
//!   - cap_did_max bounded by the 16-bit DID field: a pathological
//!     ND=7 CAP decode cannot advertise more than 0xFFFF encodable
//!     domain ids (CE/CCMD/IOTLB DID fields are all 16 bits).
//!   - CCMD CAIG at [60:59] confirmed correct (audit check, not a bug):
//!     QEMU writes VTD_CCMD_*_INVL_A at n<<59 — including its domain→
//!     global coarsening (domain request reports caig=1).

#[cfg(test)]
mod tests {
    use crate::intel_encoding::{
        CCMD_CAIG_MASK, GCMD_IRE, GCMD_PRESERVE_MASK, GCMD_SIRTP, GCMD_SRTP, GCMD_TE,
        GSTS_IRES, GSTS_IRTPS, GSTS_RTPS, GSTS_TES, IOTLB_DID_SHIFT, IOTLB_DR, IOTLB_DW,
        IOTLB_IAIG_MASK, cap_did_max, cap_did_width, ccmd_caig, encode_iotlb_domain,
        encode_iotlb_page, gcmd_write, iotlb_iaig,
    };

    // --- F-1: DR/DW at spec positions ---------------------------------------

    /// Spec §10.4.8.1 Figure 10-50: DR=bit49, DW=bit48 — absolute pins.
    #[test]
    fn iotlb_drain_bits_are_at_spec_positions() {
        assert_eq!(IOTLB_DR, 1u64 << 49);
        assert_eq!(IOTLB_DW, 1u64 << 48);
        // The pre-fix positions (59/58) overlap the IAIG/RsvdZ region —
        // pin that the drain bits never alias the readback field.
        assert_eq!(IOTLB_DR & IOTLB_IAIG_MASK, 0);
        assert_eq!(IOTLB_DW & IOTLB_IAIG_MASK, 0);
        assert!(IOTLB_DR > IOTLB_DW); // DR(49) sits above DW(48)
    }

    /// Golden vectors recomputed from the spec: IVT(63)|IIRG(61:60)|
    /// DR(49)|DW(48)|DID(47:32) — the pre-fix vectors encoded the same
    /// wrong constants, so these are derived independently.
    #[test]
    fn iotlb_vectors_recomputed_against_spec() {
        // Domain-scoped with drains: 0xA000 | (3<<48) | did<<32.
        assert_eq!(
            encode_iotlb_domain(0x1234, true, true),
            0xA003_1234_0000_0000
        );
        // Drain flags omitted → the 49/48 field stays clear.
        assert_eq!(
            encode_iotlb_domain(0x1234, false, false),
            0xA000_1234_0000_0000
        );
        assert_eq!(
            encode_iotlb_domain(0x1234, true, false),
            0xA002_1234_0000_0000
        );
        assert_eq!(
            encode_iotlb_domain(0x1234, false, true),
            0xA001_1234_0000_0000
        );
        // Page-selective with drains.
        assert_eq!(
            encode_iotlb_page(0x1234, true, true),
            0xB003_1234_0000_0000
        );
        // The DID field is [47:32] and never collides with drains.
        let v = encode_iotlb_domain(0xffff, true, true);
        assert_eq!((v >> IOTLB_DID_SHIFT) & 0xffff, 0xffff);
    }

    // --- F-6: IAIG decode on QEMU-observed readbacks -------------------------

    /// IAIG field is [58:57] — mask pin plus the QEMU writeback values
    /// (hw/i386/intel_iommu_internal.h VTD_TLB_*_FLUSH_A = n<<57).
    #[test]
    fn iotlb_iaig_decodes_qemu_writeback_values() {
        assert_eq!(IOTLB_IAIG_MASK, 3u64 << 57);
        // QEMU performs the requested granularity and reports it:
        // global→1, domain→2, page→3 (all <<57, IVT cleared on done).
        assert_eq!(iotlb_iaig(1u64 << 57), 1);
        assert_eq!(iotlb_iaig(2u64 << 57), 2);
        assert_eq!(iotlb_iaig(3u64 << 57), 3);
        // Full-register shape: IVT cleared, DID echoed at [47:32].
        assert_eq!(iotlb_iaig((2u64 << 57) | (0x1234u64 << 32)), 2);
    }

    /// The 25.11 log anomalies are exactly what the old 3<<56 mask did
    /// to QEMU's true writebacks — pin the regression signature so the
    /// decode can't drift back: under the buggy mask the observed
    /// values decoded as 2/0/2 (global/domain/page); under the correct
    /// mask they decode as the 1/2/3 QEMU actually reported.
    #[test]
    fn iotlb_iaig_regression_signature_matches_25_11_log() {
        let buggy = |v: u64| ((v & (3u64 << 56)) >> 56) as u8;
        // QEMU writebacks: global=1<<57, domain=2<<57, page=3<<57.
        assert_eq!(buggy(1u64 << 57), 2); // logged iaig=2 on global
        assert_eq!(buggy(2u64 << 57), 0); // logged iaig=0 on domain
        assert_eq!(buggy(3u64 << 57), 2); // logged iaig=2 on page
        // Correct decode of the same register values.
        assert_eq!(iotlb_iaig(1u64 << 57), 1);
        assert_eq!(iotlb_iaig(2u64 << 57), 2);
        assert_eq!(iotlb_iaig(3u64 << 57), 3);
    }

    /// A write-side descriptor must keep the read-only IAIG field
    /// clear — requests carry no performed-granularity claim.
    #[test]
    fn iotlb_requests_leave_iaig_field_clear() {
        for &(dr, dw) in &[(true, true), (true, false), (false, false)] {
            assert_eq!(encode_iotlb_domain(7, dr, dw) & IOTLB_IAIG_MASK, 0);
            assert_eq!(encode_iotlb_page(7, dr, dw) & IOTLB_IAIG_MASK, 0);
        }
    }

    // --- F-2: GCMD desired-state composition ---------------------------------

    /// §10.4.4's serialized recipe preserves the latched-enable bits and
    /// drops one-shot command/status bits.
    #[test]
    fn gcmd_write_implements_the_spec_recipe() {
        // Identity pin: the mask itself is the spec constant.
        assert_eq!(GCMD_PRESERVE_MASK, 0x96FF_FFFF);
        // Nothing latched → the write is exactly the new bits.
        assert_eq!(gcmd_write(0, GCMD_SRTP), GCMD_SRTP);
        // The audit case: attach-time SRTP on an IR-armed unit must keep
        // IRE requested (IRTPS is a one-shot status — masked out).
        assert_eq!(
            gcmd_write(GSTS_IRES | GSTS_IRTPS, GCMD_SRTP),
            GCMD_IRE | GCMD_SRTP
        );
        // Re-attach with translation already on: both enables survive.
        assert_eq!(
            gcmd_write(GSTS_TES | GSTS_IRES | GSTS_IRTPS, GCMD_SRTP),
            GCMD_TE | GCMD_IRE | GCMD_SRTP
        );
        // First-TE form: TES clear in status → TE comes from new_bits.
        assert_eq!(
            gcmd_write(GSTS_IRES | GSTS_IRTPS, GCMD_SRTP | GCMD_TE),
            GCMD_IRE | GCMD_SRTP | GCMD_TE
        );
        // One-shot statuses (RTPS/IRTPS at bits 30/24) never leak into
        // a command: asking for nothing preserves only enable bits.
        // Same-position status bits: RTPS shares SRTP's position (30).
        assert_eq!(
            gcmd_write(GSTS_TES | GSTS_RTPS | GSTS_IRES | GSTS_IRTPS, 0),
            GCMD_TE | GCMD_IRE
        );
    }

    /// New one-shot bits pass through; they are not masked by the recipe.
    #[test]
    fn gcmd_write_passes_one_shot_commands() {
        assert_eq!(
            gcmd_write(GSTS_IRES, GCMD_SIRTP | GCMD_SRTP),
            GCMD_IRE | GCMD_SIRTP | GCMD_SRTP
        );
    }

    // --- Audit residuals confirmed in-lane ------------------------------------

    /// CCMD CAIG is [60:59] (§10.4.7) — the audit check confirmed the
    /// existing mask; pin the QEMU writeback shapes including its
    /// domain→global coarsening (domain request reports caig=1).
    #[test]
    fn ccmd_caig_decodes_qemu_writeback_including_coarsening() {
        assert_eq!(CCMD_CAIG_MASK, 3u64 << 59);
        assert_eq!(ccmd_caig(1u64 << 59), 1); // global performed
        assert_eq!(ccmd_caig(3u64 << 59), 3); // device performed
        // QEMU performs GLOBAL for a domain request — the readback is
        // allowed to be coarser than CIRG, which is why callers log
        // rather than assert equality.
        assert_eq!(ccmd_caig(1u64 << 59), 1);
    }

    /// DID is a 16-bit field in every consumer (CE hi[23:8], CCMD[15:0],
    /// IOTLB[47:32]): a reserved ND=7 decode (width 18) must not let
    /// `did_max` claim ids the hardware field cannot carry.
    #[test]
    fn cap_did_max_is_bounded_by_the_16_bit_did_field() {
        // ND field is CAP[2:0]; a bare ND=7 word exercises the reserved
        // decode without needing a plausible CAP.
        const ND7_CAP: u64 = 7;
        assert_eq!(cap_did_width(ND7_CAP), 18);
        assert_eq!(cap_did_max(ND7_CAP), 0xffff);
        // Legal decodes unchanged: ND=6 saturates the field, ND=0 = 4-bit.
        assert_eq!(cap_did_max(6), 0xffff);
        assert_eq!(cap_did_max(0), 0xf);
        assert_eq!(cap_did_width(6), 16);
    }
}
