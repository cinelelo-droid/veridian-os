//! Phase 25.5 — VT-d invalidation-scope selection policy (P25-R4,
//! GAP-25-1, DQ-25-3). Pure decision layer for the R0.6 §5.5 contract:
//! every invalidate names the domain (DID) and — where CAP.PSI and a
//! legal IVA.AM cover the range — the IOVA range itself. The global
//! form is the documented fallback only, never the default.
//!
//! DID source (DQ-25-3): the value the domain's context entries were
//! programmed with — the manager's `DmaDomainId`, carried on the cap
//! object as `DmaDomainObject.iommu_domain` (bound at attach, step
//! 25.10). The manager layer owns the id already; callers pass
//! `Some(domain.0)`, and paths with no domain identity pass `None`.
//!
//! No `unsafe`, no MMIO — the register-level execution of a plan lives
//! in `intel_vtd.rs` (`run_invalidate_plan`).
#![allow(dead_code)]

use super::intel_caps::VtdUnitCaps;
use super::intel_encoding::{cap_mamv, encode_iva};

/// Why a descriptor escalated to the §5.5 global form. Every variant
/// names an allowed fallback firing; none may be silent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalScopeReason {
    /// §5.5's named exception — the initial boot blocked-domain setup
    /// (`program_blocked_unit`), before any domain can exist to name.
    BootSetup,
    /// The call site carries no domain identity (the domain-less
    /// `flush_iotlb` wrappers) — nothing to scope to.
    NoDomain,
    /// The DID does not fit the unit's ND-derived domain-id width.
    DidWidthExceeded,
    /// CAP.CM=1: caching-mode hardware may cache entries untagged by
    /// DID, which a domain-selective descriptor cannot reach (VT-d
    /// §6.5.2 — the same escalation Linux applies).
    CachingMode,
}

/// Why an IOTLB descriptor did not go page-selective when a range was
/// in scope (degrades to domain scope — still §5.5-compliant, never
/// under-invalidates).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PsiDegrade {
    /// CAP.PSI=0 — the unit has no page-selective form at all.
    Unsupported,
    /// `[iova, iova+len)` needs an IVA.AM beyond CAP.MAMV, or spans the
    /// 2^AM window boundary — a single IVA descriptor cannot cover it.
    /// (A future lane may emit a bounded per-page IVA burst; today the
    /// domain-scope descriptor covers it.)
    NotCoverable,
}

/// CCMD granularity choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextScope {
    Global(GlobalScopeReason),
    Domain(u16),
}

/// IOTLB granularity choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IotlbScope {
    Global(GlobalScopeReason),
    /// Domain-scoped; `psi` records why a range in scope did not use the
    /// page-selective form (`None` when no IOVA range was supplied).
    Domain { did: u16, psi: Option<PsiDegrade> },
    /// Page-selective: `iva` is the pre-encoded IVA register value
    /// (`encode_iva(addr, am, ih=true)` — IH asserts non-leaf paging-
    /// structure entries covering the range were not modified, so
    /// hardware may preserve cached non-leaf entries; veridian's SLPT
    /// only ever writes leaf PTEs, never frees/repoints intermediate
    /// tables, which is exactly what licenses ih=true).
    Page { did: u16, iva: u64 },
}

/// The per-unit scope decision: one CCMD + one IOTLB descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidatePlan {
    pub context: ContextScope,
    pub iotlb: IotlbScope,
}

/// Smallest IVA.AM (≤ `mamv`) whose single 2^AM-page window covers
/// `[iova, iova+len)`. `None` when `len` is zero, the range overflows,
/// or no legal AM covers it — callers then stay at domain scope and
/// never under-invalidate.
pub const fn covering_am(iova: u64, len: u64, mamv: u8) -> Option<u8> {
    let Some(last) = iova.checked_add(match len.checked_sub(1) {
        Some(n) => n,
        None => return None,
    }) else {
        return None;
    };
    let mut am = 0u8;
    while am <= mamv {
        // 2^AM pages of 4 KiB = 2^(12+AM) bytes; AM≥52 covers the whole
        // guest space (ADDR masks to 0).
        if am >= 52 || (iova >> (12 + am)) == (last >> (12 + am)) {
            return Some(am);
        }
        am += 1;
    }
    None
}

/// The 4 KiB-aligned window base `encode_iva` takes for `am`.
pub const fn iva_window_base(iova: u64, am: u8) -> u64 {
    if am >= 52 {
        0
    } else {
        (iova >> (12 + am)) << (12 + am)
    }
}

impl InvalidatePlan {
    /// §5.5's named global exception — boot-time blocked-domain setup.
    pub const fn boot_setup() -> Self {
        Self {
            context: ContextScope::Global(GlobalScopeReason::BootSetup),
            iotlb: IotlbScope::Global(GlobalScopeReason::BootSetup),
        }
    }

    /// Domain-scoped invalidation with no IOVA range in scope — context
    /// (re)programming, fault quarantine, domain-level flush. Escalates
    /// to global only per `GlobalScopeReason`.
    pub const fn for_domain(did: Option<u16>, caps: &VtdUnitCaps) -> Self {
        let context = match did {
            None => ContextScope::Global(GlobalScopeReason::NoDomain),
            _ if caps.caps.caching_mode => ContextScope::Global(GlobalScopeReason::CachingMode),
            Some(did) if !caps.did_supported(did) => {
                ContextScope::Global(GlobalScopeReason::DidWidthExceeded)
            }
            Some(did) => ContextScope::Domain(did),
        };
        let iotlb = match context {
            ContextScope::Global(reason) => IotlbScope::Global(reason),
            ContextScope::Domain(did) => IotlbScope::Domain { did, psi: None },
        };
        Self { context, iotlb }
    }

    /// Domain-scoped invalidation for a known IOVA range (map/unmap and
    /// range-bearing revokes): the IOTLB descriptor upgrades to
    /// page-selective where CAP.PSI holds and `covering_am` finds a
    /// legal window, else stays domain-scoped.
    pub const fn for_iova_range(
        did: Option<u16>,
        iova: u64,
        len: u64,
        caps: &VtdUnitCaps,
    ) -> Self {
        let plan = Self::for_domain(did, caps);
        let ContextScope::Domain(did) = plan.context else {
            return plan;
        };
        let iotlb = if caps.caps.psi {
            match covering_am(iova, len, cap_mamv(caps.cap)) {
                Some(am) => IotlbScope::Page {
                    did,
                    iva: encode_iva(iva_window_base(iova, am), am, true),
                },
                None => IotlbScope::Domain {
                    did,
                    psi: Some(PsiDegrade::NotCoverable),
                },
            }
        } else {
            IotlbScope::Domain {
                did,
                psi: Some(PsiDegrade::Unsupported),
            }
        };
        Self { iotlb, ..plan }
    }
}
