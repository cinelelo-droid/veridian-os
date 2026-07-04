//! Prepared IOMMU table ownership metadata.

use crate::mm::address::PhysAddr;

#[derive(Debug, Clone, Copy)]
pub struct IommuUnitTables {
    pub intel_root: Option<PhysAddr>,
    pub intel_context: Option<PhysAddr>,
    pub amd_device: Option<PhysAddr>,
    pub amd_command: Option<PhysAddr>,
    pub amd_event: Option<PhysAddr>,
}

impl IommuUnitTables {
    pub const fn empty() -> Self {
        Self {
            intel_root: None,
            intel_context: None,
            amd_device: None,
            amd_command: None,
            amd_event: None,
        }
    }
}
