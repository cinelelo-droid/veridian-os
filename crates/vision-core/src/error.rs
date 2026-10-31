//! Typed, allocation-free error values. Every fallible entry point returns one
//! of these; services map them to stable protocol status codes.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisionError {
    EmptyInput,
    Truncated,
    UnsupportedFormat,
    UnsupportedVariant,
    BadMagic,
    BadHeader,
    BadDimensions,
    DimensionsTooLarge,
    BadStride,
    BufferTooSmall,
    ArithmeticOverflow,
    InvalidParameter,
    BadRect,
    TrailingData,
    TooManyRegions,
    ResultTooLarge,
    BudgetExceeded,
    NoGlyphs,
    TooManyGlyphs,
    UnsupportedPixelFormat,
}

impl VisionError {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EmptyInput => "empty input",
            Self::Truncated => "truncated input",
            Self::UnsupportedFormat => "unsupported image format",
            Self::UnsupportedVariant => "unsupported format variant",
            Self::BadMagic => "bad magic bytes",
            Self::BadHeader => "inconsistent or malformed header",
            Self::BadDimensions => "invalid dimensions",
            Self::DimensionsTooLarge => "dimensions exceed configured limits",
            Self::BadStride => "invalid stride",
            Self::BufferTooSmall => "buffer smaller than the declared image",
            Self::ArithmeticOverflow => "size computation overflow",
            Self::InvalidParameter => "invalid algorithm parameter",
            Self::BadRect => "rectangle outside the image or inverted",
            Self::TrailingData => "unexpected trailing bytes",
            Self::TooManyRegions => "region limit exceeded",
            Self::ResultTooLarge => "result exceeds the configured limit",
            Self::BudgetExceeded => "temporary memory budget exceeded",
            Self::NoGlyphs => "no glyphs segmented",
            Self::TooManyGlyphs => "glyph limit exceeded",
            Self::UnsupportedPixelFormat => "unsupported pixel format",
        }
    }
}

impl core::fmt::Display for VisionError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}
