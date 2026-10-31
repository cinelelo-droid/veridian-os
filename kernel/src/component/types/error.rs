//! Structured, deterministic errors for fundamental types.
//!
//! Core errors do **not** implement `std::error::Error`. Tooling may add adapters
//! later. Display is available under `#[cfg(feature = "alloc")]` is intentionally
//! **not** required — a minimal `Debug` + category code is enough for `no_std`.

/// Category codes shared across error kinds (stable for tests and logging).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum ErrorCategory {
    /// Empty input where a non-empty value is required.
    Empty = 1,
    /// Total length outside allowed bounds.
    InvalidLength = 2,
    /// Byte not permitted by the grammar.
    InvalidCharacter = 3,
    /// Segment structure violated (empty, leading hyphen, `.` / `..`, etc.).
    InvalidSegment = 4,
    /// Namespace is on the reserved list.
    ReservedNamespace = 5,
    /// Version text or fields are malformed.
    InvalidVersion = 6,
    /// Arithmetic overflow or out-of-range numeric field.
    Overflow = 7,
    /// Closed enum discriminant or name not recognized.
    UnknownValue = 8,
    /// Combination reserved for a future contract (e.g. wasm backend).
    ReservedCombination = 9,
    /// Zero used where a positive quantity is required.
    ZeroNotAllowed = 10,
}

/// Errors from identifier parsing/construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IdError {
    /// Input was empty.
    Empty,
    /// Total length exceeded the maximum.
    ///
    /// `observed_len` is the true input length when it fits in `u32`; if the
    /// platform length exceeds `u32::MAX`, `observed_len` is `u32::MAX` and
    /// `length_saturated` is `true`. The error never claims a giant input was
    /// only `max` bytes long.
    TotalTooLong {
        /// Observed length in bytes (saturated at `u32::MAX` if needed).
        observed_len: u32,
        /// True when `observed_len` was saturated to `u32::MAX`.
        length_saturated: bool,
        /// Configured maximum.
        max: u16,
    },
    /// Total length below the minimum.
    ///
    /// Only emitted after the oversized check; `len` always fits in `u16`.
    TotalTooShort {
        /// Observed length in bytes.
        len: u16,
        /// Configured minimum.
        min: u16,
    },
    /// A segment exceeded the per-segment maximum.
    SegmentTooLong {
        /// Segment index (0-based).
        segment_index: u8,
        /// Observed segment length.
        len: u8,
        /// Maximum segment length.
        max: u8,
    },
    /// Fewer than the minimum number of segments.
    TooFewSegments {
        /// Observed segment count.
        count: u8,
        /// Minimum required.
        min: u8,
    },
    /// More than the maximum number of segments.
    TooManySegments {
        /// Observed segment count.
        count: u8,
        /// Maximum allowed.
        max: u8,
    },
    /// Empty segment (e.g. consecutive dots or leading/trailing slash).
    EmptySegment {
        /// Segment index (0-based); empty slot after N complete segments has index N.
        segment_index: u8,
        /// Byte offset of the empty slot (e.g. the `/` that opens it, or end slash).
        index: u16,
    },
    /// Segment is `.` or `..`.
    DotSegment {
        /// Segment index (0-based).
        segment_index: u8,
        /// Byte offset of the first byte of the segment.
        index: u16,
    },
    /// Byte not in the allowed ASCII set for the current position.
    InvalidCharacter {
        /// Byte offset in the input.
        index: u16,
        /// Offending byte.
        byte: u8,
    },
    /// Segment must start with `[a-z]`.
    InvalidSegmentStart {
        /// Segment index (0-based).
        segment_index: u8,
        /// Global byte offset of the segment start in the full id input.
        index: u16,
        /// Offending byte if any.
        byte: u8,
    },
    /// Hyphen at end of segment or doubled incorrectly.
    InvalidHyphen {
        /// Byte offset in the input.
        index: u16,
    },
    /// First segment or prefix is reserved.
    ReservedNamespace,
}

impl IdError {
    /// Stable category for this error.
    pub const fn category(self) -> ErrorCategory {
        match self {
            Self::Empty => ErrorCategory::Empty,
            Self::TotalTooLong { .. } | Self::TotalTooShort { .. } => ErrorCategory::InvalidLength,
            Self::SegmentTooLong { .. } => ErrorCategory::InvalidLength,
            Self::TooFewSegments { .. } | Self::TooManySegments { .. } => {
                ErrorCategory::InvalidSegment
            }
            Self::EmptySegment { .. }
            | Self::DotSegment { .. }
            | Self::InvalidSegmentStart { .. }
            | Self::InvalidHyphen { .. } => ErrorCategory::InvalidSegment,
            Self::InvalidCharacter { .. } => ErrorCategory::InvalidCharacter,
            Self::ReservedNamespace => ErrorCategory::ReservedNamespace,
        }
    }
}

/// Errors from version parsing/construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VersionError {
    /// Empty input.
    Empty,
    /// Malformed version text.
    Malformed,
    /// Leading zeros in a numeric component (e.g. `01.0.0`).
    LeadingZero,
    /// Numeric component exceeded the allowed maximum.
    ComponentOverflow,
    /// Pre-release identifier invalid.
    InvalidPrerelease,
    /// Build metadata present but not accepted by this phase.
    BuildMetadataNotAllowed,
    /// Unexpected character at offset.
    InvalidCharacter {
        /// Byte offset.
        index: u16,
        /// Offending byte.
        byte: u8,
    },
    /// Version text longer than allowed.
    ///
    /// `observed_len` is the true input length when it fits in `u32`; if larger,
    /// `observed_len` is `u32::MAX` and `length_saturated` is `true`. Emitted
    /// **before** any content inspection (`contains`, `split`, etc.).
    TooLong {
        /// Observed length in bytes (saturated at `u32::MAX` if needed).
        observed_len: u32,
        /// True when `observed_len` was saturated to `u32::MAX`.
        length_saturated: bool,
        /// Configured maximum for this version kind.
        max: u16,
    },
}

/// Convert a platform `usize` length into a fixed-width observed length for errors.
///
/// If `len > u32::MAX`, returns `(u32::MAX, true)`.
///
/// Alias of the CM-1 helper used by CM-2A types (`DisplayName`, symbols, paths).
#[inline]
pub const fn observed_len_u32(len: usize) -> (u32, bool) {
    saturating_observed_len(len)
}

/// Bounded observed length for oversized-input errors (no narrowing of the bound check).
///
/// | `len` | result |
/// |-------|--------|
/// | `<= u32::MAX` | `(len as u32, false)` |
/// | `> u32::MAX` | `(u32::MAX, true)` |
#[inline]
pub const fn saturating_observed_len(len: usize) -> (u32, bool) {
    if len > u32::MAX as usize {
        (u32::MAX, true)
    } else {
        (len as u32, false)
    }
}

/// Errors from [`super::DisplayName`] construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DisplayNameError {
    /// Empty input.
    Empty,
    /// Longer than [`super::MAX_DISPLAY_NAME_BYTES`].
    TooLong {
        /// Observed length (saturated at `u32::MAX` if needed).
        observed_len: u32,
        /// True when saturated.
        length_saturated: bool,
        /// Configured maximum.
        max: u16,
    },
    /// Forbidden ASCII control / DEL.
    ForbiddenAsciiControl {
        /// UTF-8 byte offset.
        index: u16,
        /// Offending ASCII byte.
        byte: u8,
    },
    /// Forbidden Unicode code point (e.g. bidi controls).
    ForbiddenCodePoint {
        /// UTF-8 byte offset of the start of the scalar.
        index: u16,
        /// Full Unicode scalar value.
        code_point: u32,
    },
    /// Forbidden Unicode line break (distinct from bidi controls).
    ///
    /// Contract covers: U+000A, U+000B, U+000C, U+000D (via ASCII control path),
    /// plus U+0085 (NEL), U+2028 (LINE SEPARATOR), U+2029 (PARAGRAPH SEPARATOR).
    ForbiddenLineBreak {
        /// UTF-8 byte offset of the start of the scalar.
        index: u16,
        /// Full Unicode scalar value (`0x85`, `0x2028`, or `0x2029`).
        code_point: u32,
    },
}

impl DisplayNameError {
    /// Stable category.
    pub const fn category(self) -> ErrorCategory {
        match self {
            Self::Empty => ErrorCategory::Empty,
            Self::TooLong { .. } => ErrorCategory::InvalidLength,
            Self::ForbiddenAsciiControl { .. }
            | Self::ForbiddenCodePoint { .. }
            | Self::ForbiddenLineBreak { .. } => ErrorCategory::InvalidCharacter,
        }
    }
}

/// Errors from assembling a [`super::SourceManifest`] via structured parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceManifestError {
    /// Schema is not exactly `1.0`.
    UnsupportedManifestVersion,
    /// Backend and entrypoint kind are incompatible.
    BackendEntrypointMismatch,
}

impl VersionError {
    /// Stable category for this error.
    pub const fn category(self) -> ErrorCategory {
        match self {
            Self::Empty => ErrorCategory::Empty,
            Self::Malformed | Self::LeadingZero | Self::InvalidPrerelease => {
                ErrorCategory::InvalidVersion
            }
            Self::ComponentOverflow => ErrorCategory::Overflow,
            Self::BuildMetadataNotAllowed => ErrorCategory::ReservedCombination,
            Self::InvalidCharacter { .. } => ErrorCategory::InvalidCharacter,
            Self::TooLong { .. } => ErrorCategory::InvalidLength,
        }
    }
}

/// Errors from closed enum parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnumError {
    /// Unknown numeric discriminant.
    UnknownDiscriminant {
        /// Provided value.
        value: u16,
    },
    /// Unknown textual name.
    UnknownName,
    /// Empty name.
    Empty,
}

impl EnumError {
    /// Stable category for this error.
    pub const fn category(self) -> ErrorCategory {
        match self {
            Self::UnknownDiscriminant { .. } | Self::UnknownName => ErrorCategory::UnknownValue,
            Self::Empty => ErrorCategory::Empty,
        }
    }
}

/// Errors from resource limit construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LimitError {
    /// Zero is not permitted for this quantity.
    ZeroNotAllowed,
    /// Addition or conversion would overflow.
    Overflow,
    /// Value exceeds a configured maximum.
    ExceedsMax {
        /// Observed value (low 64 bits if wider types ever appear).
        value: u64,
        /// Configured maximum.
        max: u64,
    },
}

impl LimitError {
    /// Stable category for this error.
    pub const fn category(self) -> ErrorCategory {
        match self {
            Self::ZeroNotAllowed => ErrorCategory::ZeroNotAllowed,
            Self::Overflow | Self::ExceedsMax { .. } => ErrorCategory::Overflow,
        }
    }
}
