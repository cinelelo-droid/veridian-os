//! Read-only IOMMU discovery and default-deny DMA domain model.

pub mod amd_vi;
pub mod domain;
pub mod fault;
pub mod intel_vtd;
pub mod tables;

use heapless::Vec;
use spin::Mutex;

use crate::acpi::AcpiTables;
use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr};
use crate::mm::pmm::PMM;
use crate::pci::device::Bdf;
use crate::pci::topology::PciTopology;

pub use self::domain::{DmaDomain, DmaDomainId, DmaDomainState, DmaPerms, Hpa, Iova};
use self::tables::IommuUnitTables;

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
                let dmar = crate::acpi::dmar::parse(desc)
                    .map_err(|_| IommuError::InvalidAcpiTable)?;
                intel_vtd::discover_units(&dmar, self)?;
            }
            None => crate::serial_println!("[IOMMU] DMAR missing"),
        }

        match acpi_tables.ivrs {
            Some(desc) => {
                ivrs_present = true;
                crate::serial_println!("[IOMMU] IVRS found phys={:#x}", desc.phys);
                let ivrs = crate::acpi::ivrs::parse(desc)
                    .map_err(|_| IommuError::InvalidAcpiTable)?;
                amd_vi::discover_units(&ivrs, self)?;
            }
            None => crate::serial_println!("[IOMMU] IVRS missing"),
        }

        if dmar_present && ivrs_present {
            crate::serial_println!("[IOMMU] both DMAR and IVRS were reported; treating units independently");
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

    pub fn map_iova(
        &mut self,
        domain: DmaDomainId,
        iova: Iova,
        hpa: Hpa,
        len: u64,
        _perms: DmaPerms,
    ) -> Result<(), IommuError> {
        let domain_ref = self.domain(domain)?;
        if !is_page_aligned(iova.0) || !is_page_aligned(hpa.0) || len == 0 || !is_page_aligned(len)
        {
            return Err(IommuError::AddressOverflow);
        }
        let _end = hpa
            .0
            .checked_add(len)
            .ok_or(IommuError::AddressOverflow)?;

        match domain_ref.state {
            DmaDomainState::Blocked => Err(IommuError::PermissionDenied),
            DmaDomainState::ReadOnlyProbe | DmaDomainState::GuestCandidate => {
                Err(IommuError::UnsupportedMapping)
            }
        }
    }

    pub fn unmap_iova(
        &mut self,
        domain: DmaDomainId,
        iova: Iova,
        len: u64,
    ) -> Result<(), IommuError> {
        let _ = self.domain(domain)?;
        if !is_page_aligned(iova.0) || len == 0 || !is_page_aligned(len) {
            return Err(IommuError::AddressOverflow);
        }
        Err(IommuError::UnsupportedMapping)
    }

    pub fn flush_iotlb(&self) -> Result<(), IommuError> {
        crate::serial_println!(
            "[IOMMU] flush_iotlb stub: no hardware invalidation command issued"
        );
        Ok(())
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

    pub(crate) fn allocate_table_page(
        &mut self,
        kind: IommuTableKind,
    ) -> Result<PhysAddr, IommuError> {
        let phys = {
            let mut pmm = PMM.lock();
            pmm.allocate(0).ok_or(IommuError::OutOfMemory)?
        };
        if !phys.is_aligned() {
            return Err(IommuError::AddressOverflow);
        }
        unsafe {
            let ptr = (phys.as_u64() + DIRECT_MAP_OFFSET) as *mut u8;
            core::ptr::write_bytes(ptr, 0, PAGE_SIZE as usize);
        }
        self.table_pages
            .push(PreparedTablePage { phys, kind })
            .map_err(|_| IommuError::CapacityFull)?;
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
    crate::serial_println!(
        "[IOMMU] program start confirm_te={}",
        options.confirm_te
    );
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

fn is_page_aligned(value: u64) -> bool {
    value & (PAGE_SIZE - 1) == 0
}
