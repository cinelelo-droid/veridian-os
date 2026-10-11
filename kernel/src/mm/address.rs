//! # Physical and Virtual Address Types
//!
//! Type-safe wrappers for physical and virtual addresses on x86_64.
//! These prevent accidental mixing of address spaces and provide
//! page-table index extraction for the 4-level paging hierarchy.

use core::fmt;
use core::ops::{Add, AddAssign, Sub, SubAssign};

// ─── Constants ──────────────────────────────────────────────────────────

/// Page size: 4 KiB.
pub const PAGE_SIZE: u64 = 4096;

/// Huge page size: 2 MiB.
pub const HUGE_PAGE_SIZE: u64 = 2 * 1024 * 1024;

/// Gigantic page size: 1 GiB — a PDPT-PS leaf.
pub const GIGANTIC_PAGE_SIZE: u64 = 1024 * 1024 * 1024;

/// Offset added to a physical address to get its Direct Physical Map virtual address.
/// This maps all physical memory starting at the upper half of the address space.
/// Linux uses the same convention.
pub const DIRECT_MAP_OFFSET: u64 = 0xFFFF_8000_0000_0000;

/// Virtual base of the kernel image window (linker `KERNEL_VMA`,
/// `kernel/linker.ld`). Higher-half addresses at or above this base
/// translate by `- KERNEL_VMA`; the band between `DIRECT_MAP_OFFSET`
/// and `KERNEL_VMA` is the Direct Physical Map.
pub const KERNEL_VMA: u64 = 0xFFFF_FFFF_8000_0000;

/// Top of the bootloader's lower-half identity window — the boot page
/// tables identity-map phys `[0, 4 GiB)`; nothing at or above this
/// bound is reachable through an identity pointer, only through the
/// Direct Physical Map (F-BOOT-1-3).
pub const IDENTITY_WINDOW_TOP: u64 = 1 << 32;

// ─── PhysAddr ───────────────────────────────────────────────────────────

/// A physical memory address (up to 52 bits on x86_64).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct PhysAddr(u64);

#[allow(dead_code)]
impl PhysAddr {
    /// Create a new physical address.
    /// Truncates to 52 bits (maximum physical address width).
    #[inline]
    pub const fn new(addr: u64) -> Self {
        Self(addr & 0x000F_FFFF_FFFF_FFFF)
    }

    /// Create a physical address without validation (unchecked).
    #[inline]
    pub const fn new_unchecked(addr: u64) -> Self {
        Self(addr)
    }

    /// Returns the raw u64 value.
    #[inline]
    pub const fn as_u64(self) -> u64 {
        self.0
    }

    /// Returns true if the address is page-aligned (4 KiB).
    #[inline]
    pub const fn is_aligned(self) -> bool {
        self.0 & (PAGE_SIZE - 1) == 0
    }

    /// Returns true if the address is aligned to the given size.
    #[inline]
    pub const fn is_aligned_to(self, align: u64) -> bool {
        self.0 & (align - 1) == 0
    }

    /// Align the address down to the nearest page boundary.
    #[inline]
    pub const fn align_down(self) -> Self {
        Self(self.0 & !(PAGE_SIZE - 1))
    }

    /// Align the address up to the nearest page boundary.
    /// Refuses the wrap honestly: an address within `PAGE_SIZE - 1` of
    /// u64::MAX would round up to 0 (or a low page) under an unchecked
    /// add, silently aliasing the aligned bound to low memory (F-MM-5).
    #[inline]
    pub const fn align_up(self) -> Self {
        match self.0.checked_add(PAGE_SIZE - 1) {
            Some(v) => Self(v & !(PAGE_SIZE - 1)),
            None => panic!("PhysAddr::align_up: round-up overflows the address space"),
        }
    }

    /// Align down to an arbitrary alignment.
    #[inline]
    pub const fn align_down_to(self, align: u64) -> Self {
        Self(self.0 & !(align - 1))
    }

    /// Align up to an arbitrary alignment.
    /// Same wrap refusal as `align_up` (F-MM-5).
    #[inline]
    pub const fn align_up_to(self, align: u64) -> Self {
        match self.0.checked_add(align - 1) {
            Some(v) => Self(v & !(align - 1)),
            None => panic!("PhysAddr::align_up_to: round-up overflows the address space"),
        }
    }

    /// Offset within a 4 KiB page.
    #[inline]
    pub const fn page_offset(self) -> u64 {
        self.0 & (PAGE_SIZE - 1)
    }

    /// Convert to a virtual address via the Direct Physical Map.
    /// This only works after the Direct Physical Map is established by the VMM.
    /// Panics if the addition overflows: an unchecked add wraps past
    /// u64::MAX into a non-canonical low address that is NOT this
    /// physical address's direct-map location (F-MM-2) -- the checked
    /// form `checked_to_virt` is the file's own convention.
    #[inline]
    pub const fn to_virt(self) -> VirtAddr {
        match self.checked_to_virt() {
            Some(v) => v,
            None => panic!("PhysAddr::to_virt: physical address overflows the direct map"),
        }
    }

    /// Same as `to_virt`, but rejects addresses that would overflow the
    /// canonical range.  This is the D10-safe form for code that handles
    /// guest/device-influenced physical addresses.
    #[inline]
    pub const fn checked_to_virt(self) -> Option<VirtAddr> {
        match self.0.checked_add(DIRECT_MAP_OFFSET) {
            Some(v) => Some(VirtAddr::new_unchecked(v)),
            None => None,
        }
    }

    /// Checked addition that preserves the 52-bit physical-address invariant.
    #[inline]
    pub const fn checked_add(self, rhs: u64) -> Option<Self> {
        match self.0.checked_add(rhs) {
            Some(v) if v <= 0x000F_FFFF_FFFF_FFFF => Some(Self(v)),
            _ => None,
        }
    }

    /// Checked subtraction.
    #[inline]
    pub const fn checked_sub(self, rhs: u64) -> Option<Self> {
        match self.0.checked_sub(rhs) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }

    /// Zero address.
    pub const ZERO: Self = Self(0);
}

impl Add<u64> for PhysAddr {
    type Output = Self;
    #[inline]
    fn add(self, rhs: u64) -> Self {
        Self::new(self.0 + rhs)
    }
}

impl AddAssign<u64> for PhysAddr {
    #[inline]
    fn add_assign(&mut self, rhs: u64) {
        *self = *self + rhs;
    }
}

impl Sub<PhysAddr> for PhysAddr {
    type Output = u64;
    #[inline]
    fn sub(self, rhs: PhysAddr) -> u64 {
        self.0 - rhs.0
    }
}

impl Sub<u64> for PhysAddr {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: u64) -> Self {
        Self::new(self.0 - rhs)
    }
}

impl SubAssign<u64> for PhysAddr {
    #[inline]
    fn sub_assign(&mut self, rhs: u64) {
        *self = *self - rhs;
    }
}

impl fmt::Debug for PhysAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PhysAddr({:#x})", self.0)
    }
}

impl fmt::Display for PhysAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:#x}", self.0)
    }
}

impl fmt::LowerHex for PhysAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::LowerHex::fmt(&self.0, f)
    }
}

// ─── VirtAddr ───────────────────────────────────────────────────────────

/// A canonical virtual address on x86_64.
///
/// x86_64 requires virtual addresses to be "canonical": bits 48–63 must be
/// copies of bit 47 (sign-extension). Non-canonical addresses cause a #GP.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct VirtAddr(pub u64);

#[allow(dead_code)]
impl VirtAddr {
    /// Create a new virtual address, enforcing canonical form.
    /// Sign-extends bit 47 through bits 48–63.
    #[inline]
    pub const fn new(addr: u64) -> Self {
        // Sign-extend from bit 47
        let shifted = ((addr << 16) as i64 >> 16) as u64;
        Self(shifted)
    }

    /// Create a virtual address without canonical validation.
    #[inline]
    pub const fn new_unchecked(addr: u64) -> Self {
        Self(addr)
    }

    /// Returns the raw u64 value.
    #[inline]
    pub const fn as_u64(self) -> u64 {
        self.0
    }

    /// Check if this address is in canonical form.
    #[inline]
    pub const fn is_canonical(self) -> bool {
        let upper = self.0 >> 47;
        upper == 0 || upper == 0x1FFFF
    }

    /// Returns true if the address is page-aligned (4 KiB).
    #[inline]
    pub const fn is_aligned(self) -> bool {
        self.0 & (PAGE_SIZE - 1) == 0
    }

    /// Align the address down to the nearest page boundary.
    #[inline]
    pub const fn align_down(self) -> Self {
        Self(self.0 & !(PAGE_SIZE - 1))
    }

    /// Align the address up to the nearest page boundary.
    /// Refuses the wrap honestly: an address within `PAGE_SIZE - 1` of
    /// u64::MAX would round up to 0 under an unchecked add (F-MM-5).
    #[inline]
    pub const fn align_up(self) -> Self {
        match self.0.checked_add(PAGE_SIZE - 1) {
            Some(v) => Self::new(v & !(PAGE_SIZE - 1)),
            None => panic!("VirtAddr::align_up: round-up overflows the address space"),
        }
    }

    /// PML4 index (bits 39–47) — selects entry in the top-level page table.
    #[inline]
    pub const fn pml4_index(self) -> usize {
        ((self.0 >> 39) & 0x1FF) as usize
    }

    /// PDPT index (bits 30–38) — selects entry in the Page Directory Pointer Table.
    #[inline]
    pub const fn pdpt_index(self) -> usize {
        ((self.0 >> 30) & 0x1FF) as usize
    }

    /// PD index (bits 21–29) — selects entry in the Page Directory.
    #[inline]
    pub const fn pd_index(self) -> usize {
        ((self.0 >> 21) & 0x1FF) as usize
    }

    /// PT index (bits 12–20) — selects entry in the Page Table.
    #[inline]
    pub const fn pt_index(self) -> usize {
        ((self.0 >> 12) & 0x1FF) as usize
    }

    /// Offset within a 4 KiB page (bits 0–11).
    #[inline]
    pub const fn page_offset(self) -> u64 {
        self.0 & (PAGE_SIZE - 1)
    }

    /// Convert from a Direct Physical Map address back to physical.
    /// Panics if the address is not within the direct map region.
    /// The panic is now real: the subtraction is checked (F-MM-2), so
    /// a VA below the direct-map base faults here instead of wrapping
    /// to a plausible low physical address -- the `checked_to_phys`
    /// convention, gated at the door.
    #[inline]
    pub const fn to_phys(self) -> PhysAddr {
        match self.checked_to_phys() {
            Some(v) => v,
            None => panic!("VirtAddr::to_phys: address below the direct map base"),
        }
    }

    /// Same as `to_phys`, but returns `None` instead of panicking.  Useful
    /// for recovering from malformed Direct Map addresses without `unwrap`.
    #[inline]
    pub const fn checked_to_phys(self) -> Option<PhysAddr> {
        match self.0.checked_sub(DIRECT_MAP_OFFSET) {
            Some(v) => Some(PhysAddr::new(v)),
            None => None,
        }
    }

    /// Checked addition in the virtual address space.
    #[inline]
    pub const fn checked_add(self, rhs: u64) -> Option<Self> {
        match self.0.checked_add(rhs) {
            Some(v) => Some(Self::new(v)),
            None => None,
        }
    }

    /// Checked subtraction.
    #[inline]
    pub const fn checked_sub(self, rhs: u64) -> Option<Self> {
        match self.0.checked_sub(rhs) {
            Some(v) => Some(Self::new(v)),
            None => None,
        }
    }

    /// Zero address.
    pub const ZERO: Self = Self(0);
}

impl Add<u64> for VirtAddr {
    type Output = Self;
    #[inline]
    fn add(self, rhs: u64) -> Self {
        Self::new(self.0 + rhs)
    }
}

impl AddAssign<u64> for VirtAddr {
    #[inline]
    fn add_assign(&mut self, rhs: u64) {
        *self = *self + rhs;
    }
}

impl Sub<VirtAddr> for VirtAddr {
    type Output = u64;
    #[inline]
    fn sub(self, rhs: VirtAddr) -> u64 {
        self.0 - rhs.0
    }
}

impl Sub<u64> for VirtAddr {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: u64) -> Self {
        Self::new(self.0 - rhs)
    }
}

impl SubAssign<u64> for VirtAddr {
    #[inline]
    fn sub_assign(&mut self, rhs: u64) {
        *self = *self - rhs;
    }
}

impl fmt::Debug for VirtAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VirtAddr({:#x})", self.0)
    }
}

impl fmt::Display for VirtAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:#x}", self.0)
    }
}

impl fmt::LowerHex for VirtAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::LowerHex::fmt(&self.0, f)
    }
}
