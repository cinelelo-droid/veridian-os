//! Phase 25.5 / R0.7 (GAP-25-1, P25-R4, DQ-25-3): host pins for the
//! VT-d invalidation-scope policy — R0.6 §5.5 made executable.
//!
//! Covered here (the MMIO walker `intel_vtd::run_invalidate_plan` is
//! hardware-gated; the scope decision it executes is pinned pure):
//!   - Scope selection: DID present → domain-scoped CCMD + IOTLB;
//!     DID absent → the §5.5 global fallback with `NoDomain`; the boot
//!     blocked-domain setup stays global via `BootSetup` (§5.5's named
//!     exception); an unencodable DID → `DidWidthExceeded`; CAP.CM=1 →
//!     `CachingMode` on BOTH descriptors (selective invalidation cannot
//!     reach untagged cached entries).
//!   - PSI selection: a supplied IOVA range upgrades the IOTLB
//!     descriptor to page-selective iff CAP.PSI and a legal IVA.AM
//!     (≤ CAP.MAMV) covers it in one window — otherwise the pin records
//!     the `PsiDegrade` and the scope stays domain, never under-
//!     invalidating. The stored IVA carries the aligned window base,
//!     the covering AM, and IH=1 (non-leaf entries swept too).
//!   - Descriptor bit patterns through the 25.2 encoders: the CCMD/IOTLB
//!     granularity fields and DID placement each scope selects, and the
//!     unit's DRD/DWD drain requirements riding the domain/page forms.
//!   - DID-width masking against the cached caps: the boundary DID
//!     (did_max vs did_max+1) is pinned per ND width.

#[cfg(test)]
mod tests {
    use crate::intel_caps::{VtdUnitCaps, probe};
    use crate::intel_encoding::{
        CCMD_DID_MASK, CCMD_DOMAIN, CCMD_GLOBAL, CCMD_ICC, IOTLB_DID_SHIFT, IOTLB_DOMAIN,
        IOTLB_DR, IOTLB_DW, IOTLB_GLOBAL, IOTLB_IVT, IOTLB_PAGE, IVA_ADDR_MASK, IVA_AM_MASK,
        IVA_IH, encode_ccmd_domain, encode_ccmd_global, encode_iva, encode_iotlb_domain,
        encode_iotlb_global, encode_iotlb_page,
    };
    use crate::intel_invscope::{
        ContextScope, GlobalScopeReason, InvalidatePlan, IotlbScope, PsiDegrade, covering_am,
        iva_window_base,
    };

    /// CAP as QEMU composes it: ND=6 (16-bit DID), MAMV=18, PSI=1, CM=0,
    /// DRD=1, DWD=1.
    const QEMU_CAP: u64 = 0x80D2_008C_222F_0606;
    const QEMU_ECAP: u64 = 0xF42;

    /// Build a CAP word from the fields the policy consumes (extended
    /// with the CM and MAMV fields 25.5 reads).
    fn cap(nd: u8, sagaw: u8, mgaw: u8, psi: bool, cm: bool, mamv: u8) -> u64 {
        (nd as u64 & 0x7)
            | if cm { 1 << 7 } else { 0 }
            | ((sagaw as u64 & 0x1f) << 8)
            | (((mgaw as u64).max(1) - 1) << 16)
            | (0x22 << 24) // FRO — the QEMU offset; policy never reads it
            | if psi { 1 << 39 } else { 0 }
            | ((mamv as u64 & 0x3f) << 48)
    }

    /// SAGAW bit 2 (48-bit/4-level) ∩ MGAW=48 — always probes cleanly.
    fn unit(nd: u8, psi: bool, cm: bool, mamv: u8) -> VtdUnitCaps {
        probe(cap(nd, 0b100, 48, psi, cm, mamv), QEMU_ECAP).expect("caps must probe")
    }

    // --- Scope selection: the §5.5 contract --------------------------------

    #[test]
    fn did_present_scopes_both_descriptors_to_domain() {
        let caps = probe(QEMU_CAP, QEMU_ECAP).expect("qemu");
        let plan = InvalidatePlan::for_domain(Some(7), &caps);
        assert_eq!(plan.context, ContextScope::Domain(7));
        assert_eq!(plan.iotlb, IotlbScope::Domain { did: 7, psi: None });
    }

    #[test]
    fn no_domain_is_the_named_global_fallback() {
        let caps = probe(QEMU_CAP, QEMU_ECAP).expect("qemu");
        let plan = InvalidatePlan::for_domain(None, &caps);
        assert_eq!(
            plan.context,
            ContextScope::Global(GlobalScopeReason::NoDomain)
        );
        assert_eq!(
            plan.iotlb,
            IotlbScope::Global(GlobalScopeReason::NoDomain)
        );
    }

    #[test]
    fn boot_setup_is_the_named_global_exception() {
        let plan = InvalidatePlan::boot_setup();
        assert_eq!(
            plan.context,
            ContextScope::Global(GlobalScopeReason::BootSetup)
        );
        assert_eq!(
            plan.iotlb,
            IotlbScope::Global(GlobalScopeReason::BootSetup)
        );
    }

    #[test]
    fn unencodable_did_escalates_to_global() {
        // ND=0 → 4-bit DID width → max 15.
        let caps = unit(0, true, false, 9);
        let plan = InvalidatePlan::for_domain(Some(16), &caps);
        assert_eq!(
            plan.context,
            ContextScope::Global(GlobalScopeReason::DidWidthExceeded)
        );
        assert_eq!(
            plan.iotlb,
            IotlbScope::Global(GlobalScopeReason::DidWidthExceeded)
        );
        // The boundary DID stays domain-scoped.
        assert_eq!(
            InvalidatePlan::for_domain(Some(15), &caps).context,
            ContextScope::Domain(15)
        );
    }

    #[test]
    fn caching_mode_escalates_both_descriptors() {
        // CAP.CM=1: entries may be cached untagged by DID — domain
        // scope cannot reach them; global is the §5.5 fallback.
        let caps = unit(6, true, true, 9);
        let plan = InvalidatePlan::for_domain(Some(7), &caps);
        assert_eq!(
            plan.context,
            ContextScope::Global(GlobalScopeReason::CachingMode)
        );
        assert_eq!(
            plan.iotlb,
            IotlbScope::Global(GlobalScopeReason::CachingMode)
        );
        // ...and a range-bearing flush escalates identically.
        let plan = InvalidatePlan::for_iova_range(Some(7), 0x4000_0000, 4096, &caps);
        assert_eq!(
            plan.iotlb,
            IotlbScope::Global(GlobalScopeReason::CachingMode)
        );
    }

    // --- PSI selection ------------------------------------------------------

    #[test]
    fn psi_range_goes_page_selective() {
        let caps = probe(QEMU_CAP, QEMU_ECAP).expect("qemu");
        let plan = InvalidatePlan::for_iova_range(Some(5), 0x4000_0000, 4 * 4096, &caps);
        let IotlbScope::Page { did, iva } = plan.iotlb else {
            panic!("PSI-capable aligned 4-page range must be page-selective");
        };
        assert_eq!(did, 5);
        // 16 KiB window: am=2 pages, aligned base, IH set (non-leaf swept).
        assert_eq!(iva, encode_iva(0x4000_0000, 2, true));
        assert_eq!(iva & IVA_ADDR_MASK, 0x4000_0000);
        assert_eq!(iva & IVA_AM_MASK, 2);
        assert_ne!(iva & IVA_IH, 0);
        // The context descriptor still scopes to the domain.
        assert_eq!(plan.context, ContextScope::Domain(5));
    }

    #[test]
    fn psi_window_over_invalidates_within_domain_not_past_it() {
        let caps = probe(QEMU_CAP, QEMU_ECAP).expect("qemu");
        // Unaligned-in-window 3-page range: the single covering window
        // (am=2) starts one page early — legal over-invalidation inside
        // the domain, and still tighter than domain scope.
        let plan = InvalidatePlan::for_iova_range(Some(9), 0x4000_0000 + 4096, 3 * 4096, &caps);
        assert_eq!(
            plan.iotlb,
            IotlbScope::Page {
                did: 9,
                iva: encode_iva(0x4000_0000, 2, true),
            }
        );
    }

    #[test]
    fn uncoverable_range_degrades_to_domain_never_under_invalidates() {
        // MAMV=18 caps one IVA at 1 GiB; a 2 GiB range stays domain-scoped.
        let caps = probe(QEMU_CAP, QEMU_ECAP).expect("qemu");
        assert_eq!(crate::intel_encoding::cap_mamv(QEMU_CAP), 18);
        let plan =
            InvalidatePlan::for_iova_range(Some(3), 0x8000_0000, 0x8000_0000, &caps);
        assert_eq!(
            plan.iotlb,
            IotlbScope::Domain {
                did: 3,
                psi: Some(PsiDegrade::NotCoverable),
            }
        );
    }

    #[test]
    fn no_psi_keeps_domain_scope_with_reason() {
        let caps = unit(6, false, false, 9);
        let plan = InvalidatePlan::for_iova_range(Some(4), 0x4000_0000, 4096, &caps);
        assert_eq!(
            plan.iotlb,
            IotlbScope::Domain {
                did: 4,
                psi: Some(PsiDegrade::Unsupported),
            }
        );
        assert_eq!(plan.context, ContextScope::Domain(4));
    }

    #[test]
    fn covering_am_is_minimal_and_bounded() {
        // One page needs am=0 only if it starts page-aligned (any iova
        // is page-aligned on this path — callers validated).
        assert_eq!(covering_am(0x1234_5000, 4096, 9), Some(0));
        // Two 8K-aligned pages fit am=1; straddling the boundary needs am=2.
        assert_eq!(covering_am(0x4000_0000, 2 * 4096, 9), Some(1));
        assert_eq!(covering_am(0x4000_0000 + 4096, 2 * 4096, 9), Some(2));
        // Beyond MAMV → None; len=0 → None; overflowing end → None.
        assert_eq!(covering_am(0, 1 << (12 + 10), 9), None);
        assert_eq!(covering_am(0x4000_0000, 0, 9), None);
        assert_eq!(covering_am(u64::MAX - 4095, 8192, 9), None);
        // The window base is the aligned descriptor ADDR.
        assert_eq!(iva_window_base(0x4000_1000, 2), 0x4000_0000);
        assert_eq!(iva_window_base(0x5_0000_1234, 20), 0x5_0000_0000);
    }

    // --- Descriptor bit patterns through the encoders -----------------------

    #[test]
    fn descriptors_carry_exact_granularity_and_did_bits() {
        // CCMD: ICC + CIRG granularity + DID in [15:0].
        assert_eq!(encode_ccmd_global(), CCMD_ICC | CCMD_GLOBAL);
        assert_eq!(encode_ccmd_domain(0x1234), CCMD_ICC | CCMD_DOMAIN | 0x1234);
        // IOTLB global: IVT + IIRG=global, no DID.
        assert_eq!(encode_iotlb_global(), IOTLB_IVT | IOTLB_GLOBAL);
        // Domain/page forms: DID at [47:32].
        let dom = encode_iotlb_domain(0x1234, true, false);
        assert_eq!(dom & (IOTLB_IVT | IOTLB_DOMAIN), IOTLB_IVT | IOTLB_DOMAIN);
        assert_eq!((dom >> IOTLB_DID_SHIFT) & 0xFFFF, 0x1234);
        assert_ne!(dom & IOTLB_DR, 0);
        assert_eq!(dom & IOTLB_DW, 0);
        let page = encode_iotlb_page(0x1234, true, false);
        assert_eq!(page & (IOTLB_IVT | IOTLB_PAGE), IOTLB_IVT | IOTLB_PAGE);
        assert_eq!((page >> IOTLB_DID_SHIFT) & 0xFFFF, 0x1234);
        // DID field is hard-masked to 16 bits on the wire.
        assert_eq!(encode_ccmd_domain(0xFFFF) & CCMD_DID_MASK, 0xFFFF);
    }

    #[test]
    fn drains_ride_the_units_cap_requirements() {
        // DRD/DWD come from the cached snapshot, never hardcoded.
        let drd_dwd = encode_iotlb_domain(1, true, true);
        assert_ne!(drd_dwd & IOTLB_DR, 0);
        assert_ne!(drd_dwd & IOTLB_DW, 0);
        let none = encode_iotlb_page(1, false, false);
        assert_eq!(none & IOTLB_DR, 0);
        assert_eq!(none & IOTLB_DW, 0);
        // QEMU's unit wants both drains.
        let caps = probe(QEMU_CAP, QEMU_ECAP).expect("qemu");
        assert!(caps.caps.drain_read);
        assert!(caps.caps.drain_write);
    }

    // --- DID width against cached caps --------------------------------------

    #[test]
    fn did_width_bound_is_nd_derived_per_unit() {
        // ND=1 → 6-bit width (max 63); ND=6 → 16-bit (max 0xFFFF).
        let narrow = unit(1, true, false, 9);
        assert!(narrow.did_supported(63));
        assert!(!narrow.did_supported(64));
        assert_eq!(
            InvalidatePlan::for_domain(Some(64), &narrow).context,
            ContextScope::Global(GlobalScopeReason::DidWidthExceeded)
        );
        let wide = unit(6, true, false, 9);
        assert!(wide.did_supported(0xFFFF));
        assert_eq!(
            InvalidatePlan::for_iova_range(Some(0xFFFF), 0x4000_0000, 4096, &wide).iotlb,
            IotlbScope::Page {
                did: 0xFFFF,
                iva: encode_iva(0x4000_0000, 0, true),
            }
        );
    }
}
