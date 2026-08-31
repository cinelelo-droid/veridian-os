//! Physical address-space provider for ACPI table discovery.
//!
//! The provider maps firmware physical addresses to borrowed immutable byte
//! slices. It does not perform semantic interpretation and never returns raw
//! pointers or host virtual addresses as identities.

use crate::platform::adapters::error::{AdapterError, Result};

/// Maps firmware physical address ranges to borrowed immutable bytes.
///
/// Contract:
/// - the returned slice is borrowed (no copy of the payload);
/// - bytes remain immutable for the lifetime of the borrow;
/// - implementations must return **at least** `length` bytes when successful;
/// - parsers use only the exact prefix of length `length`;
/// - unmapped ranges yield [`AdapterError::UnmappedPhysicalRange`];
/// - the address is a firmware physical address, not a host pointer.
pub trait AcpiAddressSpace {
    /// Maps `[physical_address, physical_address + length)` if present.
    ///
    /// On success the slice length is ≥ `length`. Callers must not assume
    /// the returned length equals `length`.
    fn map(&self, physical_address: u64, length: u64) -> Result<&[u8]>;
}

/// Maps a physical range and returns exactly `length` bytes.
///
/// Order:
/// 1. validate `physical_address + length` does not overflow;
/// 2. call [`AcpiAddressSpace::map`];
/// 3. convert `length` to `usize` with checked conversion;
/// 4. require `mapped.len() >= requested`;
/// 5. return `&mapped[..requested]`.
///
/// Never slices before validation succeeds.
pub(crate) fn map_exact<A: AcpiAddressSpace + ?Sized>(
    address_space: &A,
    physical_address: u64,
    length: u64,
) -> Result<&[u8]> {
    let _end = physical_address
        .checked_add(length)
        .ok_or(AdapterError::PhysicalAddressOverflow)?;

    let mapped = address_space.map(physical_address, length)?;

    let requested = usize::try_from(length).map_err(|_| AdapterError::PhysicalAddressOverflow)?;

    if mapped.len() < requested {
        return Err(AdapterError::TruncatedPhysicalRange {
            address: physical_address,
            needed: length,
            available: u64::try_from(mapped.len()).map_err(|_| AdapterError::OffsetOverflow)?,
        });
    }

    Ok(&mapped[..requested])
}
