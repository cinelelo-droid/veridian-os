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
/// IIRG = domain-selective (0b10): drops only IOTLB entries tagged with
/// the DID field [47:32] — the verb-68 scoped form (F-19).
#[cfg(feature = "iommu-program")]
const IOTLB_DOMAIN: u64 = 2 << 60;
/// Drain-read/write request bits, required when ECAP DRD (bit 55) /
/// DWD (bit 54) report the hardware needs them for DSI/PSI flushes.
#[cfg(feature = "iommu-program")]
const IOTLB_DR: u64 = 1 << 49;
#[cfg(feature = "iommu-program")]
const IOTLB_DW: u64 = 1 << 48;
/// ECAP DRD/DWD: hardware demands DMA read/write draining on
/// domain-selective invalidations.
#[cfg(feature = "iommu-program")]
const ECAP_DRD: u64 = 1 << 55;
#[cfg(feature = "iommu-program")]
const ECAP_DWD: u64 = 1 << 54;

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

/// Domain-selective IOTLB invalidate (verb 68): IIRG=0b10 + DID[47:32]
/// drops every IOTLB entry tagged with `did` on this unit — never the
/// unrelated domains a global invalidate also evicts. DR/DW are set
/// exactly when ECAP DRD/DWD says the hardware requires the drain for
/// DSI (a silicon-only concern; QEMU clears IVT regardless).
#[cfg(feature = "iommu-program")]
fn iotlb_domain_invalidate(regs: &VtdRegs, ecap: u64, did: u16) -> Result<(), IommuError> {
    let offset = (((ecap >> 8) & 0x3ff) * 16) as u64;
    if offset == 0 {
        return Err(IommuError::UnsafeToEnable);
    }
    let iotlb_reg = offset + 8;
    let mut value = IOTLB_IVT | IOTLB_DOMAIN | ((did as u64) << 32);
    if ecap & ECAP_DRD != 0 {
        value |= IOTLB_DR;
    }
    if ecap & ECAP_DWD != 0 {
        value |= IOTLB_DW;
    }
    regs.write64(iotlb_reg, value);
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
const SLPT_PRESENT: u64 = 1 << 0;
#[cfg(feature = "iommu-program")]
const SLPT_RW: u64 = 1 << 1;
#[cfg(feature = "iommu-program")]
const SLPT_48BIT_MASK: u64 = 0x0000_FFFF_FFFF_FFFF;
#[cfg(feature = "iommu-program")]
const SLPT_ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;

/// Walk (and allocate) the second-level table rooted at `root` down to the
/// leaf PTE for `iova`. Fail-closed on address overflow or allocation failure.
/// (Inside the sealed `iommu-program` exception surface.)
#[cfg(feature = "iommu-program")]
unsafe fn slpt_leaf(
    manager: &mut IommuManager,
    root: PhysAddr,
    iova: u64,
) -> Result<*mut u64, IommuError> {
    if iova > SLPT_48BIT_MASK {
        return Err(IommuError::AddressOverflow);
    }
    let mut table = root.as_u64() + DIRECT_MAP_OFFSET;
    for level in (1..=3usize).rev() {
        let shift = 12 + 9 * level;
        let index = ((iova >> shift) & 0x1FF) as usize;
        let entry_ptr = (table as *mut u64).add(index);
        let entry = core::ptr::read_volatile(entry_ptr);
        if entry & SLPT_PRESENT == 0 {
            let next = manager.allocate_table_page(IommuTableKind::IntelSecondLevelRoot)?;
            core::ptr::write_volatile(entry_ptr, next.as_u64() | SLPT_PRESENT | SLPT_RW);
            table = next.as_u64() + DIRECT_MAP_OFFSET;
        } else {
            table = (entry & SLPT_ADDR_MASK) + DIRECT_MAP_OFFSET;
        }
    }
    let index = ((iova >> 12) & 0x1FF) as usize;
    Ok((table as *mut u64).add(index))
}

/// Program one 4 KiB second-level mapping (leaf PTE).
#[cfg(feature = "iommu-program")]
fn map_domain_page(
    manager: &mut IommuManager,
    root: PhysAddr,
    iova: Iova,
    hpa: Hpa,
    perms: DmaPerms,
) -> Result<(), IommuError> {
    let leaf = unsafe { slpt_leaf(manager, root, iova.0)? };
    let mut flags = SLPT_PRESENT;
    if perms.write {
        flags |= SLPT_RW;
    }
    unsafe { core::ptr::write_volatile(leaf, hpa.0 | flags) };
    #[cfg(feature = "storage-d1")]
    crate::serial_println!(
        "[D1] VT-d leaf iova={:#x} hpa={:#x} pte={:#x}",
        iova.0,
        hpa.0,
        hpa.0 | flags
    );
    Ok(())
}

/// Map a page-aligned IOVA range into the domain's second-level tables.
/// The caller (IommuManager::map_iova) has already validated alignment +
/// overflow; `len` is a non-zero multiple of the page size.
#[cfg(feature = "iommu-program")]
pub fn map_domain_range(
    manager: &mut IommuManager,
    root: PhysAddr,
    iova: Iova,
    hpa: Hpa,
    len: u64,
    perms: DmaPerms,
) -> Result<(), IommuError> {
    let pages = len / PAGE_SIZE;
    for page in 0..pages {
        map_domain_page(
            manager,
            root,
            Iova(iova.0 + page * PAGE_SIZE),
            Hpa(hpa.0 + page * PAGE_SIZE),
            perms,
        )?;
    }
    Ok(())
}

/// Unmap a page-aligned IOVA range (clear leaf PTEs).
#[cfg(feature = "iommu-program")]
pub fn unmap_domain_range(
    manager: &mut IommuManager,
    root: PhysAddr,
    iova: Iova,
    len: u64,
) -> Result<(), IommuError> {
    let pages = len / PAGE_SIZE;
    for page in 0..pages {
        let leaf = unsafe { slpt_leaf(manager, root, iova.0 + page * PAGE_SIZE)? };
        unsafe { core::ptr::write_volatile(leaf, 0) };
    }
    Ok(())
}

/// Read-only walk of the second-level table: return the leaf PTE value for
/// `iova`, or 0 when any level is not present. No allocation, no MMIO writes.
/// Used by the boot-time self-test to verify map/unmap read-back.
#[cfg(feature = "iommu-program")]
pub fn read_leaf_pte(root: PhysAddr, iova: u64) -> Result<u64, IommuError> {
    if iova > SLPT_48BIT_MASK {
        return Err(IommuError::AddressOverflow);
    }
    let mut table = root.as_u64() + DIRECT_MAP_OFFSET;
    for level in (1..=3usize).rev() {
        let shift = 12 + 9 * level;
        let index = ((iova >> shift) & 0x1FF) as usize;
        let entry = unsafe { core::ptr::read_volatile((table as *const u64).add(index)) };
        if entry & SLPT_PRESENT == 0 {
            return Ok(0);
        }
        table = (entry & SLPT_ADDR_MASK) + DIRECT_MAP_OFFSET;
    }
    let index = ((iova >> 12) & 0x1FF) as usize;
    Ok(unsafe { core::ptr::read_volatile((table as *const u64).add(index)) })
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
    let unit_index = {
        let mut found = None;
        for (index, unit) in manager.units.iter().enumerate() {
            if unit.backend != IommuBackendKind::IntelVtd {
                continue;
            }
            if unit.segment != bdf.segment && !unit.include_all {
                continue;
            }
            found = Some(index);
            break;
        }
        found.ok_or(IommuError::UnsupportedIommu)?
    };
    let (root, context) = {
        let unit = &manager.units[unit_index];
        (
            unit.tables
                .intel_root
                .ok_or(IommuError::ProgramGuardFailed)?,
            unit.tables
                .intel_context
                .ok_or(IommuError::ProgramGuardFailed)?,
        )
    };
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
        // SLPTPTR + P; qword 1 contains DID[23:8] and AW[2:0].  The prior
        // implementation reversed these qwords, which QEMU correctly treated
        // as an invalid/unmapped context and prevented device DMA completion.
        let ce_base = (context.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        let ce_offset = ((bdf.device as usize) << 3 | bdf.function as usize) * 2;
        let did = domain_id.0 as u64;
        let ce_low: u64 = second_level_root.as_u64() | 1;
        // Legacy context AW encoding is level-minus-2: AW=2 selects the
        // four-level/48-bit SLPT (the QEMU VT-d model decodes level as
        // 2 + AW). AW=4 is invalid context programming, despite the
        // capability's SAGAW bit numbering also containing a value 4.
        let ce_high: u64 = (did << 8) | 2;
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

    let regs = VtdRegs::map(manager.units[unit_index].register_base)?;
    validate_enable_guards(root, context)?;
    let gsts = regs.read32(VT_D_GSTS_REG);
    let active_root = regs.read64(VT_D_RTADDR_REG) & SLPT_ADDR_MASK;
    if gsts & GSTS_TES != 0 && active_root != root.as_u64() {
        return Err(IommuError::ProgramGuardFailed);
    }
    if active_root != root.as_u64() {
        regs.write64(VT_D_RTADDR_REG, root.as_u64());
        core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
    }
    let srtp_command = if gsts & GSTS_TES != 0 {
        GCMD_SRTP | GCMD_TE
    } else {
        GCMD_SRTP
    };
    regs.write32(VT_D_GCMD_REG, srtp_command);
    poll_status32(&regs, VT_D_GSTS_REG, GSTS_RTPS, GSTS_RTPS)?;
    context_global_invalidate(&regs)?;
    let ecap = regs.read64(VT_D_ECAP_REG);
    iotlb_global_invalidate(&regs, ecap)?;
    clear_faults(&regs);
    if gsts & GSTS_TES == 0 {
        regs.write32(VT_D_GCMD_REG, GCMD_SRTP | GCMD_TE);
        poll_status32(&regs, VT_D_GSTS_REG, GSTS_TES, GSTS_TES)?;
    }
    // TE is live on this unit — either it was already on (the confirm-te
    // blocked-domain path) or the poll above just confirmed GSTS.TES.
    // Record it on the unit so every bookkeeping consumer sees the real
    // hardware state: the post-attach PHASE3 self-test gate, the detach
    // flush scope (deprogram_device_context skips its invalidations on a
    // TE-disabled unit only because nothing could be cached), and the
    // domain-scoped IOTLB invalidate (flush_domain_id). Without this the
    // attach path left the flag false while hardware translated — a
    // stale "untranslated" verdict and wrongly-skipped invalidations.
    if !manager.units[unit_index].translation_enabled {
        manager.units[unit_index].translation_enabled = true;
        crate::serial_println!(
            "[IOMMU][VT-d] translation enabled unit={} (device attach)",
            unit_index
        );
    }
    Ok(())
}

/// Re-point ONE device back to a blocked context (F-16 detach half of the
/// R0.6 attach/detach pair), on the already-located `unit_index`:
///   1. RAM: clear the device's Context Table Entry (low=qword SLPTPTR|P,
///      high=DID|AW — both zeroed ⇒ P=0). A non-present context makes the
///      VT-d engine fault the device's DMA rather than translate it
///      through the detached domain's second-level tables.
///   2. If the unit never enabled translation (GSTS.TES=0), no
///      context/IOTLB entries could ever have been cached — the RAM write
///      is the complete re-point and the invalidation registers were never
///      armed. Return Ok here.
///   3. TE-enabled: context-cache global invalidate + IOTLB global
///      invalidate with bounded polls (the same evidence chain
///      `program_device_context` produces for attach).
///
/// Aliasing note: the Phase-3 model programs ONE context page per unit and
/// points every bus's root entry at it, so the (dev,fn) slot is shared
/// across buses. Clearing it therefore blocks that dev/fn on every bus of
/// the segment — an over-block (fail-closed direction); per-bus context
/// tables are a documented gap for a later phase. q35's relevant devices
/// all sit on bus 0, where the slot is exact.
#[cfg(feature = "iommu-program")]
#[allow(dead_code)] // reached via iommu::detach_repoint_device, whose caller is cfg(test)-gated until A-18-c
pub fn deprogram_device_context(
    manager: &mut IommuManager,
    unit_index: usize,
    bdf: Bdf,
) -> Result<(), IommuError> {
    // The single context page is indexed by (dev<<3|fn): an out-of-PCI-
    // range field would index past the 4 KiB page — refuse fail-closed
    // instead of corrupting an adjacent table block. (PciBdf::new
    // already bounds these; the guard keeps the invariant at the write
    // site regardless of how `bdf` was built.)
    if bdf.device > 31 || bdf.function > 7 {
        return Err(IommuError::ProgramGuardFailed);
    }
    let (context, register_base, translation_enabled) = {
        let unit = manager
            .units
            .get(unit_index)
            .ok_or(IommuError::ProgramGuardFailed)?;
        (
            unit.tables
                .intel_context
                .ok_or(IommuError::ProgramGuardFailed)?,
            unit.register_base,
            unit.translation_enabled,
        )
    };
    if !context.is_aligned() {
        return Err(IommuError::ProgramGuardFailed);
    }

    unsafe {
        // Context Table Entry (16 B) at index (dev<<3|fn): clear both
        // qwords so P=0 — the device is blocked. Ordering: upper qword
        // first so a concurrent walk can never observe a half-cleared
        // entry whose low qword still claims Present.
        let ce_base = (context.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        let ce_offset = (((bdf.device as usize) << 3) | bdf.function as usize) * 2;
        crate::serial_println!(
            "[IOMMU][VT-d] detach re-point bdf={} ce@{:#x} state=Blocked",
            bdf,
            context.as_u64() + ((ce_offset * 8) as u64)
        );
        core::ptr::write_volatile(ce_base.add(ce_offset + 1), 0);
        core::ptr::write_volatile(ce_base.add(ce_offset), 0);
    }
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);

    if !translation_enabled {
        crate::serial_println!(
            "[IOMMU][VT-d] detach flush skipped unit={} (translation disabled — no cached context/IOTLB state)",
            unit_index
        );
        return Ok(());
    }

    let regs = VtdRegs::map(register_base)?;
    context_global_invalidate(&regs)?;
    let ecap = regs.read64(VT_D_ECAP_REG);
    iotlb_global_invalidate(&regs, ecap)?;
    crate::serial_println!(
        "[IOMMU][VT-d] detach flush complete unit={}",
        unit_index
    );
    Ok(())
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

/// Flush the IOTLB + context cache across every Intel unit (global
/// invalidation is the fail-closed safe choice until per-domain ids are wired).
#[cfg(feature = "iommu-program")]
pub fn flush_domain(manager: &IommuManager) -> Result<(), IommuError> {
    for unit in manager.units.iter() {
        if unit.backend != IommuBackendKind::IntelVtd {
            continue;
        }
        let regs = VtdRegs::map(unit.register_base)?;
        let ecap = regs.read64(VT_D_ECAP_REG);
        context_global_invalidate(&regs)?;
        iotlb_global_invalidate(&regs, ecap)?;
    }
    Ok(())
}

/// Verb 68 Intel arm (F-19): domain-selective IOTLB invalidate on every
/// Intel unit that has translation enabled. A TE-disabled unit holds no
/// cached translations (same skip doctrine as `deprogram_device_context`
/// — exact, not a shortcut) and its IOTLB register file was never armed.
/// Returns `true` when at least one unit was actually invalidated.
#[cfg(feature = "iommu-program")]
pub fn flush_domain_id(manager: &IommuManager, did: u16) -> Result<bool, IommuError> {
    let mut flushed = false;
    for unit in manager.units.iter() {
        if unit.backend != IommuBackendKind::IntelVtd || !unit.translation_enabled {
            continue;
        }
        let regs = VtdRegs::map(unit.register_base)?;
        let ecap = regs.read64(VT_D_ECAP_REG);
        iotlb_domain_invalidate(&regs, ecap, did)?;
        crate::serial_println!(
            "[IOMMU][VT-d] domain-scoped invalidate did={} unit base={:#x}",
            did,
            unit.register_base
        );
        flushed = true;
    }
    Ok(flushed)
}

/// Verb 69 Intel arm: drain the unit's recorded fault surface — read
/// every pending FRCD pair, log it (FSTS + reason + source id), and
/// write-clear it (FRCD.F is write-1-clear; FSTS fault bits are W1C).
/// Bounded at `DRAIN_LIMIT` records: a fault surface that never empties
/// fails closed as `HardwareTimeout`. Returns `(drained, matched)` —
/// `matched` counts records whose source id equals `match_sid` (the
/// quiescing device's requester id); the drain consumes ALL pending
/// records regardless, because an abandoned record is stale evidence a
/// later owner could misread as its own.
#[cfg(feature = "iommu-program")]
pub fn drain_fault_records(
    register_base: u64,
    unit: usize,
    match_sid: Option<u16>,
) -> Result<(u32, u32), IommuError> {
    const DRAIN_LIMIT: u32 = 16;
    let regs = VtdRegs::map(register_base)?;
    let mut drained = 0u32;
    let mut matched = 0u32;
    loop {
        let fsts = regs.read32(VT_D_FSTS_REG);
        let frcd_low = regs.read64(VT_D_FRCD_LOW_REG);
        let frcd_high = regs.read64(VT_D_FRCD_HIGH_REG);
        // FRCD.F (hi bit 63) marks a pending recorded fault; FSTS.PPF
        // (bit 1) reports at least one pending primary fault.
        let pending = (frcd_high >> 63) != 0 || (fsts & 0x2) != 0;
        if !pending {
            return Ok((drained, matched));
        }
        if drained >= DRAIN_LIMIT {
            return Err(IommuError::HardwareTimeout);
        }
        let source_id = (frcd_high & 0xffff) as u16;
        super::fault::log_intel_fault_status(unit, fsts, frcd_low, frcd_high);
        if match_sid == Some(source_id) {
            matched += 1;
        }
        // Write-1-clear the record's F bit, then the accumulated FSTS
        // fault bits — both are W1C surfaces on the QEMU model.
        regs.write64(VT_D_FRCD_HIGH_REG, frcd_high);
        if fsts != 0 {
            regs.write32(VT_D_FSTS_REG, fsts);
        }
        drained += 1;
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
        Ok(Self { base: page_phys })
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
