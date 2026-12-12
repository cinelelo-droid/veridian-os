use crate::acpi::mcfg::{McfgEntry, McfgTable};
#[cfg(not(test))]
use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr, VirtAddr};
#[cfg(not(test))]
use crate::mm::vmm::{PageFlags, VMM};

use super::PciError;
use super::capchain;
use super::device::{BarKind, Bdf, PciBar, PciClass, PciDevice};
use super::topology::PciTopology;

const VENDOR_DEVICE_OFFSET: u16 = 0x00;
const COMMAND_STATUS_OFFSET: u16 = 0x04;
const CLASS_REVISION_OFFSET: u16 = 0x08;
const HEADER_TYPE_OFFSET: u16 = 0x0c;
const BAR0_OFFSET: u16 = 0x10;
/// Type-1 (PCI-to-PCI bridge) header: primary/secondary/subordinate bus
/// numbers + secondary latency, one dword at 0x18 — [7:0] primary,
/// [15:8] secondary, [23:16] subordinate.
const BUS_NUMBERS_OFFSET: u16 = 0x18;
const INVALID_VENDOR_ID: u16 = 0xffff;
/// MSI / MSI-X standard capability IDs (PCI spec); the cap-header's
/// low byte carries the ID, byte 1 the next-list link.
const CAP_ID_MSI: u8 = 0x05;
const CAP_ID_MSIX: u8 = 0x11;

pub fn enumerate(mcfg: &McfgTable) -> Result<PciTopology, PciError> {
    let mut topology = PciTopology::new();
    enumerate_into(mcfg, &mut topology)?;
    Ok(topology)
}

pub fn enumerate_into(mcfg: &McfgTable, topology: &mut PciTopology) -> Result<(), PciError> {
    for entry in mcfg.entries.iter() {
        crate::serial_println!(
            "[PCI] ECAM segment={} base={:#x} buses={:#04x}-{:#04x}",
            entry.segment_group,
            entry.base_address,
            entry.start_bus,
            entry.end_bus
        );
        enumerate_segment(entry, &mut *topology)?;
    }

    Ok(())
}

fn enumerate_segment(entry: &McfgEntry, topology: &mut PciTopology) -> Result<(), PciError> {
    let mut bus = entry.start_bus;
    loop {
        for device in 0..32u8 {
            let bdf0 = Bdf {
                segment: entry.segment_group,
                bus,
                device,
                function: 0,
            };
            let Some(function0) = read_device(entry, bdf0)? else {
                continue;
            };
            let multifunction = function0.is_multifunction();
            log_device(&function0);
            topology.push_device(function0);

            if multifunction {
                for function in 1..8u8 {
                    let bdf = Bdf {
                        segment: entry.segment_group,
                        bus,
                        device,
                        function,
                    };
                    if let Some(pci_device) = read_device(entry, bdf)? {
                        log_device(&pci_device);
                        topology.push_device(pci_device);
                    }
                }
            }
        }

        if bus == entry.end_bus {
            break;
        }
        bus = bus.wrapping_add(1);
    }

    Ok(())
}

fn read_device(entry: &McfgEntry, bdf: Bdf) -> Result<Option<PciDevice>, PciError> {
    let vendor_device = read_config_u32(entry, bdf, VENDOR_DEVICE_OFFSET)?;
    let vendor_id = vendor_device as u16;
    if vendor_id == INVALID_VENDOR_ID {
        return Ok(None);
    }
    let device_id = (vendor_device >> 16) as u16;

    let command_status = read_config_u32(entry, bdf, COMMAND_STATUS_OFFSET)?;
    let class_revision = read_config_u32(entry, bdf, CLASS_REVISION_OFFSET)?;
    let header = read_config_u32(entry, bdf, HEADER_TYPE_OFFSET)?;

    let revision_id = class_revision as u8;
    let prog_if = (class_revision >> 8) as u8;
    let subclass = (class_revision >> 16) as u8;
    let class_code = (class_revision >> 24) as u8;
    let header_type = ((header >> 16) & 0xff) as u8;

    // Bus numbers exist only on a type-1 header; on any other layout
    // the dword aliases BAR registers and must not be read as buses.
    let (secondary_bus, subordinate_bus) = if header_type & 0x7f == 0x01 {
        let bus_numbers = read_config_u32(entry, bdf, BUS_NUMBERS_OFFSET)?;
        (
            Some(((bus_numbers >> 8) & 0xff) as u8),
            Some(((bus_numbers >> 16) & 0xff) as u8),
        )
    } else {
        (None, None)
    };

    let bars = read_bars(entry, bdf, header_type)?;
    let capability_evidence = read_capability_evidence(entry, bdf, (command_status >> 16) as u16)?;

    Ok(Some(PciDevice {
        bdf,
        vendor_id,
        device_id,
        command: command_status as u16,
        status: (command_status >> 16) as u16,
        class: PciClass {
            class_code,
            subclass,
            prog_if,
        },
        revision_id,
        header_type,
        secondary_bus,
        subordinate_bus,
        bars,
        capability_evidence,
    }))
}

/// Read the function's standard capability list (Status Cap-List gate,
/// `0x34` head, dword-aligned links in `0x40..=0xFC`, bounded hops —
/// the same invariants `pci::capchain` and the door's MSI-X walk
/// enforce), collecting the MSI (0x05) and MSI-X (0x11) cap-header
/// offsets the list carries. Read-only, never fabricated: a list
/// breaking on a malformed link or hop bound leaves `list_malformed`
/// set so consumers treat absence as unproven, never as a fabricated
/// "no MSI" claim (plat-wire).
fn read_capability_evidence(
    entry: &McfgEntry,
    bdf: Bdf,
    status: u16,
) -> Result<super::device::PciCapabilityEvidence, PciError> {
    let mut evidence = super::device::PciCapabilityEvidence::default();
    if !capchain::status_declares_cap_list(status) {
        return Ok(evidence);
    }
    let mut pointer = (read_config_u32(entry, bdf, capchain::CAP_PTR_OFFSET as u16)? & 0xff) as u16;
    let mut hops = 0usize;
    while pointer != 0 {
        if !capchain::standard_cap_link_valid(pointer) {
            evidence.list_malformed = true;
            break;
        }
        let dword = read_config_u32(entry, bdf, pointer)?;
        let offset = pointer as u8;
        match (dword & 0xff) as u8 {
            CAP_ID_MSI => {
                if evidence.msi_offset.is_none() {
                    evidence.msi_offset = Some(offset);
                }
            }
            CAP_ID_MSIX => {
                if evidence.msix_offset.is_none() {
                    evidence.msix_offset = Some(offset);
                }
            }
            _ => {}
        }
        hops += 1;
        let next = ((dword >> 8) & 0xff) as u16;
        if next != 0 && hops >= capchain::MAX_STANDARD_CAP_HOPS { // F-CFG-8
            evidence.list_malformed = true;
            break;
        }
        pointer = next;
    }
    Ok(evidence)
}

fn read_bars(
    entry: &McfgEntry,
    bdf: Bdf,
    header_type: u8,
) -> Result<[Option<PciBar>; 6], PciError> {
    let mut bars = [None; 6];
    let bar_count = match header_type & 0x7f {
        0x00 => 6,
        0x01 => 2,
        _ => 0,
    };

    for index in 0..bar_count {
        let offset = BAR0_OFFSET + index as u16 * 4;
        let raw = read_config_u32(entry, bdf, offset)?;
        bars[index] = Some(PciBar {
            index: index as u8,
            raw,
            kind: classify_bar(raw),
        });
    }

    Ok(bars)
}

fn classify_bar(raw: u32) -> BarKind {
    if raw == 0 {
        return BarKind::Empty;
    }
    if raw & 1 != 0 {
        return BarKind::Io;
    }
    match (raw >> 1) & 0b11 {
        0b00 => BarKind::Memory32,
        0b10 => BarKind::Memory64,
        _ => BarKind::Reserved,
    }
}

fn read_config_u32(entry: &McfgEntry, bdf: Bdf, offset: u16) -> Result<u32, PciError> {
    let phys = config_phys(entry, bdf, offset)?;
    read_dword_phys(phys)
}

#[cfg(not(test))]
fn read_dword_phys(phys: u64) -> Result<u32, PciError> {
    map_ecam_page(phys)?;
    let virt = phys
        .checked_add(DIRECT_MAP_OFFSET)
        .ok_or(PciError::EcamOverflow)?;
    // SAFETY: `virt as *const u32` names the window/frame mapped or bounded above.
    Ok(unsafe { core::ptr::read_volatile(virt as *const u32) })
}

#[cfg(not(test))]
fn write_dword_phys(phys: u64, value: u32) -> Result<(), PciError> {
    map_ecam_page(phys)?;
    let virt = phys
        .checked_add(DIRECT_MAP_OFFSET)
        .ok_or(PciError::EcamOverflow)?;
    // SAFETY: `virt as *mut u32` names the window/frame mapped or bounded above.
    unsafe { core::ptr::write_volatile(virt as *mut u32, value) };
    Ok(())
}

/// Host-suite ECAM backing (`cfg(test)`): a phys→dword shadow the read/
/// write legs hit instead of the direct map. Unseeded addresses read
/// back `u32::MAX` — the PCI-absent all-ones convention; tests seed
/// via `ECAM_TEST_SHADOW` or any write leg.
#[cfg(test)]
pub static ECAM_TEST_SHADOW: spin::Mutex<heapless::Vec<(u64, u32), 256>> =
    spin::Mutex::new(heapless::Vec::new());

#[cfg(test)]
fn read_dword_phys(phys: u64) -> Result<u32, PciError> {
    let shadow = ECAM_TEST_SHADOW.lock();
    Ok(shadow
        .iter()
        .find(|entry| entry.0 == phys)
        .map(|entry| entry.1)
        .unwrap_or(u32::MAX))
}

#[cfg(test)]
fn write_dword_phys(phys: u64, value: u32) -> Result<(), PciError> {
    let mut shadow = ECAM_TEST_SHADOW.lock();
    if let Some(entry) = shadow.iter_mut().find(|entry| entry.0 == phys) {
        entry.1 = value;
    } else {
        // A full shadow is a test-fixture bug, not a door failure.
        let _ = shadow.push((phys, value));
    }
    Ok(())
}

fn config_phys(entry: &McfgEntry, bdf: Bdf, offset: u16) -> Result<u64, PciError> {
    if offset > 0x0ffc || offset & 0x3 != 0 {
        return Err(PciError::EcamOverflow);
    }
    // w25-fix-pci-config (F-PCI-8): `Bdf` is pub-constructible, so an
    // out-of-range device/function field would silently slide the
    // address into a neighbouring bus's window — the field bound is a
    // caller contract on every live caller today, re-asserted here at
    // the last line of defense (latent, cheap).
    if bdf.device >= 32 || bdf.function >= 8 {
        return Err(PciError::EcamOverflow);
    }
    let bus_base = entry
        .config_base_for_bus(bdf.bus)
        .map_err(|_| PciError::EcamOverflow)?;
    bus_base
        .checked_add((bdf.device as u64) << 15)
        .and_then(|addr| addr.checked_add((bdf.function as u64) << 12))
        .and_then(|addr| addr.checked_add(offset as u64))
        .ok_or(PciError::EcamOverflow)
}

/// R-MM-REV-1-1 (a-mm-rev-corr): the ECAM direct-map leaf is consulted
/// before every write — a leaf identical to the desired PTE carries no
/// stale translation, so only a real change pays the acknowledged
/// shared-kernel shootdown (the upper half is shared by every VSpace;
/// the stale set is all online CPUs, not a CR3-matched subset). A
/// timed-out shootdown rolls the leaf back and refuses — the F-20-9
/// sibling contract, propagated to the config accessor as `PciError`.
/// R-MM-RRC-1-2 (a-mm-rrc-corr): gate → install → shootdown →
/// rollback run inside ONE `PAGE_TABLE_EDIT_LOCK` hold — the
/// `map_page` shape — so no co-caller can interleave an install
/// between the gate and this install, nor install under a timeout
/// rollback. The remote IPI handler is lock-free (`mov cr3,cr3` + ack),
/// so holding the edit lock through the shootdown cannot deadlock.
/// L7/7.1: the install leg is `map_page_no_flush_locked` — the plain
/// door now takes EDIT itself and would self-deadlock under this hold.
/// R-MM-RRC-1-3 (a-mm-rrc-corr): install refusal (page-table OOM) and
/// shootdown timeout surface as `PciError::EcamTransient` — a
/// transient retryable failure, distinct from `EcamOverflow`, which
/// callers must never fold into "device/cap absent".
#[cfg(not(test))]
fn map_ecam_page(phys: u64) -> Result<(), PciError> {
    let page_phys = phys & !(PAGE_SIZE - 1);
    // F-ACPI-1 (w25-fix-acpi-firmware): the MCFG-declared ECAM base
    // must be device aperture per the boot memory_map -- a base over
    // RAM would alias kernel memory through this writable leaf.
    // Malformedness class (permanent firmware defect): EcamOverflow,
    // not the retryable EcamTransient.
    let Some(boot_info) = (unsafe { crate::BOOT_INFO }) else {
        return Err(PciError::EcamOverflow);
    };
    if !crate::mm::phys_window_is_device_mmio(&boot_info.memory_map, page_phys, PAGE_SIZE) {
        crate::serial_println!(
            "[ECAM] firmware ECAM base {:#x} is not device aperture; map refused",
            page_phys
        );
        return Err(PciError::EcamOverflow);
    }
    let virt = VirtAddr::new(page_phys + DIRECT_MAP_OFFSET);
    let flags = PageFlags::PRESENT
        | PageFlags::WRITABLE
        | PageFlags::NO_CACHE
        | PageFlags::WRITE_THROUGH
        | PageFlags::NO_EXECUTE;
    let mut vmm = VMM.lock();
    let _page_table_edit = crate::mm::vmm::PAGE_TABLE_EDIT_LOCK.lock();
    let changed = vmm.leaf_differs(virt, PhysAddr::new(page_phys), flags);
    if changed {
        vmm.map_page_no_flush_locked(virt, PhysAddr::new(page_phys), flags)
            .map_err(|_| PciError::EcamTransient)?;
    }
    let root = vmm.root_phys();
    if changed {
        if crate::mm::tlb::flush_kernel_mappings_batched(
            root,
            &[virt],
            crate::mm::tlb_protocol::ShootdownOperation::Map,
        )
        .is_err()
        {
            let _ = vmm.unmap_page_no_flush(virt);
            // SAFETY: `invlpg [{}]` -- privileged op; operands/options declare the effects.
            unsafe {
                core::arch::asm!("invlpg [{}]", in(reg) virt.as_u64(), options(nostack));
            }
            crate::serial_println!("[ECAM] map shootdown failed; leaf rolled back");
            return Err(PciError::EcamTransient);
        }
        // F-VS-1: mirror the committed kernel-half install into every
        // registered VSpace root -- PAGE_TABLE_EDIT_LOCK is held here.
        crate::mm::vmm::propagate_kernel_half_locked();
    }
    Ok(())
}

/// G3 helper: pick the MCFG entry whose bus range covers `bus`.
pub fn mcfg_entry_for_bus(entries: &[McfgEntry], bus: u8) -> Option<&McfgEntry> {
    entries
        .iter()
        .find(|e| bus >= e.start_bus && bus <= e.end_bus)
}

/// 27.6 (P27-R7 / DQ-27-5): read the endpoint's INTx dword through the
/// ECAM window — `0x3D` is the Interrupt Pin byte (0 = the device raises
/// no INTx) and `0x3C` the Interrupt Line byte (the firmware-routed GSI;
/// 0 = unrouted). Returns `(pin, line)` — the raw config bytes; the
/// join's gates (pin != 0, line != 0 and bindable, no ISA-singleton
/// collision) decide whether a `LegacyIsaLine` may be authored:
/// authored, never fabricated. An absent function reads back as
/// all-ones, which the bindability gate refuses.
pub fn read_intx_route(entry: &McfgEntry, bdf: Bdf) -> Result<(u8, u8), PciError> {
    let dword = read_config_u32(entry, bdf, 0x3c)?;
    Ok((((dword >> 8) & 0xff) as u8, (dword & 0xff) as u8))
}

/// 32.2 (P32-R3 / DQ-32-6): read the endpoint's six BAR dwords
/// (`0x10..0x24`) through the ECAM window — READ-ONLY: no `0xFFFFFFFF`
/// size-probe writes this phase, so the values are exactly what
/// firmware programmed (P32-R3). The join decodes I/O vs memory vs
/// reserved and authors per-page `MmioWindow` slices from the probed
/// bases — authored, never fabricated. An absent function reads back
/// all-ones dwords, which the BAR decode refuses verbatim.
pub fn read_bar_dwords(entry: &McfgEntry, bdf: Bdf) -> Result<[u32; 6], PciError> {
    let mut bars = [0u32; 6];
    for (index, dword) in bars.iter_mut().enumerate() {
        *dword = read_config_u32(entry, bdf, BAR0_OFFSET + index as u16 * 4)?;
    }
    Ok(bars)
}

/// 33.1 (P33-R3 / DQ-33-1(a)): one aligned config-space dword anywhere
/// in the 4 KiB ECAM window — `config_phys` already gates the
/// `<= 0x0FFC` aligned bound, so the extended-capability list
/// (`>= 0x100`, outside [`read_config_dump`]'s 256-byte window) reads
/// through it read-only. The §6.5 capchain walk bounds its own hop
/// count on top of this addressing bound.
pub fn read_config_dword(entry: &McfgEntry, bdf: Bdf, offset: u16) -> Result<u32, PciError> {
    read_config_u32(entry, bdf, offset)
}

/// Read a contiguous little-endian config-space dump of up to 256 bytes for
/// `bdf` through the ECAM window (used by VirtIO vendor-capability parsing).
/// R-MM-RRC-1-3 (a-mm-rrc-corr): returns `Result` — a transient ECAM
/// refusal propagates instead of zero-filling the window (a zeroed or
/// half-zeroed dump would read as "capability absent" — a fabricated
/// answer, never allowed).
pub fn read_config_dump(entry: &McfgEntry, bdf: Bdf) -> Result<[u8; 256], PciError> {
    let mut dump = [0u8; 256];
    for dword in 0..64u16 {
        let offset = dword * 4;
        let value = read_config_u32(entry, bdf, offset)?;
        dump[(offset as usize)..(offset as usize + 4)].copy_from_slice(&value.to_le_bytes());
    }
    Ok(dump)
}
/// Write one aligned config-space dword (G3: enabling Memory + Bus Master on
/// the virtio-blk endpoint so device DMA is permitted before translation).
pub fn write_config_u32(
    entry: &McfgEntry,
    bdf: Bdf,
    offset: u16,
    value: u32,
) -> Result<(), PciError> {
    let phys = config_phys(entry, bdf, offset)?;
    write_dword_phys(phys, value)
}

/// A-32-4 (row 75): the `SYS_DEVICE_CFG` door's own copy of the parsed
/// MCFG — `tables.mcfg` is boot-local and never persists, so
/// `r02bi1_freeze_topology` installs it here before the claim door can
/// resolve a BDF to an ECAM window.
static DOOR_MCFG: spin::Mutex<Option<McfgTable>> = spin::Mutex::new(None);

/// Install the door's MCFG copy. Boot path only
/// (`main::r02bi1_freeze_topology`); under the host suite the tests
/// call it directly.
pub fn install_door_mcfg(mcfg: &McfgTable) {
    *DOOR_MCFG.lock() = Some(mcfg.clone());
}

/// Host-suite fixture hygiene: drop the installed door table.
#[cfg(test)]
pub fn reset_door_mcfg() {
    *DOOR_MCFG.lock() = None;
}

/// Pick the installed entry covering `bdf` — bus range AND segment
/// (unlike `mcfg_entry_for_bus`, which is bus-only for the probe path).
fn door_entry_for_bdf(bdf: Bdf) -> Result<McfgEntry, PciError> {
    let guard = DOOR_MCFG.lock();
    let table = guard.as_ref().ok_or(PciError::MissingMcfg)?;
    table
        .entries
        .iter()
        .find(|e| {
            e.segment_group == bdf.segment && bdf.bus >= e.start_bus && bdf.bus <= e.end_bus
        })
        .copied()
        .ok_or(PciError::MissingMcfg)
}

/// A-32-4 read leg: one dword of the claimed function's config space.
/// The caller (`cap::space::device_cfg`) owns cap/ownership validation
/// and the offset/shape gates; `config_phys` re-checks alignment anyway.
pub fn door_cfg_read(bdf: Bdf, offset: u16) -> Result<u32, PciError> {
    let entry = door_entry_for_bdf(bdf)?;
    read_config_u32(&entry, bdf, offset)
}

/// A-32-4 write leg: the PCI_COMMAND word only — every other offset is
/// refused in `cap::space::device_cfg` before reaching ECAM. `value`
/// arrives already AND-masked to `PCI_COMMAND_DOOR_MASK`; this is a
/// read-modify-write that preserves off-mask command bits and writes
/// the upper PCI_STATUS half as 0, so the door never clears a RW1C
/// status bit.
pub fn door_cfg_write_command(bdf: Bdf, value: u32) -> Result<(), PciError> {
    let entry = door_entry_for_bdf(bdf)?;
    let current = read_config_u32(&entry, bdf, COMMAND_STATUS_OFFSET)?;
    let mask = crate::syscall::PCI_COMMAND_DOOR_MASK as u32;
    let new = ((current & 0xffff) & !mask) | (value & mask);
    write_config_u32(&entry, bdf, COMMAND_STATUS_OFFSET, new)
}

/// 36.4's bounded second write target: walk the claimed function's
/// capability chain through the door's own reads and return the
/// MSI-X (`0x11`) cap's offset — `None` when the function declares
/// no capability list, the chain carries none, or the chain is
/// malformed (a link outside `0x40..=0xFC`, an unaligned pointer, a
/// loop, or 32 hops). Capability pointers are dword-aligned `next`
/// links at byte +1 — the same walk the vmm shadow does, read-only.
/// The Status gate and the pointer bound are the probe path's own
/// checks — both walks share `capchain::status_declares_cap_list` and
/// `capchain::standard_cap_link_valid` so the door can never steer the
/// MSI-X write to an offset the function never declared (F-PCI-1-2).
/// R-MM-RRC-1-3 (a-mm-rrc-corr): returns `Result` — `Ok(None)` is
/// genuinely "no cap list / chain lacks MSI-X / malformed chain"
/// (unprobed, never a fabricated absence), while a `PciError` (the
/// transient ECAM refusal included) propagates so the caller can
/// refuse or retry rather than read a timeout as "no MSI-X".
pub fn door_msix_cap_offset(bdf: Bdf) -> Result<Option<u16>, PciError> {
    const CAP_PTR: u16 = 0x34;
    const CAP_MSIX: u32 = 0x11;
    door_entry_for_bdf(bdf)?;
    let status = (door_cfg_read(bdf, COMMAND_STATUS_OFFSET)? >> 16) as u16;
    if !capchain::status_declares_cap_list(status) {
        return Ok(None);
    }
    let mut ptr = (door_cfg_read(bdf, CAP_PTR)? & 0xFF) as u16;
    // a-class2-corr (F-CLASS-2-5): the canonical standard-capability
    // chain bound — `capchain::MAX_STANDARD_CAP_HOPS`, not a divergent
    // literal. The walk still terminates (`hops` strictly increments
    // and `next == ptr` self-loops refuse).
    let mut hops = 0usize;
    while ptr != 0 {
        if !capchain::standard_cap_link_valid(ptr) || hops >= capchain::MAX_STANDARD_CAP_HOPS {
            return Ok(None);
        }
        let dword = door_cfg_read(bdf, ptr)?;
        if dword & 0xFF == CAP_MSIX {
            return Ok(Some(ptr));
        }
        let next = ((dword >> 8) & 0xFF) as u16;
        if next == ptr {
            return Ok(None);
        }
        ptr = next;
        hops += 1;
    }
    Ok(None)
}

/// 36.4 write leg's second target: the MSI-X message-control dword —
/// `value` arrives already AND-masked to `MSIX_MSG_CTRL_DOOR_MASK`
/// (Enable + Function Mask, dword bits 31/30); the RMW preserves cap
/// id, `next`, and the read-only table-size field. The caller
/// (`cap::space::device_cfg`) has already walked the chain and
/// verified `offset` IS the cap base.
pub fn door_cfg_write_msix_mc(bdf: Bdf, offset: u16, value: u32) -> Result<(), PciError> {
    let entry = door_entry_for_bdf(bdf)?;
    let current = read_config_u32(&entry, bdf, offset)?;
    let mask = crate::syscall::MSIX_MSG_CTRL_DOOR_MASK as u32;
    let new = (current & !mask) | (value & mask);
    write_config_u32(&entry, bdf, offset, new)
}

fn log_device(device: &PciDevice) {
    crate::serial_println!(
        "[PCI] device bdf={} vendor={:04x} device={:04x} class={:02x} subclass={:02x} prog_if={:02x} rev={:02x} header={:02x} command={:04x} status={:04x}",
        device.bdf,
        device.vendor_id,
        device.device_id,
        device.class.class_code,
        device.class.subclass,
        device.class.prog_if,
        device.revision_id,
        device.header_type,
        device.command,
        device.status
    );
}
