//! PCIe ECAM read-only enumeration.

pub mod capchain;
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

pub fn probe_into(tables: &AcpiTables, topology: &mut PciTopology) -> Result<(), PciError> {
    let mcfg = acpi::require_mcfg(tables).map_err(|_| PciError::MissingMcfg)?;
    ecam::enumerate_into(mcfg, topology)?;
    Ok(())
}

pub fn probe(tables: &AcpiTables) -> Result<PciTopology, PciError> {
    let mut topology = PciTopology::new();
    probe_into(tables, &mut topology)?;
    crate::serial_println!(
        "[PCI] enumeration complete devices={} gpu_candidates={}",
        topology.devices.len(),
        topology.gpu_candidates.len()
    );
    Ok(topology)
}
