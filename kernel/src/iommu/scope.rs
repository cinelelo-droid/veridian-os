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
//!     is either listed in the unit's device scope or the unit is
//!     INCLUDE_ALL (`UnitScope::claim`);
//!   * an explicit scope claim outranks an INCLUDE_ALL claim on the same
//!     segment — VT-d semantics: INCLUDE_ALL covers only devices not
//!     otherwise claimed, so a scoped DRHD sitting beside an INCLUDE_ALL
//!     unit must own its listed devices;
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

/// How a unit claims a device when [`IommuCoverage::Known`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeClass {
    /// Explicitly listed in the unit's device scope.
    Scoped,
    /// Claimed only via INCLUDE_ALL.
    Wild,
}

/// The unit-and-backend snapshot one `IommuUnit` contributes to scope
/// resolution. `devices` borrows the unit's scope list; everything else
/// copies.
#[derive(Debug, Clone, Copy)]
pub struct UnitScope<'a> {
    pub backend: IommuBackendKind,
    pub segment: u16,
    pub include_all: bool,
    pub devices: &'a [Bdf],
}

impl<'a> UnitScope<'a> {
    /// `IommuUnit::covers` delegated here so the harness pins the exact
    /// production predicate.
    pub fn covers(&self, bdf: Bdf) -> IommuCoverage {
        if self.segment != bdf.segment {
            return IommuCoverage::Missing;
        }
        if self.include_all || self.devices.iter().any(|known| *known == bdf) {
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
    let mut scoped: Option<usize> = None;
    let mut wild: Option<usize> = None;
    let mut scoped_many = false;
    let mut wild_many = false;
    for (index, unit) in units.iter().enumerate() {
        match unit.claim(bdf) {
            Some(ScopeClass::Scoped) => {
                if scoped.is_some() {
                    scoped_many = true;
                }
                scoped = Some(index);
            }
            Some(ScopeClass::Wild) => {
                if wild.is_some() {
                    wild_many = true;
                }
                wild = Some(index);
            }
            None => {}
        }
    }
    // A scoped claim beats wildcards; within a class, two claims mean
    // conflicting authority. Two wildcards without any scoped claim are
    // conflicting too (two INCLUDE_ALL units on one segment cannot both
    // own the device).
    if scoped_many || (scoped.is_none() && wild_many) {
        return CoveringResolution::Conflicting;
    }
    match scoped.or(wild) {
        Some(index) => CoveringResolution::Unit(index),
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
