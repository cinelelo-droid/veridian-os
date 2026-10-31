//! AMD-Vi backend: IVRS discovery + (gated) device-table programming,
//! translation enable, page-table walk, and command-buffer flush.
//!
//! Register offsets, DTE/PTE/command encodings, and the enable sequence target
//! the QEMU 10.x `amd-iommu` model (`hw/i386/amd_iommu.{c,h}`). All MMIO
//! access is inside the sealed `iommu-program` exception surface; the only
//! non-gated `pub fn` is `discover_units` (read-only discovery).

use crate::acpi::ivrs::IvrsTable;
use crate::mm::address::PAGE_SIZE;
#[cfg(feature = "iommu-program")]
use crate::mm::address::{DIRECT_MAP_OFFSET, PhysAddr, VirtAddr};
#[cfg(feature = "iommu-program")]
use crate::mm::vmm::{PageFlags, VMM};
use crate::pci::device::Bdf;
#[cfg(feature = "iommu-program")]
use crate::pci::topology::PciTopology;
#[cfg(feature = "iommu-program")]
use core::sync::atomic::{Ordering, fence};

use super::amd_encoding::{
    AMD_BUF_LEN_FIELD_4K, AMD_DEV_TABLE_SIZE_FIELD_256, AMD_DTE_SIZE_BYTES, AMD_MMIO_CMD_BUF_BASE,
    AMD_MMIO_CMD_TAIL, AMD_MMIO_CONTROL, AMD_MMIO_DEV_TABLE_BASE, AMD_MMIO_EVT_LOG_BASE,
    AMD_MMIO_STATUS, AMD_STATUS_CMDBUF_RUN, AMD_STATUS_EVENT_INT, AMD_STATUS_EVT_OVF,
    encode_blocked_dte, encode_completion_wait, encode_control_enable,
    encode_invalidate_iommu_pages,
};

#[cfg(feature = "iommu-program")]
use super::IommuProgramOptions;
#[cfg(feature = "iommu-program")]
use super::domain::DmaDomainHandle;
#[cfg(feature = "iommu-program")]
use super::table::{self, AmdPtCodec, MapOutcome, TableMemory, UnmapOutcome};
#[cfg(feature = "iommu-program")]
use super::{DmaPerms, Hpa, Iova};
use super::{IommuBackendKind, IommuError, IommuManager, IommuTableKind, IommuUnit};

/// The device table covers 256 entries (2 pages) so device IDs up to 0x00FB
/// (251) — which q35 assigns to 00:1f.x — are all in-bounds. See
/// `IommuManager::allocate_table_block`.
pub const AMD_DEVICE_TABLE_ENTRIES: usize = 256;

#[cfg(feature = "iommu-program")]
const AMD_DEVICE_TABLE_QUADS: usize = AMD_DEVICE_TABLE_ENTRIES * (AMD_DTE_SIZE_BYTES / 8);

#[cfg(feature = "iommu-program")]
const AMD_POLL_LIMIT: usize = 1_000_000;

pub fn discover_units(ivrs: &IvrsTable, manager: &mut IommuManager) -> Result<(), IommuError> {
    for ivhd in ivrs.ivhds.iter() {
        if ivhd.iommu_base & (PAGE_SIZE - 1) != 0 {
            crate::serial_println!(
                "[IOMMU][AMD-Vi] IVHD iommu_base {:#x} not 4 KiB aligned; reject",
                ivhd.iommu_base
            );
            return Err(IommuError::AddressOverflow);
        }
        // QEMU emits TWO IVHD blocks for one IOMMU (type 0x10 basic + type
        // 0x11 extended) with the SAME base address. Deduplicate by
        // (segment, base): merge their device scopes into a single unit, so we
        // never program the same MMIO space twice.
        let existing = manager.units.iter().position(|unit| {
            unit.backend == IommuBackendKind::AmdVi
                && unit.segment == ivhd.pci_segment_group
                && unit.register_base == ivhd.iommu_base
        });
        if let Some(index) = existing {
            for entry in ivhd.device_entries.iter() {
                manager.units[index]
                    .add_scope_device(device_id_to_bdf(ivhd.pci_segment_group, entry.device_id));
            }
            continue;
        }

        let mut unit = IommuUnit::new(
            IommuBackendKind::AmdVi,
            ivhd.pci_segment_group,
            ivhd.iommu_base,
            false,
        );

        for entry in ivhd.device_entries.iter() {
            unit.add_scope_device(device_id_to_bdf(ivhd.pci_segment_group, entry.device_id));
        }

        // Two contiguous pages: 256 entries, covering every q35 device ID.
        let device_table = manager.allocate_table_block(IommuTableKind::AmdDeviceTable, 1)?;
        let command_buffer = manager.allocate_table_page(IommuTableKind::AmdCommandBuffer)?;
        let event_log = manager.allocate_table_page(IommuTableKind::AmdEventLog)?;
        let completion = manager.allocate_table_page(IommuTableKind::AmdCompletionStore)?;
        unit.tables.amd_device = Some(device_table);
        unit.tables.amd_command = Some(command_buffer);
        unit.tables.amd_event = Some(event_log);
        unit.tables.amd_completion = Some(completion);
        crate::serial_println!(
            "[IOMMU][AMD-Vi] prepared Device/Command/Event/Completion tables segment={} device_table={:#x} command={:#x} event={:#x} completion={:#x} programmed=false",
            ivhd.pci_segment_group,
            device_table.as_u64(),
            command_buffer.as_u64(),
            event_log.as_u64(),
            completion.as_u64()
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

/// Program the device table + enable translation for one AMD-Vi unit.
///
/// Sequence (fail-closed, matching the QEMU model):
///   1. RAM: write BLOCKED (V=1, TV=0) DTEs for every entry — no device gets a
///      translating DTE without bound authority (none is bound at boot).
///   2. If dry-run (`!confirm_te`): stop here — no MMIO writes.
///   3. MMIO: device-table base -> command-buffer base -> event-log base ->
///      Control (IommuEn | EvtLogEn | CmdBufEn) -> bounded wait for
///      command-buffer-run, then mark translation_enabled.
#[cfg(feature = "iommu-program")]
pub fn program_blocked_unit(
    manager: &mut IommuManager,
    unit_index: usize,
    pci_topology: &PciTopology,
    options: IommuProgramOptions,
) -> Result<(), IommuError> {
    let (device_table, command, event, register_base) = {
        let unit = manager
            .units
            .get(unit_index)
            .ok_or(IommuError::ProgramGuardFailed)?;
        (
            unit.tables
                .amd_device
                .ok_or(IommuError::ProgramGuardFailed)?,
            unit.tables
                .amd_command
                .ok_or(IommuError::ProgramGuardFailed)?,
            unit.tables
                .amd_event
                .ok_or(IommuError::ProgramGuardFailed)?,
            unit.register_base,
        )
    };

    crate::serial_println!(
        "[IOMMU][AMD-Vi] program start unit={} confirm_te={} known_devices={}",
        unit_index,
        options.confirm_te,
        pci_topology.devices.len()
    );

    // Step 1: fail-closed device table (RAM only).
    write_blocked_device_table(device_table)?;
    fence(Ordering::SeqCst);
    crate::serial_println!(
        "[IOMMU][AMD-Vi] device table programmed unit={} entries={} state=Blocked",
        unit_index,
        AMD_DEVICE_TABLE_ENTRIES
    );

    let regs = AmdRegs::map(register_base)?;
    let status = regs.read64(AMD_MMIO_STATUS);
    crate::serial_println!("[IOMMU][AMD-Vi] status before enable={:#018x}", status);

    if !options.confirm_te {
        crate::serial_println!("[IOMMU][AMD-Vi] dry-run complete, TE not enabled");
        return Ok(());
    }

    // Step 3: MMIO enable sequence (device table -> cmd buf -> evt log -> ctrl).
    regs.write64(
        AMD_MMIO_DEV_TABLE_BASE,
        device_table.as_u64() | AMD_DEV_TABLE_SIZE_FIELD_256,
    );
    fence(Ordering::SeqCst);
    crate::serial_println!("[IOMMU][AMD-Vi] device table base written");

    regs.write64(
        AMD_MMIO_CMD_BUF_BASE,
        command.as_u64() | (AMD_BUF_LEN_FIELD_4K << 56),
    );
    regs.write64(
        AMD_MMIO_EVT_LOG_BASE,
        event.as_u64() | (AMD_BUF_LEN_FIELD_4K << 56),
    );
    fence(Ordering::SeqCst);
    crate::serial_println!("[IOMMU][AMD-Vi] command/event buffer bases written");

    regs.write64(AMD_MMIO_CONTROL, encode_control_enable());
    fence(Ordering::SeqCst);
    crate::serial_println!("[IOMMU][AMD-Vi] translation enable requested");

    poll_status64(
        &regs,
        AMD_MMIO_STATUS,
        AMD_STATUS_CMDBUF_RUN,
        AMD_STATUS_CMDBUF_RUN,
    )?;
    manager.units[unit_index].translation_enabled = true;
    crate::serial_println!("[IOMMU][AMD-Vi] translation enabled unit={}", unit_index);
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

/// Write a BLOCKED (V=1, TV=0) DTE to every one of the 256 entries. With the
/// IOMMU enabled this faults any device DMA (fail-closed deny), never passes
/// through — unlike a zeroed table, whose V=0 would mean passthrough.
#[cfg(feature = "iommu-program")]
fn write_blocked_device_table(device_table: PhysAddr) -> Result<(), IommuError> {
    if !device_table.is_aligned() {
        return Err(IommuError::ProgramGuardFailed);
    }
    let blocked = encode_blocked_dte();
    unsafe {
        let base = (device_table.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        for quad in 0..AMD_DEVICE_TABLE_QUADS {
            core::ptr::write_volatile(base.add(quad), blocked[quad % 4]);
        }
    }
    Ok(())
}

// --- AMD-Vi page-table programming + command-buffer flush (Objective 1) ------

/// Direct-map/PMM adapter for the shared transactional table core.
#[cfg(feature = "iommu-program")]
struct AmdPtMemory<'a> {
    manager: &'a mut IommuManager,
    domain: DmaDomainHandle,
    allocated: usize,
}

#[cfg(feature = "iommu-program")]
impl TableMemory for AmdPtMemory<'_> {
    fn read_entry(&mut self, table: u64, index: usize) -> Result<u64, IommuError> {
        if index >= table::TABLE_ENTRIES {
            return Err(IommuError::ProgramGuardFailed);
        }
        let ptr = (table + DIRECT_MAP_OFFSET) as *const u64;
        Ok(unsafe { core::ptr::read_volatile(ptr.add(index)) })
    }

    fn write_entry(&mut self, table: u64, index: usize, value: u64) -> Result<(), IommuError> {
        if index >= table::TABLE_ENTRIES {
            return Err(IommuError::ProgramGuardFailed);
        }
        let ptr = (table + DIRECT_MAP_OFFSET) as *mut u64;
        unsafe { core::ptr::write_volatile(ptr.add(index), value) };
        Ok(())
    }

    fn allocate_table(&mut self) -> Result<u64, IommuError> {
        let page = self
            .manager
            .allocate_table_page_for_domain(IommuTableKind::AmdPageTableRoot, self.domain)?;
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
    let mut memory = AmdPtMemory {
        manager,
        domain,
        allocated: 0,
    };
    table::plan_range::<_, AmdPtCodec>(&mut memory, root.as_u64(), iova.0, hpa.0, len, page_size)
}

/// Map a page-aligned IOVA range into the domain's AMD page tables.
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
    let mut memory = AmdPtMemory {
        manager,
        domain,
        allocated: 0,
    };
    table::map_range::<_, AmdPtCodec>(
        &mut memory,
        root.as_u64(),
        iova.0,
        hpa.0,
        len,
        perms,
        PAGE_SIZE,
    )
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
    let mut memory = AmdPtMemory {
        manager,
        domain,
        allocated: 0,
    };
    table::unmap_range::<_, AmdPtCodec>(
        &mut memory,
        root.as_u64(),
        iova.0,
        len,
        hpa.0,
        perms,
        PAGE_SIZE,
    )
}

/// Read-only walk of the AMD page table.
#[cfg(feature = "iommu-program")]
pub fn read_domain_leaf(
    manager: &mut IommuManager,
    domain: DmaDomainHandle,
    root: PhysAddr,
    iova: u64,
) -> Result<Option<u64>, IommuError> {
    let mut memory = AmdPtMemory {
        manager,
        domain,
        allocated: 0,
    };
    table::read_leaf::<_, AmdPtCodec>(&mut memory, root.as_u64(), iova)
}

/// Read-only snapshot of the AMD-Vi STATUS register, masked to the fault/event
/// bits (event-log overflow, event interrupt, completion interrupt). No MMIO
/// writes. A non-zero value means a hardware fault/event was recorded.
#[cfg(feature = "iommu-program")]
pub fn read_event_status(base: u64) -> Result<u64, IommuError> {
    let regs = AmdRegs::map(base)?;
    Ok(regs.read64(AMD_MMIO_STATUS) & (AMD_STATUS_EVT_OVF | AMD_STATUS_EVENT_INT))
}

/// Flush AMD-Vi translation caches: issue INVALIDATE_IOMMU_PAGES + a
/// COMPLETION_WAIT command, ring the tail pointer, and poll the completion
/// store (bounded, fail-closed on timeout).
///
/// The command buffer is a RING: each flush writes the two commands at the
/// unit's current `cmd_tail` offset and advances it by 32 bytes (wrapping at
/// the 4 KiB buffer). Reusing a fixed offset would leave QEMU's head pointer
/// equal to the tail on the second flush (head==tail => no work), so the
/// completion store would never update and the poll would spuriously timeout.
/// Invalidate all translations for one AMD unit, then wait for that unit's
/// own completion store. The expected value is a monotonically increasing
/// sequence number, so a delayed duplicate from a previous command cannot be
/// mistaken for this command's completion. The command ring wraps at a command
/// boundary instead of writing across the end of the 4 KiB buffer.
#[cfg(feature = "iommu-program")]
fn flush_one_unit(manager: &mut IommuManager, unit_index: usize) -> Result<(), IommuError> {
    let (command, completion, register_base) = {
        let unit = manager
            .units
            .get(unit_index)
            .ok_or(IommuError::ProgramGuardFailed)?;
        if unit.backend != IommuBackendKind::AmdVi {
            return Err(IommuError::ProgramGuardFailed);
        }
        if !unit.translation_enabled {
            // No enabled translation, hence no cache for this unit.
            return Ok(());
        }
        (
            unit.tables
                .amd_command
                .ok_or(IommuError::ProgramGuardFailed)?,
            unit.tables
                .amd_completion
                .ok_or(IommuError::ProgramGuardFailed)?,
            unit.register_base,
        )
    };
    let regs = AmdRegs::map(register_base)?;
    let tail = manager.units[unit_index].cmd_tail;
    let expected = manager.units[unit_index].cmd_seq;
    let next_seq = match expected.wrapping_add(1) {
        0 => 1,
        next => next,
    };

    // Completion store: a dedicated page, never aliased with the
    // hardware-written event log or the command ring.
    let store_phys = completion.as_u64();
    let store_virt = (store_phys + DIRECT_MAP_OFFSET) as *mut u64;

    let command_bytes = 2 * 16u64;
    let tail = if tail + command_bytes > PAGE_SIZE {
        0
    } else {
        tail
    };
    if tail % 16 != 0 {
        return Err(IommuError::ProgramGuardFailed);
    }

    // Write the two commands at the current ring-tail offset (16-byte
    // aligned; `tail` is a byte offset).
    let base = (command.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
    let words = unsafe { base.add((tail / 8) as usize) };
    let inv = encode_invalidate_iommu_pages(0);
    let cw = encode_completion_wait(store_phys, expected);
    unsafe {
        core::ptr::write_volatile(words.add(0), inv[0]);
        core::ptr::write_volatile(words.add(1), inv[1]);
        core::ptr::write_volatile(words.add(2), cw[0]);
        core::ptr::write_volatile(words.add(3), cw[1]);
        core::ptr::write_volatile(store_virt, 0);
    }
    // Order the command-buffer stores before the tail write that wakes the
    // hardware to consume them.
    fence(Ordering::SeqCst);

    let new_tail = (tail + command_bytes) % PAGE_SIZE;
    manager.units[unit_index].cmd_tail = new_tail;
    manager.units[unit_index].cmd_seq = next_seq;
    regs.write64(AMD_MMIO_CMD_TAIL, new_tail);

    for _ in 0..AMD_POLL_LIMIT {
        let done = unsafe { core::ptr::read_volatile(store_virt) };
        match super::amd_flush::classify_completion(done, expected) {
            super::amd_flush::CompletionPoll::Confirmed => return Ok(()),
            super::amd_flush::CompletionPoll::Invalid => {
                // A delayed/duplicate completion or foreign value is not
                // evidence of this command completing.
                return Err(IommuError::InvalidationProtocolError);
            }
            super::amd_flush::CompletionPoll::Pending => core::hint::spin_loop(),
        }
    }
    Err(IommuError::HardwareTimeout)
}

/// Public per-unit entry used by the manager's inventory dispatcher.
#[cfg(feature = "iommu-program")]
pub fn flush_unit(manager: &mut IommuManager, unit_index: usize) -> Result<(), IommuError> {
    flush_one_unit(manager, unit_index)
}

#[cfg(feature = "iommu-program")]
pub fn flush_domain(manager: &mut IommuManager) -> Result<(), IommuError> {
    let mut indices = [0usize; super::MAX_IOMMU_UNITS];
    let mut count = 0usize;
    for (index, unit) in manager.units.iter().enumerate() {
        if unit.backend == IommuBackendKind::AmdVi {
            indices[count] = index;
            count += 1;
        }
    }
    struct Ops<'a> {
        manager: &'a mut IommuManager,
    }
    impl super::amd_flush::AmdFlushOps for Ops<'_> {
        fn flush_unit(&mut self, unit_index: usize) -> Result<(), IommuError> {
            flush_one_unit(self.manager, unit_index)
        }
    }
    super::amd_flush::flush_amd_units(&indices[..count], &mut Ops { manager })
}

#[cfg(feature = "iommu-program")]
fn poll_status64(regs: &AmdRegs, offset: u64, mask: u64, expected: u64) -> Result<(), IommuError> {
    for _ in 0..AMD_POLL_LIMIT {
        if regs.read64(offset) & mask == expected {
            return Ok(());
        }
        core::hint::spin_loop();
    }
    Err(IommuError::HardwareTimeout)
}

/// Minimal AMD-Vi MMIO register accessor (mirrors `VtdRegs`).
#[cfg(feature = "iommu-program")]
struct AmdRegs {
    base: u64,
}

#[cfg(feature = "iommu-program")]
impl AmdRegs {
    fn map(base: u64) -> Result<Self, IommuError> {
        debug_assert!(
            base & (PAGE_SIZE - 1) == 0,
            "AMD-Vi register base must be 4 KiB aligned"
        );
        let page_phys = base & !(PAGE_SIZE - 1);
        let flags = PageFlags::PRESENT
            | PageFlags::WRITABLE
            | PageFlags::NO_CACHE
            | PageFlags::WRITE_THROUGH
            | PageFlags::NO_EXECUTE;
        // The AMD-Vi MMIO space is 16 KiB (0x0000..0x3FFF): the low registers
        // (device/command/event/control) live in page 0, and the head/tail/
        // status registers live at 0x2000+ (page 2). Map all four pages so any
        // register is reachable (a single-page map faults on STATUS/CMD_TAIL).
        let mut vmm = VMM.lock();
        for page in 0..4u64 {
            let phys = page_phys
                .checked_add(page * PAGE_SIZE)
                .ok_or(IommuError::AddressOverflow)?;
            let virt = phys
                .checked_add(DIRECT_MAP_OFFSET)
                .ok_or(IommuError::AddressOverflow)?;
            vmm.map_page_no_flush(VirtAddr::new(virt), PhysAddr::new(phys), flags)
                .map_err(|_| IommuError::OutOfMemory)?;
        }
        Ok(Self { base })
    }

    fn ptr<T>(&self, offset: u64) -> *mut T {
        debug_assert!(
            self.base & (PAGE_SIZE - 1) == 0,
            "AMD-Vi register base must be 4 KiB aligned"
        );
        (self.base + offset + DIRECT_MAP_OFFSET) as *mut T
    }

    fn read64(&self, offset: u64) -> u64 {
        unsafe { core::ptr::read_volatile(self.ptr(offset) as *const u64) }
    }

    fn write64(&self, offset: u64, value: u64) {
        unsafe { core::ptr::write_volatile(self.ptr(offset), value) }
    }
}
