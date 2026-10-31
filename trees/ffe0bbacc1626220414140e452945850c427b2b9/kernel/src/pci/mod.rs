//! PCIe ECAM read-only enumeration.

pub mod device;
pub mod ecam;
pub mod topology;

use crate::acpi::{self, AcpiTables};

use self::topology::PciTopology;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PciError {
    MissingMcfg,
    EcamOverflow,
    TopologyFull,
}

pub fn probe(tables: &AcpiTables) -> Result<PciTopology, PciError> {
    let mcfg = acpi::require_mcfg(tables).map_err(|_| PciError::MissingMcfg)?;
    let topology = ecam::enumerate(mcfg)?;
    crate::serial_println!(
        "[PCI] enumeration complete devices={} gpu_candidates={}",
        topology.devices.len(),
        topology.gpu_candidates.len()
    );
    Ok(topology)
}
