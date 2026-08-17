//! Deterministic reduction of firmware IOMMU units into the platform model.
//!
//! Phase 3 (Objective 4) re-proves directive 5.1 with real units: every IOMMU
//! unit discovered from DMAR (Intel) / IVRS (AMD) is registered into the
//! broker-owned platform device tree BEFORE user-space exists, deterministically,
//! with fail-closed rejection of duplicates and overlapping scopes.
//!
//! The platform model stores one [`DeviceScope`] per [`IommuUnit`] (sealed
//! Phase 2 shape, unchanged by this module). A firmware unit with multiple
//! explicit scopes is reduced to its first scope here; the authoritative
//! per-device coverage remains in the IOMMU hardware discovery model
//! (`kernel/src/iommu/`). This reduction does not affect the ownership proof,
//! which concerns the unit set itself (ownership set == unit set).
//!
//! # Fail-closed reduction (C-9 / MULTISCOPE-REDUCTION-1)
//!
//! A device that appears ONLY in a dropped additional scope resolves to
//! **no** platform IOMMU unit. [`resolve_protection`] maps that case to
//! [`DeviceProtection::Blocked`] (unprotected-deny), never to an
//! unprotected-allow. No `DmaDomainAuthority` is bindable for such a device,
//! so no mapping may be programmed for it.

use heapless::Vec;

use crate::platform::device_tree::{
    DeviceId, DeviceScope, DeviceTree, IommuUnit, IommuUnitId,
};
use crate::platform::error::{PlatformError, Result};
use crate::platform::interrupt::PciBdf;

/// Maximum platform-model IOMMU units (mirrors `iommu::MAX_IOMMU_UNITS`).
pub const MAX_PLATFORM_IOMMU_UNITS: usize = 8;

/// One firmware IOMMU device scope, reduced to PCI identity terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FirmwareIommuScope {
    /// PCI bus number.
    pub bus: u8,
    /// PCI device number (ignored when [`Self::bus_scope`] is true).
    pub device: u8,
    /// PCI function number (ignored when [`Self::bus_scope`] is true).
    pub function: u8,
    /// True when the scope covers a whole PCI bus (bridge/root scope), not a
    /// single endpoint.
    pub bus_scope: bool,
}

/// One firmware IOMMU unit: segment group, include-all flag, and scope list.
#[derive(Clone, Copy, Debug)]
pub struct FirmwareIommuUnit<'a> {
    /// PCI segment group the unit belongs to.
    pub segment: u16,
    /// Whether the unit covers its entire segment (DRHD INCLUDE_ALL).
    pub include_all: bool,
    /// The unit's firmware device scopes (may be empty only when include-all).
    pub scopes: &'a [FirmwareIommuScope],
}

/// Map a firmware device scope to the platform model's scope.
fn scope_to_platform(segment: u16, scope: FirmwareIommuScope) -> Result<DeviceScope> {
    if scope.bus_scope {
        return Ok(DeviceScope::PciBus {
            segment,
            bus: scope.bus,
        });
    }
    let bdf = PciBdf::new(segment, scope.bus, scope.device, scope.function)
        .map_err(|_| PlatformError::InvalidProperty)?;
    Ok(DeviceScope::Exact(DeviceId::Pci(bdf)))
}

/// Reduce one firmware unit to a single platform scope (fail-closed).
fn unit_scope(unit: &FirmwareIommuUnit<'_>) -> Result<DeviceScope> {
    if unit.include_all {
        return Ok(DeviceScope::PciSegment {
            segment: unit.segment,
        });
    }
    let first = unit.scopes.first().ok_or(PlatformError::InvalidProperty)?;
    scope_to_platform(unit.segment, *first)
}

/// Deterministically materialize firmware IOMMU units into platform records.
///
/// Unit ids are derived from `(segment, input index)`; input order is
/// deterministic (DMAR/IVRS structure order), so re-discovery over identical
/// tables yields identical ids. Every input unit yields exactly one record,
/// so the registered ownership set equals the hardware unit set.
///
/// **Multi-scope reduction:** a firmware unit with multiple explicit scopes is
/// reduced to its FIRST scope; additional scopes are dropped (full multi-scope
/// support is deferred — MULTISCOPE-REDUCTION-1). Devices present only in a
/// dropped scope are NOT silently treated as covered: they resolve to
/// [`DeviceProtection::Blocked`] via [`resolve_protection`].
pub fn materialize_iommu_units<const N: usize>(
    units: &[FirmwareIommuUnit<'_>],
) -> Result<Vec<IommuUnit, N>> {
    let mut out = Vec::new();
    for (index, unit) in units.iter().enumerate() {
        let id = IommuUnitId::new(((unit.segment as u32) << 8) | (index as u32));
        let scope = unit_scope(unit)?;
        out.push(IommuUnit::new(id, scope))
            .map_err(|_| PlatformError::IommuCapacityExceeded)?;
    }
    Ok(out)
}

/// Fail-closed device-protection outcome at the IOMMU boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceProtection {
    /// The device resolves to exactly one IOMMU unit.
    Covered(IommuUnitId),
    /// No unit covers this device (including a device present only in a dropped
    /// additional scope): unprotected-deny, never unprotected-allow.
    Blocked,
}

/// Resolve a device's protection state against the broker-owned unit set.
///
/// `None` from [`DeviceTree::resolve_device_iommu`] is translated to
/// [`DeviceProtection::Blocked`] so a device covered by no unit (or by a
/// dropped scope only) is fail-closed, never passed through.
pub fn resolve_protection<const N: usize>(
    tree: &DeviceTree<N>,
    device: &DeviceId,
) -> DeviceProtection {
    match tree.resolve_device_iommu(device) {
        Some(id) => DeviceProtection::Covered(id),
        None => DeviceProtection::Blocked,
    }
}
