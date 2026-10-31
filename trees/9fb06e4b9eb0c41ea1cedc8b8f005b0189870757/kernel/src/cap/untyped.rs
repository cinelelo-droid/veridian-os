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
    /// Alignment error.
    #[allow(dead_code)]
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
    /// Create a new Untyped memory region.
    pub fn new(base: PhysAddr, size_bits: u8) -> Self {
        Self {
            base,
            size_bits,
            watermark: 0,
        }
    }

    /// Total size of this untyped region in bytes.
    #[inline]
    pub fn size(&self) -> u64 {
        1u64 << self.size_bits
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
        let total_size = object_size * count as u64;

        // Align watermark up to object alignment
        let aligned_watermark = (self.watermark + object_size - 1) & !(object_size - 1);
        if aligned_watermark + total_size > self.size() {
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

    /// Reset the watermark to zero (used during full revoke).
    /// All previously retyped objects become invalid.
    pub fn reset(&mut self) {
        self.watermark = 0;
    }
}
