//! # Untyped Memory
//!
//! Represents a region of raw physical memory that can be "retyped"
//! into typed kernel objects. This is the seL4 model: all physical
//! memory starts as Untyped, and the only way to create kernel objects
//! is by retyping Untyped memory.
//!
//! Key invariant: once a region is retyped, it cannot be reused until
//! the Untyped capability (and all derived caps) are revoked.

use super::capability::CapType;
use crate::mm::address::PhysAddr;

/// R-19-2 §2.3: where this untyped's physical range came from.
/// Determines whether the range may be returned to the PMM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UntypedProvenance {
    /// Allocated from the buddy allocator at exactly `order`.
    /// The untyped may return its range to the PMM when unreferenced.
    PmmOwned { order: u8 },
    /// A firmware/device physical range (MMIO, framebuffer, reserved).
    /// Never returns to the PMM.
    Foreign,
}

/// Untyped Memory — a capability to raw physical memory.
#[derive(Debug, Clone)]
pub struct UntypedMemory {
    /// Base physical address of this untyped region.
    pub(crate) base: PhysAddr,
    /// Size as log2(bytes). E.g., 12 = 4 KiB, 20 = 1 MiB, 30 = 1 GiB.
    size_bits: u8,
    /// Current allocation watermark — next free offset from base.
    /// Monotonically increasing; never decreases until full revoke.
    pub(crate) watermark: u64,
    /// R-19-2 §2.3: provenance of the physical range.
    pub(crate) provenance: UntypedProvenance,
}

/// Result of a retype operation.
#[derive(Debug)]
pub struct RetypeResult {
    /// Physical address of the first retyped object.
    pub phys_base: PhysAddr,
    /// Type of objects created.
    #[allow(dead_code)]
    pub object_type: CapType,
    /// Size of each object (in bytes).
    pub object_size: u64,
    /// Number of objects created.
    pub count: usize,
}

/// Errors from retype operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetypeError {
    /// Not enough space remaining in the Untyped region.
    InsufficientMemory,
    /// Invalid object size bits.
    InvalidSizeBits,
    /// Invalid object type for retype.
    InvalidObjectType,
    /// The untyped's base is not aligned for the requested object class —
    /// an aligned watermark cannot repair a misaligned (foreign) base.
    AlignmentError,
}

impl core::fmt::Display for RetypeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InsufficientMemory => write!(f, "insufficient memory in Untyped region"),
            Self::InvalidSizeBits => write!(f, "invalid size_bits"),
            Self::InvalidObjectType => write!(f, "invalid object type for retype"),
            Self::AlignmentError => write!(f, "alignment error"),
        }
    }
}

impl UntypedMemory {
    /// Create a new PMM-owned Untyped memory region.
    /// The allocation `order` is stored with the object so teardown uses
    /// the exact order the PMM allocated, not a guess from `size_bits`.
    pub fn new_owned(base: PhysAddr, size_bits: u8, order: u8) -> Self {
        Self {
            base,
            size_bits,
            watermark: 0,
            provenance: UntypedProvenance::PmmOwned { order },
        }
    }

    /// Create a new Foreign (firmware/device) Untyped memory region.
    /// Its range is never returned to the PMM.
    pub fn new_foreign(base: PhysAddr, size_bits: u8) -> Self {
        Self {
            base,
            size_bits,
            watermark: 0,
            provenance: UntypedProvenance::Foreign,
        }
    }

    /// Total size of this untyped region in bytes.
    ///
    /// Uses `checked_shl` so that an invalid `size_bits >= 64` returns 0
    /// instead of invoking undefined behaviour (shift by full bit width).
    /// All current callers use `size_bits <= 30`, but the constructors do
    /// not validate `size_bits`, so this is defense-in-depth.
    #[inline]
    pub fn size(&self) -> u64 {
        1u64.checked_shl(self.size_bits as u32).unwrap_or(0)
    }

    /// Remaining free space in bytes.
    #[inline]
    pub fn free_space(&self) -> u64 {
        self.size() - self.watermark
    }

    /// Base physical address.
    #[allow(dead_code)]
    #[inline]
    pub fn base(&self) -> PhysAddr {
        self.base
    }

    /// Size bits (log2 of size).
    #[allow(dead_code)]
    #[inline]
    pub fn size_bits(&self) -> u8 {
        self.size_bits
    }

    /// Provenance of the physical range.
    #[inline]
    pub fn provenance(&self) -> UntypedProvenance {
        self.provenance
    }

    /// Whether this untyped is fully consumed.
    #[allow(dead_code)]
    #[inline]
    pub fn is_exhausted(&self) -> bool {
        self.watermark >= self.size()
    }

    /// Retype this Untyped memory into one or more objects of the given type.
    ///
    /// Advances the watermark by `count * object_size`. The objects are
    /// carved out contiguously from the current watermark position.
    pub fn retype(
        &mut self,
        object_type: CapType,
        object_size_bits: u8,
        count: usize,
    ) -> Result<RetypeResult, RetypeError> {
        if object_type == CapType::Null {
            return Err(RetypeError::InvalidObjectType);
        }
        if object_size_bits > 30 {
            return Err(RetypeError::InvalidSizeBits);
        }

        let object_size = 1u64 << object_size_bits;
        // F-CNODE-1-4: a phys-bearing untyped's base must be page-aligned —
        // `aligned_watermark` only preserves the base's alignment, it can
        // never repair it, and a sub-page (foreign) base would carve
        // sub-page phys objects. Coarser-than-page objects whose phys
        // lands off their own granule are still minted: granule alignment
        // is the MAP layer's refusal (InvalidGpa), never silently clamped.
        if self.base.as_u64() % crate::mm::address::PAGE_SIZE != 0 {
            return Err(RetypeError::AlignmentError);
        }
        // Checked multiply: a `count` whose total size overflows u64 must be
        // rejected rather than wrapping past the space check and corrupting
        // the watermark invariant.
        let total_size = object_size
            .checked_mul(count as u64)
            .ok_or(RetypeError::InsufficientMemory)?;

        // Align watermark up to object alignment
        let aligned_watermark = (self.watermark + object_size - 1) & !(object_size - 1);
        if aligned_watermark
            .checked_add(total_size)
            .map_or(true, |end| end > self.size())
        {
            return Err(RetypeError::InsufficientMemory);
        }

        let phys_base = PhysAddr::new(self.base.as_u64() + aligned_watermark);
        self.watermark = aligned_watermark + total_size;

        Ok(RetypeResult {
            phys_base,
            object_type,
            object_size,
            count,
        })
    }

    /// Reset the watermark to zero — self-test use only
    /// (`cap::mod.rs::self_test`); no production path rewinds a
    /// watermark — revoke relies on `has_live_child_with_parent`
    /// pinning plus object free, never a rewind. All previously
    /// retyped objects become invalid.
    pub fn reset(&mut self) {
        self.watermark = 0;
    }

    /// Orchestra step 1 (docs/design/2026-12-14-reclamacao-untyped.md):
    /// production rewind of a SUB-Untyped whose last child died. Same
    /// arithmetic as `reset`, but only the CAP_SPACE-held caller
    /// `CapabilitySpace::rewind_childless_sub_untypeds` may use it, after
    /// the authoritative `has_live_child_with_parent` scan. Re-carved Frames
    /// are scrubbed at the carve (F-UR-1, `retype_into_slot`).
    pub(crate) fn rewind(&mut self) {
        self.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mm::address::PhysAddr;

    /// Finding #3: `retype` must reject a `count` whose `object_size * count`
    /// overflows u64. Without a checked multiply, the wrapped `total_size`
    /// can slip past the space check and corrupt the watermark invariant.
    /// In debug builds the unchecked multiply panics on overflow, which also
    /// fails this test (the operation must return an error, never panic).
    #[test]
    fn retype_rejects_overflowing_count() {
        // F-UR-5: the guessing `new()` is gone -- the PMM order is stated
        // explicitly (1 MiB = 2^8 pages of 4 KiB above the base granule).
        let mut ut = UntypedMemory::new_owned(PhysAddr::new(0x10_0000), 20, 8); // 1 MiB
        // 2^62 objects of 4 KiB => 2^74 bytes, overflows u64.
        let overflowing_count: usize = 0x4000_0000_0000_0000;
        let res = ut.retype(CapType::Frame, 12, overflowing_count);
        assert!(
            res.is_err(),
            "retype must reject a count whose total size overflows u64"
        );
        // Watermark must be untouched on rejection.
        assert_eq!(ut.watermark, 0);
    }

    /// Finding #12: `size()` must not invoke UB when `size_bits >= 64`.
    /// Without `checked_shl`, `1u64 << 64` is undefined behaviour (shift by
    /// full bit width) and panics in debug mode. With the fix, `size()`
    /// returns 0, and `retype` fails safely with `InsufficientMemory`.
    #[test]
    fn size_does_not_panic_on_invalid_size_bits() {
        let mut ut = UntypedMemory::new_owned(PhysAddr::new(0), 64, 52);
        // Without checked_shl, this line panics in debug mode.
        assert_eq!(ut.size(), 0, "size() must return 0 for invalid size_bits");
        // retype must fail, not panic.
        let res = ut.retype(CapType::Frame, 12, 1);
        assert!(
            res.is_err(),
            "retype must reject when size() is 0 (invalid size_bits)"
        );
        // Watermark must be untouched on rejection.
        assert_eq!(ut.watermark, 0);
    }
}
