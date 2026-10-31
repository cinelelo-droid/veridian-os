//! Per-device scope resolution for the IOMMU manager (Phase 25.4,
//! GAP-25-6 / GAP-25-7 / ruling P25-R10).
//!
//! Pure companion module (same mount discipline as `intel_encoding`/
//! `intel_caps`): no `unsafe`, no MMIO, no allocation. The kernel-side
//! call sites in `mod.rs` snapshot each `IommuUnit` into a [`UnitScope`]
//! and hand the slice here; every selection rule a hostile DMAR/IVRS
//! table could trip lives in this file so the r01a-host harness can pin
//! it directly.
//!
//! Rules (the "scope-exact" contract):
//!   * a unit claims a device only when `segment` matches AND the device
//!     is either listed in the unit's device scope, on a bus the unit's
//!     bridge (sub-hierarchy) scopes cover, or the unit is INCLUDE_ALL
//!     (`UnitScope::claim`);
//!   * claims rank by specificity (R0.7 25.13c / F-7/F-8): an exact
//!     device entry (Scoped) outranks a bus-scope claim, which outranks
//!     an INCLUDE_ALL (Wild) claim on the same segment — VT-d semantics:
//!     wildcards cover only unclaimed devices, and a bus-scope DRHD owns
//!     its bridged hierarchy except where an exact scope names a device
//!     inside it. The ranks mirror the platform model's
//!     `DeviceScope::specificity` (Exact > PciBus > PciSegment), so the
//!     manager and the inventory agree on which unit owns a device;
//!   * two same-rank claims on the same device is a conflicting-authority
//!     posture → [`CoveringResolution::Conflicting`] (fail closed, the
//!     `ConflictingAcpiIommuAuthorities` precedent from DQ-25-4);
//!   * zero claims → [`CoveringResolution::Uncovered`]: the device is not
//!     programmed and never gets translation (fail closed).

use crate::pci::device::Bdf;

/// Which IOMMU backend owns a discovered unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IommuBackendKind {
    IntelVtd,
    AmdVi,
}

/// Coverage answer for one unit/device pair (moved here from `mod.rs`
/// in 25.4 so the resolution rules are host-testable).
#[cfg(all(test, not(feature = "iommu-program")))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IommuCoverage {
    /// The unit's scope claims the device.
    Known,
    /// Same segment, no claim: the device exists but this unit is not
    /// its authority.
    Unknown,
    /// Different segment: the unit cannot apply at all.
    Missing,
}

/// How a unit claims a device when [`IommuCoverage::Known`], ranked by
/// specificity — `resolve_covering` picks the highest-ranking claim and
/// fails closed when two units tie at the best rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeClass {
    /// Explicitly listed in the unit's device scope (DMAR endpoint).
    Scoped,
    /// Covered by a bridge/sub-hierarchy scope's bus claim (DMAR type 2 —
    /// the scope's `bus` field names the secondary bus; every requester on
    /// it is claimed, matching `DeviceScope::PciBus` coverage inventory-side).
    Bus,
    /// Claimed only via INCLUDE_ALL.
    Wild,
}

impl ScopeClass {
    /// Resolution precedence: exact device > bus scope > wildcard.
    const fn rank(self) -> u8 {
        match self {
            Self::Scoped => 2,
            Self::Bus => 1,
            Self::Wild => 0,
        }
    }
}

/// The unit-and-backend snapshot one `IommuUnit` contributes to scope
/// resolution. `devices`/`buses` borrow the unit's scope lists; everything
/// else copies.
#[derive(Debug, Clone, Copy)]
pub struct UnitScope<'a> {
    pub backend: IommuBackendKind,
    pub segment: u16,
    pub include_all: bool,
    /// Exact requesters this unit claims (DMAR endpoint scopes).
    pub devices: &'a [Bdf],
    /// Buses this unit claims wholesale via bridge/sub-hierarchy scopes
    /// (R0.7 25.13c / F-8 — a type-2 scope covers every requester on its
    /// secondary bus without minting a phantom BDF for the bridge itself).
    pub buses: &'a [u8],
}

impl<'a> UnitScope<'a> {
    /// `IommuUnit::covers` delegated here so the harness pins the exact
    /// production predicate.
    #[cfg(all(test, not(feature = "iommu-program")))]
    pub fn covers(&self, bdf: Bdf) -> IommuCoverage {
        if self.segment != bdf.segment {
            return IommuCoverage::Missing;
        }
        if self.include_all
            || self.devices.iter().any(|known| *known == bdf)
            || self.buses.iter().any(|bus| *bus == bdf.bus)
        {
            return IommuCoverage::Known;
        }
        IommuCoverage::Unknown
    }

    /// The claim this unit makes on `bdf`, if any, tagged by class so
    /// the resolver can rank scoped over wildcard.
    pub fn claim(&self, bdf: Bdf) -> Option<ScopeClass> {
        if self.segment != bdf.segment {
            return None;
        }
        if self.devices.iter().any(|known| *known == bdf) {
            return Some(ScopeClass::Scoped);
        }
        if self.buses.iter().any(|bus| *bus == bdf.bus) {
            return Some(ScopeClass::Bus);
        }
        if self.include_all {
            return Some(ScopeClass::Wild);
        }
        None
    }
}

/// The outcome of resolving which unit owns a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoveringResolution {
    /// Exactly one unit owns the device; carries its index in the input
    /// slice.
    Unit(usize),
    /// No unit claims the device — never program it (fail closed).
    Uncovered,
    /// Two or more same-rank units claim the device — conflicting
    /// authority, fail closed.
    Conflicting,
}

/// Which unit owns `bdf` under the scope-exact rules in the module
/// docs. The returned index addresses `units`, so the caller recovers
/// the unit it snapshotted.
pub fn resolve_covering(units: &[UnitScope<'_>], bdf: Bdf) -> CoveringResolution {
    let mut best: Option<(u8, usize)> = None; // (claim rank, unit index)
    let mut tied = false;
    for (index, unit) in units.iter().enumerate() {
        let Some(class) = unit.claim(bdf) else {
            continue;
        };
        let rank = class.rank();
        match best {
            Some((top, _)) if rank < top => {}
            Some((top, _)) if rank == top => tied = true,
            _ => {
                best = Some((rank, index));
                tied = false;
            }
        }
    }
    // The most specific claim wins; two claims at the best rank mean
    // conflicting authority (two INCLUDE_ALL units, two units scoping the
    // same bus, or duplicate exact entries can never both own a device).
    if tied {
        return CoveringResolution::Conflicting;
    }
    match best {
        Some((_, index)) => CoveringResolution::Unit(index),
        None => CoveringResolution::Uncovered,
    }
}

/// Per-device backend resolution (GAP-25-7, P25-R10): the backend is the
/// covering unit's backend, so an AMD-scope device resolves `AmdVi` even
/// when Intel units exist and vice versa.
pub fn resolve_device_backend(
    units: &[UnitScope<'_>],
    bdf: Bdf,
) -> Result<(usize, IommuBackendKind), CoveringResolution> {
    match resolve_covering(units, bdf) {
        CoveringResolution::Unit(index) => Ok((index, units[index].backend)),
        other => Err(other),
    }
}
