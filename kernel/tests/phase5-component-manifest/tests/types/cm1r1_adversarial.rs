//! CM-1R1 adversarial regressions: bounds-before-scan, SemVer, aliases, offsets.
//!
//! Oversized inputs are built only in this `std` test binary.

use crate::component_manifest_types::{
    Architecture, ByteCount, CapabilityClass, ComponentId, ComponentVersion, ExecutionBackend,
    IdError, ManifestVersion, ServiceId, VersionError, MAX_ID_LEN, MAX_MANIFEST_VERSION_TEXT_LEN,
    MAX_VERSION_TEXT_LEN,
};
use std::cmp::Ordering;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

const OVERSIZE: usize = 65_664; // truncates to 128 if cast through u16

fn hash_of<T: Hash>(v: &T) -> u64 {
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

#[test]
fn id_oversized_65664_is_too_long_not_content() {
    // Length would wrap to 128 under `as u16` (65664 & 0xFFFF == 128).
    assert_eq!((OVERSIZE as u16) as usize, 128);
    let mut s = String::with_capacity(OVERSIZE);
    s.push_str("a.");
    while s.len() < OVERSIZE {
        s.push('b');
    }
    assert_eq!(s.len(), OVERSIZE);
    match ComponentId::new(&s) {
        Err(IdError::TotalTooLong {
            observed_len,
            length_saturated: false,
            max: MAX_ID_LEN,
        }) => {
            assert_eq!(observed_len as usize, OVERSIZE);
        }
        other => panic!("expected TotalTooLong with full length, got {other:?}"),
    }
    // Same for ServiceId.
    assert!(matches!(
        ServiceId::new(&s),
        Err(IdError::TotalTooLong {
            observed_len: 65_664,
            ..
        })
    ));
}

#[test]
fn id_oversized_invalid_char_only_at_end_still_too_long() {
    let mut s = String::with_capacity(OVERSIZE);
    s.push_str("a.");
    while s.len() + 1 < OVERSIZE {
        s.push('b');
    }
    s.push('!'); // invalid character only at the end
    assert_eq!(s.len(), OVERSIZE);
    match ComponentId::new(&s) {
        Err(IdError::TotalTooLong {
            observed_len: 65_664,
            length_saturated: false,
            max: MAX_ID_LEN,
        }) => {}
        other => panic!("bounds must win over trailing invalid byte: {other:?}"),
    }
}

#[test]
fn component_version_oversized_before_content() {
    // Length that would look "valid" if truncated to u16 (e.g. 64 + 65536).
    let n = MAX_VERSION_TEXT_LEN as usize + 65_536;
    assert_eq!((n as u16) as usize, MAX_VERSION_TEXT_LEN as usize);
    let mut s = String::with_capacity(n);
    s.push_str("1.0.0-");
    while s.len() < n {
        s.push('a');
    }
    match ComponentVersion::parse(&s) {
        Err(VersionError::TooLong {
            observed_len,
            length_saturated: false,
            max: MAX_VERSION_TEXT_LEN,
        }) => assert_eq!(observed_len as usize, n),
        other => panic!("expected TooLong before content parse: {other:?}"),
    }
}

#[test]
fn component_version_oversized_plus_only_at_end_is_too_long() {
    let n = OVERSIZE;
    let mut s = String::with_capacity(n);
    s.push_str("1.0.0");
    while s.len() + 1 < n {
        s.push('0');
    }
    s.push('+'); // build-metadata marker only at the end
    assert_eq!(s.len(), n);
    match ComponentVersion::parse(&s) {
        Err(VersionError::TooLong {
            observed_len: 65_664,
            max: MAX_VERSION_TEXT_LEN,
            ..
        }) => {}
        other => panic!("size must win over trailing '+': {other:?}"),
    }
}

#[test]
fn manifest_version_oversized_before_scan() {
    let n = MAX_MANIFEST_VERSION_TEXT_LEN as usize + 1;
    let s = "1".repeat(n);
    match ManifestVersion::parse(&s) {
        Err(VersionError::TooLong {
            observed_len,
            max: MAX_MANIFEST_VERSION_TEXT_LEN,
            length_saturated: false,
        }) => assert_eq!(observed_len as usize, n),
        other => panic!("expected TooLong: {other:?}"),
    }
    // Giant input with content that would otherwise parse as malformed.
    let mut giant = String::with_capacity(OVERSIZE);
    giant.push_str("1.0");
    while giant.len() < OVERSIZE {
        giant.push('x');
    }
    match ManifestVersion::parse(&giant) {
        Err(VersionError::TooLong {
            observed_len: 65_664,
            max: MAX_MANIFEST_VERSION_TEXT_LEN,
            ..
        }) => {}
        other => panic!("giant manifest version must be TooLong: {other:?}"),
    }
}

#[test]
fn enum_canonical_names_only_no_aliases() {
    for a in [
        Architecture::X86_64,
        Architecture::Aarch64,
        Architecture::ArchitectureIndependent,
    ] {
        assert_eq!(Architecture::parse_name(a.as_str()), Ok(a));
    }
    for b in [ExecutionBackend::Native, ExecutionBackend::LinuxGuest] {
        assert_eq!(ExecutionBackend::parse_name(b.as_str()), Ok(b));
    }
    for c in [
        CapabilityClass::Filesystem,
        CapabilityClass::Network,
        CapabilityClass::Device,
        CapabilityClass::Service,
        CapabilityClass::Compute,
    ] {
        assert_eq!(CapabilityClass::parse_name(c.as_str()), Ok(c));
    }

    for bad in [
        "any",
        "amd64",
        "x64",
        "Native",
        "linux-guest",
        "file_system",
    ] {
        assert!(
            Architecture::parse_name(bad).is_err()
                || ExecutionBackend::parse_name(bad).is_err()
                || CapabilityClass::parse_name(bad).is_err(),
            "alias or non-canonical {bad:?} must not map on any enum that accepts it as canonical"
        );
    }
    // Explicit per-enum rejects from the review list:
    assert!(Architecture::parse_name("any").is_err());
    assert!(Architecture::parse_name("amd64").is_err());
    assert!(Architecture::parse_name("x64").is_err());
    assert!(ExecutionBackend::parse_name("Native").is_err());
    assert!(ExecutionBackend::parse_name("linux-guest").is_err());
    assert!(CapabilityClass::parse_name("file_system").is_err());
}

#[test]
fn exact_error_offsets() {
    match ComponentId::new("org.ex_ample") {
        Err(IdError::InvalidCharacter {
            index: 6,
            byte: b'_',
        }) => {}
        e => panic!("{e:?}"),
    }
    match ComponentId::new("org.ex--ample") {
        Err(IdError::InvalidHyphen { index: 6 }) => {}
        e => panic!("{e:?}"),
    }
    match ComponentVersion::parse("1.2.x") {
        Err(VersionError::InvalidCharacter {
            index: 4,
            byte: b'x',
        }) => {}
        e => panic!("{e:?}"),
    }
    match ComponentVersion::parse("1.x.3") {
        Err(VersionError::InvalidCharacter {
            index: 2,
            byte: b'x',
        }) => {}
        e => panic!("{e:?}"),
    }
    match ManifestVersion::parse("1.x") {
        Err(VersionError::InvalidCharacter {
            index: 2,
            byte: b'x',
        }) => {}
        e => panic!("{e:?}"),
    }
}

#[test]
fn semver_normative_matrix_and_consistency() {
    let seq = [
        "1.0.0-alpha",
        "1.0.0-alpha.1",
        "1.0.0-alpha.beta",
        "1.0.0-beta",
        "1.0.0-beta.2",
        "1.0.0-beta.11",
        "1.0.0-rc.1",
        "1.0.0",
    ];
    let vs: Vec<ComponentVersion> = seq
        .iter()
        .map(|s| ComponentVersion::parse(s).unwrap())
        .collect();
    for i in 0..vs.len() {
        for j in 0..vs.len() {
            let c = vs[i].cmp(&vs[j]);
            if i == j {
                assert_eq!(c, Ordering::Equal);
                assert_eq!(vs[i], vs[j]);
                assert_eq!(hash_of(&vs[i]), hash_of(&vs[j]));
            } else if i < j {
                assert_eq!(c, Ordering::Less);
                assert_eq!(vs[j].cmp(&vs[i]), Ordering::Greater);
            }
        }
    }
    // Transitivity on the chain.
    for i in 0..vs.len().saturating_sub(2) {
        assert!(vs[i] < vs[i + 1] && vs[i + 1] < vs[i + 2] && vs[i] < vs[i + 2]);
    }
    assert!(
        ComponentVersion::parse("1.0.0-2").unwrap() < ComponentVersion::parse("1.0.0-10").unwrap()
    );
    assert!(
        ComponentVersion::parse("1.0.0-1").unwrap()
            < ComponentVersion::parse("1.0.0-alpha").unwrap()
    );
    assert!(
        ComponentVersion::parse("1.0.0-alpha.9").unwrap()
            < ComponentVersion::parse("1.0.0-alpha.10").unwrap()
    );

    let structured = ComponentVersion::with_prerelease(1, 0, 0, Some("rc.1")).unwrap();
    let parsed = ComponentVersion::parse("1.0.0-rc.1").unwrap();
    assert_eq!(structured, parsed);
    assert_eq!(structured.cmp(&parsed), Ordering::Equal);
    assert_eq!(hash_of(&structured), hash_of(&parsed));
}

#[test]
fn byte_count_public_api_rejects_zero() {
    assert!(matches!(
        ByteCount::new(0),
        Err(crate::component_manifest_types::LimitError::ZeroNotAllowed)
    ));
    assert!(matches!(
        ByteCount::new_capped(0, 10),
        Err(crate::component_manifest_types::LimitError::ZeroNotAllowed)
    ));
    assert!(matches!(
        ByteCount::try_from_u128(0),
        Err(crate::component_manifest_types::LimitError::ZeroNotAllowed)
    ));
    let limited = crate::component_manifest_types::OptionalLimit::Limited(ByteCount::new(1).unwrap());
    assert_eq!(limited.as_limited().unwrap().get(), 1);
}
