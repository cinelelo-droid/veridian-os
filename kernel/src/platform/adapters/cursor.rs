//! Safe, endian-aware binary cursor over a borrowed byte slice.
//!
//! Rules:
//! - all arithmetic is checked;
//! - reads never leave the slice;
//! - failed operations leave `position` unchanged;
//! - no `unsafe`, transmute, or host-endian loads.

use crate::platform::adapters::error::{AdapterError, Result};

// All supported targets have pointer widths ≤ 64 bits, so `usize`→`u64`
// conversions for public offsets are lossless.
const _: () = assert!(usize::BITS <= 64);

/// Cursor over borrowed bytes with an explicit byte position.
///
/// The internal `usize` position addresses only the Rust slice; public
/// offsets are exposed as `u64` so ranges above 4 GiB remain representable
/// on 64-bit hosts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ByteCursor<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> ByteCursor<'a> {
    /// Creates a cursor at offset 0 over `bytes`.
    pub const fn new(bytes: &'a [u8]) -> Self {
        ByteCursor { bytes, position: 0 }
    }

    /// Current absolute offset from the start of the slice, as `u64`.
    ///
    /// Lossless on all targets with `usize::BITS <= 64` (enforced above).
    pub fn position(&self) -> u64 {
        self.position as u64
    }

    /// Number of unread bytes remaining, as `u64`.
    ///
    /// Lossless on all targets with `usize::BITS <= 64` (enforced above).
    pub fn remaining(&self) -> u64 {
        // Invariant: position <= bytes.len() after successful operations and
        // at construction; failed ops leave position unchanged.
        (self.bytes.len() - self.position) as u64
    }

    /// True when no bytes remain.
    pub fn is_empty(&self) -> bool {
        self.position >= self.bytes.len()
    }

    fn fail_truncated(&self, needed: u64) -> AdapterError {
        let remaining = self.remaining();
        AdapterError::TruncatedInput {
            offset: self.position(),
            needed,
            remaining,
        }
    }

    fn checked_end(&self, length: u64) -> Result<usize> {
        let length_usize = usize::try_from(length).map_err(|_| AdapterError::OffsetOverflow)?;
        let end = self
            .position
            .checked_add(length_usize)
            .ok_or(AdapterError::OffsetOverflow)?;
        if end > self.bytes.len() {
            return Err(self.fail_truncated(length));
        }
        Ok(end)
    }

    /// Takes the next `length` bytes without copying; advances on success.
    ///
    /// On failure the cursor position is unchanged.
    pub fn take(&mut self, length: u64) -> Result<&'a [u8]> {
        let end = self.checked_end(length)?;
        let start = self.position;
        let slice = &self.bytes[start..end];
        self.position = end;
        Ok(slice)
    }

    /// Skips the next `length` bytes. Failure leaves the position unchanged.
    pub fn skip(&mut self, length: u64) -> Result<()> {
        let end = self.checked_end(length)?;
        self.position = end;
        Ok(())
    }

    /// Reads one byte.
    pub fn read_u8(&mut self) -> Result<u8> {
        let bytes = self.take(1)?;
        Ok(bytes[0])
    }

    /// Reads a little-endian `u16`.
    pub fn read_u16_le(&mut self) -> Result<u16> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// Reads a big-endian `u16`.
    pub fn read_u16_be(&mut self) -> Result<u16> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    /// Reads a little-endian `u32`.
    pub fn read_u32_le(&mut self) -> Result<u32> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Reads a big-endian `u32`.
    pub fn read_u32_be(&mut self) -> Result<u32> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Reads a little-endian `u64`.
    pub fn read_u64_le(&mut self) -> Result<u64> {
        let bytes = self.take(8)?;
        Ok(u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    /// Reads a big-endian `u64`.
    pub fn read_u64_be(&mut self) -> Result<u64> {
        let bytes = self.take(8)?;
        Ok(u64::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    /// Advances the cursor to the next multiple of `alignment`.
    ///
    /// `alignment == 0` yields [`AdapterError::InvalidLength`].
    /// Alignment need not be a power of two. Failure leaves position unchanged.
    pub fn align_forward(&mut self, alignment: u64) -> Result<()> {
        if alignment == 0 {
            return Err(AdapterError::InvalidLength);
        }
        let pos = self.position();
        let rem = pos % alignment;
        if rem == 0 {
            return Ok(());
        }
        let pad = alignment - rem;
        self.skip(pad)
    }

    /// Takes a NUL-terminated byte string without requiring UTF-8.
    ///
    /// On success returns the bytes before the NUL and advances past the NUL.
    /// On failure the cursor position is unchanged. Absence of a terminator
    /// yields [`AdapterError::UnterminatedInputString`], not
    /// [`AdapterError::InvalidEncoding`].
    pub fn take_nul_terminated(&mut self) -> Result<&'a [u8]> {
        let start = self.position;
        let rest = &self.bytes[start..];
        let Some(nul_rel) = rest.iter().position(|&b| b == 0) else {
            return Err(AdapterError::UnterminatedInputString {
                offset: self.position(),
            });
        };
        let end = start + nul_rel;
        let slice = &self.bytes[start..end];
        // Advance past the NUL.
        self.position = end + 1;
        Ok(slice)
    }
}
