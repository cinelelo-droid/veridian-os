//! Configurable parse limits capped by hard maxima.

use super::error::{ParseError, ParseErrorKind, SourceLocation};

/// Hard maximum total source bytes.
pub const HARD_MAX_SOURCE_BYTES: u32 = 32_768;
/// Default maximum total source bytes.
pub const DEFAULT_MAX_SOURCE_BYTES: u32 = 16_384;
/// Hard maximum line length in bytes.
pub const HARD_MAX_LINE_BYTES: u16 = 1024;
/// Default maximum line length in bytes.
pub const DEFAULT_MAX_LINE_BYTES: u16 = 512;
/// Hard maximum assignment/table statements.
pub const HARD_MAX_STATEMENTS: u16 = 32;
/// Default maximum statements.
pub const DEFAULT_MAX_STATEMENTS: u16 = 16;

/// Validated parse limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseLimits {
    max_source_bytes: u32,
    max_line_bytes: u16,
    max_statements: u16,
}

impl ParseLimits {
    /// Default profile used by `parse_manifest_default`.
    pub const fn default_profile() -> Self {
        Self {
            max_source_bytes: DEFAULT_MAX_SOURCE_BYTES,
            max_line_bytes: DEFAULT_MAX_LINE_BYTES,
            max_statements: DEFAULT_MAX_STATEMENTS,
        }
    }

    /// Construct limits; rejects zero and values above hard maxima.
    pub fn new(
        max_source_bytes: u32,
        max_line_bytes: u16,
        max_statements: u16,
    ) -> Result<Self, ParseError> {
        if max_source_bytes == 0
            || max_line_bytes == 0
            || max_statements == 0
            || max_source_bytes > HARD_MAX_SOURCE_BYTES
            || max_line_bytes > HARD_MAX_LINE_BYTES
            || max_statements > HARD_MAX_STATEMENTS
        {
            return Err(ParseError::simple(
                ParseErrorKind::InvalidLimits,
                SourceLocation::new(0, 1, 1),
                None,
            ));
        }
        Ok(Self {
            max_source_bytes,
            max_line_bytes,
            max_statements,
        })
    }

    /// Maximum source bytes.
    pub const fn max_source_bytes(self) -> u32 {
        self.max_source_bytes
    }

    /// Maximum line bytes.
    pub const fn max_line_bytes(self) -> u16 {
        self.max_line_bytes
    }

    /// Maximum statements.
    pub const fn max_statements(self) -> u16 {
        self.max_statements
    }
}

impl Default for ParseLimits {
    fn default() -> Self {
        Self::default_profile()
    }
}
