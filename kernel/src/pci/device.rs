use core::fmt;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Bdf {
    pub segment: u16,
    pub bus: u8,
    pub device: u8,
    pub function: u8,
}

impl fmt::Display for Bdf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:04x}:{:02x}:{:02x}.{}",
            self.segment, self.bus, self.device, self.function
        )
    }
}

impl fmt::Debug for Bdf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PciClass {
    pub class_code: u8,
    pub subclass: u8,
    pub prog_if: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarKind {
    Empty,
    Io,
    Memory32,
    Memory64,
    Reserved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PciBar {
    pub index: u8,
    pub raw: u32,
    pub kind: BarKind,
}

/// The standard capability-list walk's product for one enumerated
/// function — the CAP-structure evidence the ECAM read observed
/// (plat-wire). A `None` offset means "not observed": proven-absent
/// only when the walk completed (`list_malformed == false`),
/// unproven otherwise.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PciCapabilityEvidence {
    /// MSI (0x05) cap-header offset within the standard list.
    pub msi_offset: Option<u8>,
    /// MSI-X (0x11) cap-header offset within the standard list.
    pub msix_offset: Option<u8>,
    /// The list walk broke on a malformed link — offsets still name
    /// caps observed before the break, but absence is unproven.
    pub list_malformed: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct PciDevice {
    pub bdf: Bdf,
    pub vendor_id: u16,
    pub device_id: u16,
    pub command: u16,
    pub status: u16,
    pub class: PciClass,
    pub revision_id: u8,
    pub header_type: u8,
    /// Configured secondary/subordinate bus numbers (type-1 header
    /// registers 0x18/0x19) — `Some` only for PCI-to-PCI bridges.
    /// Unconfigured bridges report `secondary == 0`.
    pub secondary_bus: Option<u8>,
    pub subordinate_bus: Option<u8>,
    pub bars: [Option<PciBar>; 6],
    /// The standard-list capability evidence the enumeration's walk
    /// observed — populated by `ecam::read_device`, never fabricated.
    pub capability_evidence: PciCapabilityEvidence,
}

impl PciDevice {
    pub fn is_multifunction(&self) -> bool {
        self.header_type & 0x80 != 0
    }

    pub fn base_header_type(&self) -> u8 {
        self.header_type & 0x7f
    }
}
