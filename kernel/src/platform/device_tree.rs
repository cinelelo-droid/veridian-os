//! Static device identity and IOMMU ownership topology.
//!
//! The model contains only firmware-derived topology facts. It does not probe
//! PCI configuration space, touch I/O ports, discover hardware, or program an
//! IOMMU. All storage is bounded by compile-time array capacities.

use crate::platform::attributes::DeviceCapabilities;
use crate::platform::error::{PlatformError, Result};
use crate::platform::interrupt::{AuthoredIrqConfig, InterruptSource, IrqPolarity, IrqTrigger, PciBdf};

/// A strongly typed platform-device identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceId {
    /// A PCI segment/bus/device/function identity.
    Pci(PciBdf),
    /// A platform-specific identity in a named namespace.
    Platform {
        /// Namespace assigned by the describing firmware source.
        namespace: u32,
        /// Identity within the namespace.
        identifier: u64,
    },
}

impl DeviceId {
    /// Construct a PCI device identity.
    #[must_use]
    pub const fn pci(bdf: PciBdf) -> Self {
        Self::Pci(bdf)
    }

    /// Construct a generic platform device identity.
    #[must_use]
    pub const fn platform(namespace: u32, identifier: u64) -> Self {
        Self::Platform {
            namespace,
            identifier,
        }
    }

    /// Return the PCI BDF when this is a PCI identity.
    #[must_use]
    pub const fn as_pci(self) -> Option<PciBdf> {
        match self {
            Self::Pci(bdf) => Some(bdf),
            Self::Platform { .. } => None,
        }
    }
}

/// High-level device classification used by platform policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceType {
    /// Network interface or network controller.
    Network,
    /// Block, storage, or storage-controller device.
    Storage,
    /// Display or graphics device.
    Display,
    /// Human-interface or input device.
    Input,
    /// Serial or console device.
    Serial,
    /// Other device class identified by a stable policy tag.
    Generic(u16),
}

/// Maximum MMIO windows per device record (PCI BAR-class bound).
pub const MAX_MMIO_WINDOWS: usize = 4;
/// Maximum declared interrupt-source singletons per device record.
pub const MAX_IRQ_SOURCES: usize = 2;
/// Largest IRQ line the kernel's singleton-bind path can program
/// (24.8b/F-1). The bound is the x86_64 IOAPIC's register-select
/// arithmetic: a redirection-table entry for line `n` occupies the u8
/// IOREGSEL pair `IOREDTBL_BASE(0x10) + 2*n`, so `n` must stay < 120
/// (line 119 is the last whose pair ends at 0xFF). The IDT-vector
/// bound `IRQ_BASE(32) + n <= 0xFF` is looser. `arch::x86_64::ioapic::
/// MAX_IRQ_LINE` carries the same number derived from the register
/// arithmetic; the two are asserted equal at the syscall layer. A
/// `LegacyIsaLine` beyond this bound cannot be programmed or bound —
/// it is rejected here, at declare time, fail-closed.
pub const MAX_BINDABLE_IRQ_LINE: u16 = 120;

/// `DeviceId::platform` namespace carrying the statically-declared
/// (authored) device records — the records a namespace-1
/// `SYS_DEVICE_CLAIM` target names by `identifier` (R0.8 §1.2 /
/// Phase 24.1). Namespace 0 is reserved for firmware-derived
/// (MADT/IOAPIC) records; declared records start at 1.
pub const DECLARED_DEVICE_NAMESPACE: u32 = 1;

/// `DeviceId::platform` namespace used as the ownership key for
/// namespace-2 claim targets (§6 authority records). Authority records
/// have no `DeviceId` of their own — the claim op keys
/// `owns(DeviceId, gen)` on this synthesized identity so one record
/// tracks each record's live generation exactly like a device's.
pub const AUTHORITY_RECORD_NAMESPACE: u32 = 2;

/// A physical MMIO window declared by a device record (R0.8 §1.2).
///
/// Validity is enforced at construction (PM-I020): the interval must be
/// non-empty and `phys + len` must not overflow. Global non-overlap across
/// devices is enforced at [`DeviceTree::register_device`] (PM-INV-022
/// discipline applied to phys space).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MmioWindow {
    phys: u64,
    len: u64,
}

impl MmioWindow {
    /// Placeholder for unused resource slots (never exposed: slots are
    /// only meaningful below `mmio_count`).
    const EMPTY: Self = Self { phys: 0, len: 0 };

    /// Construct a validated window: `len > 0`, `phys + len`
    /// non-overflowing, and — F-24.8a-4 (§1.3/§2.2 hardening) — the
    /// window is claimable only as pages: `phys` is 4 KiB-aligned and
    /// `len` a nonzero 4 KiB multiple so every 4 KiB slice is mappable
    /// by the `size_bits=12`-only map path. Since 33.3 the claim mints
    /// one IoMem cap per page of `len`; a misaligned or
    /// sub-page-shaped window can never be mapped and fails closed here.
    pub const fn new(phys: u64, len: u64) -> Result<Self> {
        if len == 0 {
            return Err(PlatformError::EmptyInterval);
        }
        if phys.checked_add(len).is_none() {
            return Err(PlatformError::AddressOverflow);
        }
        if phys % 4096 != 0 || len % 4096 != 0 {
            return Err(PlatformError::InvalidProperty);
        }
        Ok(Self { phys, len })
    }

    /// Physical base address of the window.
    #[must_use]
    pub const fn phys(self) -> u64 {
        self.phys
    }

    /// Window length in bytes.
    #[must_use]
    pub const fn len(self) -> u64 {
        self.len
    }

    /// Exclusive end address (`phys + len`); construction guarantees it
    /// does not overflow.
    #[must_use]
    pub const fn end(self) -> u64 {
        self.phys + self.len
    }

    /// Half-open `[phys, phys+len)` overlap test.
    #[must_use]
    pub const fn overlaps(self, other: Self) -> bool {
        self.phys < other.end() && other.phys < self.end()
    }
}

/// w25-fix-pci-config (F-PCI-3): a physical-address span an authored
/// `MmioWindow` must never overlap — the memory map's RAM/kernel/
/// firmware-kind regions plus the kernel image, ramdisk, reserved
/// ranges, and ECAM spans are not device apertures, so a probed BAR
/// decoding over them is misdeclared. The deny list is registered at
/// join time from [`crate::platform::wiring::BootResourceHints`]
/// (never fabricated inside the tree) and consulted only by the
/// probe-authoring path ([`DeviceTree::author_mmio_window`]) —
/// declared fixture records keep their curated windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysDenyWindow {
    /// Inclusive start physical address.
    pub start: u64,
    /// Exclusive end (`end > start` enforced at registration).
    pub end: u64,
}

impl PhysDenyWindow {
    /// Half-open `[start, end)` overlap test against an MMIO window.
    #[must_use]
    pub const fn overlaps(&self, window: MmioWindow) -> bool {
        window.phys() < self.end && self.start < window.end()
    }
}

/// w25-fix-pci-config (F-PCI-3): bound for the physical deny list —
/// the boot memory map's non-MMIO regions plus the explicit kernel/
/// ramdisk/reserved/ECAM spans. Sized with the same slack the MADT-
/// hinted lists carry (the map's region count plus a fixed headroom);
/// a hint list exceeding it fails the install closed rather than
/// silently under-denying (the `rmrr_deny` contract applied here).
pub const MAX_PHYS_DENY_WINDOWS: usize = 288;

/// The MSI/MSI-X capability evidence an enumeration or probe walk
/// observed for one record (plat-wire): the standard-list cap-header
/// offsets, authored only through the evidence paths
/// ([`DeviceResources::push_evidence_irq_source`],
/// [`DeviceTree::author_msi_interrupt_source`]) — never fabricated.
/// A `None` offset declares no evidence for that kind — proven-absent
/// only when the walk completed (`list_malformed == false`), unproven
/// otherwise: graduation doors and `declares_msi` refuse
/// `list_malformed` evidence wholesale (plat-wire-r1-corr).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PciMsiCapabilityEvidence {
    /// MSI (0x05) cap-header offset within the standard list.
    pub msi_offset: Option<u8>,
    /// MSI-X (0x11) cap-header offset within the standard list.
    pub msix_offset: Option<u8>,
    /// The list walk broke on a malformed link or the hop bound — the
    /// observed offsets still name real caps, but kind absence is
    /// unproven: evidence carrying this bit never graduates a
    /// declaration (the synthetic marker keeps standing).
    pub list_malformed: bool,
}

/// A declared interrupt-source entry carrying its synthetic witness
/// (plat-wire / F-PLAT-REV-1-2): every `PciMsi`/`PciMsiX` entry pushed
/// through [`DeviceResources::push_irq_source`] is marked `synthetic`
/// BY CONSTRUCTION — the witness is never an opt-in flag a caller can
/// forget — and only the evidence path
/// ([`DeviceResources::push_evidence_irq_source`]) authors a
/// non-synthetic MSI-class entry. `LegacyIsaLine` entries are always
/// real declarations (probed lines; the line bound still gates them).
/// The same pair answers [`DeviceTree::resolve_interrupt_source`] so
/// the primary's witness cannot be stripped silently either.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeclaredInterruptSource {
    source: InterruptSource,
    synthetic: bool,
}

impl DeclaredInterruptSource {
    /// The declared interrupt source this entry carries.
    #[must_use]
    pub const fn source(&self) -> InterruptSource {
        self.source
    }

    /// Whether the entry is an authored placeholder carrying no
    /// capability evidence — `true` marks it synthetic; consumers
    /// minting routes or grants on declared-source evidence must
    /// refuse it typed (same rule as a synthetic PM-2 primary).
    #[must_use]
    pub const fn synthetic(&self) -> bool {
        self.synthetic
    }

    const fn new(source: InterruptSource, synthetic: bool) -> Self {
        Self { source, synthetic }
    }

    const EMPTY: Self = Self::new(InterruptSource::LegacyIsaLine { line: 0 }, false);
}

/// Whether `evidence` names `source`'s MSI kind on `record` — an MSI
/// cap-header offset for `PciMsi`, an MSI-X offset for `PciMsiX` —
/// and `source` names the record's own `DeviceId::Pci` slot
/// (plat-wire-r1-corr: a device cannot graduate on evidence observed
/// on a different slot). Non-MSI sources and non-PCI records never
/// carry capability evidence.
#[must_use]
pub(crate) fn msi_evidence_covers(
    record: DeviceId,
    source: InterruptSource,
    evidence: PciMsiCapabilityEvidence,
) -> bool {
    let source_bdf = match source {
        InterruptSource::PciMsi { bdf, .. } => bdf,
        InterruptSource::PciMsiX { bdf, .. } => bdf,
        InterruptSource::LegacyIsaLine { .. } => return false,
    };
    if record.as_pci() != Some(source_bdf) {
        return false;
    }
    match source {
        InterruptSource::PciMsi { .. } => evidence.msi_offset.is_some(),
        InterruptSource::PciMsiX { .. } => evidence.msix_offset.is_some(),
        InterruptSource::LegacyIsaLine { .. } => false,
    }
}

/// The bounded resource list a device record declares (R0.8 §1.2 /
/// Phase 24.1): MMIO windows, declared IRQ-source singletons, the DMA
/// scope the device's DMA authority may cover (`None` = no DMA), the
/// §6.5 cap-chain evidence the join authored (33.1 / P33-R2), and the
/// MSI/MSI-X capability evidence the enumeration authored (plat-wire).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceResources {
    mmio: [MmioWindow; MAX_MMIO_WINDOWS],
    mmio_count: usize,
    irq_sources: [DeclaredInterruptSource; MAX_IRQ_SOURCES],
    irq_count: usize,
    /// A-36-3: the authored redirection config per declared interrupt
    /// source — parallel-slot list keyed by source; `None` in slot `i`
    /// means `irq_sources[i]` carries no authored record (declared
    /// fixture lines, pre-36.5 records) and keeps the fixed
    /// edge/high/physical-0 program at bind.
    irq_configs: [Option<AuthoredIrqConfig>; MAX_IRQ_SOURCES],
    dma_scope: Option<DeviceScope>,
    sec65: Option<Sec65Evidence>,
    /// The MSI/MSI-X cap-header evidence authored onto this record —
    /// `Some` only after a probe-stamped push or primary upgrade
    /// (plat-wire); the MSI-bind door refuses a `PciMsi`/`PciMsiX`
    /// declaration the evidence does not name.
    msi_capability: Option<PciMsiCapabilityEvidence>,
}

impl DeviceResources {
    /// An empty resource list.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            mmio: [MmioWindow::EMPTY; MAX_MMIO_WINDOWS],
            mmio_count: 0,
            irq_sources: [DeclaredInterruptSource::EMPTY; MAX_IRQ_SOURCES],
            irq_count: 0,
            irq_configs: [None; MAX_IRQ_SOURCES],
            dma_scope: None,
            sec65: None,
            msi_capability: None,
        }
    }

    /// Iterate the declared MMIO windows.
    pub fn mmio_windows(&self) -> impl Iterator<Item = &MmioWindow> + '_ {
        self.mmio[..self.mmio_count].iter()
    }

    /// Iterate the declared interrupt-source singletons — the
    /// evidence-carrying entries, witness included (plat-wire /
    /// F-PLAT-REV-1-2: callers must name `.source()` to look past the
    /// synthetic witness; it cannot be stripped silently).
    pub fn irq_sources(&self) -> impl Iterator<Item = &DeclaredInterruptSource> + '_ {
        self.irq_sources[..self.irq_count].iter()
    }

    /// The MSI/MSI-X capability evidence authored onto this record,
    /// if any (plat-wire).
    #[must_use]
    pub const fn msi_capability(&self) -> Option<PciMsiCapabilityEvidence> {
        self.msi_capability
    }

    /// The DMA scope the device's DMA authority may cover, if any.
    #[must_use]
    pub const fn dma_scope(&self) -> Option<DeviceScope> {
        self.dma_scope
    }

    /// Append a validated MMIO window (bounded, deduplicated by overlap).
    pub fn push_mmio_window(&mut self, window: MmioWindow) -> Result<()> {
        if self.mmio_count >= MAX_MMIO_WINDOWS {
            return Err(PlatformError::DeviceCapacityExceeded);
        }
        if self
            .mmio[..self.mmio_count]
            .iter()
            .any(|existing| existing.overlaps(window))
        {
            return Err(PlatformError::InvalidMemoryOverlap);
        }
        self.mmio[self.mmio_count] = window;
        self.mmio_count += 1;
        Ok(())
    }

    /// Append a declared interrupt-source singleton (bounded, deduplicated).
    /// A `LegacyIsaLine` must name a line the IRQ path can actually
    /// program — `line >= MAX_BINDABLE_IRQ_LINE` fails closed so no
    /// unbindable line can ever reach a claim (24.8b/F-1).
    ///
    /// plat-wire / F-PLAT-REV-1-2: a `PciMsi`/`PciMsiX` source pushed
    /// here carries NO capability evidence, so the entry marks
    /// `synthetic` by construction — never an opt-in flag a caller can
    /// forget. The only non-synthetic MSI-class entry arrives through
    /// [`Self::push_evidence_irq_source`].
    pub fn push_irq_source(&mut self, source: InterruptSource) -> Result<()> {
        if let InterruptSource::LegacyIsaLine { line } = source {
            if line >= MAX_BINDABLE_IRQ_LINE {
                return Err(PlatformError::InvalidProperty);
            }
        }
        if self.irq_count >= MAX_IRQ_SOURCES {
            return Err(PlatformError::DeviceCapacityExceeded);
        }
        if self.irq_sources[..self.irq_count]
            .iter()
            .any(|existing| existing.source == source)
        {
            return Err(PlatformError::InvalidProperty);
        }
        let synthetic = matches!(
            source,
            InterruptSource::PciMsi { .. } | InterruptSource::PciMsiX { .. }
        );
        self.irq_sources[self.irq_count] = DeclaredInterruptSource::new(source, synthetic);
        self.irq_count += 1;
        Ok(())
    }

    /// Append an MSI-class interrupt-source singleton backed by real
    /// capability evidence (plat-wire) — the only path authoring a
    /// non-synthetic `PciMsi`/`PciMsiX` entry. `evidence` must name
    /// the source's kind (an MSI offset for `PciMsi`, an MSI-X offset
    /// for `PciMsiX`) on `record` — the source's `bdf` must be the
    /// record's own `DeviceId::Pci` slot, so no slot graduates on
    /// another slot's observation — and must come from a completed
    /// walk (`list_malformed` evidence never authors a declaration:
    /// the kind-absent claim is unproven on a broken walk). The
    /// evidence merges into the record's capability-evidence stamp; a
    /// conflicting re-stamp refuses `InvalidProperty` — authored
    /// evidence never silently diverges. Capacity and dedup keep
    /// [`Self::push_irq_source`]'s shape.
    pub fn push_evidence_irq_source(
        &mut self,
        record: DeviceId,
        source: InterruptSource,
        evidence: PciMsiCapabilityEvidence,
    ) -> Result<()> {
        if !msi_evidence_covers(record, source, evidence) || evidence.list_malformed {
            return Err(PlatformError::InvalidProperty);
        }
        if self.irq_count >= MAX_IRQ_SOURCES {
            return Err(PlatformError::DeviceCapacityExceeded);
        }
        if self.irq_sources[..self.irq_count]
            .iter()
            .any(|existing| existing.source == source)
        {
            return Err(PlatformError::InvalidProperty);
        }
        self.merge_msi_capability(evidence)?;
        self.irq_sources[self.irq_count] = DeclaredInterruptSource::new(source, false);
        self.irq_count += 1;
        Ok(())
    }

    /// Merge `evidence` into the record's stamped capability evidence —
    /// union of the observed offsets; a `Some` offset can never be
    /// re-stamped differently (read-only evidence never silently
    /// diverges). `list_malformed` unions sticky — a stamp once built
    /// on a broken walk never becomes proven by re-stamping
    /// (plat-wire-r1-corr).
    fn merge_msi_capability(&mut self, evidence: PciMsiCapabilityEvidence) -> Result<()> {
        match &mut self.msi_capability {
            None => {
                self.msi_capability = Some(evidence);
                Ok(())
            }
            Some(existing) => {
                let msi_offset = match (existing.msi_offset, evidence.msi_offset) {
                    (Some(a), Some(b)) if a != b => return Err(PlatformError::InvalidProperty),
                    (a, b) => a.or(b),
                };
                let msix_offset = match (existing.msix_offset, evidence.msix_offset) {
                    (Some(a), Some(b)) if a != b => return Err(PlatformError::InvalidProperty),
                    (a, b) => a.or(b),
                };
                *existing = PciMsiCapabilityEvidence {
                    msi_offset,
                    msix_offset,
                    list_malformed: existing.list_malformed || evidence.list_malformed,
                };
                Ok(())
            }
        }
    }

    /// The authored redirection config for `source`, when one was
    /// stamped at authoring time (36.5 / A-36-3). `None` is the
    /// fail-closed default: the line binds with the fixed
    /// edge/high/physical-0 shape.
    #[must_use]
    pub fn irq_config(&self, source: InterruptSource) -> Option<AuthoredIrqConfig> {
        let index = self.irq_sources[..self.irq_count]
            .iter()
            .position(|existing| existing.source == source)?;
        self.irq_configs[index]
    }

    /// Stamp `config` onto an already-declared `source` (36.5 /
    /// A-36-3): the DMAR-join IRQ pass resolves the line's MADT
    /// interrupt-source override (or the conforming default) into a
    /// concrete redirection the claim mint then delivers on the
    /// `Interrupt` cap's record. Fail-closed: `source` must already be
    /// declared on this record (a config for an undeclared source could
    /// never reach a consumer), `Conforms` values are refused (the
    /// authoring pass resolves them — a stored deferral marker would
    /// program garbage), and an existing config cannot be re-stamped
    /// differently (one line, one authored shape).
    pub fn author_irq_config(
        &mut self,
        source: InterruptSource,
        config: AuthoredIrqConfig,
    ) -> Result<()> {
        if matches!(config.polarity, IrqPolarity::Conforms)
            || matches!(config.trigger, IrqTrigger::Conforms)
        {
            return Err(PlatformError::InvalidProperty);
        }
        let index = self.irq_sources[..self.irq_count]
            .iter()
            .position(|existing| existing.source == source)
            .ok_or(PlatformError::InvalidProperty)?;
        if let Some(existing) = self.irq_configs[index] {
            if existing == config {
                return Ok(());
            }
            return Err(PlatformError::InvalidProperty);
        }
        self.irq_configs[index] = Some(config);
        Ok(())
    }

    /// Set the declared DMA scope (must contain the device — checked at
    /// `register_device` where the device identity is known).
    pub fn set_dma_scope(&mut self, scope: DeviceScope) {
        self.dma_scope = Some(scope);
    }

    /// The §6.5 cap-chain evidence authored at join (33.1 / P33-R2):
    /// `None` when the walk never reached this record — the claim path
    /// reads that as the honest-unknown fail-closed shape.
    #[must_use]
    pub const fn sec65(&self) -> Option<Sec65Evidence> {
        self.sec65
    }
}

/// 33.1 (P33-R2 / DQ-33-1(a)): the typed verdict the cap-chain walk in
/// `pci::capchain` derives for one endpoint's upstream path. Authored
/// onto the endpoint's [`DeviceResources`] at join — read-only
/// evidence, never post-publish mutable (INV-DD-11) — and consumed by
/// the claim path's `IommuAssignmentInput` assembly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChainVerdict {
    /// No upstream bridge exists above the endpoint — it hangs off the
    /// segment's root bus. Peer-to-peer traffic is always
    /// root-complex-mediated, and the IOMMU translates it.
    RootComplexIntegrated,
    /// The nearest downstream port provably enforces IOMMU translation
    /// for peer-to-peer traffic: a root port (its only egress is the
    /// root complex — P2P can only go upstream) or a switch downstream
    /// port with ACS P2P Request Redirect supported and enabled.
    TranslatedPort {
        /// The translating downstream port.
        port_bdf: PciBdf,
    },
    /// The nearest downstream port can forward peer-to-peer traffic
    /// without root-complex mediation (a switch downstream port whose
    /// ACS redirect is absent or not enabled), or its ACS state could
    /// not be read — translation enforcement is unproven.
    UntranslatedPort {
        /// The port where P2P can bypass the IOMMU (or is unsettled).
        at: PciBdf,
    },
    /// The walk could not resolve a downstream port: the bus is
    /// bridge-invisible (firmware scoped it but no enumerated bridge
    /// claims it), a type-1 bridge carries no readable PCIe capability,
    /// an endpoint-class function wears a bridge header, or the hop
    /// bound was exhausted.
    ChainBreak {
        /// The function where the walk stopped.
        at: PciBdf,
    },
}

/// The §6.5 unsafe-capability enable evidence (SR-IOV/ARI/ATS/PRI/PASID).
/// `Some(bool)` is the probed enable state; `None` is unknown — an
/// unprobed device, an unreadable capability list, or a malformed
/// extended-capability chain — which the assignment policy evaluates
/// fail-closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sec65UnsafeCaps {
    /// SR-IOV Control bit 0 (VF Enable).
    pub sriov_enabled: Option<bool>,
    /// ARI Control bits 1:0 (MFVC / ACS Function Groups Enable).
    pub ari_enabled: Option<bool>,
    /// ATS Control bit 0 (Enable).
    pub ats_enabled: Option<bool>,
    /// PRI Control bit 0 (Enable).
    pub pri_enabled: Option<bool>,
    /// PASID Control bit 0 (Enable).
    pub pasid_enabled: Option<bool>,
}

impl Sec65UnsafeCaps {
    /// Every capability provably absent or inactive.
    pub const ALL_INACTIVE: Self = Self {
        sriov_enabled: Some(false),
        ari_enabled: Some(false),
        ats_enabled: Some(false),
        pri_enabled: Some(false),
        pasid_enabled: Some(false),
    };

    /// No capability state provably known.
    pub const UNKNOWN: Self = Self {
        sriov_enabled: None,
        ari_enabled: None,
        ats_enabled: None,
        pri_enabled: None,
        pasid_enabled: None,
    };
}

/// The §6.5 evidence product the cap-chain walk authors onto an
/// endpoint record (33.1 / P33-R2): the chain verdict plus the
/// per-field derivations the claim path maps 1:1 onto
/// `IommuAssignmentInput`'s predicate fields via [`Self::assignment`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sec65Evidence {
    /// Upstream-chain verdict — governs `downstream_port_translates_p2p`.
    pub verdict: ChainVerdict,
    /// The endpoint's own PCI_EXP Device/Port type when it carries the
    /// PCIe capability; `None` on conventional PCI or an unreadable
    /// capability list.
    pub pcie_devtype: Option<u8>,
    /// ACS-derived peer-forwarding state on the upstream path:
    /// `Some(true)` when forwarding is provably disabled — including
    /// vacuously, on integrated/root-port paths where no forwarding
    /// mechanism exists to bypass with; `None` = unknown.
    pub acs_peer_forwarding_disabled: Option<bool>,
    /// The five unsafe capabilities' probed enable state.
    pub unsafe_caps: Sec65UnsafeCaps,
    /// Peer-group key — `Some` when sibling functions share this
    /// record's (segment, bus, device): same-slot functions alias one
    /// requester-ID domain absent ACS source validation. 33.6 (m-33-2):
    /// also `Some` — keyed `seg<<16 | bus<<8 | 0xFF` — when the record's
    /// bus is a conventional-PCI segment below a devtype-7 PCIe→PCI
    /// bridge (the whole bus shares one untranslated P2P domain).
    pub peer_group: Option<u64>,
}

/// The §6.5 field bundle `IommuAssignmentInput` gathers — derived 1:1
/// from a record's authored [`Sec65Evidence`]; the absent/unprobed
/// shape is the honest-unknown fail-closed default (P33-R2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sec65Assignment {
    /// Whether the upstream path provably translates P2P traffic.
    pub downstream_port_translates_p2p: bool,
    /// ACS peer-forwarding-disabled evidence (`None` = unknown).
    pub acs_peer_forwarding_disabled: Option<bool>,
    /// Unsafe-capability enable evidence.
    pub unsafe_caps: Sec65UnsafeCaps,
    /// Peer-group key, if the device is multifunction-clustered.
    pub peer_group: Option<u64>,
}

impl Sec65Assignment {
    /// The honest-unknown shape for records carrying no authored
    /// evidence — identical to the pre-33.1 claim-path literals.
    pub const FAIL_CLOSED: Self = Self {
        downstream_port_translates_p2p: false,
        acs_peer_forwarding_disabled: None,
        unsafe_caps: Sec65UnsafeCaps::UNKNOWN,
        peer_group: None,
    };
}

impl Sec65Evidence {
    /// Derive the §6.5 input bundle from authored evidence (1:1 onto
    /// `IommuAssignmentInput`'s predicate fields).
    #[must_use]
    pub const fn assignment(&self) -> Sec65Assignment {
        Sec65Assignment {
            downstream_port_translates_p2p: matches!(
                self.verdict,
                ChainVerdict::RootComplexIntegrated | ChainVerdict::TranslatedPort { .. }
            ),
            acs_peer_forwarding_disabled: self.acs_peer_forwarding_disabled,
            unsafe_caps: self.unsafe_caps,
            peer_group: self.peer_group,
        }
    }
}

/// Grant classes for non-device authority records (R0.8 §6; discriminants
/// ARE the contract's `Authority` cap `object_ref` grant-class field —
/// R0_E1 §4 row 18 pins 1/2/3; `shared::syscall_abi::AUTHORITY_GRANT_*`
/// carries the same values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum AuthorityGrantClass {
    /// Class 1 — VM-hosting authority (`SYS_VM_CREATE` input).
    VmHosting = 1,
    /// Class 2 — device-DMA authority (`SYS_DMA_DOMAIN_CREATE` input).
    DeviceDma = 2,
    /// Class 3 — broker/claim-facing (the claim anchor class).
    BrokerFacing = 3,
}

impl AuthorityGrantClass {
    /// The packed u8 carried in an `Authority` cap's `object_ref`.
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Fail-closed decode of the packed grant class (claim path, 24.3).
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::VmHosting),
            2 => Some(Self::DeviceDma),
            3 => Some(Self::BrokerFacing),
            _ => None,
        }
    }
}

/// A claimable non-device authority record (R0.8 §1.2; claim namespace 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuthorityRecord {
    id: u64,
    grant_class: AuthorityGrantClass,
}

impl AuthorityRecord {
    /// Construct an authority record.
    #[must_use]
    pub const fn new(id: u64, grant_class: AuthorityGrantClass) -> Self {
        Self { id, grant_class }
    }

    /// The record identifier a namespace-2 claim target names.
    #[must_use]
    pub const fn id(self) -> u64 {
        self.id
    }

    /// The grant class the issued authority cap carries.
    #[must_use]
    pub const fn grant_class(self) -> AuthorityGrantClass {
        self.grant_class
    }
}

/// A device record in the static platform tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlatformDevice {
    id: DeviceId,
    device_type: DeviceType,
    capabilities: DeviceCapabilities,
    interrupt_source: InterruptSource,
    /// Whether `interrupt_source` is an authored placeholder carrying no
    /// capability evidence — `true` marks it synthetic. The DMAR join's
    /// `PciMsi{bdf,0}` stand-in preserves the PCI identity of the PM-2
    /// slot but is not MSI evidence, so consumers counting declared
    /// sources must exclude it (see
    /// [`Self::with_synthetic_interrupt_source`]).
    interrupt_source_synthetic: bool,
    resources: DeviceResources,
}

impl PlatformDevice {
    /// Construct a device record linking its capabilities and PM-2 interrupt
    /// source identity. Starts resource-empty; declare resources via the
    /// `try_with_*` builders before registration.
    ///
    /// A constructor-supplied primary is a caller declaration — real
    /// evidence by construction (`interrupt_source_synthetic == false`).
    /// Firmware-derived placeholders use
    /// [`Self::with_synthetic_interrupt_source`] instead.
    #[must_use]
    pub const fn new(
        id: DeviceId,
        device_type: DeviceType,
        capabilities: DeviceCapabilities,
        interrupt_source: InterruptSource,
    ) -> Self {
        Self {
            id,
            device_type,
            capabilities,
            interrupt_source,
            interrupt_source_synthetic: false,
            resources: DeviceResources::empty(),
        }
    }

    /// Return the unique device identity.
    #[must_use]
    pub const fn id(self) -> DeviceId {
        self.id
    }

    /// Return the high-level device classification.
    #[must_use]
    pub const fn device_type(self) -> DeviceType {
        self.device_type
    }

    /// Return the device capability bitmask.
    #[must_use]
    pub const fn capabilities(self) -> DeviceCapabilities {
        self.capabilities
    }

    /// Return the PM-2 interrupt source linked to this device.
    #[must_use]
    pub const fn interrupt_source(self) -> InterruptSource {
        self.interrupt_source
    }

    /// Whether [`Self::interrupt_source`] is synthetic — an authored
    /// placeholder, not verified capability evidence. A synthetic
    /// primary is never a declaration: doors minting routes or grants
    /// on declared-source evidence must refuse it typed.
    #[must_use]
    pub const fn interrupt_source_synthetic(self) -> bool {
        self.interrupt_source_synthetic
    }

    /// Mark the PM-2 primary as synthetic. Used when the authoring
    /// pass can name the device's interrupt-source KIND but holds no
    /// probed evidence for it (the DMAR join's endpoint records: the
    /// scope entry proves the device exists and its DMA boundary, not
    /// that it declares MSI — the `PciMsi{bdf,0}` placeholder keeps
    /// the PM-2 slot's PCI identity without fabricating a route).
    #[must_use]
    pub const fn with_synthetic_interrupt_source(mut self) -> Self {
        self.interrupt_source_synthetic = true;
        self
    }

    /// Return the declared resource list (R0.8 §1.2).
    #[must_use]
    pub const fn resources(&self) -> &DeviceResources {
        &self.resources
    }

    /// Declare an MMIO window on this record (validated by
    /// [`MmioWindow::new`] and [`DeviceResources::push_mmio_window`]).
    pub fn try_with_mmio_window(mut self, phys: u64, len: u64) -> Result<Self> {
        self.resources.push_mmio_window(MmioWindow::new(phys, len)?)?;
        Ok(self)
    }

    /// Declare an interrupt-source singleton on this record.
    pub fn try_with_irq_source(mut self, source: InterruptSource) -> Result<Self> {
        self.resources.push_irq_source(source)?;
        Ok(self)
    }

    /// Declare an MSI-class interrupt-source singleton backed by real
    /// capability evidence (plat-wire) — see
    /// [`DeviceResources::push_evidence_irq_source`].
    pub fn try_with_evidence_irq_source(
        mut self,
        source: InterruptSource,
        evidence: PciMsiCapabilityEvidence,
    ) -> Result<Self> {
        self.resources
            .push_evidence_irq_source(self.id, source, evidence)?;
        Ok(self)
    }

    /// Stamp probed MSI/MSI-X capability evidence onto this record
    /// (plat-wire): a `PciMsi`/`PciMsiX` primary authored by `new` is a
    /// caller declaration — the MSI-bind door refuses it until this
    /// evidence names its kind. The stamp merges union-wise; a
    /// conflicting re-stamp refuses `InvalidProperty`.
    pub fn try_with_msi_capability(
        mut self,
        evidence: PciMsiCapabilityEvidence,
    ) -> Result<Self> {
        self.resources.merge_msi_capability(evidence)?;
        Ok(self)
    }

    /// Declare the DMA scope this device's DMA authority may cover. The
    /// scope must contain this device's identity — enforced at
    /// [`DeviceTree::register_device`].
    #[must_use]
    pub fn with_dma_scope(mut self, scope: DeviceScope) -> Self {
        self.resources.set_dma_scope(scope);
        self
    }
}

/// A deterministic set-like scope of devices managed by one IOMMU unit.
///
/// The variants are intentionally small and explicit. Scope overlap is
/// decidable without enumerating devices: a segment contains its buses and
/// exact PCI devices, while a platform namespace contains exact platform IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceScope {
    /// One exact device identity.
    Exact(DeviceId),
    /// Every PCI device in one segment group.
    PciSegment {
        /// PCI segment group.
        segment: u16,
    },
    /// Every PCI device on one bus in one segment group.
    PciBus {
        /// PCI segment group.
        segment: u16,
        /// PCI bus number.
        bus: u8,
    },
    /// Every platform device in one namespace.
    PlatformNamespace {
        /// Platform identity namespace.
        namespace: u32,
    },
}

impl DeviceScope {
    /// Construct an exact-device scope.
    #[must_use]
    pub const fn exact(device: DeviceId) -> Self {
        Self::Exact(device)
    }

    /// Construct a whole-PCI-segment scope.
    #[must_use]
    pub const fn pci_segment(segment: u16) -> Self {
        Self::PciSegment { segment }
    }

    /// Construct a PCI-bus scope.
    #[must_use]
    pub const fn pci_bus(segment: u16, bus: u8) -> Self {
        Self::PciBus { segment, bus }
    }

    /// Construct a platform-namespace scope.
    #[must_use]
    pub const fn platform_namespace(namespace: u32) -> Self {
        Self::PlatformNamespace { namespace }
    }

    /// Return whether this scope contains the supplied device identity.
    #[must_use]
    pub fn contains(self, device: DeviceId) -> bool {
        match (self, device) {
            (Self::Exact(expected), actual) => expected == actual,
            (Self::PciSegment { segment }, DeviceId::Pci(bdf)) => bdf.segment() == segment,
            (Self::PciBus { segment, bus }, DeviceId::Pci(bdf)) => {
                bdf.segment() == segment && bdf.bus() == bus
            }
            (
                Self::PlatformNamespace { namespace },
                DeviceId::Platform {
                    namespace: actual, ..
                },
            ) => namespace == actual,
            (Self::PciSegment { .. }, DeviceId::Platform { .. })
            | (Self::PciBus { .. }, DeviceId::Platform { .. })
            | (Self::PlatformNamespace { .. }, DeviceId::Pci(_)) => false,
        }
    }

    /// Return whether two scopes share at least one possible device identity.
    #[must_use]
    pub fn overlaps(self, other: Self) -> bool {
        match (self, other) {
            (Self::Exact(left), Self::Exact(right)) => left == right,
            (Self::Exact(device), scope) | (scope, Self::Exact(device)) => scope.contains(device),
            (Self::PciSegment { segment: left }, Self::PciSegment { segment: right }) => {
                left == right
            }
            (
                Self::PciSegment { segment },
                Self::PciBus {
                    segment: bus_segment,
                    ..
                },
            )
            | (
                Self::PciBus {
                    segment: bus_segment,
                    ..
                },
                Self::PciSegment { segment },
            ) => segment == bus_segment,
            (
                Self::PciBus {
                    segment: left_segment,
                    bus: left_bus,
                },
                Self::PciBus {
                    segment: right_segment,
                    bus: right_bus,
                },
            ) => left_segment == right_segment && left_bus == right_bus,
            (
                Self::PlatformNamespace { namespace: left },
                Self::PlatformNamespace { namespace: right },
            ) => left == right,
            (Self::PciSegment { .. }, Self::PlatformNamespace { .. })
            | (Self::PciBus { .. }, Self::PlatformNamespace { .. })
            | (Self::PlatformNamespace { .. }, Self::PciSegment { .. })
            | (Self::PlatformNamespace { .. }, Self::PciBus { .. }) => false,
        }
    }

    /// Specificity rank for scope-conflict resolution (R0.7 25.13c / F-7).
    ///
    /// The containment lattice is strict: `Exact` (one device) is inside
    /// `PciBus` (one bus) is inside `PciSegment` (a whole segment group),
    /// and `Exact` on a platform identity is inside `PlatformNamespace`.
    /// Overlapping scopes of DIFFERENT rank are legal — the deeper scope's
    /// unit owns the shared devices, matching the manager model's
    /// scoped>wild precedence (`crate::iommu::scope`); same-rank overlap
    /// between two units names identical coverage under two authorities —
    /// genuine ambiguity, rejected fail-closed at `register_iommu`.
    #[must_use]
    pub const fn specificity(self) -> u8 {
        match self {
            Self::Exact(_) => 2,
            Self::PciBus { .. } => 1,
            Self::PciSegment { .. } | Self::PlatformNamespace { .. } => 0,
        }
    }
}

/// Maximum firmware-derived scopes one [`IommuUnit`] record carries
/// (mirrors the per-unit device-scope bound in `crate::acpi::dmar`).
pub const MAX_IOMMU_SCOPES: usize = 16;

/// Maximum programmed source-ids a unit's published IR state carries
/// (R0.7 25.8). IRTE indexing is direct-mapped (slot == source-id) and
/// the table is bounded separately (≤2048 slots); this bound models the
/// per-unit attach set, not the table — a fuller set is a capacity
/// failure, never silent truncation.
pub const MAX_UNIT_IR_SIDS: usize = 32;

/// Capacity of the post-freeze IR republication overlay (24.8d — the
/// Phase-25.10 deferral): one entry per joined IOMMU unit. The DMAR
/// join is bounded by `crate::acpi::dmar::MAX_DMAR_DRHDS` (8); the
/// overlay only ever shadows registered unit ids.
pub const MAX_IR_REPUBLISH: usize = 8;

/// Post-freeze publication channel for realized IOMMU IR state (24.8d /
/// Phase-25.10 deferral). The frozen `iommu_units` records are immutable
/// once `PHASE2_STATE` installs — but `iommu::program` runs its program
/// pass AFTER the freeze, so the install-time mirror is always
/// `absent()`. Realized state lands in this bounded overlay keyed by
/// `IommuUnitId`; [`DeviceTree::iommu_unit`] shadows a record's `ir`
/// with the republished state when present. Nothing frozen is
/// un-frozen: the authored records are untouched, and an absent overlay
/// entry keeps the record's authored (absent) state — fail closed.
static REPUBLISHED_UNIT_IR: spin::Mutex<[Option<(IommuUnitId, IommuIrState)>; MAX_IR_REPUBLISH]> =
    spin::Mutex::new([None; MAX_IR_REPUBLISH]);

/// §5.1 attach-gate verdict detail (R0.7 25.8, P25-R5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IrAttachDeny {
    /// The unit has not enabled interrupt remapping — ECAP.IR absent or
    /// the §5.4 sequence never completed. Fail closed.
    NotEnabled,
    /// IR is enabled but no IRTE is programmed for this source-id
    /// (including a programmed entry bound to a different source-id).
    SourceIdNotProgrammed,
}

/// A unit's published interrupt-remapping state — the §5.1 precondition
/// evidence the attach gate consults (R0.7 25.8, P25-R5, DQ-25-8).
///
/// `absent()` is the construction-time default: no evidence that ECAP.IR
/// exists or that `GCMD.IRE` completed. `mark_enabled` + `note_sid`
/// publish the realized state (the manager's record at install; fixtures
/// build it directly). Enabled-without-a-programmed-source-id still
/// denies attach — presence AND entry are required.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IommuIrState {
    enabled: bool,
    sids: [u16; MAX_UNIT_IR_SIDS],
    sid_count: usize,
}

impl IommuIrState {
    /// No IR evidence — the fail-closed default.
    #[must_use]
    pub const fn absent() -> Self {
        Self {
            enabled: false,
            sids: [0; MAX_UNIT_IR_SIDS],
            sid_count: 0,
        }
    }

    /// Enabled state carrying the given programmed source-id set.
    /// `Err(IommuCapacityExceeded)` when the set exceeds
    /// [`MAX_UNIT_IR_SIDS`] — a truncated set would under-deny silently.
    pub fn enabled(sids: &[u16]) -> Result<Self> {
        if sids.len() > MAX_UNIT_IR_SIDS {
            return Err(PlatformError::IommuCapacityExceeded);
        }
        let mut state = Self::absent();
        state.enabled = true;
        let mut i = 0usize;
        while i < sids.len() {
            state.sids[i] = sids[i];
            i += 1;
        }
        state.sid_count = sids.len();
        Ok(state)
    }

    /// Whether interrupt remapping is enabled on the unit (the
    /// `GCMD.IRE`→`GSTS.IES` sequence completed).
    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Record the unit as IR-enabled (the §5.4 sequence completed).
    pub fn mark_enabled(&mut self) {
        self.enabled = true;
    }

    /// Whether `source_id` has a programmed IRTE slot recorded.
    #[must_use]
    pub fn sid_programmed(&self, source_id: u16) -> bool {
        self.sids[..self.sid_count].contains(&source_id)
    }

    /// Record a programmed IRTE slot for `source_id` (idempotent).
    /// `Err(IommuCapacityExceeded)` when the set is full — the caller
    /// must treat the attach as refused (fail closed).
    pub fn note_sid(&mut self, source_id: u16) -> Result<()> {
        if self.sid_programmed(source_id) {
            return Ok(());
        }
        if self.sid_count >= MAX_UNIT_IR_SIDS {
            return Err(PlatformError::IommuCapacityExceeded);
        }
        self.sids[self.sid_count] = source_id;
        self.sid_count += 1;
        Ok(())
    }

    /// Drop `source_id` from the programmed-IRTE record (unprogram/
    /// detach). Afterwards `attach_verdict` refuses the sid until a
    /// re-attach re-programs the slot — the record never claims a slot
    /// the hardware no longer carries (R0.7 25.13b, F-11).
    pub fn forget_sid(&mut self, source_id: u16) {
        if let Some(index) = self.sids[..self.sid_count]
            .iter()
            .position(|&sid| sid == source_id)
        {
            self.sids.copy_within(index + 1..self.sid_count, index);
            self.sid_count -= 1;
        }
    }

    /// The §5.1 verdict for `source_id`: `Ok` iff the unit has IR
    /// enabled AND the source-id's IRTE is programmed.
    pub fn attach_verdict(&self, source_id: u16) -> core::result::Result<(), IrAttachDeny> {
        if !self.enabled {
            return Err(IrAttachDeny::NotEnabled);
        }
        if !self.sid_programmed(source_id) {
            return Err(IrAttachDeny::SourceIdNotProgrammed);
        }
        Ok(())
    }
}

/// A uniquely identified IOMMU unit and its firmware-derived device
/// scopes. `scope` holds the first declared scope; additional scopes
/// (multi-scope units — MULTISCOPE-REDUCTION-1 lifted in R0.7 step 25.6)
/// live in `extra_scopes`. Coverage and overlap checks consult the full
/// set via [`IommuUnit::scopes`]/[`IommuUnit::covers`]; `scope()` alone
/// does not answer coverage.
///
/// `ir` carries the published §5.1 IR state (R0.7 25.8): absent at
/// registration, published by the DMAR join when the manager's program
/// pass reports realized IR state for the unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IommuUnit {
    id: IommuUnitId,
    scope: DeviceScope,
    extra_scopes: [Option<DeviceScope>; MAX_IOMMU_SCOPES - 1],
    extra_count: usize,
    ir: IommuIrState,
}

impl IommuUnit {
    /// Construct an IOMMU unit policy record with one declared scope.
    #[must_use]
    pub const fn new(id: IommuUnitId, scope: DeviceScope) -> Self {
        Self {
            id,
            scope,
            extra_scopes: [None; MAX_IOMMU_SCOPES - 1],
            extra_count: 0,
            ir: IommuIrState::absent(),
        }
    }

    /// Return the unique IOMMU unit identity.
    #[must_use]
    pub const fn id(self) -> IommuUnitId {
        self.id
    }

    /// Return the unit's first declared scope.
    ///
    /// Multi-scope units carry the remaining declarations in
    /// `extra_scopes` — use [`Self::scopes`] or [`Self::covers`] for any
    /// coverage question.
    #[must_use]
    pub const fn scope(self) -> DeviceScope {
        self.scope
    }

    /// Iterate every declared scope (first plus additional).
    pub fn scopes(&self) -> impl Iterator<Item = &DeviceScope> + '_ {
        core::iter::once(&self.scope).chain(
            self.extra_scopes[..self.extra_count].iter().flatten(),
        )
    }

    /// Append another declared scope to this unit's managed set
    /// (bounded by [`MAX_IOMMU_SCOPES`]).
    pub fn push_scope(&mut self, scope: DeviceScope) -> Result<()> {
        if self.extra_count >= MAX_IOMMU_SCOPES - 1 {
            return Err(PlatformError::IommuCapacityExceeded);
        }
        self.extra_scopes[self.extra_count] = Some(scope);
        self.extra_count += 1;
        Ok(())
    }

    /// Return whether any declared scope contains `device` — the
    /// per-device coverage predicate (R0.7 P25-R6 scope-exactness).
    #[must_use]
    pub fn covers(&self, device: &DeviceId) -> bool {
        self.scopes().any(|scope| scope.contains(*device))
    }

    /// The unit's published §5.1 IR state (absent unless published).
    #[must_use]
    pub const fn ir(&self) -> IommuIrState {
        self.ir
    }

    /// Publish realized IR state onto this record (install-time mirror
    /// of the manager's program outcome; fixtures set it directly).
    pub fn set_ir_state(&mut self, ir: IommuIrState) {
        self.ir = ir;
    }

    /// Builder: publish an enabled IR state carrying `sids` (test
    /// fixtures / synthetic inventories — see `IommuIrState::enabled`).
    pub fn with_ir_enabled(mut self, sids: &[u16]) -> Result<Self> {
        self.ir = IommuIrState::enabled(sids)?;
        Ok(self)
    }
}

/// A preserved firmware reserved-memory region (DMAR RMRR) reduced to its
/// deny-relevant identity: the device `scope` the window is reserved for
/// and the `[base, limit]` physical address range.
///
/// Devices covered by an RMRR scope require identity-mapped DMA through
/// the reserved window; the backend does not program identity mappings
/// (R0.7 P25-R7 — deferred per DQ-25-6), so coverage is a deny verdict at
/// the assignment gate. The entry preserves the window bounds so a later
/// identity-mapping lane needs no re-parse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RmrrDenyEntry {
    scope: DeviceScope,
    base: u64,
    limit: u64,
}

impl RmrrDenyEntry {
    /// Construct a deny entry; `base > limit` is malformed and rejected.
    pub fn new(scope: DeviceScope, base: u64, limit: u64) -> Result<Self> {
        if base > limit {
            return Err(PlatformError::InvalidProperty);
        }
        Ok(Self { scope, base, limit })
    }

    /// The device scope the reserved window applies to.
    #[must_use]
    pub const fn scope(self) -> DeviceScope {
        self.scope
    }

    /// Reserved window base (inclusive physical address).
    #[must_use]
    pub const fn base(self) -> u64 {
        self.base
    }

    /// Reserved window limit (inclusive physical address).
    #[must_use]
    pub const fn limit(self) -> u64 {
        self.limit
    }

    /// Whether this entry's scope contains `device` (P25-R7 deny
    /// predicate; `scope` answers coverage like an IOMMU unit scope).
    #[must_use]
    pub fn covers(&self, device: &DeviceId) -> bool {
        self.scope.contains(*device)
    }
}

/// Maximum preserved RMRR deny entries in the static inventory (mirrors
/// the `MAX_DMAR_STRUCTURES` bound: a DMAR cannot carry more remap
/// structures, so RMRR-scope entries are strictly fewer in practice).
pub const MAX_RMRR_DENY_ENTRIES: usize = 32;

/// Maximum claimable authority records in the static inventory (R0.8 §1.2).
pub const MAX_AUTHORITY_RECORDS: usize = 8;

/// Stable identifier for an IOMMU unit in the static topology.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IommuUnitId(u32);

impl IommuUnitId {
    /// Construct an IOMMU unit identifier.
    #[must_use]
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    /// Return the identifier value.
    #[must_use]
    pub const fn value(self) -> u32 {
        self.0
    }
}

/// A bounded static device and IOMMU topology.
///
/// Both device and IOMMU storage are bounded by `MAX_DEVICES`; no dynamic
/// allocation is used. IOMMU scopes are checked pairwise on registration:
/// same-specificity overlaps are rejected, while a more specific scope may
/// legally sit inside a less specific one (F-7) — per-device resolution
/// then picks the most specific covering unit, so a lookup still returns
/// at most one owning unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceTree<const MAX_DEVICES: usize> {
    devices: [Option<PlatformDevice>; MAX_DEVICES],
    iommu_units: [Option<IommuUnit>; MAX_DEVICES],
    authority_records: [Option<AuthorityRecord>; MAX_AUTHORITY_RECORDS],
    rmrr_deny: [Option<RmrrDenyEntry>; MAX_RMRR_DENY_ENTRIES],
    /// w25-fix-pci-config (F-PCI-3): physical spans an authored
    /// `MmioWindow` must never overlap — registered at join time from
    /// the boot's resource hints (RAM/kernel/firmware/ECAM phys is
    /// never a device aperture).
    phys_deny: [Option<PhysDenyWindow>; MAX_PHYS_DENY_WINDOWS],
    device_count: usize,
    iommu_count: usize,
    authority_count: usize,
    rmrr_deny_count: usize,
    phys_deny_count: usize,
}

impl<const MAX_DEVICES: usize> DeviceTree<MAX_DEVICES> {
    /// Construct an empty static device tree.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            devices: [None; MAX_DEVICES],
            iommu_units: [None; MAX_DEVICES],
            authority_records: [None; MAX_AUTHORITY_RECORDS],
            rmrr_deny: [None; MAX_RMRR_DENY_ENTRIES],
            phys_deny: [None; MAX_PHYS_DENY_WINDOWS],
            device_count: 0,
            iommu_count: 0,
            authority_count: 0,
            rmrr_deny_count: 0,
            phys_deny_count: 0,
        }
    }

    /// Return the number of registered devices.
    #[must_use]
    pub const fn device_count(self) -> usize {
        self.device_count
    }

    /// Return the number of registered IOMMU units.
    #[must_use]
    pub const fn iommu_count(self) -> usize {
        self.iommu_count
    }

    /// Register a device, rejecting duplicate identities transactionally.
    ///
    /// Declare-time resource validation (R0.8 §1.2 / PM-I020 / PM-INV-022
    /// discipline): a declared DMA scope must contain the device's own
    /// identity and must not overlap another record's declared scope;
    /// every MMIO window must be globally non-overlapping across all
    /// registered devices. Violations fail closed — the record is not
    /// installed and nothing is silently dropped.
    pub fn register_device(&mut self, device: PlatformDevice) -> Result<()> {
        if self
            .devices
            .iter()
            .flatten()
            .any(|existing| existing.id() == device.id())
        {
            return Err(PlatformError::DuplicateDevice);
        }
        if let Some(scope) = device.resources().dma_scope() {
            if !scope.contains(device.id()) {
                return Err(PlatformError::InvalidProperty);
            }
            if self
                .devices
                .iter()
                .flatten()
                .filter_map(|existing| existing.resources().dma_scope())
                .any(|existing| existing.overlaps(scope))
            {
                return Err(PlatformError::IommuScopeCollision);
            }
        }
        for window in device.resources().mmio_windows() {
            if self
                .devices
                .iter()
                .flatten()
                .flat_map(|existing| existing.resources().mmio_windows())
                .any(|existing| existing.overlaps(*window))
            {
                return Err(PlatformError::InvalidMemoryOverlap);
            }
        }
        let slot = self
            .devices
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(PlatformError::DeviceCapacityExceeded)?;
        *slot = Some(device);
        self.device_count += 1;
        Ok(())
    }

    /// Register a claimable authority record (namespace 2), rejecting
    /// duplicate identifiers transactionally.
    pub fn register_authority_record(&mut self, record: AuthorityRecord) -> Result<()> {
        if self
            .authority_records
            .iter()
            .flatten()
            .any(|existing| existing.id() == record.id())
        {
            return Err(PlatformError::DuplicateDevice);
        }
        let slot = self
            .authority_records
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(PlatformError::DeviceCapacityExceeded)?;
        *slot = Some(record);
        self.authority_count += 1;
        Ok(())
    }

    /// Return a registered authority record, if present.
    #[must_use]
    pub fn authority_record(&self, id: u64) -> Option<AuthorityRecord> {
        self.authority_records
            .iter()
            .flatten()
            .find(|record| record.id() == id)
            .copied()
    }

    /// Iterate registered authority records without allocating.
    pub fn authority_records(&self) -> impl Iterator<Item = &AuthorityRecord> + '_ {
        self.authority_records.iter().flatten()
    }

    /// Register an IOMMU unit after rejecting duplicate IDs and genuinely
    /// ambiguous scopes.
    ///
    /// Overlap policy (R0.7 25.13c / F-7): scopes of DIFFERENT specificity
    /// may overlap — the canonical real-hardware DMAR (an INCLUDE_ALL DRHD
    /// beside scoped DRHDs) materializes as `PciSegment` beside `PciBus`/
    /// `Exact` entries, and the more specific scope wins resolution. Only
    /// same-specificity overlap between two units is rejected: identical
    /// coverage claimed by two authorities is conflicting authority
    /// (fail-closed `IommuScopeCollision`).
    pub fn register_iommu(&mut self, unit: IommuUnit) -> Result<()> {
        if self
            .iommu_units
            .iter()
            .flatten()
            .any(|existing| existing.id() == unit.id())
        {
            return Err(PlatformError::DuplicateIommuUnit);
        }
        if self.iommu_units.iter().flatten().any(|existing| {
            existing.scopes().any(|left| {
                unit.scopes()
                    .any(|right| left.overlaps(*right) && left.specificity() == right.specificity())
            })
        }) {
            return Err(PlatformError::IommuScopeCollision);
        }
        let slot = self
            .iommu_units
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(PlatformError::IommuCapacityExceeded)?;
        *slot = Some(unit);
        self.iommu_count += 1;
        Ok(())
    }

    /// Register a preserved RMRR deny entry (R0.7 P25-R7).
    ///
    /// An identical entry is already registered — re-registration is a
    /// no-op (`Ok(false)`), mirroring the join's per-device idempotency.
    /// Capacity exhaustion fails closed (`IommuCapacityExceeded`); a
    /// truncated deny-list would silently under-deny, which is never
    /// allowed.
    pub fn register_rmrr_deny(&mut self, entry: RmrrDenyEntry) -> Result<bool> {
        if self.rmrr_deny.iter().flatten().any(|e| *e == entry) {
            return Ok(false);
        }
        let slot = self
            .rmrr_deny
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(PlatformError::IommuCapacityExceeded)?;
        *slot = Some(entry);
        self.rmrr_deny_count += 1;
        Ok(true)
    }

    /// Whether any registered RMRR deny entry's scope contains `device`.
    /// This is the P25-R7 deny-list predicate the assignment gate gathers
    /// into `IommuAssignmentInput::rmrr_covered`.
    #[must_use]
    pub fn rmrr_covers(&self, id: &DeviceId) -> bool {
        self.rmrr_deny
            .iter()
            .flatten()
            .any(|entry| entry.covers(id))
    }

    /// Iterate the preserved RMRR deny entries without allocating.
    pub fn rmrr_deny_entries(&self) -> impl Iterator<Item = &RmrrDenyEntry> + '_ {
        self.rmrr_deny.iter().flatten()
    }

    /// Register one physical deny window (w25-fix-pci-config F-PCI-3):
    /// a span the authored-`MmioWindow` path must never grant over.
    ///
    /// An identical entry is already registered — re-registration is a
    /// no-op (`Ok(false)`), mirroring `register_rmrr_deny`. A zero- or
    /// negative-length span refuses `InvalidProperty`; capacity
    /// exhaustion fails closed (`DeviceCapacityExceeded`) — a truncated
    /// deny list would silently under-deny, which is never allowed.
    pub fn register_phys_deny(&mut self, deny: PhysDenyWindow) -> Result<bool> {
        if deny.end <= deny.start {
            return Err(PlatformError::InvalidProperty);
        }
        if self.phys_deny.iter().flatten().any(|e| *e == deny) {
            return Ok(false);
        }
        let slot = self
            .phys_deny
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(PlatformError::DeviceCapacityExceeded)?;
        *slot = Some(deny);
        self.phys_deny_count += 1;
        Ok(true)
    }

    /// Iterate the registered physical deny windows without allocating.
    pub fn phys_deny_windows(&self) -> impl Iterator<Item = &PhysDenyWindow> + '_ {
        self.phys_deny.iter().flatten()
    }

    /// Return a registered device record, if present.
    #[must_use]
    pub fn device(&self, id: &DeviceId) -> Option<PlatformDevice> {
        self.devices
            .iter()
            .flatten()
            .find(|device| device.id() == *id)
            .copied()
    }

    /// Declare one interrupt-source singleton on an already-registered
    /// record (27.6 / P27-R7): the DMAR-join's post-authoring hook for a
    /// probed endpoint INTx line. Idempotent — re-declaring an identical
    /// source is an `Ok(false)` no-op; bounds and bindability stay in
    /// [`DeviceResources::push_irq_source`]. On a fresh declaration the
    /// record's INTERRUPT capability bit is set to match. `Err` when no
    /// record names `id`.
    pub fn author_irq_source(&mut self, id: &DeviceId, source: InterruptSource) -> Result<bool> {
        let Some(device) = self
            .devices
            .iter_mut()
            .flatten()
            .find(|device| device.id() == *id)
        else {
            return Err(PlatformError::InvalidProperty);
        };
        if device
            .resources
            .irq_sources()
            .any(|existing| existing.source() == source)
        {
            return Ok(false);
        }
        device.resources.push_irq_source(source)?;
        device.capabilities =
            DeviceCapabilities::from_bits(device.capabilities.bits() | DeviceCapabilities::INTERRUPT);
        Ok(true)
    }

    /// Stamp the resolved redirection config onto an already-declared
    /// interrupt source (36.5 / A-36-3) — the DMAR-join IRQ pass's
    /// second authoring step, run in the same pre-publish window
    /// (INV-DD-11) as the source declaration itself. `Err` when no
    /// record names `id`; the per-source gates live in
    /// [`DeviceResources::author_irq_config`].
    pub fn author_irq_config(
        &mut self,
        id: &DeviceId,
        source: InterruptSource,
        config: AuthoredIrqConfig,
    ) -> Result<()> {
        let Some(device) = self
            .devices
            .iter_mut()
            .flatten()
            .find(|device| device.id() == *id)
        else {
            return Err(PlatformError::InvalidProperty);
        };
        device.resources.author_irq_config(source, config)
    }

    /// Declare one MMIO window on an already-registered record (32.2 /
    /// P32-R3 / DQ-32-6): the DMAR-join's post-authoring hook for a
    /// probed BAR's per-page slice. Idempotent — re-declaring an
    /// identical window is an `Ok(false)` no-op; capacity and
    /// page-shape bounds stay in [`DeviceResources::push_mmio_window`].
    /// The global phys non-overlap `register_device` enforces (PM-INV-022)
    /// is re-checked here — a post-registration window must never alias
    /// another record's declared phys (the scan includes this record's
    /// own windows: an identical one already returned above, and a
    /// distinct overlapping one refuses exactly as the per-device push
    /// would). `Err` when no record names `id`.
    pub fn author_mmio_window(&mut self, id: &DeviceId, window: MmioWindow) -> Result<bool> {
        let Some(device) = self.device(id) else {
            return Err(PlatformError::InvalidProperty);
        };
        if device
            .resources()
            .mmio_windows()
            .any(|existing| *existing == window)
        {
            return Ok(false);
        }
        if self
            .devices()
            .flat_map(|existing| existing.resources().mmio_windows())
            .any(|existing| existing.overlaps(window))
        {
            return Err(PlatformError::InvalidMemoryOverlap);
        }
        // w25-fix-pci-config (F-PCI-3): the record-vs-record scan
        // above never consulted the physical memory map — a probed
        // BAR decoding over RAM, the kernel image, firmware-owned
        // space, or an ECAM span authored a real grant on memory the
        // kernel owns. The join-registered deny list closes that:
        // any overlap with a denied span refuses the window typed.
        if self
            .phys_deny
            .iter()
            .flatten()
            .any(|deny| deny.overlaps(window))
        {
            return Err(PlatformError::InvalidMemoryOverlap);
        }
        let Some(device) = self
            .devices
            .iter_mut()
            .flatten()
            .find(|device| device.id() == *id)
        else {
            return Err(PlatformError::InvalidProperty);
        };
        device.resources.push_mmio_window(window)?;
        Ok(true)
    }

    /// Author the endpoint's §6.5 cap-chain evidence (33.1 / P33-R2):
    /// the join's post-authoring hook for the walk's typed product.
    /// Idempotent — re-authoring identical evidence (a repeated DMAR
    /// scope) is an `Ok(false)` no-op; a conflicting re-authorization
    /// refuses `InvalidProperty` — read-only evidence never silently
    /// diverges. `Err(NodeNotFound)` when no record names `id`.
    pub fn author_sec65_evidence(&mut self, id: &DeviceId, evidence: Sec65Evidence) -> Result<bool> {
        let Some(device) = self
            .devices
            .iter_mut()
            .flatten()
            .find(|device| device.id() == *id)
        else {
            return Err(PlatformError::NodeNotFound);
        };
        match device.resources.sec65 {
            None => {
                device.resources.sec65 = Some(evidence);
                Ok(true)
            }
            Some(existing) if existing == evidence => Ok(false),
            Some(_) => Err(PlatformError::InvalidProperty),
        }
    }

    /// Stamp probed MSI/MSI-X capability evidence onto a record
    /// WITHOUT graduating any declared source (plat-wire-r1-corr):
    /// the malformed-walk arm's honest degrade — a broken walk's
    /// pre-break offsets stay visible as `list_malformed` evidence
    /// (kind absence unproven — they never cover a declaration), and
    /// the synthetic marker keeps standing. `Err(NodeNotFound)` when
    /// no record names `id`; the merge keeps union semantics — a
    /// conflicting re-stamp refuses `InvalidProperty`, an identical
    /// one is an `Ok(false)` no-op.
    pub fn author_msi_capability(
        &mut self,
        id: &DeviceId,
        evidence: PciMsiCapabilityEvidence,
    ) -> Result<bool> {
        let Some(device) = self
            .devices
            .iter_mut()
            .flatten()
            .find(|device| device.id() == *id)
        else {
            return Err(PlatformError::NodeNotFound);
        };
        let before = device.resources.msi_capability();
        device.resources.merge_msi_capability(evidence)?;
        Ok(before != device.resources.msi_capability())
    }

    /// Upgrade an endpoint record's primary interrupt source to real
    /// capability evidence (plat-wire / F-PLAT-1-2): the DMAR join's
    /// synthetic `PciMsi{bdf,0}` placeholder graduates to a real
    /// declaration only when `evidence` names the source's kind — the
    /// witness clears and `msi_capability` stamps in the same pass, so
    /// no record can end up non-synthetic without evidence. Fail-closed:
    /// a non-MSI source, evidence that does not cover the kind on this
    /// record's own `DeviceId::Pci` slot (plat-wire-r1-corr), evidence
    /// stamped `list_malformed` (a broken walk's kind-absent claim is
    /// unproven), or an existing DIFFERENT real primary all refuse
    /// `InvalidProperty` — real declarations are never overwritten and
    /// placeholders never silently become real. Idempotent: an identical
    /// real primary is an `Ok(false)` no-op (the evidence still merges
    /// union-wise). `Err(NodeNotFound)` when no record names `id`.
    pub fn author_msi_interrupt_source(
        &mut self,
        id: &DeviceId,
        source: InterruptSource,
        evidence: PciMsiCapabilityEvidence,
    ) -> Result<bool> {
        if !msi_evidence_covers(*id, source, evidence) || evidence.list_malformed {
            return Err(PlatformError::InvalidProperty);
        }
        let Some(device) = self
            .devices
            .iter_mut()
            .flatten()
            .find(|device| device.id() == *id)
        else {
            return Err(PlatformError::NodeNotFound);
        };
        if device.interrupt_source == source {
            device.resources.merge_msi_capability(evidence)?;
            if device.interrupt_source_synthetic {
                device.interrupt_source_synthetic = false;
                device.capabilities = DeviceCapabilities::from_bits(
                    device.capabilities.bits() | DeviceCapabilities::INTERRUPT,
                );
                return Ok(true);
            }
            return Ok(false);
        }
        if !device.interrupt_source_synthetic {
            return Err(PlatformError::InvalidProperty);
        }
        // The fallible merge precedes every mutation — `Err` exits with
        // zero state change (plat-wire-r1-corr / F-PLAT-WIRE-REV-1-2).
        device.resources.merge_msi_capability(evidence)?;
        device.interrupt_source = source;
        device.interrupt_source_synthetic = false;
        device.capabilities = DeviceCapabilities::from_bits(
            device.capabilities.bits() | DeviceCapabilities::INTERRUPT,
        );
        Ok(true)
    }

    /// Author a real MSI-class `irq_sources` entry backed by
    /// capability evidence (plat-wire) — sibling of
    /// [`Self::author_msi_interrupt_source`]: the second kind a
    /// dual-capability endpoint declares when both MSI and MSI-X caps
    /// prove out. An identical real entry is an `Ok(false)` no-op; an
    /// identical SYNTHETIC entry (a placeholder pushed before
    /// evidence existed) upgrades in place — the fabrication becomes
    /// real on the same surface. The evidence gates match the primary
    /// door's: covers on this record's own `DeviceId::Pci` slot and a
    /// completed walk (`list_malformed` refused wholesale), and the
    /// fallible merge precedes every mutation so `Err` exits with
    /// zero state change (plat-wire-r1-corr). `Err(NodeNotFound)` when
    /// no record names `id`; capacity/dedup stay in
    /// [`DeviceResources::push_evidence_irq_source`].
    pub fn author_msi_irq_source(
        &mut self,
        id: &DeviceId,
        source: InterruptSource,
        evidence: PciMsiCapabilityEvidence,
    ) -> Result<bool> {
        if !msi_evidence_covers(*id, source, evidence) || evidence.list_malformed {
            return Err(PlatformError::InvalidProperty);
        }
        let Some(device) = self
            .devices
            .iter_mut()
            .flatten()
            .find(|device| device.id() == *id)
        else {
            return Err(PlatformError::NodeNotFound);
        };
        let entry_index = device.resources.irq_sources[..device.resources.irq_count]
            .iter()
            .position(|entry| entry.source == source);
        if let Some(index) = entry_index {
            let was_synthetic = device.resources.irq_sources[index].synthetic;
            // The fallible merge precedes every mutation — `Err` exits
            // with zero state change (plat-wire-r1-corr / F-PLAT-WIRE-REV-1-2).
            device.resources.merge_msi_capability(evidence)?;
            if was_synthetic {
                device.resources.irq_sources[index].synthetic = false;
                device.capabilities = DeviceCapabilities::from_bits(
                    device.capabilities.bits() | DeviceCapabilities::INTERRUPT,
                );
                return Ok(true);
            }
            return Ok(false);
        }
        device.resources.push_evidence_irq_source(*id, source, evidence)?;
        device.capabilities = DeviceCapabilities::from_bits(
            device.capabilities.bits() | DeviceCapabilities::INTERRUPT,
        );
        Ok(true)
    }

    /// The §6.5 assignment bundle the claim path gathers for `id` —
    /// the record's authored cap-chain evidence mapped 1:1 (33.1 /
    /// P33-R2); `FAIL_CLOSED` honest-unknown when the record is absent
    /// or the walk never probed it.
    #[must_use]
    pub fn sec65_assignment(&self, id: &DeviceId) -> Sec65Assignment {
        self.device(id)
            .and_then(|device| device.resources().sec65())
            .map_or(Sec65Assignment::FAIL_CLOSED, |e| e.assignment())
    }

    /// Resolve a registered device to its IOMMU unit, if scoped.
    ///
    /// Multiple registered units can cover one device only across
    /// differing specificity (registration rejects same-specificity
    /// overlap): the unit owning the MOST specific covering scope wins —
    /// the same scoped>wild precedence the manager applies in
    /// `iommu::scope::resolve_covering` (F-7).
    #[must_use]
    pub fn resolve_device_iommu(&self, id: &DeviceId) -> Option<IommuUnitId> {
        self.device(id)?;
        self.iommu_units
            .iter()
            .flatten()
            .filter_map(|unit| {
                unit.scopes()
                    .filter(|scope| scope.contains(*id))
                    .map(|scope| scope.specificity())
                    .max()
                    .map(|specificity| (specificity, unit.id()))
            })
            .max_by_key(|(specificity, _)| *specificity)
            .map(|(_, unit_id)| unit_id)
    }

    /// Alias for [`Self::resolve_device_iommu`] used by topology policy code.
    #[must_use]
    pub fn resolve_iommu(&self, id: &DeviceId) -> Option<IommuUnitId> {
        self.resolve_device_iommu(id)
    }

    /// Resolve a registered device to its PM-2 interrupt source —
    /// source AND synthetic witness together (plat-wire /
    /// F-PLAT-REV-1-2: the witness cannot be stripped silently;
    /// callers must name `.source()` to look past it).
    #[must_use]
    pub fn resolve_interrupt_source(&self, id: &DeviceId) -> Option<DeclaredInterruptSource> {
        self.device(id).map(|device| {
            DeclaredInterruptSource::new(
                device.interrupt_source(),
                device.interrupt_source_synthetic(),
            )
        })
    }

    /// Iterate registered devices without allocating.
    pub fn devices(&self) -> impl Iterator<Item = &PlatformDevice> + '_ {
        self.devices.iter().flatten()
    }

    /// Iterate registered IOMMU units without allocating.
    pub fn iommu_units(&self) -> impl Iterator<Item = &IommuUnit> + '_ {
        self.iommu_units.iter().flatten()
    }

    /// Return the registered unit record for `id` (the §5.1 gate reads
    /// its published IR state through this — R0.7 25.8). The returned
    /// record's `ir` is shadowed by the post-freeze republication
    /// overlay when an entry exists (24.8d): the gate-facing read sees
    /// the manager's realized program outcome, not just the install-time
    /// mirror.
    #[must_use]
    pub fn iommu_unit(&self, id: IommuUnitId) -> Option<IommuUnit> {
        let mut unit = self
            .iommu_units
            .iter()
            .flatten()
            .find(|unit| unit.id() == id)
            .copied()?;
        let republished = REPUBLISHED_UNIT_IR
            .lock()
            .iter()
            .flatten()
            .find(|(unit_id, _)| *unit_id == id)
            .map(|(_, ir)| *ir);
        if let Some(ir) = republished {
            unit.set_ir_state(ir);
        }
        Some(unit)
    }

    /// Publish realized IR state onto a registered unit record
    /// (`apply_dmar_inventory` mirrors the manager's program outcome at
    /// install). `Err(NodeNotFound)` when no unit carries `id`.
    pub fn set_unit_ir(&mut self, id: IommuUnitId, ir: IommuIrState) -> Result<()> {
        let unit = self
            .iommu_units
            .iter_mut()
            .flatten()
            .find(|unit| unit.id() == id)
            .ok_or(PlatformError::NodeNotFound)?;
        unit.set_ir_state(ir);
        Ok(())
    }

    /// Record the unit's realized IR state post-freeze — the append/update
    /// publication seam the 25.10 deferral asks for (24.8d). The frozen
    /// `iommu_units` array is untouched; the overlay entry shadows the
    /// record on `iommu_unit` reads. `Err(NodeNotFound)` when no unit in
    /// THIS tree carries `id` (no phantom publication), and
    /// `Err(IommuCapacityExceeded)` on a full overlay — a publication
    /// never silently drops.
    pub fn republish_unit_ir(&self, id: IommuUnitId, ir: IommuIrState) -> Result<()> {
        if !self
            .iommu_units
            .iter()
            .flatten()
            .any(|unit| unit.id() == id)
        {
            return Err(PlatformError::NodeNotFound);
        }
        let mut overlay = REPUBLISHED_UNIT_IR.lock();
        for slot in overlay.iter_mut() {
            if matches!(slot, Some((unit_id, _)) if *unit_id == id) {
                *slot = Some((id, ir));
                return Ok(());
            }
        }
        let slot = overlay
            .iter_mut()
            .find(|slot| slot.is_none())
            .ok_or(PlatformError::IommuCapacityExceeded)?;
        *slot = Some((id, ir));
        Ok(())
    }
}

/// Test-only: clear the post-freeze IR republication overlay. The
/// overlay is a global seam shared by every `DeviceTree` (production has
/// exactly one — `PHASE2_STATE`); host pins reset it under TEST_LOCK.
#[cfg(test)]
pub fn clear_republished_unit_ir() {
    *REPUBLISHED_UNIT_IR.lock() = [None; MAX_IR_REPUBLISH];
}

impl<const MAX_DEVICES: usize> Default for DeviceTree<MAX_DEVICES> {
    fn default() -> Self {
        Self::new()
    }
}
