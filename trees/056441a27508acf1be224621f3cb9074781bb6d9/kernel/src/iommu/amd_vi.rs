//! AMD-Vi backend discovery from IVRS.

use crate::acpi::ivrs::IvrsTable;
use crate::pci::device::Bdf;
#[cfg(feature = "iommu-program")]
use crate::pci::topology::PciTopology;

use super::{IommuBackendKind, IommuError, IommuManager, IommuTableKind, IommuUnit};
#[cfg(feature = "iommu-program")]
use super::IommuProgramOptions;

pub fn discover_units(
    ivrs: &IvrsTable,
    manager: &mut IommuManager,
) -> Result<(), IommuError> {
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
