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
    /// The ECAM address is unrepresentable — out-of-window offset, a
    /// bus no MCFG entry covers, or phys arithmetic that overflows.
    /// Permanent for that address; not retryable.
    EcamOverflow,
    /// A transient refusal while wiring the ECAM window — page-table
    /// OOM or a timed-out TLB shootdown. The device may exist; the
    /// access can be retried. R-MM-RRC-1-3: callers must never fold
    /// this into "device/cap absent" — propagate or retry.
    EcamTransient,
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
        "[PCI] enumeration complete devices={}",
        topology.devices.len()
    );
    Ok(topology)
}
