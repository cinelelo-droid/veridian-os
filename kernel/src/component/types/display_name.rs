//! Human-facing display name (not identity, not authority).

use super::error::{saturating_observed_len, DisplayNameError};

/// Maximum display name length in bytes.
pub const MAX_DISPLAY_NAME_BYTES: u16 = 96;
/// Minimum display name length in bytes.
pub const MIN_DISPLAY_NAME_BYTES: u16 = 1;

const BUF: usize = 96;

/// Presentation label for a component. Never part of identity or authorization.
#[derive(Clone, Copy, Eq)]
pub struct DisplayName {
    bytes: [u8; BUF],
    len: u8,
}

impl PartialEq for DisplayName {
    fn eq(&self, other: &Self) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl core::fmt::Debug for DisplayName {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("DisplayName").field(&self.as_str()).finish()
    }
}

impl DisplayName {
    /// Validate and store a display name (no normalization).
    pub fn new(input: &str) -> Result<Self, DisplayNameError> {
        let raw = input.as_bytes();
        if raw.is_empty() {
            return Err(DisplayNameError::Empty);
        }
        // Bound check with usize comparison — no narrowing cast for the decision.
        if raw.len() > MAX_DISPLAY_NAME_BYTES as usize {
            let (observed_len, length_saturated) = saturating_observed_len(raw.len());
            return Err(DisplayNameError::TooLong {
                observed_len,
                length_saturated,
                max: MAX_DISPLAY_NAME_BYTES,
            });
        }
        for (i, ch) in input.char_indices() {
            let c = ch as u32;
            // ASCII controls including line breaks U+000A..U+000D and U+000B/U+000C.
            if c <= 0x1f || c == 0x7f {
                return Err(DisplayNameError::ForbiddenAsciiControl {
                    index: i as u16,
                    byte: c as u8,
                });
            }
            // Unicode line breaks beyond ASCII (do not normalize or rewrite).
            if is_forbidden_line_break(c) {
                return Err(DisplayNameError::ForbiddenLineBreak {
                    index: i as u16,
                    code_point: c,
                });
            }
            if is_forbidden_bidi(c) {
                return Err(DisplayNameError::ForbiddenCodePoint {
                    index: i as u16,
                    code_point: c,
                });
            }
        }
        // raw.len() <= 96 after check above.
        let mut bytes = [0u8; BUF];
        bytes[..raw.len()].copy_from_slice(raw);
        Ok(Self {
            bytes,
            len: raw.len() as u8,
        })
    }

    /// Length in bytes.
    pub const fn len(&self) -> u8 {
        self.len
    }

    /// True if empty (never for validated values).
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Byte slice.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len as usize]
    }

    /// UTF-8 str (validated at construction).
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.as_bytes()).expect("DisplayName invariant: validated UTF-8")
    }
}

/// U+0085 NEL, U+2028 LINE SEPARATOR, U+2029 PARAGRAPH SEPARATOR.
///
/// ASCII LF/VT/FF/CR (U+000A..U+000D) are rejected as `ForbiddenAsciiControl`.
fn is_forbidden_line_break(c: u32) -> bool {
    matches!(c, 0x0085 | 0x2028 | 0x2029)
}

fn is_forbidden_bidi(c: u32) -> bool {
    matches!(
        c,
        0x061c | 0x200e | 0x200f | 0x202a..=0x202e | 0x2066..=0x2069
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_plain() {
        let d = DisplayName::new("Example Application").unwrap();
        assert_eq!(d.as_str(), "Example Application");
    }

    #[test]
    fn rejects_controls_and_bidi_exactly() {
        match DisplayName::new("a\nb") {
            Err(DisplayNameError::ForbiddenAsciiControl {
                index: 1,
                byte: b'\n',
            }) => {}
            e => panic!("{e:?}"),
        }
        match DisplayName::new("a\u{0000}b") {
            Err(DisplayNameError::ForbiddenAsciiControl { index: 1, byte: 0 }) => {}
            e => panic!("{e:?}"),
        }
        match DisplayName::new("a\u{202e}b") {
            Err(DisplayNameError::ForbiddenCodePoint {
                index: 1,
                code_point: 0x202e,
            }) => {}
            e => panic!("{e:?}"),
        }
        match DisplayName::new("a\u{2066}b") {
            Err(DisplayNameError::ForbiddenCodePoint {
                index: 1,
                code_point: 0x2066,
            }) => {}
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn rejects_unicode_line_breaks_exactly() {
        // U+0085 NEXT LINE after ASCII
        match DisplayName::new("a\u{0085}b") {
            Err(DisplayNameError::ForbiddenLineBreak {
                index: 1,
                code_point: 0x85,
            }) => {}
            e => panic!("U+0085: {e:?}"),
        }
        // U+2028 LINE SEPARATOR after ASCII
        match DisplayName::new("a\u{2028}b") {
            Err(DisplayNameError::ForbiddenLineBreak {
                index: 1,
                code_point: 0x2028,
            }) => {}
            e => panic!("U+2028: {e:?}"),
        }
        // U+2029 PARAGRAPH SEPARATOR after ASCII
        match DisplayName::new("a\u{2029}b") {
            Err(DisplayNameError::ForbiddenLineBreak {
                index: 1,
                code_point: 0x2029,
            }) => {}
            e => panic!("U+2029: {e:?}"),
        }
        // After multibyte UTF-8 (café = c a f é; é is 2 bytes at index 3)
        match DisplayName::new("caf\u{00e9}\u{0085}") {
            Err(DisplayNameError::ForbiddenLineBreak {
                index: 5,
                code_point: 0x85,
            }) => {}
            e => panic!("U+0085 after multibyte: {e:?}"),
        }
        match DisplayName::new("caf\u{00e9}\u{2028}") {
            Err(DisplayNameError::ForbiddenLineBreak {
                index: 5,
                code_point: 0x2028,
            }) => {}
            e => panic!("U+2028 after multibyte: {e:?}"),
        }
        match DisplayName::new("caf\u{00e9}\u{2029}") {
            Err(DisplayNameError::ForbiddenLineBreak {
                index: 5,
                code_point: 0x2029,
            }) => {}
            e => panic!("U+2029 after multibyte: {e:?}"),
        }
        // Alone
        match DisplayName::new("\u{0085}") {
            Err(DisplayNameError::ForbiddenLineBreak {
                index: 0,
                code_point: 0x85,
            }) => {}
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn rejects_oversized_without_truncation() {
        let s = "x".repeat(97);
        match DisplayName::new(&s) {
            Err(DisplayNameError::TooLong {
                observed_len: 97,
                length_saturated: false,
                max: MAX_DISPLAY_NAME_BYTES,
            }) => {}
            e => panic!("{e:?}"),
        }
    }
}
