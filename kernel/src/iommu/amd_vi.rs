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

#[cfg(feature = "iommu-program")]
use super::amd_encoding::{
    AMD_BUF_LEN_FIELD_4K, AMD_DEV_TABLE_SIZE_FIELD_256, AMD_DTE_SIZE_BYTES, AMD_MMIO_CMD_BUF_BASE,
    AMD_MMIO_CMD_TAIL, AMD_MMIO_CONTROL, AMD_MMIO_DEV_TABLE_BASE, AMD_MMIO_EVT_LOG_BASE,
    AMD_MMIO_STATUS, AMD_PT_48BIT_MASK, AMD_PT_ADDR_MASK, AMD_PT_PRESENT, AMD_STATUS_CMDBUF_RUN,
    AMD_STATUS_EVENT_INT, AMD_STATUS_EVT_OVF, encode_blocked_dte, encode_completion_wait,
    encode_control_enable, encode_invalidate_iommu_pages, encode_page_dir_entry,
    encode_page_leaf_entry,
};

#[cfg(feature = "iommu-program")]
use super::IommuProgramOptions;
#[cfg(feature = "iommu-program")]
use super::{DmaDomainId, DmaPerms, Hpa, Iova};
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
                // A-IOMMU-1-6 (audit-iommu-1): a device id outside the
                // 256-entry device table is a scope claim the unit can
                // never program a DTE for — skip it rather than claim
                // coverage it cannot honor (under-claim fails closed).
                if entry.device_id as usize >= AMD_DEVICE_TABLE_ENTRIES {
                    crate::serial_println!(
                        "[IOMMU][AMD-Vi] IVHD scope device_id {:#06x} >= {} — skipped (unprogrammable claim)",
                        entry.device_id,
                        AMD_DEVICE_TABLE_ENTRIES
                    );
                    continue;
                }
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
            // A-IOMMU-1-6 (audit-iommu-1): same bound as the merge leg.
            if entry.device_id as usize >= AMD_DEVICE_TABLE_ENTRIES {
                crate::serial_println!(
                    "[IOMMU][AMD-Vi] IVHD scope device_id {:#06x} >= {} — skipped (unprogrammable claim)",
                    entry.device_id,
                    AMD_DEVICE_TABLE_ENTRIES
                );
                continue;
            }
            unit.add_scope_device(device_id_to_bdf(ivhd.pci_segment_group, entry.device_id));
        }

        // Two contiguous pages: 256 entries, covering every q35 device ID.
        let device_table = manager.allocate_table_block(IommuTableKind::AmdDeviceTable, 1)?;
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
    // SAFETY: `base.add(quad)` names the window/frame mapped or bounded above.
    unsafe {
        let base = (device_table.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        for quad in 0..AMD_DEVICE_TABLE_QUADS {
            core::ptr::write_volatile(base.add(quad), blocked[quad % 4]);
        }
    }
    Ok(())
}

// --- AMD-Vi page-table programming + command-buffer flush (Objective 1) ------

/// Walk (and allocate) the AMD 4-level page table rooted at `root` down to the
/// leaf PTE for `iova`. Intermediate entries carry the AMD Next-Level field
/// (bits [11:9]) so the hardware walk descends correctly; leaves are level 0.
/// Every table page this walk mints gets its parent slot stamped into the
/// mint's `PreparedTablePage` record -- the caller's rollback frees the
/// stamped, all-zero suffix in reverse order (F-IO-4, the F-DMA-5 twin).
#[cfg(feature = "iommu-program")]
// SAFETY: contract -- `root`/`entries` name PMM-owned table pages in the direct map.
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
        // SAFETY: table addresses come from page-aligned PMM allocations added
        // to the direct-map offset; index is bounded to 0..512 by the mask.
        let entry_ptr = unsafe { (table as *mut u64).add(index) };
        // SAFETY: `entry_ptr` names an in-bounds u64 of the direct-map table page (PMM-owned; index masked to 0..512).
        let entry = unsafe { core::ptr::read_volatile(entry_ptr) };
        if entry & AMD_PT_PRESENT == 0 {
            let next = manager.allocate_table_page(IommuTableKind::AmdPageTableRoot)?;
            let encoded = encode_page_dir_entry(next.as_u64(), level as u8);
            // SAFETY: `entry_ptr` names the window/frame mapped or bounded above.
            unsafe { core::ptr::write_volatile(entry_ptr, encoded) };
            // F-IO-4 (audit-iommu): stamp the freshly minted page's
            // parent slot into its `PreparedTablePage` record -- the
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
            table = (entry & AMD_PT_ADDR_MASK) + DIRECT_MAP_OFFSET;
        }
    }
    let index = ((iova >> 12) & 0x1FF) as usize;
    // SAFETY: `table` is the walked page-table page's direct-map alias; `index` is masked to 0..0x1FF above.
    Ok(unsafe { (table as *mut u64).add(index) })
}

/// Non-allocating read-only walk: the leaf PTE slot for `iova`, or
/// `None` when any level is not present. The unmap and mid-map-unwind
/// paths clear leaves strictly by what is live — teardown can never
/// mint phantom intermediate pages.
#[cfg(feature = "iommu-program")]
// SAFETY: contract -- `root`/`entries` name PMM-owned table pages in the direct map.
unsafe fn page_table_leaf_existing(root: PhysAddr, iova: u64) -> Option<*mut u64> {
    if iova > AMD_PT_48BIT_MASK {
        return None;
    }
    let mut table = root.as_u64() + DIRECT_MAP_OFFSET;
    for level in (1..=3usize).rev() {
        let shift = 12 + 9 * level;
        let index = ((iova >> shift) & 0x1FF) as usize;
        // SAFETY: `(table as *const u64).add(index)` names the window/frame mapped or bounded above.
        let entry = unsafe { core::ptr::read_volatile((table as *const u64).add(index)) };
        if entry & AMD_PT_PRESENT == 0 {
            return None;
        }
        table = (entry & AMD_PT_ADDR_MASK) + DIRECT_MAP_OFFSET;
    }
    let index = ((iova >> 12) & 0x1FF) as usize;
    // SAFETY: `table` is the walked page-table page's direct-map alias; `index` is masked to 0..0x1FF above.
    Some(unsafe { (table as *mut u64).add(index) })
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
    // F-ACPI-1 (w25-fix-acpi-firmware): a domain leaf must translate
    // to RAM, never into a device aperture per the boot memory_map --
    // an IOVA -> register-window leaf would let the device DMA into
    // MMIO space through its own second-level table.
    let Some(boot_info) = (unsafe { crate::BOOT_INFO }) else {
        return Err(IommuError::AddressOverflow);
    };
    if crate::mm::phys_window_is_device_mmio(&boot_info.memory_map, hpa.0, PAGE_SIZE) {
        return Err(IommuError::AddressOverflow);
    }
    // SAFETY: callee contract -- `page_table_leaf` returns a leaf slot inside PMM-owned table pages.
    let leaf = unsafe { page_table_leaf(manager, root, iova.0)? };
    let encoded = encode_page_leaf_entry(hpa.0, perms.read, perms.write);
    // SAFETY: `leaf` names the window/frame mapped or bounded above.
    unsafe { core::ptr::write_volatile(leaf, encoded) };
    Ok(())
}

/// Map a page-aligned IOVA range into the domain's AMD page tables.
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
    // F-IO-4 (audit-iommu): the mint journal for this attempt -- every
    // `table_pages` record above this mark was minted by the walk
    // below (page_table_leaf stamps each one's parent slot at mint
    // time). The bound already rides on `table_pages`'s
    // MAX_TABLE_PAGES ceiling, and mints from an earlier call stay
    // below the mark, so a mid-walk abort never touches another
    // attempt's pages.
    let journal_start = manager.table_pages.len();
    for page in 0..pages {
        if let Err(err) = map_domain_page(
            manager,
            root,
            Iova(iova.0 + page * PAGE_SIZE),
            Hpa(hpa.0 + page * PAGE_SIZE),
            perms,
        ) {
            // F-IOMMU-1-1 (audit-iommu-1): total unwind — the installed
            // prefix is torn down in reverse through the non-allocating
            // walk, then the domain's cached translations are
            // invalidated; residue is serial-logged and the PRIMARY
            // error propagates — the `gmem unwind residue:` shape.
            let mut residue: u64 = 0;
            let prefix_len = page * PAGE_SIZE;
            if prefix_len != 0 {
                if let Err(unwind_err) = unmap_domain_range(root, iova, prefix_len) {
                    residue += 1;
                    crate::serial_println!(
                        "[IOMMU] map unwind residue: prefix clear {:?} at iova={:#x} len={:#x}",
                        unwind_err,
                        iova.0,
                        prefix_len
                    );
                }
            }
            // F-IO-4 (audit-iommu): then free the intermediate tables
            // this attempt minted, deepest-first -- the prefix clear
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
                let child_base = (record.phys.as_u64() + DIRECT_MAP_OFFSET) as *const u64;
                let mut empty = true;
                for slot in 0..(PAGE_SIZE as usize / 8) {
                    // SAFETY: `child_base.add(slot)` stays inside the page.
                    if unsafe { core::ptr::read_volatile(child_base.add(slot)) } != 0 {
                        empty = false;
                        break;
                    }
                }
                if !empty {
                    continue;
                }
                // SAFETY: `parent_slot` names a slot inside a live table
                // page -- parents are freed strictly after the children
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
            if let Err(flush_err) = flush_domain(manager, None) {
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

/// Unmap a page-aligned IOVA range (clear leaf PTEs).
/// F-IOMMU-1-7 (audit-iommu-1): non-allocating walk — an absent level
/// means no live leaf; teardown never mints phantom table pages.
#[cfg(feature = "iommu-program")]
pub fn unmap_domain_range(
    root: PhysAddr,
    iova: Iova,
    len: u64,
) -> Result<(), IommuError> {
    let pages = len / PAGE_SIZE;
    for page in 0..pages {
        // SAFETY: callee contract -- `page_table_leaf` returns a leaf slot inside PMM-owned table pages.
        if let Some(leaf) = unsafe { page_table_leaf_existing(root, iova.0 + page * PAGE_SIZE) } {
            // SAFETY: `leaf` names the window/frame mapped or bounded above.
            unsafe { core::ptr::write_volatile(leaf, 0) };
        }
    }
    Ok(())
}

/// Read-only walk of the AMD page table: return the leaf PTE value for
/// `iova`, or 0 when any level is not present. No allocation, no MMIO writes.
#[cfg(feature = "iommu-program")]
pub fn read_leaf_pte(root: PhysAddr, iova: u64) -> Result<u64, IommuError> {
    if iova > AMD_PT_48BIT_MASK {
        return Err(IommuError::AddressOverflow);
    }
    let mut table = root.as_u64() + DIRECT_MAP_OFFSET;
    for level in (1..=3usize).rev() {
        let shift = 12 + 9 * level;
        let index = ((iova >> shift) & 0x1FF) as usize;
        // SAFETY: `(table as *const u64).add(index)` names the window/frame mapped or bounded above.
        let entry = unsafe { core::ptr::read_volatile((table as *const u64).add(index)) };
        if entry & AMD_PT_PRESENT == 0 {
            return Ok(0);
        }
        table = (entry & AMD_PT_ADDR_MASK) + DIRECT_MAP_OFFSET;
    }
    let index = ((iova >> 12) & 0x1FF) as usize;
    // SAFETY: `(table as *const u64).add(index)` names the window/frame mapped or bounded above.
    Ok(unsafe { core::ptr::read_volatile((table as *const u64).add(index)) })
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
/// F-IOMMU-1-2 (audit-iommu-1): the invalidate is encoded for the
/// caller's domain — `Some(did)` scopes INVALIDATE_IOMMU_PAGES to that
/// domain; `None` encodes 0xFFFF (all domains) for a global flush. The
/// hardcoded did-0 lie is gone: the encode shape is unchanged, only the
/// domain id the command carries.
#[cfg(feature = "iommu-program")]
pub fn flush_domain(
    manager: &mut IommuManager,
    domain: Option<DmaDomainId>,
) -> Result<(), IommuError> {
    for unit_index in 0..manager.units.len() {
        if manager.units[unit_index].backend != IommuBackendKind::AmdVi {
            continue;
        }
        let (command, event, register_base) = {
            let unit = &manager.units[unit_index];
            (
                unit.tables
                    .amd_command
                    .ok_or(IommuError::ProgramGuardFailed)?,
                unit.tables
                    .amd_event
                    .ok_or(IommuError::ProgramGuardFailed)?,
                unit.register_base,
            )
        };
        let regs = AmdRegs::map(register_base)?;
        let tail = manager.units[unit_index].cmd_tail;

        // Completion store: last 8 bytes of the EVENT-LOG page (separate from
        // the command ring, so command writes can never overwrite it).
        let store_phys = event.as_u64() + PAGE_SIZE - 8;
        let store_virt = (store_phys + DIRECT_MAP_OFFSET) as *mut u64;

        // Write the two commands at the current ring-tail offset (16-byte
        // aligned; `tail` is a byte offset).
        let base = (command.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        // SAFETY: `base` is the command-ring page's direct-map alias; `tail` stays inside the page modulo PAGE_SIZE.
        let words = unsafe { base.add((tail / 8) as usize) };
        let inv = encode_invalidate_iommu_pages(domain.map_or(0xffff, |d| d.0));
        let cw = encode_completion_wait(store_phys, 0x5A5A_0000);
        // SAFETY: `words.add(0)` names the window/frame mapped or bounded above.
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

        let new_tail = (tail + 2 * 16) % PAGE_SIZE;
        manager.units[unit_index].cmd_tail = new_tail;
        regs.write64(AMD_MMIO_CMD_TAIL, new_tail);

        let mut completed = false;
        for _ in 0..AMD_POLL_LIMIT {
            // SAFETY: `store_virt` names the window/frame mapped or bounded above.
            let done = unsafe { core::ptr::read_volatile(store_virt) };
            if done == 0x5A5A_0000 {
                completed = true;
                break;
            }
            core::hint::spin_loop();
        }
        // AUD-047: every AMD unit must observe the invalidate before this
        // returns; exiting after the first unit leaves later IOTLBs stale.
        if !completed {
            return Err(IommuError::HardwareTimeout);
        }
    }
    Ok(())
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
        // F-17: refuse an unaligned firmware-supplied base in ALL profiles
        // and store only the masked page (see VtdRegs::map).
        if base & (PAGE_SIZE - 1) != 0 {
            return Err(IommuError::InvalidAcpiTable);
        }
        let page_phys = base & !(PAGE_SIZE - 1);
        // F-ACPI-1 (w25-fix-acpi-firmware): the IVHD-declared register
        // base must be device aperture per the boot memory_map before
        // the 4-page writable window installs (parity with the VT-d
        // map/extend_window gates -- the AMD path had no RAM-overlap
        // or map-region check at all).
        let Some(boot_info) = (unsafe { crate::BOOT_INFO }) else {
            return Err(IommuError::InvalidAcpiTable);
        };
        if !crate::mm::phys_window_is_device_mmio(&boot_info.memory_map, page_phys, 4 * PAGE_SIZE) {
            crate::serial_println!(
                "[IOMMU][AMD-Vi] IVHD base {:#x} not device aperture; map refused",
                page_phys
            );
            return Err(IommuError::InvalidAcpiTable);
        }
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
            // F-VS-1: mirror each committed kernel-half leaf's parent
            // slot into every registered VSpace root.
            crate::mm::vmm::propagate_kernel_half();
            // F-IOMMU-1-15 (audit-iommu-1): drop any stale huge-page TLB
            // entry for the re-mapped VA (see `VtdRegs::extend_window` —
            // only the mapping core dereferences the window, so a local
            // invalidate suffices).
            // SAFETY: `invlpg [{}]` -- privileged op; operands/options declare the effects.
            unsafe {
                core::arch::asm!(
                    "invlpg [{}]",
                    in(reg) virt,
                    options(nostack, preserves_flags)
                );
            }
        }
        Ok(Self { base: page_phys })
    }

    fn ptr<T>(&self, offset: u64) -> *mut T {
        debug_assert!(
            self.base & (PAGE_SIZE - 1) == 0,
            "AMD-Vi register base must be 4 KiB aligned"
        );
        (self.base + offset + DIRECT_MAP_OFFSET) as *mut T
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
