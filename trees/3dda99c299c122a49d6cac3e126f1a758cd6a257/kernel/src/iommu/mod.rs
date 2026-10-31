//! Read-only IOMMU discovery and default-deny DMA domain model.

pub mod amd_encoding;
pub mod amd_vi;
pub mod bounds;
pub mod domain;
pub mod fault;
pub mod intel_vtd;
#[cfg(feature = "iommu-program")]
pub mod selftest;
pub mod tables;

use heapless::Vec;
use crate::irqmutex::IrqMutex as Mutex;

use crate::acpi::AcpiTables;
use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr};
use crate::mm::pmm::PMM;
use crate::pci::device::Bdf;
use crate::pci::topology::PciTopology;

use self::bounds::BoundsError;
pub use self::domain::{
    AuthorityRejection, DmaDomain, DmaDomainId, DmaDomainState, DmaMapping, DmaPerms, Hpa, Iova,
    MAX_AUTHORITY_RANGES,
};
use self::tables::IommuUnitTables;
#[cfg(feature = "iommu-program")]
use crate::platform::broker::authority::{DmaDomainAuthority, DmaPermissions};

pub const MAX_IOMMU_UNITS: usize = 8;
pub const MAX_IOMMU_UNIT_SCOPES: usize = 32;
pub const MAX_DMA_DOMAINS: usize = 8;
pub const MAX_DEVICE_ASSIGNMENTS: usize = 64;
pub const MAX_TABLE_PAGES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IommuError {
    UnsupportedIommu,
    InvalidAcpiTable,
    OutOfMemory,
    CapacityFull,
    PermissionDenied,
    UnsupportedMapping,
    DomainNotFound,
    AddressOverflow,
    ProgramGuardFailed,
    HardwareTimeout,
    UnsafeToEnable,
}

impl From<BoundsError> for IommuError {
    fn from(err: BoundsError) -> Self {
        match err {
            BoundsError::AddressOverflow => IommuError::AddressOverflow,
            BoundsError::AllocationTooLarge => IommuError::OutOfMemory,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IommuBackendKind {
    IntelVtd,
    AmdVi,
}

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
    /// Advanced by `amd_vi::flush_domain` so successive flushes never land on
    /// the same ring slot; read only in the iommu-program path.
    pub cmd_tail: u64,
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
            return IommuCoverage::Known;
        }
        IommuCoverage::Unknown
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DeviceAssignment {
    pub bdf: Bdf,
    pub domain: DmaDomainId,
    pub state: DmaDomainState,
    pub hardware_programmed: bool,
}

#[derive(Debug)]
pub struct IommuManager {
    pub units: Vec<IommuUnit, MAX_IOMMU_UNITS>,
    pub domains: Vec<DmaDomain, MAX_DMA_DOMAINS>,
    pub assignments: Vec<DeviceAssignment, MAX_DEVICE_ASSIGNMENTS>,
    pub table_pages: Vec<PreparedTablePage, MAX_TABLE_PAGES>,
    blocked_domain: Option<DmaDomainId>,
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
        if let Some(id) = self.blocked_domain {
            return Ok(id);
        }

        let id = DmaDomainId(self.domains.len() as u16);
        let root = self.allocate_domain_root(DmaDomainState::Blocked)?;
        let domain = DmaDomain::new(id, DmaDomainState::Blocked, Some(root));
        self.domains
            .push(domain)
            .map_err(|_| IommuError::CapacityFull)?;
        self.blocked_domain = Some(id);
        crate::serial_println!(
            "[IOMMU] domain id={} state=Blocked root={:#x}",
            id.0,
            root.as_u64()
        );
        Ok(id)
    }

    pub fn set_blocked_domain(&mut self, bdf: Bdf) -> Result<(), IommuError> {
        let domain = self.create_blocked_domain()?;
        self.assign_device(domain, bdf, DmaDomainState::Blocked)
    }

    pub fn attach_device(&mut self, domain: DmaDomainId, bdf: Bdf) -> Result<(), IommuError> {
        let state = self.domain(domain)?.state;
        self.assign_device(domain, bdf, state)
    }

    /// Dry-run `map_iova`: identical to Phase 2 (never programs hardware).
    #[cfg(not(feature = "iommu-program"))]
    pub fn map_iova(
        &mut self,
        domain: DmaDomainId,
        iova: Iova,
        hpa: Hpa,
        len: u64,
        _perms: DmaPerms,
    ) -> Result<(), IommuError> {
        let domain_ref = self.domain(domain)?;
        self::bounds::validate_map_range(iova.0, hpa.0, len, PAGE_SIZE)?;

        match domain_ref.state {
            DmaDomainState::Blocked => Err(IommuError::PermissionDenied),
            DmaDomainState::ReadOnlyProbe | DmaDomainState::GuestCandidate => {
                Err(IommuError::UnsupportedMapping)
            }
        }
    }

    /// Dry-run `unmap_iova`: identical to Phase 2 (never programs hardware).
    #[cfg(not(feature = "iommu-program"))]
    pub fn unmap_iova(
        &mut self,
        domain: DmaDomainId,
        iova: Iova,
        len: u64,
    ) -> Result<(), IommuError> {
        let _ = self.domain(domain)?;
        self::bounds::validate_unmap_range(iova.0, len, PAGE_SIZE)?;
        Err(IommuError::UnsupportedMapping)
    }

    /// Authority-enforced `map_iova` (Objective 5): a `GuestCandidate` domain
    /// may map only when a bound authority authorizes the exact range +
    /// permissions, checked BEFORE any hardware side effect.
    #[cfg(feature = "iommu-program")]
    pub fn map_iova(
        &mut self,
        domain: DmaDomainId,
        iova: Iova,
        hpa: Hpa,
        len: u64,
        perms: DmaPerms,
    ) -> Result<(), IommuError> {
        self::bounds::validate_map_range(iova.0, hpa.0, len, PAGE_SIZE)?;

        // State gate (fail-closed). Blocked/ReadOnlyProbe reject exactly as
        // dry-run; only GuestCandidate may proceed to the authority gate.
        match self.domain(domain)?.state {
            DmaDomainState::Blocked => return Err(IommuError::PermissionDenied),
            DmaDomainState::ReadOnlyProbe => return Err(IommuError::UnsupportedMapping),
            DmaDomainState::GuestCandidate => {}
        }

        // Authority gate: deterministic rejection without a bound, matching
        // authority (range + permissions), before any MMIO/hardware effect.
        let permissions = DmaPermissions {
            read: perms.read,
            write: perms.write,
        };
        match self
            .domain(domain)?
            .authorize_mapping(iova.0, len, permissions)
        {
            Ok(_kind) => {}
            Err(AuthorityRejection::NotBound) => return Err(IommuError::PermissionDenied),
            Err(AuthorityRejection::Rejected(_)) => return Err(IommuError::PermissionDenied),
        }

        // Program the second-level tables (Intel VT-d; AMD-Vi in Step 8).
        let root = {
            let domain = self.domain(domain)?;
            domain.second_level_root.ok_or(IommuError::DomainNotFound)?
        };
        let has_intel = self
            .units
            .iter()
            .any(|unit| unit.backend == IommuBackendKind::IntelVtd);
        let has_amd = self
            .units
            .iter()
            .any(|unit| unit.backend == IommuBackendKind::AmdVi);
        if has_intel {
            intel_vtd::map_domain_range(self, root, iova, hpa, len, perms)?;
            core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
            intel_vtd::flush_domain(self)?;
        } else if has_amd {
            amd_vi::map_domain_range(self, root, iova, hpa, len, perms)?;
            amd_vi::flush_domain(self)?;
        }

        // Record the mapping in-memory (bounded).
        let domain = self.domain_mut(domain)?;
        domain
            .mappings
            .push(DmaMapping {
                iova,
                hpa,
                len,
                perms,
            })
            .map_err(|_| IommuError::CapacityFull)?;
        Ok(())
    }

    /// Authority-enforced `unmap_iova` (Objective 5).
    #[cfg(feature = "iommu-program")]
    pub fn unmap_iova(
        &mut self,
        domain: DmaDomainId,
        iova: Iova,
        len: u64,
    ) -> Result<(), IommuError> {
        self::bounds::validate_unmap_range(iova.0, len, PAGE_SIZE)?;
        match self.domain(domain)?.state {
            DmaDomainState::Blocked => return Err(IommuError::PermissionDenied),
            DmaDomainState::ReadOnlyProbe => return Err(IommuError::UnsupportedMapping),
            DmaDomainState::GuestCandidate => {}
        }
        // Unmapping also requires the bound authority (fail-closed).
        if self.domain(domain)?.authority.is_none() {
            return Err(IommuError::PermissionDenied);
        }
        // Clear the second-level tables (Intel VT-d; AMD-Vi in Step 8).
        let root = {
            let domain = self.domain(domain)?;
            domain.second_level_root.ok_or(IommuError::DomainNotFound)?
        };
        let has_intel = self
            .units
            .iter()
            .any(|unit| unit.backend == IommuBackendKind::IntelVtd);
        let has_amd = self
            .units
            .iter()
            .any(|unit| unit.backend == IommuBackendKind::AmdVi);
        if has_intel {
            intel_vtd::unmap_domain_range(self, root, iova, len)?;
            intel_vtd::flush_domain(self)?;
        } else if has_amd {
            amd_vi::unmap_domain_range(self, root, iova, len)?;
            amd_vi::flush_domain(self)?;
        }

        // Remove the in-memory record when present.
        let domain = self.domain_mut(domain)?;
        if let Some(index) = domain
            .mappings
            .iter()
            .position(|mapping| mapping.iova == iova && mapping.len == len)
        {
            domain.mappings.remove(index);
        }
        Ok(())
    }

    /// Bind a broker-issued authority to an existing domain.
    #[cfg(feature = "iommu-program")]
    pub fn bind_domain_authority(
        &mut self,
        domain: DmaDomainId,
        authority: DmaDomainAuthority<MAX_AUTHORITY_RANGES>,
    ) -> Result<(), IommuError> {
        self.domain_mut(domain)?.bind_authority(authority);
        Ok(())
    }

    /// Dry-run `flush_iotlb`: identical to Phase 2 (no hardware command).
    #[cfg(not(feature = "iommu-program"))]
    pub fn flush_iotlb(&self) -> Result<(), IommuError> {
        crate::serial_println!("[IOMMU] flush_iotlb stub: no hardware invalidation command issued");
        Ok(())
    }

    /// Real `flush_iotlb`: issue IOTLB + context-cache invalidation across
    /// every unit (Intel VT-d in Step 7; AMD-Vi in Step 8).
    #[cfg(feature = "iommu-program")]
    pub fn flush_iotlb(&mut self) -> Result<(), IommuError> {
        crate::serial_println!("[IOMMU] flush_iotlb: issuing hardware invalidation");
        intel_vtd::flush_domain(self)?;
        amd_vi::flush_domain(self)?;
        Ok(())
    }

    /// Create a `GuestCandidate` domain bound to a broker-issued authority.
    #[cfg(feature = "iommu-program")]
    pub fn create_authorized_domain(
        &mut self,
        authority: DmaDomainAuthority<MAX_AUTHORITY_RANGES>,
    ) -> Result<DmaDomainId, IommuError> {
        let id = DmaDomainId(self.domains.len() as u16);
        let root = self.allocate_domain_root(DmaDomainState::GuestCandidate)?;
        let mut domain = DmaDomain::new(id, DmaDomainState::GuestCandidate, Some(root));
        domain.bind_authority(authority);
        self.domains
            .push(domain)
            .map_err(|_| IommuError::CapacityFull)?;
        crate::serial_println!(
            "[IOMMU] authorized guest-candidate domain id={} root={:#x}",
            id.0,
            root.as_u64()
        );
        Ok(id)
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
        crate::serial_println!(
            "[IOMMU] summary units={} domains={} assignments={} table_pages={}",
            self.units.len(),
            self.domains.len(),
            self.assignments.len(),
            self.table_pages.len()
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

    /// Allocate `2^order` CONTIGUOUS zeroed pages (the buddy PMM guarantees
    /// contiguity for order > 0). Used for the AMD-Vi device table, which
    /// needs 2 pages (256 entries) to cover every q35 device ID.
    ///
    /// LANE-09 r2: every post-grant failure frees the block and reverts
    /// the tracker rows it already pushed — the pre-r2 body leaked the
    /// granted PMM block on the alignment/overflow arms and left a
    /// half-tracked block behind on `CapacityFull`.
    pub(crate) fn allocate_table_block(
        &mut self,
        kind: IommuTableKind,
        order: usize,
    ) -> Result<PhysAddr, IommuError> {
        let bytes = self::bounds::allocate_table_byte_count(order, PAGE_SIZE)?;
        let pages = bytes / PAGE_SIZE as usize;
        // Preflight the tracker BEFORE touching the PMM: the whole block
        // must fit or nothing is attempted — a mid-loop `CapacityFull`
        // would otherwise strand a half-tracked block.
        if self.table_pages.capacity() - self.table_pages.len() < pages {
            return Err(IommuError::CapacityFull);
        }
        let tracker_base = self.table_pages.len();
        let phys = {
            let mut pmm = PMM.lock();
            // LANE-09 r2: under one PMM hold this check is EXACT —
            // `allocate(order)` can only fail when no free block of
            // order >= `order` exists, i.e. `largest_free_order() <
            // order`. Refuse early with the ceiling logged so a
            // fragmented pool (largest < order at high free_frames) is
            // distinguishable from a drained one; the `ok_or` arm stays
            // as the unreachable-in-principle backstop.
            match pmm.largest_free_order() {
                Some(largest) if largest >= order => {}
                largest => {
                    crate::serial_println!(
                        "[IOMMU] table kind={:?} order={} refused: largest-free-order={:?} free-frames={}",
                        kind,
                        order,
                        largest,
                        pmm.free_frames()
                    );
                    return Err(IommuError::OutOfMemory);
                }
            }
            pmm.allocate(order).ok_or(IommuError::OutOfMemory)?
        };
        if !phys.is_aligned() {
            let _ = PMM.lock().free(phys, order);
            return Err(IommuError::AddressOverflow);
        }
        // One overflow check covers the whole block: every per-page
        // address below it stays in range.
        if phys
            .as_u64()
            .checked_add(bytes.saturating_sub(PAGE_SIZE as usize) as u64)
            .is_none()
        {
            let _ = PMM.lock().free(phys, order);
            return Err(IommuError::AddressOverflow);
        }
        unsafe {
            let ptr = (phys.as_u64() + DIRECT_MAP_OFFSET) as *mut u8;
            core::ptr::write_bytes(ptr, 0, bytes);
        }
        for offset in 0..pages {
            let page = PhysAddr::new(phys.as_u64() + offset as u64 * PAGE_SIZE);
            if self
                .table_pages
                .push(PreparedTablePage { phys: page, kind })
                .is_err()
            {
                // Unreachable after the capacity preflight — kept as a
                // rollback path, not a silent half-tracked state: drop
                // the rows pushed for this block and return the block.
                while self.table_pages.len() > tracker_base {
                    self.table_pages.pop();
                }
                let _ = PMM.lock().free(phys, order);
                return Err(IommuError::CapacityFull);
            }
        }
        Ok(phys)
    }

    pub const fn new() -> Self {
        Self {
            units: Vec::new(),
            domains: Vec::new(),
            assignments: Vec::new(),
            table_pages: Vec::new(),
            blocked_domain: None,
        }
    }

    fn reset(&mut self) {
        self.units.clear();
        self.domains.clear();
        self.assignments.clear();
        self.table_pages.clear();
        self.blocked_domain = None;
    }

    fn allocate_domain_root(&mut self, state: DmaDomainState) -> Result<PhysAddr, IommuError> {
        let has_intel = self
            .units
            .iter()
            .any(|unit| unit.backend == IommuBackendKind::IntelVtd);
        let has_amd = self
            .units
            .iter()
            .any(|unit| unit.backend == IommuBackendKind::AmdVi);

        let kind = match (state, has_intel, has_amd) {
            (_, true, _) => IommuTableKind::IntelSecondLevelRoot,
            (_, false, true) => IommuTableKind::AmdPageTableRoot,
            _ => return Err(IommuError::UnsupportedIommu),
        };
        self.allocate_table_page(kind)
    }

    fn assign_device(
        &mut self,
        domain: DmaDomainId,
        bdf: Bdf,
        state: DmaDomainState,
    ) -> Result<(), IommuError> {
        let _ = self.domain(domain)?;
        for assignment in self.assignments.iter_mut() {
            if assignment.bdf == bdf {
                assignment.domain = domain;
                assignment.state = state;
                assignment.hardware_programmed = false;
                return Ok(());
            }
        }

        self.assignments
            .push(DeviceAssignment {
                bdf,
                domain,
                state,
                hardware_programmed: false,
            })
            .map_err(|_| IommuError::CapacityFull)?;
        crate::serial_println!(
            "[IOMMU] device bdf={} domain={} state={:?} programmed=false",
            bdf,
            domain.0,
            state
        );
        Ok(())
    }

    fn domain(&self, id: DmaDomainId) -> Result<&DmaDomain, IommuError> {
        self.domains
            .iter()
            .find(|domain| domain.id == id)
            .ok_or(IommuError::DomainNotFound)
    }

    #[cfg(feature = "iommu-program")]
    fn domain_mut(&mut self, id: DmaDomainId) -> Result<&mut DmaDomain, IommuError> {
        self.domains
            .iter_mut()
            .find(|domain| domain.id == id)
            .ok_or(IommuError::DomainNotFound)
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

/// Step 9 PREP bounded self-test, post-attach site (lane-08 follow-up).
///
/// The test used to run inside `program()` — before
/// `virtio::boot_selftest::run_boot_test` had attached the virtio-blk
/// device and (through `program_device_context`) enabled translation on
/// the covering unit. Under the default dry-run blocked-domain policy no
/// unit could ever have TE live at that point, so the gate always
/// reported `SKIP reason=translation-not-enabled` even though the attach
/// path enabled hardware translation moments later.
///
/// The boot hook now calls this AFTER the virtio attach has had its
/// chance to program the real device context (pci-program builds) — or
/// directly after `program()` on iommu-program builds without a device
/// attach. Fail-closed is unchanged: if discovery/programming/attach all
/// failed or no unit reached TE, the self-test still emits its honest
/// `SKIP reason=translation-not-enabled` pair rather than nothing.
#[cfg(feature = "iommu-program")]
pub fn run_selftest() {
    let mut manager = SMOKE_MANAGER.lock();
    selftest::run_selftest(&mut manager);
}

fn is_page_aligned(value: u64) -> bool {
    value & (PAGE_SIZE - 1) == 0
}

/// Thread-safe wrapper for mapping an IOVA range in a DMA domain.
pub fn map_domain_iova(
    domain: DmaDomainId,
    iova: Iova,
    hpa: Hpa,
    len: u64,
    perms: DmaPerms,
) -> Result<(), IommuError> {
    SMOKE_MANAGER.lock().map_iova(domain, iova, hpa, len, perms)
}

/// Thread-safe wrapper for unmapping an IOVA range in a DMA domain.
pub fn unmap_domain_iova(domain: DmaDomainId, iova: Iova, len: u64) -> Result<(), IommuError> {
    SMOKE_MANAGER.lock().unmap_iova(domain, iova, len)
}

/// Thread-safe wrapper for flushing IOMMU IOTLB cache.
pub fn flush_domain_iotlb() -> Result<(), IommuError> {
    SMOKE_MANAGER.lock().flush_iotlb()
}

/// G3 debug: read-only VT-d fault register snapshot (FSTS, FRCD lo/hi) from
/// the first Intel unit, for the bounded ISR-poll diagnostics.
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

// ── G3 (Phase 4) runtime helpers ────────────────────────────────────────────

/// Top-level open of an authorized GuestCandidate domain bound to `authority`
/// (thread-safe wrapper over SMOKE_MANAGER).
#[cfg(feature = "iommu-program")]
pub fn open_authorized_domain(
    authority: DmaDomainAuthority<MAX_AUTHORITY_RANGES>,
) -> Result<DmaDomainId, IommuError> {
    SMOKE_MANAGER.lock().create_authorized_domain(authority)
}

/// Attach `bdf` to `domain` and program the real Root→Context routing so the
/// device's DMA requests are translated through the authorized domain's
/// second-level tables. Replaces the Phase-3 memory-only assignment.
#[cfg(feature = "iommu-program")]
pub fn attach_and_program_device(
    domain: DmaDomainId,
    bdf: crate::pci::device::Bdf,
) -> Result<(), IommuError> {
    let mut manager = SMOKE_MANAGER.lock();
    let second_level_root = {
        let d = manager.domain(domain)?;
        d.second_level_root.ok_or(IommuError::DomainNotFound)?
    };
    manager.attach_device(domain, bdf)?;
    // Prefer the Intel backend when present (q35 + intel-iommu); AMD-Vi falls
    // back to the same call once its per-device context writer lands.
    if manager
        .units
        .iter()
        .any(|u| u.backend == IommuBackendKind::IntelVtd)
    {
        intel_vtd::program_device_context(&mut manager, domain, bdf, second_level_root)
    } else {
        Ok(())
    }
}

/// Detach re-point (F-16): route `bdf` back to a BLOCKED context on every
/// unit that claims its segment — Intel clears the context-table entry and
/// globally invalidates context-cache + IOTLB; AMD-Vi writes the blocked
/// DTE and submits INVALIDATE_DEVTAB_ENTRY + INVALIDATE_IOMMU_PAGES +
/// COMPLETION_WAIT through the command ring. Both directions are proven
/// before Ok: RAM-table write ordered by a SeqCst fence, then the backend
/// flush, then (on TE-enabled units) a hardware-observed completion.
///
/// Fail-closed edges:
///   - no covering unit  => UnsupportedIommu (the caller must NOT retire
///     its attachment record — nothing proved the re-point);
///   - device id outside the prepared AMD table or a missing table block
///     => ProgramGuardFailed;
///   - a completion poll that times out => HardwareTimeout;
///   - a unit that never enabled translation => RAM re-point only, no
///     flush needed (IommuEn=0 ⇒ no DTE/context/IOTLB state could have
///     been cached — skipping is exact, not a shortcut).
///
/// Bookkeeping: any `assignments` record for `bdf` is re-marked
/// `state=Blocked, hardware_programmed=true` and bound to the blocked
/// domain when one exists.
#[cfg(feature = "iommu-program")]
#[allow(dead_code)] // sole caller is cap::space's detach path, cfg(test)-gated until A-18-c
pub fn detach_repoint_device(bdf: crate::pci::device::Bdf) -> Result<(), IommuError> {
    let mut manager = SMOKE_MANAGER.lock();
    // R0.6 §6.6 domain-scoped flush: the AMD INVALIDATE_IOMMU_PAGES must
    // name the DomainID the device's cached translations were tagged
    // with — the domain recorded in `assignments` BEFORE the re-mark
    // below rewrites it to the blocked domain. `None` (no record —
    // the device never came through `attach_device`) falls back to
    // DID=0, which cannot miss a translation the QEMU model cached.
    let detached_did = manager
        .assignments
        .iter()
        .find(|assignment| assignment.bdf == bdf)
        .map(|assignment| assignment.domain.0);
    let mut repointed = false;
    for index in 0..manager.units.len() {
        let (backend, in_scope) = {
            let unit = &manager.units[index];
            (
                unit.backend,
                unit.segment == bdf.segment || unit.include_all,
            )
        };
        if !in_scope {
            continue;
        }
        match backend {
            IommuBackendKind::IntelVtd => {
                intel_vtd::deprogram_device_context(&mut manager, index, bdf)?;
            }
            IommuBackendKind::AmdVi => {
                amd_vi::detach_device_dte(&mut manager, index, bdf, detached_did)?;
            }
        }
        repointed = true;
    }
    if !repointed {
        return Err(IommuError::UnsupportedIommu);
    }
    let blocked_domain = manager.blocked_domain;
    for assignment in manager.assignments.iter_mut() {
        if assignment.bdf == bdf {
            if let Some(blocked) = blocked_domain {
                assignment.domain = blocked;
            }
            assignment.state = DmaDomainState::Blocked;
            assignment.hardware_programmed = true;
            crate::serial_println!(
                "[IOMMU] device bdf={} detached state=Blocked programmed=true",
                bdf
            );
        }
    }
    Ok(())
}

/// Verb 68 (`SYS_DMA_DOMAIN_INVALIDATE`, F-19): domain-scoped IOTLB
/// invalidation through the real backend ops — the §6.6 domain-scoped
/// flush as a first-class verb instead of the global-flush approximation.
///
/// Gate order (fail-closed, matching `map_iova`): the domain must exist,
/// be `GuestCandidate`, and hold a bound authority — before ANY unit is
/// touched. No covering units at all => `UnsupportedIommu`. A unit with
/// translation never enabled is skipped exactly (nothing could be
/// cached — same doctrine as `detach_repoint_device`).
///
/// Scope selection: `whole_domain` is true when the caller's range
/// covers the domain's recorded mapping extent (or none is recorded —
/// stale DID-tagged entries outlive dropped records) and when the range
/// exceeds `MAX_RANGED_PAGES` — AMD's S=0 form is single-page, so a
/// large range degrades to the all-pages form. Over-invalidation is
/// always the safe direction; never under.
#[cfg(feature = "iommu-program")]
pub fn invalidate_domain_iotlb(domain: DmaDomainId, iova: u64, len: u64) -> Result<(), IommuError> {
    const MAX_RANGED_PAGES: u64 = 64;
    let mut manager = SMOKE_MANAGER.lock();
    let extent = {
        let d = manager.domain(domain)?;
        if d.state != DmaDomainState::GuestCandidate || d.authority.is_none() {
            return Err(IommuError::PermissionDenied);
        }
        let mut lo = u64::MAX;
        let mut hi = 0u64;
        for m in d.mappings.iter() {
            lo = lo.min(m.iova.0);
            hi = hi.max(m.iova.0 + m.len);
        }
        if lo <= hi {
            Some((lo, hi))
        } else {
            None
        }
    };
    if manager.units.is_empty() {
        return Err(IommuError::UnsupportedIommu);
    }
    let covers_extent = match extent {
        None => true,
        Some((lo, hi)) => iova <= lo && iova + len >= hi,
    };
    let whole_domain = covers_extent || len / PAGE_SIZE > MAX_RANGED_PAGES;
    let did = domain.0;
    // Intel iterates its TE-enabled units internally (domain-selective
    // IOTLB_IVT with the DID field + ECAP drain bits); AMD submits the
    // S=1/S=0 INVALIDATE_IOMMU_PAGES per unit through the command ring.
    if manager
        .units
        .iter()
        .any(|u| u.backend == IommuBackendKind::IntelVtd)
    {
        intel_vtd::flush_domain_id(&manager, did)?;
    }
    for index in 0..manager.units.len() {
        if manager.units[index].backend == IommuBackendKind::AmdVi {
            amd_vi::invalidate_domain_pages(&mut manager, index, did, iova, len, whole_domain)?;
        }
    }
    Ok(())
}

/// Verb 69 (`SYS_DMA_DEVICE_QUIESCE`): drain pending IOMMU fault/event
/// records for `bdf` on every covering unit — Intel reads and
/// write-clears its FRCD surface, AMD walks the event log head→tail.
/// Returns `(drained, matched)` totals where `matched` counts records
/// naming the device itself (its requester id / AMD devid). TE-disabled
/// units contribute a vacuous proof (an unarmed log records nothing).
/// `UnsupportedIommu` when no unit covers the device — a quiesce that
/// cannot inspect any event surface is unproven.
#[cfg(feature = "iommu-program")]
pub fn drain_device_fault_events(bdf: Bdf) -> Result<(u32, u32), IommuError> {
    let mut manager = SMOKE_MANAGER.lock();
    let mut covered = false;
    let mut drained_total = 0u32;
    let mut matched_total = 0u32;
    for index in 0..manager.units.len() {
        let (backend, in_scope) = {
            let unit = &manager.units[index];
            (
                unit.backend,
                unit.segment == bdf.segment || unit.include_all,
            )
        };
        if !in_scope {
            continue;
        }
        covered = true;
        match backend {
            IommuBackendKind::IntelVtd => {
                let (base, enabled) = {
                    let unit = &manager.units[index];
                    (unit.register_base, unit.translation_enabled)
                };
                if !enabled {
                    continue;
                }
                // VT-d requester-id form: bus<<8 | dev<<3 | fn.
                let sid =
                    ((bdf.bus as u16) << 8) | ((bdf.device as u16) << 3) | (bdf.function as u16);
                let (drained, matched) = intel_vtd::drain_fault_records(base, index, Some(sid))?;
                drained_total += drained;
                matched_total += matched;
            }
            IommuBackendKind::AmdVi => {
                let devid = amd_encoding::devtable_index(bdf.bus, bdf.device, bdf.function);
                let (drained, matched) = amd_vi::drain_event_log(&mut manager, index, devid)?;
                drained_total += drained;
                matched_total += matched;
            }
        }
    }
    if !covered {
        return Err(IommuError::UnsupportedIommu);
    }
    Ok((drained_total, matched_total))
}

/// Phase-3-style readback over every mapped page of `domain`: leaf PTE must be
/// present, address-match the recorded HPA, and differ from the IOVA
/// (IOVA != HPA is itself an enforced property of this contract).
#[cfg(feature = "iommu-program")]
pub fn verify_domain_translation(domain: DmaDomainId) -> Result<(), IommuError> {
    let has_intel = SMOKE_MANAGER
        .lock()
        .units
        .iter()
        .any(|u| u.backend == IommuBackendKind::IntelVtd);
    let walk = |root: PhysAddr, iova: u64| -> Result<u64, IommuError> {
        if has_intel {
            intel_vtd::read_leaf_pte(root, iova)
        } else {
            amd_vi::read_leaf_pte(root, iova)
        }
    };
    let mut manager = SMOKE_MANAGER.lock();
    let root = manager
        .domain(domain)?
        .second_level_root
        .ok_or(IommuError::DomainNotFound)?;
    let mappings: heapless::Vec<(u64, u64, u64), 8> = manager
        .domain(domain)?
        .mappings
        .iter()
        .map(|m| (m.iova.0, m.hpa.0, m.len))
        .collect();
    for (iova_base, hpa_base, len) in mappings.iter() {
        let pages = len / PAGE_SIZE;
        for page in 0..pages {
            let iova_page = self::bounds::page_address(*iova_base, page, PAGE_SIZE)?;
            let expect = self::bounds::page_address(*hpa_base, page, PAGE_SIZE)?;
            let leaf = walk(root, iova_page)?;
            if leaf & 1 == 0 {
                crate::serial_println!("[IOMMU] readback absent iova={:#x}", iova_page);
                return Err(IommuError::ProgramGuardFailed);
            }
            if leaf & 0x000F_FFFF_FFFF_F000 != expect & 0x000F_FFFF_FFFF_F000 {
                crate::serial_println!(
                    "[IOMMU] readback mismatch iova={:#x} pte={:#x}",
                    iova_page,
                    leaf
                );
                return Err(IommuError::ProgramGuardFailed);
            }
            if iova_page == expect {
                crate::serial_println!("[IOMMU] readback iova==hpa iova={:#x}", iova_page);
                return Err(IommuError::ProgramGuardFailed);
            }
        }
    }
    Ok(())
}

/// Broker-mediated revocation half: unmap EVERY mapping recorded on `domain`
/// (each unmap invalidates), final flush, then prove every former leaf is
/// not-present. Returns the number of ranges unmapped. The caller must NOT
/// mark anything revoked before this returns Ok.
#[cfg(feature = "iommu-program")]
pub fn revoke_domain_mappings(domain: DmaDomainId) -> Result<usize, IommuError> {
    let has_intel = SMOKE_MANAGER
        .lock()
        .units
        .iter()
        .any(|u| u.backend == IommuBackendKind::IntelVtd);
    let walk = |root: PhysAddr, iova: u64| -> Result<u64, IommuError> {
        if has_intel {
            intel_vtd::read_leaf_pte(root, iova)
        } else {
            amd_vi::read_leaf_pte(root, iova)
        }
    };

    let snapshot: heapless::Vec<(u64, u64), 8> = {
        let manager = SMOKE_MANAGER.lock();
        manager
            .domain(domain)?
            .mappings
            .iter()
            .map(|m| (m.iova.0, m.len))
            .collect()
    };
    if snapshot.is_empty() {
        return Err(IommuError::DomainNotFound);
    }
    for &(iova, len) in snapshot.iter() {
        let mut manager = SMOKE_MANAGER.lock();
        manager.unmap_iova(domain, Iova(iova), len)?;
        manager.flush_iotlb()?;
    }

    // Post-unmap fail-closed proof: no former leaf may still be present.
    let root = SMOKE_MANAGER
        .lock()
        .domain(domain)?
        .second_level_root
        .ok_or(IommuError::DomainNotFound)?;
    for &(iova, len) in snapshot.iter() {
        for page in 0..(len / PAGE_SIZE) {
            let iova_page = self::bounds::page_address(iova, page, PAGE_SIZE)?;
            if walk(root, iova_page)? & 1 != 0 {
                crate::serial_println!("[IOMMU] revoke leak iova={:#x}", iova_page);
                return Err(IommuError::ProgramGuardFailed);
            }
        }
    }
    Ok(snapshot.len())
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
