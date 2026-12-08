//! Intel VT-d backend discovery from DMAR.

#[cfg(feature = "iommu-program")]
use core::sync::atomic::{AtomicU32, Ordering, fence};

use crate::acpi::dmar::{
    DMAR_SCOPE_TYPE_BRIDGE, DMAR_SCOPE_TYPE_ENDPOINT, DeviceScope, DmarTable,
};
use crate::mm::address::PAGE_SIZE;
#[cfg(feature = "iommu-program")]
use crate::mm::address::{DIRECT_MAP_OFFSET, PhysAddr, VirtAddr};
#[cfg(feature = "iommu-program")]
use crate::mm::vmm::{PageFlags, VMM};
use crate::pci::device::Bdf;
use crate::pci::topology::PciTopology;

#[cfg(feature = "iommu-program")]
use super::IommuProgramOptions;
#[cfg(feature = "iommu-program")]
use super::tables::IntelContextMap;
#[cfg(feature = "iommu-program")]
use super::{DmaPerms, Hpa, Iova};
use super::{IommuBackendKind, IommuError, IommuManager, IommuTableKind, IommuUnit};
#[cfg(feature = "iommu-program")]
use super::intel_caps::VtdUnitCaps;
#[cfg(feature = "iommu-program")]
use super::intel_encoding::{
    CCMD_ICC, FRCD_F, FSTS_PFO, FSTS_PPF, GCMD_QIE, GCMD_SRTP, GCMD_TE, GSTS_QIES,
    GSTS_RTPS, GSTS_TES, IOTLB_IVT, QI_QUEUE_ENTRIES, SLPT_ADDR_MASK, SLPT_PRESENT,
    VTD_IECTL_IM, VT_D_CAP_REG, VT_D_CCMD_REG, VT_D_ECAP_REG, VT_D_FSTS_REG,
    VT_D_GCMD_REG, VT_D_GSTS_REG, VT_D_IECTL_REG, VT_D_IQH_REG, VT_D_IQA_REG,
    VT_D_IQT_REG,
    VT_D_IRTA_REG, VT_D_RTADDR_REG, agaw_width, aw_to_level, ccmd_caig,
    context_entry_offset, decode_frcd, ecap_qi, encode_ccmd_domain,
    encode_ccmd_global, encode_context_entry, encode_frcd_release, encode_iqa,
    encode_iotlb_domain, encode_iotlb_global, encode_iotlb_page, encode_irta,
    encode_irte_authored, encode_irte_fixed, encode_qi_cc_domain, encode_qi_cc_global,
    encode_qi_iec_global,
    encode_qi_iec_index, encode_qi_iotlb_domain, encode_qi_iotlb_global,
    encode_qi_iotlb_page, encode_qi_wait_sw, encode_root_entry,
    encode_slpt_dir_entry, encode_slpt_leaf_entry, fsts_fri, gcmd_write, iotlb_iaig,
    qi_iqh_index, qi_iqt_tail, slpt_addr, slpt_index, vtd_source_id,
};
#[cfg(feature = "iommu-program")]
use super::intel_invscope::{ContextScope, InvalidatePlan, IotlbScope};
#[cfg(feature = "iommu-program")]
use super::intel_ir::{
    self, IRTE_ATTACH_DEST, IRTE_ATTACH_VECTOR, IrEnable, IrEnableError, IrRegs,
};
#[cfg(feature = "iommu-program")]
use super::tables::{IntelInvQueue, IntelIrTable};

#[cfg(feature = "iommu-program")]
const POLL_LIMIT: usize = 1_000_000;

pub fn discover_units(
    dmar: &DmarTable,
    pci_topology: &PciTopology,
    manager: &mut IommuManager,
) -> Result<(), IommuError> {
    for drhd in dmar.drhds.iter() {
        if drhd.register_base & (PAGE_SIZE - 1) != 0 {
            crate::serial_println!(
                "[IOMMU][VT-d] DRHD register_base {:#x} not 4 KiB aligned; reject",
                drhd.register_base
            );
            return Err(IommuError::AddressOverflow);
        }
        let mut unit = IommuUnit::new(
            IommuBackendKind::IntelVtd,
            drhd.segment,
            drhd.register_base,
            drhd.include_all,
        );

        for scope in drhd.scopes.iter() {
            // F-8 (25.13c): only PCI-addressable scope kinds author
            // manager-side coverage — matching the platform tree's
            // `dmar_scope_to_firmware`, which drops the same kinds.
            match dmar_scope_claim(drhd.segment, scope, pci_topology) {
                DmarScopeClaim::Device(bdf) => unit.add_scope_device(bdf),
                DmarScopeClaim::BridgeSubHierarchy {
                    bridge,
                    first,
                    last,
                } => {
                    // The bridge function itself is claimed exactly;
                    // coverage is its secondary..=subordinate range.
                    unit.add_scope_device(bridge);
                    for bus in first..=last {
                        unit.add_scope_bus(bus);
                    }
                }
                DmarScopeClaim::None => {}
            }
        }

        // DQ-25-9: decode CAP/ECAP once here and cache the snapshot on the
        // unit; decision paths read the cache, never re-read MMIO. The MMIO
        // probe itself is gated on `iommu-program` — in read-only profiles
        // `intel_caps` stays None and program paths fail closed.
        #[cfg(feature = "iommu-program")]
        probe_unit_caps(&mut unit);

        let root = manager.allocate_table_page(IommuTableKind::IntelRootTable)?;
        unit.tables.intel_root = Some(root);
        // GAP-25-2 (P25-R3): context tables are per-bus and allocated
        // lazily — see IntelContextMap; only buses the unit's scope
        // covers ever get a page.
        crate::serial_println!(
            "[IOMMU][VT-d] prepared Root table segment={} root={:#x} contexts=per-bus programmed=false",
            drhd.segment,
            root.as_u64()
        );
        manager.push_unit(unit)?;
    }

    // R0.7 25.7 (P25-R7): RMRRs are consumed by the platform inventory
    // as assignment deny-list entries (`register_rmrr_deny_list`) —
    // devices under an RMRR scope need identity-mapped DMA through the
    // reserved window, which no backend programs in this phase. The VT-d
    // unit-discovery path preserves the window bounds and denies the
    // scope at the assignment gate rather than translating it.
    for rmrr in dmar.rmrrs.iter() {
        crate::serial_println!(
            "[IOMMU][VT-d] RMRR registered as deny-list scope segment={} base={:#x} limit={:#x}",
            rmrr.segment,
            rmrr.base,
            rmrr.limit
        );
    }

    Ok(())
}

#[cfg(feature = "iommu-program")]
pub fn program_blocked_unit(
    manager: &mut IommuManager,
    unit_index: usize,
    pci_topology: &PciTopology,
    options: IommuProgramOptions,
) -> Result<(), IommuError> {
    let (root, register_base, segment) = {
        let unit = manager
            .units
            .get(unit_index)
            .ok_or(IommuError::ProgramGuardFailed)?;
        (
            unit.tables
                .intel_root
                .ok_or(IommuError::ProgramGuardFailed)?,
            unit.register_base,
            unit.segment,
        )
    };

    crate::serial_println!(
        "[IOMMU][VT-d] program start unit={} segment={} base={:#x} confirm_te={}",
        unit_index,
        segment,
        register_base,
        options.confirm_te
    );
    write_blocked_root_table(manager, unit_index, pci_topology)?;
    fence(Ordering::SeqCst);
    crate::serial_println!(
        "[IOMMU][VT-d] root table={:#x} context tables={} default_context_present=false",
        root.as_u64(),
        manager.units[unit_index].tables.intel_contexts.allocated()
    );

    let mut regs = VtdRegs::map(register_base)?;
    // CAP/ECAP come from the per-unit cache populated at discovery; the
    // FRCD window is FRO-derived (the legacy 0x40/0x48 offsets collided
    // with FEADDR/FEUADDR and disagreed with QEMU's advertised FRO=0x220).
    let caps = manager.units[unit_index]
        .intel_caps
        .ok_or(IommuError::ProgramGuardFailed)?;
    let gsts = regs.read32(VT_D_GSTS_REG);
    let fsts = regs.read32(VT_D_FSTS_REG);
    let frcd0 = caps
        .frcd_offset(0)
        .ok_or(IommuError::ProgramGuardFailed)?;
    if !regs.covers(frcd0, 16) {
        return Err(IommuError::ProgramGuardFailed);
    }
    let frcd_low = regs.read64(frcd0);
    let frcd_high = regs.read64(frcd0 + 8);
    crate::serial_println!(
        "[IOMMU][VT-d] cap={:#018x} ecap={:#018x} gsts={:#010x}",
        caps.cap,
        caps.ecap,
        gsts
    );
    super::fault::log_intel_fault_status(unit_index, fsts, frcd_low, frcd_high);

    if !options.confirm_te {
        crate::serial_println!("[IOMMU][VT-d] dry-run complete, TE not enabled");
        return Ok(());
    }

    validate_enable_guards(root, &manager.units[unit_index].tables.intel_contexts)?;
    regs.write64(VT_D_RTADDR_REG, root.as_u64());
    fence(Ordering::SeqCst);
    crate::serial_println!("[IOMMU][VT-d] root table address written");

    // GCMD is desired-state (§10.4.4): compose against latched GSTS so
    // enables this write isn't changing carry forward — QEMU reads
    // GCMD as 0, so a blind read-modify-write of the command register
    // would implicitly clear them.
    regs.write32(VT_D_GCMD_REG, gcmd_write(regs.read32(VT_D_GSTS_REG), GCMD_SRTP));
    poll_status32(&regs, VT_D_GSTS_REG, GSTS_RTPS, GSTS_RTPS)?;
    crate::serial_println!("[IOMMU][VT-d] root table pointer accepted");

    // R0.6 §5.5 (25.5): this is the one named global exception — the
    // initial boot blocked-domain setup, before any domain exists to
    // scope an invalidation to.
    run_invalidate_plan(
        &regs,
        &caps,
        manager.units[unit_index].tables.intel_invq,
        InvalidatePlan::boot_setup(),
    )?;
    crate::serial_println!("[IOMMU][VT-d] context+iotlb invalidation ok");
    clear_faults(&regs);
    crate::serial_println!("[IOMMU][VT-d] faults cleared");

    // §5.4 (R0.7 25.8, P25-R5): interrupt remapping is armed before TE
    // goes live — allocate+zero the IRTE table, publish IRTA, then
    // GCMD.SIRTP→GSTS.IRTPS and GCMD.IRE→GSTS.IES in spec order. A unit
    // with ECAP.IR=0 (or a failed enable) keeps `ir` absent: blocked
    // domains need no IR, and the §5.1 attach gate fails closed on it.
    let gcmd_desired = match enable_unit_ir(manager, unit_index, &mut regs) {
        Ok(Some(mask)) => {
            crate::serial_println!(
                "[IOMMU][VT-d] interrupt remapping enabled unit={}",
                unit_index
            );
            mask
        }
        Ok(None) => {
            crate::serial_println!(
                "[IOMMU][VT-d] ECAP.IR=0 unit={} — IR absent; attach gate stays closed",
                unit_index
            );
            GCMD_SRTP
        }
        Err(err) => {
            crate::serial_println!(
                "[IOMMU][VT-d] IR enable failed unit={} err={:?} — unit stays IR-absent",
                unit_index,
                err
            );
            GCMD_SRTP
        }
    };

    // QEMU (10.2) reads GCMD as 0 (write-through register), so the new
    // bits come from `gcmd_desired` — every bit committed so far: SRTP
    // is idempotent once RTPS is set, SIRTP|IRE when IR was enabled
    // above — while `gcmd_write` carries forward any enable bits latched
    // in GSTS that this write doesn't intend to change. TE is the bit
    // being requested.
    regs.write32(
        VT_D_GCMD_REG,
        gcmd_write(regs.read32(VT_D_GSTS_REG), gcmd_desired | GCMD_TE),
    );
    crate::serial_println!("[IOMMU][VT-d] translation enable requested");
    poll_status32(&regs, VT_D_GSTS_REG, GSTS_TES, GSTS_TES)?;
    manager.units[unit_index].translation_enabled = true;
    crate::serial_println!("[IOMMU][VT-d] translation enabled");
    Ok(())
}

/// The coverage one DMAR device-scope entry contributes to a unit
/// (R0.7 25.13c / F-8). Mirrors `platform::wiring::dmar_scope_to_firmware`
/// — the inventory and manager coverage models must agree:
///   * type 1 (endpoint) → one exact requester `Bdf`;
///   * type 2 (bridge/sub-hierarchy) → the scope's `bus` field names the
///     secondary bus; EVERY requester on it is claimed (bus-rank claim,
///     never a phantom Bdf minted from the bridge's own devfn);
///   * any other kind (type 3 IOAPIC/HPET, ACPI-namespace, reserved) →
///     no PCI requester exists to claim — contributes nothing, so a
///     non-PCI scope can never Scoped-claim a real device at its bdf.
///
/// A type-2 (PCI sub-hierarchy) record names a BRIDGE on its start bus
/// — `scope.bus` is the bridge's parent bus, never the claimed coverage
/// (M-1, corrective review). The covered range is the sub-hierarchy
/// BEHIND the bridge: its secondary..=subordinate bus numbers, resolved
/// by walking the declared PCI path through the probed topology.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DmarScopeClaim {
    Device(Bdf),
    /// A resolved sub-hierarchy: the bridge function (claimed exactly,
    /// on the parent bus) plus its secondary..=subordinate bus range.
    BridgeSubHierarchy { bridge: Bdf, first: u8, last: u8 },
    None,
}

fn dmar_scope_claim(
    segment: u16,
    scope: &DeviceScope,
    topology: &PciTopology,
) -> DmarScopeClaim {
    match scope.scope_type {
        DMAR_SCOPE_TYPE_ENDPOINT => DmarScopeClaim::Device(Bdf {
            segment,
            bus: scope.bus,
            device: scope.device,
            function: scope.function,
        }),
        DMAR_SCOPE_TYPE_BRIDGE => bridge_scope_claim(segment, scope, topology),
        _ => DmarScopeClaim::None,
    }
}

/// Resolve a type-2 (sub-hierarchy) scope through the probed PCI
/// topology. `scope.bus` is the parent bus of the FIRST path hop; each
/// later hop is reached via the previous bridge's secondary bus; the
/// covered range is the LAST hop's secondary..=subordinate buses.
///
/// Fail-closed under-claim in every unresolved direction — a truncated
/// path, a missing hop, a non-bridge hop, or an unconfigured/
/// impossible bus range all fall back to claiming just the first path
/// hop (the bridge the record names) as an exact device, never the
/// parent bus.
fn bridge_scope_claim(
    segment: u16,
    scope: &DeviceScope,
    topology: &PciTopology,
) -> DmarScopeClaim {
    let fallback = DmarScopeClaim::Device(Bdf {
        segment,
        bus: scope.bus,
        device: scope.device,
        function: scope.function,
    });
    if scope.path.is_empty() || scope.path_truncated {
        return fallback;
    }
    let mut bus = scope.bus;
    for (hop_index, hop) in scope.path.iter().enumerate() {
        let bdf = Bdf {
            segment,
            bus,
            device: hop.device,
            function: hop.function,
        };
        let last = hop_index + 1 == scope.path.len();
        let Some(device) = topology.devices.iter().find(|d| d.bdf == bdf) else {
            return fallback;
        };
        if device.base_header_type() != 0x01 {
            return fallback;
        }
        let (Some(secondary), Some(subordinate)) =
            (device.secondary_bus, device.subordinate_bus)
        else {
            return fallback;
        };
        // Firmware-assigned bus numbers must be nonzero and ordered —
        // an unconfigured or impossible bridge cannot anchor a claim.
        if secondary == 0 || secondary > subordinate {
            return fallback;
        }
        if last {
            // w25-fix-pci-config (F-PCI-5): the claimed
            // `secondary..=subordinate` window is device-programmed —
            // before widening this unit's coverage to a bus range,
            // cross-check the claim against the enumerated topology:
            // every enumerated function whose bus lands inside the
            // claimed range must chain up to THIS bridge through a
            // unique-claimant parent walk. An in-range device that
            // chains to a different bridge, reaches no claimant, or
            // sits under ambiguous claimants is divergence the
            // bridge's own bytes cannot explain — refuse the widening
            // and keep the exact-device fallback.
            let honest = topology
                .devices
                .iter()
                .filter(|d| {
                    d.bdf.segment == segment
                        && secondary <= d.bdf.bus
                        && d.bdf.bus <= subordinate
                })
                .all(|d| {
                    let mut claimed_bus = d.bdf.bus;
                    for _ in 0..crate::pci::capchain::MAX_CHAIN_HOPS {
                        let mut claimants = topology.devices.iter().filter(|p| {
                            p.bdf.segment == segment
                                && p.secondary_bus == Some(claimed_bus)
                        });
                        match (claimants.next(), claimants.next()) {
                            (Some(parent), None) => {
                                if parent.bdf == bdf {
                                    return true;
                                }
                                claimed_bus = parent.bdf.bus;
                            }
                            _ => return false,
                        }
                    }
                    false
                });
            if !honest {
                return fallback;
            }
            return DmarScopeClaim::BridgeSubHierarchy {
                bridge: bdf,
                first: secondary,
                last: subordinate,
            };
        }
        bus = secondary;
    }
    fallback
}

/// Read-only CAP/ECAP probe of one unit's register block; caches the
/// decoded snapshot + selected AW on the unit (DQ-25-9). Failures leave
/// `intel_caps` unset so later program paths fail closed.
#[cfg(feature = "iommu-program")]
fn probe_unit_caps(unit: &mut IommuUnit) {
    let probed = match VtdRegs::map(unit.register_base) {
        Ok(regs) => Ok(super::intel_caps::probe(
            regs.read64(VT_D_CAP_REG),
            regs.read64(VT_D_ECAP_REG),
        )),
        Err(err) => Err(err),
    };
    match probed {
        Ok(Some(caps)) => {
            unit.intel_caps = Some(caps);
            crate::serial_println!(
                "[IOMMU][VT-d] caps segment={} cap={:#018x} ecap={:#018x} sagaw={:#04x} mgaw={} did_width={} aw={} psi={} nfr={} frcd_off={:#x} iotlb_off={:#x} ir={} ecs={} smts={}",
                unit.segment,
                caps.cap,
                caps.ecap,
                caps.caps.sagaw,
                caps.caps.mgaw,
                caps.caps.did_width,
                caps.aw,
                caps.caps.psi,
                caps.caps.fault_regs,
                caps.caps.frcd_offset,
                caps.caps.iotlb_offset,
                caps.caps.interrupt_remap,
                caps.ecs,
                caps.caps.scalable
            );
        }
        Ok(None) => {
            crate::serial_println!(
                "[IOMMU][VT-d] caps segment={} base={:#x} rejected: no legal AGAW in SAGAW<=MGAW; unit unprogrammable",
                unit.segment,
                unit.register_base
            );
        }
        Err(err) => {
            crate::serial_println!(
                "[IOMMU][VT-d] caps probe failed segment={} base={:#x}: {:?}",
                unit.segment,
                unit.register_base,
                err
            );
        }
    }
}

/// Stage the fail-closed root table for `unit_index` under the per-bus
/// context model (GAP-25-2, P25-R3): every bus the unit's scope covers
/// gets a private context table (all entries not-present → every device
/// denies until an authorized attach programs its slot). Buses the unit
/// does not cover keep not-present root entries — denied by the same
/// fault path at zero pages. Buses covered:
///   * INCLUDE_ALL unit → every bus an enumerated segment device sits
///     on, plus scope-declared buses (e.g. IOAPIC scope bus);
///   * scoped unit → exactly its declared scope buses (scope-exact:
///     devices outside the declared set are not this unit's authority).
#[cfg(feature = "iommu-program")]
fn write_blocked_root_table(
    manager: &mut IommuManager,
    unit_index: usize,
    pci_topology: &PciTopology,
) -> Result<(), IommuError> {
    let (root, segment, include_all) = {
        let unit = manager
            .units
            .get(unit_index)
            .ok_or(IommuError::ProgramGuardFailed)?;
        (
            unit.tables
                .intel_root
                .ok_or(IommuError::ProgramGuardFailed)?,
            unit.segment,
            unit.include_all,
        )
    };
    if !root.is_aligned() {
        return Err(IommuError::ProgramGuardFailed);
    }

    // SAFETY: `entries` names the PMM root-table frame; `bus` spans the 256-entry table.
    unsafe {
        let entries = (root.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        for bus in 0..=255u8 {
            let covered = if include_all {
                manager.units[unit_index]
                    .scope_devices
                    .iter()
                    .any(|scope| scope.bus == bus)
                    || manager.units[unit_index]
                        .scope_buses
                        .iter()
                        .any(|scope_bus| *scope_bus == bus)
                    || pci_topology.devices.iter().any(|device| {
                        device.bdf.segment == segment && device.bdf.bus == bus
                    })
            } else {
                manager.units[unit_index]
                    .scope_devices
                    .iter()
                    .any(|scope| scope.bus == bus)
                    || manager.units[unit_index]
                        .scope_buses
                        .iter()
                        .any(|scope_bus| *scope_bus == bus)
            };
            if !covered {
                continue;
            }
            let context = ensure_context_table(manager, unit_index, bus)?;
            write_root_entry(entries, bus as usize, context);
        }
    }

    Ok(())
}

/// The unit's context table for `bus`, allocated on first use
/// (GAP-25-2): only covered buses get pages — the shared single-page
/// model that aliased dev:fn slots across buses is gone.
#[cfg(feature = "iommu-program")]
fn ensure_context_table(
    manager: &mut IommuManager,
    unit_index: usize,
    bus: u8,
) -> Result<PhysAddr, IommuError> {
    if let Some(table) = manager.units[unit_index].tables.intel_contexts.table(bus) {
        return Ok(table);
    }
    let table = manager.allocate_table_page(IommuTableKind::IntelContextTable)?;
    Ok(manager.units[unit_index]
        .tables
        .intel_contexts
        .install(bus, table))
}

#[cfg(feature = "iommu-program")]
// SAFETY: contract -- `root`/`entries` name PMM-owned table pages in the direct map.
unsafe fn write_root_entry(entries: *mut u64, bus: usize, context: PhysAddr) {
    let index = bus * 2;
    let [low, high] = encode_root_entry(context.as_u64());
    // SAFETY: `entries.add(index)` names the window/frame mapped or bounded above.
    unsafe {
        core::ptr::write_volatile(entries.add(index), low);
        core::ptr::write_volatile(entries.add(index + 1), high);
    }
}

#[cfg(feature = "iommu-program")]
fn validate_enable_guards(
    root: PhysAddr,
    context_tables: &IntelContextMap,
) -> Result<(), IommuError> {
    if !root.is_aligned() {
        return Err(IommuError::ProgramGuardFailed);
    }
    for (_bus, table) in context_tables.entries() {
        if !table.is_aligned() {
            return Err(IommuError::ProgramGuardFailed);
        }
    }
    Ok(())
}

/// Execute one `intel_invscope` plan on `regs` (P25-R4): CCMD first,
/// then the IOTLB descriptor — IVA is written *before* the page-
/// selective IOTLB write, per the register-interface ordering. Each
/// descriptor's validity bit (CCMD.ICC, IOTLB.IVT) is polled to zero
/// with the existing bounded pattern before reuse. The CAIG/IAIG
/// readback is the granularity hardware actually performed — QEMU
/// writes it back at CCMD[60:59]/IOTLB[58:57] and it can differ from
/// the request (coarser) — so it is logged for observation, never
/// asserted against the requested IIRG/CIRG.
#[cfg(feature = "iommu-program")]
fn run_invalidate_plan(
    regs: &VtdRegs,
    caps: &VtdUnitCaps,
    invq: Option<IntelInvQueue>,
    plan: InvalidatePlan,
) -> Result<(), IommuError> {
    // 26.10a: `tables.intel_invq` is installed only once GSTS.QIES
    // latches (M-2 arm) — on a QI-armed unit the register-based
    // invalidation interface is non-functional (QEMU's intel-iommu
    // models the strict refusal and ignores CCMD.ICC/IOTLB.IVT writes,
    // leaving the completion bits stuck set), so the plan's descriptors
    // route through the invalidation queue instead. QI-absent units
    // keep the register interface — the only path they have.
    if let Some(invq) = invq {
        return run_invalidate_plan_qi(regs, caps, &invq, plan);
    }
    if caps.caps.iva_offset == 0 {
        return Err(IommuError::UnsafeToEnable);
    }
    // F-9: the IVA+IOTLB pair must sit inside the mapped window — a caps
    // snapshot that outruns the map refuses rather than writes OOB.
    if !regs.covers(caps.caps.iva_offset, 16) {
        return Err(IommuError::ProgramGuardFailed);
    }
    let ccmd = match plan.context {
        ContextScope::Global(_) => encode_ccmd_global(),
        ContextScope::Domain(did) => encode_ccmd_domain(did),
    };
    regs.write64(VT_D_CCMD_REG, ccmd);
    poll_status64(regs, VT_D_CCMD_REG, CCMD_ICC, 0)?;
    let caig = ccmd_caig(regs.read64(VT_D_CCMD_REG));
    match plan.iotlb {
        IotlbScope::Page { did, iva } => {
            regs.write64(caps.caps.iva_offset, iva);
            regs.write64(
                caps.caps.iotlb_offset,
                encode_iotlb_page(did, caps.caps.drain_read, caps.caps.drain_write),
            );
        }
        IotlbScope::Domain { did, .. } => regs.write64(
            caps.caps.iotlb_offset,
            encode_iotlb_domain(did, caps.caps.drain_read, caps.caps.drain_write),
        ),
        IotlbScope::Global(_) => {
            regs.write64(caps.caps.iotlb_offset, encode_iotlb_global())
        }
    }
    poll_status64(regs, caps.caps.iotlb_offset, IOTLB_IVT, 0)?;
    let iaig = iotlb_iaig(regs.read64(caps.caps.iotlb_offset));
    crate::serial_println!(
        "[IOMMU][VT-d] invalidate ctx={:?} iotlb={:?} caig={} iaig={}",
        plan.context,
        plan.iotlb,
        caig,
        iaig
    );
    Ok(())
}

/// The §6.5.2.2-3 backend of `run_invalidate_plan` for QI-armed units
/// (26.10a): context-cache + IOTLB invalidate descriptors — followed by
/// `qi_submit_sync`'s drain Wait — through the unit's invalidation
/// queue. The register-window guards don't apply here: nothing on this
/// path touches CCMD/IOTLB/IVA.
#[cfg(feature = "iommu-program")]
fn run_invalidate_plan_qi(
    regs: &VtdRegs,
    caps: &VtdUnitCaps,
    invq: &IntelInvQueue,
    plan: InvalidatePlan,
) -> Result<(), IommuError> {
    let cc_qw0 = match plan.context {
        ContextScope::Global(_) => encode_qi_cc_global(),
        ContextScope::Domain(did) => encode_qi_cc_domain(did),
    };
    let iotlb = match plan.iotlb {
        IotlbScope::Page { did, iva } => {
            // `iva` is the encode_iva output — a page-selective
            // descriptor's qw1 shares the IVA register layout.
            encode_qi_iotlb_page(did, caps.caps.drain_read, caps.caps.drain_write, iva)
        }
        IotlbScope::Domain { did, .. } => {
            encode_qi_iotlb_domain(did, caps.caps.drain_read, caps.caps.drain_write)
        }
        IotlbScope::Global(_) => {
            encode_qi_iotlb_global(caps.caps.drain_read, caps.caps.drain_write)
        }
    };
    qi_submit_sync(regs, invq, &[(cc_qw0, 0), iotlb])?;
    crate::serial_println!(
        "[IOMMU][VT-d] invalidate(QI) ctx={:?} iotlb={:?}",
        plan.context,
        plan.iotlb
    );
    Ok(())
}

#[cfg(feature = "iommu-program")]
fn clear_faults(regs: &VtdRegs) {
    let fsts = regs.read32(VT_D_FSTS_REG);
    if fsts != 0 {
        regs.write32(VT_D_FSTS_REG, fsts);
    }
}

// --- Second-level page table (SLPT) programming (Objective 1) ----------------
// N-level IA-32e-style walk, 4 KiB leaf pages. The depth is the covering
// unit's cached `intel_caps.aw` (Phase 25.3/25.4): QEMU `intel-iommu`
// resolves aw=1 (39-bit guest width, 3 levels), not the previously
// hardcoded aw=2/4-level.

/// IOVA ceiling for an SLPT of `aw` context depth: `agaw_width` bits of
/// guest address; saturates at u64::MAX for aw=4 (66-bit width).
#[cfg(feature = "iommu-program")]
fn slpt_iova_limit(aw: u8) -> u64 {
    let width = agaw_width(aw);
    if width >= 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    }
}

/// Walk (and allocate) the second-level table rooted at `root` down to the
/// leaf PTE for `iova` at `aw_to_level(aw)` depth. Fail-closed on address
/// overflow or allocation failure. Every table page this walk mints gets
/// its parent slot stamped into the mint's `PreparedTablePage` record —
/// the caller's rollback frees the stamped, all-zero suffix in reverse
/// order (F-DMA-5).
/// (Inside the sealed `iommu-program` exception surface.)
#[cfg(feature = "iommu-program")]
// SAFETY: contract -- `root`/`entries` name PMM-owned table pages in the direct map.
unsafe fn slpt_leaf(
    manager: &mut IommuManager,
    root: PhysAddr,
    iova: u64,
    aw: u8,
) -> Result<*mut u64, IommuError> {
    if iova > slpt_iova_limit(aw) {
        return Err(IommuError::AddressOverflow);
    }
    let mut table = root.as_u64() + DIRECT_MAP_OFFSET;
    for level in (1..aw_to_level(aw)).rev() {
        let index = slpt_index(iova, level);
        let entry_ptr = (table as *mut u64).add(index);
        let entry = core::ptr::read_volatile(entry_ptr);
        if entry & SLPT_PRESENT == 0 {
            let next = manager.allocate_table_page(IommuTableKind::IntelSecondLevelRoot)?;
            core::ptr::write_volatile(entry_ptr, encode_slpt_dir_entry(next.as_u64()));
            // F-DMA-5 (audit-dma): stamp the freshly minted page's
            // parent slot into its `PreparedTablePage` record — the
            // `table_pages` suffix above a caller's snapshot IS the
            // mint journal, so a later failure in this attempt can
            // detach and free the page. An unstamped record degrades
            // to the pre-lane shape (the page leaks, nothing worse).
            if let Some(record) = manager
                .table_pages
                .iter_mut()
                .find(|page| page.phys == next)
            {
                record.parent_slot = entry_ptr as usize;
            }
            table = next.as_u64() + DIRECT_MAP_OFFSET;
        } else {
            table = slpt_addr(entry) + DIRECT_MAP_OFFSET;
        }
    }
    Ok((table as *mut u64).add(slpt_index(iova, 0)))
}

/// Non-allocating read-only walk of the second-level table rooted at
/// `root`: the leaf PTE slot for `iova`, or `None` when any level is
/// not present. Never installs a table page — the unmap and
/// mid-map-unwind paths clear leaves strictly by what is live, so a
/// teardown can never mint phantom intermediate pages.
/// (Inside the sealed `iommu-program` exception surface.)
#[cfg(feature = "iommu-program")]
// SAFETY: contract -- `root`/`entries` name PMM-owned table pages in the direct map.
unsafe fn slpt_leaf_existing(root: PhysAddr, iova: u64, aw: u8) -> Option<*mut u64> {
    if iova > slpt_iova_limit(aw) {
        return None;
    }
    let mut table = root.as_u64() + DIRECT_MAP_OFFSET;
    for level in (1..aw_to_level(aw)).rev() {
        let index = slpt_index(iova, level);
        let entry = core::ptr::read_volatile((table as *const u64).add(index));
        if entry & SLPT_PRESENT == 0 {
            return None;
        }
        table = slpt_addr(entry) + DIRECT_MAP_OFFSET;
    }
    Some((table as *mut u64).add(slpt_index(iova, 0)))
}

/// Program one 4 KiB second-level mapping (leaf PTE).
///
/// F-IOMMU-2 (w25-iommu2-fixes): a VT-d SLPT leaf carries independent
/// R/W permission bits; the entry is present while either bit is set,
/// so a W-only leaf is architected (CAP.ZLR describes zero-length reads
/// on write-only pages -- `intel_encoding::cap_zlr` decodes it; SPR28
/// errata concern device reads, never the granted mask). The requested
/// mask is preserved verbatim -- Phase-26.6 F-20's W-only-inexpressible
/// premise retracted; an empty request encodes a not-present leaf.
#[cfg(feature = "iommu-program")]
fn map_domain_page(
    manager: &mut IommuManager,
    root: PhysAddr,
    iova: Iova,
    hpa: Hpa,
    perms: DmaPerms,
    aw: u8,
) -> Result<(), IommuError> {
    // F-ACFIX-REV-1 (corr-w25-acfix-rev): a domain leaf must translate
    // to RAM, never into a device aperture per the boot memory_map --
    // an IOVA -> register-window leaf would let the device DMA into
    // MMIO space through its own second-level table. Same consult the
    // amd_vi twin's map_domain_page carries.
    let Some(boot_info) = (unsafe { crate::BOOT_INFO }) else {
        return Err(IommuError::AddressOverflow);
    };
    if crate::mm::phys_window_is_device_mmio(&boot_info.memory_map, hpa.0, PAGE_SIZE) {
        return Err(IommuError::AddressOverflow);
    }
    // SAFETY: callee contract -- `slpt_leaf` returns a leaf slot inside PMM-owned table pages.
    let leaf = unsafe { slpt_leaf(manager, root, iova.0, aw)? };
    let entry = encode_slpt_leaf_entry(hpa.0, perms.read, perms.write);
    // SAFETY: `leaf` names the window/frame mapped or bounded above.
    unsafe { core::ptr::write_volatile(leaf, entry) };
    #[cfg(feature = "storage-d1")]
    crate::serial_println!(
        "[D1] VT-d leaf iova={:#x} hpa={:#x} pte={:#x}",
        iova.0,
        hpa.0,
        entry
    );
    Ok(())
}

/// Map a page-aligned IOVA range into the domain's second-level tables.
/// The caller (IommuManager::map_iova) has already validated alignment +
/// overflow; `len` is a non-zero multiple of the page size. `aw` is the
/// domain's resolved SLPT depth (the covering units' `intel_caps.aw`).
#[cfg(feature = "iommu-program")]
pub fn map_domain_range(
    manager: &mut IommuManager,
    root: PhysAddr,
    iova: Iova,
    hpa: Hpa,
    len: u64,
    perms: DmaPerms,
    aw: u8,
) -> Result<(), IommuError> {
    let pages = len / PAGE_SIZE;
    // F-DMA-5 (audit-dma): the mint journal for this attempt — every
    // `table_pages` record above this mark was minted by the walk
    // below (slpt_leaf stamps each one's parent slot at mint time).
    // The bound already rides on `table_pages`'s MAX_TABLE_PAGES
    // ceiling, and mints from an earlier call stay below the mark,
    // so a mid-walk abort never touches another attempt's pages.
    let journal_start = manager.table_pages.len();
    for page in 0..pages {
        if let Err(err) = map_domain_page(
            manager,
            root,
            Iova(iova.0 + page * PAGE_SIZE),
            Hpa(hpa.0 + page * PAGE_SIZE),
            perms,
            aw,
        ) {
            // F-IOMMU-1-1 (audit-iommu-1): total unwind — a leaf
            // installed in the SLPT is either recorded or torn down
            // before `err` escapes; there is no third state. Reverse the
            // installed prefix through the non-allocating walk, then
            // invalidate so no cached copy of a cleared leaf outlives it.
            // Each residue is serial-logged and the PRIMARY error
            // propagates — the `gmem unwind residue:` shape.
            let mut residue: u64 = 0;
            let prefix_len = page * PAGE_SIZE;
            if prefix_len != 0 {
                if let Err(unwind_err) =
                    unmap_domain_range(root, iova, prefix_len, aw)
                {
                    residue += 1;
                    crate::serial_println!(
                        "[IOMMU] map unwind residue: prefix clear {:?} at iova={:#x} len={:#x}",
                        unwind_err,
                        iova.0,
                        prefix_len
                    );
                }
            }
            // F-DMA-5 (audit-dma): then free the intermediate tables
            // this attempt minted, deepest-first — the prefix clear
            // already zeroed every leaf a fresh table could carry, so
            // an all-zero table detaches from its parent slot and
            // returns to the PMM; a non-empty one carries a sibling
            // branch and stays (its ancestors stay too). Records minted
            // before `journal_start` belong to earlier, successful
            // attempts and are never touched.
            let mut index = manager.table_pages.len();
            while index > journal_start {
                index -= 1;
                let record = manager.table_pages[index];
                if record.parent_slot == 0 {
                    continue;
                }
                // SAFETY: `record.phys` names a PMM-owned table page in the direct map.
                let child_base =
                    (record.phys.as_u64() + DIRECT_MAP_OFFSET) as *const u64;
                let mut empty = true;
                for slot in 0..(PAGE_SIZE as usize / 8) {
                    // SAFETY: `child_base.add(slot)` stays inside the page.
                    if unsafe { core::ptr::read_volatile(child_base.add(slot)) }
                        != 0
                    {
                        empty = false;
                        break;
                    }
                }
                if !empty {
                    continue;
                }
                // SAFETY: `parent_slot` names a slot inside a live table
                // page — parents are freed strictly after the children
                // they reference (reverse journal order).
                unsafe { core::ptr::write_volatile(record.parent_slot as *mut u64, 0) };
                if let Err(free_err) = manager.free_table_page(record.phys) {
                    residue += 1;
                    crate::serial_println!(
                        "[IOMMU] map unwind residue: table free {:?} at phys={:#x}",
                        free_err,
                        record.phys.as_u64()
                    );
                }
            }
            fence(Ordering::SeqCst);
            if let Err(flush_err) = flush_global(manager) {
                residue += 1;
                crate::serial_println!(
                    "[IOMMU] map unwind residue: invalidate {:?} at iova={:#x} len={:#x}",
                    flush_err,
                    iova.0,
                    len
                );
            }
            if residue != 0 {
                crate::serial_println!(
                    "[IOMMU] map unwind stranded {} residue(s) after {:?} at iova={:#x}",
                    residue,
                    err,
                    iova.0
                );
            }
            return Err(err);
        }
    }
    Ok(())
}

/// Unmap a page-aligned IOVA range (clear leaf PTEs) at `aw` depth.
/// F-IOMMU-1-7 (audit-iommu-1): the walk is non-allocating — an absent
/// level means no live leaf, so teardown never mints the phantom
/// intermediate pages the allocating walk would leave behind.
#[cfg(feature = "iommu-program")]
pub fn unmap_domain_range(
    root: PhysAddr,
    iova: Iova,
    len: u64,
    aw: u8,
) -> Result<(), IommuError> {
    let pages = len / PAGE_SIZE;
    for page in 0..pages {
        // SAFETY: callee contract -- `slpt_leaf_existing` returns a leaf slot inside PMM-owned table pages.
        if let Some(leaf) = unsafe { slpt_leaf_existing(root, iova.0 + page * PAGE_SIZE, aw) } {
            // SAFETY: `leaf` names the window/frame mapped or bounded above.
            unsafe { core::ptr::write_volatile(leaf, 0) };
        }
    }
    // F-10 (25.13b): the cleared leaves must be globally visible before
    // the caller's invalidate drops their cached copies — the same
    // ordering the map path fences before `flush_domain`.
    fence(Ordering::SeqCst);
    Ok(())
}

/// Read-only walk of the second-level table at `aw_to_level(aw)` depth:
/// return the leaf PTE value for `iova`, or 0 when any level is not
/// present. No allocation, no MMIO writes.
/// Used by the boot-time self-test to verify map/unmap read-back.
#[cfg(feature = "iommu-program")]
pub fn read_leaf_pte(root: PhysAddr, iova: u64, aw: u8) -> Result<u64, IommuError> {
    if iova > slpt_iova_limit(aw) {
        return Err(IommuError::AddressOverflow);
    }
    let mut table = root.as_u64() + DIRECT_MAP_OFFSET;
    for level in (1..aw_to_level(aw)).rev() {
        let index = slpt_index(iova, level);
        // SAFETY: `(table as *const u64).add(index)` names the window/frame mapped or bounded above.
        let entry = unsafe { core::ptr::read_volatile((table as *const u64).add(index)) };
        if entry & SLPT_PRESENT == 0 {
            return Ok(0);
        }
        table = slpt_addr(entry) + DIRECT_MAP_OFFSET;
    }
    // SAFETY: `(table as *const u64).add(slpt_index(iova, 0))` names the window/frame mapped or bounded above.
    Ok(unsafe {
        core::ptr::read_volatile((table as *const u64).add(slpt_index(iova, 0)))
    })
}

/// Program a Root Entry (bus) -> Context Entry (device/function) pair routing
/// `bdf` DMA requests through the authorized domain's second-level root.
/// Writes only this device's slots; every other context entry stays zeroed
/// (blocked). Re-validates tables via SRTP and invalidates context-cache and
/// IOTLB afterwards so live translation observes the new routing immediately.
#[cfg(feature = "iommu-program")]
pub fn program_device_context(
    manager: &mut IommuManager,
    domain_id: super::DmaDomainId,
    bdf: Bdf,
    second_level_root: PhysAddr,
) -> Result<(), IommuError> {
    // Scope-exact selection (GAP-25-6): the covering unit — and only the
    // covering unit — programs the context. A device outside every scope,
    // or claimed by conflicting scopes, fails closed. A device covered by
    // an AMD-Vi unit cannot be programmed here at all.
    let unit_index = manager.covering_unit_index(bdf)?;
    if manager.units[unit_index].backend != IommuBackendKind::IntelVtd {
        return Err(IommuError::UnsupportedIommu);
    }
    let (root, caps) = {
        let unit = &manager.units[unit_index];
        (
            unit.tables
                .intel_root
                .ok_or(IommuError::ProgramGuardFailed)?,
            unit.intel_caps.ok_or(IommuError::ProgramGuardFailed)?,
        )
    };
    if !root.is_aligned() || !second_level_root.is_aligned() {
        return Err(IommuError::ProgramGuardFailed);
    }

    // Depth contract: the unit's cached AW must match the domain's
    // resolved SLPT depth — otherwise context and tables would disagree.
    if manager.domain_intel_aw(manager.domain(domain_id)?)? != caps.aw {
        return Err(IommuError::ConflictingIommuCoverage);
    }

    // GAP-25-2: this bus's own context table — a dev:fn slot can no
    // longer alias a device on another bus.
    let context = ensure_context_table(manager, unit_index, bdf.bus)?;

    // SAFETY: `root_entries.add(re_index)` names the window/frame mapped or bounded above.
    unsafe {
        // Root Table Entry (16 B) at bdf.bus -> this bus's context table.
        let root_entries = (root.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        let re_index = (bdf.bus as usize) * 2;
        let re_current = core::ptr::read_volatile(root_entries.add(re_index));
        if re_current & 1 == 0 || (re_current & !0xF_u64) != (context.as_u64() & !0xF_u64) {
            let [re_low, re_high] = encode_root_entry(context.as_u64());
            core::ptr::write_volatile(root_entries.add(re_index + 1), re_high);
            core::ptr::write_volatile(root_entries.add(re_index), re_low);
        }

        // Context Table Entry (16 B), legacy mode: qword 0 contains
        // SLPTPTR + P; qword 1 contains DID[23:8] and AW[2:0].  The prior
        // implementation reversed these qwords, which QEMU correctly treated
        // as an invalid/unmapped context and prevented device DMA completion.
        //
        // The AW is the covering unit's cached capability choice
        // (intel_caps.aw, DQ-25-9) — it must equal the domain's SLPT
        // depth contract or the tables would mix depths; the DID must fit
        // the unit's ND-derived DID width (P25-R4).
        let ce_base = (context.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        let ce_offset = context_entry_offset(bdf.device, bdf.function) / 8;
        let did = domain_id.0;
        if !caps.did_supported(did) {
            return Err(IommuError::ProgramGuardFailed);
        }
        let [ce_low, ce_high] = encode_context_entry(second_level_root.as_u64(), did, caps.aw);
        crate::serial_println!(
            "[IOMMU][VT-d] context programmed bdf={} did={} aw={} slpt={:#x} ce@{:#x}",
            bdf,
            did,
            caps.aw,
            second_level_root.as_u64(),
            context.as_u64() + ((ce_offset * 8) as u64)
        );
        core::ptr::write_volatile(ce_base.add(ce_offset + 1), ce_high);
        core::ptr::write_volatile(ce_base.add(ce_offset), ce_low);
    }
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);

    let regs = VtdRegs::map(manager.units[unit_index].register_base)?;
    validate_enable_guards(root, &manager.units[unit_index].tables.intel_contexts)?;
    let gsts = regs.read32(VT_D_GSTS_REG);
    let active_root = regs.read64(VT_D_RTADDR_REG) & SLPT_ADDR_MASK;
    if gsts & GSTS_TES != 0 && active_root != root.as_u64() {
        return Err(IommuError::ProgramGuardFailed);
    }
    if active_root != root.as_u64() {
        regs.write64(VT_D_RTADDR_REG, root.as_u64());
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
    }
    // GCMD is desired-state (§10.4.4): a write that omits a latched
    // enable bit requests its disable — on an IR-armed unit SRTP-only
    // would implicitly clear IRE/SIRTP while `ir.enabled` stays cached.
    // Composing against latched GSTS keeps TE/IRE and the other enables
    // this write doesn't intend to change.
    regs.write32(VT_D_GCMD_REG, gcmd_write(gsts, GCMD_SRTP));
    poll_status32(&regs, VT_D_GSTS_REG, GSTS_RTPS, GSTS_RTPS)?;
    // P25-R4 (25.5): scope the invalidation to the domain whose context
    // entry was just written — DID = `domain_id.0`, the same value the
    // CE carries (encodability was already validated above).
    run_invalidate_plan(
        &regs,
        &caps,
        manager.units[unit_index].tables.intel_invq,
        InvalidatePlan::for_domain(Some(domain_id.0), &caps),
    )?;
    clear_faults(&regs);
    if gsts & GSTS_TES == 0 {
        // Re-read GSTS: the SRTP write above may have latched RTPS, and
        // the enable bits to carry forward are read fresh per §10.4.4.
        let gsts_now = regs.read32(VT_D_GSTS_REG);
        regs.write32(
            VT_D_GCMD_REG,
            gcmd_write(gsts_now, GCMD_SRTP | GCMD_TE),
        );
        poll_status32(&regs, VT_D_GSTS_REG, GSTS_TES, GSTS_TES)?;
    }
    Ok(())
}

// ── Interrupt remapping (R0.7 step 25.8, P25-R5, DQ-25-8) ─────────────
// New region — coordinate around the in-flight context-model lane.

#[cfg(feature = "iommu-program")]
impl IrRegs for VtdRegs {
    fn write_irta(&mut self, value: u64) {
        self.write64(VT_D_IRTA_REG, value);
    }

    fn write_gcmd(&mut self, value: u32) {
        self.write32(VT_D_GCMD_REG, value);
    }

    fn read_gsts(&mut self) -> u32 {
        self.read32(VT_D_GSTS_REG)
    }
}

/// §5.4 enable sequence for one unit: allocate + zero the IRTE table
/// (direct-mapped — sized to the largest scope source-id; include-all
/// units take the 2048-slot ceiling), publish IRTA, then drive
/// SIRTP→IRTPS and IRE→IRES through `intel_ir::IrEnable`.
///
/// Returns `Ok(Some(gcmd_mask))` when IR is enabled — the mask carries
/// SIRTP|IRE for the caller's later GCMD writes (desired-state
/// register). `Ok(None)` means ECAP.IR=0: no register was written and
/// the unit stays IR-absent, not failed — blocked domains don't need IR.
/// `Err` means the sequence ran and failed, OR the ECAP.QI capability
/// gate refused first (F-IO-1: an IR-but-no-QI unit is refused before
/// the table allocation and any register commit); the unit likewise
/// stays IR-absent and the §5.1 gate keeps refusing its devices.
#[cfg(feature = "iommu-program")]
fn enable_unit_ir(
    manager: &mut IommuManager,
    unit_index: usize,
    regs: &mut VtdRegs,
) -> Result<Option<u32>, IommuError> {
    let (caps, max_sid) = {
        let unit = &manager.units[unit_index];
        let caps = unit.intel_caps.ok_or(IommuError::ProgramGuardFailed)?;
        // Direct-mapped indexing needs a slot for every covered source-id:
        // scoped units size to their largest scope sid; include-all units
        // claim the whole encodable domain (source-ids above the table
        // ceiling refuse at the gate — under-declaring is never allowed).
        let max_sid = if unit.include_all {
            intel_ir::IR_TABLE_MAX_SID
        } else {
            unit.scope_devices
                .iter()
                .map(|b| vtd_source_id(b.bus, b.device, b.function))
                // A bus claim covers every requester on it — size for the
                // bus's largest source-id (dev 31, fn 7), not a phantom
                // bridge BDF (F-8).
                .chain(
                    unit.scope_buses
                        .iter()
                        .map(|bus| vtd_source_id(*bus, 0x1f, 0x7)),
                )
                .max()
                .unwrap_or(0)
        };
        (caps, max_sid)
    };
    if !caps.caps.interrupt_remap {
        return Ok(None);
    }
    // M-2 (26.9): the queued-invalidation interface is required before
    // any IRTE is programmed — IEC invalidations submit only through it.
    // A unit with ECAP.IR but no ECAP.QI cannot flush stale interrupt
    // routes at all, so IR stays absent rather than arming a unit whose
    // IRTE writes could never reach the cache. F-IO-1 (corr-w25-io-irte):
    // the refusal runs before the IRTE table allocation and any register
    // commit — an IR-but-no-QI unit never arms hardware remapping at an
    // orphaned all-zero table, and its pages are never minted.
    if !ecap_qi(caps.ecap) {
        crate::serial_println!(
            "[IOMMU][VT-d] ECAP.QI=0 unit={} — cannot invalidate IEC; IR stays absent",
            unit_index
        );
        return Err(IommuError::UnsafeToEnable);
    }
    let size_sel =
        intel_ir::ir_table_size_sel(max_sid).ok_or(IommuError::UnsafeToEnable)?;
    let table = manager.allocate_table_block(
        IommuTableKind::IntelIrTable,
        intel_ir::ir_table_order(size_sel),
    )?;
    let irta = encode_irta(table.as_u64(), size_sel, caps.caps.eim);

    let mut machine =
        IrEnable::begin(true, irta, GCMD_SRTP, POLL_LIMIT).map_err(|_| IommuError::UnsafeToEnable)?;
    machine.run(regs).map_err(|err| match err {
        IrEnableError::InterruptRemapAbsent => IommuError::UnsafeToEnable,
        IrEnableError::SirtpTimeout | IrEnableError::IreTimeout => IommuError::HardwareTimeout,
    })?;

    let queue_base = manager.allocate_table_page(IommuTableKind::IntelInvQueue)?;
    let status_base = manager.allocate_table_page(IommuTableKind::IntelInvStatus)?;
    regs.write64(VT_D_IQA_REG, encode_iqa(queue_base.as_u64(), 0));
    fence(Ordering::SeqCst);
    // IECTL.IM stays masked: completion is the Wait descriptor's SW
    // status write, never the invalidation-event interrupt.
    regs.write32(VT_D_IECTL_REG, VTD_IECTL_IM);
    regs.write32(
        VT_D_GCMD_REG,
        gcmd_write(regs.read32(VT_D_GSTS_REG), machine.gcmd_mask() | GCMD_QIE),
    );
    poll_status32(regs, VT_D_GSTS_REG, GSTS_QIES, GSTS_QIES)?;
    crate::serial_println!(
        "[IOMMU][VT-d] QI enabled unit={} queue={:#x}",
        unit_index,
        queue_base.as_u64()
    );

    {
        let unit = &mut manager.units[unit_index];
        unit.tables.intel_ir = Some(IntelIrTable {
            base: table,
            size_sel,
        });
        // A-36-2 (DQ-36-4(a)): the MSI door's allocatable band is the
        // direct-mapped table's tail above the largest scoped source-id
        // — `max_sid + 1 .. entries`, top-down. An include_all unit's
        // `max_sid` IS the table ceiling, so its band is empty by
        // construction; the sid-indexed parked entries sit below the
        // band and are never part of it (P36-R3).
        unit.irte_band = intel_ir::IrteBand::new(
            u32::from(max_sid) + 1,
            super::intel_encoding::irta_entry_count(size_sel),
        );
        unit.tables.intel_invq = Some(IntelInvQueue {
            queue_base,
            status_base,
        });
    }
    // Global IEC invalidation at arm time: any interrupt-entry cache
    // state carried from pre-kernel execution is invalidated before the
    // first device IRTE is programmed.
    iec_invalidate_global(manager, unit_index)?;

    manager.units[unit_index].ir.mark_enabled();
    Ok(Some(machine.gcmd_mask() | GCMD_QIE))
}

/// Submit `descs` + a mandatory drain Wait descriptor through the
/// unit's invalidation queue and bounded-poll the SW status dword for
/// completion (§6.5.2.8 — the Wait's SW status write is the completion
/// channel since IECTL stays masked; it also orders every earlier
/// descriptor before the caller returns, so a returned Ok means the
/// invalidation has reached the caches).
///
/// Stateless: the write position is read from IQH — hardware's
/// next-fetch index — not a software tail. Every submission drains
/// fully before returning, so on entry IQH == IQT == next free slot.
/// Indices wrap at `QI_QUEUE_ENTRIES`.
///
/// Per-submission wait-completion ticket (F-IOM2-1): strictly
/// increasing, so a straggler wait-completion carrying an
/// already-issued marker can never equal the live one. Only the low
/// 24 bits — the issued marker's high byte is the nonzero template
/// `MARKER` below; a colliding straggler would have to survive 16M
/// submissions inside a synchronously-drained queue.
#[cfg(feature = "iommu-program")]
static QI_WAIT_TICKET: AtomicU32 = AtomicU32::new(0);

/// The next per-submission wait-completion ticket.
#[cfg(feature = "iommu-program")]
fn qi_wait_ticket() -> u32 {
    QI_WAIT_TICKET.fetch_add(1, Ordering::Relaxed) & 0x00FF_FFFF
}

/// The issued wait-completion marker for this submission: the nonzero
/// template byte OR-ed with a strictly-increasing ticket -- a straggler
/// wait-completion can only carry an already-issued marker, never the
/// live one (F-IOM2-1).
#[cfg(feature = "iommu-program")]
fn qi_wait_marker() -> u32 {
    // The marker's nonzero template -- the high byte keeps every issued
    // marker distinct from the re-armed 0 (a 0 read means "pending").
    const MARKER: u32 = 0x51_00_0000;
    MARKER | qi_wait_ticket()
}

#[cfg(feature = "iommu-program")]
fn qi_submit_sync(
    regs: &VtdRegs,
    invq: &IntelInvQueue,
    descs: &[(u64, u64)],
) -> Result<(), IommuError> {
    const MASK: usize = QI_QUEUE_ENTRIES - 1;
    // F-IOM2-1 (corr-w25-iommu2): MARKER is a per-submission-unique
    // value bound fresh for this submission -- a straggler
    // wait-completion from a prior TIMED-OUT submission can still land
    // in the re-armed status dword, but it carries the straggler's own
    // already-issued marker, never this one (the fixed
    // `const MARKER = 0x51_00_51_00` let it satisfy the next poll
    // early, returning Ok before this submission's own descriptors
    // drained).
    #[allow(non_snake_case)]
    let MARKER = qi_wait_marker();
    // F-IOMMU-1-11 (audit-iommu-1): the descriptor bound is a typed
    // refusal, not debug-only — a batch that would wrap the queue
    // refuses before any slot is written. On a later timeout the next
    // submission re-reads IQH as its write position (the queue is
    // stateless): a skewed head lands naturally mid-ring, the stale
    // in-flight descriptors are never re-issued, and the re-armed
    // status dword can never alias a stale completion write *under
    // the per-submission marker* — the straggler write is observable
    // but un-matchable.
    debug_assert!(descs.len() + 1 < QI_QUEUE_ENTRIES);
    if descs.len() + 1 >= QI_QUEUE_ENTRIES {
        return Err(IommuError::CapacityFull);
    }
    let head = qi_iqh_index(regs.read32(VT_D_IQH_REG));
    let queue = (invq.queue_base.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
    let status = (invq.status_base.as_u64() + DIRECT_MAP_OFFSET) as *mut u32;
    // SAFETY: `status` names the window/frame mapped or bounded above.
    unsafe {
        core::ptr::write_volatile(status, 0);
        for (i, (qw0, qw1)) in descs.iter().enumerate() {
            let index = (head + i) & MASK;
            // Descriptors are 16 bytes (qw0, qw1): index * 2 qwords.
            core::ptr::write_volatile(queue.add(index * 2), *qw0);
            core::ptr::write_volatile(queue.add(index * 2 + 1), *qw1);
        }
        let wait_index = (head + descs.len()) & MASK;
        let (wait_qw0, wait_qw1) = encode_qi_wait_sw(invq.status_base.as_u64(), MARKER);
        core::ptr::write_volatile(queue.add(wait_index * 2), wait_qw0);
        core::ptr::write_volatile(queue.add(wait_index * 2 + 1), wait_qw1);
    }
    // The descriptor writes are to ordinary (WB) memory — fence before
    // the IQT doorbell so the hardware never observes a torn tail.
    fence(Ordering::SeqCst);
    regs.write32(VT_D_IQT_REG, qi_iqt_tail(head + descs.len() + 1));
    fence(Ordering::SeqCst);

    let mut polls = POLL_LIMIT;
    loop {
        // SAFETY: `status` names the window/frame mapped or bounded above.
        let observed = unsafe { core::ptr::read_volatile(status) };
        if observed == MARKER {
            return Ok(());
        }
        if polls == 0 {
            return Err(IommuError::HardwareTimeout);
        }
        polls -= 1;
        core::hint::spin_loop();
    }
}

/// One IEC descriptor + its mandatory Wait descriptor (§6.5.2.7-8).
#[cfg(feature = "iommu-program")]
fn qi_iec_sync(regs: &VtdRegs, invq: &IntelInvQueue, iec_qw0: u64) -> Result<(), IommuError> {
    qi_submit_sync(regs, invq, &[(iec_qw0, 0)])
}

/// Global IEC invalidation for the whole unit — used once at IR arm and
/// whenever an index-selective invalidation can't be scoped.
#[cfg(feature = "iommu-program")]
fn iec_invalidate_global(
    manager: &mut IommuManager,
    unit_index: usize,
) -> Result<(), IommuError> {
    let unit = &manager.units[unit_index];
    let invq = unit
        .tables
        .intel_invq
        .ok_or(IommuError::ProgramGuardFailed)?;
    let regs = VtdRegs::map(unit.register_base)?;
    qi_iec_sync(&regs, &invq, encode_qi_iec_global())
}

/// Index-selective IEC invalidation for IRTE slot `iidx` (`im` bits
/// scale the span). A no-op on IR-absent units — with no IR, nothing
/// was programmed and nothing can be cached. `ir.enabled` without an
/// invalidation queue is a program-guard violation (M-2).
#[cfg(feature = "iommu-program")]
fn iec_invalidate_irte(
    manager: &mut IommuManager,
    unit_index: usize,
    iidx: u16,
) -> Result<(), IommuError> {
    let unit = &manager.units[unit_index];
    if !unit.ir.is_enabled() {
        return Ok(());
    }
    let invq = unit
        .tables
        .intel_invq
        .ok_or(IommuError::ProgramGuardFailed)?;
    let regs = VtdRegs::map(unit.register_base)?;
    qi_iec_sync(&regs, &invq, encode_qi_iec_index(iidx, 0))
}

/// §5.4 step 5: program the covering unit's IRTE slot for `bdf` before an
/// attach returns — the direct-mapped index is the VT-d source-id, and
/// the entry is a present, full-SID-verified remappable IRTE carrying the
/// phase's parked delivery payload (`intel_ir` module docs, DQ-25-8).
///
/// Fail closed: no covering Intel unit, IR not enabled on it, a missing
/// table, an out-of-table source-id, or a full sid set all refuse. The
/// §5.2 G3 exception is preserved by the caller — IR-absent units skip
/// this entirely rather than reaching the refusal here.
#[cfg(feature = "iommu-program")]
pub fn program_device_irte(manager: &mut IommuManager, bdf: Bdf) -> Result<(), IommuError> {
    // Scope-exact selection (GAP-25-6): the covering unit, and only the
    // covering unit, owns this device's IRTE — uncovered or conflicting
    // claims refuse before the IR state is even consulted.
    let unit_index = manager.covering_unit_index(bdf)?;
    if manager.units[unit_index].backend != IommuBackendKind::IntelVtd {
        return Err(IommuError::UnsupportedIommu);
    }
    let (base, entries) = {
        let unit = &manager.units[unit_index];
        if !unit.ir.is_enabled() {
            return Err(IommuError::UnsafeToEnable);
        }
        let table = unit.tables.intel_ir.ok_or(IommuError::ProgramGuardFailed)?;
        (table.base, table.entries())
    };
    let sid = vtd_source_id(bdf.bus, bdf.device, bdf.function);
    let index = intel_ir::irte_index(sid, entries).ok_or(IommuError::ProgramGuardFailed)?;
    // m-1 (26.9): claim the sid slot BEFORE the volatile writes — a
    // CapacityFull after them would leave a live, untracked IRTE (an
    // orphan route nothing can drop). Recording first keeps every error
    // edge pre-write.
    manager.units[unit_index]
        .ir
        .note_sid(sid)
        .map_err(|_| IommuError::CapacityFull)?;
    let [lo, hi] = encode_irte_fixed(sid, IRTE_ATTACH_VECTOR, IRTE_ATTACH_DEST);
    // SAFETY: `slots.add(index as usize * 2 + 1)` names the window/frame mapped or bounded above.
    unsafe {
        let slots = (base.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        // hi (SID/SVT/SQ) first, then lo (P) — a live reader never sees a
        // present entry whose source binding isn't committed yet.
        core::ptr::write_volatile(slots.add(index as usize * 2 + 1), hi);
        core::ptr::write_volatile(slots.add(index as usize * 2), lo);
    }
    fence(Ordering::SeqCst);
    // M-2 (26.9): the written entry reaches the interrupt-entry cache
    // only through an IEC invalidation — without it silicon keeps the
    // stale (empty or stale-remap) route. Index-selective: IM=0 covers
    // exactly this slot.
    iec_invalidate_irte(manager, unit_index, index as u16)?;
    crate::serial_println!(
        "[IOMMU][VT-d] IRTE programmed+IEC bdf={} sid={:#x} index={} table={:#x}",
        bdf,
        sid,
        index,
        base.as_u64()
    );
    Ok(())
}

/// §5.1/§6.6 inverse of `program_device_irte` for detach: when the
/// covering unit's IR is enabled and this source-id's slot was programmed,
/// write the IRTE's present bit off first (a not-present entry can never
/// deliver a stale remapping), then clear its binding qword, then drop
/// the published `sids` record (F-11 — a kept record would read as a
/// programmed claim for a slot the hardware no longer carries; the 25.13b
/// attach ordering re-programs + re-records before the next verdict, so
/// re-attach stays possible without the stale claim). A unit without IR,
/// or a sid never programmed, has nothing to drop.
#[cfg(feature = "iommu-program")]
pub(crate) fn unprogram_device_irte(
    manager: &mut IommuManager,
    unit_index: usize,
    bdf: Bdf,
) -> Result<(), IommuError> {
    let sid = vtd_source_id(bdf.bus, bdf.device, bdf.function);
    if !manager.units[unit_index].ir.sid_programmed(sid) {
        return Ok(());
    }
    let table = manager.units[unit_index]
        .tables
        .intel_ir
        .ok_or(IommuError::ProgramGuardFailed)?;
    let index = intel_ir::irte_index(sid, table.entries())
        .ok_or(IommuError::ProgramGuardFailed)?;
    // SAFETY: `slots.add(index as usize * 2)` names the window/frame mapped or bounded above.
    unsafe {
        let slots = (table.base.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        // lo (P) first — not-present immediately; then the binding qword.
        core::ptr::write_volatile(slots.add(index as usize * 2), 0);
        core::ptr::write_volatile(slots.add(index as usize * 2 + 1), 0);
    }
    fence(Ordering::SeqCst);
    // M-2 (26.9): dropping the IRTE needs the same IEC invalidation as
    // programming it — the cached route outlives the table write
    // otherwise. The sid record is forgotten only after the invalidate
    // lands, so a failed flush keeps the honest programmed claim for a
    // retry.
    iec_invalidate_irte(manager, unit_index, index as u16)?;
    manager.units[unit_index].ir.forget_sid(sid);
    crate::serial_println!(
        "[IOMMU][VT-d] IRTE cleared+IEC bdf={} sid={:#x} index={}",
        bdf,
        sid,
        index
    );
    Ok(())
}

/// A-36-2 / DQ-36-4(a): author the MSI door's delivery payload at a
/// kernel-owned BAND index — `encode_irte_authored` (`SVT=ALL`/
/// `SQ=FULL` against the device's real source-id, fixed delivery,
/// physical `dest_id`, the door's reserved-band `vector`). The write
/// order and IEC discipline are `program_device_irte`'s verbatim
/// (hi-then-lo, then index-selective invalidation); the sid-indexed
/// parked entry is NEVER touched — a band index equal to the device's
/// own sid is a program-guard violation, not an overwrite (P36-R3).
///
/// No `note_sid`: the `ir.sids` set tracks direct-mapped attach slots;
/// band occupancy lives on `unit.irte_band`, owned by the caller.
#[cfg(feature = "iommu-program")]
pub fn program_msi_irte(
    manager: &mut IommuManager,
    unit_index: usize,
    bdf: Bdf,
    index: u32,
    vector: u8,
    dest_id: u32,
) -> Result<(), IommuError> {
    let (base, entries) = {
        let unit = &manager.units[unit_index];
        if !unit.ir.is_enabled() {
            return Err(IommuError::UnsafeToEnable);
        }
        let table = unit.tables.intel_ir.ok_or(IommuError::ProgramGuardFailed)?;
        (table.base, table.entries())
    };
    if index >= entries {
        return Err(IommuError::ProgramGuardFailed);
    }
    let sid = vtd_source_id(bdf.bus, bdf.device, bdf.function);
    if index == sid as u32 {
        // The band can never legally name the direct-mapped slot — its
        // alloc starts at `max_sid + 1`. Treat a hit as a broken guard.
        return Err(IommuError::ProgramGuardFailed);
    }
    let [lo, hi] = encode_irte_authored(sid, vector, dest_id);
    // SAFETY: `slots.add(index as usize * 2 + 1)` names the window/frame mapped or bounded above.
    unsafe {
        let slots = (base.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        core::ptr::write_volatile(slots.add(index as usize * 2 + 1), hi);
        core::ptr::write_volatile(slots.add(index as usize * 2), lo);
    }
    fence(Ordering::SeqCst);
    iec_invalidate_irte(manager, unit_index, index as u16)?;
    crate::serial_println!(
        "[IOMMU][VT-d] IRTE authored bdf={} sid={:#x} index={} vector={:#x} table={:#x}",
        bdf,
        sid,
        index,
        vector,
        base.as_u64()
    );
    Ok(())
}

/// Inverse of `program_msi_irte` for claim teardown / mint unwind:
/// present-bit-off first (a not-present entry can never deliver a stale
/// remappable route), then the binding qword, then the same
/// index-selective IEC the program path ran. No sid bookkeeping — the
/// band index never entered `ir.sids`.
#[cfg(feature = "iommu-program")]
pub(crate) fn unprogram_msi_irte(
    manager: &mut IommuManager,
    unit_index: usize,
    index: u32,
) -> Result<(), IommuError> {
    let Some(table) = manager.units[unit_index].tables.intel_ir else {
        return Ok(());
    };
    if index >= table.entries() {
        return Err(IommuError::ProgramGuardFailed);
    }
    // SAFETY: `slots.add(index as usize * 2)` names the window/frame mapped or bounded above.
    unsafe {
        let slots = (table.base.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        core::ptr::write_volatile(slots.add(index as usize * 2), 0);
        core::ptr::write_volatile(slots.add(index as usize * 2 + 1), 0);
    }
    fence(Ordering::SeqCst);
    iec_invalidate_irte(manager, unit_index, index as u16)?;
    crate::serial_println!(
        "[IOMMU][VT-d] IRTE cleared+IEC index={} table={:#x}",
        index,
        table.base.as_u64()
    );
    Ok(())
}

/// §6.6/§3.2 detach leg on the covering Intel unit (R0.7 25.10):
///
/// 1. **Quiesce + context-clear** — `quarantine_device_context` re-points
///    the device's context entry to the blocked posture (a not-present
///    CE, the same shape `write_blocked_root_table` installs). *Quiesce
///    at this layer* (§3.2 step 1): after the re-point the device cannot
///    install new translations — a further DMA request faults against
///    the blocked context. A caller that also stops bus-mastering does
///    so as a cooperating precondition; it is not the gate.
/// 2. **IRTE drop** — the device's programmed interrupt-remap entry is
///    cleared (when the unit has IR enabled), UNLESS `preserve_irte`:
///    the attach-gate unwind consult (`unwind_attached_device`) passes
///    its `GateIrteLease` provenance down through this leg, so a sid
///    slot that pre-dated the gate is left byte-identical and only a
///    slot the gate itself created is dropped here (M-34-1). The detach
///    tail (`detach_and_deprogram`) always drops it — `false`.
/// 3. **Domain-scoped invalidate** — the 25.5 `InvalidatePlan` for the
///    DID the cleared CE carried, falling back to `domain` when the slot
///    was already not-present (a device quarantined by the fault path
///    detaches identically). `run_invalidate_plan`'s completion poll is
///    §3.2 step 3's bounded wait. The flush runs only on this device's
///    covering unit — the only unit whose caches can hold translations
///    the detached context installed.
#[cfg(feature = "iommu-program")]
pub fn unprogram_device_context(
    manager: &mut IommuManager,
    domain: super::DmaDomainId,
    bdf: Bdf,
    preserve_irte: bool,
) -> Result<(), IommuError> {
    let unit_index = manager.covering_unit_index(bdf)?;
    if manager.units[unit_index].backend != IommuBackendKind::IntelVtd {
        return Err(IommuError::UnsupportedIommu);
    }
    let (root, caps, register_base) = {
        let unit = &manager.units[unit_index];
        (
            unit.tables.intel_root.ok_or(IommuError::ProgramGuardFailed)?,
            unit.intel_caps.ok_or(IommuError::ProgramGuardFailed)?,
            unit.register_base,
        )
    };
    let source_id = vtd_source_id(bdf.bus, bdf.device, bdf.function);

    let did = quarantine_device_context(root, source_id);
    // iommu-r1-corr (F-IOMMU-REV-1-1): the IRTE leg runs under the same
    // lease consult the unwind carried — a preserved-for-lease IRTE is
    // never cleared by a leg that bypasses the consult.
    if !preserve_irte {
        unprogram_device_irte(manager, unit_index, bdf)?;
    }

    let regs = VtdRegs::map(register_base)?;
    fence(Ordering::SeqCst);
    run_invalidate_plan(
        &regs,
        &caps,
        manager.units[unit_index].tables.intel_invq,
        InvalidatePlan::for_domain(Some(did.unwrap_or(domain.0)), &caps),
    )?;
    crate::serial_println!(
        "[IOMMU][VT-d] context cleared bdf={} sid={:#x} did={:?} unit={}",
        bdf,
        source_id,
        did,
        unit_index
    );
    Ok(())
}

/// Read-only snapshot of the VT-d fault status registers (FSTS + FRCD0)
/// for the fault-path proof. No MMIO writes. The FRCD window is located
/// via the cached CAP.FRO-derived offset, never the legacy 0x40/0x48.
#[cfg(feature = "iommu-program")]
pub fn read_fault_regs(base: u64, caps: &VtdUnitCaps) -> Result<(u32, u64, u64), IommuError> {
    let frcd0 = caps
        .frcd_offset(0)
        .ok_or(IommuError::ProgramGuardFailed)?;
    let regs = VtdRegs::map(base)?;
    if !regs.covers(frcd0, 16) {
        return Err(IommuError::ProgramGuardFailed);
    }
    Ok((
        regs.read32(VT_D_FSTS_REG),
        regs.read64(frcd0),
        regs.read64(frcd0 + 8),
    ))
}

/// Flush the IOTLB + context cache across every Intel unit, scoped to
/// `domain` (P25-R4 / R0.6 §5.5): DID-scoped descriptors — the IOTLB
/// additionally page-selective when `range` names the IOVA range and
/// CAP.PSI/MAMV can cover it in one IVA. The global form fires only as
/// the documented per-unit fallback (`intel_invscope::GlobalScopeReason`):
/// CAP.CM caching-mode units, or a DID that exceeds the ND-derived
/// domain-id width — the latter cannot occur here since attach checks
/// `did_supported` before programming.
#[cfg(feature = "iommu-program")]
pub fn flush_domain(
    manager: &IommuManager,
    domain: super::DmaDomainId,
    range: Option<(Iova, u64)>,
) -> Result<(), IommuError> {
    // leo7-AUD-047 (port): every Intel unit must be attempted -- a
    // failure on unit N must not leave units N+1.. with stale IOTLB /
    // context-cache entries for `domain`. The first error is kept and
    // returned once the sweep completes (mirrors amd_vi::flush_domain).
    let mut first_err: Option<IommuError> = None;
    for unit in manager.units.iter() {
        if unit.backend != IommuBackendKind::IntelVtd {
            continue;
        }
        let result = (|| -> Result<(), IommuError> {
            let regs = VtdRegs::map(unit.register_base)?;
            let caps = unit.intel_caps.ok_or(IommuError::ProgramGuardFailed)?;
            let plan = match range {
                Some((iova, len)) => {
                    InvalidatePlan::for_iova_range(Some(domain.0), iova.0, len, &caps)
                }
                None => InvalidatePlan::for_domain(Some(domain.0), &caps),
            };
            run_invalidate_plan(&regs, &caps, unit.tables.intel_invq, plan)
        })();
        if let Err(err) = result {
            first_err.get_or_insert(err);
        }
    }
    match first_err {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

/// The §5.5 global fallback for callers that carry no domain identity
/// (`flush_iotlb`, the read-only smoke epilogue). Anything with a
/// `DmaDomainId` in scope must call `flush_domain` instead.
#[cfg(feature = "iommu-program")]
pub fn flush_global(manager: &IommuManager) -> Result<(), IommuError> {
    // leo7-AUD-047 (port): same every-unit sweep as `flush_domain`.
    let mut first_err: Option<IommuError> = None;
    for unit in manager.units.iter() {
        if unit.backend != IommuBackendKind::IntelVtd {
            continue;
        }
        let result = (|| -> Result<(), IommuError> {
            let regs = VtdRegs::map(unit.register_base)?;
            let caps = unit.intel_caps.ok_or(IommuError::ProgramGuardFailed)?;
            run_invalidate_plan(
                &regs,
                &caps,
                unit.tables.intel_invq,
                InvalidatePlan::for_domain(None, &caps),
            )
        })();
        if let Err(err) = result {
            first_err.get_or_insert(err);
        }
    }
    match first_err {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

#[cfg(feature = "iommu-program")]
fn poll_status32(regs: &VtdRegs, offset: u64, mask: u32, expected: u32) -> Result<(), IommuError> {
    for _ in 0..POLL_LIMIT {
        if regs.read32(offset) & mask == expected {
            return Ok(());
        }
        core::hint::spin_loop();
    }
    Err(IommuError::HardwareTimeout)
}

#[cfg(feature = "iommu-program")]
fn poll_status64(regs: &VtdRegs, offset: u64, mask: u64, expected: u64) -> Result<(), IommuError> {
    for _ in 0..POLL_LIMIT {
        if regs.read64(offset) & mask == expected {
            return Ok(());
        }
        core::hint::spin_loop();
    }
    Err(IommuError::HardwareTimeout)
}

#[cfg(feature = "iommu-program")]
struct VtdRegs {
    base: u64,
    /// Bytes mapped at `base` (a `PAGE_SIZE` multiple). Every access must
    /// satisfy `offset + size <= mapped` — capability-derived offsets
    /// (FRO/IRO windows) are checked via `covers` before use (F-9).
    mapped: u64,
}

#[cfg(feature = "iommu-program")]
impl VtdRegs {
    fn map(base: u64) -> Result<Self, IommuError> {
        // F-17: the firmware-supplied register base is untrusted input in
        // ALL profiles — refuse an unaligned base instead of mapping one
        // page and addressing another. The stored base is the masked page
        // so `ptr()` can never address outside the mapped window even if a
        // future construction path bypasses this check.
        if base & (PAGE_SIZE - 1) != 0 {
            return Err(IommuError::InvalidAcpiTable);
        }
        let page_phys = base & !(PAGE_SIZE - 1);
        // F-IOMMU-1-14 (audit-iommu-1): the base must also not lie inside
        // usable RAM — a register window overlapping memory the kernel
        // owns is a bogus firmware claim and maps a device surface over
        // live pages (fail closed, same polarity as `parse_drhd`).
        if crate::cap::space::is_address_in_usable_ram(page_phys, PAGE_SIZE) {
            return Err(IommuError::InvalidAcpiTable);
        }
        let mut regs = Self {
            base: page_phys,
            mapped: 0,
        };
        // F-9 (25.13c): the window is capability-sized, not one page.
        // Bootstrap order is fixed by the spec — CAP/ECAP live at
        // 0x08/0x10 on page 0, so map page 0, read them, then extend to
        // `register_block_len` bytes so the FRCD window (CAP.FRO*16 +
        // NFR*16) and the IVA/IOTLB pair (ECAP.IRO*16 .. +16) are covered.
        // QEMU's unit (FRO=0x22 → 0x220, IRO=0xf → 0xf0) fits page 0, so
        // the single-page map was never exercised wrongly on the rig;
        // conforming hardware may place either block up to ~0x3ff0, past
        // the first page.
        regs.extend_window(PAGE_SIZE)?;
        let cap = regs.read64(VT_D_CAP_REG);
        let ecap = regs.read64(VT_D_ECAP_REG);
        regs.extend_window(super::intel_caps::register_block_len(cap, ecap))?;
        Ok(regs)
    }

    /// Extend the mapped window to cover `end` bytes from `base`
    /// (idempotent — pages already mapped are not remapped). On failure
    /// the object still covers only the pages actually mapped: callers
    /// propagate the error and no out-of-window access is reachable.
    fn extend_window(&mut self, end: u64) -> Result<(), IommuError> {
        // F-ACPI-1 (w25-fix-acpi-firmware): the DRHD-declared register
        // window must be device aperture per the boot memory_map
        // before the page loop installs writable direct-map leaves --
        // a register_base over RAM maps kernel memory into the unit
        // (same polarity as the usable-RAM gate in `map`).
        let Some(boot_info) = (unsafe { crate::BOOT_INFO }) else {
            return Err(IommuError::InvalidAcpiTable);
        };
        if !crate::mm::phys_window_is_device_mmio(&boot_info.memory_map, self.base, end) {
            crate::serial_println!(
                "[IOMMU][VT-d] register window base={:#x} len={:#x} not device aperture; refused",
                self.base,
                end
            );
            return Err(IommuError::InvalidAcpiTable);
        }
        let flags = PageFlags::PRESENT
            | PageFlags::WRITABLE
            | PageFlags::NO_CACHE
            | PageFlags::WRITE_THROUGH
            | PageFlags::NO_EXECUTE;
        while self.mapped < end {
            let phys = self
                .base
                .checked_add(self.mapped)
                .ok_or(IommuError::AddressOverflow)?;
            let virt = phys
                .checked_add(DIRECT_MAP_OFFSET)
                .ok_or(IommuError::AddressOverflow)?;
            VMM.lock()
                .map_page_no_flush(VirtAddr::new(virt), PhysAddr::new(phys), flags)
                .map_err(|_| IommuError::OutOfMemory)?;
            // F-VS-1: mirror each committed kernel-half leaf's parent
            // slot into every registered VSpace root.
            crate::mm::vmm::propagate_kernel_half();
            // F-IOMMU-1-15 (audit-iommu-1): the same-VA re-map can leave a
            // stale huge-page TLB entry cached from an earlier (huge)
            // translation; the local invalidate drops it — cheap and
            // LAPIC-independent (a remote shootdown is not needed: only
            // the mapping core dereferences the window).
            // SAFETY: `invlpg [{}]` -- privileged op; operands/options declare the effects.
            unsafe {
                core::arch::asm!(
                    "invlpg [{}]",
                    in(reg) virt,
                    options(nostack, preserves_flags)
                );
            }
            self.mapped += PAGE_SIZE;
        }
        Ok(())
    }

    /// Whether `[offset, offset + len)` lies inside the mapped window —
    /// the fail-closed guard on capability-derived offsets (F-9): a caps
    /// snapshot disagreeing with what `map` covered must refuse rather
    /// than read/write out of the window.
    fn covers(&self, offset: u64, len: u64) -> bool {
        offset
            .checked_add(len)
            .map_or(false, |end| end <= self.mapped)
    }

    fn ptr<T>(&self, offset: u64) -> *mut T {
        debug_assert!(
            self.base & (PAGE_SIZE - 1) == 0,
            "VT-d register base must be 4 KiB aligned"
        );
        debug_assert!(
            offset + (core::mem::size_of::<T>() as u64) <= self.mapped,
            "VT-d register access outside the mapped window"
        );
        (self.base + offset + DIRECT_MAP_OFFSET) as *mut T
    }

    fn read32(&self, offset: u64) -> u32 {
        // SAFETY: `self.ptr(offset) as *const u32` names the window/frame mapped or bounded above.
        unsafe { core::ptr::read_volatile(self.ptr(offset) as *const u32) }
    }

    fn write32(&self, offset: u64, value: u32) {
        // SAFETY: `self.ptr(offset)` names the window/frame mapped or bounded above.
        unsafe { core::ptr::write_volatile(self.ptr(offset), value) }
    }

    fn read64(&self, offset: u64) -> u64 {
        // SAFETY: `self.ptr(offset) as *const u64` names the window/frame mapped or bounded above.
        unsafe { core::ptr::read_volatile(self.ptr(offset) as *const u64) }
    }

    fn write64(&self, offset: u64, value: u64) {
        // SAFETY: `self.ptr(offset)` names the window/frame mapped or bounded above.
        unsafe { core::ptr::write_volatile(self.ptr(offset), value) }
    }
}

// --- Hardware-fault drain (Phase 25.9, P25-R8 / DQ-25-7 / GAP-25-10) ----
// Polled pass per P25-R8 — no fault IRQ is routed this phase (GAP-23-5
// precedent). Per record, the R0.6 §4.5 ratified order: read → re-point
// the faulting device's context to the blocked table → domain-scoped
// invalidation → log into the domain's fault_log → release the record.
// FSTS bits are acked only after every consumed record is released.

/// §4.5 step 2 — the device-quarantine action: re-point the faulting
/// requester's context entry to the blocked table (a not-present CE; the
/// same posture `write_blocked_root_table` installs for unattached
/// devices). Walks the requester's *root* entry so the per-bus context
/// pointer is honored under either context-table topology, then clears
/// the CE so the device cannot install new translations. Returns the DID
/// the entry was programmed with while present.
#[cfg(feature = "iommu-program")]
pub(crate) fn quarantine_device_context(root_table: PhysAddr, source_id: u16) -> Option<u16> {
    use super::intel_encoding::{context_entry_offset, root_entry_ctp};

    let bus = (source_id >> 8) as u8;
    let device = ((source_id >> 3) & 0x1f) as u8;
    let function = (source_id & 0x7) as u8;
    // SAFETY: `root_entries.add(bus as usize * 2)` names the window/frame mapped or bounded above.
    unsafe {
        let root_entries = (root_table.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        let re_lo = core::ptr::read_volatile(root_entries.add(bus as usize * 2));
        if !super::intel_encoding::root_entry_present(re_lo) {
            return None;
        }
        let context = (root_entry_ctp(re_lo) + DIRECT_MAP_OFFSET) as *mut u64;
        let ce_index = context_entry_offset(device, function) / 8;
        let ce_lo = core::ptr::read_volatile(context.add(ce_index));
        let ce_hi = core::ptr::read_volatile(context.add(ce_index + 1));
        let did = super::fault::context_domain_did(re_lo, ce_lo, ce_hi);
        if did.is_some() {
            // Present → re-point to blocked: clear the low qword (the
            // present bit) first so a half-written CE reads as
            // not-present — fails closed — never present with a zeroed
            // DID/address-width.
            core::ptr::write_volatile(context.add(ce_index), 0);
            core::ptr::write_volatile(context.add(ce_index + 1), 0);
            // F-10 (25.13b): fence before the caller's invalidate so the
            // not-present CE is visible before stale translations drop.
            fence(Ordering::SeqCst);
        }
        did
    }
}

/// §4.5 step 3 — context-cache + IOTLB invalidation scoped to the
/// faulting domain (P25-R4, shared `intel_invscope` plan since 25.5).
/// A DID the unit cannot encode — or no DID at all (the fault never
/// resolved through a domain) — falls back to the §5.5 global form.
#[cfg(feature = "iommu-program")]
fn fault_scoped_invalidate(
    regs: &VtdRegs,
    caps: &VtdUnitCaps,
    invq: Option<IntelInvQueue>,
    did: Option<u16>,
) -> Result<(), IommuError> {
    run_invalidate_plan(regs, caps, invq, InvalidatePlan::for_domain(did, caps))
}

/// One bounded drain pass over a unit's FRCD window. Per record: read +
/// decode → `quarantine_device_context` → `fault_scoped_invalidate` →
/// `fault_record_to_dma` → `dma_domain_process_fault` on the resolved
/// domain (DID → `DmaDomainObject.iommu_domain`; an unbound DID stays a
/// kernel-level record, never a panic) → FRCD.F release. Records beyond
/// `FAULT_DRAIN_PASS_BUDGET` keep FSTS.PPF set for the next pass; FSTS is
/// acked last so no fault is lost or double-acked.
#[cfg(feature = "iommu-program")]
pub fn drain_unit_faults(
    manager: &IommuManager,
    unit_index: usize,
    space: &mut crate::cap::space::CapabilitySpace,
    budget: &mut super::fault::DomainDrainBudget,
) -> Result<super::fault::DrainStats, IommuError> {
    let mut stats = super::fault::DrainStats::default();
    let unit = &manager.units[unit_index];
    if unit.backend != IommuBackendKind::IntelVtd {
        return Ok(stats);
    }
    let (caps, root_table) = match (unit.intel_caps, unit.tables.intel_root) {
        (Some(caps), Some(root)) => (caps, root),
        _ => return Ok(stats),
    };
    let segment = unit.segment;
    let nfr = caps.caps.fault_regs;
    let regs = VtdRegs::map(unit.register_base)?;

    let fsts = regs.read32(VT_D_FSTS_REG);
    let mut pending: heapless::Vec<u16, 256> = heapless::Vec::new();
    if fsts & FSTS_PPF != 0 {
        for index in 0..nfr {
            let Some(offset) = caps.frcd_offset(index) else {
                break;
            };
            // F-9: an offset past the mapped window ends the scan — no
            // out-of-window read, and unmarked records keep PPF set.
            if !regs.covers(offset, 16) {
                break;
            }
            if regs.read64(offset + 8) & FRCD_F != 0 {
                let _ = pending.push(index);
            }
        }
    }
    // Non-record status bits (PFO/IQE/ICE/ITE) are still acked below
    // even when no FRCD work exists.
    if fsts == 0 {
        return Ok(stats);
    }

    let order = super::fault::drain_order(fsts_fri(fsts), nfr, &pending);
    for &index in order.iter() {
        let Some(offset) = caps.frcd_offset(index) else {
            continue;
        };
        if !regs.covers(offset, 16) {
            continue;
        }
        // §4.5 step 1 — read the record.
        let record = decode_frcd(regs.read64(offset), regs.read64(offset + 8));
        // §4.5 step 2 — device-quarantine re-point (extracts the DID).
        let did = quarantine_device_context(root_table, record.source_id);
        // §4.5 step 3 — domain-scoped invalidation.
        fault_scoped_invalidate(&regs, &caps, unit.tables.intel_invq, did)?;
        // §4.5 step 4 — log: deliver to the domain's fault log via the
        // storm-budget/quarantine path, or keep a kernel-level record.
        let fault = super::fault::fault_record_to_dma(&record, segment);
        match did.and_then(|did| space.dma_domain_by_iommu_did(did)) {
            Some(object) if budget.admit(object) => {
                // P37-R2: the delivered arm was silent — the record→DID→
                // domain link journals verbatim ahead of the lifecycle
                // leg (its own [P37-FAULT] lines follow inside `space`).
                crate::serial_println!(
                    "[P37-FAULT] delivered unit={} frcd={} sid={:#06x} did={:?} domain={} class={:?} reason={:#06x} iova={:#x}",
                    unit_index,
                    index,
                    record.source_id,
                    did,
                    object,
                    super::fault::classify_reason(record.reason),
                    fault.reason,
                    fault.iova
                );
                space.dma_domain_process_fault(
                    object,
                    fault.reason,
                    fault.iova,
                    fault.device_attachment_id,
                    manager,
                );
                stats.delivered += 1;
            }
            Some(object) => {
                stats.marked += 1;
                crate::serial_println!(
                    "[IOMMU][VT-d] drain mark unit={} frcd={} domain_obj={} reason={:#06x} sid={:#06x} — per-domain budget",
                    unit_index,
                    index,
                    object,
                    fault.reason,
                    record.source_id
                );
            }
            None => {
                stats.unresolved += 1;
                crate::serial_println!(
                    "[IOMMU][VT-d] drain unresolved unit={} frcd={} did={:?} reason={:#06x} iova={:#x} sid={:#06x}",
                    unit_index,
                    index,
                    did,
                    fault.reason,
                    fault.iova,
                    record.source_id
                );
            }
        }
        // §4.5 step 5 — release the record (W1C on FRCD.F), once only.
        regs.write64(offset + 8, encode_frcd_release());
        stats.records += 1;
    }
    stats.deferred = pending.len().saturating_sub(order.len()) as u32;

    // §4.5 tail — FSTS acknowledge last. Re-scan the window before acking
    // PPF: hardware may have recorded during the pass, and a record is
    // never acked before it is consumed.
    let mut pending_remain = stats.deferred != 0;
    if !pending_remain {
        for index in 0..nfr {
            let Some(offset) = caps.frcd_offset(index) else {
                break;
            };
            if !regs.covers(offset, 16) {
                break;
            }
            if regs.read64(offset + 8) & FRCD_F != 0 {
                pending_remain = true;
                break;
            }
        }
    }
    let fsts_now = regs.read32(VT_D_FSTS_REG);
    if fsts_now & FSTS_PFO != 0 {
        stats.overflows += 1;
        crate::serial_println!(
            "[IOMMU][VT-d] drain unit={} FSTS.PFO overflow — hardware dropped fault records",
            unit_index
        );
    }
    let ack = super::fault::fsts_ack_mask(fsts_now, pending_remain);
    if ack != 0 {
        regs.write32(VT_D_FSTS_REG, ack);
    }
    Ok(stats)
}
