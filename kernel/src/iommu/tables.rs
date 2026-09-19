//! Prepared IOMMU table ownership metadata.

use crate::mm::address::PhysAddr;

/// Intel interrupt-remapping table (the IRTA-pointed IRTE array): base +
/// the IRTA size field selecting `2^(size_sel+1)` 16-byte slots
/// (encoding §9.10; indexing is direct-mapped — slot index == VT-d
/// source-id, see `intel_ir`).
#[derive(Debug, Clone, Copy)]
pub struct IntelIrTable {
    pub base: PhysAddr,
    pub size_sel: u8,
}

impl IntelIrTable {
    /// Number of IRTE slots the size field selects.
    pub const fn entries(&self) -> u32 {
        super::intel_encoding::irta_entry_count(self.size_sel)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct IommuUnitTables {
    pub intel_root: Option<PhysAddr>,
    pub intel_context: Option<PhysAddr>,
    /// IRTE table allocated when the unit's ECAP.IR is set and the §5.4
    /// sequence ran — `None` marks the unit IR-absent (fail closed at the
    /// §5.1 attach gate).
    pub intel_ir: Option<IntelIrTable>,
    pub amd_device: Option<PhysAddr>,
    pub amd_command: Option<PhysAddr>,
    pub amd_event: Option<PhysAddr>,
}

impl IommuUnitTables {
    pub const fn empty() -> Self {
        Self {
            intel_root: None,
            intel_context: None,
            intel_ir: None,
            amd_device: None,
            amd_command: None,
            amd_event: None,
        }
    }
}
