//! Intel VT-d backend discovery from DMAR.

#[cfg(feature = "iommu-program")]
use core::sync::atomic::{Ordering, fence};

use crate::acpi::dmar::{DeviceScope, DmarTable};
use crate::mm::address::PAGE_SIZE;
#[cfg(feature = "iommu-program")]
use crate::mm::address::{DIRECT_MAP_OFFSET, PhysAddr, VirtAddr};
#[cfg(feature = "iommu-program")]
use crate::mm::vmm::{PageFlags, VMM};
use crate::pci::device::Bdf;
#[cfg(feature = "iommu-program")]
use crate::pci::topology::PciTopology;

#[cfg(feature = "iommu-program")]
use super::IommuProgramOptions;
#[cfg(feature = "iommu-program")]
use super::domain::DmaDomainHandle;
#[cfg(feature = "iommu-program")]
use super::table::{self, IntelSlptCodec, MapOutcome, TableMemory, UnmapOutcome};
#[cfg(feature = "iommu-program")]
use super::{DmaPerms, Hpa, Iova};
use super::{IommuBackendKind, IommuError, IommuManager, IommuTableKind, IommuUnit};

#[cfg(feature = "iommu-program")]
const VT_D_CAP_REG: u64 = 0x08;
#[cfg(feature = "iommu-program")]
const VT_D_ECAP_REG: u64 = 0x10;
#[cfg(feature = "iommu-program")]
const VT_D_GCMD_REG: u64 = 0x18;
#[cfg(feature = "iommu-program")]
const VT_D_GSTS_REG: u64 = 0x1c;
#[cfg(feature = "iommu-program")]
const VT_D_RTADDR_REG: u64 = 0x20;
#[cfg(feature = "iommu-program")]
const VT_D_CCMD_REG: u64 = 0x28;
#[cfg(feature = "iommu-program")]
const VT_D_FSTS_REG: u64 = 0x34;
#[cfg(feature = "iommu-program")]
const VT_D_FRCD_LOW_REG: u64 = 0x40;
#[cfg(feature = "iommu-program")]
const VT_D_FRCD_HIGH_REG: u64 = 0x48;

#[cfg(feature = "iommu-program")]
const GCMD_TE: u32 = 1 << 31;
#[cfg(feature = "iommu-program")]
const GCMD_SRTP: u32 = 1 << 30;
#[cfg(feature = "iommu-program")]
const GSTS_TES: u32 = 1 << 31;
#[cfg(feature = "iommu-program")]
const GSTS_RTPS: u32 = 1 << 30;

#[cfg(feature = "iommu-program")]
const CCMD_ICC: u64 = 1 << 63;
#[cfg(feature = "iommu-program")]
const CCMD_GLOBAL: u64 = 1 << 61;
#[cfg(feature = "iommu-program")]
const IOTLB_IVT: u64 = 1 << 63;
#[cfg(feature = "iommu-program")]
const IOTLB_GLOBAL: u64 = 1 << 60;

#[cfg(feature = "iommu-program")]
const POLL_LIMIT: usize = 1_000_000;

pub fn discover_units(dmar: &DmarTable, manager: &mut IommuManager) -> Result<(), IommuError> {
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
            unit.add_scope_device(scope_to_bdf(drhd.segment, *scope));
        }

        let root = manager.allocate_table_page(IommuTableKind::IntelRootTable)?;
        let context = manager.allocate_table_page(IommuTableKind::IntelContextTable)?;
        unit.tables.intel_root = Some(root);
        unit.tables.intel_context = Some(context);
        crate::serial_println!(
            "[IOMMU][VT-d] prepared Root/Context tables segment={} root={:#x} context={:#x} programmed=false",
            drhd.segment,
            root.as_u64(),
            context.as_u64()
        );
        manager.push_unit(unit)?;
    }

    for rmrr in dmar.rmrrs.iter() {
        crate::serial_println!(
            "[IOMMU][VT-d] RMRR preserved as deny-list candidate segment={} base={:#x} limit={:#x}",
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
    let unit = manager
        .units
        .get(unit_index)
        .ok_or(IommuError::ProgramGuardFailed)?;
    let root = unit
        .tables
        .intel_root
        .ok_or(IommuError::ProgramGuardFailed)?;
    let context = unit
        .tables
        .intel_context
        .ok_or(IommuError::ProgramGuardFailed)?;

    crate::serial_println!(
        "[IOMMU][VT-d] program start unit={} segment={} base={:#x} confirm_te={}",
        unit_index,
        unit.segment,
        unit.register_base,
        options.confirm_te
    );
    write_blocked_root_table(root, context, unit, pci_topology)?;
    fence(Ordering::SeqCst);
    crate::serial_println!(
        "[IOMMU][VT-d] root table={:#x} context table={:#x} default_context_present=false",
        root.as_u64(),
        context.as_u64()
    );

    let regs = VtdRegs::map(unit.register_base)?;
    let cap = regs.read64(VT_D_CAP_REG);
    let ecap = regs.read64(VT_D_ECAP_REG);
    let gsts = regs.read32(VT_D_GSTS_REG);
    let fsts = regs.read32(VT_D_FSTS_REG);
    let frcd_low = regs.read64(VT_D_FRCD_LOW_REG);
    let frcd_high = regs.read64(VT_D_FRCD_HIGH_REG);
    crate::serial_println!(
        "[IOMMU][VT-d] cap={:#018x} ecap={:#018x} gsts={:#010x}",
        cap,
        ecap,
        gsts
    );
    super::fault::log_intel_fault_status(unit_index, fsts, frcd_low, frcd_high);

    if !options.confirm_te {
        crate::serial_println!("[IOMMU][VT-d] dry-run complete, TE not enabled");
        return Ok(());
    }

    validate_enable_guards(root, context)?;
    regs.write64(VT_D_RTADDR_REG, root.as_u64());
    fence(Ordering::SeqCst);
    crate::serial_println!("[IOMMU][VT-d] root table address written");

    let gcmd = regs.read32(VT_D_GCMD_REG) | GCMD_SRTP;
    regs.write32(VT_D_GCMD_REG, gcmd);
    poll_status32(&regs, VT_D_GSTS_REG, GSTS_RTPS, GSTS_RTPS)?;
    crate::serial_println!("[IOMMU][VT-d] root table pointer accepted");

    context_global_invalidate(&regs)?;
    crate::serial_println!("[IOMMU][VT-d] context invalidation ok");
    iotlb_global_invalidate(&regs, ecap)?;
    crate::serial_println!("[IOMMU][VT-d] iotlb invalidation ok");
    clear_faults(&regs);
    crate::serial_println!("[IOMMU][VT-d] faults cleared");

    let gcmd = regs.read32(VT_D_GCMD_REG) | GCMD_TE;
    // QEMU (10.2) reads GCMD as 0 (write-through register), so a blind
    // read-modify-write here would clear SRTP; re-assert both bits — SRTP is
    // idempotent once RTPS is set and TE is the bit we intend to change.
    let _ = gcmd;
    regs.write32(VT_D_GCMD_REG, GCMD_SRTP | GCMD_TE);
    crate::serial_println!("[IOMMU][VT-d] translation enable requested");
    poll_status32(&regs, VT_D_GSTS_REG, GSTS_TES, GSTS_TES)?;
    manager.units[unit_index].translation_enabled = true;
    crate::serial_println!("[IOMMU][VT-d] translation enabled");
    Ok(())
}

fn scope_to_bdf(segment: u16, scope: DeviceScope) -> Bdf {
    Bdf {
        segment,
        bus: scope.bus,
        device: scope.device,
        function: scope.function,
    }
}

#[cfg(feature = "iommu-program")]
fn write_blocked_root_table(
    root: PhysAddr,
    context: PhysAddr,
    unit: &IommuUnit,
    pci_topology: &PciTopology,
) -> Result<(), IommuError> {
    if !root.is_aligned() || !context.is_aligned() {
        return Err(IommuError::ProgramGuardFailed);
    }

    unsafe {
        let entries = (root.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        if unit.include_all {
            for bus in 0..=255usize {
                write_root_entry(entries, bus, context);
            }
        } else {
            for scope in unit.scope_devices.iter() {
                write_root_entry(entries, scope.bus as usize, context);
            }
            for device in pci_topology.devices.iter() {
                if device.bdf.segment == unit.segment {
                    write_root_entry(entries, device.bdf.bus as usize, context);
                }
            }
        }
    }

    Ok(())
}

#[cfg(feature = "iommu-program")]
unsafe fn write_root_entry(entries: *mut u64, bus: usize, context: PhysAddr) {
    let index = bus * 2;
    unsafe {
        core::ptr::write_volatile(entries.add(index), context.as_u64() | 1);
        core::ptr::write_volatile(entries.add(index + 1), 0);
    }
}

#[cfg(feature = "iommu-program")]
fn validate_enable_guards(root: PhysAddr, context: PhysAddr) -> Result<(), IommuError> {
    if !root.is_aligned() || !context.is_aligned() {
        return Err(IommuError::ProgramGuardFailed);
    }
    Ok(())
}

#[cfg(feature = "iommu-program")]
fn context_global_invalidate(regs: &VtdRegs) -> Result<(), IommuError> {
    regs.write64(VT_D_CCMD_REG, CCMD_ICC | CCMD_GLOBAL);
    poll_status64(regs, VT_D_CCMD_REG, CCMD_ICC, 0)
}

#[cfg(feature = "iommu-program")]
fn iotlb_global_invalidate(regs: &VtdRegs, ecap: u64) -> Result<(), IommuError> {
    let offset = (((ecap >> 8) & 0x3ff) * 16) as u64;
    if offset == 0 {
        return Err(IommuError::UnsafeToEnable);
    }
    let iotlb_reg = offset + 8;
    regs.write64(iotlb_reg, IOTLB_IVT | IOTLB_GLOBAL);
    poll_status64(regs, iotlb_reg, IOTLB_IVT, 0)
}

#[cfg(feature = "iommu-program")]
fn clear_faults(regs: &VtdRegs) {
    let fsts = regs.read32(VT_D_FSTS_REG);
    if fsts != 0 {
        regs.write32(VT_D_FSTS_REG, fsts);
    }
}

// --- Second-level page table (SLPT) programming (Objective 1) ----------------
// 4-level IA-32e-style walk (PML4 -> PDPT -> PD -> PT), 4 KiB leaf pages.

#[cfg(feature = "iommu-program")]
const SLPT_ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;

/// Direct-map/PMM adapter for the shared transactional table core.
#[cfg(feature = "iommu-program")]
struct SlptMemory<'a> {
    manager: &'a mut IommuManager,
    domain: DmaDomainHandle,
    allocated: usize,
}

#[cfg(feature = "iommu-program")]
impl TableMemory for SlptMemory<'_> {
    fn read_entry(&mut self, table: u64, index: usize) -> Result<u64, IommuError> {
        let ptr = (table + DIRECT_MAP_OFFSET) as *const u64;
        if index >= table::TABLE_ENTRIES {
            return Err(IommuError::ProgramGuardFailed);
        }
        Ok(unsafe { core::ptr::read_volatile(ptr.add(index)) })
    }

    fn write_entry(&mut self, table: u64, index: usize, value: u64) -> Result<(), IommuError> {
        let ptr = (table + DIRECT_MAP_OFFSET) as *mut u64;
        if index >= table::TABLE_ENTRIES {
            return Err(IommuError::ProgramGuardFailed);
        }
        unsafe { core::ptr::write_volatile(ptr.add(index), value) };
        Ok(())
    }

    fn allocate_table(&mut self) -> Result<u64, IommuError> {
        let page = self
            .manager
            .allocate_table_page_for_domain(IommuTableKind::IntelSecondLevelRoot, self.domain)?;
        self.allocated += 1;
        Ok(page.as_u64())
    }

    fn table_capacity_remaining(&self) -> usize {
        self.manager.table_capacity_for(self.domain)
    }

    fn tables_allocated(&self) -> usize {
        self.allocated
    }
}

/// Preflight a mapping without modifying page tables.
#[cfg(feature = "iommu-program")]
pub fn plan_domain_range(
    manager: &mut IommuManager,
    domain: DmaDomainHandle,
    root: PhysAddr,
    iova: Iova,
    hpa: Hpa,
    len: u64,
    page_size: u64,
) -> Result<table::MapPlan, IommuError> {
    let mut memory = SlptMemory {
        manager,
        domain,
        allocated: 0,
    };
    table::plan_range::<_, IntelSlptCodec>(
        &mut memory,
        root.as_u64(),
        iova.0,
        hpa.0,
        len,
        page_size,
    )
}

/// Map a page-aligned IOVA range into the domain's second-level tables.
/// Preflight, rollback and read-back live in `iommu::table`.
#[cfg(feature = "iommu-program")]
pub fn map_domain_range(
    manager: &mut IommuManager,
    domain: DmaDomainHandle,
    root: PhysAddr,
    iova: Iova,
    hpa: Hpa,
    len: u64,
    perms: DmaPerms,
) -> Result<MapOutcome, IommuError> {
    let mut memory = SlptMemory {
        manager,
        domain,
        allocated: 0,
    };
    let outcome = table::map_range::<_, IntelSlptCodec>(
        &mut memory,
        root.as_u64(),
        iova.0,
        hpa.0,
        len,
        perms,
        PAGE_SIZE,
    )?;
    #[cfg(feature = "storage-d1")]
    if let Ok(Some(leaf)) =
        table::read_leaf::<_, IntelSlptCodec>(&mut memory, root.as_u64(), iova.0)
    {
        crate::serial_println!(
            "[D1] VT-d leaf iova={:#x} hpa={:#x} pte={:#x}",
            iova.0,
            hpa.0,
            leaf
        );
    }
    Ok(outcome)
}

/// Unmap a page-aligned IOVA range, verifying every committed leaf first.
#[cfg(feature = "iommu-program")]
pub fn unmap_domain_range(
    manager: &mut IommuManager,
    domain: DmaDomainHandle,
    root: PhysAddr,
    iova: Iova,
    hpa: Hpa,
    len: u64,
    perms: DmaPerms,
) -> Result<UnmapOutcome, IommuError> {
    let mut memory = SlptMemory {
        manager,
        domain,
        allocated: 0,
    };
    table::unmap_range::<_, IntelSlptCodec>(
        &mut memory,
        root.as_u64(),
        iova.0,
        len,
        hpa.0,
        perms,
        PAGE_SIZE,
    )
}

/// Read-only walk of the second-level table.
#[cfg(feature = "iommu-program")]
pub fn read_domain_leaf(
    manager: &mut IommuManager,
    domain: DmaDomainHandle,
    root: PhysAddr,
    iova: u64,
) -> Result<Option<u64>, IommuError> {
    let mut memory = SlptMemory {
        manager,
        domain,
        allocated: 0,
    };
    table::read_leaf::<_, IntelSlptCodec>(&mut memory, root.as_u64(), iova)
}

/// Intel units whose firmware scope covers `bdf`.
#[cfg(feature = "iommu-program")]
fn matching_units(manager: &IommuManager, bdf: Bdf) -> ([usize; super::MAX_IOMMU_UNITS], usize) {
    let mut indices = [0usize; super::MAX_IOMMU_UNITS];
    let mut count = 0usize;
    for (index, unit) in manager.units.iter().enumerate() {
        if unit.backend != IommuBackendKind::IntelVtd {
            continue;
        }
        if unit.covers(bdf) != super::IommuCoverage::Known {
            continue;
        }
        indices[count] = index;
        count += 1;
    }
    (indices, count)
}

#[cfg(feature = "iommu-program")]
fn write_context_entry(
    root: PhysAddr,
    context: PhysAddr,
    bdf: Bdf,
    did: u16,
    second_level_root: PhysAddr,
) -> Result<(), IommuError> {
    if !root.is_aligned() || !context.is_aligned() || !second_level_root.is_aligned() {
        return Err(IommuError::ProgramGuardFailed);
    }
    unsafe {
        // Root Table Entry (16 B): lower qword bit0 Present + CTP bits [51:12].
        let root_entries = (root.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        let re_index = (bdf.bus as usize) * 2;
        let re_low = core::ptr::read_volatile(root_entries.add(re_index));
        if re_low & 1 == 0 || (re_low & !0xF_u64) != (context.as_u64() & !0xF_u64) {
            core::ptr::write_volatile(root_entries.add(re_index + 1), 0);
            core::ptr::write_volatile(root_entries.add(re_index), context.as_u64() | 1);
        }

        // Context Table Entry (16 B), legacy mode: qword 0 contains
        // SLPTPTR + P; qword 1 contains DID[23:8] and AW[2:0].
        let ce_base = (context.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        let ce_offset = ((bdf.device as usize) << 3 | bdf.function as usize) * 2;
        let ce_low: u64 = second_level_root.as_u64() | 1;
        // Legacy context AW encoding is level-minus-2: AW=2 selects the
        // four-level/48-bit SLPT.
        let ce_high: u64 = ((did as u64) << 8) | 2;
        crate::serial_println!(
            "[IOMMU][VT-d] context programmed bdf={} did={} slpt={:#x} ce@{:#x}",
            bdf,
            did,
            second_level_root.as_u64(),
            context.as_u64() + ((ce_offset * 8) as u64)
        );
        core::ptr::write_volatile(ce_base.add(ce_offset + 1), ce_high);
        core::ptr::write_volatile(ce_base.add(ce_offset), ce_low);
    }
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
    Ok(())
}

#[cfg(feature = "iommu-program")]
fn zero_context_entry(context: PhysAddr, bdf: Bdf) -> Result<(), IommuError> {
    if !context.is_aligned() {
        return Err(IommuError::ProgramGuardFailed);
    }
    unsafe {
        let ce_base = (context.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        let ce_offset = ((bdf.device as usize) << 3 | bdf.function as usize) * 2;
        core::ptr::write_volatile(ce_base.add(ce_offset + 1), 0);
        core::ptr::write_volatile(ce_base.add(ce_offset), 0);
    }
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
    Ok(())
}

#[cfg(feature = "iommu-program")]
fn program_context_on_unit(
    manager: &mut IommuManager,
    unit_index: usize,
    bdf: Bdf,
    did: u16,
    second_level_root: PhysAddr,
) -> Result<(), IommuError> {
    let (root, context, register_base, enabled) = {
        let unit = manager
            .units
            .get(unit_index)
            .ok_or(IommuError::ProgramGuardFailed)?;
        (
            unit.tables
                .intel_root
                .ok_or(IommuError::ProgramGuardFailed)?,
            unit.tables
                .intel_context
                .ok_or(IommuError::ProgramGuardFailed)?,
            unit.register_base,
            unit.translation_enabled,
        )
    };
    if !enabled {
        // Attaching a device must never be the operation that turns
        // translation on. That is the boot profile's explicit decision.
        return Err(IommuError::UnsafeToEnable);
    }
    write_context_entry(root, context, bdf, did, second_level_root)?;

    let regs = VtdRegs::map(register_base)?;
    validate_enable_guards(root, context)?;
    let gsts = regs.read32(VT_D_GSTS_REG);
    let active_root = regs.read64(VT_D_RTADDR_REG) & SLPT_ADDR_MASK;
    if gsts & GSTS_TES == 0 || active_root != root.as_u64() {
        return Err(IommuError::ProgramGuardFailed);
    }
    regs.write32(VT_D_GCMD_REG, GCMD_SRTP | GCMD_TE);
    poll_status32(&regs, VT_D_GSTS_REG, GSTS_RTPS, GSTS_RTPS)?;
    context_global_invalidate(&regs)?;
    let ecap = regs.read64(VT_D_ECAP_REG);
    iotlb_global_invalidate(&regs, ecap)?;
    clear_faults(&regs);
    Ok(())
}

/// Program a Root Entry (bus) -> Context Entry (device/function) pair routing
/// `bdf` DMA requests through the authorized domain's second-level root on
/// **every** Intel unit that covers the device. Returns the programmed unit
/// bitmask. If a later unit fails, previously programmed contexts are cleared
/// and flushed before the error is returned.
#[cfg(feature = "iommu-program")]
pub fn program_device_context(
    manager: &mut IommuManager,
    domain: DmaDomainHandle,
    bdf: Bdf,
    second_level_root: PhysAddr,
) -> Result<u16, IommuError> {
    let (indices, count) = matching_units(manager, bdf);
    if count == 0 {
        return Err(IommuError::UnsupportedIommu);
    }
    let did = domain.id().0;
    let mut programmed = 0u16;
    for position in 0..count {
        let unit_index = indices[position];
        match program_context_on_unit(manager, unit_index, bdf, did, second_level_root) {
            Ok(()) => programmed |= 1 << unit_index,
            Err(error) => {
                for previous in 0..position {
                    let previous_index = indices[previous];
                    if let Some(unit) = manager.units.get(previous_index) {
                        if let Some(context) = unit.tables.intel_context {
                            let _ = zero_context_entry(context, bdf);
                            let _ = flush_unit(manager, previous_index);
                        }
                    }
                }
                return Err(error);
            }
        }
    }
    Ok(programmed)
}

/// Block this device's context on every covering Intel unit and flush the
/// context/IOTLB caches. Used for quiesce-before-release and rollback.
#[cfg(feature = "iommu-program")]
pub fn clear_device_context(manager: &mut IommuManager, bdf: Bdf) -> Result<(), IommuError> {
    let (indices, count) = matching_units(manager, bdf);
    let mut first_error = None;
    for position in 0..count {
        let unit_index = indices[position];
        let context = manager
            .units
            .get(unit_index)
            .and_then(|unit| unit.tables.intel_context);
        let zeroed = context.map(|context| zero_context_entry(context, bdf));
        if let Some(Err(error)) = zeroed {
            if first_error.is_none() {
                first_error = Some(error);
            }
            continue;
        }
        if let Err(error) = flush_unit(manager, unit_index) {
            if first_error.is_none() {
                first_error = Some(error);
            }
        }
    }
    match first_error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// Read-only snapshot of the VT-d fault status registers (FSTS + FRCD) for
/// the fault-path proof. No MMIO writes.
#[cfg(feature = "iommu-program")]
pub fn read_fault_regs(base: u64) -> Result<(u32, u64, u64), IommuError> {
    let regs = VtdRegs::map(base)?;
    Ok((
        regs.read32(VT_D_FSTS_REG),
        regs.read64(VT_D_FRCD_LOW_REG),
        regs.read64(VT_D_FRCD_HIGH_REG),
    ))
}

/// Invalidate context-cache and IOTLB on one Intel unit. Success means both
/// completion conditions were observed (`CCMD.ICC` and `IVA/IVT` cleared).
/// A unit with translation disabled has no cache to invalidate.
#[cfg(feature = "iommu-program")]
pub fn flush_unit(manager: &mut IommuManager, unit_index: usize) -> Result<(), IommuError> {
    let (backend, enabled, register_base) = {
        let unit = manager
            .units
            .get(unit_index)
            .ok_or(IommuError::ProgramGuardFailed)?;
        (unit.backend, unit.translation_enabled, unit.register_base)
    };
    if backend != IommuBackendKind::IntelVtd {
        return Err(IommuError::ProgramGuardFailed);
    }
    if !enabled {
        return Ok(());
    }
    let regs = VtdRegs::map(register_base)?;
    let ecap = regs.read64(VT_D_ECAP_REG);
    context_global_invalidate(&regs)?;
    iotlb_global_invalidate(&regs, ecap)?;
    Ok(())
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
}

#[cfg(feature = "iommu-program")]
impl VtdRegs {
    fn map(base: u64) -> Result<Self, IommuError> {
        debug_assert!(
            base & (PAGE_SIZE - 1) == 0,
            "VT-d register base must be 4 KiB aligned"
        );
        let page_phys = base & !(PAGE_SIZE - 1);
        let virt = page_phys
            .checked_add(DIRECT_MAP_OFFSET)
            .ok_or(IommuError::AddressOverflow)?;
        let flags = PageFlags::PRESENT
            | PageFlags::WRITABLE
            | PageFlags::NO_CACHE
            | PageFlags::WRITE_THROUGH
            | PageFlags::NO_EXECUTE;
        VMM.lock()
            .map_page_no_flush(VirtAddr::new(virt), PhysAddr::new(page_phys), flags)
            .map_err(|_| IommuError::OutOfMemory)?;
        Ok(Self { base })
    }

    fn ptr<T>(&self, offset: u64) -> *mut T {
        debug_assert!(
            self.base & (PAGE_SIZE - 1) == 0,
            "VT-d register base must be 4 KiB aligned"
        );
        (self.base + offset + DIRECT_MAP_OFFSET) as *mut T
    }

    fn read32(&self, offset: u64) -> u32 {
        unsafe { core::ptr::read_volatile(self.ptr(offset) as *const u32) }
    }

    fn write32(&self, offset: u64, value: u32) {
        unsafe { core::ptr::write_volatile(self.ptr(offset), value) }
    }

    fn read64(&self, offset: u64) -> u64 {
        unsafe { core::ptr::read_volatile(self.ptr(offset) as *const u64) }
    }

    fn write64(&self, offset: u64, value: u64) {
        unsafe { core::ptr::write_volatile(self.ptr(offset), value) }
    }
}
