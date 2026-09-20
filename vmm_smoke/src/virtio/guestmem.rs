//! `GuestMem` — the single bounds-checked path into guest RAM (P31-R5).
//!
//! Guest-physical addresses are hostile input (R-LDD-4, EN-03): every
//! accessor computes `gpa + len` with checked arithmetic against the RAM
//! extent and returns a typed [`MemError`]. No raw pointer arithmetic
//! exists anywhere in the transport — the runtime shape is the VMM's own
//! `VSPACE_MAP_FRAME` mapping of the frames it `GMEM_MAP`ped (they are
//! its Frames, §7.3); on host the pins drive it over a test RAM image.
//! Both are flat `&mut [u8]` byte buffers — the map is contiguous in the
//! VMM's VSpace by construction.
//!
//! Device models never hold a `&mut` into guest memory across an exit:
//! accessors take the buffer borrow for the duration of the copy only.

#![forbid(unsafe_code)]

/// Guest-RAM access errors — every off-RAM reach is a named variant.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemError {
    /// `gpa + len` overflowed `u64` (wrapping access — always hostile).
    RangeOverflow { gpa: u64, len: u64 },
    /// `[gpa, gpa + len)` extends past the RAM extent.
    OutOfRange { gpa: u64, len: u64, ram_len: u64 },
    /// `gpa` is not aligned to the access's natural boundary.
    Misaligned { gpa: u64, align: u64 },
}

impl core::fmt::Display for MemError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            // Variant + parameters only; no host addresses.
            Self::RangeOverflow { .. } => write!(f, "guest range wraps u64"),
            Self::OutOfRange { .. } => write!(f, "guest range out of RAM"),
            Self::Misaligned { .. } => write!(f, "guest address misaligned"),
        }
    }
}

/// Little-endian scalar a `GuestMem` can read/write as one object.
///
/// Sealed: only the fixed-width unsigned ints are `LeScalar`. Implementors
/// state their width; `GuestMem` bounds-checks exactly that many bytes.
pub trait LeScalar: Copy {
    /// Byte width of the encoded form.
    const BYTES: usize;
    /// Decode `Self::BYTES` little-endian bytes (slice length checked by caller).
    fn from_le(bytes: &[u8]) -> Self;
    /// Encode into `out` (exactly `Self::BYTES` long).
    fn to_le(self, out: &mut [u8]);
}

macro_rules! impl_le_scalar {
    ($t:ty) => {
        impl LeScalar for $t {
            const BYTES: usize = core::mem::size_of::<$t>();
            fn from_le(bytes: &[u8]) -> Self {
                let mut b = [0u8; core::mem::size_of::<$t>()];
                b.copy_from_slice(bytes);
                <$t>::from_le_bytes(b)
            }
            fn to_le(self, out: &mut [u8]) {
                out.copy_from_slice(&self.to_le_bytes());
            }
        }
    };
}

impl_le_scalar!(u8);
impl_le_scalar!(u16);
impl_le_scalar!(u32);
impl_le_scalar!(u64);

/// A bounds-checked view over one contiguous guest-RAM image.
///
/// `bytes` is the VMM's mapping of the guest's RAM: host pins pass a test
/// image; the runtime passes the `VSPACE_MAP_FRAME` window. Either way the
/// only way in is `check` → the bounds contract is enforced in one place.
#[derive(Debug)]
pub struct GuestMem<'a> {
    bytes: &'a mut [u8],
}

impl<'a> GuestMem<'a> {
    /// Wrap a RAM image. `len` is the guest-RAM size in bytes.
    #[must_use]
    pub fn new(bytes: &'a mut [u8]) -> Self {
        Self { bytes }
    }

    /// Guest RAM extent in bytes.
    #[inline]
    #[must_use]
    pub fn len(&self) -> u64 {
        self.bytes.len() as u64
    }

    /// Empty RAM?
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Validate `[gpa, gpa + len)` against the RAM extent.
    ///
    /// Returns the offset as `usize` on success. `len == 0` succeeds only
    /// when `gpa` is in-RAM or exactly at the end (matches the trait
    /// contract the kernel virtio core documents for empty ranges).
    pub fn check(&self, gpa: u64, len: u64) -> Result<usize, MemError> {
        let end = match gpa.checked_add(len) {
            Some(e) => e,
            None => return Err(MemError::RangeOverflow { gpa, len }),
        };
        if end > self.len() {
            return Err(MemError::OutOfRange {
                gpa,
                len,
                ram_len: self.len(),
            });
        }
        Ok(gpa as usize)
    }

    /// Alignment precondition for typed/object accesses.
    pub fn check_aligned(&self, gpa: u64, len: u64, align: u64) -> Result<usize, MemError> {
        if align > 1 && gpa % align != 0 {
            return Err(MemError::Misaligned { gpa, align });
        }
        self.check(gpa, len)
    }

    /// Copy `dst.len()` bytes out of guest RAM starting at `gpa`.
    pub fn copy_out(&self, gpa: u64, dst: &mut [u8]) -> Result<(), MemError> {
        let off = self.check(gpa, dst.len() as u64)?;
        dst.copy_from_slice(&self.bytes[off..off + dst.len()]);
        Ok(())
    }

    /// Copy `src.len()` bytes into guest RAM starting at `gpa`.
    ///
    /// On `Err` nothing is written — the check precedes the copy.
    pub fn copy_in(&mut self, gpa: u64, src: &[u8]) -> Result<(), MemError> {
        let off = self.check(gpa, src.len() as u64)?;
        self.bytes[off..off + src.len()].copy_from_slice(src);
        Ok(())
    }

    /// Read one little-endian object (aligned to its natural width).
    pub fn read_obj<T: LeScalar>(&self, gpa: u64) -> Result<T, MemError> {
        let off = self.check_aligned(gpa, T::BYTES as u64, T::BYTES as u64)?;
        Ok(T::from_le(&self.bytes[off..off + T::BYTES]))
    }

    /// Read one little-endian object with no alignment requirement.
    ///
    /// Used for the descriptor table: spec mandates 16-byte alignment of the
    /// table base, but individual entries are validated structurally, so a
    /// misaligned read would only mean a bad queue layout — surfaced by the
    /// caller as `VirtqError`, not hidden here.
    pub fn read_obj_unaligned<T: LeScalar>(&self, gpa: u64) -> Result<T, MemError> {
        let off = self.check(gpa, T::BYTES as u64)?;
        Ok(T::from_le(&self.bytes[off..off + T::BYTES]))
    }

    /// Write one little-endian object (aligned to its natural width).
    pub fn write_obj<T: LeScalar>(&mut self, gpa: u64, value: T) -> Result<(), MemError> {
        let off = self.check_aligned(gpa, T::BYTES as u64, T::BYTES as u64)?;
        value.to_le(&mut self.bytes[off..off + T::BYTES]);
        Ok(())
    }

    /// Write one little-endian object with no alignment requirement.
    pub fn write_obj_unaligned<T: LeScalar>(&mut self, gpa: u64, value: T) -> Result<(), MemError> {
        let off = self.check(gpa, T::BYTES as u64)?;
        value.to_le(&mut self.bytes[off..off + T::BYTES]);
        Ok(())
    }
}
