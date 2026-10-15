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
    AMD_MMIO_STATUS, AMD_PT_48BIT_MASK, AMD_PT_ADDR_MASK, AMD_PT_PRESENT, AMD_STATUS_CMDBUF_RUN,
    AMD_STATUS_EVENT_INT, AMD_STATUS_EVT_OVF, encode_blocked_dte, encode_completion_wait,
    encode_control_enable, encode_invalidate_iommu_pages, encode_page_dir_entry,
    encode_page_leaf_entry,
};
#[cfg(feature = "iommu-program")]
use super::amd_encoding::{
    AMD_MMIO_EVT_HEAD, AMD_MMIO_EVT_TAIL, decode_event_word0, devtable_index,
    encode_invalidate_devtab_entry, encode_invalidate_iommu_pages_range,
};

#[cfg(feature = "iommu-program")]
use super::IommuProgramOptions;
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
        // SAFETY: table addresses come from page-aligned PMM allocations added
        // to the direct-map offset; index is bounded to 0..512 by the mask.
        let entry_ptr = unsafe { (table as *mut u64).add(index) };
        let entry = unsafe { core::ptr::read_volatile(entry_ptr) };
        if entry & AMD_PT_PRESENT == 0 {
            let next = manager.allocate_table_page(IommuTableKind::AmdPageTableRoot)?;
            let encoded = encode_page_dir_entry(next.as_u64(), level as u8);
            unsafe { core::ptr::write_volatile(entry_ptr, encoded) };
            table = next.as_u64() + DIRECT_MAP_OFFSET;
        } else {
            table = (entry & AMD_PT_ADDR_MASK) + DIRECT_MAP_OFFSET;
        }
    }
    let index = ((iova >> 12) & 0x1FF) as usize;
    Ok(unsafe { (table as *mut u64).add(index) })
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
    let leaf = unsafe { page_table_leaf(manager, root, iova.0)? };
    let encoded = encode_page_leaf_entry(hpa.0, perms.read, perms.write);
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
        let leaf = unsafe { page_table_leaf(manager, root, iova.0 + page * PAGE_SIZE)? };
        unsafe { core::ptr::write_volatile(leaf, 0) };
    }
    Ok(())
}

/// Re-point ONE device's DTE to the blocked state (F-16 detach half of the
/// R0.6 attach/detach pair). Fail-closed sequence on every AMD-Vi unit that
/// claims the device's segment:
///   1. RAM: write the BLOCKED (V=1, TV=0) DTE at the device's slot — the
///      device faults on DMA instead of translating through the detached
///      domain's page tables (a V=0 entry would mean passthrough; TV=0 is
///      the faulting form, matching `write_blocked_device_table`).
///   2. If the unit never enabled translation (`IommuEn=0`), no DTE was
///      ever fetched and no IOTLB entries exist — the RAM write is the
///      complete re-point and the command ring is not running, so a
///      COMPLETION_WAIT could never complete. Return Ok here.
///   3. TE-enabled: submit INVALIDATE_DEVTAB_ENTRY(devid) +
///      INVALIDATE_IOMMU_PAGES(detached_did) + COMPLETION_WAIT on the
///      command ring, ring the tail, and poll the completion store
///      (bounded, fail-closed on timeout). DEVTAB_INVAL is required by
///      the spec to drop a cached DTE; on the QEMU model it is a no-op
///      but the completion-store polling still proves the ring consumed
///      the invalidate. `detached_did` is the DomainID the device's
///      translations were tagged with (the §6.6 domain-scoped flush);
///      `None` encodes DID=0 when no assignment record exists.
///
/// Returns `ProgramGuardFailed` when the device id exceeds the 256-entry
/// device table (anything with bus > 0) — outside-table devices are
/// genuinely un-re-pointable in this phase and must refuse, not silently
/// skip.
#[cfg(feature = "iommu-program")]
#[allow(dead_code)] // reached via iommu::detach_repoint_device, whose caller is cfg(test)-gated until A-18-c
pub fn detach_device_dte(
    manager: &mut IommuManager,
    unit_index: usize,
    bdf: Bdf,
    detached_did: Option<u16>,
) -> Result<(), IommuError> {
    let devid = devtable_index(bdf.bus, bdf.device, bdf.function)
        .ok_or(IommuError::ProgramGuardFailed)?;
    let (device_table, command, event, register_base, translation_enabled) = {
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
            unit.translation_enabled,
        )
    };
    if !device_table.is_aligned() {
        return Err(IommuError::ProgramGuardFailed);
    }

    // Step 1: RAM write of the blocked DTE (4 quads at devid * 32 bytes).
    let blocked = encode_blocked_dte();
    unsafe {
        let slot = (device_table.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
        let base = slot.add(devid as usize * (AMD_DTE_SIZE_BYTES / 8));
        for quad in 0..4 {
            core::ptr::write_volatile(base.add(quad), blocked[quad]);
        }
    }
    fence(Ordering::SeqCst);
    crate::serial_println!(
        "[IOMMU][AMD-Vi] detach re-point bdf={} devid={:#06x} state=Blocked",
        bdf,
        devid
    );

    // Step 2: with translation never enabled there is nothing cached to
    // invalidate; the blocked DTE is already the authoritative state.
    if !translation_enabled {
        crate::serial_println!(
            "[IOMMU][AMD-Vi] detach flush skipped unit={} (translation disabled — no cached DTE/IOTLB state)",
            unit_index
        );
        return Ok(());
    }

    // Step 3: two ring submissions of exactly the 2-command/32-byte shape
    // `flush_domain` already proves — DEVTAB_INVAL(devid)+CW, then
    // INVAL_PAGES+CW. Keeping each submission at 32 bytes preserves the
    // tail invariant (32-aligned cursor ⇒ a 32-byte write can never
    // straddle the 4 KiB ring boundary); a 48-byte submission could.
    // R0.6 §6.6: the pages invalidate is domain-scoped to the DID the
    // device translated under (`detached_did`, captured before the
    // assignment record is re-marked). With no record the true DID is
    // unknowable; DID=0 is the fallback (domain-0-scoped in spec terms,
    // all-pages on QEMU's model, which ignores the field) — a residual
    // gap for a caller that never went through `attach_device`.
    let regs = AmdRegs::map(register_base)?;
    for (cmd, tag) in [
        (encode_invalidate_devtab_entry(devid), 0x5A5A_D7E0u64),
        (
            encode_invalidate_iommu_pages(detached_did.unwrap_or(0)),
            0x5A5A_D7E1u64,
        ),
    ] {
        submit_invalidate_and_wait(
            manager,
            unit_index,
            command,
            event,
            &regs,
            cmd,
            tag,
        )?;
    }
    crate::serial_println!(
        "[IOMMU][AMD-Vi] detach flush complete unit={} devid={:#06x}",
        unit_index,
        devid
    );
    Ok(())
}

/// One 32-byte ring submission: `cmd` (16 B) + COMPLETION_WAIT (16 B,
/// storing `tag` into the event-page completion cell) at the unit's ring
/// cursor, then a bounded poll for the store. Identical tail mechanics to
/// `flush_domain` — the cursor stays 32-aligned and advances by 32, so the
/// write never straddles the ring end.
#[cfg(feature = "iommu-program")]
#[allow(dead_code)] // helper of detach_device_dte (cfg(test)-gated callers until A-18-c)
fn submit_invalidate_and_wait(
    manager: &mut IommuManager,
    unit_index: usize,
    command: PhysAddr,
    event: PhysAddr,
    regs: &AmdRegs,
    cmd: [u64; 2],
    tag: u64,
) -> Result<(), IommuError> {
    let tail = manager.units[unit_index].cmd_tail;
    let store_phys = event.as_u64() + PAGE_SIZE - 8;
    let store_virt = (store_phys + DIRECT_MAP_OFFSET) as *mut u64;
    let base = (command.as_u64() + DIRECT_MAP_OFFSET) as *mut u64;
    let words = unsafe { base.add((tail / 8) as usize) };
    let cw = encode_completion_wait(store_phys, tag);
    unsafe {
        core::ptr::write_volatile(words.add(0), cmd[0]);
        core::ptr::write_volatile(words.add(1), cmd[1]);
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

    for _ in 0..AMD_POLL_LIMIT {
        let done = unsafe { core::ptr::read_volatile(store_virt) };
        if done == tag {
            return Ok(());
        }
        core::hint::spin_loop();
    }
    Err(IommuError::HardwareTimeout)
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
        let entry = unsafe { core::ptr::read_volatile((table as *const u64).add(index)) };
        if entry & AMD_PT_PRESENT == 0 {
            return Ok(0);
        }
        table = (entry & AMD_PT_ADDR_MASK) + DIRECT_MAP_OFFSET;
    }
    let index = ((iova >> 12) & 0x1FF) as usize;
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
#[cfg(feature = "iommu-program")]
pub fn flush_domain(manager: &mut IommuManager) -> Result<(), IommuError> {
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
        let words = unsafe { base.add((tail / 8) as usize) };
        let inv = encode_invalidate_iommu_pages(0);
        let cw = encode_completion_wait(store_phys, 0x5A5A_0000);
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

/// Verb 68 AMD arm (F-19): domain-scoped page invalidation on ONE unit —
/// `whole_domain` issues the S=1 all-pages form, otherwise one S=0
/// single-page command per page of `[iova, iova+len)` (bounded to
/// `MAX_RANGED_PAGES` by the caller; larger ranges degrade to S=1 —
/// over-invalidation is the fail-closed safe direction). Each command
/// rides the same 32-byte cmd+COMPLETION_WAIT submission shape
/// `flush_domain` proves, so the tail stays 32-aligned and the store
/// poll bounds the proof.
///
/// A unit with `IommuEn=0` is skipped exactly like detach: no DTE was
/// ever fetched, so no DID-tagged translation could be cached.
#[cfg(feature = "iommu-program")]
pub fn invalidate_domain_pages(
    manager: &mut IommuManager,
    unit_index: usize,
    did: u16,
    iova: u64,
    len: u64,
    whole_domain: bool,
) -> Result<(), IommuError> {
    let (command, event, register_base, translation_enabled) = {
        let unit = manager
            .units
            .get(unit_index)
            .ok_or(IommuError::ProgramGuardFailed)?;
        (
            unit.tables
                .amd_command
                .ok_or(IommuError::ProgramGuardFailed)?,
            unit.tables
                .amd_event
                .ok_or(IommuError::ProgramGuardFailed)?,
            unit.register_base,
            unit.translation_enabled,
        )
    };
    if !translation_enabled {
        crate::serial_println!(
            "[IOMMU][AMD-Vi] domain invalidate skipped unit={} (translation disabled — no cached DTE/IOTLB state)",
            unit_index
        );
        return Ok(());
    }
    let regs = AmdRegs::map(register_base)?;
    if whole_domain {
        submit_invalidate_and_wait(
            manager,
            unit_index,
            command,
            event,
            &regs,
            encode_invalidate_iommu_pages(did),
            0x5A5A_D8D0u64,
        )?;
        crate::serial_println!(
            "[IOMMU][AMD-Vi] domain-scoped invalidate did={} unit={} scope=whole",
            did,
            unit_index
        );
        return Ok(());
    }
    for page in 0..(len / PAGE_SIZE) {
        let page_iova = iova
            .checked_add(page * PAGE_SIZE)
            .ok_or(IommuError::AddressOverflow)?;
        submit_invalidate_and_wait(
            manager,
            unit_index,
            command,
            event,
            &regs,
            encode_invalidate_iommu_pages_range(did, page_iova),
            0x5A5A_D8D0u64 + page,
        )?;
    }
    crate::serial_println!(
        "[IOMMU][AMD-Vi] domain-scoped invalidate did={} unit={} iova={:#x} len={:#x} scope=ranged",
        did,
        unit_index,
        iova,
        len
    );
    Ok(())
}

/// Verb 69 AMD arm: drain the unit's event log — walk every pending
/// 32-byte entry from EVT_HEAD to EVT_TAIL, log it, then advance
/// EVT_HEAD so consumed records can never be misread by a later owner.
/// `match_devid` counts entries naming the quiescing device; the drain
/// itself consumes ALL pending events (stale evidence has no owner).
/// Bounded by the 4 KiB ring (128 entries); a head that never reaches
/// the tail fails closed as `HardwareTimeout`. Returns `(drained,
/// matched)`. Skipped exactly when `IommuEn=0` — the log was never
/// armed, so nothing could have been recorded.
#[cfg(feature = "iommu-program")]
pub fn drain_event_log(
    manager: &mut IommuManager,
    unit_index: usize,
    match_devid: Option<u16>,
) -> Result<(u32, u32), IommuError> {
    let (event, register_base, translation_enabled) = {
        let unit = manager
            .units
            .get(unit_index)
            .ok_or(IommuError::ProgramGuardFailed)?;
        (
            unit.tables
                .amd_event
                .ok_or(IommuError::ProgramGuardFailed)?,
            unit.register_base,
            unit.translation_enabled,
        )
    };
    if !translation_enabled {
        return Ok((0, 0));
    }
    let regs = AmdRegs::map(register_base)?;
    let mut head = regs.read64(AMD_MMIO_EVT_HEAD);
    let tail = regs.read64(AMD_MMIO_EVT_TAIL);
    if head >= PAGE_SIZE || tail >= PAGE_SIZE || head % 32 != 0 || tail % 32 != 0 {
        // Corrupt ring cursors — fail closed rather than walk garbage.
        return Err(IommuError::ProgramGuardFailed);
    }
    let mut drained = 0u32;
    let mut matched = 0u32;
    while head != tail {
        if drained >= (PAGE_SIZE / 32) as u32 {
            return Err(IommuError::HardwareTimeout);
        }
        let base = (event.as_u64() + DIRECT_MAP_OFFSET) as *const u64;
        let (w0, w1, w2, w3) = unsafe {
            let p = base.add((head / 8) as usize);
            (
                core::ptr::read_volatile(p),
                core::ptr::read_volatile(p.add(1)),
                core::ptr::read_volatile(p.add(2)),
                core::ptr::read_volatile(p.add(3)),
            )
        };
        let (devid, code) = decode_event_word0(w0);
        crate::serial_println!(
            "[IOMMU][AMD-Vi] event drain unit={} head={} devid={:#06x} code={:#x} w1={:#x} w2={:#x} w3={:#x}",
            unit_index,
            head,
            devid,
            code,
            w1,
            w2,
            w3
        );
        if match_devid == Some(devid) {
            matched += 1;
        }
        head = (head + 32) % PAGE_SIZE;
        drained += 1;
    }
    if drained != 0 {
        regs.write64(AMD_MMIO_EVT_HEAD, head);
        // Clear the latched event bits (EVT_OVF / EVENT_INT are W1C on
        // the QEMU model) so a drained log reads clean.
        let status = regs.read64(AMD_MMIO_STATUS);
        regs.write64(
            AMD_MMIO_STATUS,
            status & (AMD_STATUS_EVT_OVF | AMD_STATUS_EVENT_INT),
        );
        crate::serial_println!(
            "[IOMMU][AMD-Vi] event log drained unit={} entries={} matched={}",
            unit_index,
            drained,
            matched
        );
    }
    Ok((drained, matched))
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
        unsafe { core::ptr::read_volatile(self.ptr(offset) as *const u64) }
    }

    fn write64(&self, offset: u64, value: u64) {
        unsafe { core::ptr::write_volatile(self.ptr(offset), value) }
    }
}
