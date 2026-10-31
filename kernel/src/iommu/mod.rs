//! IOMMU discovery, DMA-domain lifecycle, transactional mappings and
//! multi-unit invalidation.
//!
//! The default profile is discovery-only. All hardware programming lives
//! behind `iommu-program`; the lifecycle, authority, mapping-table and
//! invalidation control flow is shared with the host harness.

pub mod amd_encoding;
pub mod amd_flush;
pub mod amd_vi;
pub mod bounds;
pub mod domain;
pub mod error;
pub mod fault;
pub mod intel_vtd;
pub mod invalidation;
#[cfg(feature = "iommu-program")]
pub mod selftest;
pub mod table;
pub mod tables;

use heapless::Vec;
use spin::Mutex;

use crate::acpi::AcpiTables;
use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr};
use crate::mm::pmm::PMM;
use crate::pci::device::Bdf;
use crate::pci::topology::PciTopology;

pub use self::domain::{
    AuthorityRejection, DmaDomain, DmaDomainHandle, DmaDomainId, DmaDomainState, DmaMapping,
    DmaPerms, DomainLifecycle, Hpa, Iova, MAX_AUTHORITY_RANGES, MAX_DMA_MAPPINGS,
    MAX_DOMAIN_TABLE_PAGES,
};
pub use self::error::{IommuBackendKind, IommuError};
pub use self::invalidation::{
    FlushReport, FlushUnitOutcome, InvalidationTarget, UnitFlushResult, UnitInventoryEntry,
};
#[cfg(feature = "iommu-program")]
use self::table::MapPlan;
use self::tables::IommuUnitTables;

use crate::platform::broker::authority::{DmaBufferKind, DmaDomainAuthority, DmaPermissions};

pub const MAX_IOMMU_UNITS: usize = 8;
pub const MAX_IOMMU_UNIT_SCOPES: usize = 32;
pub const MAX_DMA_DOMAINS: usize = 8;
pub const MAX_DEVICE_ASSIGNMENTS: usize = 64;
pub const MAX_TABLE_PAGES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IommuCoverage {
    Known,
    Unknown,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IommuTableKind {
    IntelRootTable,
    IntelContextTable,
    IntelSecondLevelRoot,
    AmdDeviceTable,
    AmdCommandBuffer,
    AmdEventLog,
    AmdCompletionStore,
    AmdPageTableRoot,
}

#[derive(Debug, Clone, Copy)]
pub struct PreparedTablePage {
    pub phys: PhysAddr,
    pub kind: IommuTableKind,
}

#[derive(Debug)]
pub struct IommuUnit {
    pub backend: IommuBackendKind,
    pub segment: u16,
    pub register_base: u64,
    pub include_all: bool,
    pub scope_devices: Vec<Bdf, MAX_IOMMU_UNIT_SCOPES>,
    pub tables: IommuUnitTables,
    pub translation_enabled: bool,
    /// AMD-Vi command-buffer ring tail cursor (byte offset, 16-byte aligned).
    pub cmd_tail: u64,
    /// Monotonic AMD-Vi completion-wait sequence. Starts at 1 and skips 0.
    pub cmd_seq: u64,
    /// Bounded per-unit completion evidence.
    pub flush_confirmed: u32,
    pub flush_failed: u32,
}

impl IommuUnit {
    pub fn new(
        backend: IommuBackendKind,
        segment: u16,
        register_base: u64,
        include_all: bool,
    ) -> Self {
        Self {
            backend,
            segment,
            register_base,
            include_all,
            scope_devices: Vec::new(),
            tables: IommuUnitTables::empty(),
            translation_enabled: false,
            cmd_tail: 0,
            cmd_seq: 1,
            flush_confirmed: 0,
            flush_failed: 0,
        }
    }

    pub fn add_scope_device(&mut self, bdf: Bdf) {
        if self.scope_devices.iter().any(|known| *known == bdf) {
            return;
        }
        if self.scope_devices.push(bdf).is_err() {
            crate::serial_println!("[IOMMU] unit scope storage full; scopes truncated");
        }
    }

    pub fn covers(&self, bdf: Bdf) -> IommuCoverage {
        if bdf.segment != self.segment {
            return IommuCoverage::Missing;
        }
        if self.include_all || self.scope_devices.iter().any(|known| *known == bdf) {
            IommuCoverage::Known
        } else {
            IommuCoverage::Unknown
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DeviceAssignment {
    pub bdf: Bdf,
    pub domain: DmaDomainHandle,
    pub state: DmaDomainState,
    pub hardware_programmed: bool,
    /// Bitmask of manager unit indices whose context/DTE was programmed.
    pub programmed_units: u16,
}

/// Monotonic diagnostics. No unbounded per-operation logging is emitted from
/// the mapping/revocation paths.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IommuStats {
    pub domains_created: u32,
    pub domains_destroyed: u32,
    pub revocations_started: u32,
    pub quarantined_domains: u32,
    pub mappings_installed: u32,
    pub mappings_removed: u32,
    pub mapping_rejections: u32,
    pub install_failures: u32,
    pub stale_handle_rejections: u32,
    pub flush_attempts: u32,
    pub flush_confirmed_units: u32,
    pub flush_failed_units: u32,
    pub flush_timeouts: u32,
    pub flush_protocol_errors: u32,
    pub flush_partial: u32,
    pub tables_released: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IommuSnapshot {
    pub counters: IommuStats,
    pub active_domains: usize,
    pub quarantined_domains: usize,
    pub live_mappings: usize,
    pub live_table_pages: usize,
    pub quarantined_table_pages: usize,
}

#[derive(Debug)]
pub struct IommuManager {
    pub units: Vec<IommuUnit, MAX_IOMMU_UNITS>,
    pub domains: Vec<DmaDomain, MAX_DMA_DOMAINS>,
    pub assignments: Vec<DeviceAssignment, MAX_DEVICE_ASSIGNMENTS>,
    pub table_pages: Vec<PreparedTablePage, MAX_TABLE_PAGES>,
    blocked_domain: Option<DmaDomainHandle>,
    ids: domain::DomainIdAllocator,
    stats: IommuStats,
}

static SMOKE_MANAGER: Mutex<IommuManager> = Mutex::new(IommuManager::new());

#[cfg(feature = "iommu-program")]
#[derive(Debug, Clone, Copy)]
pub struct IommuProgramOptions {
    pub confirm_te: bool,
}

#[cfg(feature = "iommu-program")]
#[derive(Debug, Clone, Copy)]
pub struct IommuProgramReport {
    pub dry_run: bool,
    pub devices_total: usize,
    pub blocked_devices: usize,
    pub gpu_candidates_blocked: usize,
    pub intel_units: usize,
    pub amd_units: usize,
    pub te_enabled_units: usize,
}

impl IommuManager {
    pub fn discover(
        acpi_tables: &AcpiTables,
        pci_topology: &PciTopology,
    ) -> Result<IommuManager, IommuError> {
        let mut manager = IommuManager::new();
        manager.discover_into(acpi_tables, pci_topology)?;
        Ok(manager)
    }

    pub fn discover_into(
        &mut self,
        acpi_tables: &AcpiTables,
        pci_topology: &PciTopology,
    ) -> Result<(), IommuError> {
        self.reset();

        if acpi_tables.dmar.is_none() && acpi_tables.ivrs.is_none() {
            crate::serial_println!("[IOMMU] DMAR missing");
            crate::serial_println!("[IOMMU] IVRS missing");
            return Err(IommuError::UnsupportedIommu);
        }

        let mut dmar_present = false;
        let mut ivrs_present = false;

        match acpi_tables.dmar {
            Some(desc) => {
                dmar_present = true;
                crate::serial_println!("[IOMMU] DMAR found phys={:#x}", desc.phys);
                let dmar =
                    crate::acpi::dmar::parse(desc).map_err(|_| IommuError::InvalidAcpiTable)?;
                intel_vtd::discover_units(&dmar, self)?;
            }
            None => crate::serial_println!("[IOMMU] DMAR missing"),
        }

        match acpi_tables.ivrs {
            Some(desc) => {
                ivrs_present = true;
                crate::serial_println!("[IOMMU] IVRS found phys={:#x}", desc.phys);
                let ivrs =
                    crate::acpi::ivrs::parse(desc).map_err(|_| IommuError::InvalidAcpiTable)?;
                amd_vi::discover_units(&ivrs, self)?;
            }
            None => crate::serial_println!("[IOMMU] IVRS missing"),
        }

        if dmar_present && ivrs_present {
            crate::serial_println!(
                "[IOMMU] both DMAR and IVRS were reported; treating units independently"
            );
        }

        if self.units.is_empty() {
            return Err(IommuError::UnsupportedIommu);
        }

        self.log_backend_counts();
        self.log_gpu_coverage(pci_topology);
        Ok(())
    }

    pub fn create_blocked_domain(&mut self) -> Result<DmaDomainId, IommuError> {
        if let Some(handle) = self.blocked_domain {
            if let Ok(domain) = self.domain(handle) {
                if domain.lifecycle != DomainLifecycle::Destroyed {
                    return Ok(handle.id());
                }
            }
        }
        let handle = self.install_domain(DmaDomainState::Blocked, None)?;
        self.blocked_domain = Some(handle);
        let root = self
            .domain(handle)?
            .second_level_root
            .ok_or(IommuError::ProgramGuardFailed)?;
        crate::serial_println!(
            "[IOMMU] domain id={} gen={} state=Blocked root={:#x}",
            handle.id().0,
            handle.generation(),
            root.as_u64()
        );
        Ok(handle.id())
    }

    pub fn set_blocked_domain(&mut self, bdf: Bdf) -> Result<(), IommuError> {
        let _ = self.create_blocked_domain()?;
        let handle = self.blocked_domain.ok_or(IommuError::DomainNotFound)?;
        self.assign_device_raw(handle, bdf, DmaDomainState::Blocked, 0)?;
        Ok(())
    }

    #[cfg(feature = "iommu-program")]
    pub fn attach_device(&mut self, handle: DmaDomainHandle, bdf: Bdf) -> Result<(), IommuError> {
        let (root, backend) = {
            let domain = self.domain_mut(handle)?;
            if domain.state != DmaDomainState::GuestCandidate {
                return Err(IommuError::PermissionDenied);
            }
            if !domain.lifecycle.is_usable() {
                return Err(match domain.lifecycle {
                    DomainLifecycle::Revoked => IommuError::DomainRevoked,
                    DomainLifecycle::Quarantined => IommuError::DomainQuarantined,
                    _ => IommuError::DomainNotActive,
                });
            }
            domain.attach_device(bdf)?;
            (
                domain.second_level_root.ok_or(IommuError::DomainNotFound)?,
                domain.backend.ok_or(IommuError::UnsupportedIommu)?,
            )
        };
        if backend != IommuBackendKind::IntelVtd {
            self.domain_mut(handle)?.clear_attached_device();
            return Err(IommuError::UnsupportedIommu);
        }

        let programmed = match intel_vtd::program_device_context(self, handle, bdf, root) {
            Ok(mask) => mask,
            Err(error) => {
                self.domain_mut(handle)?.clear_attached_device();
                if intel_vtd::clear_device_context(self, bdf).is_err() {
                    self.quarantine(handle);
                }
                return Err(error);
            }
        };

        if let Err(error) =
            self.assign_device_raw(handle, bdf, DmaDomainState::GuestCandidate, programmed)
        {
            let _ = intel_vtd::clear_device_context(self, bdf);
            self.domain_mut(handle)?.clear_attached_device();
            return Err(error);
        }
        self.domain_mut(handle)?.hardware_active = true;
        crate::serial_println!(
            "[IOMMU] attached bdf={} domain={} gen={} units={:#x}",
            bdf,
            handle.id().0,
            handle.generation(),
            programmed
        );
        Ok(())
    }

    /// Dry-run `map_iova`: identical to Phase 2 (never programs hardware).
    #[cfg(not(feature = "iommu-program"))]
    pub fn map_iova(
        &mut self,
        domain: DmaDomainHandle,
        iova: Iova,
        hpa: Hpa,
        len: u64,
        _perms: DmaPerms,
    ) -> Result<(), IommuError> {
        let _ = self.domain(domain)?;
        self::bounds::validate_map_range(iova.0, hpa.0, len, PAGE_SIZE)?;
        Err(IommuError::UnsupportedMapping)
    }

    /// Dry-run `unmap_iova`: identical to Phase 2 (never programs hardware).
    #[cfg(not(feature = "iommu-program"))]
    pub fn unmap_iova(
        &mut self,
        domain: DmaDomainHandle,
        iova: Iova,
        len: u64,
    ) -> Result<(), IommuError> {
        let _ = self.domain(domain)?;
        self::bounds::validate_unmap_range(iova.0, len, PAGE_SIZE)?;
        Err(IommuError::UnsupportedMapping)
    }

    /// Authority- and lifecycle-enforced mapping. The page-table install is
    /// transactional; the mapping record is committed only after the required
    /// units confirm invalidation.
    #[cfg(feature = "iommu-program")]
    pub fn map_iova(
        &mut self,
        handle: DmaDomainHandle,
        iova: Iova,
        hpa: Hpa,
        len: u64,
        perms: DmaPerms,
    ) -> Result<(), IommuError> {
        self::bounds::validate_map_range(iova.0, hpa.0, len, PAGE_SIZE)?;
        if perms.is_empty() || !perms.is_supported() {
            self.stats.mapping_rejections += 1;
            return Err(IommuError::InvalidPermissions);
        }
        let permissions = DmaPermissions {
            read: perms.read,
            write: perms.write,
        };
        let (root, backend, kind) = {
            let domain = self.domain(handle)?;
            if domain.state != DmaDomainState::GuestCandidate {
                return Err(IommuError::PermissionDenied);
            }
            if !domain.lifecycle.accepts_map() {
                return Err(match domain.lifecycle {
                    DomainLifecycle::Revoked => IommuError::DomainRevoked,
                    DomainLifecycle::Quarantined => IommuError::DomainQuarantined,
                    _ => IommuError::DomainNotActive,
                });
            }
            let kind = domain
                .authorize_mapping(iova.0, len, permissions)
                .map_err(map_authority_error)?;
            (
                domain.second_level_root.ok_or(IommuError::DomainNotFound)?,
                domain.backend.ok_or(IommuError::UnsupportedIommu)?,
                kind,
            )
        };
        if kind != DmaBufferKind::Pinned {
            return Err(IommuError::UnsupportedMapping);
        }
        let mapping = DmaMapping {
            iova,
            hpa,
            len,
            perms,
        };
        if let Err(error) = self.domain(handle)?.preflight_mapping(mapping) {
            self.stats.mapping_rejections += 1;
            return Err(error);
        }
        let plan = self.plan_range(handle, backend, root, mapping)?;
        if plan.new_tables > self.table_capacity_for(handle) {
            self.stats.mapping_rejections += 1;
            return Err(IommuError::CapacityFull);
        }

        if let Err(error) = self.install_range(handle, backend, root, mapping) {
            self.stats.install_failures += 1;
            return Err(error);
        }

        let report = self.run_flush(Some(backend));
        if !report.is_complete() {
            let failure = report.error().unwrap_or(IommuError::InvalidationIncomplete);
            if self
                .uninstall_range(handle, backend, root, mapping)
                .is_err()
            {
                self.quarantine(handle);
                return Err(IommuError::MappingRollbackFailed);
            }
            let retry = self.run_flush(Some(backend));
            if !retry.is_complete() {
                self.quarantine(handle);
            }
            return Err(failure);
        }

        if let Err(error) = self.domain_mut(handle)?.record_mapping(mapping) {
            self.stats.install_failures += 1;
            let rolled_back = self.uninstall_range(handle, backend, root, mapping).is_ok();
            let report = self.run_flush(Some(backend));
            if !rolled_back || !report.is_complete() {
                self.quarantine(handle);
            }
            return Err(error);
        }
        self.stats.mappings_installed += 1;
        Ok(())
    }

    /// Authority- and lifecycle-enforced unmap. A failed invalidation restores
    /// the committed leaves and keeps the mapping record; it is never reported
    /// as a successful unmap.
    #[cfg(feature = "iommu-program")]
    pub fn unmap_iova(
        &mut self,
        handle: DmaDomainHandle,
        iova: Iova,
        len: u64,
    ) -> Result<(), IommuError> {
        self::bounds::validate_unmap_range(iova.0, len, PAGE_SIZE)?;
        let (mapping, root, backend) = {
            let domain = self.domain(handle)?;
            if !domain.lifecycle.accepts_unmap() {
                return Err(match domain.lifecycle {
                    DomainLifecycle::Quarantined => IommuError::DomainQuarantined,
                    DomainLifecycle::Destroyed => IommuError::DomainNotFound,
                    _ => IommuError::DomainNotActive,
                });
            }
            if domain.authority.is_none() {
                return Err(IommuError::PermissionDenied);
            }
            let mapping = *domain
                .mapping(iova.0, len)
                .ok_or(IommuError::MappingNotFound)?;
            (
                mapping,
                domain.second_level_root.ok_or(IommuError::DomainNotFound)?,
                domain.backend.ok_or(IommuError::UnsupportedIommu)?,
            )
        };

        if let Err(error) = self.uninstall_range(handle, backend, root, mapping) {
            return Err(error);
        }
        let report = self.run_flush(Some(backend));
        if !report.is_complete() {
            let failure = report.error().unwrap_or(IommuError::InvalidationIncomplete);
            let restored = self.install_range(handle, backend, root, mapping);
            let retry = self.run_flush(Some(backend));
            if restored.is_err() || !retry.is_complete() {
                self.quarantine(handle);
                return Err(if restored.is_err() {
                    IommuError::MappingRollbackFailed
                } else {
                    failure
                });
            }
            return Err(failure);
        }
        self.domain_mut(handle)?.remove_mapping(iova.0, len);
        self.stats.mappings_removed += 1;
        Ok(())
    }

    /// Bind a broker-issued authority to an existing domain. A second bind is
    /// rejected; replacement would be authority expansion.
    #[cfg(feature = "iommu-program")]
    pub fn bind_domain_authority(
        &mut self,
        handle: DmaDomainHandle,
        authority: DmaDomainAuthority<MAX_AUTHORITY_RANGES>,
    ) -> Result<(), IommuError> {
        self.domain_mut(handle)?.bind_authority(authority)
    }

    /// Dry-run `flush_iotlb`: identical to Phase 2 (no hardware command).
    #[cfg(not(feature = "iommu-program"))]
    pub fn flush_iotlb(&mut self) -> Result<(), IommuError> {
        crate::serial_println!("[IOMMU] flush_iotlb stub: no hardware invalidation command issued");
        Ok(())
    }

    /// Real `flush_iotlb`: invalidate every enabled unit of both backends.
    #[cfg(feature = "iommu-program")]
    pub fn flush_iotlb(&mut self) -> Result<(), IommuError> {
        let report = self.run_flush(None);
        match report.error() {
            None => Ok(()),
            Some(error) => Err(error),
        }
    }

    /// Create a `GuestCandidate` domain bound to a broker-issued authority.
    #[cfg(feature = "iommu-program")]
    pub fn create_authorized_domain(
        &mut self,
        authority: DmaDomainAuthority<MAX_AUTHORITY_RANGES>,
    ) -> Result<DmaDomainHandle, IommuError> {
        if authority.range_count() == 0 {
            return Err(IommuError::PermissionDenied);
        }
        let handle = self.install_domain(DmaDomainState::GuestCandidate, Some(authority))?;
        crate::serial_println!(
            "[IOMMU] authorized guest-candidate domain id={} gen={}",
            handle.id().0,
            handle.generation()
        );
        Ok(handle)
    }

    #[cfg(feature = "iommu-program")]
    pub fn program_blocked_domains(
        &mut self,
        pci_topology: &PciTopology,
        options: IommuProgramOptions,
    ) -> Result<IommuProgramReport, IommuError> {
        crate::serial_println!(
            "[IOMMU] program blocked domains start confirm_te={}",
            options.confirm_te
        );
        let _ = self.create_blocked_domain()?;
        for device in pci_topology.devices.iter() {
            self.set_blocked_domain(device.bdf)?;
        }
        for candidate in pci_topology.gpu_candidates.iter() {
            self.set_blocked_domain(candidate.bdf)?;
            crate::serial_println!(
                "[IOMMU] gpu candidate bdf={} forced state=Blocked",
                candidate.bdf
            );
        }

        let intel_units = self
            .units
            .iter()
            .filter(|unit| unit.backend == IommuBackendKind::IntelVtd)
            .count();
        let amd_units = self
            .units
            .iter()
            .filter(|unit| unit.backend == IommuBackendKind::AmdVi)
            .count();

        for index in 0..self.units.len() {
            match self.units[index].backend {
                IommuBackendKind::IntelVtd => {
                    intel_vtd::program_blocked_unit(self, index, pci_topology, options)?;
                }
                IommuBackendKind::AmdVi => {
                    amd_vi::program_blocked_unit(self, index, pci_topology, options)?;
                }
            }
        }

        let te_enabled_units = self
            .units
            .iter()
            .filter(|unit| unit.translation_enabled)
            .count();
        let report = IommuProgramReport {
            dry_run: !options.confirm_te,
            devices_total: pci_topology.devices.len(),
            blocked_devices: self.assignments.len(),
            gpu_candidates_blocked: pci_topology.gpu_candidates.len(),
            intel_units,
            amd_units,
            te_enabled_units,
        };
        crate::serial_println!(
            "[IOMMU] program summary dry_run={} devices={} blocked={} gpu_blocked={} intel_units={} amd_units={} te_enabled_units={}",
            report.dry_run,
            report.devices_total,
            report.blocked_devices,
            report.gpu_candidates_blocked,
            report.intel_units,
            report.amd_units,
            report.te_enabled_units
        );
        Ok(report)
    }

    pub fn summary_log(&self) {
        let snapshot = self.snapshot();
        crate::serial_println!(
            "[IOMMU] summary units={} domains={} active={} quarantined={} assignments={} mappings={} table_pages={}",
            self.units.len(),
            self.domains.len(),
            snapshot.active_domains,
            snapshot.quarantined_domains,
            self.assignments.len(),
            snapshot.live_mappings,
            snapshot.live_table_pages
        );
        crate::serial_println!(
            "[IOMMU] counters created={} destroyed={} revoked={} flush_units={} flush_fail={} timeouts={} protocol={} partial={} quarantined_tables={}",
            self.stats.domains_created,
            self.stats.domains_destroyed,
            self.stats.revocations_started,
            self.stats.flush_confirmed_units,
            self.stats.flush_failed_units,
            self.stats.flush_timeouts,
            self.stats.flush_protocol_errors,
            self.stats.flush_partial,
            snapshot.quarantined_table_pages
        );
        crate::serial_println!("[IOMMU] default policy=blocked");
        for page in self.table_pages.iter() {
            crate::serial_println!(
                "[IOMMU] prepared table kind={:?} phys={:#x} aligned_4k=true zeroed=true programmed=false",
                page.kind,
                page.phys.as_u64()
            );
        }
    }

    pub fn snapshot(&self) -> IommuSnapshot {
        let active_domains = self
            .domains
            .iter()
            .filter(|domain| domain.lifecycle.is_usable())
            .count();
        let quarantined_domains = self
            .domains
            .iter()
            .filter(|domain| domain.lifecycle == DomainLifecycle::Quarantined)
            .count();
        let live_mappings = self
            .domains
            .iter()
            .map(|domain| domain.mappings.len())
            .sum();
        let quarantined_table_pages = self
            .domains
            .iter()
            .filter(|domain| domain.lifecycle == DomainLifecycle::Quarantined)
            .map(|domain| domain.table_pages.len())
            .sum();
        IommuSnapshot {
            counters: self.stats,
            active_domains,
            quarantined_domains,
            live_mappings,
            live_table_pages: self.table_pages.len(),
            quarantined_table_pages,
        }
    }

    pub fn stats(&self) -> IommuStats {
        self.stats
    }

    pub(crate) fn push_unit(&mut self, unit: IommuUnit) -> Result<(), IommuError> {
        self.units.push(unit).map_err(|_| IommuError::CapacityFull)
    }

    /// Allocate a single zeroed 4 KiB table page.
    pub(crate) fn allocate_table_page(
        &mut self,
        kind: IommuTableKind,
    ) -> Result<PhysAddr, IommuError> {
        self.allocate_table_block(kind, 0)
    }

    /// Allocate `2^order` CONTIGUOUS zeroed pages.
    pub(crate) fn allocate_table_block(
        &mut self,
        kind: IommuTableKind,
        order: usize,
    ) -> Result<PhysAddr, IommuError> {
        let bytes = self::bounds::allocate_table_byte_count(order, PAGE_SIZE)?;
        let pages = bytes / PAGE_SIZE as usize;
        if self.table_pages.len() + pages > MAX_TABLE_PAGES {
            return Err(IommuError::CapacityFull);
        }
        let phys = {
            let mut pmm = PMM.lock();
            pmm.allocate(order).ok_or(IommuError::OutOfMemory)?
        };
        if !phys.is_aligned() {
            PMM.lock().free(phys, order);
            return Err(IommuError::AddressOverflow);
        }
        unsafe {
            let ptr = (phys.as_u64() + DIRECT_MAP_OFFSET) as *mut u8;
            core::ptr::write_bytes(ptr, 0, bytes);
        }
        for offset in 0..pages {
            let page = PhysAddr::new(
                phys.as_u64()
                    .checked_add(offset as u64 * PAGE_SIZE)
                    .ok_or(IommuError::AddressOverflow)?,
            );
            if self
                .table_pages
                .push(PreparedTablePage { phys: page, kind })
                .is_err()
            {
                PMM.lock().free(phys, order);
                return Err(IommuError::CapacityFull);
            }
        }
        Ok(phys)
    }

    fn allocate_table_page_for_domain(
        &mut self,
        kind: IommuTableKind,
        handle: DmaDomainHandle,
    ) -> Result<PhysAddr, IommuError> {
        let phys = self.allocate_table_page(kind)?;
        let recorded = self
            .domain_mut(handle)
            .and_then(|domain| domain.record_table_page(phys));
        if let Err(error) = recorded {
            self.release_prepared_page(phys);
            return Err(error);
        }
        Ok(phys)
    }

    fn table_capacity_for(&self, handle: DmaDomainHandle) -> usize {
        let global = MAX_TABLE_PAGES.saturating_sub(self.table_pages.len());
        let domain = self
            .domain(handle)
            .map(|domain| MAX_DOMAIN_TABLE_PAGES.saturating_sub(domain.table_pages.len()))
            .unwrap_or(0);
        global.min(domain)
    }

    pub const fn new() -> Self {
        Self {
            units: Vec::new(),
            domains: Vec::new(),
            assignments: Vec::new(),
            table_pages: Vec::new(),
            blocked_domain: None,
            ids: domain::DomainIdAllocator::new(),
            stats: IommuStats {
                domains_created: 0,
                domains_destroyed: 0,
                revocations_started: 0,
                quarantined_domains: 0,
                mappings_installed: 0,
                mappings_removed: 0,
                mapping_rejections: 0,
                install_failures: 0,
                stale_handle_rejections: 0,
                flush_attempts: 0,
                flush_confirmed_units: 0,
                flush_failed_units: 0,
                flush_timeouts: 0,
                flush_protocol_errors: 0,
                flush_partial: 0,
                tables_released: 0,
            },
        }
    }

    fn reset(&mut self) {
        self.units.clear();
        self.domains.clear();
        self.assignments.clear();
        self.table_pages.clear();
        self.blocked_domain = None;
        self.ids = domain::DomainIdAllocator::new();
        self.stats = IommuStats::default();
    }

    fn select_backend(&self) -> Option<IommuBackendKind> {
        if self
            .units
            .iter()
            .any(|unit| unit.backend == IommuBackendKind::IntelVtd)
        {
            Some(IommuBackendKind::IntelVtd)
        } else if self
            .units
            .iter()
            .any(|unit| unit.backend == IommuBackendKind::AmdVi)
        {
            Some(IommuBackendKind::AmdVi)
        } else {
            None
        }
    }

    fn install_domain(
        &mut self,
        state: DmaDomainState,
        authority: Option<DmaDomainAuthority<MAX_AUTHORITY_RANGES>>,
    ) -> Result<DmaDomainHandle, IommuError> {
        let backend = self.select_backend().ok_or(IommuError::UnsupportedIommu)?;
        let reusable = self
            .domains
            .iter()
            .find(|domain| domain.lifecycle == DomainLifecycle::Destroyed)
            .map(|domain| domain.id);
        let handle = self.ids.allocate(reusable)?;
        let kind = match backend {
            IommuBackendKind::IntelVtd => IommuTableKind::IntelSecondLevelRoot,
            IommuBackendKind::AmdVi => IommuTableKind::AmdPageTableRoot,
        };
        let root = self.allocate_table_page(kind)?;
        let mut domain = DmaDomain::with_generation(
            handle.id(),
            handle.generation(),
            state,
            Some(root),
            Some(backend),
        );
        if let Err(error) = domain.record_table_page(root) {
            self.release_prepared_page(root);
            return Err(error);
        }
        if let Some(authority) = authority {
            if let Err(error) = domain.bind_authority(authority) {
                self.release_prepared_page(root);
                return Err(error);
            }
        }

        if let Some(index) = reusable.and_then(|id| {
            self.domains.iter().position(|existing| {
                existing.id == id && existing.lifecycle == DomainLifecycle::Destroyed
            })
        }) {
            self.domains[index] = domain;
        } else {
            if self.domains.push(domain).is_err() {
                self.release_prepared_page(root);
                return Err(IommuError::CapacityFull);
            }
        }
        self.stats.domains_created += 1;
        Ok(handle)
    }

    fn assign_device_raw(
        &mut self,
        handle: DmaDomainHandle,
        bdf: Bdf,
        state: DmaDomainState,
        programmed_units: u16,
    ) -> Result<(), IommuError> {
        let _ = self.domain(handle)?;
        if let Some(index) = self
            .assignments
            .iter()
            .position(|assignment| assignment.bdf == bdf)
        {
            let owner = self.assignments[index].domain;
            if owner != handle {
                let owner_blocked = self
                    .domain(owner)
                    .map(|domain| domain.state == DmaDomainState::Blocked)
                    .unwrap_or(true);
                if !owner_blocked {
                    return Err(IommuError::DeviceOwnershipMismatch);
                }
                self.assignments.remove(index);
            } else {
                let assignment = &mut self.assignments[index];
                assignment.state = state;
                assignment.hardware_programmed = programmed_units != 0;
                assignment.programmed_units = programmed_units;
                return Ok(());
            }
        }
        self.assignments
            .push(DeviceAssignment {
                bdf,
                domain: handle,
                state,
                hardware_programmed: programmed_units != 0,
                programmed_units,
            })
            .map_err(|_| IommuError::CapacityFull)?;
        crate::serial_println!(
            "[IOMMU] device bdf={} domain={} gen={} state={:?} programmed={}",
            bdf,
            handle.id().0,
            handle.generation(),
            state,
            programmed_units != 0
        );
        Ok(())
    }

    fn domain(&self, handle: DmaDomainHandle) -> Result<&DmaDomain, IommuError> {
        self.domains
            .iter()
            .find(|domain| handle.matches(domain))
            .ok_or(IommuError::StaleDomainHandle)
    }

    fn domain_mut(&mut self, handle: DmaDomainHandle) -> Result<&mut DmaDomain, IommuError> {
        self.domains
            .iter_mut()
            .find(|domain| handle.matches(domain))
            .ok_or(IommuError::StaleDomainHandle)
    }

    pub fn attached_device(&self, handle: DmaDomainHandle) -> Result<Option<Bdf>, IommuError> {
        Ok(self.domain(handle)?.attached_device)
    }

    fn quarantine(&mut self, handle: DmaDomainHandle) {
        if let Ok(domain) = self.domain_mut(handle) {
            if domain.lifecycle != DomainLifecycle::Quarantined {
                domain.mark_quarantined();
                self.stats.quarantined_domains += 1;
                crate::serial_println!(
                    "[IOMMU] domain id={} gen={} QUARANTINED (resources retained)",
                    handle.id().0,
                    handle.generation()
                );
            }
        }
    }

    fn release_prepared_page(&mut self, phys: PhysAddr) {
        if let Some(index) = self.table_pages.iter().position(|page| page.phys == phys) {
            self.table_pages.remove(index);
            PMM.lock().free(phys, 0);
        }
    }

    fn release_domain_tables(&mut self, handle: DmaDomainHandle) {
        let mut pages: Vec<PhysAddr, MAX_DOMAIN_TABLE_PAGES> = Vec::new();
        if let Ok(domain) = self.domain_mut(handle) {
            core::mem::swap(&mut domain.table_pages, &mut pages);
            domain.second_level_root = None;
        }
        for phys in pages {
            if let Some(index) = self.table_pages.iter().position(|page| page.phys == phys) {
                self.table_pages.remove(index);
                PMM.lock().free(phys, 0);
                self.stats.tables_released += 1;
            }
        }
    }

    fn inventory(&self) -> Vec<UnitInventoryEntry, MAX_IOMMU_UNITS> {
        let mut entries = Vec::new();
        for (index, unit) in self.units.iter().enumerate() {
            let _ = entries.push(UnitInventoryEntry {
                unit_index: index,
                backend: unit.backend,
                segment: unit.segment,
                register_base: unit.register_base,
                translation_enabled: unit.translation_enabled,
            });
        }
        entries
    }

    #[cfg(feature = "iommu-program")]
    fn run_flush(&mut self, backend: Option<IommuBackendKind>) -> FlushReport {
        let inventory = self.inventory();
        let targets = match invalidation::build_inventory(&inventory, backend) {
            Ok(targets) => targets,
            Err(_) => return FlushReport::empty(),
        };
        let report = invalidation::run_invalidation(&targets, |target| match target.backend {
            IommuBackendKind::IntelVtd => intel_vtd::flush_unit(self, target.unit_index),
            IommuBackendKind::AmdVi => amd_vi::flush_unit(self, target.unit_index),
        });
        self.record_flush_report(&report);
        report
    }

    #[cfg(feature = "iommu-program")]
    fn record_flush_report(&mut self, report: &FlushReport) {
        self.stats.flush_attempts += report.targets() as u32;
        self.stats.flush_confirmed_units += report.confirmed_units() as u32;
        self.stats.flush_failed_units += report.failed_units() as u32;
        self.stats.flush_timeouts += report.timeouts() as u32;
        self.stats.flush_protocol_errors += report.protocol_errors() as u32;
        if !report.is_complete() {
            self.stats.flush_partial += 1;
        }
        for index in 0..report.targets() {
            if let Some(result) = report.result(index) {
                if let Some(unit) = self.units.get_mut(result.target.unit_index) {
                    if result.outcome == FlushUnitOutcome::Confirmed {
                        unit.flush_confirmed = unit.flush_confirmed.saturating_add(1);
                    } else {
                        unit.flush_failed = unit.flush_failed.saturating_add(1);
                    }
                }
            }
        }
    }

    #[cfg(feature = "iommu-program")]
    fn plan_range(
        &mut self,
        handle: DmaDomainHandle,
        backend: IommuBackendKind,
        root: PhysAddr,
        mapping: DmaMapping,
    ) -> Result<MapPlan, IommuError> {
        match backend {
            IommuBackendKind::IntelVtd => intel_vtd::plan_domain_range(
                self,
                handle,
                root,
                mapping.iova,
                mapping.hpa,
                mapping.len,
                PAGE_SIZE,
            ),
            IommuBackendKind::AmdVi => amd_vi::plan_domain_range(
                self,
                handle,
                root,
                mapping.iova,
                mapping.hpa,
                mapping.len,
                PAGE_SIZE,
            ),
        }
    }

    #[cfg(feature = "iommu-program")]
    fn install_range(
        &mut self,
        handle: DmaDomainHandle,
        backend: IommuBackendKind,
        root: PhysAddr,
        mapping: DmaMapping,
    ) -> Result<(), IommuError> {
        match backend {
            IommuBackendKind::IntelVtd => intel_vtd::map_domain_range(
                self,
                handle,
                root,
                mapping.iova,
                mapping.hpa,
                mapping.len,
                mapping.perms,
            )
            .map(|_| ()),
            IommuBackendKind::AmdVi => amd_vi::map_domain_range(
                self,
                handle,
                root,
                mapping.iova,
                mapping.hpa,
                mapping.len,
                mapping.perms,
            )
            .map(|_| ()),
        }
    }

    #[cfg(feature = "iommu-program")]
    fn uninstall_range(
        &mut self,
        handle: DmaDomainHandle,
        backend: IommuBackendKind,
        root: PhysAddr,
        mapping: DmaMapping,
    ) -> Result<(), IommuError> {
        match backend {
            IommuBackendKind::IntelVtd => intel_vtd::unmap_domain_range(
                self,
                handle,
                root,
                mapping.iova,
                mapping.hpa,
                mapping.len,
                mapping.perms,
            )
            .map(|_| ()),
            IommuBackendKind::AmdVi => amd_vi::unmap_domain_range(
                self,
                handle,
                root,
                mapping.iova,
                mapping.hpa,
                mapping.len,
                mapping.perms,
            )
            .map(|_| ()),
        }
    }

    /// Revoke and release a domain. Order: cross the revocation linearization
    /// point, remove every leaf, clear the device context, confirm invalidation
    /// on every required unit, then release tables and identifiers. A failure
    /// at any step leaves the domain quarantined with resources retained.
    #[cfg(feature = "iommu-program")]
    pub fn revoke_domain(&mut self, handle: DmaDomainHandle) -> Result<usize, IommuError> {
        self.revoke_domain_inner(handle, false)
    }

    #[cfg(feature = "iommu-program")]
    fn revoke_domain_inner(
        &mut self,
        handle: DmaDomainHandle,
        allow_quarantined: bool,
    ) -> Result<usize, IommuError> {
        let (root, backend, mappings, attached, hardware_active, lifecycle) = {
            let domain = self.domain(handle)?;
            if domain.lifecycle == DomainLifecycle::Destroyed {
                return Ok(0);
            }
            if domain.lifecycle == DomainLifecycle::Quarantined && !allow_quarantined {
                return Err(IommuError::DomainQuarantined);
            }
            let mut mappings: Vec<DmaMapping, MAX_DMA_MAPPINGS> = Vec::new();
            for mapping in domain.mappings.iter() {
                mappings
                    .push(*mapping)
                    .map_err(|_| IommuError::CapacityFull)?;
            }
            (
                domain.second_level_root.ok_or(IommuError::DomainNotFound)?,
                domain.backend.ok_or(IommuError::UnsupportedIommu)?,
                mappings,
                domain.attached_device,
                domain.hardware_active,
                domain.lifecycle,
            )
        };

        if !matches!(
            lifecycle,
            DomainLifecycle::Revoked
                | DomainLifecycle::InvalidationPending
                | DomainLifecycle::Quarantined
                | DomainLifecycle::Destroyed
        ) {
            if let Err(error) = self.domain_mut(handle)?.begin_revoke() {
                self.quarantine(handle);
                return Err(error);
            }
            self.stats.revocations_started += 1;
        }

        for mapping in mappings.iter() {
            match self.uninstall_range(handle, backend, root, *mapping) {
                Ok(()) => {}
                // Explicit recovery tolerates leaves already removed by the
                // failed attempt that caused quarantine. A missing leaf is a
                // fail-closed translation, not a live mapping.
                Err(IommuError::MappingNotFound) if allow_quarantined => {}
                Err(error) => {
                    let restored = self.restore_all(handle, backend, root, &mappings);
                    let report = self.run_flush(Some(backend));
                    if restored.is_err() || !report.is_complete() {
                        self.quarantine(handle);
                    }
                    return Err(error);
                }
            }
        }

        if let Some(bdf) = attached {
            if backend == IommuBackendKind::IntelVtd {
                if let Err(error) = intel_vtd::clear_device_context(self, bdf) {
                    self.quarantine(handle);
                    return Err(error);
                }
            }
        }

        if hardware_active || attached.is_some() || !mappings.is_empty() {
            let report = self.run_flush(Some(backend));
            if !report.is_complete() {
                self.quarantine(handle);
                return Err(report.error().unwrap_or(IommuError::InvalidationIncomplete));
            }
        }

        for mapping in mappings.iter() {
            self.domain_mut(handle)?
                .remove_mapping(mapping.iova.0, mapping.len);
            self.stats.mappings_removed += 1;
        }
        let released_devices: Vec<Bdf, MAX_DEVICE_ASSIGNMENTS> = self
            .assignments
            .iter()
            .filter(|assignment| assignment.domain == handle)
            .map(|assignment| assignment.bdf)
            .collect();
        self.assignments
            .retain(|assignment| assignment.domain != handle);
        // A revoked device returns to the boot-time blocked domain rather
        // than becoming unassigned/passthrough. Re-attachment may take it
        // over again through the normal owned-authority path.
        if let Some(blocked) = self.blocked_domain {
            for bdf in released_devices.iter() {
                let _ = self.assign_device_raw(blocked, *bdf, DmaDomainState::Blocked, 0);
            }
        }
        {
            let domain = self.domain_mut(handle)?;
            domain.clear_attached_device();
            domain.mark_destroyed();
        }
        self.release_domain_tables(handle);
        self.stats.domains_destroyed += 1;
        crate::serial_println!(
            "[IOMMU] domain id={} gen={} destroyed ranges={}",
            handle.id().0,
            handle.generation(),
            mappings.len()
        );
        Ok(mappings.len())
    }

    #[cfg(feature = "iommu-program")]
    fn restore_all(
        &mut self,
        handle: DmaDomainHandle,
        backend: IommuBackendKind,
        root: PhysAddr,
        mappings: &[DmaMapping],
    ) -> Result<(), IommuError> {
        for mapping in mappings {
            match self.install_range(handle, backend, root, *mapping) {
                Ok(()) | Err(IommuError::MappingOverlap) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// Explicit recovery for a quarantined domain: retry the full teardown
    /// only after an external state change (device reset/removal). Without a
    /// confirmed flush the domain remains quarantined.
    #[cfg(feature = "iommu-program")]
    pub fn recover_quarantined_domain(
        &mut self,
        handle: DmaDomainHandle,
    ) -> Result<usize, IommuError> {
        self.revoke_domain_inner(handle, true)
    }

    /// Destroy an already-revoked/idle domain. Mappings require `revoke`.
    #[cfg(feature = "iommu-program")]
    pub fn destroy_domain(&mut self, handle: DmaDomainHandle) -> Result<(), IommuError> {
        let (lifecycle, mappings, hardware_active, attached) = {
            let domain = self.domain(handle)?;
            (
                domain.lifecycle,
                domain.mappings.len(),
                domain.hardware_active,
                domain.attached_device,
            )
        };
        if lifecycle == DomainLifecycle::Destroyed {
            return Ok(());
        }
        if lifecycle == DomainLifecycle::Quarantined {
            return Err(IommuError::DomainQuarantined);
        }
        if mappings != 0 {
            return Err(IommuError::DomainHasMappings);
        }
        if hardware_active || attached.is_some() {
            self.revoke_domain_inner(handle, false)?;
            return Ok(());
        }
        self.domain_mut(handle)?.mark_destroyed();
        self.release_domain_tables(handle);
        self.stats.domains_destroyed += 1;
        Ok(())
    }

    #[cfg(feature = "iommu-program")]
    pub fn verify_domain_translation(&mut self, handle: DmaDomainHandle) -> Result<(), IommuError> {
        let (root, backend, mappings) = {
            let domain = self.domain(handle)?;
            let mut mappings: Vec<DmaMapping, MAX_DMA_MAPPINGS> = Vec::new();
            for mapping in domain.mappings.iter() {
                mappings
                    .push(*mapping)
                    .map_err(|_| IommuError::CapacityFull)?;
            }
            (
                domain.second_level_root.ok_or(IommuError::DomainNotFound)?,
                domain.backend.ok_or(IommuError::UnsupportedIommu)?,
                mappings,
            )
        };
        let mask = 0x000F_FFFF_FFFF_F000u64;
        for mapping in mappings {
            for page in 0..(mapping.len / PAGE_SIZE) {
                let iova = self::bounds::page_address(mapping.iova.0, page, PAGE_SIZE)?;
                let expected = self::bounds::page_address(mapping.hpa.0, page, PAGE_SIZE)?;
                let leaf = match backend {
                    IommuBackendKind::IntelVtd => {
                        intel_vtd::read_domain_leaf(self, handle, root, iova)?
                    }
                    IommuBackendKind::AmdVi => amd_vi::read_domain_leaf(self, handle, root, iova)?,
                }
                .ok_or(IommuError::MappingNotInstalled)?;
                if leaf & mask != expected & mask {
                    return Err(IommuError::ProgramGuardFailed);
                }
                if iova == expected {
                    return Err(IommuError::ProgramGuardFailed);
                }
            }
        }
        Ok(())
    }

    fn log_backend_counts(&self) {
        let intel = self
            .units
            .iter()
            .filter(|unit| unit.backend == IommuBackendKind::IntelVtd)
            .count();
        let amd = self
            .units
            .iter()
            .filter(|unit| unit.backend == IommuBackendKind::AmdVi)
            .count();
        crate::serial_println!("[IOMMU] backend=IntelVtd units={}", intel);
        crate::serial_println!("[IOMMU] backend=AmdVi units={}", amd);
    }

    fn log_gpu_coverage(&self, pci_topology: &PciTopology) {
        for candidate in pci_topology.gpu_candidates.iter() {
            let coverage = self.coverage_for_bdf(candidate.bdf);
            crate::serial_println!(
                "[IOMMU] gpu candidate bdf={} iommu_coverage={:?}",
                candidate.bdf,
                coverage
            );
        }
    }

    fn coverage_for_bdf(&self, bdf: Bdf) -> IommuCoverage {
        let mut saw_unknown = false;
        for unit in self.units.iter() {
            match unit.covers(bdf) {
                IommuCoverage::Known => return IommuCoverage::Known,
                IommuCoverage::Unknown => saw_unknown = true,
                IommuCoverage::Missing => {}
            }
        }
        if saw_unknown {
            IommuCoverage::Unknown
        } else {
            IommuCoverage::Missing
        }
    }
}

fn map_authority_error(error: AuthorityRejection) -> IommuError {
    match error {
        AuthorityRejection::InvalidPermissions => IommuError::InvalidPermissions,
        AuthorityRejection::Lifecycle(DomainLifecycle::Revoked) => IommuError::DomainRevoked,
        AuthorityRejection::Lifecycle(DomainLifecycle::Quarantined) => {
            IommuError::DomainQuarantined
        }
        AuthorityRejection::Lifecycle(DomainLifecycle::Destroyed) => IommuError::DomainNotFound,
        AuthorityRejection::Lifecycle(_) => IommuError::DomainNotActive,
        AuthorityRejection::NotBound => IommuError::PermissionDenied,
        AuthorityRejection::Rejected(IntegrationError::RangeOverflow) => {
            IommuError::AddressOverflow
        }
        AuthorityRejection::Rejected(IntegrationError::EmptyDescriptor) => {
            IommuError::AddressOverflow
        }
        AuthorityRejection::Rejected(_) => IommuError::PermissionDenied,
    }
}

use crate::platform::broker::authority::IntegrationError;

pub fn smoke(acpi_tables: &AcpiTables, pci_topology: &PciTopology) {
    crate::serial_println!("[IOMMU] smoke start");
    let mut manager = SMOKE_MANAGER.lock();
    match manager.discover_into(acpi_tables, pci_topology) {
        Ok(()) => {
            match manager.create_blocked_domain() {
                Ok(_) => {
                    for device in pci_topology.devices.iter() {
                        if let Err(err) = manager.set_blocked_domain(device.bdf) {
                            crate::serial_println!(
                                "[IOMMU] failed to block device bdf={}: {:?}",
                                device.bdf,
                                err
                            );
                            break;
                        }
                    }
                }
                Err(err) => crate::serial_println!("[IOMMU] blocked domain failed: {:?}", err),
            }
            manager.summary_log();
            let _ = manager.flush_iotlb();
            crate::serial_println!("[IOMMU] smoke read-only complete");
        }
        Err(IommuError::UnsupportedIommu) => {
            crate::serial_println!("[IOMMU] smoke unsupported: UnsupportedIommu");
            crate::serial_println!("[IOMMU] default policy=blocked");
            crate::serial_println!("[IOMMU] smoke read-only complete");
        }
        Err(err) => {
            crate::serial_println!("[IOMMU] smoke failed: {:?}", err);
        }
    }
}

#[cfg(feature = "iommu-program")]
pub fn program(acpi_tables: &AcpiTables, pci_topology: &PciTopology) {
    let options = IommuProgramOptions {
        confirm_te: cfg!(feature = "iommu-program-confirm"),
    };
    crate::serial_println!("[IOMMU] program start confirm_te={}", options.confirm_te);
    let mut manager = SMOKE_MANAGER.lock();
    match manager.discover_into(acpi_tables, pci_topology) {
        Ok(()) => match manager.program_blocked_domains(pci_topology, options) {
            Ok(report) => {
                manager.summary_log();
                crate::serial_println!(
                    "[IOMMU] program complete dry_run={} te_enabled_units={}",
                    report.dry_run,
                    report.te_enabled_units
                );
                selftest::run_selftest(&mut manager);
            }
            Err(err) => {
                crate::serial_println!("[IOMMU] program failed closed: {:?}", err);
            }
        },
        Err(IommuError::UnsupportedIommu) => {
            crate::serial_println!("[IOMMU] program unsupported: UnsupportedIommu");
            crate::serial_println!("[IOMMU] default policy=blocked");
            crate::serial_println!("[IOMMU] program complete dry_run=true te_enabled_units=0");
        }
        Err(err) => {
            crate::serial_println!("[IOMMU] program failed closed: {:?}", err);
        }
    }
}

/// Thread-safe wrapper for mapping an IOVA range in a DMA domain.
pub fn map_domain_iova(
    domain: DmaDomainHandle,
    iova: Iova,
    hpa: Hpa,
    len: u64,
    perms: DmaPerms,
) -> Result<(), IommuError> {
    SMOKE_MANAGER.lock().map_iova(domain, iova, hpa, len, perms)
}

/// Thread-safe wrapper for unmapping an IOVA range in a DMA domain.
pub fn unmap_domain_iova(domain: DmaDomainHandle, iova: Iova, len: u64) -> Result<(), IommuError> {
    SMOKE_MANAGER.lock().unmap_iova(domain, iova, len)
}

/// Thread-safe wrapper for flushing every IOMMU unit.
pub fn flush_domain_iotlb() -> Result<(), IommuError> {
    SMOKE_MANAGER.lock().flush_iotlb()
}

/// G3 debug: read-only VT-d fault register snapshot from the first Intel unit.
#[cfg(feature = "iommu-program")]
pub fn intel_fault_snapshot() -> Option<(u32, u64, u64)> {
    let base = SMOKE_MANAGER
        .lock()
        .units
        .iter()
        .find(|u| u.backend == IommuBackendKind::IntelVtd)
        .map(|u| u.register_base)?;
    intel_vtd::read_fault_regs(base).ok()
}

/// Open an authorized GuestCandidate domain bound to `authority`.
#[cfg(feature = "iommu-program")]
pub fn open_authorized_domain(
    authority: DmaDomainAuthority<MAX_AUTHORITY_RANGES>,
) -> Result<DmaDomainHandle, IommuError> {
    SMOKE_MANAGER.lock().create_authorized_domain(authority)
}

/// Attach `bdf` and program every covering Intel unit.
#[cfg(feature = "iommu-program")]
pub fn attach_and_program_device(domain: DmaDomainHandle, bdf: Bdf) -> Result<(), IommuError> {
    SMOKE_MANAGER.lock().attach_device(domain, bdf)
}

/// Readback over every mapped page of `domain`.
#[cfg(feature = "iommu-program")]
pub fn verify_domain_translation(domain: DmaDomainHandle) -> Result<(), IommuError> {
    SMOKE_MANAGER.lock().verify_domain_translation(domain)
}

/// Revoke and release a domain (unmap -> detach -> flush -> release).
#[cfg(feature = "iommu-program")]
pub fn revoke_domain(domain: DmaDomainHandle) -> Result<usize, IommuError> {
    SMOKE_MANAGER.lock().revoke_domain(domain)
}

#[cfg(feature = "iommu-program")]
pub fn destroy_domain(domain: DmaDomainHandle) -> Result<(), IommuError> {
    SMOKE_MANAGER.lock().destroy_domain(domain)
}

#[cfg(feature = "iommu-program")]
pub fn recover_quarantined_domain(domain: DmaDomainHandle) -> Result<usize, IommuError> {
    SMOKE_MANAGER.lock().recover_quarantined_domain(domain)
}

#[cfg(feature = "iommu-program")]
pub fn domain_attached_bdf(domain: DmaDomainHandle) -> Result<Option<Bdf>, IommuError> {
    SMOKE_MANAGER.lock().attached_device(domain)
}

pub fn domain_stats() -> IommuSnapshot {
    SMOKE_MANAGER.lock().snapshot()
}

/// Snapshot of any nonzero VT-d fault state across units (FSTS or FRCD).
#[cfg(all(feature = "iommu-program", feature = "pci-program"))]
pub fn nonzero_fault_snapshot() -> Option<(u32, u64, u64)> {
    let units: heapless::Vec<u64, 4> = SMOKE_MANAGER
        .lock()
        .units
        .iter()
        .filter(|u| u.backend == IommuBackendKind::IntelVtd)
        .map(|u| u.register_base)
        .collect();
    for base in units.iter() {
        if let Ok((fsts, lo, hi)) = intel_vtd::read_fault_regs(*base) {
            if fsts != 0 || lo != 0 || hi != 0 {
                return Some((fsts, lo, hi));
            }
        }
    }
    None
}
