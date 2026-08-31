//! Component and manifest (schema) versions.
//!
//! # ComponentVersion (CM-1R1 closed contract)
//!
//! Canonical SemVer subset:
//!
//! ```text
//! MAJOR.MINOR.PATCH
//! MAJOR.MINOR.PATCH-PRERELEASE
//! ```
//!
//! - Numeric fields: `u32`, max [`MAX_VERSION_COMPONENT`]; no leading zeros except `0`
//! - Build metadata (`+...`) is **rejected**
//! - Pre-release: identifiers separated by `.`, each non-empty, ASCII
//!   `[a-z0-9-]`; purely numeric identifiers forbid leading zeros
//! - Total text ≤ [`MAX_VERSION_TEXT_LEN`]; pre-release body ≤ [`MAX_PRERELEASE_LEN`]
//! - **CM-1R3:** structured constructors enforce the same canonical text length
//!   bound as [`ComponentVersion::parse`] (no constructible state whose text form
//!   would be `TooLong`)
//!
//! ## Precedence (SemVer)
//!
//! 1. Compare major, minor, patch.
//! 2. Release (no pre) > same triple with pre-release.
//! 3. Identifiers left-to-right.
//! 4. Numeric vs numeric: by integer value (length then bytes; no leading zeros).
//! 5. Numeric < alphanumeric.
//! 6. Alphanumeric vs alphanumeric: ASCII bytewise.
//! 7. Equal common prefix: fewer identifiers → lower precedence.
//!
//! # ManifestVersion
//!
//! Schema `major.minor` (`u16`/`u16`). Distinct text bound:
//! [`MAX_MANIFEST_VERSION_TEXT_LEN`]. Oversized inputs are rejected **before**
//! any content inspection.
//!
//! # Boundedness order
//!
//! 1. Empty check.
//! 2. `input.len() > MAX_* as usize` → `TooLong` (no narrowing cast, no scan).
//! 3. Only then: content parse.

use super::error::{observed_len_u32, VersionError};

/// Maximum value for a component version numeric field.
pub const MAX_VERSION_COMPONENT: u32 = 1_000_000_000;
/// Maximum pre-release label length (bytes of the body after `-`).
pub const MAX_PRERELEASE_LEN: u8 = 32;
/// Maximum textual form length for [`ComponentVersion::parse`].
pub const MAX_VERSION_TEXT_LEN: u16 = 64;
/// Maximum textual form length for [`ManifestVersion::parse`].
pub const MAX_MANIFEST_VERSION_TEXT_LEN: u16 = 16;

const PRE_BUF: usize = 32;

/// Component release version (not schema version).
#[derive(Clone, Copy, Eq)]
pub struct ComponentVersion {
    major: u32,
    minor: u32,
    patch: u32,
    /// Pre-release length; 0 means release version.
    pre_len: u8,
    pre: [u8; PRE_BUF],
}

impl PartialEq for ComponentVersion {
    fn eq(&self, other: &Self) -> bool {
        self.major == other.major
            && self.minor == other.minor
            && self.patch == other.patch
            && self.prerelease_bytes() == other.prerelease_bytes()
    }
}

impl core::hash::Hash for ComponentVersion {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.major.hash(state);
        self.minor.hash(state);
        self.patch.hash(state);
        self.prerelease_bytes().hash(state);
    }
}

impl PartialOrd for ComponentVersion {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ComponentVersion {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        match self.major.cmp(&other.major) {
            core::cmp::Ordering::Equal => {}
            o => return o,
        }
        match self.minor.cmp(&other.minor) {
            core::cmp::Ordering::Equal => {}
            o => return o,
        }
        match self.patch.cmp(&other.patch) {
            core::cmp::Ordering::Equal => {}
            o => return o,
        }
        match (self.pre_len == 0, other.pre_len == 0) {
            (true, true) => core::cmp::Ordering::Equal,
            (true, false) => core::cmp::Ordering::Greater,
            (false, true) => core::cmp::Ordering::Less,
            (false, false) => cmp_prerelease(self.prerelease_bytes(), other.prerelease_bytes()),
        }
    }
}

impl core::fmt::Debug for ComponentVersion {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if self.pre_len == 0 {
            write!(
                f,
                "ComponentVersion({}.{}.{})",
                self.major, self.minor, self.patch
            )
        } else {
            write!(
                f,
                "ComponentVersion({}.{}.{}-{})",
                self.major,
                self.minor,
                self.patch,
                self.prerelease_str()
            )
        }
    }
}

impl ComponentVersion {
    /// Construct from numeric fields without pre-release.
    pub fn new(major: u32, minor: u32, patch: u32) -> Result<Self, VersionError> {
        Self::with_prerelease(major, minor, patch, None)
    }

    /// Construct with optional pre-release label (without leading `-`).
    ///
    /// Validation order:
    /// 1. numeric components within [`MAX_VERSION_COMPONENT`];
    /// 2. prerelease grammar (if present), with length check before scan;
    /// 3. canonical text length ≤ [`MAX_VERSION_TEXT_LEN`];
    /// 4. only then copy into the internal buffer.
    ///
    /// This keeps the structured API on the same domain as [`Self::parse`].
    pub fn with_prerelease(
        major: u32,
        minor: u32,
        patch: u32,
        prerelease: Option<&str>,
    ) -> Result<Self, VersionError> {
        check_component(major)?;
        check_component(minor)?;
        check_component(patch)?;
        let pre_len = if let Some(p) = prerelease {
            // Offsets are local to the prerelease argument (base 0).
            validate_prerelease(p.as_bytes(), 0)?
        } else {
            0
        };
        let text_len = canonical_text_len(major, minor, patch, pre_len);
        if text_len > MAX_VERSION_TEXT_LEN {
            return Err(VersionError::TooLong {
                observed_len: u32::from(text_len),
                length_saturated: false,
                max: MAX_VERSION_TEXT_LEN,
            });
        }
        let mut pre = [0u8; PRE_BUF];
        if pre_len > 0 {
            let p = prerelease.unwrap().as_bytes();
            pre[..p.len()].copy_from_slice(p);
        }
        Ok(Self {
            major,
            minor,
            patch,
            pre_len,
            pre,
        })
    }

    /// Parse `MAJOR.MINOR.PATCH` or `MAJOR.MINOR.PATCH-PRERELEASE`.
    pub fn parse(input: &str) -> Result<Self, VersionError> {
        let raw = input.as_bytes();
        if raw.is_empty() {
            return Err(VersionError::Empty);
        }
        // Bound check FIRST — no content scan, no narrowing cast of len for the check.
        if raw.len() > MAX_VERSION_TEXT_LEN as usize {
            let (observed_len, length_saturated) = observed_len_u32(raw.len());
            return Err(VersionError::TooLong {
                observed_len,
                length_saturated,
                max: MAX_VERSION_TEXT_LEN,
            });
        }

        // Content inspection only after size acceptance.
        let mut plus_at = None;
        let mut hyphen_at = None;
        let mut i = 0usize;
        while i < raw.len() {
            let b = raw[i];
            if b == b'+' && plus_at.is_none() {
                plus_at = Some(i);
            }
            if b == b'-' && hyphen_at.is_none() {
                hyphen_at = Some(i);
            }
            i += 1;
        }
        if plus_at.is_some() {
            return Err(VersionError::BuildMetadataNotAllowed);
        }

        let (core_part, pre_part, pre_abs_start) = if let Some(pos) = hyphen_at {
            (&raw[..pos], &raw[pos + 1..], pos + 1)
        } else {
            (raw, &[][..], 0)
        };

        let (major, minor, patch) = parse_triple(core_part, 0)?;
        if pre_part.is_empty() {
            if hyphen_at.is_some() {
                return Err(VersionError::InvalidPrerelease);
            }
            Self::with_prerelease(major, minor, patch, None)
        } else {
            // Global offsets: first byte after '-' in the original input.
            let pre_len = validate_prerelease(pre_part, pre_abs_start as u16)?;
            let mut pre = [0u8; PRE_BUF];
            pre[..pre_part.len()].copy_from_slice(pre_part);
            Ok(Self {
                major,
                minor,
                patch,
                pre_len,
                pre,
            })
        }
    }

    /// Major component.
    pub const fn major(&self) -> u32 {
        self.major
    }

    /// Minor component.
    pub const fn minor(&self) -> u32 {
        self.minor
    }

    /// Patch component.
    pub const fn patch(&self) -> u32 {
        self.patch
    }

    /// Whether a pre-release label is present.
    pub const fn is_prerelease(&self) -> bool {
        self.pre_len > 0
    }

    /// Pre-release bytes (empty if release).
    pub fn prerelease_bytes(&self) -> &[u8] {
        &self.pre[..self.pre_len as usize]
    }

    /// Pre-release as str (empty if release).
    ///
    /// # Panics
    ///
    /// Panics only if the internal ASCII invariant is broken (library bug).
    pub fn prerelease_str(&self) -> &str {
        if self.pre_len == 0 {
            return "";
        }
        core::str::from_utf8(self.prerelease_bytes())
            .expect("ComponentVersion invariant: prerelease is ASCII UTF-8")
    }
}

/// Schema (manifest language) version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ManifestVersion {
    major: u16,
    minor: u16,
}

impl ManifestVersion {
    /// Maximum major/minor for construction (policy caps may be lower later).
    pub const MAX_FIELD: u16 = 1024;

    /// Construct a schema version.
    pub fn new(major: u16, minor: u16) -> Result<Self, VersionError> {
        if major > Self::MAX_FIELD || minor > Self::MAX_FIELD {
            return Err(VersionError::ComponentOverflow);
        }
        Ok(Self { major, minor })
    }

    /// Parse `MAJOR.MINOR` (exactly two components).
    pub fn parse(input: &str) -> Result<Self, VersionError> {
        let raw = input.as_bytes();
        if raw.is_empty() {
            return Err(VersionError::Empty);
        }
        // Bound check FIRST — no contains/split before this.
        if raw.len() > MAX_MANIFEST_VERSION_TEXT_LEN as usize {
            let (observed_len, length_saturated) = observed_len_u32(raw.len());
            return Err(VersionError::TooLong {
                observed_len,
                length_saturated,
                max: MAX_MANIFEST_VERSION_TEXT_LEN,
            });
        }

        let mut parts: [(usize, usize); 3] = [(0, 0); 3];
        let mut part_count = 0usize;
        let mut start = 0usize;
        let mut i = 0usize;
        while i <= raw.len() {
            let at_end = i == raw.len();
            if at_end || raw[i] == b'.' {
                if part_count >= 3 {
                    return Err(VersionError::Malformed);
                }
                parts[part_count] = (start, i);
                part_count += 1;
                if at_end {
                    break;
                }
                start = i + 1;
            } else if raw[i] == b'+' || raw[i] == b'-' {
                return Err(VersionError::Malformed);
            }
            i += 1;
        }
        if part_count != 2 {
            return Err(VersionError::Malformed);
        }
        let a = &raw[parts[0].0..parts[0].1];
        let b = &raw[parts[1].0..parts[1].1];
        let major = parse_u16_strict(a, parts[0].0 as u16)?;
        let minor = parse_u16_strict(b, parts[1].0 as u16)?;
        Self::new(major, minor)
    }

    /// Schema major.
    pub const fn major(&self) -> u16 {
        self.major
    }

    /// Schema minor.
    pub const fn minor(&self) -> u16 {
        self.minor
    }
}

fn check_component(v: u32) -> Result<(), VersionError> {
    if v > MAX_VERSION_COMPONENT {
        Err(VersionError::ComponentOverflow)
    } else {
        Ok(())
    }
}

/// Decimal digit count of `value` in base 10 (no leading zeros except for `0`).
///
/// For values in `0..=MAX_VERSION_COMPONENT` the result is in `1..=10`.
const fn decimal_digits_u32(value: u32) -> u16 {
    if value < 10 {
        1
    } else if value < 100 {
        2
    } else if value < 1_000 {
        3
    } else if value < 10_000 {
        4
    } else if value < 100_000 {
        5
    } else if value < 1_000_000 {
        6
    } else if value < 10_000_000 {
        7
    } else if value < 100_000_000 {
        8
    } else if value < 1_000_000_000 {
        9
    } else {
        // 1_000_000_000 ..= u32::MAX → 10 digits
        10
    }
}

/// Length of the canonical textual form `MAJOR.MINOR.PATCH[-PRERELEASE]`.
///
/// No allocation; pure arithmetic on bounded inputs. Maximum under current
/// limits is 65 (`10+1+10+1+10+1+32`), which fits in `u16`.
const fn canonical_text_len(major: u32, minor: u32, patch: u32, prerelease_len: u8) -> u16 {
    let mut n = decimal_digits_u32(major)
        .saturating_add(1)
        .saturating_add(decimal_digits_u32(minor))
        .saturating_add(1)
        .saturating_add(decimal_digits_u32(patch));
    if prerelease_len > 0 {
        n = n.saturating_add(1).saturating_add(prerelease_len as u16);
    }
    n
}

/// Validate prerelease body.
///
/// `base_index` is added to relative offsets when reporting
/// [`VersionError::InvalidCharacter`]. For [`ComponentVersion::parse`] this is
/// the global byte offset of the first prerelease byte (after `-`). For
/// [`ComponentVersion::with_prerelease`] it is `0` (local to the argument).
///
/// Indices are **byte** offsets, not Unicode scalar indices.
fn validate_prerelease(p: &[u8], base_index: u16) -> Result<u8, VersionError> {
    if p.is_empty() {
        return Err(VersionError::InvalidPrerelease);
    }
    if p.len() > MAX_PRERELEASE_LEN as usize {
        return Err(VersionError::InvalidPrerelease);
    }
    if p[0] == b'.' || p[p.len() - 1] == b'.' {
        return Err(VersionError::InvalidPrerelease);
    }

    let mut ident_start = 0usize;
    let mut i = 0usize;
    while i <= p.len() {
        if i == p.len() || p[i] == b'.' {
            if i == ident_start {
                return Err(VersionError::InvalidPrerelease);
            }
            let ident = &p[ident_start..i];
            validate_prerelease_ident(ident, base_index.saturating_add(ident_start as u16))?;
            if i == p.len() {
                break;
            }
            if i + 1 < p.len() && p[i + 1] == b'.' {
                return Err(VersionError::InvalidPrerelease);
            }
            ident_start = i + 1;
        } else {
            let b = p[i];
            if !(b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
                return Err(VersionError::InvalidCharacter {
                    index: base_index.saturating_add(i as u16),
                    byte: b,
                });
            }
        }
        i += 1;
    }
    Ok(p.len() as u8)
}

fn validate_prerelease_ident(ident: &[u8], _ident_base: u16) -> Result<(), VersionError> {
    if ident.is_empty() {
        return Err(VersionError::InvalidPrerelease);
    }
    let all_numeric = ident.iter().all(|b| b.is_ascii_digit());
    if all_numeric && ident.len() > 1 && ident[0] == b'0' {
        return Err(VersionError::LeadingZero);
    }
    // Characters already validated in the scan loop; structural/numeric only here.
    Ok(())
}

fn is_numeric_ident(s: &[u8]) -> bool {
    !s.is_empty() && s.iter().all(|b| b.is_ascii_digit())
}

/// SemVer pre-release precedence over identifier sequences.
fn cmp_prerelease(a: &[u8], b: &[u8]) -> core::cmp::Ordering {
    let mut a_start = 0usize;
    let mut b_start = 0usize;
    loop {
        let a_end = next_ident_end(a, a_start);
        let b_end = next_ident_end(b, b_start);
        let a_done = a_start >= a.len();
        let b_done = b_start >= b.len();
        match (a_done, b_done) {
            (true, true) => return core::cmp::Ordering::Equal,
            (true, false) => return core::cmp::Ordering::Less,
            (false, true) => return core::cmp::Ordering::Greater,
            (false, false) => {
                let ai = &a[a_start..a_end];
                let bi = &b[b_start..b_end];
                match cmp_ident(ai, bi) {
                    core::cmp::Ordering::Equal => {
                        a_start = if a_end < a.len() { a_end + 1 } else { a.len() };
                        b_start = if b_end < b.len() { b_end + 1 } else { b.len() };
                    }
                    o => return o,
                }
            }
        }
    }
}

fn next_ident_end(s: &[u8], start: usize) -> usize {
    let mut i = start;
    while i < s.len() && s[i] != b'.' {
        i += 1;
    }
    i
}

fn cmp_ident(a: &[u8], b: &[u8]) -> core::cmp::Ordering {
    let an = is_numeric_ident(a);
    let bn = is_numeric_ident(b);
    match (an, bn) {
        (true, true) => match a.len().cmp(&b.len()) {
            core::cmp::Ordering::Equal => a.cmp(b),
            o => o,
        },
        (true, false) => core::cmp::Ordering::Less,
        (false, true) => core::cmp::Ordering::Greater,
        (false, false) => a.cmp(b),
    }
}

fn parse_triple(core: &[u8], base: u16) -> Result<(u32, u32, u32), VersionError> {
    let mut starts = [0usize; 3];
    let mut ends = [0usize; 3];
    let mut count = 0usize;
    let mut start = 0usize;
    let mut i = 0usize;
    while i <= core.len() {
        if i == core.len() || core[i] == b'.' {
            if count >= 3 {
                return Err(VersionError::Malformed);
            }
            starts[count] = start;
            ends[count] = i;
            count += 1;
            if i == core.len() {
                break;
            }
            start = i + 1;
        }
        i += 1;
    }
    if count != 3 {
        return Err(VersionError::Malformed);
    }
    let major = parse_u32_strict(
        &core[starts[0]..ends[0]],
        base.saturating_add(starts[0] as u16),
    )?;
    let minor = parse_u32_strict(
        &core[starts[1]..ends[1]],
        base.saturating_add(starts[1] as u16),
    )?;
    let patch = parse_u32_strict(
        &core[starts[2]..ends[2]],
        base.saturating_add(starts[2] as u16),
    )?;
    Ok((major, minor, patch))
}

fn parse_u32_strict(s: &[u8], abs_index: u16) -> Result<u32, VersionError> {
    if s.is_empty() {
        return Err(VersionError::Malformed);
    }
    if s.len() > 1 && s[0] == b'0' {
        return Err(VersionError::LeadingZero);
    }
    let mut n: u32 = 0;
    for (off, &b) in s.iter().enumerate() {
        if !b.is_ascii_digit() {
            return Err(VersionError::InvalidCharacter {
                index: abs_index.saturating_add(off as u16),
                byte: b,
            });
        }
        let d = (b - b'0') as u32;
        n = n
            .checked_mul(10)
            .and_then(|x| x.checked_add(d))
            .ok_or(VersionError::ComponentOverflow)?;
    }
    check_component(n)?;
    Ok(n)
}

fn parse_u16_strict(s: &[u8], abs_index: u16) -> Result<u16, VersionError> {
    if s.is_empty() {
        return Err(VersionError::Malformed);
    }
    if s.len() > 1 && s[0] == b'0' {
        return Err(VersionError::LeadingZero);
    }
    let mut n: u32 = 0;
    for (off, &b) in s.iter().enumerate() {
        if !b.is_ascii_digit() {
            return Err(VersionError::InvalidCharacter {
                index: abs_index.saturating_add(off as u16),
                byte: b,
            });
        }
        let d = (b - b'0') as u32;
        n = n
            .checked_mul(10)
            .and_then(|x| x.checked_add(d))
            .ok_or(VersionError::ComponentOverflow)?;
    }
    if n > ManifestVersion::MAX_FIELD as u32 {
        return Err(VersionError::ComponentOverflow);
    }
    Ok(n as u16)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cmp::Ordering;
    use core::hash::{Hash, Hasher};

    #[test]
    fn parse_release_and_pre() {
        let v = ComponentVersion::parse("1.2.3").unwrap();
        assert_eq!((v.major(), v.minor(), v.patch()), (1, 2, 3));
        let p = ComponentVersion::parse("1.2.3-alpha.1").unwrap();
        assert!(p.is_prerelease());
        assert!(p < v);
    }

    #[test]
    fn rejects_malformed_and_overflow() {
        assert!(ComponentVersion::parse("").is_err());
        assert!(ComponentVersion::parse("1.2").is_err());
        assert!(ComponentVersion::parse("01.2.3").is_err());
        assert!(ComponentVersion::parse("1.2.3+build").is_err());
        assert!(ComponentVersion::parse("1.2.3-ALPHA").is_err());
        assert!(matches!(
            ComponentVersion::new(MAX_VERSION_COMPONENT + 1, 0, 0),
            Err(VersionError::ComponentOverflow)
        ));
    }

    #[test]
    fn rejects_prerelease_leading_zeros_and_empty_idents() {
        assert!(matches!(
            ComponentVersion::parse("1.0.0-01"),
            Err(VersionError::LeadingZero)
        ));
        assert!(matches!(
            ComponentVersion::parse("1.0.0-alpha.01"),
            Err(VersionError::LeadingZero)
        ));
        assert!(ComponentVersion::parse("1.0.0-").is_err());
        assert!(ComponentVersion::parse("1.0.0-alpha.").is_err());
        assert!(ComponentVersion::parse("1.0.0-.alpha").is_err());
        assert!(ComponentVersion::parse("1.0.0-alpha..1").is_err());
    }

    #[test]
    fn normative_semver_precedence() {
        let order = [
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1.0.0",
        ];
        let parsed: [ComponentVersion; 8] = core::array::from_fn(|i| {
            ComponentVersion::parse(order[i]).unwrap_or_else(|_| panic!("parse {}", order[i]))
        });
        for i in 0..parsed.len() {
            for j in 0..parsed.len() {
                let cmp = parsed[i].cmp(&parsed[j]);
                if i < j {
                    assert_eq!(cmp, Ordering::Less, "{} < {}", order[i], order[j]);
                } else if i > j {
                    assert_eq!(cmp, Ordering::Greater, "{} > {}", order[i], order[j]);
                } else {
                    assert_eq!(cmp, Ordering::Equal);
                }
            }
        }
        assert!(
            ComponentVersion::parse("1.0.0-2").unwrap()
                < ComponentVersion::parse("1.0.0-10").unwrap()
        );
        assert!(
            ComponentVersion::parse("1.0.0-1").unwrap()
                < ComponentVersion::parse("1.0.0-alpha").unwrap()
        );
        assert!(
            ComponentVersion::parse("1.0.0-alpha.9").unwrap()
                < ComponentVersion::parse("1.0.0-alpha.10").unwrap()
        );
    }

    #[test]
    fn ord_eq_hash_consistency() {
        let a = ComponentVersion::parse("1.2.3-rc.1").unwrap();
        let b = ComponentVersion::with_prerelease(1, 2, 3, Some("rc.1")).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.cmp(&b), Ordering::Equal);
        assert_eq!(simple_hash(&a), simple_hash(&b));
        let c = ComponentVersion::parse("1.2.3-rc.2").unwrap();
        assert_ne!(a, c);
        assert_ne!(a.cmp(&c), Ordering::Equal);
    }

    fn simple_hash<T: Hash>(v: &T) -> u64 {
        // Minimal no_std hasher for tests
        struct H(u64);
        impl Hasher for H {
            fn finish(&self) -> u64 {
                self.0
            }
            fn write(&mut self, bytes: &[u8]) {
                for &b in bytes {
                    self.0 = self.0.wrapping_mul(31).wrapping_add(u64::from(b));
                }
            }
        }
        let mut h = H(0);
        v.hash(&mut h);
        h.finish()
    }

    #[test]
    fn exact_version_offsets() {
        match ComponentVersion::parse("1.2.x") {
            Err(VersionError::InvalidCharacter {
                index: 4,
                byte: b'x',
            }) => {}
            other => panic!("expected InvalidCharacter at 4, got {other:?}"),
        }
        match ComponentVersion::parse("1.x.3") {
            Err(VersionError::InvalidCharacter {
                index: 2,
                byte: b'x',
            }) => {}
            other => panic!("expected InvalidCharacter at 2, got {other:?}"),
        }
        match ManifestVersion::parse("1.x") {
            Err(VersionError::InvalidCharacter {
                index: 2,
                byte: b'x',
            }) => {}
            other => panic!("expected InvalidCharacter at 2, got {other:?}"),
        }
    }

    #[test]
    fn prerelease_invalid_char_global_and_local_offsets() {
        // "1.2.3-ALPHA" — 'A' is the first prerelease byte at global index 6.
        match ComponentVersion::parse("1.2.3-ALPHA") {
            Err(VersionError::InvalidCharacter {
                index: 6,
                byte: b'A',
            }) => {}
            other => panic!("expected InvalidCharacter at 6 for ALPHA, got {other:?}"),
        }
        // "1.2.3-alpha_B" — '_' at global index 11.
        match ComponentVersion::parse("1.2.3-alpha_B") {
            Err(VersionError::InvalidCharacter {
                index: 11,
                byte: b'_',
            }) => {}
            other => panic!("expected InvalidCharacter at 11, got {other:?}"),
        }
        // with_prerelease: offsets local to the argument (base 0).
        match ComponentVersion::with_prerelease(1, 2, 3, Some("alpha_B")) {
            Err(VersionError::InvalidCharacter {
                index: 5,
                byte: b'_',
            }) => {}
            other => panic!("expected local InvalidCharacter at 5, got {other:?}"),
        }
        // Unicode: index is a **byte** offset into the UTF-8 input, not a char index.
        // "1.2.3-a" + U+00E9 (é = bytes C3 A9) → first invalid byte at global 7.
        let input = "1.2.3-a\u{00e9}";
        match ComponentVersion::parse(input) {
            Err(VersionError::InvalidCharacter { index: 7, byte }) => {
                assert_eq!(byte, 0xc3, "first UTF-8 byte of e-acute");
            }
            other => panic!("expected InvalidCharacter at byte 7, got {other:?}"),
        }
    }

    #[test]
    fn manifest_version() {
        let m = ManifestVersion::parse("1.0").unwrap();
        assert_eq!((m.major(), m.minor()), (1, 0));
        assert!(ManifestVersion::parse("1.0.0").is_err());
        assert!(ManifestVersion::parse("01.0").is_err());
        assert!(ManifestVersion::new(ManifestVersion::MAX_FIELD + 1, 0).is_err());
    }

    #[test]
    fn ordering_core() {
        let a = ComponentVersion::new(1, 0, 0).unwrap();
        let b = ComponentVersion::new(1, 0, 1).unwrap();
        let c = ComponentVersion::new(2, 0, 0).unwrap();
        assert!(a < b && b < c);
    }

    #[test]
    fn decimal_digits_and_canonical_text_len() {
        assert_eq!(decimal_digits_u32(0), 1);
        assert_eq!(decimal_digits_u32(9), 1);
        assert_eq!(decimal_digits_u32(10), 2);
        assert_eq!(decimal_digits_u32(999_999_999), 9);
        assert_eq!(decimal_digits_u32(1_000_000_000), 10);
        // Max triple + 32-byte pre → 65
        assert_eq!(
            canonical_text_len(
                MAX_VERSION_COMPONENT,
                MAX_VERSION_COMPONENT,
                MAX_VERSION_COMPONENT,
                32
            ),
            65
        );
        // Max triple + 31-byte pre → 64
        assert_eq!(
            canonical_text_len(
                MAX_VERSION_COMPONENT,
                MAX_VERSION_COMPONENT,
                MAX_VERSION_COMPONENT,
                31
            ),
            64
        );
        // Max triple, no pre → 32
        assert_eq!(
            canonical_text_len(
                MAX_VERSION_COMPONENT,
                MAX_VERSION_COMPONENT,
                MAX_VERSION_COMPONENT,
                0
            ),
            32
        );
    }

    #[test]
    fn structured_rejects_65_byte_canonical_form() {
        let pre32 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        assert_eq!(pre32.len(), 32);
        match ComponentVersion::with_prerelease(
            MAX_VERSION_COMPONENT,
            MAX_VERSION_COMPONENT,
            MAX_VERSION_COMPONENT,
            Some(pre32),
        ) {
            Err(VersionError::TooLong {
                observed_len: 65,
                length_saturated: false,
                max: MAX_VERSION_TEXT_LEN,
            }) => {}
            other => panic!("expected TooLong 65, got {other:?}"),
        }
    }

    #[test]
    fn max_release_without_prerelease_ok() {
        let v = ComponentVersion::new(
            MAX_VERSION_COMPONENT,
            MAX_VERSION_COMPONENT,
            MAX_VERSION_COMPONENT,
        )
        .unwrap();
        assert_eq!(v.major(), MAX_VERSION_COMPONENT);
    }
}
