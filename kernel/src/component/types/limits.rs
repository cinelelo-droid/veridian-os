//! Persistent resource primitives with explicit units.
//!
//! - Fixed-width integers only (`u32` / `u64`) — never `usize` as the quantity
//! - Overflow is rejected (checked arithmetic)
//! - [`ByteCount`] is **strictly positive** on all public constructors
//! - Absence of a limit is [`OptionalLimit::Unspecified`], not `u64::MAX`
//! - Offsets (which may be zero) are **not** modeled here; a future distinct
//!   type may be introduced when a consumer exists
//!
//! Policy caps (per-field maxima) are applied by future validation; constructors
//! here optionally accept a `max` argument for early rejection.

use super::error::LimitError;

/// A quantity of bytes (explicit unit: bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ByteCount {
    bytes: u64,
}

impl ByteCount {
    /// Construct a positive byte count (zero rejected).
    pub const fn new(bytes: u64) -> Result<Self, LimitError> {
        if bytes == 0 {
            return Err(LimitError::ZeroNotAllowed);
        }
        Ok(Self { bytes })
    }

    /// Construct if `bytes <= max` and non-zero.
    pub const fn new_capped(bytes: u64, max: u64) -> Result<Self, LimitError> {
        if bytes == 0 {
            return Err(LimitError::ZeroNotAllowed);
        }
        if bytes > max {
            return Err(LimitError::ExceedsMax { value: bytes, max });
        }
        Ok(Self { bytes })
    }

    /// Raw byte quantity (`u64`).
    pub const fn get(self) -> u64 {
        self.bytes
    }

    /// Checked addition.
    pub const fn checked_add(self, other: Self) -> Result<Self, LimitError> {
        match self.bytes.checked_add(other.bytes) {
            Some(v) => Ok(Self { bytes: v }),
            None => Err(LimitError::Overflow),
        }
    }

    /// Reject truncating conversions from wider conceptual values.
    ///
    /// Converts `u128` only if it fits in `u64` and is non-zero.
    pub const fn try_from_u128(value: u128) -> Result<Self, LimitError> {
        if value == 0 {
            return Err(LimitError::ZeroNotAllowed);
        }
        if value > u64::MAX as u128 {
            return Err(LimitError::Overflow);
        }
        Ok(Self {
            bytes: value as u64,
        })
    }
}

/// CPU request in millicores (1000 = one full core equivalent).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MilliCores {
    millicores: u32,
}

impl MilliCores {
    /// One full core in millicores.
    pub const FULL_CORE: u32 = 1000;

    /// Positive millicores only.
    pub const fn new(millicores: u32) -> Result<Self, LimitError> {
        if millicores == 0 {
            return Err(LimitError::ZeroNotAllowed);
        }
        Ok(Self { millicores })
    }

    /// Construct if `millicores <= max` and non-zero.
    pub const fn new_capped(millicores: u32, max: u32) -> Result<Self, LimitError> {
        if millicores == 0 {
            return Err(LimitError::ZeroNotAllowed);
        }
        if millicores > max {
            return Err(LimitError::ExceedsMax {
                value: millicores as u64,
                max: max as u64,
            });
        }
        Ok(Self { millicores })
    }

    /// Raw millicores (`u32`).
    pub const fn get(self) -> u32 {
        self.millicores
    }

    /// Checked addition.
    pub const fn checked_add(self, other: Self) -> Result<Self, LimitError> {
        match self.millicores.checked_add(other.millicores) {
            Some(v) => Ok(Self { millicores: v }),
            None => Err(LimitError::Overflow),
        }
    }
}

/// Bounded positive item/counter (e.g. max connections) — unit: count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemCount {
    count: u32,
}

impl ItemCount {
    /// Positive count only.
    pub const fn new(count: u32) -> Result<Self, LimitError> {
        if count == 0 {
            return Err(LimitError::ZeroNotAllowed);
        }
        Ok(Self { count })
    }

    /// Construct if `count <= max` and non-zero.
    pub const fn new_capped(count: u32, max: u32) -> Result<Self, LimitError> {
        if count == 0 {
            return Err(LimitError::ZeroNotAllowed);
        }
        if count > max {
            return Err(LimitError::ExceedsMax {
                value: count as u64,
                max: max as u64,
            });
        }
        Ok(Self { count })
    }

    /// Raw count (`u32`).
    pub const fn get(self) -> u32 {
        self.count
    }

    /// Checked addition.
    pub const fn checked_add(self, other: Self) -> Result<Self, LimitError> {
        match self.count.checked_add(other.count) {
            Some(v) => Ok(Self { count: v }),
            None => Err(LimitError::Overflow),
        }
    }

    /// Reject silent truncation from `u64`.
    pub const fn try_from_u64(value: u64) -> Result<Self, LimitError> {
        if value == 0 {
            return Err(LimitError::ZeroNotAllowed);
        }
        if value > u32::MAX as u64 {
            return Err(LimitError::Overflow);
        }
        Ok(Self {
            count: value as u32,
        })
    }
}

/// Duration in milliseconds (explicit unit). Included only as a primitive;
/// schema fields that use it arrive in later phases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DurationMillis {
    millis: u64,
}

impl DurationMillis {
    /// Positive duration only.
    pub const fn new(millis: u64) -> Result<Self, LimitError> {
        if millis == 0 {
            return Err(LimitError::ZeroNotAllowed);
        }
        Ok(Self { millis })
    }

    /// Raw milliseconds (`u64`).
    pub const fn get(self) -> u64 {
        self.millis
    }

    /// Checked addition.
    pub const fn checked_add(self, other: Self) -> Result<Self, LimitError> {
        match self.millis.checked_add(other.millis) {
            Some(v) => Ok(Self { millis: v }),
            None => Err(LimitError::Overflow),
        }
    }
}

/// Absence of a limit is distinct from any numeric ceiling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OptionalLimit<T> {
    /// No ceiling declared (policy may still impose one).
    Unspecified,
    /// Explicit finite ceiling.
    Limited(T),
}

impl<T> OptionalLimit<T> {
    /// Returns true when no limit was declared.
    pub const fn is_unspecified(&self) -> bool {
        matches!(self, Self::Unspecified)
    }

    /// Returns a reference to the limit when present.
    pub const fn as_limited(&self) -> Option<&T> {
        match self {
            Self::Unspecified => None,
            Self::Limited(v) => Some(v),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_count_zero_and_overflow() {
        assert!(matches!(ByteCount::new(0), Err(LimitError::ZeroNotAllowed)));
        let a = ByteCount::new(u64::MAX).unwrap();
        assert!(matches!(
            a.checked_add(ByteCount::new(1).unwrap()),
            Err(LimitError::Overflow)
        ));
        assert!(matches!(
            ByteCount::try_from_u128((u64::MAX as u128) + 1),
            Err(LimitError::Overflow)
        ));
    }

    #[test]
    fn millicores_and_item_caps() {
        assert!(MilliCores::new(0).is_err());
        assert_eq!(MilliCores::new(500).unwrap().get(), 500);
        assert!(ItemCount::new_capped(10, 5).is_err());
        assert!(ItemCount::try_from_u64(u32::MAX as u64 + 1).is_err());
    }

    #[test]
    fn optional_limit_distinct_from_max() {
        let unspec: OptionalLimit<ByteCount> = OptionalLimit::Unspecified;
        let limited = OptionalLimit::Limited(ByteCount::new(u64::MAX).unwrap());
        assert!(unspec.is_unspecified());
        assert!(!limited.is_unspecified());
        assert_ne!(unspec, limited);
    }
}
