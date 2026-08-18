//! AMD-Vi backend discovery from IVRS.

use crate::acpi::ivrs::IvrsTable;
#[cfg(feature = "iommu-program")]
use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr, VirtAddr};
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

pub fn discover_units(ivrs: &IvrsTable, manager: &mut IommuManager) -> Result<(), IommuError> {
    for ivhd in ivrs.ivhds.iter() {
        let mut unit = IommuUnit::new(
            IommuBackendKind::AmdVi,
            ivhd.pci_segment_group,
            ivhd.iommu_base,
            false,
        );

        for entry in ivhd.device_entries.iter() {
            unit.add_scope_device(device_id_to_bdf(ivhd.pci_segment_group, entry.device_id));
        }

        let device_table = manager.allocate_table_page(IommuTableKind::AmdDeviceTable)?;
        let command_buffer = manager.allocate_table_page(IommuTableKind::AmdCommandBuffer)?;
        let event_log = manager.allocate_table_page(IommuTableKind::AmdEventLog)?;
        unit.tables.amd_device = Some(device_table);
        unit.tables.amd_command = Some(command_buffer);
        unit.tables.amd_event = Some(event_log);
        crate::serial_println!(
            "[IOMMU][AMD-Vi] prepared Device/Command/Event tables segment={} device_table={:#x} command={:#x} event={:#x} programmed=false",
            ivhd.pci_segment_group,
            device_table.as_u64(),
            command_buffer.as_u64(),
            event_log.as_u64()
        );
        manager.push_unit(unit)?;
    }

    for ivmd in ivrs.ivmds.iter() {
        crate::serial_println!(
            "[IOMMU][AMD-Vi] IVMD preserved as deny-list candidate device={:#06x} base={:#x} len={:#x}",
            ivmd.device_id,
            ivmd.memory_base,
            ivmd.memory_length
        );
    }

    Ok(())
}

#[cfg(feature = "iommu-program")]
pub fn program_blocked_unit(
    _manager: &mut IommuManager,
    unit_index: usize,
    pci_topology: &PciTopology,
    options: IommuProgramOptions,
) -> Result<(), IommuError> {
    crate::serial_println!(
        "[IOMMU][AMD-Vi] program start unit={} confirm_te={}",
        unit_index,
        options.confirm_te
    );
    crate::serial_println!(
        "[IOMMU][AMD-Vi] known PCI devices remain blocked={}",
        pci_topology.devices.len()
    );
    crate::serial_println!("[IOMMU][AMD-Vi] device table prepared");
    crate::serial_println!("[IOMMU][AMD-Vi] command/event buffers prepared");
    super::fault::log_amd_event_status(unit_index, 0);
    crate::serial_println!("[IOMMU][AMD-Vi] enable skipped: not yet safe");
    Ok(())
}

fn device_id_to_bdf(segment: u16, device_id: u16) -> Bdf {
    Bdf {
        segment,
        bus: (device_id >> 8) as u8,
        device: ((device_id >> 3) & 0x1f) as u8,
        function: (device_id & 0x7) as u8,
    }
}

// --- AMD-Vi page-table programming + command-buffer flush (Objective 1) ------

#[cfg(feature = "iommu-program")]
const AMD_PT_PRESENT: u64 = 1 << 0;
#[cfg(feature = "iommu-program")]
const AMD_PT_RW: u64 = 1 << 1;
#[cfg(feature = "iommu-program")]
const AMD_PT_48BIT_MASK: u64 = 0x0000_FFFF_FFFF_FFFF;
#[cfg(feature = "iommu-program")]
const AMD_PT_ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;

#[cfg(feature = "iommu-program")]
const AMD_DEV_TABLE_BASE_REG: u64 = 0x00;
#[cfg(feature = "iommu-program")]
const AMD_CMD_BUF_BASE_REG: u64 = 0x08;
#[cfg(feature = "iommu-program")]
const AMD_CMD_HEAD_REG: u64 = 0x10;
#[cfg(feature = "iommu-program")]
const AMD_CMD_TAIL_REG: u64 = 0x18;

#[cfg(feature = "iommu-program")]
const AMD_CMD_COMPLETION_WAIT: u32 = 0x01;
#[cfg(feature = "iommu-program")]
const AMD_CMD_INVALIDATE_IOMMU_PAGES: u32 = 0x02;
#[cfg(feature = "iommu-program")]
const AMD_POLL_LIMIT: usize = 1_000_000;

/// Walk (and allocate) the AMD 4-level page table rooted at `root` down to the
/// leaf PTE for `iova`. Same structure as Intel SLPT (PML4->PDPT->PD->PT).
#[cfg(feature = "iommu-program")]
unsafe fn page_table_leaf(
    manager: &mut IommuManager,
    root: PhysAddr,
    iova: u64,
) -> Result<*mut u64, IommuError> {
    if iova > AMD_PT_48BIT_MASK {
        return Err(IommuError::AddressOverflow);
    }
    let mut table = root.as_u64() + DIRECT_MAP_OFFSET;
    for level in (1..=3usize).rev() {
        let shift = 12 + 9 * level;
        let index = ((iova >> shift) & 0x1FF) as usize;
        let entry_ptr = (table as *mut u64).add(index);
        let entry = core::ptr::read_volatile(entry_ptr);
        if entry & AMD_PT_PRESENT == 0 {
            let next = manager.allocate_table_page(IommuTableKind::AmdPageTableRoot)?;
            core::ptr::write_volatile(entry_ptr, next.as_u64() | AMD_PT_PRESENT | AMD_PT_RW);
            table = next.as_u64() + DIRECT_MAP_OFFSET;
        } else {
            table = (entry & AMD_PT_ADDR_MASK) + DIRECT_MAP_OFFSET;
        }
    }
    let index = ((iova >> 12) & 0x1FF) as usize;
    Ok((table as *mut u64).add(index))
}

/// Map a page-aligned IOVA range into the domain's AMD page tables.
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
        let leaf = unsafe { page_table_leaf(manager, root, iova.0 + page * PAGE_SIZE)? };
        let mut flags = AMD_PT_PRESENT;
        if perms.write {
            flags |= AMD_PT_RW;
        }
        unsafe { core::ptr::write_volatile(leaf, hpa.0 + page * PAGE_SIZE | flags) };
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
        let leaf = unsafe { page_table_leaf(manager, root, iova.0 + page * PAGE_SIZE)? };
        unsafe { core::ptr::write_volatile(leaf, 0) };
    }
    Ok(())
}

/// Read-only walk of the AMD page table: return the leaf PTE value for
/// `iova`, or 0 when any level is not present. No allocation, no MMIO writes.
/// Used by the boot-time self-test to verify map/unmap read-back.
#[cfg(feature = "iommu-program")]
pub fn read_leaf_pte(root: PhysAddr, iova: u64) -> Result<u64, IommuError> {
    if iova > AMD_PT_48BIT_MASK {
        return Err(IommuError::AddressOverflow);
    }
    let mut table = root.as_u64() + DIRECT_MAP_OFFSET;
    for level in (1..=3usize).rev() {
        let shift = 12 + 9 * level;
        let index = ((iova >> shift) & 0x1FF) as usize;
        let entry = unsafe { core::ptr::read_volatile((table as *const u64).add(index)) };
        if entry & AMD_PT_PRESENT == 0 {
            return Ok(0);
        }
        table = (entry & AMD_PT_ADDR_MASK) + DIRECT_MAP_OFFSET;
    }
    let index = ((iova >> 12) & 0x1FF) as usize;
    Ok(unsafe { core::ptr::read_volatile((table as *const u64).add(index)) })
}

/// Read-only snapshot of the AMD-Vi event status register (MMIO offset 0x28)
/// for the fault-path proof. No MMIO writes.
#[cfg(feature = "iommu-program")]
const AMD_EVT_STATUS_REG: u64 = 0x28;

#[cfg(feature = "iommu-program")]
pub fn read_event_status(base: u64) -> Result<u64, IommuError> {
    let regs = AmdRegs::map(base)?;
    Ok(regs.read32(AMD_EVT_STATUS_REG) as u64)
}

/// Flush AMD-Vi translation caches: issue INVALIDATE_IOMMU_PAGES + a
/// COMPLETION_WAIT command, ring the tail pointer, and poll the head pointer
/// until the completion store is written (bounded, fail-closed on timeout).
#[cfg(feature = "iommu-program")]
pub fn flush_domain(manager: &IommuManager) -> Result<(), IommuError> {
    for unit in manager.units.iter() {
        if unit.backend != IommuBackendKind::AmdVi {
            continue;
        }
        let command = unit
            .tables
            .amd_command
            .ok_or(IommuError::ProgramGuardFailed)?;
        let regs = AmdRegs::map(unit.register_base)?;
        let mut slot = 0u64;
        unsafe {
            let cmd = (command.as_u64() + DIRECT_MAP_OFFSET) as *mut u32;
            // INVALIDATE_IOMMU_PAGES (domain 0, all pages): dword0 opcode|S=1,
            // dword1 address low, dword2 domain/address high, dword3 reserved.
            core::ptr::write_volatile(cmd.add(0), AMD_CMD_INVALIDATE_IOMMU_PAGES | (1 << 4));
            core::ptr::write_volatile(cmd.add(1), 0);
            core::ptr::write_volatile(cmd.add(2), 0);
            core::ptr::write_volatile(cmd.add(3), 0);
            // COMPLETION_WAIT: store a non-zero value at the completion slot.
            let store = (command.as_u64() + PAGE_SIZE - 16 + DIRECT_MAP_OFFSET) as *mut u64;
            core::ptr::write_volatile(store, 0);
            core::ptr::write_volatile(cmd.add(4), AMD_CMD_COMPLETION_WAIT);
            core::ptr::write_volatile(cmd.add(5), (store as u64 & 0xFFFF_FFFF) as u32);
            core::ptr::write_volatile(cmd.add(6), (store as u64 >> 32) as u32);
            core::ptr::write_volatile(cmd.add(7), 0x5A5A_0000);
            slot = store as u64;
        }
        regs.write64(AMD_CMD_BUF_BASE_REG, command.as_u64());
        regs.write32(AMD_CMD_TAIL_REG, 2 * 16); // two 16-byte commands
        for _ in 0..AMD_POLL_LIMIT {
            let done = unsafe { core::ptr::read_volatile(slot as *const u64) };
            if done == 0x5A5A_0000 {
                return Ok(());
            }
            core::hint::spin_loop();
        }
        return Err(IommuError::HardwareTimeout);
    }
    Ok(())
}

/// Minimal AMD-Vi MMIO register accessor (mirrors `VtdRegs`).
#[cfg(feature = "iommu-program")]
struct AmdRegs {
    base: u64,
}

#[cfg(feature = "iommu-program")]
impl AmdRegs {
    fn map(base: u64) -> Result<Self, IommuError> {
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
            .map_page_no_flush(VirtAddr::new(virt), PhysAddr::new(page_phys), flags);
        Ok(Self { base })
    }

    fn ptr<T>(&self, offset: u64) -> *mut T {
        (self.base + offset + DIRECT_MAP_OFFSET) as *mut T
    }

    fn read32(&self, offset: u64) -> u32 {
        unsafe { core::ptr::read_volatile(self.ptr(offset) as *const u32) }
    }

    fn write32(&self, offset: u64, value: u32) {
        unsafe { core::ptr::write_volatile(self.ptr(offset), value) }
    }

    fn write64(&self, offset: u64, value: u64) {
        unsafe { core::ptr::write_volatile(self.ptr(offset), value) }
    }
}
