//! Boot-image limits and exact reads, independent of UEFI for host testing.
extern crate alloc;
use alloc::vec::Vec;

// Per-file admission limits for the current 256 MiB bringup profile. Admission
// does not promise the remaining firmware heap can satisfy the allocation.
pub const MAX_KERNEL_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_INITRD_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_INITRAMFS_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    NotFound,
    NotRegular,
    Metadata,
    Empty,
    TooLarge,
    Allocation,
    Read,
    UnexpectedEof,
    InvalidReadCount,
}

pub fn checked_size(reported: u64, limit: usize) -> Result<usize, LoadError> {
    if reported == 0 {
        return Err(LoadError::Empty);
    }
    let size = usize::try_from(reported).map_err(|_| LoadError::TooLarge)?;
    if size > limit || size > isize::MAX as usize {
        return Err(LoadError::TooLarge);
    }
    Ok(size)
}

pub(crate) fn allocate(size: usize) -> Result<Vec<u8>, LoadError> {
    let mut data = Vec::new();
    data.try_reserve_exact(size)
        .map_err(|_| LoadError::Allocation)?;
    data.resize(size, 0);
    Ok(data)
}

/// No partial buffer is returned. A short successful read makes progress;
/// zero before the advertised end, an error, or an impossible count refuses.
pub fn load_bounded(
    reported: u64,
    limit: usize,
    mut read: impl FnMut(&mut [u8]) -> Result<usize, LoadError>,
) -> Result<Vec<u8>, LoadError> {
    let size = checked_size(reported, limit)?;
    let mut data = allocate(size)?;
    let mut offset = 0;
    while offset < size {
        let remaining = &mut data[offset..];
        let count = read(remaining)?;
        if count == 0 {
            return Err(LoadError::UnexpectedEof);
        }
        if count > remaining.len() {
            return Err(LoadError::InvalidReadCount);
        }
        offset += count; // count <= size - offset, so this cannot overflow.
    }
    Ok(data)
}
