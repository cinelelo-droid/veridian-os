//! Borrowed firmware / discovery input boundary.
//!
//! Holds only a slice and opaque source identity. Never stores host
//! virtual addresses, raw pointers, or physical addresses derived from
//! the slice lifetime.

use crate::platform::adapters::error::{AdapterError, Result};
use crate::platform::FirmwareSource;

/// Borrowed bytes from a firmware or discovery source.
///
/// `source_object` is an opaque numeric identifier chosen by the caller
/// (table index, handle tag, etc.). It is **not** a pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdapterInput<'a> {
    source: FirmwareSource,
    source_instance: u32,
    source_object: u64,
    bytes: &'a [u8],
}

impl<'a> AdapterInput<'a> {
    /// Creates a borrowed input boundary.
    ///
    /// Does not copy bytes. Does not record any address of `bytes`.
    pub const fn new(
        source: FirmwareSource,
        source_instance: u32,
        source_object: u64,
        bytes: &'a [u8],
    ) -> Self {
        AdapterInput {
            source,
            source_instance,
            source_object,
            bytes,
        }
    }

    /// Firmware / discovery source kind.
    pub const fn source(&self) -> FirmwareSource {
        self.source
    }

    /// Instance discriminator when multiple sources of the same kind exist.
    pub const fn source_instance(&self) -> u32 {
        self.source_instance
    }

    /// Opaque source-object identifier (not a pointer or address).
    pub const fn source_object(&self) -> u64 {
        self.source_object
    }

    /// Borrowed input bytes.
    pub const fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Length of the borrowed slice as `u64`.
    ///
    /// Returns [`AdapterError::OffsetOverflow`] when the length is not
    /// representable as `u64`. Does not saturate.
    pub fn len(&self) -> Result<u64> {
        u64::try_from(self.bytes.len()).map_err(|_| AdapterError::OffsetOverflow)
    }

    /// True when the borrowed slice is empty.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}
