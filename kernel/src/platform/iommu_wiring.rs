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
    ChainVerdict, DeviceId, DeviceScope, DeviceTree, DeviceType, IommuUnit, IommuUnitId,
    MmioWindow, PciMsiCapabilityEvidence, PlatformDevice, RmrrDenyEntry, Sec65Evidence,
    MAX_BINDABLE_IRQ_LINE, MAX_IOMMU_SCOPES, MAX_MMIO_WINDOWS,
};
use crate::platform::error::{PlatformError, Result};
use crate::platform::interrupt::{
    AuthoredIrqConfig, InterruptSource, IrqPolarity, IrqSourceOverride, IrqTrigger, PciBdf,
};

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
            // The scope entry proves the endpoint exists and names its DMA
            // boundary — it does NOT prove MSI capability. The `PciMsi{bdf,0}`
            // primary is a synthetic placeholder marked unverified so
            // declared-source consumers (`declares_msi` at MSI-bind, the
            // ISA-line census, `deliver_irq`) never count it as evidence.
            tree.register_device(
                PlatformDevice::new(
                    id,
                    DeviceType::Generic(DMAR_ENDPOINT_TYPE_TAG),
                    DeviceCapabilities::from_bits(DeviceCapabilities::DMA),
                    InterruptSource::PciMsi { bdf, message: 0 },
                )
                .with_dma_scope(DeviceScope::exact(id))
                .with_synthetic_interrupt_source(),
            )?;
            authored += 1;
        }
    }
    Ok(authored)
}

/// Maximum type-1 endpoint IRQ probes/verdicts: every scope of every
/// DRHD could be an endpoint scope (`MAX_DMAR_DRHDS` ×
/// `MAX_DEVICE_SCOPES` — mirrored numerically here so this module stays
/// `crate::acpi`-free; `wiring.rs` const-asserts the parity).
pub const MAX_IRQ_PROBES: usize = 8 * 16;

/// 27.6 (P27-R7 / DQ-27-5): one type-1 DMAR endpoint scope's INTx
/// config bytes, probed through the ECAM window by the caller — the
/// platform model is `forbid(unsafe_code)`, so the volatile read lives
/// in `pci::ecam` and only the raw bytes cross this boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndpointIrqProbe {
    /// The endpoint record's PCI identity (the BDF the join authors).
    pub bdf: PciBdf,
    /// Interrupt Pin byte (config `0x3D`) — 0 means the device raises
    /// no INTx at all.
    pub pin: u8,
    /// Interrupt Line byte (config `0x3C`) — the firmware-routed GSI;
    /// 0 means the firmware routed none.
    pub line: u8,
}

/// The join's per-endpoint IRQ-authoring outcome, journaled so the
/// caller's serial markers can name the decision for every type-1
/// scope (platform modules do not log).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointIrqVerdict {
    /// `LegacyIsaLine{gsi}` authored onto the record — the claim path
    /// now mints an Interrupt cap for it, and the cap's record carries
    /// the resolved RTE shape (36.5 / A-36-3): the MADT interrupt-source
    /// override naming this GSI, or the conforming default (PCI INTx is
    /// level-triggered, active-low) when no override exists.
    Authored {
        /// The authored GSI (the probed 0x3C line — on APIC systems
        /// the line byte already names the post-override GSI).
        gsi: u16,
        /// The resolved trigger mode the RTE is programmed with.
        trigger: IrqTrigger,
        /// The resolved polarity the RTE is programmed with.
        polarity: IrqPolarity,
    },
    /// The record already declared this exact line (a repeated scope);
    /// the authoring pass stays idempotent.
    AlreadyDeclared {
        /// The already-declared ISA line.
        line: u16,
    },
    /// No probe reached this endpoint (no covering MCFG entry, an ECAM
    /// read error, or an invalid BDF): nothing was provably readable,
    /// so nothing is authored.
    Unprobed,
    /// `0x3D` pin == 0 — the device raises no INTx line at all.
    PinAbsent {
        /// The probed 0x3C line byte (carried for evidence).
        line: u8,
    },
    /// pin != 0 but `0x3C` line == 0 — the firmware routed no GSI.
    LineAbsent {
        /// The probed 0x3D pin byte (carried for evidence).
        pin: u8,
    },
    /// `line >= MAX_BINDABLE_IRQ_LINE` — unprogrammable by the IRQ
    /// path; an absent function's all-ones read lands here too.
    Unbindable {
        /// The probed line value.
        line: u16,
    },
    /// Another record already declares this ISA line — shared-IRQ is
    /// the §11 deferral; authored, never silently shared.
    IsaCollision {
        /// The colliding ISA line.
        line: u16,
    },
    /// The record's declared-source list is full (`MAX_IRQ_SOURCES`).
    SourceCapacity,
    /// No record names the BDF (defensive — a completed join authored
    /// it; a rejected install never reaches the consumer).
    RecordAbsent,
}

/// Whether any registered record declares `line` — as a §1.2
/// irq_source or as the PM-2 primary source — as a `LegacyIsaLine`
/// singleton (27.6's ISA-collision gate; a zero-line placeholder is
/// not a declaration).
fn isa_line_declared<const N: usize>(tree: &DeviceTree<N>, line: u16) -> bool {
    tree.devices().any(|device| {
        device
            .resources()
            .irq_sources()
            .any(|entry| {
                matches!(entry.source(), InterruptSource::LegacyIsaLine { line: declared } if declared == line)
            })
            || (!device.interrupt_source_synthetic()
                && matches!(device.interrupt_source(), InterruptSource::LegacyIsaLine { line: declared } if declared == line && line != 0))
    })
}

/// 27.6 / P27-R7 / DQ-27-5, extended by 36.5 / A-36-3: author
/// `LegacyIsaLine{gsi}` onto each type-1 endpoint record from its
/// probed INTx dword — gated on a proven pin (`0x3D` != 0), a
/// firmware-routed line (`0x3C` != 0 and < [`MAX_BINDABLE_IRQ_LINE`]),
/// and no collision with an already-declared ISA singleton
/// (shared-IRQ stays the §11 deferral). Every authored line also
/// carries its resolved redirection config on the record: the MADT
/// interrupt-source override naming the GSI wins, the conforming
/// default otherwise ([`authored_config_for`]); the `Authored`
/// verdict journals the resolved `{gsi, trigger, polarity}` and the
/// claim mint delivers it on the Interrupt cap's record.
/// Fail-closed per endpoint: a refusal authors nothing for that
/// record; `verdicts` journals every decision, in `endpoints`
/// order, for the caller's markers.
pub fn author_endpoint_irqs<const N: usize>(
    tree: &mut DeviceTree<N>,
    endpoints: &[PciBdf],
    probes: &[EndpointIrqProbe],
    isos: &[IrqSourceOverride],
    verdicts: &mut Vec<(PciBdf, EndpointIrqVerdict), MAX_IRQ_PROBES>,
) {
    for &bdf in endpoints {
        let _ = verdicts.push((bdf, author_one(tree, bdf, probes, isos)));
    }
}

/// A-36-3: resolve `line`'s authored redirection config — the probed
/// 0x3C line already IS the GSI on APIC systems, so the override match
/// is on `gsi`. An override's `Conforms` flag resolves against the
/// ISA-bus convention (edge-triggered, active-high). With no override
/// the conforming default is the PCI INTx contract the endpoint's pin
/// actually implements: level-triggered, active-low. Destination is
/// the BSP (the single-IOAPIC UP shape this phase covers).
fn authored_config_for(line: u16, isos: &[IrqSourceOverride]) -> AuthoredIrqConfig {
    let (polarity, trigger) = match isos.iter().find(|iso| iso.gsi == u32::from(line)) {
        Some(iso) => (
            match iso.polarity {
                IrqPolarity::Conforms => IrqPolarity::ActiveHigh,
                declared => declared,
            },
            match iso.trigger {
                IrqTrigger::Conforms => IrqTrigger::Edge,
                declared => declared,
            },
        ),
        None => (IrqPolarity::ActiveLow, IrqTrigger::Level),
    };
    AuthoredIrqConfig {
        dest: 0,
        polarity,
        trigger,
    }
}

/// Evaluate the gates for one endpoint and author when they pass.
fn author_one<const N: usize>(
    tree: &mut DeviceTree<N>,
    bdf: PciBdf,
    probes: &[EndpointIrqProbe],
    isos: &[IrqSourceOverride],
) -> EndpointIrqVerdict {
    let Some(probe) = probes.iter().find(|probe| probe.bdf == bdf) else {
        return EndpointIrqVerdict::Unprobed;
    };
    if probe.pin == 0 {
        return EndpointIrqVerdict::PinAbsent { line: probe.line };
    }
    if probe.line == 0 {
        return EndpointIrqVerdict::LineAbsent { pin: probe.pin };
    }
    let line = probe.line as u16;
    if line >= MAX_BINDABLE_IRQ_LINE {
        return EndpointIrqVerdict::Unbindable { line };
    }
    let id = DeviceId::Pci(bdf);
    let Some(device) = tree.device(&id) else {
        return EndpointIrqVerdict::RecordAbsent;
    };
    if device.resources().irq_sources().any(|entry| {
        matches!(entry.source(), InterruptSource::LegacyIsaLine { line: declared } if declared == line)
    }) {
        return EndpointIrqVerdict::AlreadyDeclared { line };
    }
    if isa_line_declared(tree, line) {
        return EndpointIrqVerdict::IsaCollision { line };
    }
    match tree.author_irq_source(&id, InterruptSource::LegacyIsaLine { line }) {
        Ok(true) => {
            let config = authored_config_for(line, isos);
            // The record was just authored with this source — a stamp
            // failure is a model inconsistency (the gates inside
            // `author_irq_config` cannot fire here), journaled with the
            // same defensive verdict a missing record earns.
            match tree.author_irq_config(&id, InterruptSource::LegacyIsaLine { line }, config) {
                Ok(()) => EndpointIrqVerdict::Authored {
                    gsi: line,
                    trigger: config.trigger,
                    polarity: config.polarity,
                },
                Err(_) => EndpointIrqVerdict::RecordAbsent,
            }
        }
        Ok(false) => EndpointIrqVerdict::AlreadyDeclared { line },
        Err(PlatformError::DeviceCapacityExceeded) => EndpointIrqVerdict::SourceCapacity,
        Err(_) => EndpointIrqVerdict::RecordAbsent,
    }
}

/// Maximum BAR probes: one probe covers each type-1 endpoint scope —
/// the same DMAR bound as [`MAX_IRQ_PROBES`].
pub const MAX_BAR_PROBES: usize = MAX_IRQ_PROBES;

/// BAR slots in a type-0 PCI header (config dwords `0x10..0x24`).
pub const PCI_BAR_SLOTS: usize = 6;

/// A-38-1 (DQ-38-4): the expansion-ROM BAR's config dword offset —
/// a 7th memory-window slot outside `bars[0..6]`, probed by the same
/// arm/read/restore leg with the decode-enable bit (bit 0) held
/// CLEAR in the armed write (never enable a ROM window while arming).
pub const PCI_ROM_BAR_OFFSET: u16 = 0x30;

/// The verdict/journal index naming the ROM BAR — one past the six
/// type-0 slots. `BarWindow`/`BarAbsent`/`BarUnsized` verdicts carry
/// it, so the shadow row 38.2 authors consumes the same record shape.
pub const ROM_BAR_INDEX: u8 = 6;

/// Per-endpoint MMIO verdict bound: each endpoint emits at most one
/// terminal verdict (`Unprobed`/`RecordAbsent`) plus one entry per BAR
/// (33.3 authoring is atomic — a BAR yields exactly one verdict). The
/// `1 + 2 × slots` shape predates the atomic form and stays valid
/// (looser, still a bound).
pub const MAX_MMIO_VERDICTS: usize = MAX_BAR_PROBES * (1 + PCI_BAR_SLOTS * 2);

/// 32.2 (P32-R3 / DQ-32-6), extended by 33.3 (DQ-33-3): one type-1
/// DMAR endpoint scope's BAR dwords (`0x10..0x24`), probed through the
/// ECAM window by the caller — the platform model is
/// `forbid(unsafe_code)`, so the volatile config accesses stay in
/// `pci::ecam`; only the raw dwords cross this boundary. `bars[i]` is
/// the verbatim dword at config offset `0x10 + 4*i`; `masks[i]` is the
/// dword's read-back value after the collector's `0xFFFFFFFF`
/// size-probe write (restored before return), or `0` where the probe
/// write/read never landed — the author derives each BAR's REAL extent
/// from the masks and never fabricates one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndpointBarProbe {
    /// The endpoint record's PCI identity (the BDF the join authors).
    pub bdf: PciBdf,
    /// The six raw BAR dwords as programmed by firmware.
    pub bars: [u32; PCI_BAR_SLOTS],
    /// Size-probe read-backs (33.3): `0` = not probed.
    pub masks: [u32; PCI_BAR_SLOTS],
    /// A-38-1: the verbatim ROM BAR dword at `0x30` — bit 0 is the
    /// decode-enable the probe held clear while arming.
    pub rom_bar: u32,
    /// The ROM BAR's size-probe read-back (`0xFFFF_FFFE` armed —
    /// enable held clear); `0` = not probed.
    pub rom_mask: u32,
}

/// The join's per-BAR MMIO-window authoring outcome, journaled so the
/// caller's serial markers can name the decision for every type-1
/// scope's every BAR (platform modules do not log) — sibling of
/// [`EndpointIrqVerdict`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointMmioVerdict {
    /// Memory BAR authored: ONE `MmioWindow` covering the BAR's whole
    /// probed extent declared at `phys` (33.3 / DQ-33-3 — the record
    /// describes the real device; the claim slices it per page at
    /// mint). `pages` is the extent's page count.
    BarWindow {
        /// BAR slot index (0..6) the window was authored from.
        bar: u8,
        /// Physical base of the authored window span.
        phys: u64,
        /// Pages the authored window covers (`extent / 4096`).
        /// Saturates at `u32::MAX` on a >16 TiB extent — a journal
        /// label, never a decision input (n-33-3).
        pages: u32,
    },
    /// I/O-port BAR — recorded only (DQ-32-10: no ring-3 port-I/O
    /// door exists; nothing is authored).
    BarIo {
        /// BAR slot index.
        bar: u8,
        /// The I/O port base (bits 31:2 of the BAR).
        port: u32,
    },
    /// BAR dword read as zero, or its decoded base is zero — no BAR
    /// implemented (or none placed) at this slot.
    BarAbsent {
        /// BAR slot index.
        bar: u8,
    },
    /// Reserved memory-type encoding (`0b01`/`0b11`) — malformed BAR;
    /// nothing authored.
    BarReserved {
        /// BAR slot index.
        bar: u8,
    },
    /// Memory BAR base that cannot anchor a legal `MmioWindow`
    /// (not 4 KiB-aligned, or `phys + 0x1000` overflows) — fail-closed
    /// for this BAR.
    BarUnaligned {
        /// BAR slot index.
        bar: u8,
        /// The decoded physical base.
        phys: u64,
    },
    /// The BAR's whole extent cannot exist in the address space:
    /// `phys + len` wraps u64 (or the extent rounded up overflowed
    /// itself). Fail-closed for the BAR — a wrapped end must never
    /// author a window covering a low phys.
    BarRangeOverflow {
        /// BAR slot index.
        bar: u8,
        /// The decoded physical base.
        phys: u64,
    },
    /// The BAR's declared window collided with an already-declared
    /// `MmioWindow` (another record's BAR window or a declared
    /// record's MMIO) — authoring is atomic per BAR (33.3): nothing
    /// partial is declared; `phys` names the refused window's base.
    BarConflict {
        /// BAR slot index.
        bar: u8,
        /// Physical base of the refused window (the BAR's base).
        phys: u64,
    },
    /// Memory BAR whose size-probe mask never landed or named a
    /// non-expressible extent (all-zero / overflowing mask) — nothing
    /// authored. 33.3 replaces the fabricated `≤4` page prefix: a BAR
    /// whose real extent is unknown is recorded, not guessed at.
    BarUnsized {
        /// BAR slot index.
        bar: u8,
    },
    /// The record's `MmioWindow` list is full — this BAR's pages stay
    /// undeclared ([`MAX_MMIO_WINDOWS`]).
    WindowBound {
        /// BAR slot index whose first page could not be declared.
        bar: u8,
    },
    /// No probe reached this endpoint (no covering MCFG entry, an
    /// ECAM read error, or an invalid BDF): nothing was provably
    /// readable, so nothing is authored.
    Unprobed,
    /// No record names the BDF (defensive — a completed join authored
    /// it; a rejected install never reaches the consumer).
    RecordAbsent,
}

/// The decoded BAR: port base for I/O, physical base for memory (the
/// 64-bit decoder already merged the next dword), or a non-authorable
/// encoding. `len` records how many BAR slots the encoding consumed
/// (a 64-bit BAR's high dword occupies the next slot — never judged
/// as its own BAR).
enum BarDecode {
    Absent,
    Io { port: u32 },
    Memory { phys: u64 },
    Reserved,
}

/// Decode BAR slot `i` of `bars`, returning the class and how many
/// slots the encoding consumed (1, or 2 for a 64-bit memory BAR).
fn decode_bar(bars: &[u32; PCI_BAR_SLOTS], i: usize) -> (BarDecode, usize) {
    let raw = bars[i];
    if raw == 0 {
        return (BarDecode::Absent, 1);
    }
    if raw & 1 != 0 {
        return (BarDecode::Io { port: raw & !3 }, 1);
    }
    match (raw >> 1) & 3 {
        // 64-bit memory BAR: high dword lives in the next slot.
        2 if i + 1 < PCI_BAR_SLOTS => {
            let phys = (u64::from(raw & !0xF)) | (u64::from(bars[i + 1]) << 32);
            (
                if phys == 0 {
                    BarDecode::Absent
                } else {
                    BarDecode::Memory { phys }
                },
                2,
            )
        }
        0 => {
            let phys = u64::from(raw & !0xF);
            (
                if phys == 0 {
                    BarDecode::Absent
                } else {
                    BarDecode::Memory { phys }
                },
                1,
            )
        }
        _ => (BarDecode::Reserved, 1),
    }
}

/// 32.2 / P32-R3 / DQ-32-6, extended by 33.3 (DQ-33-3): author ONE
/// `MmioWindow` covering each memory BAR's whole probed extent onto
/// each type-1 endpoint record — the record describes the real device
/// (the claim slices it per page at mint; guest-facing curation is the
/// shadow's job, not the record's). The extent comes from the probe's
/// size masks — a BAR whose mask never landed journals `BarUnsized`,
/// never a fabricated prefix. I/O BARs are recorded, never authored
/// (DQ-32-10: no ring-3 port-I/O door exists). Fail-closed per BAR:
/// an unaligned base, a reserved encoding, a window collision, record
/// capacity, or an overflowing extent authors nothing for that BAR;
/// `verdicts` journals every decision in `endpoints` × BAR-slot order
/// for the caller's markers. Repeated scopes are idempotent —
/// `author_mmio_window`'s already-identical case re-journals the same
/// `BarWindow`.
pub fn author_endpoint_bars<const N: usize>(
    tree: &mut DeviceTree<N>,
    endpoints: &[PciBdf],
    probes: &[EndpointBarProbe],
    verdicts: &mut Vec<(PciBdf, EndpointMmioVerdict), MAX_MMIO_VERDICTS>,
) {
    for &bdf in endpoints {
        author_bars_one(tree, bdf, probes, verdicts);
    }
}

/// The memory BAR's real extent in bytes, decoded from the
/// size-probe masks — `None` when the mask never landed or names a
/// non-expressible extent (all-zero mask, or a 64-bit mask of zero
/// meaning a ≥2⁶⁴ extent). The result is rounded UP to a whole page
/// — the claimable unit — so a sub-page or odd BAR still covers the
/// device honestly.
fn bar_extent(
    bars: &[u32; PCI_BAR_SLOTS],
    masks: &[u32; PCI_BAR_SLOTS],
    i: usize,
) -> Option<u64> {
    let lo = masks[i];
    let size = match (bars[i] >> 1) & 3 {
        // 64-bit BAR: the mask's upper dword lives in the next slot.
        2 if i + 1 < PCI_BAR_SLOTS => {
            // F-PCI-REV-1-2: a 64-bit BAR is a PAIR — the decode is
            // honest only when BOTH dwords probed. `masks[i] = 0` is
            // the per-slot arm's unarmed record (F-PCI-1-4), and a
            // zero high slot either marks the unarmed half or names
            // a non-expressible ~2^64 extent — folding the other
            // slot's readback in either case fabricates a claimable
            // window. Refuse the pair instead: `None` journals
            // `BarUnsized`.
            if lo == 0 || masks[i + 1] == 0 {
                return None;
            }
            let m = (u64::from(masks[i + 1]) << 32) | u64::from(lo & 0xFFFF_FFF0);
            (!m).wrapping_add(1)
        }
        _ => u64::from((!(lo & 0xFFFF_FFF0)).wrapping_add(1)),
    };
    if size == 0 {
        return None;
    }
    size.checked_add(4095).map(|end| end & !4095)
}

/// Evaluate every BAR slot of one endpoint, authoring one whole-extent
/// `MmioWindow` per probed memory BAR where the gates pass.
fn author_bars_one<const N: usize>(
    tree: &mut DeviceTree<N>,
    bdf: PciBdf,
    probes: &[EndpointBarProbe],
    verdicts: &mut Vec<(PciBdf, EndpointMmioVerdict), MAX_MMIO_VERDICTS>,
) {
    let Some(probe) = probes.iter().find(|probe| probe.bdf == bdf) else {
        let _ = verdicts.push((bdf, EndpointMmioVerdict::Unprobed));
        return;
    };
    let id = DeviceId::Pci(bdf);
    let Some(device) = tree.device(&id) else {
        let _ = verdicts.push((bdf, EndpointMmioVerdict::RecordAbsent));
        return;
    };
    let mut slots_used = device
        .resources()
        .mmio_windows()
        .count();
    let mut i = 0usize;
    while i < PCI_BAR_SLOTS {
        let (decoded, consumed) = decode_bar(&probe.bars, i);
        let bar = i as u8;
        match decoded {
            BarDecode::Absent => {
                let _ = verdicts.push((bdf, EndpointMmioVerdict::BarAbsent { bar }));
            }
            BarDecode::Io { port } => {
                let _ = verdicts.push((bdf, EndpointMmioVerdict::BarIo { bar, port }));
            }
            BarDecode::Reserved => {
                let _ = verdicts.push((bdf, EndpointMmioVerdict::BarReserved { bar }));
            }
            BarDecode::Memory { phys } => {
                slots_used += author_bar_window(
                    tree,
                    &id,
                    bdf,
                    bar,
                    phys,
                    bar_extent(&probe.bars, &probe.masks, i),
                    slots_used,
                    verdicts,
                );
            }
        }
        i += consumed;
    }
    // A-38-1 (DQ-38-4): the ROM BAR (`0x30`) — a memory-only window
    // authored like every other BAR; bit 0 of the dword is the
    // decode-enable the probe held clear, never a BAR-type flag, so
    // the base decodes without `decode_bar`. Absent (zero dword or
    // zero base) journals `BarAbsent`; a mask that never landed
    // journals `BarUnsized`; `author_bar_window` bounds/conflicts/
    // aligns identically — the window record shape is shared, so
    // 38.2's shadow row consumes it unchanged.
    let rom_phys = u64::from(probe.rom_bar & !0x7FF);
    if rom_phys == 0 {
        let _ = verdicts.push((
            bdf,
            EndpointMmioVerdict::BarAbsent {
                bar: ROM_BAR_INDEX,
            },
        ));
    } else {
        slots_used += author_bar_window(
            tree,
            &id,
            bdf,
            ROM_BAR_INDEX,
            rom_phys,
            rom_extent(probe.rom_mask),
            slots_used,
            verdicts,
        );
    }
}

/// The ROM BAR's real extent in bytes, decoded from its size-probe
/// mask — `None` when the mask never landed or names a
/// non-expressible extent. ROM BARs are memory-only: the address
/// field is bits 31:11 (bit 0 is the decode-enable the probe held
/// clear; bits 10:1 are reserved), so the size field is the same
/// `!x + 1` complement `bar_extent` uses, masked below bit 11.
/// Rounded UP to a whole page like every authored window.
fn rom_extent(rom_mask: u32) -> Option<u64> {
    let size = u64::from((!(rom_mask & !0x7FF)).wrapping_add(1));
    if size == 0 {
        return None;
    }
    size.checked_add(4095).map(|end| end & !4095)
}

/// Author ONE `MmioWindow` covering the BAR's whole probed extent
/// (33.3 / DQ-33-3 — atomic per BAR, never a partial prefix).
/// `extent` is the size-probe-decoded length; `None` journals
/// `BarUnsized`. Returns the number of record slots newly occupied
/// (0 or 1) — `author_mmio_window`'s `Ok(false)` identical re-declare
/// occupies nothing, so it counts nothing.
fn author_bar_window<const N: usize>(
    tree: &mut DeviceTree<N>,
    id: &DeviceId,
    bdf: PciBdf,
    bar: u8,
    phys: u64,
    extent: Option<u64>,
    slots_used: usize,
    verdicts: &mut Vec<(PciBdf, EndpointMmioVerdict), MAX_MMIO_VERDICTS>,
) -> usize {
    let Some(len) = extent else {
        let _ = verdicts.push((bdf, EndpointMmioVerdict::BarUnsized { bar }));
        return 0;
    };
    if slots_used >= MAX_MMIO_WINDOWS {
        let _ = verdicts.push((bdf, EndpointMmioVerdict::WindowBound { bar }));
        return 0;
    }
    let window = match MmioWindow::new(phys, len) {
        Ok(window) => window,
        Err(PlatformError::AddressOverflow) => {
            let _ = verdicts.push((bdf, EndpointMmioVerdict::BarRangeOverflow { bar, phys }));
            return 0;
        }
        Err(_) => {
            let _ = verdicts.push((bdf, EndpointMmioVerdict::BarUnaligned { bar, phys }));
            return 0;
        }
    };
    match tree.author_mmio_window(id, window) {
        Ok(newly) => {
            let _ = verdicts.push((
                bdf,
                EndpointMmioVerdict::BarWindow {
                    bar,
                    phys,
                    pages: u32::try_from(len / 4096).unwrap_or(u32::MAX),
                },
            ));
            usize::from(newly)
        }
        Err(_) => {
            let _ = verdicts.push((bdf, EndpointMmioVerdict::BarConflict { bar, phys }));
            0
        }
    }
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

/// The claim wire's DMA-authority coverage verdict, single-sourced
/// (A-M38-2 row 13, consumed at `impl/w10-ddenv-effective-scope`): a
/// PCI endpoint's declared `DeviceScope` installs iff a registered
/// unit's declared scope resolves it — [`resolve_protection`]
/// scope-exactness, never declaration alone. DMAR scopes never name
/// `Platform` ids, so a platform record's declared scope gates the
/// install directly. The mint's `dma_covered` and the inventory
/// page's `has_dma_scope` evaluate this same predicate, so the DDENV
/// slot program describes the minted run verbatim.
pub fn dma_scope_installable<const N: usize>(tree: &DeviceTree<N>, id: &DeviceId) -> bool {
    match id {
        DeviceId::Pci(_) => matches!(
            resolve_protection(tree, id),
            DeviceProtection::Covered(_)
        ),
        DeviceId::Platform { .. } => true,
    }
}

/// Maximum §6.5 chain probes/verdicts: one per type-1 endpoint scope —
/// the same DMAR bound as [`MAX_IRQ_PROBES`].
pub const MAX_CHAIN_PROBES: usize = MAX_IRQ_PROBES;

/// Per-endpoint §6.5 verdict journal bound (one outcome per endpoint
/// scope, in scope order).
pub const MAX_SEC65_VERDICTS: usize = MAX_CHAIN_PROBES;

/// 33.1 (P33-R2 / P33-R3 / DQ-33-1(a)): one type-1 DMAR endpoint
/// scope's §6.5 cap-chain evidence — the typed product of
/// `pci::capchain`'s read-only ECAM walk, carried across the unsafe
/// boundary as a plain value like the INTx/BAR probes. The join
/// authors it onto the endpoint record verbatim; the claim path maps
/// it 1:1 onto `IommuAssignmentInput`'s predicate fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndpointChainProbe {
    /// The endpoint record's PCI identity (the BDF the join authors).
    pub bdf: PciBdf,
    /// The walk's evidence product for this endpoint.
    pub evidence: Sec65Evidence,
}

/// The join's per-endpoint §6.5 authoring outcome — the sibling journal
/// of [`EndpointIrqVerdict`]/[`EndpointMmioVerdict`], emitted as
/// `P33-CHAIN` markers by the caller (platform modules do not log).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointSec65Verdict {
    /// Chain evidence authored onto the record — the claim path's
    /// §6.5 input now reads the walk's verdict.
    Authored {
        /// The authored chain verdict.
        verdict: ChainVerdict,
    },
    /// The record already declared identical evidence (a repeated
    /// scope); the authoring pass stays idempotent.
    AlreadyDeclared {
        /// The already-declared chain verdict.
        verdict: ChainVerdict,
    },
    /// No probe reached this endpoint (no covering MCFG entry, an
    /// absent function, or an unreadable chain): nothing provably
    /// readable, so nothing is authored and the record keeps its
    /// honest-unknown fail-closed defaults.
    Unprobed,
    /// The walk produced evidence conflicting with what the record
    /// already carries — refused; authored evidence never silently
    /// diverges.
    Conflict,
    /// No record names the BDF (defensive — a completed join authored
    /// it; a rejected install never reaches the consumer).
    RecordAbsent,
}

/// 33.1 / P33-R2: author each type-1 endpoint's probed §6.5 cap-chain
/// evidence onto its record — the read-only inventory pass, sibling of
/// [`author_endpoint_irqs`]/[`author_endpoint_bars`]. Fail-closed per
/// endpoint: an unprobed scope authors nothing (the claim path keeps
/// the honest-unknown literals); `verdicts` journals every decision, in
/// `endpoints` order, for the caller's `P33-CHAIN` markers.
pub fn author_endpoint_sec65<const N: usize>(
    tree: &mut DeviceTree<N>,
    endpoints: &[PciBdf],
    probes: &[EndpointChainProbe],
    verdicts: &mut Vec<(PciBdf, EndpointSec65Verdict), MAX_SEC65_VERDICTS>,
) {
    for &bdf in endpoints {
        let _ = verdicts.push((bdf, author_sec65_one(tree, bdf, probes)));
    }
}

/// Author one endpoint's probed chain evidence, journalling the outcome.
fn author_sec65_one<const N: usize>(
    tree: &mut DeviceTree<N>,
    bdf: PciBdf,
    probes: &[EndpointChainProbe],
) -> EndpointSec65Verdict {
    let Some(probe) = probes.iter().find(|probe| probe.bdf == bdf) else {
        return EndpointSec65Verdict::Unprobed;
    };
    match tree.author_sec65_evidence(&DeviceId::Pci(bdf), probe.evidence) {
        Ok(true) => EndpointSec65Verdict::Authored {
            verdict: probe.evidence.verdict,
        },
        Ok(false) => EndpointSec65Verdict::AlreadyDeclared {
            verdict: probe.evidence.verdict,
        },
        // `NodeNotFound` — no record names the scope; `InvalidProperty`
        // — a conflicting re-authorization refused.
        Err(PlatformError::NodeNotFound) => EndpointSec65Verdict::RecordAbsent,
        Err(_) => EndpointSec65Verdict::Conflict,
    }
}

/// plat-wire (F-PLAT-1-2 / leg (a)): one enumerated PCI function's
/// probed MSI capability evidence — the standard-list cap-header
/// offsets the ECAM enumeration's walk observed on the function's
/// `PciDevice`, carried across the unsafe boundary as a plain value
/// like the INTx/BAR/chain probes. The join's author pass graduates
/// the record's synthetic `PciMsi{bdf,0}` placeholder to a real
/// declaration only through this evidence. plat-wire-2 widened the
/// collector past type-1 DMAR endpoint scopes: DMAR-scope probes
/// still lead the list in scope order (provenance), then every other
/// enumerated `PciDevice` appends, deduplicated by BDF — evidence
/// coverage is wholesale even where no record exists to graduate
/// (the verdict names `RecordAbsent` honestly).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndpointMsiProbe {
    /// The endpoint record's PCI identity (the BDF the join authors).
    pub bdf: PciBdf,
    /// MSI (0x05) cap-header offset within the standard list, when the
    /// enumeration walk observed it.
    pub msi_offset: Option<u8>,
    /// MSI-X (0x11) cap-header offset within the standard list, when
    /// the enumeration walk observed it.
    pub msix_offset: Option<u8>,
    /// The list walk broke on a malformed link — cap absence is
    /// unproven (observed offsets still name real caps).
    pub list_malformed: bool,
}

/// plat-wire: bound for the MSI-evidence probe list — one entry per
/// type-1 DMAR endpoint scope, the same bound [`MAX_CHAIN_PROBES`]
/// mirrors (`MAX_DMAR_DRHDS` × `MAX_DEVICE_SCOPES`).
pub const MAX_MSI_PROBES: usize = MAX_IRQ_PROBES;

/// plat-wire: bound for the MSI-evidence verdict journal — one verdict
/// per endpoint evaluated. plat-wire-2 widened the evaluated set to
/// the DMAR scope list (`MAX_IRQ_PROBES`) UNION the probe list's
/// wholesale tail (`MAX_MSI_PROBES`): the union bound makes the
/// journal's capacity provably sufficient, so no evaluated endpoint
/// can ever drop its verdict row.
pub const MAX_MSI_VERDICTS: usize = MAX_MSI_PROBES + MAX_IRQ_PROBES;

/// The join's per-endpoint MSI-evidence authoring outcome — the
/// sibling journal of [`EndpointIrqVerdict`]/[`EndpointMmioVerdict`]/
/// [`EndpointSec65Verdict`], emitted as `P-WIRE-MSI` markers by the
/// caller (platform modules do not log).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointMsiVerdict {
    /// Real capability evidence authored: the record's primary now
    /// declares the first proven kind (`PciMsi` preferred for kind
    /// continuity with the placeholder; `PciMsiX` when only MSI-X
    /// proved), and a second proven kind carries a real `irq_sources`
    /// entry. The fields name the offsets the walk observed.
    Authored {
        /// Proven MSI cap-header offset.
        msi: Option<u8>,
        /// Proven MSI-X cap-header offset.
        msix: Option<u8>,
    },
    /// The primary graduated to real evidence, but a second proven
    /// kind found `irq_sources` full — its declaration is dropped,
    /// journaled honestly (the primary still declares real evidence).
    PartialCapacity {
        /// Proven MSI cap-header offset.
        msi: Option<u8>,
        /// Proven MSI-X cap-header offset.
        msix: Option<u8>,
    },
    /// The record already declares identical real evidence — the
    /// authoring pass stays idempotent.
    AlreadyReal {
        /// Proven MSI cap-header offset.
        msi: Option<u8>,
        /// Proven MSI-X cap-header offset.
        msix: Option<u8>,
    },
    /// The walk ran and proved no MSI-class capability (well-formed
    /// list or no list at all): the record keeps its synthetic
    /// marker — honest degrade, never a fabricated route.
    CapabilityAbsent,
    /// The list walk broke on a malformed link or hop bound — cap
    /// state is unproven: the pre-break offsets still stamp onto the
    /// record as `list_malformed` evidence (they never cover a
    /// declaration), nothing graduates, and the record keeps its
    /// synthetic marker (same honest degrade; distinct verdict so
    /// the journal can tell "proven absent" from "unproven").
    MalformedList,
    /// No probe reached this endpoint — no config-space read happened
    /// (the function was not enumerable under the MCFG); the record
    /// keeps its synthetic marker.
    Unprobed,
    /// The record refused the evidence — a conflicting real
    /// declaration already stands (authored evidence never silently
    /// diverges).
    Conflict,
    /// No record names the BDF (defensive — a completed join authored
    /// it; a rejected install never reaches the consumer).
    RecordAbsent,
}

/// plat-wire / F-PLAT-1-2: author each evaluated endpoint's probed MSI
/// capability evidence onto its record — the inventory pass, sibling
/// of [`author_endpoint_irqs`]/[`author_endpoint_bars`]/
/// [`author_endpoint_sec65`], riding the same pinned call shape as a
/// sibling call inside `install_from_madt`. plat-wire-2 widened the
/// `endpoints` argument past the DMAR scope list (the caller's
/// `msi_author_bdfs` union — DMAR scopes first, then the
/// wholesale-only probe tail in probe order); a probed BDF no record
/// names verdicts `RecordAbsent` — the evidence stays journaled,
/// nothing fabricates a marker. Fail-closed per endpoint:
/// `msi_offset`/`msix_offset` observed ⇒ the record's primary (and,
/// for a dual-capability function, an `irq_sources` entry) graduates
/// from the join's synthetic placeholder to a real declaration;
/// unprobed or cap-absent endpoints keep the marker, and a malformed
/// walk stamps its pre-break offsets as `list_malformed` evidence —
/// visible on the record but never covering a declaration — while the
/// marker stands: honest degrade, never fabricate. `verdicts`
/// journals every decision, in `endpoints` order, for the caller's
/// `P-WIRE-MSI` markers.
pub fn author_endpoint_msi<const N: usize>(
    tree: &mut DeviceTree<N>,
    endpoints: &[PciBdf],
    probes: &[EndpointMsiProbe],
    verdicts: &mut Vec<(PciBdf, EndpointMsiVerdict), MAX_MSI_VERDICTS>,
) {
    for &bdf in endpoints {
        let _ = verdicts.push((bdf, author_msi_one(tree, bdf, probes)));
    }
}

/// Author one endpoint's probed MSI evidence, journalling the outcome.
fn author_msi_one<const N: usize>(
    tree: &mut DeviceTree<N>,
    bdf: PciBdf,
    probes: &[EndpointMsiProbe],
) -> EndpointMsiVerdict {
    let Some(probe) = probes.iter().find(|probe| probe.bdf == bdf) else {
        return EndpointMsiVerdict::Unprobed;
    };
    let id = DeviceId::Pci(bdf);
    let evidence = PciMsiCapabilityEvidence {
        msi_offset: probe.msi_offset,
        msix_offset: probe.msix_offset,
        list_malformed: probe.list_malformed,
    };
    if probe.list_malformed {
        // The list walk broke — the pre-break offsets stamp onto the
        // record as `list_malformed` evidence (absence unproven: the
        // stamp stays visible, it never covers a declaration), but
        // nothing graduates — the synthetic marker keeps standing and
        // the verdict journal names the break.
        match tree.author_msi_capability(&id, evidence) {
            Ok(_) => return EndpointMsiVerdict::MalformedList,
            Err(PlatformError::NodeNotFound) => return EndpointMsiVerdict::RecordAbsent,
            Err(_) => return EndpointMsiVerdict::Conflict,
        }
    }
    if probe.msi_offset.is_none() && probe.msix_offset.is_none() {
        return EndpointMsiVerdict::CapabilityAbsent;
    }
    // Prefer the MSI kind for the primary — the placeholder's own
    // kind, so a proven MSI endpoint's real declaration is the same
    // source value the fabrication stood in for. MSI-X-only functions
    // declare `PciMsiX{bdf,0}` (the walk proved that kind).
    let primary = if probe.msi_offset.is_some() {
        InterruptSource::PciMsi { bdf, message: 0 }
    } else {
        InterruptSource::PciMsiX {
            bdf,
            table_entry: 0,
        }
    };
    let authored = match tree.author_msi_interrupt_source(&id, primary, evidence) {
        Ok(authored) => authored,
        // `NodeNotFound` — no record names the scope; `InvalidProperty`
        // — the record already carries a different real declaration.
        Err(PlatformError::NodeNotFound) => return EndpointMsiVerdict::RecordAbsent,
        Err(_) => return EndpointMsiVerdict::Conflict,
    };
    let mut partial = false;
    if probe.msi_offset.is_some() && probe.msix_offset.is_some() {
        // A dual-capability endpoint declares both kinds once each:
        // MSI rides the primary, MSI-X an `irq_sources` entry.
        match tree.author_msi_irq_source(
            &id,
            InterruptSource::PciMsiX {
                bdf,
                table_entry: 0,
            },
            evidence,
        ) {
            Ok(_) => {}
            Err(PlatformError::DeviceCapacityExceeded) => partial = true,
            Err(_) => return EndpointMsiVerdict::Conflict,
        }
    }
    let (msi, msix) = (probe.msi_offset, probe.msix_offset);
    if partial {
        EndpointMsiVerdict::PartialCapacity { msi, msix }
    } else if authored {
        EndpointMsiVerdict::Authored { msi, msix }
    } else {
        EndpointMsiVerdict::AlreadyReal { msi, msix }
    }
}
