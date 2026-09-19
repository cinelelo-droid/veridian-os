//! Deterministic reduction of firmware IOMMU units into the platform model.
//!
//! Phase 3 (Objective 4) re-proves directive 5.1 with real units: every IOMMU
//! unit discovered from DMAR (Intel) / IVRS (AMD) is registered into the
//! broker-owned platform device tree BEFORE user-space exists, deterministically,
//! with fail-closed rejection of duplicates and overlapping scopes.
//!
//! R0.7 step 25.6 lifted the Phase-3 MULTISCOPE-REDUCTION-1 single-scope
//! reduction: the platform model now carries every scope a firmware unit
//! declares ([`IommuUnit::scopes`], bounded by `MAX_IOMMU_SCOPES`), so
//! coverage answers per-device against the complete set — the DMAR→inventory
//! join the claim mint consumes (R0.7 P25-R6 / GAP-25-9/12, DQ-25-5).
//! `include_all` units express `DeviceScope::PciSegment` as their coverage;
//! their explicit scope entries still author endpoint records in the join.
//!
//! # Fail-closed coverage
//!
//! A device no declared scope contains resolves to **no** platform IOMMU
//! unit: [`resolve_protection`] maps that case to
//! [`DeviceProtection::Blocked`] (unprotected-deny), never to an
//! unprotected-allow. No `DmaDomainAuthority` is bindable for such a device,
//! so no mapping may be programmed for it.

use heapless::Vec;

use crate::platform::attributes::DeviceCapabilities;
use crate::platform::device_tree::{
    DeviceId, DeviceScope, DeviceTree, DeviceType, IommuUnit, IommuUnitId, PlatformDevice,
    RmrrDenyEntry, MAX_IOMMU_SCOPES,
};
use crate::platform::error::{PlatformError, Result};
use crate::platform::interrupt::{InterruptSource, PciBdf};

/// Maximum platform-model IOMMU units (mirrors `iommu::MAX_IOMMU_UNITS`).
pub const MAX_PLATFORM_IOMMU_UNITS: usize = 8;

/// `DeviceType::Generic` tag authored on DMAR-scope-derived PCI endpoint
/// records (documented tag; the DMAR scope walk carries no class code).
pub const DMAR_ENDPOINT_TYPE_TAG: u16 = 0x30;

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

/// Express every scope a firmware unit declares (bounded, fail-closed).
///
/// An `include_all` unit's coverage is the whole segment — `PciSegment`
/// alone answers coverage completely, so its explicit entries are not
/// repeated on the unit record (they still author endpoint records via
/// [`join_iommu_inventory`]). A non-include-all unit expresses each
/// firmware scope verbatim; a scope-less one is malformed and rejected.
fn unit_scopes(unit: &FirmwareIommuUnit<'_>) -> Result<Vec<DeviceScope, MAX_IOMMU_SCOPES>> {
    let mut out = Vec::new();
    if unit.include_all {
        out.push(DeviceScope::PciSegment {
            segment: unit.segment,
        })
        .map_err(|_| PlatformError::IommuCapacityExceeded)?;
        return Ok(out);
    }
    for scope in unit.scopes {
        out.push(scope_to_platform(unit.segment, *scope)?)
            .map_err(|_| PlatformError::IommuCapacityExceeded)?;
    }
    if out.is_empty() {
        return Err(PlatformError::InvalidProperty);
    }
    Ok(out)
}

/// Deterministically materialize firmware IOMMU units into platform records.
///
/// Unit ids are derived from `(segment, input index)`; input order is
/// deterministic (DMAR/IVRS structure order), so re-discovery over identical
/// tables yields identical ids. Every input unit yields exactly one record,
/// so the registered ownership set equals the hardware unit set.
///
/// **All declared scopes are expressed** (MULTISCOPE-REDUCTION-1 lifted in
/// R0.7 step 25.6): the record's first scope plus up to
/// `MAX_IOMMU_SCOPES - 1` additional scopes. Devices in any declared scope
/// resolve as covered; devices in none remain
/// [`DeviceProtection::Blocked`] via [`resolve_protection`].
pub fn materialize_iommu_units<const N: usize>(
    units: &[FirmwareIommuUnit<'_>],
) -> Result<Vec<IommuUnit, N>> {
    let mut out = Vec::new();
    for (index, unit) in units.iter().enumerate() {
        let id = IommuUnitId::new(((unit.segment as u32) << 8) | (index as u32));
        let scopes = unit_scopes(unit)?;
        let (first, rest) = scopes
            .split_first()
            .ok_or(PlatformError::InvalidProperty)?;
        let mut record = IommuUnit::new(id, *first);
        for scope in rest {
            record.push_scope(*scope)?;
        }
        out.push(record)
            .map_err(|_| PlatformError::IommuCapacityExceeded)?;
    }
    Ok(out)
}

/// The DMAR→inventory join (R0.7 step 25.6 / GAP-25-9, P25-R6).
///
/// Registers every materialized unit into `tree` (fail-closed on duplicate
/// ids or overlapping scopes — one device resolves to at most one unit),
/// then authors a `DeviceId::Pci` endpoint record for each endpoint-scope
/// entry, declaring `dma_scope = Exact(id)` — the populated scope the claim
/// path's `Authority(DeviceDma)` mint reads.
///
/// Endpoint records are join-idempotent: a scope entry naming a device that
/// already has a record (a static declaration, or a repeated DMAR entry)
/// contributes nothing further. Bus-scope entries author no endpoint record
/// — the `PciBus` unit scope covers their devices without enumerating them;
/// devices claimable by name enter only through entries that name them
/// (PCI-enumeration-driven records are a later lane's input).
///
/// Returns the number of endpoint records authored. Fail-closed: any
/// rejection aborts the join — callers discard the partially-written tree.
pub fn join_iommu_inventory<const N: usize>(
    tree: &mut DeviceTree<N>,
    units: &[FirmwareIommuUnit<'_>],
) -> Result<usize> {
    let records = materialize_iommu_units::<MAX_PLATFORM_IOMMU_UNITS>(units)?;
    for record in records {
        tree.register_iommu(record)?;
    }

    let mut authored = 0usize;
    for unit in units {
        for scope in unit.scopes {
            if scope.bus_scope {
                continue;
            }
            let bdf = PciBdf::new(unit.segment, scope.bus, scope.device, scope.function)
                .map_err(|_| PlatformError::InvalidProperty)?;
            let id = DeviceId::Pci(bdf);
            if tree.device(&id).is_some() {
                continue;
            }
            tree.register_device(
                PlatformDevice::new(
                    id,
                    DeviceType::Generic(DMAR_ENDPOINT_TYPE_TAG),
                    DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
                    InterruptSource::PciMsi { bdf, message: 0 },
                )
                .with_dma_scope(DeviceScope::exact(id)),
            )?;
            authored += 1;
        }
    }
    Ok(authored)
}

/// One firmware reserved-memory region (DMAR RMRR) reduced to PCI
/// identity terms. Scopes use the same [`FirmwareIommuScope`] reduction
/// as DRHD device scopes: an endpoint scope names one device, a bridge
/// (`bus_scope`) scope names its whole downstream bus.
///
/// The window `[base, limit]` is preserved verbatim — P25-R7's
/// "documented preserve": deny entries carry it so a future
/// identity-mapping lane (deferred per DQ-25-6) needs no DMAR re-parse.
#[derive(Clone, Copy, Debug)]
pub struct FirmwareRmrr<'a> {
    /// PCI segment group the region belongs to.
    pub segment: u16,
    /// Reserved window base (inclusive physical address).
    pub base: u64,
    /// Reserved window limit (inclusive physical address).
    pub limit: u64,
    /// The devices the window is reserved for (must be non-empty — an
    /// RMRR scoping nobody is malformed firmware input).
    pub scopes: &'a [FirmwareIommuScope],
}

/// The RMRR→deny-list authoring path (R0.7 step 25.7 / GAP-25-5,
/// P25-R7, DQ-25-6).
///
/// Every scope of every firmware RMRR becomes a [`RmrrDenyEntry`] on the
/// tree: a device covered by an RMRR scope requires identity-mapped DMA
/// through the reserved window, which no backend programs in this phase —
/// so the assignment gate denies it (see
/// `crate::platform::broker::policy::IommuAssignmentPolicy`). The deny
/// list is advisory metadata only; nothing here programs translations.
///
/// Fail-closed: a scope-less or `base > limit` RMRR rejects the whole
/// list (callers discard the partially-written tree); capacity
/// exhaustion likewise rejects rather than truncating the deny set.
/// Returns the number of entries newly registered (identical repeats are
/// idempotent no-ops via [`DeviceTree::register_rmrr_deny`]).
pub fn register_rmrr_deny_list<const N: usize>(
    tree: &mut DeviceTree<N>,
    rmrrs: &[FirmwareRmrr<'_>],
) -> Result<usize> {
    let mut authored = 0usize;
    for rmrr in rmrrs {
        if rmrr.scopes.is_empty() || rmrr.base > rmrr.limit {
            return Err(PlatformError::InvalidProperty);
        }
        for scope in rmrr.scopes {
            let scope = scope_to_platform(rmrr.segment, *scope)?;
            if tree.register_rmrr_deny(RmrrDenyEntry::new(scope, rmrr.base, rmrr.limit)?)? {
                authored += 1;
            }
        }
    }
    Ok(authored)
}

/// Fail-closed device-protection outcome at the IOMMU boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceProtection {
    /// The device resolves to exactly one IOMMU unit.
    Covered(IommuUnitId),
    /// No declared unit scope contains this device: unprotected-deny,
    /// never unprotected-allow.
    Blocked,
}

/// Resolve a device's protection state against the broker-owned unit set.
///
/// `None` from [`DeviceTree::resolve_device_iommu`] is translated to
/// [`DeviceProtection::Blocked`] so a device covered by no unit's declared
/// scope is fail-closed, never passed through.
pub fn resolve_protection<const N: usize>(
    tree: &DeviceTree<N>,
    device: &DeviceId,
) -> DeviceProtection {
    match tree.resolve_device_iommu(device) {
        Some(id) => DeviceProtection::Covered(id),
        None => DeviceProtection::Blocked,
    }
}
