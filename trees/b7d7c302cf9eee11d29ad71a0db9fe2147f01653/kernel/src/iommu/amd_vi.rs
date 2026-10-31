//! AMD-Vi backend discovery from IVRS.

use crate::acpi::ivrs::IvrsTable;
use crate::pci::device::Bdf;

use super::{IommuBackendKind, IommuError, IommuManager, IommuTableKind, IommuUnit};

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

        manager.allocate_table_page(IommuTableKind::AmdDeviceTable)?;
        manager.allocate_table_page(IommuTableKind::AmdCommandBuffer)?;
        manager.allocate_table_page(IommuTableKind::AmdEventLog)?;
        crate::serial_println!(
            "[IOMMU][AMD-Vi] prepared Device/Command/Event tables segment={} programmed=false",
            ivhd.pci_segment_group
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

fn device_id_to_bdf(segment: u16, device_id: u16) -> Bdf {
    Bdf {
        segment,
        bus: (device_id >> 8) as u8,
        device: ((device_id >> 3) & 0x1f) as u8,
        function: (device_id & 0x7) as u8,
    }
}
