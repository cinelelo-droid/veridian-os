//! Read-only PCI configuration space access contracts (P2-R7).
//!
//! Defines BDF locations, bounded configuration requests, and a
//! monomorphized read-only access trait. No write, probe, or
//! read-modify-write surface is provided.

use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::adapters::pci_dma::PciConfigLayout;
use crate::platform::attributes::DeviceLocator;

// ---------------------------------------------------------------------------
// PCI location (BDF)
// ---------------------------------------------------------------------------

/// Stable PCI segment/bus/device/function location.
///
/// Validated at construction: `device <= 31`, `function <= 7`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PciLocation {
    segment: u16,
    bus: u8,
    device: u8,
    function: u8,
}

impl PciLocation {
    /// Constructs a validated PCI location.
    ///
    /// Rejects `device > 31` or `function > 7`.
    pub fn try_new(segment: u16, bus: u8, device: u8, function: u8) -> Result<Self> {
        if device > 31 || function > 7 {
            return Err(AdapterError::InvalidPciLocation {
                segment,
                bus,
                device,
                function,
            });
        }
        Ok(PciLocation {
            segment,
            bus,
            device,
            function,
        })
    }

    /// PCI segment group.
    pub const fn segment(self) -> u16 {
        self.segment
    }

    /// Bus number within the segment.
    pub const fn bus(self) -> u8 {
        self.bus
    }

    /// Device number (0..=31).
    pub const fn device(self) -> u8 {
        self.device
    }

    /// Function number (0..=7).
    pub const fn function(self) -> u8 {
        self.function
    }

    /// Converts this location into a model [`DeviceLocator::Pci`].
    pub const fn locator(self) -> DeviceLocator {
        DeviceLocator::Pci {
            segment: self.segment,
            bus: self.bus,
            device: self.device,
            function: self.function,
        }
    }
}

// ---------------------------------------------------------------------------
// Configuration request
// ---------------------------------------------------------------------------

/// A checked read request against PCI configuration space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PciConfigRequest {
    location: PciLocation,
    layout: PciConfigLayout,
    offset: u16,
}

impl PciConfigRequest {
    /// Constructs a request with layout-bounded offset.
    ///
    /// CAM: `offset < 256`. ECAM: `offset < 4096`.
    ///
    /// P2-R7 only consumes the standard configuration area `0x000..=0x0FF`;
    /// extended capability space remains deferred even on ECAM hosts.
    pub fn try_new(location: PciLocation, layout: PciConfigLayout, offset: u16) -> Result<Self> {
        let max = match layout {
            PciConfigLayout::Cam => 256u16,
            PciConfigLayout::Ecam => 4096u16,
        };
        if offset >= max {
            return Err(AdapterError::InvalidPciConfigOffset {
                offset,
                length: 0,
                layout,
            });
        }
        Ok(PciConfigRequest {
            location,
            layout,
            offset,
        })
    }

    /// Target PCI location.
    pub const fn location(self) -> PciLocation {
        self.location
    }

    /// Configuration access layout.
    pub const fn layout(self) -> PciConfigLayout {
        self.layout
    }

    /// Byte offset within the configuration space.
    pub const fn offset(self) -> u16 {
        self.offset
    }
}

// ---------------------------------------------------------------------------
// Read-only access trait
// ---------------------------------------------------------------------------

/// Read-only PCI configuration space access.
///
/// Implementors must:
/// 1. Fully fill `buffer` or return an error;
/// 2. Present little-endian multi-byte values as raw LE bytes;
/// 3. Reject ranges that exceed the configuration space;
/// 4. Observe a stable snapshot for the duration of one enumeration call;
/// 5. Never convert hardware errors into fabricated `0xFF` fills;
/// 6. Represent absent functions via observed Vendor ID (`0xFFFF`);
/// 7. Generate no side effects (no writes, no probes that mutate state).
///
/// There is intentionally no `write`, `modify`, `probe`, or `set` surface.
pub trait PciConfigAccess {
    /// Reads `buffer.len()` bytes starting at `request.offset()` into `buffer`.
    fn read(&self, request: PciConfigRequest, buffer: &mut [u8]) -> Result<()>;
}

// ---------------------------------------------------------------------------
// Typed read helpers (internal to adapters crate)
// ---------------------------------------------------------------------------

/// Returns the exclusive upper bound of the configuration space for `layout`.
pub(crate) const fn layout_config_limit(layout: PciConfigLayout) -> u16 {
    match layout {
        PciConfigLayout::Cam => 256,
        PciConfigLayout::Ecam => 4096,
    }
}

/// Validates that `[offset, offset + length)` fits in the layout space.
pub(crate) fn validate_config_range(
    layout: PciConfigLayout,
    offset: u16,
    length: u16,
) -> Result<()> {
    let limit = layout_config_limit(layout);
    let end = offset
        .checked_add(length)
        .ok_or(AdapterError::InvalidPciConfigOffset {
            offset,
            length,
            layout,
        })?;
    if end > limit {
        return Err(AdapterError::InvalidPciConfigOffset {
            offset,
            length,
            layout,
        });
    }
    Ok(())
}

/// Reads an exact byte slice from configuration space.
pub(crate) fn read_exact<A: PciConfigAccess>(
    access: &A,
    location: PciLocation,
    layout: PciConfigLayout,
    offset: u16,
    buffer: &mut [u8],
) -> Result<()> {
    let length = u16::try_from(buffer.len()).map_err(|_| AdapterError::InvalidLength)?;
    validate_config_range(layout, offset, length)?;
    let request = PciConfigRequest::try_new(location, layout, offset)?;
    // Request constructor only checks offset < limit; re-validate full range.
    validate_config_range(layout, offset, length)?;
    access.read(request, buffer)
}

/// Reads one byte from configuration space.
pub(crate) fn read_u8<A: PciConfigAccess>(
    access: &A,
    location: PciLocation,
    layout: PciConfigLayout,
    offset: u16,
) -> Result<u8> {
    let mut buf = [0u8; 1];
    read_exact(access, location, layout, offset, &mut buf)?;
    Ok(buf[0])
}

/// Reads a little-endian `u16` from an even configuration offset.
pub(crate) fn read_u16_le<A: PciConfigAccess>(
    access: &A,
    location: PciLocation,
    layout: PciConfigLayout,
    offset: u16,
) -> Result<u16> {
    if !offset.is_multiple_of(2) {
        return Err(AdapterError::MisalignedPciConfigRead { offset, width: 2 });
    }
    let mut buf = [0u8; 2];
    read_exact(access, location, layout, offset, &mut buf)?;
    Ok(u16::from_le_bytes(buf))
}

/// Reads a little-endian `u32` from a 4-byte-aligned configuration offset.
pub(crate) fn read_u32_le<A: PciConfigAccess>(
    access: &A,
    location: PciLocation,
    layout: PciConfigLayout,
    offset: u16,
) -> Result<u32> {
    if !offset.is_multiple_of(4) {
        return Err(AdapterError::MisalignedPciConfigRead { offset, width: 4 });
    }
    let mut buf = [0u8; 4];
    read_exact(access, location, layout, offset, &mut buf)?;
    Ok(u32::from_le_bytes(buf))
}

// ---------------------------------------------------------------------------
// BAR kind (shared with enumeration evidence)
// ---------------------------------------------------------------------------

/// Assigned BAR encoding kind observed in a read-only snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PciBarKind {
    /// I/O space BAR (`raw & 1 == 1`).
    Io,
    /// 32-bit memory BAR.
    Memory32,
    /// 64-bit memory BAR (consumes the following BAR register).
    Memory64,
}
