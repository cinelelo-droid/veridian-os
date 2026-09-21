use crate::acpi::mcfg::{McfgEntry, McfgTable};
use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr, VirtAddr};
use crate::mm::vmm::{PageFlags, VMM};

use super::PciError;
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

    #[cfg(feature = "gpu-discovery")]
    topology.discover_gpu_candidates();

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
    }))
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
    map_ecam_page(phys);
    let virt = phys
        .checked_add(DIRECT_MAP_OFFSET)
        .ok_or(PciError::EcamOverflow)?;
    Ok(unsafe { core::ptr::read_volatile(virt as *const u32) })
}

fn config_phys(entry: &McfgEntry, bdf: Bdf, offset: u16) -> Result<u64, PciError> {
    if offset > 0x0ffc || offset & 0x3 != 0 {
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

fn map_ecam_page(phys: u64) {
    let page_phys = phys & !(PAGE_SIZE - 1);
    let virt = page_phys + DIRECT_MAP_OFFSET;
    let flags = PageFlags::PRESENT
        | PageFlags::WRITABLE
        | PageFlags::NO_CACHE
        | PageFlags::WRITE_THROUGH
        | PageFlags::NO_EXECUTE;
    VMM.lock()
        .map_page_no_flush(VirtAddr::new(virt), PhysAddr::new(page_phys), flags)
        .expect("[ECAM] page table OOM during MMIO mapping");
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

/// Read a contiguous little-endian config-space dump of up to 256 bytes for
/// `bdf` through the ECAM window (used by VirtIO vendor-capability parsing).
pub fn read_config_dump(entry: &McfgEntry, bdf: Bdf) -> [u8; 256] {
    let mut dump = [0u8; 256];
    for dword in 0..64u16 {
        let offset = dword * 4;
        let value = match read_config_u32(entry, bdf, offset) {
            Ok(v) => v,
            Err(_) => continue,
        };
        dump[(offset as usize)..(offset as usize + 4)].copy_from_slice(&value.to_le_bytes());
    }
    dump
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
    map_ecam_page(phys);
    let virt = phys
        .checked_add(DIRECT_MAP_OFFSET)
        .ok_or(PciError::EcamOverflow)?;
    unsafe { core::ptr::write_volatile(virt as *mut u32, value) };
    Ok(())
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
