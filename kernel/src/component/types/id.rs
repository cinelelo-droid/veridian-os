//! Canonical component and service identifiers.
//!
//! # Grammar (CM-1 / CM-1R1)
//!
//! ```text
//! id      = segment ('.' segment)+
//! segment = letter (letter | digit | hyphen-seq)*
//! letter  = 'a'..'z'
//! digit   = '0'..'9'
//! hyphen-seq = '-' (letter | digit)+
//! ```
//!
//! # Boundedness (mandatory order)
//!
//! 1. Empty check.
//! 2. `input.len() > MAX_ID_LEN as usize` → `TotalTooLong` (**no** cast narrowing,
//!    **no** content scan, **no** copy).
//! 3. Minimum length check.
//! 4. Only then: scan, segment validation, reserved checks, copy into fixed buffer.
//!
//! # Storage
//!
//! Fixed buffer `[u8; 128]` + `u8` length. No `String`, no `alloc`.

use super::error::{observed_len_u32, IdError};

/// Maximum total identifier length in bytes.
pub const MAX_ID_LEN: u16 = 128;
/// Minimum total identifier length in bytes (`a.b`).
pub const MIN_ID_LEN: u16 = 3;
/// Maximum length of a single segment.
pub const MAX_SEGMENT_LEN: u8 = 63;
/// Minimum number of dot-separated segments.
pub const MIN_SEGMENTS: u8 = 2;
/// Maximum number of dot-separated segments.
pub const MAX_SEGMENTS: u8 = 16;

const BUF_LEN: usize = 128;

/// Root namespaces that must never appear as the first segment.
const RESERVED_ROOTS: [&[u8]; 3] = [b"sys", b"kernel", b"localhost"];

/// Multi-segment reserved prefix.
const RESERVED_PREFIX: [&[u8]; 3] = [b"org", b"veridian", b"reserved"];

/// Validated component identity.
///
/// Independent of backend, entrypoint, path, and display name.
#[derive(Clone, Copy, Eq)]
pub struct ComponentId {
    bytes: [u8; BUF_LEN],
    len: u8,
}

/// Validated logical service interface identity.
#[derive(Clone, Copy, Eq)]
pub struct ServiceId {
    bytes: [u8; BUF_LEN],
    len: u8,
}

impl PartialEq for ComponentId {
    fn eq(&self, other: &Self) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl PartialEq for ServiceId {
    fn eq(&self, other: &Self) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

impl PartialOrd for ComponentId {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ComponentId {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.as_bytes().cmp(other.as_bytes())
    }
}

impl PartialOrd for ServiceId {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ServiceId {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.as_bytes().cmp(other.as_bytes())
    }
}

impl core::hash::Hash for ComponentId {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.as_bytes().hash(state);
    }
}

impl core::hash::Hash for ServiceId {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.as_bytes().hash(state);
    }
}

impl core::fmt::Debug for ComponentId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("ComponentId").field(&self.as_str()).finish()
    }
}

impl core::fmt::Debug for ServiceId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("ServiceId").field(&self.as_str()).finish()
    }
}

impl ComponentId {
    /// Parse and validate a component id. Does not normalize; rejects on any mismatch.
    pub fn new(input: &str) -> Result<Self, IdError> {
        let (bytes, len) = validate_id(input.as_bytes())?;
        Ok(Self { bytes, len })
    }

    /// Length in bytes (`u8`; total max is 128).
    pub const fn len(&self) -> u8 {
        self.len
    }

    /// Always false for validated ids (minimum length enforced).
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Canonical byte slice.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len as usize]
    }

    /// Canonical str (ASCII).
    ///
    /// # Panics
    ///
    /// Panics only if the internal invariant is violated (non-UTF-8 after validation).
    /// That is a library bug, never a silent empty identity.
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.as_bytes())
            .expect("ComponentId invariant: validated IDs are ASCII UTF-8")
    }
}

impl ServiceId {
    /// Parse and validate a service id (same grammar as [`ComponentId`]).
    pub fn new(input: &str) -> Result<Self, IdError> {
        let (bytes, len) = validate_id(input.as_bytes())?;
        Ok(Self { bytes, len })
    }

    /// Length in bytes.
    pub const fn len(&self) -> u8 {
        self.len
    }

    /// Always false for validated ids.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Canonical byte slice.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len as usize]
    }

    /// Canonical str (ASCII).
    ///
    /// # Panics
    ///
    /// Panics only on internal invariant violation (see [`ComponentId::as_str`]).
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.as_bytes())
            .expect("ServiceId invariant: validated IDs are ASCII UTF-8")
    }
}

fn validate_id(input: &[u8]) -> Result<([u8; BUF_LEN], u8), IdError> {
    if input.is_empty() {
        return Err(IdError::Empty);
    }

    // Bound check FIRST using usize comparison — no narrowing cast, no content scan.
    if input.len() > MAX_ID_LEN as usize {
        let (observed_len, length_saturated) = observed_len_u32(input.len());
        return Err(IdError::TotalTooLong {
            observed_len,
            length_saturated,
            max: MAX_ID_LEN,
        });
    }

    // Safe: input.len() <= 128.
    if input.len() < MIN_ID_LEN as usize {
        return Err(IdError::TotalTooShort {
            len: input.len() as u16,
            min: MIN_ID_LEN,
        });
    }

    let mut buf = [0u8; BUF_LEN];
    let mut segment_index: u8 = 0;
    let mut segment_start: usize = 0;
    let mut i: usize = 0;
    let mut segments: [[u8; 64]; 16] = [[0; 64]; 16];
    let mut segment_lens: [u8; 16] = [0; 16];

    while i <= input.len() {
        let at_end = i == input.len();
        let is_dot = !at_end && input[i] == b'.';

        if at_end || is_dot {
            let seg_len = i - segment_start;
            if seg_len == 0 {
                return Err(IdError::EmptySegment {
                    segment_index,
                    index: segment_start as u16,
                });
            }
            if seg_len > MAX_SEGMENT_LEN as usize {
                return Err(IdError::SegmentTooLong {
                    segment_index,
                    len: seg_len as u8,
                    max: MAX_SEGMENT_LEN,
                });
            }
            let seg = &input[segment_start..i];
            if seg == b"." || seg == b".." {
                return Err(IdError::DotSegment {
                    segment_index,
                    index: segment_start as u16,
                });
            }
            validate_segment(seg, segment_index, segment_start)?;
            if segment_index as usize >= MAX_SEGMENTS as usize {
                return Err(IdError::TooManySegments {
                    count: segment_index.saturating_add(1),
                    max: MAX_SEGMENTS,
                });
            }
            segments[segment_index as usize][..seg_len].copy_from_slice(seg);
            segment_lens[segment_index as usize] = seg_len as u8;
            segment_index = segment_index.saturating_add(1);
            if segment_index > MAX_SEGMENTS {
                return Err(IdError::TooManySegments {
                    count: segment_index,
                    max: MAX_SEGMENTS,
                });
            }
            if is_dot {
                i += 1;
                segment_start = i;
                if i == input.len() {
                    return Err(IdError::EmptySegment {
                        segment_index,
                        index: segment_start as u16,
                    });
                }
                continue;
            }
            break;
        }

        let b = input[i];
        if !is_allowed_id_byte(b) {
            // Uppercase at segment start is InvalidSegmentStart (must begin with [a-z]).
            if i == segment_start && b.is_ascii_uppercase() {
                return Err(IdError::InvalidSegmentStart {
                    segment_index,
                    index: i as u16,
                    byte: b,
                });
            }
            return Err(IdError::InvalidCharacter {
                index: i as u16,
                byte: b,
            });
        }
        i += 1;
    }

    if segment_index < MIN_SEGMENTS {
        return Err(IdError::TooFewSegments {
            count: segment_index,
            min: MIN_SEGMENTS,
        });
    }

    check_reserved(&segments, &segment_lens, segment_index)?;

    let total = input.len();
    buf[..total].copy_from_slice(input);
    Ok((buf, total as u8))
}

fn is_allowed_id_byte(b: u8) -> bool {
    matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.')
}

/// Validate one segment; `segment_start` is the global byte offset of `seg[0]`.
fn validate_segment(seg: &[u8], segment_index: u8, segment_start: usize) -> Result<(), IdError> {
    if seg.is_empty() {
        return Err(IdError::EmptySegment {
            segment_index,
            index: segment_start as u16,
        });
    }
    let first = seg[0];
    if !first.is_ascii_lowercase() {
        return Err(IdError::InvalidSegmentStart {
            segment_index,
            index: segment_start as u16,
            byte: first,
        });
    }
    let mut i = 1;
    while i < seg.len() {
        let b = seg[i];
        let global = (segment_start + i) as u16;
        if b == b'-' {
            if i + 1 >= seg.len() {
                return Err(IdError::InvalidHyphen { index: global });
            }
            let n = seg[i + 1];
            if !n.is_ascii_lowercase() && !n.is_ascii_digit() {
                // Report the position of the illegal hyphen (or the following bad byte).
                // Contract: index is the hyphen that starts an invalid hyphen-seq.
                return Err(IdError::InvalidHyphen { index: global });
            }
            i += 1;
            continue;
        }
        if b.is_ascii_lowercase() || b.is_ascii_digit() {
            i += 1;
            continue;
        }
        return Err(IdError::InvalidCharacter {
            index: global,
            byte: b,
        });
    }
    Ok(())
}

fn check_reserved(segments: &[[u8; 64]; 16], lens: &[u8; 16], count: u8) -> Result<(), IdError> {
    if count == 0 {
        return Ok(());
    }
    let root = &segments[0][..lens[0] as usize];
    for reserved in RESERVED_ROOTS {
        if root == reserved {
            return Err(IdError::ReservedNamespace);
        }
    }
    if count >= 3 {
        let s0 = &segments[0][..lens[0] as usize];
        let s1 = &segments[1][..lens[1] as usize];
        let s2 = &segments[2][..lens[2] as usize];
        if s0 == RESERVED_PREFIX[0] && s1 == RESERVED_PREFIX[1] && s2 == RESERVED_PREFIX[2] {
            return Err(IdError::ReservedNamespace);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_examples() {
        assert!(ComponentId::new("org.veridian.browser").is_ok());
        assert!(ComponentId::new("org.example.audio.player").is_ok());
        assert!(ServiceId::new("org.veridian.service.audio-output").is_ok());
    }

    #[test]
    fn min_and_max_length() {
        assert!(ComponentId::new("a.b").is_ok());
        let mut buf = [b'x'; 129];
        buf[62] = b'.';
        buf[126] = b'.';
        let s128 = core::str::from_utf8(&buf[..128]).unwrap();
        assert!(ComponentId::new(s128).is_ok());
        buf[128] = b'z';
        let s129 = core::str::from_utf8(&buf[..129]).unwrap();
        assert!(matches!(
            ComponentId::new(s129),
            Err(IdError::TotalTooLong {
                observed_len: 129,
                length_saturated: false,
                max: MAX_ID_LEN
            })
        ));
    }

    #[test]
    fn exact_offsets_underscore_and_double_hyphen() {
        // org.ex_ample — '_' at index 6
        match ComponentId::new("org.ex_ample") {
            Err(IdError::InvalidCharacter {
                index: 6,
                byte: b'_',
            }) => {}
            other => panic!("expected InvalidCharacter at 6, got {other:?}"),
        }
        // org.ex--ample — second hyphen starts invalid seq at index 6
        match ComponentId::new("org.ex--ample") {
            Err(IdError::InvalidHyphen { index: 6 }) => {}
            other => panic!("expected InvalidHyphen at 6, got {other:?}"),
        }
    }

    #[test]
    fn rejects_segment_too_long() {
        let mut buf = [b'b'; 66];
        buf[0] = b'a';
        buf[1] = b'.';
        let s = core::str::from_utf8(&buf).unwrap();
        assert!(matches!(
            ComponentId::new(s),
            Err(IdError::SegmentTooLong { .. })
        ));
    }

    #[test]
    fn rejects_trailing_hyphen_and_double_hyphen() {
        assert!(ComponentId::new("org.example-").is_err());
        assert!(ComponentId::new("org.-example").is_err());
        assert!(ComponentId::new("org.ex--ample").is_err());
        assert!(ComponentId::new("org.audio-output").is_ok());
    }

    #[test]
    fn rejects_uppercase_space_unicode() {
        assert!(ComponentId::new("Org.veridian.browser").is_err());
        assert!(ComponentId::new("org.veridian. browser").is_err());
        assert!(ComponentId::new("org.veridian.café").is_err());
        assert!(ComponentId::new("org.veridian.\u{0430}").is_err());
    }

    #[test]
    fn invalid_segment_start_global_offsets() {
        match ComponentId::new("Org.example") {
            Err(IdError::InvalidSegmentStart {
                segment_index: 0,
                index: 0,
                byte: b'O',
            }) => {}
            other => panic!("expected InvalidSegmentStart at 0, got {other:?}"),
        }
        match ComponentId::new("org.Example") {
            Err(IdError::InvalidSegmentStart {
                segment_index: 1,
                index: 4,
                byte: b'E',
            }) => {}
            other => panic!("expected InvalidSegmentStart at 4, got {other:?}"),
        }
    }

    #[test]
    fn rejects_empty_and_dot_segments() {
        assert!(matches!(
            ComponentId::new("org..browser"),
            Err(IdError::EmptySegment { .. })
        ));
        assert!(matches!(
            ComponentId::new(".org.browser"),
            Err(IdError::EmptySegment { .. })
        ));
        assert!(matches!(
            ComponentId::new("org.browser."),
            Err(IdError::EmptySegment { .. })
        ));
    }

    #[test]
    fn rejects_reserved() {
        assert!(matches!(
            ComponentId::new("sys.foo"),
            Err(IdError::ReservedNamespace)
        ));
        assert!(matches!(
            ComponentId::new("kernel.driver.x"),
            Err(IdError::ReservedNamespace)
        ));
        assert!(matches!(
            ComponentId::new("localhost.service"),
            Err(IdError::ReservedNamespace)
        ));
        assert!(matches!(
            ComponentId::new("org.veridian.reserved.tool"),
            Err(IdError::ReservedNamespace)
        ));
    }

    #[test]
    fn equality_and_ordering() {
        let a = ComponentId::new("org.a").unwrap();
        let b = ComponentId::new("org.b").unwrap();
        assert_eq!(a, ComponentId::new("org.a").unwrap());
        assert!(a < b);
    }

    #[test]
    fn rejects_single_segment() {
        assert!(matches!(
            ComponentId::new("onlyone"),
            Err(IdError::TooFewSegments { .. } | IdError::TotalTooShort { .. })
        ));
    }

    #[test]
    fn as_str_is_identity() {
        let id = ComponentId::new("org.veridian.browser").unwrap();
        assert_eq!(id.as_str(), "org.veridian.browser");
    }
}
