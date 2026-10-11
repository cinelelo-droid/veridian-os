//! # Physical Frame Abstraction
//!
//! Represents a 4 KiB-aligned physical memory frame and defines the
//! `FrameAllocator` trait that the Buddy Allocator implements.

use super::address::{PAGE_SIZE, PhysAddr};
use core::fmt;

/// A 4 KiB-aligned physical memory frame.
///
/// This is the fundamental unit of physical memory management.
/// Each frame is exactly one page (4096 bytes).
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PhysFrame {
    start: PhysAddr,
}

#[allow(dead_code)]
impl PhysFrame {
    /// Create a PhysFrame from a start address.
    /// Panics if the address is not 4 KiB-aligned.
    #[inline]
    pub fn from_start_address(addr: PhysAddr) -> Self {
        assert!(
            addr.is_aligned(),
            "PhysFrame address {:#x} not 4KiB-aligned",
            addr.as_u64()
        );
        Self { start: addr }
    }

    /// Create a PhysFrame containing the given address (rounds down).
    #[inline]
    pub fn containing_address(addr: PhysAddr) -> Self {
        Self {
            start: addr.align_down(),
        }
    }

    /// The start (base) address of this frame.
    #[inline]
    pub const fn start_address(self) -> PhysAddr {
        self.start
    }

    /// The frame number (start_address / PAGE_SIZE).
    #[inline]
    pub const fn number(self) -> u64 {
        self.start.as_u64() / PAGE_SIZE
    }

    /// Create a PhysFrame from a frame number.
    /// Refuses a frame number whose start address exceeds the 52-bit
    /// physical-address space: an unchecked multiply wraps past u64
    /// (release builds) and `PhysAddr::new`'s 52-bit mask truncates
    /// anything still in range, so a huge number would silently alias
    /// a low physical page (F-MM-1).
    #[inline]
    pub const fn from_number(n: u64) -> Self {
        let start = match n.checked_mul(PAGE_SIZE) {
            Some(v) if v <= 0x000F_FFFF_FFFF_FFFF => v,
            _ => panic!("PhysFrame::from_number: frame number beyond the 52-bit physical space"),
        };
        Self {
            start: PhysAddr::new(start),
        }
    }

    /// Size of one frame.
    pub const SIZE: u64 = PAGE_SIZE;
}

impl fmt::Debug for PhysFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PhysFrame({:#x})", self.start.as_u64())
    }
}

impl fmt::Display for PhysFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "frame@{:#x}", self.start.as_u64())
    }
}

/// Iterator over a range of physical frames.
#[allow(dead_code)]
pub struct PhysFrameRange {
    current: u64,
    end: u64,
}

#[allow(dead_code)]
impl PhysFrameRange {
    /// Create a new range from start frame number to end frame number (exclusive).
    pub fn new(start: PhysFrame, end: PhysFrame) -> Self {
        Self {
            current: start.number(),
            end: end.number(),
        }
    }

    /// Number of frames in this range.
    pub fn count_frames(&self) -> u64 {
        if self.end > self.current {
            self.end - self.current
        } else {
            0
        }
    }
}

impl Iterator for PhysFrameRange {
    type Item = PhysFrame;

    fn next(&mut self) -> Option<Self::Item> {
        if self.current < self.end {
            let frame = PhysFrame::from_number(self.current);
            self.current += 1;
            Some(frame)
        } else {
            None
        }
    }
}

/// Trait for physical frame allocators.
///
/// The kernel's PMM (Buddy Allocator) implements this trait.
/// Other subsystems use this trait to allocate physical memory
/// without depending on the specific allocator implementation.
#[allow(dead_code)]
pub trait FrameAllocator {
    /// Allocate a single 4 KiB frame.
    fn allocate_frame(&mut self) -> Option<PhysFrame>;

    /// Allocate a single 4 KiB frame with a preferred cache color.
    fn allocate_frame_with_color(&mut self, _color: Option<usize>) -> Option<PhysFrame> {
        self.allocate_frame()
    }

    /// Deallocate a single 4 KiB frame.
    ///
    /// # Safety
    /// The caller must ensure that the frame was previously allocated
    /// and is not currently in use.
    unsafe fn deallocate_frame(&mut self, frame: PhysFrame);

    /// Allocate a contiguous block of `count` frames.
    /// The returned frame is the start of the block.
    fn allocate_contiguous(&mut self, count: usize) -> Option<PhysFrame>;

    /// Deallocate a contiguous block of `count` frames.
    ///
    /// # Safety
    /// The caller must ensure that the block was previously allocated
    /// via `allocate_contiguous` with the same count.
    unsafe fn deallocate_contiguous(&mut self, frame: PhysFrame, count: usize);
}
