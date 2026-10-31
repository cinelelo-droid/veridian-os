//! Intel VT-d backend discovery from DMAR.

use crate::acpi::dmar::{DeviceScope, DmarTable};
use crate::pci::device::Bdf;

use super::{IommuBackendKind, IommuError, IommuManager, IommuTableKind, IommuUnit};

pub fn discover_units(
    dmar: &DmarTable,
    manager: &mut IommuManager,
) -> Result<(), IommuError> {
    for drhd in dmar.drhds.iter() {
        let mut unit = IommuUnit::new(
            IommuBackendKind::IntelVtd,
            drhd.segment,
            drhd.register_base,
            drhd.include_all,
        );

        for scope in drhd.scopes.iter() {
            unit.add_scope_device(scope_to_bdf(drhd.segment, *scope));
        }

        manager.allocate_table_page(IommuTableKind::IntelRootTable)?;
        manager.allocate_table_page(IommuTableKind::IntelContextTable)?;
        crate::serial_println!(
            "[IOMMU][VT-d] prepared Root/Context tables segment={} programmed=false",
            drhd.segment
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

fn scope_to_bdf(segment: u16, scope: DeviceScope) -> Bdf {
    Bdf {
        segment,
        bus: scope.bus,
        device: scope.device,
        function: scope.function,
    }
}
