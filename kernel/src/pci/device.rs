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
}

impl PciDevice {
    pub fn is_multifunction(&self) -> bool {
        self.header_type & 0x80 != 0
    }

    pub fn base_header_type(&self) -> u8 {
        self.header_type & 0x7f
    }
}
