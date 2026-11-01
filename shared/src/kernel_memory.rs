//! Private boot-memory policy for the current 256 MiB bringup profile.
//!
//! The raw binary does not describe its BSS extent. The linker therefore
//! enforces a 64 MiB image ceiling; the loader owns and maps that entire window,
//! including unused headroom, until shutdown. This is not a reclaimable budget.

pub const PAGE_SIZE: u64 = 4096;
pub const KERNEL_ALIGNMENT: u64 = 2 * 1024 * 1024;
pub const KERNEL_WINDOW_SIZE: u64 = 64 * 1024 * 1024;
pub const KERNEL_PREFERRED_BASE: u64 = 0x20_0000;
pub const KERNEL_VIRT_BASE: u64 = 0xffff_ffff_8000_0000;
pub const IDENTITY_LIMIT: u64 = 1 << 32;
pub const KERNEL_PAGES: usize = (KERNEL_WINDOW_SIZE / PAGE_SIZE) as usize;
// Any page-aligned allocation of this size contains an aligned full window.
pub const FALLBACK_PAGES: usize = KERNEL_PAGES + (KERNEL_ALIGNMENT / PAGE_SIZE) as usize - 1;

const _: () = assert!(KERNEL_WINDOW_SIZE % KERNEL_ALIGNMENT == 0);
const _: () = assert!(KERNEL_WINDOW_SIZE / KERNEL_ALIGNMENT <= 512);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimRequest {
    Preferred { base: u64, pages: usize },
    Below { max_address: u64, pages: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryError {
    Unavailable,
    InvalidAllocation,
    InvalidImage,
    MissingReservation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KernelPlacement {
    pub allocation_start: u64,
    pub allocation_end: u64,
    pub kernel_start: u64,
}

impl KernelPlacement {
    pub fn from_allocation(start: u64, pages: usize) -> Result<Self, MemoryError> {
        let bytes = u64::try_from(pages)
            .ok()
            .and_then(|n| n.checked_mul(PAGE_SIZE))
            .ok_or(MemoryError::InvalidAllocation)?;
        let end = start
            .checked_add(bytes)
            .ok_or(MemoryError::InvalidAllocation)?;
        let kernel_start = start
            .checked_add(KERNEL_ALIGNMENT - 1)
            .ok_or(MemoryError::InvalidAllocation)?
            & !(KERNEL_ALIGNMENT - 1);
        let kernel_end = kernel_start
            .checked_add(KERNEL_WINDOW_SIZE)
            .ok_or(MemoryError::InvalidAllocation)?;
        if start < KERNEL_PREFERRED_BASE
            || start % PAGE_SIZE != 0
            || end > IDENTITY_LIMIT
            || kernel_end > end
        {
            return Err(MemoryError::InvalidAllocation);
        }
        Ok(Self {
            allocation_start: start,
            allocation_end: end,
            kernel_start,
        })
    }
}

/// Each callback is one all-or-nothing firmware AllocatePages call. A failed
/// call owns no pages. No per-page claiming, stale map scan or partial rollback
/// is needed. A successful fallback retains its alignment padding explicitly.
pub fn claim_kernel_memory(
    mut allocate: impl FnMut(ClaimRequest) -> Option<u64>,
) -> Result<KernelPlacement, MemoryError> {
    if let Some(start) = allocate(ClaimRequest::Preferred {
        base: KERNEL_PREFERRED_BASE,
        pages: KERNEL_PAGES,
    }) {
        if start != KERNEL_PREFERRED_BASE {
            return Err(MemoryError::InvalidAllocation);
        }
        return KernelPlacement::from_allocation(start, KERNEL_PAGES);
    }
    let start = allocate(ClaimRequest::Below {
        max_address: IDENTITY_LIMIT - 1,
        pages: FALLBACK_PAGES,
    })
    .ok_or(MemoryError::Unavailable)?;
    KernelPlacement::from_allocation(start, FALLBACK_PAGES)
}

/// Validate the consumer's actual relocated image against the owned window.
/// The caller must pass the complete, bounds-checked explicit reservation list.
pub fn kernel_reservation(
    base: u64,
    file_size: u64,
    linked_size: u64,
    reservations: &[(u64, u64)],
) -> Result<(u64, u64), MemoryError> {
    if file_size == 0 || file_size > linked_size || linked_size > KERNEL_WINDOW_SIZE {
        return Err(MemoryError::InvalidImage);
    }
    let placement = KernelPlacement::from_allocation(base, KERNEL_PAGES)?;
    if !reservations
        .iter()
        .any(|&(s, e)| s <= base && e >= placement.allocation_end)
    {
        return Err(MemoryError::MissingReservation);
    }
    Ok((base, placement.allocation_end))
}
