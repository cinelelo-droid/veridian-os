//! Pure arithmetic bounds validation for IOMMU map/unmap and table allocation.
//!
//! This module contains no `unsafe`, no MMIO, no memory allocation, and no
//! kernel-specific imports. It is intended to be unit-testable on the host
//! (e.g. via `r01a-host`) and reused by the production `IommuManager`.

/// Maximum contiguous table-allocation order the manager will accept.
///
/// `2^9` pages = 512 pages (2 MiB with 4 KiB pages) is far above anything the
/// IOMMU table allocator ever needs, while keeping `1usize << order` and
/// `pages * page_size` comfortably inside `usize`/`u64` without overflow.
pub const MAX_TABLE_ORDER: usize = 9;

/// Four-level Intel VT-d / AMD-Vi IOVAs are 48-bit.
pub const MAX_IOVA_EXCLUSIVE: u64 = 1 << 48;
/// Architectural physical-address width accepted by the DMA paths.
pub const MAX_HPA_EXCLUSIVE: u64 = 1 << 52;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundsError {
    /// Request wrap-around, zero-length, or misalignment.
    AddressOverflow,
    /// Allocation request exceeds the supported table size.
    AllocationTooLarge,
}

/// Validate a DMA map/unmap request range.
///
/// Checks that `len` is non-zero, that `iova`, `hpa` and `len` are all
/// page-aligned, and that `[iova, iova + len)` and `[hpa, hpa + len)` do not
/// wrap around the 64-bit address space.
pub fn validate_map_range(
    iova: u64,
    hpa: u64,
    len: u64,
    page_size: u64,
) -> Result<(), BoundsError> {
    if len == 0 {
        return Err(BoundsError::AddressOverflow);
    }
    if !is_page_aligned(iova, page_size)
        || !is_page_aligned(hpa, page_size)
        || !is_page_aligned(len, page_size)
    {
        return Err(BoundsError::AddressOverflow);
    }
    let iova_end = iova.checked_add(len).ok_or(BoundsError::AddressOverflow)?;
    let hpa_end = hpa.checked_add(len).ok_or(BoundsError::AddressOverflow)?;
    if iova_end > MAX_IOVA_EXCLUSIVE || hpa_end > MAX_HPA_EXCLUSIVE {
        return Err(BoundsError::AddressOverflow);
    }
    Ok(())
}

/// Validate a DMA unmap request range.
///
/// Checks that `len` is non-zero, that `iova` and `len` are page-aligned, and
/// that `[iova, iova + len)` does not wrap around the 64-bit address space.
pub fn validate_unmap_range(iova: u64, len: u64, page_size: u64) -> Result<(), BoundsError> {
    if len == 0 {
        return Err(BoundsError::AddressOverflow);
    }
    if !is_page_aligned(iova, page_size) || !is_page_aligned(len, page_size) {
        return Err(BoundsError::AddressOverflow);
    }
    let iova_end = iova.checked_add(len).ok_or(BoundsError::AddressOverflow)?;
    if iova_end > MAX_IOVA_EXCLUSIVE {
        return Err(BoundsError::AddressOverflow);
    }
    Ok(())
}

/// Compute the total byte count for `2^order` contiguous pages.
///
/// Rejects `order` values that would overflow `usize` on a shift, or whose
/// total byte count overflows `u64` or cannot fit in `usize` on the host
/// platform.
pub fn allocate_table_byte_count(order: usize, page_size: u64) -> Result<usize, BoundsError> {
    if order > MAX_TABLE_ORDER {
        return Err(BoundsError::AllocationTooLarge);
    }
    let pages = 1usize
        .checked_shl(order as u32)
        .ok_or(BoundsError::AllocationTooLarge)?;
    let bytes = (pages as u64)
        .checked_mul(page_size)
        .ok_or(BoundsError::AddressOverflow)?;
    bytes.try_into().map_err(|_| BoundsError::AddressOverflow)
}

/// Compute the IOVA/HPA of `page` (0-indexed) within a range that starts at
/// `base`. Fails closed on multiplication or addition overflow.
pub fn page_address(base: u64, page: u64, page_size: u64) -> Result<u64, BoundsError> {
    let offset = page
        .checked_mul(page_size)
        .ok_or(BoundsError::AddressOverflow)?;
    base.checked_add(offset).ok_or(BoundsError::AddressOverflow)
}

fn is_page_aligned(value: u64, page_size: u64) -> bool {
    value & (page_size - 1) == 0
}
