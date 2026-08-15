//! Provenance tracking — where a node came from.
//!
//! Provenance is diagnostic only. It must **not** affect semantic equality
//! or canonical snapshot comparison when two descriptions represent the
//! same logical platform.

use core::fmt;

/// Source of a platform description.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FirmwareSource {
    /// ACPI tables (synthetic or real in future adapters).
    Acpi,
    /// Device Tree (synthetic or real in future adapters).
    DeviceTree,
    /// UEFI firmware services / memory map.
    Uefi,
    /// RISC-V Supervisor Binary Interface.
    Sbi,
    /// Direct CPU enumeration / discovery.
    CpuDiscovery,
    /// PCI / PCIe enumeration.
    PciEnumeration,
    /// A hypervisor providing synthetic devices (VirtIO, etc.).
    Hypervisor,
    /// Explicitly constructed for tests or tools.
    Synthetic,
    /// Unknown / unspecified source. Carries a numeric tag for diagnostics.
    Unknown(u16),
}

impl FirmwareSource {
    /// Returns a short stable string for the source (used in diagnostics and snapshots).
    pub fn as_str(self) -> &'static str {
        match self {
            FirmwareSource::Acpi => "acpi",
            FirmwareSource::DeviceTree => "dt",
            FirmwareSource::Uefi => "uefi",
            FirmwareSource::Sbi => "sbi",
            FirmwareSource::CpuDiscovery => "cpu",
            FirmwareSource::PciEnumeration => "pci",
            FirmwareSource::Hypervisor => "hv",
            FirmwareSource::Synthetic => "synth",
            FirmwareSource::Unknown(_) => "unknown",
        }
    }
}

/// Records the origin of a node without polluting its logical identity.
///
/// `source_object` is an opaque numeric identifier from the source
/// (table index, phandle, etc.). It is **not** a pointer or address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Provenance {
    /// Firmware or discovery source that described this node.
    pub source: FirmwareSource,
    /// Instance discriminator when multiple sources of the same kind exist.
    pub source_instance: u32,
    /// Opaque numeric object id from the source (table index, phandle, etc.).
    ///
    /// Never a pointer or host address.
    pub source_object: u64,
}

impl Provenance {
    /// Construct provenance for a synthetic test fixture.
    pub const fn synthetic(instance: u32, object: u64) -> Self {
        Provenance {
            source: FirmwareSource::Synthetic,
            source_instance: instance,
            source_object: object,
        }
    }

    /// Construct provenance for ACPI-like synthetic data.
    pub const fn acpi_like(instance: u32, object: u64) -> Self {
        Provenance {
            source: FirmwareSource::Acpi,
            source_instance: instance,
            source_object: object,
        }
    }

    /// Construct provenance for Device-Tree-like synthetic data.
    pub const fn device_tree_like(instance: u32, object: u64) -> Self {
        Provenance {
            source: FirmwareSource::DeviceTree,
            source_instance: instance,
            source_object: object,
        }
    }

    /// A neutral unknown provenance (use sparingly).
    pub const fn unknown() -> Self {
        Provenance {
            source: FirmwareSource::Unknown(0),
            source_instance: 0,
            source_object: 0,
        }
    }
}

impl fmt::Display for Provenance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}",
            self.source.as_str(),
            self.source_instance,
            self.source_object
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    extern crate std;
    use std::format;

    #[test]
    fn provenance_equality_includes_source() {
        let p1 = Provenance::acpi_like(0, 42);
        let p2 = Provenance::device_tree_like(0, 42);
        assert_ne!(p1, p2);
    }

    #[test]
    fn provenance_display_stable() {
        let p = Provenance::synthetic(1, 0x1000);
        assert_eq!(format!("{}", p), "synth:1:4096");
    }
}
