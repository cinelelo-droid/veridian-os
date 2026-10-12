//! Read-only IOMMU discovery and default-deny DMA domain model.

pub mod amd_encoding;
pub mod amd_vi;
pub mod bounds;
pub mod domain;
pub mod fault;
pub mod intel_caps;
pub mod intel_encoding;
pub mod intel_invscope;
pub mod intel_ir;
pub mod intel_vtd;
#[cfg(feature = "iommu-program")]
pub mod selftest;
pub mod scope;
pub mod tables;

use heapless::Vec;
use spin::Mutex;

use crate::acpi::AcpiTables;
use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr};
use crate::mm::pmm::PMM;
use crate::pci::device::Bdf;
use crate::pci::topology::PciTopology;

use self::bounds::BoundsError;
use self::intel_caps::VtdUnitCaps;
use crate::platform::device_tree::IommuIrState;
use self::scope::UnitScope;
#[cfg(any(feature = "iommu-program", test))]
use self::scope::{CoveringResolution, resolve_device_backend};
pub use self::domain::{
    AuthorityRejection, DmaDomain, DmaDomainId, DmaDomainState, DmaMapping, DmaPerms, FlMapping,
    Gpa, Gva, Hpa, Iova, MAX_AUTHORITY_RANGES, MAX_DMA_FL_MAPPINGS,
};
use self::tables::IommuUnitTables;
// w9-iommu-nested-shadow: `map_fl`'s authority gate runs under
// cfg(test) too, so the perms type widens to match.
#[cfg(any(feature = "iommu-program", test))]
use crate::platform::broker::authority::DmaPermissions;
#[cfg(any(feature = "iommu-program", test))]
use crate::platform::broker::authority::DmaDomainAuthority;
#[cfg(feature = "iommu-program")]
use crate::platform::broker::authority::{DmaBufferKind, IntegrationError};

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
    /// Two same-rank scope claims, or a domain whose devices resolve to
    /// different backends — ambiguous authority, fail closed (GAP-25-7).
    ConflictingIommuCoverage,
    /// The IOVA range overlaps a mapping the domain already recorded —
    /// a re-map is refused; unmap first (F-IOMMU-1-4, audit-iommu-1).
    AlreadyMapped,
    /// A map leg unwound but residue may still translate — the
    /// in-memory record was retained when a slot existed so the ledger
    /// still names the range and the drain path can retire it.
    /// Callers MUST NOT release frame retention on this error
    /// (F-DMA-1, audit-dma-1).
    TranslationResidue,
}

impl From<BoundsError> for IommuError {
    fn from(err: BoundsError) -> Self {
        match err {
            BoundsError::AddressOverflow => IommuError::AddressOverflow,
            BoundsError::AllocationTooLarge => IommuError::OutOfMemory,
        }
    }
}

// Backend kind + per-device coverage live in `scope` (Phase 25.4):
// the resolution rules are host-pinned there; these re-exports keep the
// `iommu::IommuBackendKind` / `iommu::IommuCoverage` paths stable.
pub use self::scope::IommuBackendKind;
#[cfg(all(test, not(feature = "iommu-program")))]
pub use self::scope::IommuCoverage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IommuTableKind {
    IntelRootTable,
    IntelContextTable,
    IntelIrTable,
    /// Queued-invalidation descriptor ring (§6.5.2) — one 4 KiB page.
    IntelInvQueue,
    /// Wait-descriptor status-write page for the invalidation queue.
    IntelInvStatus,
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
    /// F-DMA-5 (audit-dma): the parent table slot this page is linked
    /// through — stamped by the minting walk (intel `slpt_leaf`)
    /// immediately after `allocate_table_page` returns; `null` for
    /// pages linked by a path that does not stamp (domain roots,
    /// context tables, or a record written before this field
    /// existed). A rollback journal walks the `table_pages` suffix it
    /// minted and detaches each stamped page through this slot before
    /// freeing the frame.
    pub parent_slot: usize,
}

#[derive(Debug)]
pub struct IommuUnit {
    pub backend: IommuBackendKind,
    pub segment: u16,
    pub register_base: u64,
    pub include_all: bool,
    /// Exact requesters claimed by endpoint scopes (F-8: only DMAR
    /// type-1 entries land here — non-PCI scope kinds contribute nothing).
    pub scope_devices: Vec<Bdf, MAX_IOMMU_UNIT_SCOPES>,
    /// Buses claimed wholesale by bridge/sub-hierarchy scopes (DMAR
    /// type-2): every requester on a listed bus is a bus-class claim —
    /// `iommu::scope` ranks it below an exact entry and above
    /// INCLUDE_ALL (F-8/R0.7 25.13c).
    pub scope_buses: Vec<u8, MAX_IOMMU_UNIT_SCOPES>,
    pub tables: IommuUnitTables,
    pub translation_enabled: bool,
    /// Cached VT-d capability snapshot + probe policy (DQ-25-9). Populated
    /// by `intel_vtd` at discovery under `iommu-program`; `None` on AMD
    /// units and in read-only profiles, where program paths fail closed.
    pub intel_caps: Option<VtdUnitCaps>,
    /// AMD-Vi command-buffer ring tail cursor (byte offset, 16-byte aligned).
    /// Advanced by `amd_vi::flush_domain` so successive flushes never land on
    /// the same ring slot; read only in the iommu-program path.
    pub cmd_tail: u64,
    /// The unit's realized interrupt-remapping state (R0.7 25.8, P25-R5):
    /// `intel_vtd::program_blocked_unit` marks it enabled after the §5.4
    /// sequence completes and records each programmed source-id. Absent
    /// (the default) means the §5.1 attach gate fails closed on this unit.
    pub ir: IommuIrState,
    /// A-36-2 / DQ-36-4(a): the kernel-owned MSI/MSI-X IRTE index band —
    /// the free tail of this unit's direct-mapped table above the largest
    /// scoped source-id, populated at IR-enable (`enable_unit_ir`).
    /// `IrteBand::empty()` on IR-absent and `include_all` units — no
    /// direct-mapped tail exists there, so every allocation refuses.
    pub irte_band: intel_ir::IrteBand,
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
            scope_buses: Vec::new(),
            tables: IommuUnitTables::empty(),
            translation_enabled: false,
            intel_caps: None,
            cmd_tail: 0,
            ir: IommuIrState::absent(),
            irte_band: intel_ir::IrteBand::empty(),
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

    /// Record a bridge/sub-hierarchy scope's covered bus (F-8): deduped
    /// and bounded like `add_scope_device` — a truncated bus claim
    /// under-declares coverage, which resolves Uncovered downstream
    /// (fail closed).
    pub fn add_scope_bus(&mut self, bus: u8) {
        if self.scope_buses.iter().any(|known| *known == bus) {
            return;
        }
        if self.scope_buses.push(bus).is_err() {
            crate::serial_println!("[IOMMU] unit scope bus storage full; scopes truncated");
        }
    }

    /// The scope snapshot this unit contributes to `scope` resolution
    /// (GAP-25-6): borrows the scope list, copies the rest.
    pub(crate) fn as_scope(&self) -> UnitScope<'_> {
        UnitScope {
            backend: self.backend,
            segment: self.segment,
            include_all: self.include_all,
            devices: self.scope_devices.as_slice(),
            buses: self.scope_buses.as_slice(),
        }
    }

    #[cfg(all(test, not(feature = "iommu-program")))]
    pub fn covers(&self, bdf: Bdf) -> IommuCoverage {
        self.as_scope().covers(bdf)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DeviceAssignment {
    pub bdf: Bdf,
    pub domain: DmaDomainId,
    pub state: DmaDomainState,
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
                intel_vtd::discover_units(&dmar, pci_topology, self)?;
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
        Ok(())
    }

    pub fn create_blocked_domain(&mut self) -> Result<DmaDomainId, IommuError> {
        if let Some(id) = self.blocked_domain {
            return Ok(id);
        }

        let id = DmaDomainId(self.domains.len() as u16);
        // Blocked domains deny via not-present context entries — no
        // second-level root is needed, and deferring allocation keeps the
        // domain vendor-agnostic until a device pins its backend
        // (GAP-25-7).
        let domain = DmaDomain::new(id, DmaDomainState::Blocked, None);
        self.domains
            .push(domain)
            .map_err(|_| IommuError::CapacityFull)?;
        self.blocked_domain = Some(id);
        crate::serial_println!(
            "[IOMMU] domain id={} state=Blocked root=deferred",
            id.0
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
    /// The `Option<DmaMapping>` return mirrors the program arm — the
    /// record the unmap retired, when one was live.
    #[cfg(not(feature = "iommu-program"))]
    pub fn unmap_iova(
        &mut self,
        domain: DmaDomainId,
        iova: Iova,
        len: u64,
    ) -> Result<Option<DmaMapping>, IommuError> {
        let _ = self.domain(domain)?;
        self::bounds::validate_unmap_range(iova.0, len, PAGE_SIZE)?;
        Err(IommuError::UnsupportedMapping)
    }

    /// w9-iommu-nested-shadow dry-run twins of `map_fl`/`unmap_fl` —
    /// compiled only where the real arms are not (the real arms run
    /// under `any(feature = "iommu-program", test)` so the cfg(test)
    /// model exercises them verbatim).
    #[cfg(all(not(feature = "iommu-program"), not(test)))]
    pub fn map_fl(
        &mut self,
        domain: DmaDomainId,
        gva: Gva,
        gpa: Gpa,
        len: u64,
        _perms: DmaPerms,
    ) -> Result<(), IommuError> {
        let domain_ref = self.domain(domain)?;
        self::bounds::validate_map_range(gva.0, gpa.0, len, PAGE_SIZE)?;

        match domain_ref.state {
            DmaDomainState::Blocked => Err(IommuError::PermissionDenied),
            DmaDomainState::ReadOnlyProbe | DmaDomainState::GuestCandidate => {
                Err(IommuError::UnsupportedMapping)
            }
        }
    }

    #[cfg(all(not(feature = "iommu-program"), not(test)))]
    pub fn unmap_fl(
        &mut self,
        domain: DmaDomainId,
        gpa: Gpa,
        len: u64,
    ) -> Result<Option<FlMapping>, IommuError> {
        let _ = self.domain(domain)?;
        self::bounds::validate_unmap_range(gpa.0, len, PAGE_SIZE)?;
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

        // F-IOMMU-1-4 (audit-iommu-1): refuse a re-map over a range the
        // domain already recorded — the ledger is authoritative
        // (F-1-1's leaf⇒record invariant means a live leaf implies a
        // live record), so the unconditional leaf write below can never
        // silently replace a translation the door believes it owns.
        // Refusal beats the documented-replace shape: the tree has no
        // replace contract and `unmap_iova` is the honest re-map path.
        let iova_end = iova.0 + len; // bounds-validated above; no wrap
        for mapping in self.domain(domain)?.mappings.iter() {
            let m_end = mapping.iova.0 + mapping.len;
            if iova.0 < m_end && mapping.iova.0 < iova_end {
                return Err(IommuError::AlreadyMapped);
            }
        }

        // Record capacity is checked BEFORE any hardware side effect
        // (F-3, 25.13b): the in-memory record is bounded
        // (MAX_DMA_MAPPINGS), and a `CapacityFull` push failure after
        // the tables were programmed would leave a live translation no
        // unmap/revoke/verify path could ever see. The manager lock is
        // held for the whole call, so the check reserves the slot.
        if self.domain(domain)?.mappings.is_full() {
            return Err(IommuError::CapacityFull);
        }

        // Program the second-level tables on the backend this domain's
        // devices actually resolve to (GAP-25-7): Intel-scope domains
        // program VT-d SLPTs, AMD-scope domains program AMD-Vi tables,
        // and a domain whose devices straddle vendors fails closed.
        let backend = self.domain_table_backend(self.domain(domain)?)?;
        let root = self.ensure_domain_root(domain, backend)?;
        // F-DMA-1 (audit-dma-1): the install leg is transactional —
        // table programming and the publish invalidate commit or unwind
        // together. A flush failure after the leaf installed used to
        // propagate with the leaf live and no record written, leaving a
        // translation no unmap/revoke/verify path could see while the
        // caller freed the frame retention (SYS_VIRTIO_DMA_MAP). The
        // unwind below tears the whole install down instead; only a
        // residue the teardown itself cannot clear quarantines (the
        // record is retained so the ledger still names the range).
        let programmed = match backend {
            IommuBackendKind::IntelVtd => {
                let aw = self.domain_intel_aw(self.domain(domain)?)?;
                intel_vtd::map_domain_range(self, root, iova, hpa, len, perms, aw).and_then(
                    |()| {
                        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
                        // P25-R4 (25.5): the invalidate names the domain
                        // and, where CAP.PSI covers it, the mapped IOVA
                        // range itself.
                        intel_vtd::flush_domain(self, domain, Some((iova, len)))
                    },
                )
            }
            IommuBackendKind::AmdVi => amd_vi::map_domain_range(
                self, root, iova, hpa, len, perms,
            )
            .and_then(|()| amd_vi::flush_domain(self, Some(domain))),
        };
        if let Err(err) = programmed {
            // Total unwind, identical to the record-push failure arm
            // below: leaf clear + invalidate on the same backend. A
            // clean teardown means the failure left nothing live —
            // propagate it verbatim. Any residue keeps the ledger
            // honest instead: the record is retained (the slot was
            // reserved above) so the range stays drain-able, and the
            // typed error forbids the caller's retention release.
            if self.unwind_installed_range(backend, root, domain, iova, len) {
                return Err(err);
            }
            let quarantined = {
                let domain = self.domain_mut(domain)?;
                domain
                    .mappings
                    .push(DmaMapping {
                        iova,
                        hpa,
                        len,
                        perms,
                    })
                    .is_ok()
            };
            crate::serial_println!(
                "[IOMMU] map_iova quarantine: unwind residue at iova={:#x} len={:#x} recorded={}",
                iova.0,
                len,
                quarantined
            );
            return Err(IommuError::TranslationResidue);
        }

        // Record the mapping in-memory (bounded). The pre-check above
        // reserves the slot; if a push still fails the hardware leg is
        // unwound — a live leaf is never left without its record (F-3).
        let recorded = {
            let domain = self.domain_mut(domain)?;
            domain
                .mappings
                .push(DmaMapping {
                    iova,
                    hpa,
                    len,
                    perms,
                })
                .is_ok()
        };
        if !recorded {
            // F-IOMMU-1-1 (audit-iommu-1): defensive unwind — the record
            // slot was reserved above so this arm is unreachable in
            // practice; if it ever fires, the teardown is total and
            // every residue is serial-logged — never a discarded result —
            // while the primary refusal still propagates verbatim.
            // F-DMA-1: a residue here lands the same quarantine class as
            // the flush-failure arm — a possibly-live leaf with no
            // record slot to name it still forbids the retention
            // release.
            return Err(
                if self.unwind_installed_range(backend, root, domain, iova, len) {
                    IommuError::CapacityFull
                } else {
                    IommuError::TranslationResidue
                },
            );
        }
        Ok(())
    }

    /// F-DMA-1 (audit-dma-1): total teardown of an installed SLPT range
    /// — the shared unwind leg for the transactional `map_iova` arm and
    /// the defensive record-push failure arm. Every residue is
    /// serial-logged, never a discarded result; `false` marks any
    /// remnant that could still translate (the caller then chooses the
    /// quarantine path — the ledger must keep naming the range).
    #[cfg(feature = "iommu-program")]
    fn unwind_installed_range(
        &mut self,
        backend: IommuBackendKind,
        root: PhysAddr,
        domain: DmaDomainId,
        iova: Iova,
        len: u64,
    ) -> bool {
        let mut clean = true;
        match backend {
            IommuBackendKind::IntelVtd => {
                // iommu-r1-corr (F-IOMMU-REV-1-3): the aw resolve is
                // handled — a refusal skips the prefix clear and is
                // serial-logged like every other residue arm.
                let aw = match self.domain(domain) {
                    Ok(domain_ref) => self.domain_intel_aw(domain_ref),
                    Err(err) => Err(err),
                };
                match aw {
                    Ok(aw) => {
                        if let Err(err) = intel_vtd::unmap_domain_range(root, iova, len, aw)
                        {
                            clean = false;
                            crate::serial_println!(
                                "[IOMMU] map_iova unwind residue: prefix clear {:?} at iova={:#x}",
                                err,
                                iova.0
                            );
                        }
                    }
                    Err(err) => {
                        clean = false;
                        crate::serial_println!(
                            "[IOMMU] map_iova unwind residue: aw resolve {:?} at iova={:#x}",
                            err,
                            iova.0
                        );
                    }
                }
                core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
                if let Err(err) = intel_vtd::flush_domain(self, domain, Some((iova, len))) {
                    clean = false;
                    crate::serial_println!(
                        "[IOMMU] map_iova unwind residue: invalidate {:?} at iova={:#x}",
                        err,
                        iova.0
                    );
                }
            }
            IommuBackendKind::AmdVi => {
                if let Err(err) = amd_vi::unmap_domain_range(root, iova, len) {
                    clean = false;
                    crate::serial_println!(
                        "[IOMMU] map_iova unwind residue: prefix clear {:?} at iova={:#x}",
                        err,
                        iova.0
                    );
                }
                if let Err(err) = amd_vi::flush_domain(self, Some(domain)) {
                    clean = false;
                    crate::serial_println!(
                        "[IOMMU] map_iova unwind residue: invalidate {:?} at iova={:#x}",
                        err,
                        iova.0
                    );
                }
            }
        }
        clean
    }

    /// Authority-enforced `unmap_iova` (Objective 5).
    /// F-39-2-A: returns the retired `DmaMapping` when one was live —
    /// the caller decrements the SLPT record's `dma_ref_count` by the
    /// record's own `hpa`, so a non-windowed mapping still releases
    /// its frames.
    #[cfg(feature = "iommu-program")]
    pub fn unmap_iova(
        &mut self,
        domain: DmaDomainId,
        iova: Iova,
        len: u64,
    ) -> Result<Option<DmaMapping>, IommuError> {
        self::bounds::validate_unmap_range(iova.0, len, PAGE_SIZE)?;
        match self.domain(domain)?.state {
            DmaDomainState::Blocked => return Err(IommuError::PermissionDenied),
            DmaDomainState::ReadOnlyProbe => return Err(IommuError::UnsupportedMapping),
            DmaDomainState::GuestCandidate => {}
        }
        // F-IOMMU-1-13 (audit-iommu-1): drain by record, not by
        // authority presence -- a subtractive op is always safe, and a
        // capless-but-mapped domain's own teardown must never wedge on
        // the very gate meant to refuse the install side.
        // F-DMA-2 (audit-dma): the exact-match record consult runs
        // BEFORE any second-level write or root allocation — a
        // nonexistent or partial interval retires nothing and must
        // not erase entries either: clearing a prefix of a live
        // mapping would orphan the record (the translations die while
        // the door still believes it owns them). `Ok(None)` already
        // names "nothing live was retired", so the refusal carries no
        // hardware side effect — not even `ensure_domain_root`, which
        // would mint a table page for a range that never existed.
        let index = match self
            .domain(domain)?
            .mappings
            .iter()
            .position(|mapping| mapping.iova == iova && mapping.len == len)
        {
            Some(index) => index,
            None => return Ok(None),
        };

        // Clear the second-level tables on the domain's resolved backend
        // (GAP-25-7).
        let backend = self.domain_table_backend(self.domain(domain)?)?;
        let root = self.ensure_domain_root(domain, backend)?;
        match backend {
            IommuBackendKind::IntelVtd => {
                let aw = self.domain_intel_aw(self.domain(domain)?)?;
                intel_vtd::unmap_domain_range(root, iova, len, aw)?;
                intel_vtd::flush_domain(self, domain, Some((iova, len)))?;
            }
            IommuBackendKind::AmdVi => {
                amd_vi::unmap_domain_range(root, iova, len)?;
                amd_vi::flush_domain(self, Some(domain))?;
            }
        }

        // Retire the record the consult located — the manager lock is
        // held for the whole call, so the position cannot drift — and
        // return it so the caller can retire its frame retention
        // (F-39-2-A).
        let domain = self.domain_mut(domain)?;
        Ok(Some(domain.mappings.remove(index)))
    }

    /// w9-iommu-nested-shadow: does the domain's live coverage carry a
    /// first-level (nested) translation arm? True iff EVERY device
    /// assigned to `domain` resolves to an Intel VT-d unit whose ECAP
    /// reports both the nested-translation bit (ECAP.NEST, bit 26) and
    /// the extended-context bit (ECAP.ECS, bit 24) — the context-entry
    /// form that can point at a shadowed first-level table. Fail-closed
    /// on every edge: no live assignments, an unresolved or conflicting
    /// cover, a non-Intel unit, or missing caps all answer `false` (the
    /// door then takes the second-level-only path — byte-identical to
    /// pre-lane behavior on coverage like this rig's emulated VT-d,
    /// whose ECAP reports NEST=0/ECS=0).
    #[cfg(any(feature = "iommu-program", test))]
    pub fn domain_fl_capable(&self, domain: &DmaDomain) -> bool {
        let mut any = false;
        for assignment in self.assignments.iter() {
            if assignment.domain != domain.id {
                continue;
            }
            any = true;
            let unit = match self.covering_unit_index(assignment.bdf) {
                Ok(index) => &self.units[index],
                Err(_) => return false,
            };
            if unit.backend != IommuBackendKind::IntelVtd {
                return false;
            }
            let capable = unit
                .intel_caps
                .map(|caps| intel_encoding::ecap_nest(caps.ecap) && intel_encoding::ecap_ecs(caps.ecap))
                .unwrap_or(false);
            if !capable {
                return false;
            }
        }
        any
    }

    /// w9-iommu-nested-shadow: authority-enforced `map_fl` — the
    /// first-level twin of `map_iova`, recording the shadowed
    /// `gva -> gpa` claim for a bound install. Gate order mirrors
    /// `map_iova` verbatim: bounds, state, capability (fail-closed
    /// `UnsupportedIommu` when the domain's coverage carries no nested
    /// arm — the consult refuses BEFORE the record consult so a
    /// non-capable domain can never grow a ledger entry), authority
    /// over the translated `(gpa, len)` span, `gva`-range overlap
    /// (`AlreadyMapped` — keyed on gva only: distinct guest aliases to
    /// the same gpa are legal under nesting), record capacity
    /// (`CapacityFull`). The shadow-FLPT leaf write + context-entry
    /// nested pointer arm is honestly parked — no coverage this lane
    /// can reach executes it, and the record is the deliverable.
    #[cfg(any(feature = "iommu-program", test))]
    pub fn map_fl(
        &mut self,
        domain: DmaDomainId,
        gva: Gva,
        gpa: Gpa,
        len: u64,
        perms: DmaPerms,
    ) -> Result<(), IommuError> {
        self::bounds::validate_map_range(gva.0, gpa.0, len, PAGE_SIZE)?;

        // State gate (fail-closed) — verbatim `map_iova`.
        match self.domain(domain)?.state {
            DmaDomainState::Blocked => return Err(IommuError::PermissionDenied),
            DmaDomainState::ReadOnlyProbe => return Err(IommuError::UnsupportedMapping),
            DmaDomainState::GuestCandidate => {}
        }

        // Capability gate: a domain whose live coverage carries no
        // first-level arm refuses before the record consults — the
        // door consults `domain_fl_capable` ahead of this call, so the
        // gate only fires for out-of-band callers.
        if !self.domain_fl_capable(self.domain(domain)?) {
            return Err(IommuError::UnsupportedIommu);
        }

        // Authority gate: the first-level output (`gpa`) is the same
        // address class `authorize_mapping` approves spans in — the
        // bound authority must cover the translated span at the same
        // perms the SL twin planted.
        let permissions = DmaPermissions {
            read: perms.read,
            write: perms.write,
        };
        match self
            .domain(domain)?
            .authorize_mapping(gpa.0, len, permissions)
        {
            Ok(_kind) => {}
            Err(AuthorityRejection::NotBound) => return Err(IommuError::PermissionDenied),
            Err(AuthorityRejection::Rejected(_)) => return Err(IommuError::PermissionDenied),
        }

        // gva-overlap refusal — F-IOMMU-1-4 verbatim, keyed on the
        // first-level input (the record's unique axis). gpa reuse by a
        // second gva is legal nesting, not a conflict.
        let gva_end = gva.0 + len; // bounds-validated above; no wrap
        for mapping in self.domain(domain)?.fl_mappings.iter() {
            let m_end = mapping.gva.0 + mapping.len;
            if gva.0 < m_end && mapping.gva.0 < gva_end {
                return Err(IommuError::AlreadyMapped);
            }
        }

        // Record capacity before the record — F-3 verbatim; with the
        // leaf-write arm parked there is no hardware leg to unwind.
        if self.domain(domain)?.fl_mappings.is_full() {
            return Err(IommuError::CapacityFull);
        }

        self.domain_mut(domain)?
            .fl_mappings
            .push(FlMapping {
                gva,
                gpa,
                len,
                perms,
            })
            .map_err(|_| IommuError::CapacityFull)
    }

    /// w9-iommu-nested-shadow: `unmap_fl` — the first-level twin of
    /// `unmap_iova`. F-IOMMU-1-13 verbatim: drain by record, not by
    /// capability or authority presence -- a subtractive op is always
    /// safe, and a record planted when coverage was capable must still
    /// drain if the device-set later re-points at a non-capable unit.
    /// Keyed on `(gpa, len)` — the same claim tuple every door-side
    /// drain already knows.
    #[cfg(any(feature = "iommu-program", test))]
    pub fn unmap_fl(
        &mut self,
        domain: DmaDomainId,
        gpa: Gpa,
        len: u64,
    ) -> Result<Option<FlMapping>, IommuError> {
        self::bounds::validate_unmap_range(gpa.0, len, PAGE_SIZE)?;
        match self.domain(domain)?.state {
            DmaDomainState::Blocked => return Err(IommuError::PermissionDenied),
            DmaDomainState::ReadOnlyProbe => return Err(IommuError::UnsupportedMapping),
            DmaDomainState::GuestCandidate => {}
        }
        let domain = self.domain_mut(domain)?;
        let removed = domain
            .fl_mappings
            .iter()
            .position(|mapping| mapping.gpa == gpa && mapping.len == len)
            .map(|index| domain.fl_mappings.remove(index));
        Ok(removed)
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
    /// every unit (Intel VT-d in Step 7; AMD-Vi in Step 8). Carries no
    /// domain identity, so the Intel side is the §5.5 global fallback —
    /// callers holding a `DmaDomainId` must use `flush_iotlb_domain`.
    #[cfg(feature = "iommu-program")]
    pub fn flush_iotlb(&mut self) -> Result<(), IommuError> {
        crate::serial_println!("[IOMMU] flush_iotlb: issuing hardware invalidation");
        intel_vtd::flush_global(self)?;
        // F-IOMMU-1-2: `None` encodes did=0xFFFF — the all-domains form
        // of INVALIDATE_IOMMU_PAGES, the honest global-arm counterpart
        // to the Intel `flush_global` above.
        amd_vi::flush_domain(self, None)?;
        Ok(())
    }

    /// Domain-scoped `flush_iotlb` (P25-R4): the Intel descriptors name
    /// `domain`'s DID — the same value its context entries carry. Callers
    /// that also know the IOVA range prefer the scoped flush inside
    /// `map_iova`/`unmap_iova`, which may go page-selective.
    #[cfg(feature = "iommu-program")]
    pub fn flush_iotlb_domain(&mut self, domain: DmaDomainId) -> Result<(), IommuError> {
        intel_vtd::flush_domain(self, domain, None)?;
        amd_vi::flush_domain(self, Some(domain))?;
        Ok(())
    }

    /// Create a `GuestCandidate` domain bound to a broker-issued authority.
    ///
    /// P34.6 / m-34-2: a post-open refusal (unauthorized, unsafe, attach
    /// fail) orphans the record the open pushed — still `GuestCandidate`,
    /// bound to this same domain token, named by no assignment, mapping
    /// nothing. Reclaim it (rebinding the fresh authority — the retired
    /// issuance's attachment token is dead) rather than pushing one orphan
    /// per attempt: `MAX_DMA_DOMAINS` stays a live-domain ceiling, never a
    /// per-attempt leak a looping refused attach could drain to a global
    /// `CapacityFull` wedge.
    #[cfg(any(feature = "iommu-program", test))]
    pub fn create_authorized_domain(
        &mut self,
        authority: DmaDomainAuthority<MAX_AUTHORITY_RANGES>,
    ) -> Result<DmaDomainId, IommuError> {
        let assignments = &self.assignments;
        let orphan = self.domains.iter().position(|domain| {
            domain.state == DmaDomainState::GuestCandidate
                && domain.mappings.is_empty()
                // F-IOM2-3 (corr-w25-iommu2): the reclaim gate also
                // demands an empty FL claim ledger -- stale
                // first-level claims must not transplant into a
                // reclaimed fresh authority.
                && domain.fl_mappings.is_empty()
                && domain
                    .authority
                    .map(|bound| bound.domain_token() == authority.domain_token())
                    .unwrap_or(false)
                && !assignments.iter().any(|a| a.domain == domain.id)
        });
        if let Some(index) = orphan {
            let domain = &mut self.domains[index];
            domain.bind_authority(authority);
            crate::serial_println!(
                "[IOMMU] reclaimed orphan guest-candidate domain id={} (refused-attach record)",
                domain.id.0
            );
            return Ok(domain.id);
        }
        let id = DmaDomainId(self.domains.len() as u16);
        // Root allocation is deferred until the domain's backend is known
        // — either via an assigned device's covering unit or, for a
        // deviceless domain, the single-backend-fabric rule in
        // `domain_table_backend` (GAP-25-7).
        let mut domain = DmaDomain::new(id, DmaDomainState::GuestCandidate, None);
        domain.bind_authority(authority);
        self.domains
            .push(domain)
            .map_err(|_| IommuError::CapacityFull)?;
        crate::serial_println!(
            "[IOMMU] authorized guest-candidate domain id={} root=deferred",
            id.0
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
                    // 24.8d (Phase-25.10 deferral): once a unit's IR is
                    // enabled, its declared-scope source-ids are
                    // provisioned in the published `ir` record — the
                    // direct-mapped IRTE table was sized to cover every
                    // scope sid, so each slot exists and commits at
                    // attach. The §5.1 gate reads this provision record
                    // BEFORE the attach leg programs the slot; the
                    // attach-time `note_sid` re-note is idempotent.
                    // A sid with no slot is skipped (unreachable — the
                    // table sized itself from this very scope set), and
                    // a full provision set logs rather than over-claim.
                    let unit = &mut self.units[index];
                    if unit.ir.is_enabled() {
                        let entries = unit
                            .tables
                            .intel_ir
                            .map(|table| table.entries())
                            .unwrap_or(0);
                        for bdf in unit.scope_devices.iter() {
                            let sid = intel_encoding::vtd_source_id(
                                bdf.bus,
                                bdf.device,
                                bdf.function,
                            );
                            if intel_ir::irte_index(sid, entries).is_some()
                                && unit.ir.note_sid(sid).is_err()
                            {
                                crate::serial_println!(
                                    "[IOMMU][VT-d] IR provision record full sid={:#x}",
                                    sid
                                );
                            }
                        }
                    }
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
            intel_units,
            amd_units,
            te_enabled_units,
        };
        crate::serial_println!(
            "[IOMMU] program summary dry_run={} devices={} blocked={} intel_units={} amd_units={} te_enabled_units={}",
            report.dry_run,
            report.devices_total,
            report.blocked_devices,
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

    /// Return a single table page (order 0) to the buddy allocator:
    /// drop its `table_pages` record and free the frame. F-DMA-5
    /// (audit-dma): the SLPT map-rollback journal calls this for each
    /// intermediate table an aborted `map_domain_range` minted — the
    /// caller has already detached the page (parent slot cleared), so
    /// the only ordering requirement is record-then-frame: a buddy
    /// refusal keeps the record (the page stays owned) and propagates.
    pub(crate) fn free_table_page(&mut self, phys: PhysAddr) -> Result<(), IommuError> {
        let index = self
            .table_pages
            .iter()
            .position(|page| page.phys == phys)
            .ok_or(IommuError::ProgramGuardFailed)?;
        PMM.lock()
            .free(phys, 0)
            .map_err(|_| IommuError::ProgramGuardFailed)?;
        self.table_pages.remove(index);
        Ok(())
    }

    /// Allocate `2^order` CONTIGUOUS zeroed pages (the buddy PMM guarantees
    /// contiguity for order > 0). Used for the AMD-Vi device table, which
    /// needs 2 pages (256 entries) to cover every q35 device ID.
    pub(crate) fn allocate_table_block(
        &mut self,
        kind: IommuTableKind,
        order: usize,
    ) -> Result<PhysAddr, IommuError> {
        let bytes = self::bounds::allocate_table_byte_count(order, PAGE_SIZE)?;
        let pages = bytes / PAGE_SIZE as usize;
        // F-IOMMU-1-5 (audit-iommu-1): record capacity is checked BEFORE
        // the buddy allocate, and the per-page records are staged in a
        // local list and pushed all-or-nothing only after the block
        // commits — a mid-loop `CapacityFull`/overflow can never orphan
        // the unrecorded tail of a live buddy block.
        if self.table_pages.capacity() - self.table_pages.len() < pages {
            return Err(IommuError::CapacityFull);
        }
        let phys = {
            let mut pmm = PMM.lock();
            pmm.allocate(order).ok_or(IommuError::OutOfMemory)?
        };
        let staged = (|| -> Result<Vec<PreparedTablePage, MAX_TABLE_PAGES>, IommuError> {
            if !phys.is_aligned() {
                return Err(IommuError::AddressOverflow);
            }
            // SAFETY: `ptr` names the window/frame mapped or bounded above.
            unsafe {
                let ptr = (phys.as_u64() + DIRECT_MAP_OFFSET) as *mut u8;
                core::ptr::write_bytes(ptr, 0, bytes);
            }
            let mut staged = Vec::new();
            for offset in 0..pages {
                let page = PhysAddr::new(
                    phys.as_u64()
                        .checked_add(offset as u64 * PAGE_SIZE)
                        .ok_or(IommuError::AddressOverflow)?,
                );
                staged
                    .push(PreparedTablePage {
                        phys: page,
                        kind,
                        parent_slot: 0,
                    })
                    .map_err(|_| IommuError::CapacityFull)?;
            }
            Ok(staged)
        })();
        match staged {
            Err(err) => {
                // Nothing was recorded — return the block to the buddy.
                // iommu-r1-corr (F-IOMMU-REV-1-3): a refused free is
                // residue-logged, never a discarded result.
                if let Err(free_err) = PMM.lock().free(phys, order) {
                    crate::serial_println!(
                        "[IOMMU] alloc-block unwind residue: buddy free {:?} at phys={:#x}",
                        free_err,
                        phys.as_u64()
                    );
                }
                Err(err)
            }
            Ok(staged) => {
                // Capacity was reserved above: the pushes cannot fail —
                // a failure is still residue-logged if the pre-check
                // invariant is ever broken.
                for page in staged {
                    if self.table_pages.push(page).is_err() {
                        crate::serial_println!(
                            "[IOMMU] alloc-block residue: record push full at phys={:#x}",
                            page.phys.as_u64()
                        );
                    }
                }
                Ok(phys)
            }
        }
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

    /// Every unit's scope view, in `units` order — the input to
    /// `scope::resolve_covering`. Mounted under `test` too: the MSI
    /// door's band leg is host-pinned through `msi_bind_route`.
    #[cfg(any(feature = "iommu-program", test))]
    fn unit_scopes(&self) -> Vec<UnitScope<'_>, MAX_IOMMU_UNITS> {
        let mut views = Vec::new();
        for unit in self.units.iter() {
            let _ = views.push(unit.as_scope());
        }
        views
    }

    /// The single unit that owns `bdf` under scope-exact rules
    /// (GAP-25-6): uncovered and conflicting claims both fail closed.
    #[cfg(any(feature = "iommu-program", test))]
    pub(crate) fn covering_unit_index(&self, bdf: Bdf) -> Result<usize, IommuError> {
        match scope::resolve_covering(self.unit_scopes().as_slice(), bdf) {
            CoveringResolution::Unit(index) => Ok(index),
            CoveringResolution::Uncovered => Err(IommuError::UnsupportedIommu),
            CoveringResolution::Conflicting => Err(IommuError::ConflictingIommuCoverage),
        }
    }

    /// A-36-2 (`SYS_INTERRUPT_MSI_BIND`, DQ-36-4(a)): claim-authorized
    /// MSI/MSI-X route creation — allocate one slot of the covering
    /// unit's IRTE band (the free tail above the direct-mapped source-id
    /// ceiling) and author the delivery payload there. The sid-indexed
    /// parked attach entry is never touched (P36-R3) and `note_sid` is
    /// NOT recorded: the `ir.sids` set tracks direct-mapped slots only.
    ///
    /// Fail closed on every edge: no covering unit, a non-Intel cover,
    /// IR unarmed, no IR table, or an empty band all refuse before any
    /// state moves. Under `iommu-program` the hardware write + IEC run
    /// inside `intel_vtd::program_msi_irte`; under host `test` the band
    /// bookkeeping alone is exercised (the volatile path is absent).
    #[cfg(any(feature = "iommu-program", test))]
    pub fn msi_bind_route(
        &mut self,
        bdf: Bdf,
        vector: u8,
        dest_id: u32,
        table_index: u16,
    ) -> Result<crate::syscall::MsiRoute, IommuError> {
        let unit_index = self.covering_unit_index(bdf)?;
        let unit = &self.units[unit_index];
        if unit.backend != IommuBackendKind::IntelVtd {
            return Err(IommuError::UnsupportedIommu);
        }
        if !unit.ir.is_enabled() {
            return Err(IommuError::UnsafeToEnable);
        }
        let table_base = unit
            .tables
            .intel_ir
            .ok_or(IommuError::ProgramGuardFailed)?
            .base
            .as_u64();
        // a-class2-corr (F-CLASS-2-2): the band slot records a
        // mint-time owner generation the returned route carries —
        // the ISR-side quiesce re-checks it under SMOKE_MANAGER to
        // prove the IRTE still belongs to the route it captured
        // before writing P=0 (a teardown+rebind in the registry-drop
        // window re-stamps the slot, so the stale tag never matches).
        let (index, irte_owner_tag) = self.units[unit_index]
            .irte_band
            .alloc_stamped()
            .ok_or(IommuError::CapacityFull)?;
        #[cfg(feature = "iommu-program")]
        if let Err(err) =
            intel_vtd::program_msi_irte(self, unit_index, bdf, index, vector, dest_id)
        {
            // The band slot is claim-scoped state — a refused hardware
            // write must not strand it.
            self.units[unit_index].irte_band.free(index);
            return Err(err);
        }
        #[cfg(not(feature = "iommu-program"))]
        let _ = dest_id;
        Ok(crate::syscall::MsiRoute {
            unit_index,
            irte_index: index,
            table_index,
            table_base,
            vector: u16::from(vector),
            irte_owner_tag,
        })
    }

    /// Inverse of `msi_bind_route`: unprogram the authored IRTE (when the
    /// program surface is compiled) and return the band index to the
    /// free list. Idempotent for an out-of-band or missing index — the
    /// release path runs under claim teardown where a half-written
    /// route must still unwind cleanly. `unit_index`/`irte_index` are
    /// self-describing: a detached or never-programmed unit frees the
    /// band bookkeeping and skips the volatile writes.
    ///
    /// Returns the owner verdict — `false` means the route is STALE:
    /// its band slot is in-band and live for a DIFFERENT owner tag, so
    /// a teardown+rebind re-minted it while the caller held a cloned
    /// route (class2-r3, R-CLASS2-R2-1-1 — the `ORPHANED_MSI_ROUTES`
    /// drain can hand in such a route). The unprogram + band free are
    /// skipped wholesale and the caller must not free the vector
    /// either — the re-minted binding owns all three. The check runs
    /// under this `SMOKE_MANAGER` hold — the same lock serializing the
    /// band's `alloc_stamped`/`free` — so inside it the tag can never
    /// observe a half-freed or half-reminted slot: `None` (slot freed,
    /// never re-minted) means whoever released it already freed the
    /// vector too, so `false` is still the honest verdict.
    ///
    /// F-IO-2 (corr-w25-io-irte): `false` ALSO reports teardown residue
    /// — a failed index-selective IEC inside the IRTE revert leaves the
    /// authored route possibly cached, so the release folds the
    /// hardware-revert verdict into the owner verdict (serial-logged,
    /// band slot still freed for the self-healing re-mint) and the
    /// caller refuses the vector free, the fail-closed direction.
    #[cfg(any(feature = "iommu-program", test))]
    pub fn release_msi_route(&mut self, route: &crate::syscall::MsiRoute) -> bool {
        if let Some(unit) = self.units.get(route.unit_index) {
            if unit.irte_band.contains(route.irte_index)
                && unit.irte_band.owner(route.irte_index)
                    != Some(route.irte_owner_tag)
            {
                return false;
            }
        }
        #[cfg(feature = "iommu-program")]
        {
            // F-IO-2 (corr-w25-io-irte): the hardware-revert verdict is
            // folded into the owner verdict -- a failed index-selective
            // IEC leaves the authored route possibly cached, so the
            // release reports `false` (the caller then refuses the
            // vector free, the fail-closed direction) and the residue
            // is serial-logged like the sibling teardown arms. The
            // band slot is still freed: a re-mint re-writes and
            // re-invalidates the slot, self-healing the cached line.
            if let Err(err) =
                intel_vtd::unprogram_msi_irte(self, route.unit_index, route.irte_index)
            {
                if let Some(unit) = self.units.get_mut(route.unit_index) {
                    unit.irte_band.free(route.irte_index);
                }
                crate::serial_println!(
                    "[IOMMU][VT-d] route release residue: revert {:?} unit={} index={}",
                    err,
                    route.unit_index,
                    route.irte_index
                );
                return false;
            }
        }
        if let Some(unit) = self.units.get_mut(route.unit_index) {
            unit.irte_band.free(route.irte_index);
        }
        true
    }

    /// GAP-25-7 (P25-R10): the backend of the unit covering `bdf` —
    /// per-device unit→backend resolution, not "Intel-if-any".
    #[cfg(feature = "iommu-program")]
    fn device_backend(&self, bdf: Bdf) -> Result<(usize, IommuBackendKind), IommuError> {
        match resolve_device_backend(self.unit_scopes().as_slice(), bdf) {
            Ok(resolved) => Ok(resolved),
            Err(CoveringResolution::Uncovered) => Err(IommuError::UnsupportedIommu),
            Err(CoveringResolution::Conflicting) => Err(IommuError::ConflictingIommuCoverage),
            Err(CoveringResolution::Unit(_)) => Err(IommuError::ProgramGuardFailed),
        }
    }

    /// The backend a domain's second-level tables must be in: the
    /// unanimous backend of its assigned devices' covering units. A
    /// deviceless domain uses the fabric's only backend when all units
    /// agree; on a mixed DMAR+IVRS posture it fails closed — the
    /// `ConflictingAcpiIommuAuthorities` rule (DQ-25-4).
    #[cfg(feature = "iommu-program")]
    fn domain_table_backend(&self, domain: &DmaDomain) -> Result<IommuBackendKind, IommuError> {
        let mut resolved: Option<IommuBackendKind> = None;
        for assignment in self
            .assignments
            .iter()
            .filter(|entry| entry.domain == domain.id)
        {
            let (_, backend) = self.device_backend(assignment.bdf)?;
            match resolved {
                None => resolved = Some(backend),
                Some(existing) if existing == backend => {}
                Some(_) => return Err(IommuError::ConflictingIommuCoverage),
            }
        }
        match resolved {
            Some(backend) => Ok(backend),
            None => {
                // Deviceless domain: single-backend fabric → that backend;
                // zero units or a mixed posture → fail closed.
                let mut kinds = self.units.iter().map(|unit| unit.backend);
                match kinds.next() {
                    Some(first) if kinds.all(|kind| kind == first) => Ok(first),
                    Some(_) => Err(IommuError::ConflictingIommuCoverage),
                    None => Err(IommuError::UnsupportedIommu),
                }
            }
        }
    }

    /// The SLPT depth contract for `domain` (Phase 25.4, adopting the
    /// 25.3-cached `intel_caps.aw`): the unanimous AW across the Intel
    /// units covering the domain's devices; a deviceless domain falls
    /// back to the Intel fabric's unanimous AW. Two covering units with
    /// different AWs would program one SLPT root at two depths →
    /// ConflictingIommuCoverage. No Intel units → UnsupportedIommu.
    #[cfg(feature = "iommu-program")]
    fn domain_intel_aw(&self, domain: &DmaDomain) -> Result<u8, IommuError> {
        let mut aw: Option<u8> = None;
        for assignment in self
            .assignments
            .iter()
            .filter(|entry| entry.domain == domain.id)
        {
            let index = self.covering_unit_index(assignment.bdf)?;
            let unit = &self.units[index];
            if unit.backend == IommuBackendKind::IntelVtd {
                let unit_aw = unit
                    .intel_caps
                    .ok_or(IommuError::ProgramGuardFailed)?
                    .aw;
                match aw {
                    None => aw = Some(unit_aw),
                    Some(existing) if existing == unit_aw => {}
                    Some(_) => return Err(IommuError::ConflictingIommuCoverage),
                }
            }
        }
        if aw.is_none() {
            for unit in self
                .units
                .iter()
                .filter(|unit| unit.backend == IommuBackendKind::IntelVtd)
            {
                let unit_aw = unit
                    .intel_caps
                    .ok_or(IommuError::ProgramGuardFailed)?
                    .aw;
                match aw {
                    None => aw = Some(unit_aw),
                    Some(existing) if existing == unit_aw => {}
                    Some(_) => return Err(IommuError::ConflictingIommuCoverage),
                }
            }
        }
        aw.ok_or(IommuError::UnsupportedIommu)
    }

    /// The domain's second-level root, allocating it on first use under
    /// `backend` (GAP-25-7): roots are backend-format objects, so the
    /// recorded table kind must match — a mismatch means the domain is
    /// straddling vendors and fails closed.
    #[cfg(feature = "iommu-program")]
    fn ensure_domain_root(
        &mut self,
        domain: DmaDomainId,
        backend: IommuBackendKind,
    ) -> Result<PhysAddr, IommuError> {
        let kind = match backend {
            IommuBackendKind::IntelVtd => IommuTableKind::IntelSecondLevelRoot,
            IommuBackendKind::AmdVi => IommuTableKind::AmdPageTableRoot,
        };
        if let Some(root) = self.domain(domain)?.second_level_root {
            return match self
                .table_pages
                .iter()
                .find(|page| page.phys == root)
                .map(|page| page.kind)
            {
                Some(recorded) if recorded == kind => Ok(root),
                Some(_) => Err(IommuError::ConflictingIommuCoverage),
                None => Err(IommuError::ProgramGuardFailed),
            };
        }
        let root = self.allocate_table_page(kind)?;
        self.domain_mut(domain)?.second_level_root = Some(root);
        crate::serial_println!(
            "[IOMMU] domain id={} root={:#x} backend={:?}",
            domain.0,
            root.as_u64(),
            backend
        );
        Ok(root)
    }

    fn assign_device(
        &mut self,
        domain: DmaDomainId,
        bdf: Bdf,
        state: DmaDomainState,
    ) -> Result<(), IommuError> {
        let _ = self.domain(domain)?;
        let blocked = self.blocked_domain;
        for assignment in self.assignments.iter_mut() {
            if assignment.bdf == bdf {
                // P27 (27.7, REV-25 F-18): a live attached→attached
                // re-point between distinct domains must not silently
                // re-key the record — the device was never quiesced for
                // the move (`detach_and_deprogram_device` runs
                // `unprogram_device_context` BEFORE re-pointing into the
                // blocked domain, which is why the park leg is legal).
                // Legal re-points: idempotent same-domain refresh, unpark
                // out of the blocked domain, park into the blocked
                // domain. Anything else refuses — detach first.
                let legal_repoint = assignment.domain == domain
                    || Some(assignment.domain) == blocked
                    || Some(domain) == blocked;
                if !legal_repoint {
                    crate::serial_println!(
                        "[IOMMU] re-point bdf={} {}→{} refused (not quiesced)",
                        bdf,
                        assignment.domain.0,
                        domain.0
                    );
                    return Err(IommuError::UnsafeToEnable);
                }
                assignment.domain = domain;
                assignment.state = state;
                return Ok(());
            }
        }

        // F-IOMMU-1-10 (audit-iommu-1): the dead write-false stamp
        // field is gone — the record's own presence in `assignments` is
        // the truth (a pushed entry means programmed at push time), so
        // nothing else names a "programmed" state.
        self.assignments
            .push(DeviceAssignment { bdf, domain, state })
            .map_err(|_| IommuError::CapacityFull)?;
        crate::serial_println!(
            "[IOMMU] device bdf={} domain={} state={:?}",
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

    #[cfg(any(feature = "iommu-program", test))]
    fn domain_mut(&mut self, id: DmaDomainId) -> Result<&mut DmaDomain, IommuError> {
        self.domains
            .iter_mut()
            .find(|domain| domain.id == id)
            .ok_or(IommuError::DomainNotFound)
    }

    /// P34 (34.1): the DID `bdf`'s live assignment names — `None` when no
    /// record exists. Pure ledger read; the claim-attach door consults it
    /// to prove the live domain is the capless boot-held one (the P34-R2
    /// first conjunct) before calling `release_held_binding`.
    #[cfg(any(feature = "iommu-program", test))]
    pub fn assignment_domain(&self, bdf: Bdf) -> Option<DmaDomainId> {
        self.assignments
            .iter()
            .find(|assignment| assignment.bdf == bdf)
            .map(|assignment| assignment.domain)
    }

    /// P34-R2 (34.1): the claim-authorized release of a boot-held
    /// binding. `expected_did` carries the caller's proof — the DID it
    /// read via `assignment_domain` and ruled capless (no CSpace
    /// `DmaDomainObject` stamps it; that fact lives door-side) — and the
    /// release refuses when the live assignment does not name exactly
    /// that DID.
    ///
    /// Every refusal lands before any hardware or bookkeeping side
    /// effect: `DomainNotFound` when no assignment names `bdf`; a no-op
    /// `Ok` when the assignment already names the blocked domain;
    /// `PermissionDenied` when the live DID is not `expected_did`;
    /// `UnsafeToEnable` while the binding is live — the domain's
    /// `mappings` non-empty or its handoff entry's `queue_armed` set
    /// (35.1's `drain_held_binding` is the live arm — release refuses
    /// rather than approximates).
    ///
    /// The liveness gate sits at manager level because that is where the
    /// mapping table is honestly readable: the boot-held domain is a real
    /// `DmaDomain` record — its caplessness is the absent CSpace object,
    /// not an absent record, so `mappings` and `queue_armed` both read
    /// here.
    ///
    /// Success runs the shared detach tail (`detach_and_deprogram` —
    /// `unprogram_device_context` strictly before the blocked re-point,
    /// hardware before bookkeeping), then journals `[P34-RELEASE]` with
    /// `bdf`, `old_did`, `new_did=blocked`.
    #[cfg(any(feature = "iommu-program", test))]
    pub fn release_held_binding(
        &mut self,
        bdf: Bdf,
        expected_did: DmaDomainId,
    ) -> Result<(), IommuError> {
        let live_did = self
            .assignment_domain(bdf)
            .ok_or(IommuError::DomainNotFound)?;
        if Some(live_did) == self.blocked_domain {
            return Ok(());
        }
        if live_did != expected_did {
            return Err(IommuError::PermissionDenied);
        }
        if !self.domain(live_did)?.mappings.is_empty() || held_binding_queue_armed(bdf) {
            return Err(IommuError::UnsafeToEnable);
        }
        // P34.6 / n-34-3: a mid-sequence refusal (CE cleared, IRTE dropped,
        // then a leg failed) is a different shape from a gate refusal — the
        // record still names live_did while hardware is partially parked.
        // Journal it distinctly; the next attempt re-runs the idempotent tail.
        self.detach_and_deprogram(live_did, bdf).map_err(|err| {
            crate::serial_println!(
                "[P34-RELEASE-FAIL] bdf={} old_did={} err={:?} — mid-sequence refusal",
                bdf,
                live_did.0,
                err
            );
            err
        })?;
        let new_did = self
            .blocked_domain
            .ok_or(IommuError::ProgramGuardFailed)?;
        crate::serial_println!(
            "[P34-RELEASE] bdf={} old_did={} new_did={}",
            bdf,
            live_did.0,
            new_did.0
        );
        Ok(())
    }

    /// The §6.6/§3.2 detach tail (R0.7 25.10) shared by
    /// `detach_and_deprogram_device` and `release_held_binding` — both
    /// are callers of this one sequence:
    ///
    /// 1. `device_backend` resolves the scope-exact covering unit
    ///    (uncovered or conflicting coverage refuses — nothing is
    ///    de-programmed).
    /// 2. The assignment record must name `domain` — de-programming a
    ///    context bound to a different domain would sever its live
    ///    binding.
    /// 3. `unprogram_device_context` quiesces the device's DMA
    ///    (re-points the context entry to the blocked posture), drops
    ///    its IRTE, and runs the 25.5 domain-scoped invalidation on the
    ///    covering unit.
    /// 4. `set_blocked_domain` re-points the assignment record to the
    ///    blocked domain LAST — the device stays tracked, now denied.
    ///
    /// AMD-Vi has no context-clear writer yet (mirroring the attach
    /// arm), so its detach leg is the bookkeeping alone —
    /// `set_blocked_domain` still re-points the assignment to the
    /// blocked domain (the device ends denied, never wedged on an
    /// unactionable error).
    #[cfg(feature = "iommu-program")]
    fn detach_and_deprogram(&mut self, domain: DmaDomainId, bdf: Bdf) -> Result<(), IommuError> {
        let (_unit_index, backend) = self.device_backend(bdf)?;
        match self.assignments.iter().find(|a| a.bdf == bdf) {
            Some(assignment) if assignment.domain == domain => {}
            _ => return Err(IommuError::DomainNotFound),
        }
        match backend {
            IommuBackendKind::IntelVtd => {
                // A real detach is not lease-protected: the IRTE leg
                // drops the slot unconditionally (`preserve_irte=false`).
                intel_vtd::unprogram_device_context(&mut *self, domain, bdf, false)?;
            }
            IommuBackendKind::AmdVi => {
                // m-2 (26.9): fail-safe fallback — no AMD de-program path
                // exists, but the blocked-domain re-point still denies the
                // device. An Err here wedged detach without improving the
                // security posture.
                crate::serial_println!(
                    "[IOMMU] detach on AMD-Vi unit bdf={} — no DTE quiesce; assignment blocked",
                    bdf
                );
            }
        }
        self.set_blocked_domain(bdf)
    }

    /// Host-harness arm of the detach tail: no MMIO target exists, so —
    /// exactly the production AMD-Vi shape — the sequence is the
    /// fail-safe bookkeeping alone: the assignment must name `domain`,
    /// then `set_blocked_domain` re-points the record (denied, never
    /// wedged). Only the covering-unit resolve is absent —
    /// `device_backend` is a program-gated method.
    #[cfg(all(test, not(feature = "iommu-program")))]
    fn detach_and_deprogram(&mut self, domain: DmaDomainId, bdf: Bdf) -> Result<(), IommuError> {
        match self.assignments.iter().find(|a| a.bdf == bdf) {
            Some(assignment) if assignment.domain == domain => {}
            _ => return Err(IommuError::DomainNotFound),
        }
        self.set_blocked_domain(bdf)
    }

    /// Phase 35.1 / P35-R3 + DQ-35-3(a) + DQ-35-7(a): the claim-
    /// authorized drain of a LIVE held binding — `release_held_binding`'s
    /// live arm. The gate prefix is verbatim release's first three
    /// conjuncts (absent → `DomainNotFound`; already-blocked → `Ok(())`
    /// no-op; foreign live DID → `PermissionDenied`); a binding that
    /// reads idle (no mappings AND no armed queue) delegates to
    /// `release_held_binding` — one lattice, not two. The held binding
    /// rides capless (DQ-35-7(a)) — the drain performs no cap lookups
    /// either.
    ///
    /// Leg order (P35-R3: never approximate — every refusal types out
    /// BEFORE any irreversible leg, and a failed probe still lands the
    /// deny):
    ///   gate → disarm handshake (the armed entry's `queue_armed` cleared
    ///   + the `dma_map_and_record` reader's `iommu_domain` stamp cut in
    ///   one table-lock hold) → `revoke_domain_mappings(live_did)` →
    ///   deterministic fault-probe (`notify_queue` doorbell →
    ///   `nonzero_fault_snapshot` poll → `drain_faults` — the
    ///   `revoke_device` shape verbatim) → shared `detach_and_deprogram`
    ///   tail.
    ///
    /// Provability gate: an armed queue must carry its doorbell surface
    /// AND the probe machinery must be compiled in — else
    /// `UnsafeToEnable` (the P34-R2 typed refusal, side-effect-free).
    /// The n-34-2 posted-write window stays documented-unfenceable — the
    /// bounded poll + probe observes it, never claims it fenced.
    ///
    /// `space` is the caller's own CAP_SPACE hold — the closing
    /// `drain_faults` pass delivers fault records through it, so the lock
    /// order stays CAP_SPACE → SMOKE_MANAGER verbatim (the `drain_faults`
    /// precedent).
    #[cfg(feature = "iommu-program")]
    pub(crate) fn drain_held_binding(
        &mut self,
        bdf: Bdf,
        expected_did: DmaDomainId,
        space: &mut crate::cap::space::CapabilitySpace,
    ) -> Result<(), IommuError> {
        // Gate prefix — the release lattice's own conjuncts.
        let live_did = self
            .assignment_domain(bdf)
            .ok_or(IommuError::DomainNotFound)?;
        if Some(live_did) == self.blocked_domain {
            return Ok(());
        }
        if live_did != expected_did {
            return Err(IommuError::PermissionDenied);
        }

        // The liveness pair — read-only, before any leg. `armed` carries
        // the notify surface the fault-probe doorbells, read in one
        // table-lock hold (the provability gate never sees a split pair).
        #[cfg(feature = "virtio")]
        let armed = crate::virtio::handoff::armed_notify_for_bdf(bdf);
        #[cfg(not(feature = "virtio"))]
        let armed: Option<(u64, Option<u64>, u16, u64)> = None;
        let has_mappings = !self.domain(live_did)?.mappings.is_empty();
        if armed.is_none() && !has_mappings {
            // Idle — the release lattice's own case; identical tail.
            return self.release_held_binding(bdf, expected_did);
        }

        // Provability gate (P35-R3) — before ANY leg: an armed queue
        // without its doorbell surface, or a build without the probe
        // machinery, is unprovable → the typed refusal, side-effect-free.
        #[cfg(all(feature = "virtio", feature = "pci-program"))]
        let probe = match armed {
            None => None,
            // The probe's doorbell write is bounded by the grant the arm
            // recorded (F-VIRT-1-2) — `bar_len` travels in the armed
            // tuple's single table-lock hold, never a split second read.
            Some((bar, Some(notify_off), queue_idx, bar_len)) => {
                Some((bar, notify_off, queue_idx, bar_len))
            }
            Some((_bar, None, _, _)) => return Err(IommuError::UnsafeToEnable),
        };
        #[cfg(not(all(feature = "virtio", feature = "pci-program")))]
        let probe: Option<(u64, u64, u16, u64)> = {
            if armed.is_some() {
                return Err(IommuError::UnsafeToEnable);
            }
            let _ = space;
            None
        };

        // (1) disarm — `queue_armed` cleared + the `iommu_domain` stamp
        // the MAP reader gates on cut, in one handoff-table hold. Absent
        // when nothing active-and-armed names `bdf`.
        #[cfg(feature = "virtio")]
        let disarmed = crate::virtio::handoff::disarm_queue_for_bdf(bdf);
        #[cfg(not(feature = "virtio"))]
        let disarmed = false;

        // (2) revoke — every recorded mapping unmapped + invalidated, the
        // closing post-walk proving every former leaf not-present.
        let revoked = if has_mappings {
            self.revoke_domain_mappings(live_did, space).map_err(|err| {
                crate::serial_println!(
                    "[P35-DRAIN-FAIL] bdf={} did={} leg=revoke err={:?}",
                    bdf,
                    live_did.0,
                    err
                );
                err
            })?
        } else {
            0
        };

        // (3) deterministic fault-probe — the armed leg only: doorbell
        // the disarmed queue against the now-revoked IOVAs; hardware MUST
        // record the fault. The bounded poll is the n-34-2 posted-write
        // window's honest read — observed, never claimed fenced. n-35-1
        // (37.6): the doorbell's index is the armed entry's own record,
        // never the unconditional 0.
        #[cfg(all(feature = "virtio", feature = "pci-program"))]
        let probe_ok = match probe {
            Some((bar, notify_off, queue_idx, bar_len)) => {
                let mut observed = false;
                if crate::virtio::transport::mmio::notify_queue(bar, notify_off, queue_idx, bar_len)
                    .is_ok()
                {
                    // m-35-1: the poll admits only a fault recorded
                    // against THIS device's requester-id — a foreign or
                    // stale record keeps polling within the same budget.
                    let requester =
                        intel_encoding::vtd_source_id(bdf.bus, bdf.device, bdf.function);
                    for _ in 0..4_000_000u32 {
                        if let Some((fsts, lo, hi)) =
                            self.nonzero_fault_snapshot(Some(requester))
                        {
                            crate::serial_println!(
                                "[P35-PROBE] bdf={} fsts={:#010x} frcd={:#x}:{:#x}",
                                bdf,
                                fsts,
                                lo,
                                hi
                            );
                            observed = true;
                            break;
                        }
                        core::hint::spin_loop();
                    }
                }
                let stats = self.drain_faults(space);
                crate::serial_println!(
                    "[P35-PROBE] bdf={} did={} observed={} records={}",
                    bdf,
                    live_did.0,
                    observed,
                    stats.records
                );
                observed
            }
            None => true,
        };
        #[cfg(not(all(feature = "virtio", feature = "pci-program")))]
        let probe_ok = true;

        // (4) shared detach tail — ALWAYS runs: on a probe failure it
        // still lands the device blocked (denied-but-intact — the safe
        // direction), then the typed refusal returns.
        let tail = self.detach_and_deprogram(live_did, bdf);
        if !probe_ok {
            crate::serial_println!(
                "[P35-DRAIN-FAIL] bdf={} did={} leg=probe tail_ok={}",
                bdf,
                live_did.0,
                tail.is_ok()
            );
            tail?;
            return Err(IommuError::HardwareTimeout);
        }
        tail.map_err(|err| {
            crate::serial_println!(
                "[P35-DRAIN-FAIL] bdf={} did={} leg=detach err={:?}",
                bdf,
                live_did.0,
                err
            );
            err
        })?;
        let new_did = self.blocked_domain.ok_or(IommuError::ProgramGuardFailed)?;
        crate::serial_println!(
            "[P35-DRAIN] bdf={} old_did={} new_did={} disarmed={} revoked={} probe={}",
            bdf,
            live_did.0,
            new_did.0,
            disarmed,
            revoked,
            probe.is_some()
        );
        Ok(())
    }

    /// Host-harness arm (the `detach_and_deprogram` precedent — the
    /// bookkeeping mirror that IS the production AMD-Vi fail-safe
    /// shape): no MMIO target exists, so the sequence is bookkeeping
    /// plus the REAL entry-table disarm — `queue_armed` cleared and the
    /// `iommu_domain` stamp cut on the mounted handoff table (the
    /// provable part of the handshake). The revoke leg clears the
    /// recorded mappings (no tables exist to leak); the probe leg is
    /// absent by construction; the detach tail is its own host arm. The
    /// gate prefix and the provability refusal are verbatim the program
    /// arm's — an armed queue with no doorbell surface refuses
    /// `UnsafeToEnable` before any leg.
    #[cfg(all(test, not(feature = "iommu-program")))]
    pub(crate) fn drain_held_binding(
        &mut self,
        bdf: Bdf,
        expected_did: DmaDomainId,
    ) -> Result<(), IommuError> {
        let live_did = self
            .assignment_domain(bdf)
            .ok_or(IommuError::DomainNotFound)?;
        if Some(live_did) == self.blocked_domain {
            return Ok(());
        }
        if live_did != expected_did {
            return Err(IommuError::PermissionDenied);
        }
        let armed = crate::virtio::handoff::armed_notify_for_bdf(bdf);
        let has_mappings = !self.domain(live_did)?.mappings.is_empty();
        if armed.is_none() && !has_mappings {
            return self.release_held_binding(bdf, expected_did);
        }
        if matches!(armed, Some((_, None, _, _))) {
            return Err(IommuError::UnsafeToEnable);
        }
        let disarmed = crate::virtio::handoff::disarm_queue_for_bdf(bdf);
        let revoked = if has_mappings {
            let count = self.domain(live_did)?.mappings.len();
            self.domain_mut(live_did)?.mappings.clear();
            count
        } else {
            0
        };
        self.detach_and_deprogram(live_did, bdf).map_err(|err| {
            crate::serial_println!(
                "[P35-DRAIN-FAIL] bdf={} did={} leg=detach err={:?}",
                bdf,
                live_did.0,
                err
            );
            err
        })?;
        let new_did = self.blocked_domain.ok_or(IommuError::ProgramGuardFailed)?;
        crate::serial_println!(
            "[P35-DRAIN] bdf={} old_did={} new_did={} disarmed={} revoked={} probe=false",
            bdf,
            live_did.0,
            new_did.0,
            disarmed,
            revoked
        );
        Ok(())
    }

    /// The manager-held form of `revoke_domain_mappings` — the same
    /// unmap→invalidate→post-walk-proof sequence — for callers already
    /// inside SMOKE_MANAGER (the held drain's revoke leg); the free
    /// function delegates here.
    #[cfg(feature = "iommu-program")]
    /// F-39-2-A: `space` is the caller's own CAP_SPACE hold — each
    /// retired record decrements `dma_ref_count` through it, keeping
    /// the lock order CAP_SPACE → SMOKE_MANAGER verbatim (the
    /// `drain_faults` precedent).
    pub(crate) fn revoke_domain_mappings(
        &mut self,
        domain: DmaDomainId,
        space: &mut crate::cap::space::CapabilitySpace,
    ) -> Result<usize, IommuError> {
        // Backend of the domain's own devices (GAP-25-7): the post-revoke
        // walk must read that backend's PTE format.
        let backend = self.domain_table_backend(self.domain(domain)?)?;
        let aw = match backend {
            IommuBackendKind::IntelVtd => self.domain_intel_aw(self.domain(domain)?)?,
            IommuBackendKind::AmdVi => 0,
        };
        let walk = |root: PhysAddr, iova: u64| -> Result<u64, IommuError> {
            match backend {
                IommuBackendKind::IntelVtd => intel_vtd::read_leaf_pte(root, iova, aw),
                IommuBackendKind::AmdVi => amd_vi::read_leaf_pte(root, iova),
            }
        };

        let snapshot: heapless::Vec<(u64, u64), 8> = self
            .domain(domain)?
            .mappings
            .iter()
            .map(|m| (m.iova.0, m.len))
            .collect();
        // w9-iommu-nested-shadow: the shadowed first-level ledger dies
        // with its domain -- drain-by-record on the FL ledger's OWN
        // `(gpa, len)` claim tuples. F-IOM2-4 (corr-w25-iommu2): the
        // drain used to feed the SL `(iova, len)` snapshot into the
        // gpa-keyed `unmap_fl` and `let _ =`-swallow every verdict, so
        // the documented twins drain could never fire and
        // `fl_mappings.clear()` masked the misses. This leg precedes
        // the SL-empty early return -- an FL-only domain still drains;
        // misses and refusals surface on serial like the map-unwind
        // siblings, and the residue clear below is logged, never a
        // silent mask.
        let fl_snapshot: heapless::Vec<(u64, u64), 8> = self
            .domain(domain)?
            .fl_mappings
            .iter()
            .map(|m| (m.gpa.0, m.len))
            .collect();
        for &(gpa, len) in fl_snapshot.iter() {
            match self.unmap_fl(domain, Gpa(gpa), len) {
                Ok(Some(_)) => {}
                Ok(None) => crate::serial_println!(
                    "[IOMMU] revoke FL drain miss gpa={:#x} len={:#x}",
                    gpa,
                    len
                ),
                Err(err) => crate::serial_println!(
                    "[IOMMU] revoke FL drain refused gpa={:#x} len={:#x} err={:?}",
                    gpa,
                    len,
                    err
                ),
            }
        }
        {
            let domain_ref = self.domain_mut(domain)?;
            if !domain_ref.fl_mappings.is_empty() {
                crate::serial_println!(
                    "[IOMMU] revoke FL drain residue count={}",
                    domain_ref.fl_mappings.len()
                );
                domain_ref.fl_mappings.clear();
            }
        }
        if snapshot.is_empty() {
            // F-IO-5 (audit-iommu): the domain exists -- the
            // `self.domain(domain)?` probe above already proved
            // presence -- so an empty mapping set is a truthful
            // no-op drain (zero ranges revoked), not the absence
            // variant callers distinguish gone-vs-drained through.
            return Ok(0);
        }
        for &(iova, len) in snapshot.iter() {
            // F-39-2-A: the retired record carries its own hpa — the
            // frames' retention releases as each mapping dies, inside
            // the same revoke pass the SLPT leaves clear under.
            if let Some(m) = self.unmap_iova(domain, Iova(iova), len)? {
                space.dma_release_phys_range(m.hpa.0, m.len);
            }
            self.flush_iotlb_domain(domain)?;
        }

        // Post-unmap fail-closed proof: no former leaf may still be present.
        let root = self
            .domain(domain)?
            .second_level_root
            .ok_or(IommuError::DomainNotFound)?;
        for &(iova, len) in snapshot.iter() {
            for page in 0..(len / PAGE_SIZE) {
                let iova_page = self::bounds::page_address(iova, page, PAGE_SIZE)?;
                // F-IOM2-2 (corr-w25-iommu2): "present" is the
                // architected perm mask, not the Read bit alone -- a
                // write-only leaf (SLPT_RW) still armed is a real
                // leak. `& 0x3` covers Intel SLPT R|W; AMD leaves are
                // always written P=1 so the superset is exact there.
                if walk(root, iova_page)? & 0x3 != 0 {
                    crate::serial_println!("[IOMMU] revoke leak iova={:#x}", iova_page);
                    return Err(IommuError::ProgramGuardFailed);
                }
            }
        }
        Ok(snapshot.len())
    }

    /// The manager-held form of `drain_faults` — the same per-Intel-unit
    /// drain pass — for callers already holding SMOKE_MANAGER (the held
    /// drain's probe leg, the quiesce door's closing pass). `space` is
    /// the caller's own CAP_SPACE hold — the lock order stays
    /// CAP_SPACE → SMOKE_MANAGER verbatim.
    #[cfg(feature = "iommu-program")]
    pub(crate) fn drain_faults(
        &self,
        space: &mut crate::cap::space::CapabilitySpace,
    ) -> fault::DrainStats {
        let mut budget = fault::DomainDrainBudget::new();
        let mut total = fault::DrainStats::default();
        for index in 0..self.units.len() {
            match intel_vtd::drain_unit_faults(self, index, space, &mut budget) {
                Ok(stats) => {
                    // P37-R2/R5: the delivered arm was invisible — the
                    // per-unit stats line makes every link observable at
                    // the door boundary before merging into the total.
                    if stats.records != 0 || stats.overflows != 0 {
                        crate::serial_println!(
                            "[P37-FAULT] drain unit={} delivered={} marked={} unresolved={}",
                            index,
                            stats.delivered,
                            stats.marked,
                            stats.unresolved
                        );
                    }
                    total.merge(&stats);
                }
                Err(err) => {
                    crate::serial_println!("[IOMMU][VT-d] drain unit={} failed: {:?}", index, err)
                }
            }
        }
        if total.records != 0 || total.overflows != 0 {
            crate::serial_println!(
                "[IOMMU][VT-d] drain pass records={} delivered={} unresolved={} marked={} deferred={} overflow={}",
                total.records,
                total.delivered,
                total.unresolved,
                total.marked,
                total.deferred,
                total.overflows
            );
        }
        total
    }

    /// The manager-held form of `nonzero_fault_snapshot` — the same
    /// FSTS/FRCD scan across Intel units — for callers already holding
    /// SMOKE_MANAGER (the held drain's bounded probe poll). m-35-1:
    /// when `requester` names a source-id, a nonzero hit whose FRCD
    /// hi-qword requester-id does not match is SKIPPED — the record
    /// belongs to a different device and the caller's poll keeps its
    /// budget instead of admitting a foreign fault.
    #[cfg(all(feature = "iommu-program", feature = "pci-program"))]
    pub(crate) fn nonzero_fault_snapshot(
        &self,
        requester: Option<u16>,
    ) -> Option<(u32, u64, u64)> {
        for unit in self.units.iter() {
            if unit.backend != IommuBackendKind::IntelVtd {
                continue;
            }
            let Some(caps) = unit.intel_caps else {
                continue;
            };
            if let Ok((fsts, lo, hi)) = intel_vtd::read_fault_regs(unit.register_base, &caps) {
                if fsts != 0 || lo != 0 || hi != 0 {
                    if requester.map_or(false, |sid| {
                        u64::from(sid) != hi & intel_encoding::FRCD_SID_MASK
                    }) {
                        continue;
                    }
                    return Some((fsts, lo, hi));
                }
            }
        }
        None
    }

    /// R0.6 §4.5 step 2/3 for a whole domain (R0.7 25.13b, F-4):
    /// quiesce+clear the context entry of EVERY device still assigned to
    /// `domain` — siblings share the stamped DID and the blast radius, so
    /// clearing only the faulting requester would leave the rest live
    /// while the domain reads Quarantined. Each device's covering unit
    /// resolves scope-exactly; a unit without a programmed root table
    /// cannot hold a live CE and is skipped. The 25.5 domain-scoped
    /// `InvalidatePlan` then runs once via `flush_domain` (DID-scoped on
    /// every Intel unit — the only units that can cache these
    /// translations). Borrows the manager — the drain caller already
    /// holds `SMOKE_MANAGER`, so this never re-locks it. Any failure →
    /// `Err` → the caller leaves `containment_confirmed` false (fail
    /// closed). `Ok(n)` = n context entries provably cleared.
    ///
    /// Phase 35.1: this is the SHARED inner — `quarantine_domain` (the
    /// fault path's terminal posture) and `quiesce_domain_devices` (the
    /// door's cooperative, transient posture) are the two callers over
    /// this one sequence — a parameterization, not a second sequence.
    #[cfg(feature = "iommu-program")]
    fn clear_domain_contexts(&self, domain: DmaDomainId) -> Result<usize, IommuError> {
        // The domain must resolve before any leg runs — a quiesce or
        // quarantine on an absent domain is `DomainNotFound`, never a
        // vacuous Ok(0) (honest-or-absent).
        let _ = self.domain(domain)?;
        let mut quiesced = 0usize;
        for assignment in self
            .assignments
            .iter()
            .filter(|entry| entry.domain == domain)
        {
            let unit_index = self.covering_unit_index(assignment.bdf)?;
            let unit = &self.units[unit_index];
            if unit.backend != IommuBackendKind::IntelVtd {
                // m-2 (26.9): AMD-Vi units have no context-clear writer
                // this phase — erroring wedged the whole quarantine
                // (every later Intel device stayed live). Skipping is
                // the fail-safe fallback: the device keeps its record,
                // the domain's Intel devices still quiesce, and nothing
                // claims an AMD quiesce that never ran.
                crate::serial_println!(
                    "[IOMMU] quarantine: non-Intel covering unit for {} — no CE to clear; skipped",
                    assignment.bdf
                );
                continue;
            }
            let Some(root) = unit.tables.intel_root else {
                // No root table was ever programmed on this unit — no CE
                // can exist to clear.
                continue;
            };
            let sid = intel_encoding::vtd_source_id(
                assignment.bdf.bus,
                assignment.bdf.device,
                assignment.bdf.function,
            );
            intel_vtd::quarantine_device_context(root, sid);
            quiesced += 1;
        }
        intel_vtd::flush_domain(self, domain, None)?;
        Ok(quiesced)
    }

    /// Domain-wide quarantine — the PFA fault path's terminal posture
    /// over the shared `clear_domain_contexts` sequence.
    #[cfg(feature = "iommu-program")]
    pub(crate) fn quarantine_domain(&self, domain: DmaDomainId) -> Result<usize, IommuError> {
        self.clear_domain_contexts(domain)
    }

    /// Phase 35.1 / P35-R2 (honest-or-absent quiesce): the cooperative
    /// quiesce's hardware leg — the same `clear_domain_contexts` sequence
    /// (per-device CE→blocked-posture clear + the 25.5 domain-scoped
    /// flush), one parameterization of `quarantine_domain`, not a second
    /// sequence. The posture is TRANSIENT: assignments stay naming
    /// `domain` (detach still resolves them) and the door commits the
    /// closing lifecycle state only on `Ok` — a leg failure propagates
    /// and the door falls back to `Quarantined`+unconfirmed (fail
    /// closed). The closing fault drain runs door-side over this same
    /// manager hold.
    #[cfg(feature = "iommu-program")]
    pub fn quiesce_domain_devices(&self, domain: DmaDomainId) -> Result<usize, IommuError> {
        let cleared = self.clear_domain_contexts(domain)?;
        crate::serial_println!("[P35-QUIESCE] did={} cleared={}", domain.0, cleared);
        Ok(cleared)
    }

    /// Host-harness arm (the `detach_and_deprogram` precedent): no MMIO
    /// target exists, so the sequence is the bookkeeping mirror — the
    /// domain must resolve, then every assignment naming it counts only
    /// when an Intel unit covers it AND that unit carries a programmed
    /// root (the m-2 non-Intel skip + the no-root skip carried verbatim,
    /// minus the MMIO legs). The CE-clear + flush ordering pins live on
    /// the program arm's source.
    #[cfg(all(test, not(feature = "iommu-program")))]
    pub fn quiesce_domain_devices(&self, domain: DmaDomainId) -> Result<usize, IommuError> {
        let _ = self.domain(domain)?;
        let mut cleared = 0usize;
        for assignment in self
            .assignments
            .iter()
            .filter(|entry| entry.domain == domain)
        {
            let covered_by_intel = self.units.iter().any(|unit| {
                unit.backend == IommuBackendKind::IntelVtd
                    && unit.covers(assignment.bdf) == IommuCoverage::Known
                    && unit.tables.intel_root.is_some()
            });
            if covered_by_intel {
                cleared += 1;
            }
        }
        crate::serial_println!("[P35-QUIESCE] did={} cleared={}", domain.0, cleared);
        Ok(cleared)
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
                // Step 9 PREP: bounded map/unmap/flush round-trip + fault-path
                // self-test, after broker ownership and before user-space.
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

    // 25.11 emulated-lane evidence: one production drain pass after
    // program + selftest — zero-fault state or hardware-recorded records
    // alike. The manager guard is released first: drain_faults takes
    // CAP_SPACE → SMOKE_MANAGER.
    drop(manager);
    let stats = drain_faults();
    crate::serial_println!(
        "[IOMMU] drain pass post-program records={} delivered={} unresolved={} marked={} deferred={} overflows={}",
        stats.records,
        stats.delivered,
        stats.unresolved,
        stats.marked,
        stats.deferred,
        stats.overflows,
    );

    // 24.8d (Phase-25.10 deferral): the DMAR→inventory join ran before
    // this pass, so the frozen records' install-time mirror is always
    // `absent()`. Republish each joined unit's realized IR state through
    // the post-freeze overlay seam (`platform::wiring`) — the §5.1 gate
    // reads the program outcome, not the absent default.
    #[cfg(feature = "r02b-i1-logical-topology")]
    {
        let republished = crate::platform::wiring::republish_dmar_unit_ir();
        crate::serial_println!(
            "[IOMMU] republished unit IR state units={}",
            republished
        );
    }
}

fn is_page_aligned(value: u64) -> bool {
    value & (PAGE_SIZE - 1) == 0
}

/// Thread-safe wrapper for mapping an IOVA range in a DMA domain.
/// m-35-2: `bdf` re-validates inside the manager hold — the DID the
/// caller read door-side must still be `bdf`'s live assignment, else a
/// stale `iommu_domain` stamp would plant guest IOVAs into a domain the
/// device no longer resolves (the flagged split-read map channel).
pub fn map_domain_iova(
    bdf: Bdf,
    domain: DmaDomainId,
    iova: Iova,
    hpa: Hpa,
    len: u64,
    perms: DmaPerms,
) -> Result<(), IommuError> {
    let mut manager = SMOKE_MANAGER.lock();
    #[cfg(any(feature = "iommu-program", test))]
    {
        if manager.assignment_domain(bdf) != Some(domain) {
            return Err(IommuError::PermissionDenied);
        }
    }
    #[cfg(not(any(feature = "iommu-program", test)))]
    let _ = bdf;
    manager.map_iova(domain, iova, hpa, len, perms)
}

/// Thread-safe wrapper for unmapping an IOVA range in a DMA domain.
/// F-39-2-A: returns the retired record so the caller can release the
/// frames' `dma_ref_count` by the record's own `hpa`.
pub fn unmap_domain_iova(
    domain: DmaDomainId,
    iova: Iova,
    len: u64,
) -> Result<Option<DmaMapping>, IommuError> {
    SMOKE_MANAGER.lock().unmap_iova(domain, iova, len)
}

/// w9-iommu-nested-shadow: thread-safe wrapper for planting a shadowed
/// first-level record (`gva -> gpa`) on `domain`. `bdf` re-validates
/// inside the manager hold exactly as `map_domain_iova` - the recorded
/// device-set member the door plants through must still resolve `domain`.
pub fn map_domain_fl(
    bdf: Bdf,
    domain: DmaDomainId,
    gva: Gva,
    gpa: Gpa,
    len: u64,
    perms: DmaPerms,
) -> Result<(), IommuError> {
    let mut manager = SMOKE_MANAGER.lock();
    #[cfg(any(feature = "iommu-program", test))]
    {
        if manager.assignment_domain(bdf) != Some(domain) {
            return Err(IommuError::PermissionDenied);
        }
    }
    #[cfg(not(any(feature = "iommu-program", test)))]
    let _ = bdf;
    manager.map_fl(domain, gva, gpa, len, perms)
}

/// w9-iommu-nested-shadow: thread-safe wrapper for draining a shadowed
/// first-level record - the claim tuple is `(gpa, len)`, the same one
/// every door-side drain already holds.
pub fn unmap_domain_fl(
    domain: DmaDomainId,
    gpa: Gpa,
    len: u64,
) -> Result<Option<FlMapping>, IommuError> {
    SMOKE_MANAGER.lock().unmap_fl(domain, gpa, len)
}

/// w9-iommu-nested-shadow: the door's capability consult — true iff the
/// domain's live coverage carries a first-level arm on every assigned
/// device (`IommuManager::domain_fl_capable`). Absent domain → false.
#[cfg(any(feature = "iommu-program", test))]
pub fn domain_fl_capable(domain: DmaDomainId) -> bool {
    let manager = SMOKE_MANAGER.lock();
    match manager.domain(domain) {
        Ok(domain_ref) => manager.domain_fl_capable(domain_ref),
        Err(_) => false,
    }
}

/// Thread-safe wrapper for flushing IOMMU IOTLB cache.
pub fn flush_domain_iotlb() -> Result<(), IommuError> {
    SMOKE_MANAGER.lock().flush_iotlb()
}

/// Thread-safe wrapper for the domain-scoped IOTLB flush (P25-R4 /
/// Phase-25.5 InvalidatePlan): on Intel the descriptors name `domain`'s
/// DID instead of falling back to the §5.5 global flush. Callers holding
/// a `DmaDomainId` prefer this over `flush_domain_iotlb`.
#[cfg(feature = "iommu-program")]
pub fn flush_iotlb_domain(domain: DmaDomainId) -> Result<(), IommuError> {
    SMOKE_MANAGER.lock().flush_iotlb_domain(domain)
}

/// G3 debug: read-only VT-d fault register snapshot (FSTS, FRCD lo/hi) from
/// the first Intel unit, for the bounded ISR-poll diagnostics.
#[cfg(feature = "iommu-program")]
pub fn intel_fault_snapshot() -> Option<(u32, u64, u64)> {
    let (base, caps) = SMOKE_MANAGER
        .lock()
        .units
        .iter()
        .find(|u| u.backend == IommuBackendKind::IntelVtd)
        .and_then(|u| u.intel_caps.map(|caps| (u.register_base, caps)))?;
    intel_vtd::read_fault_regs(base, &caps).ok()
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

/// A-D1-8 (w6-sf-dma-program): extend `domain`'s bound authority by one
/// approved span — the `SYS_SHAREDFRAME_DMA_PROGRAM` door's authority
/// leg. The attach-opened authority binds with zero approved ranges
/// (`open_authorized_domain` records the broker's own `DmaDomainAuthority`
/// whole); the SharedFrame holder's WRITE is the delegation proof that
/// lets the door approve exactly the window's `[iova, iova+len)` at
/// device R|W — the ceiling every bound install's `perms ⊆ cap rights`
/// row already fits inside. Idempotent: a span the authority already
/// covers authorizes without re-adding (the re-program arm); any other
/// rejection fails closed.
#[cfg(feature = "iommu-program")]
pub fn authorize_domain_iova_span(
    domain: DmaDomainId,
    iova: u64,
    len: u64,
) -> Result<(), IommuError> {
    let mut manager = SMOKE_MANAGER.lock();
    let permissions = DmaPermissions {
        read: true,
        write: true,
    };
    let authority = manager
        .domain_mut(domain)?
        .authority
        .as_mut()
        .ok_or(IommuError::PermissionDenied)?;
    match authority.authorize(iova, len, permissions) {
        Ok(_) => Ok(()),
        Err(IntegrationError::RangeNotAuthorized) => authority
            .add_range(iova, len, permissions, DmaBufferKind::Pinned)
            .map_err(|_| IommuError::PermissionDenied),
        Err(_) => Err(IommuError::PermissionDenied),
    }
}

/// Attach `bdf` to `domain` and program the real Root→Context routing so the
/// device's DMA requests are translated through the authorized domain's
/// second-level tables. Replaces the Phase-3 memory-only assignment.
///
/// P27 (27.7, REV-25 F-17) — §5.1 boundary: this manager-level attach does
/// NOT run the §5.1 attach verdict; the gated path is the claim-domain one
/// (`dma_domain_attach_device` → `attach_gate_program_irte`, which programs
/// the IRTE then runs `attach_verdict`, unwinding both on refusal). The one
/// caller this bypass serves is the G3 boot selftest
/// (`virtio::boot_selftest`), which attaches before any claim exists — the
/// bypass is the documented §5.2 exception for IR-absent/boot-fixed windows,
/// not a hole in the claim path.
#[cfg(feature = "iommu-program")]
pub fn attach_and_program_device(
    domain: DmaDomainId,
    bdf: crate::pci::device::Bdf,
) -> Result<(), IommuError> {
    let mut manager = SMOKE_MANAGER.lock();
    // Resolve BEFORE recording the assignment (GAP-25-6/7): a device no
    // unit covers, or one claimed by conflicting scopes, is refused
    // outright — it is never attached and never programmed.
    let (unit_index, backend) = manager.device_backend(bdf)?;
    // §5.4 step 5 (R0.7 25.8, P25-R5): when the covering Intel unit has IR
    // enabled, the device's source-id IRTE must be programmed *before* the
    // attach completes — the hardware needs the route live the moment the
    // context is, so the order itself cannot move (a failed entry refuses
    // the attach, fail closed). F-IOMMU-1-8 (audit-iommu-1): the unwind
    // for every post-IRTE failure is therefore carried INSIDE this
    // function — never a caller-must contract. `GateIrteLease` provenance
    // decides whether teardown touches the slot on every arm it reaches:
    // the post-IRTE assign Err arm tears down via
    // `unprogram_irte_under_lease`, and the `ensure_domain_root` /
    // `program_device_context` Err arms carry the lease-derived
    // `preserve_irte` through `unprogram_device_context`'s own IRTE leg
    // (iommu-r1-corr, F-IOMMU-REV-1-1) — a sid slot that pre-dated this
    // call (boot-provisioned or a prior gate's survivor) is preserved
    // byte-identical (the M-34-1 provenance shape).
    let irte_lease = if backend == IommuBackendKind::IntelVtd
        && manager.units[unit_index].ir.is_enabled()
    {
        let lease = GateIrteLease::capture(&manager.units[unit_index].ir, bdf);
        if let Err(err) = intel_vtd::program_device_irte(&mut manager, bdf) {
            // F-IOM2-5 (corr-w25-iommu2): a post-note_sid failure
            // (IEC timeout) escapes with the gate-created sid claim +
            // written IRTE live -- run the same provenance-gated
            // teardown consult the attach_device arm runs before the
            // refusal propagates.
            unprogram_irte_under_lease(&mut manager, unit_index, Some(lease), bdf);
            return Err(err);
        }
        Some(lease)
    } else {
        None
    };
    if let Err(err) = manager.attach_device(domain, bdf) {
        // Only the IRTE leg ran — the provenance-gated teardown restores
        // the pre-call table state before the refusal escapes.
        unprogram_irte_under_lease(&mut manager, unit_index, irte_lease, bdf);
        return Err(err);
    }
    let second_level_root = match manager.ensure_domain_root(domain, backend) {
        Ok(root) => root,
        Err(err) => {
            unwind_attached_device(
                &mut manager,
                unit_index,
                domain,
                backend,
                irte_lease,
                bdf,
            );
            return Err(err);
        }
    };
    if let Err(err) = match backend {
        IommuBackendKind::IntelVtd => {
            intel_vtd::program_device_context(&mut manager, domain, bdf, second_level_root)
        }
        // AMD-Vi has no per-device context writer yet (F-15-2): the
        // device stays under the blocked DTE table — fail closed.
        IommuBackendKind::AmdVi => Ok(()),
    } {
        unwind_attached_device(
            &mut manager,
            unit_index,
            domain,
            backend,
            irte_lease,
            bdf,
        );
        return Err(err);
    }
    // 24.8d (Phase-25.10 deferral): the attach materialized `domain`'s
    // DID for `bdf` — stamp it on the virtio handoff entry when one is
    // already registered so `entry.iommu_domain` agrees with the cap's
    // `DmaDomainObject.iommu_domain` (the SYS_VIRTIO_DMA_* readers and
    // the revoke path consult it). Pre-registration attach (the G3 boot
    // selftest orders attach before `register_device`) finds no entry —
    // the explicit `handoff::set_iommu_domain` stamps it later.
    #[cfg(feature = "virtio")]
    crate::virtio::handoff::set_iommu_domain_for_bdf(bdf, domain);
    Ok(())
}

/// F-IOMMU-1-8 (audit-iommu-1): drop the IRTE this call's program leg
/// created — provenance-gated by `GateIrteLease`, so a sid slot that
/// pre-dated the call survives byte-identical. Teardown residue is
/// serial-logged; the primary error propagates from the caller.
///
/// iommu-r1-corr (F-IOMMU-REV-1-1): on the `unwind_attached_device` arm
/// this leg is now the belt — the lease-derived `preserve_irte` already
/// gated the IRTE drop inside `unprogram_device_context`, so this
/// consult only retries a partial teardown that left the sid recorded
/// (and is the sole teardown on the `attach_device` arm, where no
/// context leg exists).
#[cfg(feature = "iommu-program")]
fn unprogram_irte_under_lease(
    manager: &mut IommuManager,
    unit_index: usize,
    lease: Option<GateIrteLease>,
    bdf: Bdf,
) {
    if let Some(lease) = lease {
        if !lease.slot_preexisted() {
            if let Err(err) = intel_vtd::unprogram_device_irte(manager, unit_index, bdf) {
                crate::serial_println!(
                    "[IOMMU] attach unwind residue: IRTE teardown {:?} for {}",
                    err,
                    bdf
                );
            }
        }
    }
}

/// F-IOMMU-1-8 (audit-iommu-1): post-attach unwind mirroring
/// `detach_and_deprogram`'s hardware-before-bookkeeping tail — unprogram
/// the context entry, re-point the assignment into the blocked domain,
/// then the provenance-gated IRTE teardown. The AMD arm logs the same
/// fail-safe as detach (no DTE quiesce exists; the blocked re-point
/// still denies). Every residue is serial-logged.
///
/// iommu-r1-corr (F-IOMMU-REV-1-1): the `GateIrteLease` consult reaches
/// the context leg directly — `unprogram_device_context` takes the
/// `preserve_irte` derived here, so the byte-identical IRTE preservation
/// holds on EVERY arm that runs this unwind, not just the attach_device
/// arm. The trailing `unprogram_irte_under_lease` stays as the belt for
/// a partial context teardown (e.g. an IEC invalidate refusal leaves
/// the sid recorded — the lease consult retries the clear there).
#[cfg(feature = "iommu-program")]
fn unwind_attached_device(
    manager: &mut IommuManager,
    unit_index: usize,
    domain: DmaDomainId,
    backend: IommuBackendKind,
    lease: Option<GateIrteLease>,
    bdf: Bdf,
) {
    match backend {
        IommuBackendKind::IntelVtd => {
            // The lease provenance reaches the context leg: a sid slot
            // that pre-dated the gate survives byte-identical; only a
            // slot the gate itself created is dropped by this leg.
            let preserve_irte = lease.map_or(false, GateIrteLease::slot_preexisted);
            if let Err(err) =
                intel_vtd::unprogram_device_context(manager, domain, bdf, preserve_irte)
            {
                crate::serial_println!(
                    "[IOMMU] attach unwind residue: context clear {:?} for {}",
                    err,
                    bdf
                );
            }
        }
        IommuBackendKind::AmdVi => {
            crate::serial_println!(
                "[IOMMU] attach unwind on AMD-Vi unit bdf={} — no DTE quiesce; assignment blocked",
                bdf
            );
        }
    }
    if let Err(err) = manager.set_blocked_domain(bdf) {
        crate::serial_println!(
            "[IOMMU] attach unwind residue: blocked re-point {:?} for {}",
            err,
            bdf
        );
    }
    unprogram_irte_under_lease(manager, unit_index, lease, bdf);
}

/// P34.6 (M-34-1): provenance token for the §5.1 gate → post-gate unwind
/// pair. `slot_preexisted` records whether `bdf`'s sid already carried a
/// programmed claim when the gate ran — a boot-provisioned IRTE (PHASE4
/// `note_sid`-provisioned, or a prior gate's surviving slot) — versus a
/// slot the gate itself created. The unwind consumes the lease and skips
/// the teardown when the slot pre-dated the gate: same sid ⇒ the encoded
/// IRTE is identical, so preserving it restores the pre-gate state
/// exactly — a refused release of a live boot-held binding keeps the
/// device's MSI route instead of silently severing it.
#[derive(Debug, Clone, Copy)]
#[cfg(any(feature = "iommu-program", test))]
pub struct GateIrteLease {
    bdf: Bdf,
    slot_preexisted: bool,
}

#[cfg(any(feature = "iommu-program", test))]
impl GateIrteLease {
    /// Capture pre-gate provenance — call BEFORE `program_device_irte`
    /// (its `note_sid` would erase the distinction).
    pub(crate) fn capture(ir: &IommuIrState, bdf: Bdf) -> Self {
        let sid = intel_encoding::vtd_source_id(bdf.bus, bdf.device, bdf.function);
        Self {
            bdf,
            slot_preexisted: ir.sid_programmed(sid),
        }
    }

    pub const fn bdf(self) -> Bdf {
        self.bdf
    }

    /// `true` when the sid's slot already carried a programmed claim before
    /// the gate ran — the unwind must preserve it.
    pub const fn slot_preexisted(self) -> bool {
        self.slot_preexisted
    }
}

/// §5.1 attach gate on the LIVE manager state (R0.7 25.13b, F-5).
///
/// The frozen inventory's `IommuIrState` can never name a sid that is
/// only recorded during attach — a verdict on it is circular (the only
/// `note_sid` writer was inside the gated attach, and the tree is never
/// republished). This leg instead runs the real sequence the §5.1
/// predicate checks, on the covering unit's live `ir` record:
///
///   coverage → IRTE program → sid record → `attach_verdict`
///
/// `program_device_irte` writes the device's IRTE and records the sid;
/// `attach_verdict` then reads that record, so a legal first attach
/// passes. A refused verdict unwinds the IRTE only when the gate created
/// the slot (the `GateIrteLease` provenance — M-34-1): a slot that
/// pre-dated the gate stays programmed, byte-identical to what it
/// replaced. Non-Intel coverage and IR-off units refuse
/// `UnsupportedIommu` / `UnsafeToEnable` (fail closed, same polarity the
/// frozen gate had). Context programming (`attach_and_program_device`)
/// still runs after this leg — the gate proves the route; the attach
/// binds it.
#[cfg(feature = "iommu-program")]
pub fn attach_gate_program_irte(
    bdf: crate::pci::device::Bdf,
) -> Result<GateIrteLease, IommuError> {
    let mut manager = SMOKE_MANAGER.lock();
    let unit_index = manager.covering_unit_index(bdf)?;
    if manager.units[unit_index].backend != IommuBackendKind::IntelVtd {
        return Err(IommuError::UnsupportedIommu);
    }
    // M-34-1 provenance: capture BEFORE program — `program_device_irte`'s
    // `note_sid` would erase the pre-existing-slot distinction.
    let lease = GateIrteLease::capture(&manager.units[unit_index].ir, bdf);
    if let Err(err) = intel_vtd::program_device_irte(&mut manager, bdf) {
        // F-IOM2-5 (corr-w25-iommu2): same teardown as the
        // verdict-refused arm below -- a post-note_sid failure must
        // not leave the gate-created sid claim + written IRTE
        // surviving a refused attach.
        unprogram_irte_under_lease(&mut manager, unit_index, Some(lease), bdf);
        return Err(err);
    }
    let sid = intel_encoding::vtd_source_id(bdf.bus, bdf.device, bdf.function);
    match manager.units[unit_index].ir.attach_verdict(sid) {
        Ok(()) => Ok(lease),
        Err(_) => {
            // §6.6: a refused verdict never leaves an IRTE the gate itself
            // created behind — but a slot that pre-dated the gate is
            // restored, not torn down (identical encode = same payload).
            // F-IO-3 (corr-w25-io-irte): the teardown verdict is
            // classified like `unprogram_irte_under_lease` — a failed
            // IEC keeps the sid recorded (forget_sid trails the
            // invalidate) and possibly a stale cached entry, so the
            // residue is serial-logged, never swallowed.
            if !lease.slot_preexisted() {
                if let Err(err) =
                    intel_vtd::unprogram_device_irte(&mut manager, unit_index, bdf)
                {
                    crate::serial_println!(
                        "[IOMMU][VT-d] gate refusal residue: IRTE teardown {:?} for {}",
                        err,
                        bdf
                    );
                }
            }
            Err(IommuError::UnsafeToEnable)
        }
    }
}

/// Unwind counterpart of `attach_gate_program_irte` (R0.7 25.13b, F-5):
/// drop `bdf`'s IRTE on its covering unit after a post-gate attach step
/// failed and no detach leg can reach it. Provenance-gated by the
/// `GateIrteLease` (M-34-1): a slot that pre-dated the gate is preserved
/// (identical re-encode = restore), so a refused release keeps a live
/// boot-held binding's MSI route. No-op when the device has no coverage
/// or no programmed slot.
#[cfg(feature = "iommu-program")]
pub fn unprogram_irte_for_attach(lease: GateIrteLease) {
    let mut manager = SMOKE_MANAGER.lock();
    let bdf = lease.bdf();
    let Ok(unit_index) = manager.covering_unit_index(bdf) else {
        return;
    };
    if lease.slot_preexisted() {
        crate::serial_println!(
            "[IOMMU][VT-d] IRTE preserved bdf={} — slot pre-dated the gate (refused clean)",
            bdf
        );
        return;
    }
    // F-IO-3 (corr-w25-io-irte): same residue classification as
    // `unprogram_irte_under_lease` — the unprogram verdict is logged,
    // never swallowed; on IEC failure the sid record honestly stays
    // programmed for the retry the record claims.
    if let Err(err) = intel_vtd::unprogram_device_irte(&mut manager, unit_index, bdf) {
        crate::serial_println!(
            "[IOMMU][VT-d] attach unwind residue: IRTE teardown {:?} for {}",
            err,
            bdf
        );
    }
}

/// A-36-2 thread-safe entry for `SYS_INTERRUPT_MSI_BIND`'s route leg —
/// `IommuManager::msi_bind_route` carries the refusal lattice and the
/// authored-IRTE write. The caller holds CAP_SPACE; the lock order
/// stays CAP_SPACE → SMOKE_MANAGER (the `drain_held_binding`
/// precedent).
#[cfg(any(feature = "iommu-program", test))]
pub fn msi_bind_route(
    bdf: crate::pci::device::Bdf,
    vector: u8,
    dest_id: u32,
    table_index: u16,
) -> Result<crate::syscall::MsiRoute, IommuError> {
    SMOKE_MANAGER
        .lock()
        .msi_bind_route(bdf, vector, dest_id, table_index)
}

/// A-36-2 teardown leg — claim-death sweep + mint unwind: unprogram the
/// authored IRTE (index-selective IEC inside) and return the band slot.
/// Runs under the caller's CAP_SPACE hold; SMOKE_MANAGER stays a leaf.
/// Returns the owner verdict (class2-r3, R-CLASS2-R2-1-1): `false` =
/// the route is stale — its band slot is live for a different owner —
/// and the caller must not free `route.vector` (the re-minted binding
/// owns it), OR the IRTE revert left residue (F-IO-2: a failed IEC
/// keeps the authored route possibly cached — the vector stays
/// reserved, fail closed). Live-path callers (unbind/reap on a
/// still-owned route) always see `true`.
#[cfg(any(feature = "iommu-program", test))]
pub fn release_msi_route(route: &crate::syscall::MsiRoute) -> bool {
    SMOKE_MANAGER.lock().release_msi_route(route)
}

/// A-36-2 ISR-side quiesce: the dead-notification evict cannot take
/// SMOKE_MANAGER (interrupt context — the interrupted syscall may hold
/// it), so it writes the authored entry's present bit off directly via
/// the route's cached table base. Best-effort dampening — a stale IEC
/// line may deliver once more into a now-unbound vector; the real
/// teardown (IEC + band free) lands at claim teardown.
///
/// a-class2-corr (F-CLASS-2-2): the write is gated on the band slot's
/// owner generation — checked inside a `SMOKE_MANAGER` *try*-lock, the
/// same lock that serializes every band `alloc_stamped`/`free` (the
/// slot's tag is stamped and cleared under it), so inside the hold the
/// tag can never observe a half-freed or half-reminted slot. Lock
/// order: this take adds no edge — SMOKE_MANAGER stays a leaf acquired
/// bare (the ISR never holds another mutex), and the only existing
/// cross-lock edge onto it is `BOUND_INTERRUPTS` → `SMOKE_MANAGER`
/// (`reap_dead_bound_interrupts` releases routes inside its registry
/// hold) — unchanged.
#[cfg(feature = "iommu-program")]
pub fn quiesce_msi_route(route: &crate::syscall::MsiRoute) {
    #[cfg(target_os = "none")]
    // SAFETY: the authored slot is bounded against the unit's live IR table before the write.
    unsafe {
        // F-IOMMU-1-16 (audit-iommu-1): bound the authored slot against
        // the unit's live IR table before touching it. The evict is
        // ISR-side and cannot block on SMOKE_MANAGER, so the bound is
        // read under `try_lock` — a contended lock (or a table-less
        // unit) skips the best-effort write; the real teardown (IEC +
        // band free) lands via `ORPHANED_MSI_ROUTES`' deferred drain
        // (class2-r2 — the sweep parks the route before quiescing).
        // a-class2-corr (F-CLASS-2-2): bound AND generation under the
        // same SMOKE_MANAGER try-lock — the dead-notification sweep
        // drops BOUND_INTERRUPTS before this write, so a claim
        // teardown may have freed `irte_index` and a fresh bind
        // re-minted it for a different route inside that window;
        // without the owner check the present-bit write would
        // clobber the live binding's IRTE. The band's `owner` tag is
        // the mint's generation — stamped at `alloc_stamped` and
        // cleared at `free`, both under this same SMOKE_MANAGER hold
        // — so a re-minted slot always carries a different tag and
        // the stale route's write is skipped. A vector-keyed tag
        // would not suffice: teardown frees the vector in the same
        // window, so a rebind can legitimately re-mint it here.
        // class2-r2 (R-CLASS2-CORR-1-1): the verdict AND the write run
        // inside the closure — the `MutexGuard` is live at the
        // `write_volatile`, so no teardown+rebind can land between the
        // owner check and the write (the prior tuple-escape left a
        // guard-drop→write window). A contended lock, a freed index,
        // or a foreign tag all skip the write — the deferred drain
        // still guarantees the route's release.
        let _wrote = SMOKE_MANAGER
            .try_lock()
            .map(|manager| {
                let Some(unit) = manager.units.get(route.unit_index) else {
                    return false;
                };
                let entries =
                    unit.tables.intel_ir.map_or(0, |table| table.entries());
                let owned = unit.irte_band.is_allocated(route.irte_index)
                    && unit.irte_band.owner(route.irte_index)
                        == Some(route.irte_owner_tag);
                if !owned || route.irte_index >= entries {
                    return false;
                }
                // The guard is live here: the slot was ours under this
                // hold and the write lands in the same hold — no
                // free/re-mint can interleave.
                let slots = (route.table_base
                    + crate::mm::address::DIRECT_MAP_OFFSET)
                    as *mut u64;
                core::ptr::write_volatile(slots.add(route.irte_index as usize * 2), 0);
                true
            })
            .unwrap_or(false);
    }
    #[cfg(not(target_os = "none"))]
    let _ = route;
}

/// cfg(test) host-harness seam — the `CLAIM_TEST_DEVICE_TREE` analogue
/// for the IOMMU manager: door-level pins need a covering unit whose IR
/// state they author themselves.
#[cfg(test)]
pub fn test_install_iommu_unit(unit: IommuUnit) {
    let mut manager = SMOKE_MANAGER.lock();
    let _ = manager.push_unit(unit);
}

/// cfg(test) host-harness seam: reset the live manager between pins —
/// units and their band state are fixture, not residue.
#[cfg(test)]
pub fn test_reset_iommu_manager() {
    *SMOKE_MANAGER.lock() = IommuManager::new();
}

/// w9-iommu-nested-shadow cfg(test) seam: open a GuestCandidate domain
/// on the live manager with an authority covering exactly
/// `(iova, len)` at R+W/Pinned — the manager-side record the cap-side
/// stamp names when the door's FL leg runs its real machinery. The
/// synthetic token pair exists only to satisfy the authority's bind
/// shape; it attests no real broker issuance.
#[cfg(test)]
pub fn test_open_guest_domain(domain: DmaDomainId, iova: u64, len: u64) {
    use crate::platform::broker::authority::{
        DmaBufferKind, DmaDomainGeneration, DmaDomainId as BrokerDomainId, DmaDomainToken,
        DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
        MemoryDomainId,
    };
    let domain_token = DmaDomainToken::new(
        BrokerDomainId::new(u64::from(domain.0)).expect("nonzero domain id"),
        DmaDomainGeneration::initial(),
    );
    let attachment = DeviceAttachmentToken::new(
        DeviceAttachmentId::new(u64::from(domain.0)).expect("nonzero attach id"),
        DeviceAttachmentGeneration::initial(),
        DeviceAttachmentGeneration::initial(),
        domain_token,
        DeviceIdentity::new(1, u64::from(domain.0)).expect("nonzero device identity"),
    );
    let mut authority = DmaDomainAuthority::<MAX_AUTHORITY_RANGES>::new_for_test(
        MemoryDomainId::allocate().expect("memory domain id"),
        domain_token,
        attachment,
    )
    .expect("matching domain/attachment binds");
    authority
        .add_range(
            iova,
            len,
            DmaPermissions {
                read: true,
                write: true,
            },
            DmaBufferKind::Pinned,
        )
        .expect("window range");
    let mut record = DmaDomain::new(domain, DmaDomainState::GuestCandidate, None);
    record.bind_authority(authority);
    let mut manager = SMOKE_MANAGER.lock();
    manager.domains.push(record).expect("domain slot");
}

/// w9-iommu-nested-shadow cfg(test) seam: attach `bdf` to `domain` on
/// the live manager — the bookkeeping-only `attach_device` arm, the
/// same legality lattice every attach runs.
#[cfg(test)]
pub fn test_assign_device(domain: DmaDomainId, bdf: Bdf) {
    SMOKE_MANAGER
        .lock()
        .attach_device(domain, bdf)
        .expect("test assign");
}

/// w9-iommu-nested-shadow cfg(test) seam: the domain's live shadowed
/// first-level ledger — read-only, for pins asserting plant/drain.
#[cfg(test)]
pub fn test_fl_mappings(domain: DmaDomainId) -> Vec<FlMapping, MAX_DMA_FL_MAPPINGS> {
    let manager = SMOKE_MANAGER.lock();
    match manager.domain(domain) {
        Ok(record) => record.fl_mappings.clone(),
        Err(_) => Vec::new(),
    }
}

/// §6.6 / §3.2 detach (R0.7 25.10): the inverse of
/// `attach_and_program_device`. Order matters — hardware de-program runs
/// strictly before the assignment bookkeeping moves so a mid-detach
/// fault still resolves a live DID→domain binding. The sequence itself
/// lives on `IommuManager::detach_and_deprogram` (P34 shares it with
/// `release_held_binding`); this is the thread-safe entry over the
/// singleton manager.
#[cfg(feature = "iommu-program")]
pub fn detach_and_deprogram_device(
    domain: DmaDomainId,
    bdf: crate::pci::device::Bdf,
) -> Result<(), IommuError> {
    SMOKE_MANAGER.lock().detach_and_deprogram(domain, bdf)
}

/// P34 (34.1): thread-safe accessor — the DID `bdf`'s live assignment
/// names (`None` = no record). The claim-attach door reads it to prove
/// the live domain is the capless boot-held one before releasing.
#[cfg(feature = "iommu-program")]
pub fn assignment_domain(bdf: crate::pci::device::Bdf) -> Option<DmaDomainId> {
    SMOKE_MANAGER.lock().assignment_domain(bdf)
}

/// A-D1-11: thread-safe accessor — every device whose live assignment
/// names `domain`, the bound device-set
/// `SYS_SHAREDFRAME_DMA_PROGRAM` sweeps. The assignments ledger is the
/// set's only provenance (the same table the door's anchor check
/// consults through `assignment_domain`); a stale handoff stamp can
/// never mint a set member.
#[cfg(feature = "iommu-program")]
pub fn assigned_devices(domain: DmaDomainId) -> Vec<Bdf, MAX_DEVICE_ASSIGNMENTS> {
    let manager = SMOKE_MANAGER.lock();
    let mut out = Vec::new();
    for assignment in manager.assignments.iter() {
        if assignment.domain == domain {
            let _ = out.push(assignment.bdf);
        }
    }
    out
}

/// P34-R2 (34.1): thread-safe entry for the claim-authorized release of
/// a boot-held binding — `IommuManager::release_held_binding` carries
/// the refusal lattice and the hardware-before-bookkeeping order.
#[cfg(feature = "iommu-program")]
pub fn release_held_binding(
    bdf: crate::pci::device::Bdf,
    expected_did: DmaDomainId,
) -> Result<(), IommuError> {
    SMOKE_MANAGER
        .lock()
        .release_held_binding(bdf, expected_did)
}

/// P35-R2 (35.1): thread-safe entry for the door's cooperative-quiesce
/// hardware leg — `IommuManager::quiesce_domain_devices` carries the
/// shared CE-clear + domain-flush sequence and the `[P35-QUIESCE]`
/// journal. The caller holds CAP_SPACE; the lock order stays
/// CAP_SPACE → SMOKE_MANAGER (the `drain_faults` precedent).
#[cfg(feature = "iommu-program")]
pub fn quiesce_domain_devices(domain: DmaDomainId) -> Result<usize, IommuError> {
    SMOKE_MANAGER.lock().quiesce_domain_devices(domain)
}

/// P35-R3 (35.1): thread-safe entry for the claim-authorized held drain
/// — `IommuManager::drain_held_binding` carries the refusal lattice and
/// the disarm→revoke→probe→detach order. `space` is the caller's
/// already-held CAP_SPACE (the claim door runs inside it); the probe's
/// closing `drain_faults` pass delivers through that same hold, so the
/// lock order stays CAP_SPACE → SMOKE_MANAGER verbatim.
#[cfg(feature = "iommu-program")]
pub fn drain_held_binding(
    bdf: crate::pci::device::Bdf,
    expected_did: DmaDomainId,
    space: &mut crate::cap::space::CapabilitySpace,
) -> Result<(), IommuError> {
    SMOKE_MANAGER
        .lock()
        .drain_held_binding(bdf, expected_did, space)
}

/// P34-R2 (34.1): the `queue_armed` leg of the release liveness gate —
/// `true` only when an active handoff entry names `bdf` and its queue is
/// armed. The entry table lives on the virtio surface; a kernel build
/// without virtio has no armed queue by construction (no entry can
/// exist — never an approximation).
#[cfg(any(feature = "iommu-program", test))]
fn held_binding_queue_armed(bdf: Bdf) -> bool {
    // F-IOMMU-1-9 (audit-iommu-1): read the armed predicate in ONE
    // VIRTIO_DEVICES hold — `armed_notify_for_bdf` is the drain arm's
    // own single-hold sibling (the two-hold index→entry read could
    // observe a torn pair between holds).
    #[cfg(any(test, feature = "virtio"))]
    let armed = crate::virtio::handoff::armed_notify_for_bdf(bdf).is_some();
    #[cfg(all(not(test), not(feature = "virtio")))]
    let armed = {
        let _ = bdf;
        false
    };
    armed
}

/// Phase-3-style readback over every mapped page of `domain`: leaf PTE must be
/// present, address-match the recorded HPA, and differ from the IOVA
/// (IOVA != HPA is itself an enforced property of this contract).
#[cfg(feature = "iommu-program")]
pub fn verify_domain_translation(domain: DmaDomainId) -> Result<(), IommuError> {
    let manager = SMOKE_MANAGER.lock();
    // Walk the domain's tables in the format of the backend its devices
    // resolve to (GAP-25-7), never "Intel-if-any".
    let backend = manager.domain_table_backend(manager.domain(domain)?)?;
    let aw = match backend {
        IommuBackendKind::IntelVtd => manager.domain_intel_aw(manager.domain(domain)?)?,
        IommuBackendKind::AmdVi => 0,
    };
    let walk = |root: PhysAddr, iova: u64| -> Result<u64, IommuError> {
        match backend {
            IommuBackendKind::IntelVtd => intel_vtd::read_leaf_pte(root, iova, aw),
            IommuBackendKind::AmdVi => amd_vi::read_leaf_pte(root, iova),
        }
    };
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
            // F-IOM2-2 (corr-w25-iommu2): "present" is the architected
            // perm mask, not the Read bit -- a write-only leaf
            // (SLPT_RW alone) misjudged absent here. `& 0x3` covers
            // Intel SLPT R|W and is a superset of AMD's P bit.
            if leaf & 0x3 == 0 {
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

/// F-VIRT-1-1 + F-VIRT-REV-1-2: per-IOVA EXTENT proof — every page of
/// `[iova, iova + len)` resolves a present, non-identity leaf on the
/// backend `domain`'s devices resolve to (the GAP-25-7 backend dispatch,
/// same as [`verify_domain_translation`]). Called once per programmed
/// ring at SETUP_QUEUE so every setup verifies ITS ring's full byte
/// extent — a boundary-crossing span can no longer verify its first
/// page and skip the rest. `len == 0` probes the base page.
///
/// F-VIRT-REV-1-8: the non-identity compare is exact only while leaves
/// are PAGE_SIZE-granular — both in-tree backends program 4 KiB leaves,
/// so a leaf's base IS the IOVA's own page. A large leaf (2 MiB/1 GiB)
/// bases below its covered page, so `leaf_base == iova_page` would
/// false-negative a genuine identity mapping — revisit if any backend
/// ever programs large leaves.
#[cfg(feature = "iommu-program")]
pub fn verify_iova_translation(
    domain: DmaDomainId,
    iova: u64,
    len: u64,
) -> Result<(), IommuError> {
    let manager = SMOKE_MANAGER.lock();
    let backend = manager.domain_table_backend(manager.domain(domain)?)?;
    let aw = match backend {
        IommuBackendKind::IntelVtd => manager.domain_intel_aw(manager.domain(domain)?)?,
        IommuBackendKind::AmdVi => 0,
    };
    let root = manager
        .domain(domain)?
        .second_level_root
        .ok_or(IommuError::DomainNotFound)?;
    let walk = |iova_page: u64| -> Result<u64, IommuError> {
        match backend {
            IommuBackendKind::IntelVtd => intel_vtd::read_leaf_pte(root, iova_page, aw),
            IommuBackendKind::AmdVi => amd_vi::read_leaf_pte(root, iova_page),
        }
    };
    // The extent's inclusive first..=last 4 KiB page walk.
    let first = iova & !(PAGE_SIZE - 1);
    let last = iova
        .checked_add(len.saturating_sub(1))
        .ok_or(IommuError::ProgramGuardFailed)?
        & !(PAGE_SIZE - 1);
    let mut iova_page = first;
    loop {
        let leaf = walk(iova_page)?;
        // F-IOM2-2 (corr-w25-iommu2): "present" is the architected
        // perm mask, not the Read bit -- a write-only leaf (SLPT_RW
        // alone) misjudged absent here. `& 0x3` covers Intel SLPT R|W
        // and is a superset of AMD's P bit.
        if leaf & 0x3 == 0 {
            crate::serial_println!(
                "[IOMMU] verify queue-iova FAIL reason=leaf-absent iova={:#x}",
                iova_page
            );
            return Err(IommuError::ProgramGuardFailed);
        }
        if leaf & 0x000F_FFFF_FFFF_F000 == iova_page {
            crate::serial_println!(
                "[IOMMU] verify queue-iova FAIL reason=leaf-identity iova={:#x}",
                iova_page
            );
            return Err(IommuError::ProgramGuardFailed);
        }
        if iova_page >= last {
            break;
        }
        iova_page += PAGE_SIZE;
    }
    Ok(())
}

/// Broker-mediated revocation half: unmap EVERY mapping recorded on `domain`
/// (each unmap invalidates), final flush, then prove every former leaf is
/// not-present. Returns the number of ranges unmapped. The caller must NOT
/// mark anything revoked before this returns Ok.
/// F-39-2-A: each retired record releases its frame retention under a
/// CAP_SPACE hold taken here — callers hold nothing, so the order stays
/// CAP_SPACE → SMOKE_MANAGER verbatim.
#[cfg(feature = "iommu-program")]
pub fn revoke_domain_mappings(domain: DmaDomainId) -> Result<usize, IommuError> {
    let mut space = crate::cap::space::CAP_SPACE.lock();
    SMOKE_MANAGER
        .lock()
        .revoke_domain_mappings(domain, &mut space)
}

/// Phase 25.9 / P25-R8 + DQ-25-7 (GAP-25-10): polled hardware-fault
/// drain over every Intel unit — the only hardware-fault feed this phase
/// (no fault IRQ is routed, GAP-23-5 precedent). Invoked at the
/// DMA-family syscall boundary so GETFAULT/attach/quiesce observe
/// everything hardware recorded before they run.
///
/// Lock order is CAP_SPACE → SMOKE_MANAGER — the same direction the
/// dma_domain_* handlers already take (cap handler → iommu manager), so
/// the drain never inverts the pair. Each unit pass follows the R0.6
/// §4.5 sequence and is bounded by `fault::FAULT_DRAIN_PASS_BUDGET`;
/// residue keeps FSTS.PPF set so the next boundary continues the drain.
#[cfg(feature = "iommu-program")]
pub fn drain_faults() -> fault::DrainStats {
    let mut space = crate::cap::space::CAP_SPACE.lock();
    SMOKE_MANAGER.lock().drain_faults(&mut space)
}

/// P35-R2 + m-35-3: the closing drain pass for callers already holding
/// CAP_SPACE (the quiesce door, the claim's deferred drain point) —
/// the same per-Intel-unit pass as `drain_faults`, delivered through
/// the caller's own hold so the lock order stays
/// CAP_SPACE → SMOKE_MANAGER verbatim.
#[cfg(feature = "iommu-program")]
pub fn drain_faults_for_space(
    space: &mut crate::cap::space::CapabilitySpace,
) -> fault::DrainStats {
    SMOKE_MANAGER.lock().drain_faults(space)
}

/// Realized IR state of the Intel unit at `register_base` — `None` when
/// no such unit exists. `apply_dmar_inventory` calls this at install to
/// publish the manager's program outcome onto the frozen inventory
/// records, so the §5.1 gate reads the unit's actual IR state (R0.7
/// 25.8). `ir` stays absent when the program pass never ran or IR was
/// never enabled — readers treat both as fail-closed.
pub fn ir_state_for_unit(register_base: u64) -> Option<IommuIrState> {
    SMOKE_MANAGER
        .lock()
        .units
        .iter()
        .find(|u| u.backend == IommuBackendKind::IntelVtd && u.register_base == register_base)
        .map(|u| u.ir)
}


/// Snapshot of any nonzero VT-d fault state across units (FSTS or FRCD).
/// m-35-1: `requester` scopes the hit to the record's FRCD hi-qword
/// source-id — a mismatched record is skipped, never satisfied.
#[cfg(all(feature = "iommu-program", feature = "pci-program"))]
pub fn nonzero_fault_snapshot(requester: Option<u16>) -> Option<(u32, u64, u64)> {
    SMOKE_MANAGER.lock().nonzero_fault_snapshot(requester)
}
