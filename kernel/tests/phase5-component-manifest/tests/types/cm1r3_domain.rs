//! CM-1R3: structured construction and parse share the same textual domain.

use crate::component_manifest_types::{
    ComponentVersion, VersionError, MAX_VERSION_COMPONENT, MAX_VERSION_TEXT_LEN,
};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

fn hash_of<T: Hash>(v: &T) -> u64 {
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

fn format_version(major: u32, minor: u32, patch: u32, pre: Option<&str>) -> String {
    match pre {
        Some(p) if !p.is_empty() => format!("{major}.{minor}.{patch}-{p}"),
        _ => format!("{major}.{minor}.{patch}"),
    }
}

fn digits(v: u32) -> usize {
    if v == 0 {
        1
    } else {
        let mut n = 0usize;
        let mut x = v;
        while x > 0 {
            n += 1;
            x /= 10;
        }
        n
    }
}

fn expected_text_len(major: u32, minor: u32, patch: u32, pre_len: usize) -> usize {
    let mut n = digits(major) + 1 + digits(minor) + 1 + digits(patch);
    if pre_len > 0 {
        n += 1 + pre_len;
    }
    n
}

#[test]
fn impossible_65_byte_form_rejected_by_constructor_and_parser() {
    let pre32 = "a".repeat(32);
    assert_eq!(
        expected_text_len(
            MAX_VERSION_COMPONENT,
            MAX_VERSION_COMPONENT,
            MAX_VERSION_COMPONENT,
            32
        ),
        65
    );
    match ComponentVersion::with_prerelease(
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        Some(&pre32),
    ) {
        Err(VersionError::TooLong {
            observed_len: 65,
            length_saturated: false,
            max: MAX_VERSION_TEXT_LEN,
        }) => {}
        other => panic!("constructor: expected TooLong 65, got {other:?}"),
    }
    let text = format_version(
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        Some(&pre32),
    );
    assert_eq!(text.len(), 65);
    match ComponentVersion::parse(&text) {
        Err(VersionError::TooLong {
            observed_len: 65,
            length_saturated: false,
            max: MAX_VERSION_TEXT_LEN,
        }) => {}
        other => panic!("parser: expected TooLong 65, got {other:?}"),
    }
}

#[test]
fn max_accepted_64_byte_form_roundtrips() {
    let pre31 = "a".repeat(31);
    assert_eq!(
        expected_text_len(
            MAX_VERSION_COMPONENT,
            MAX_VERSION_COMPONENT,
            MAX_VERSION_COMPONENT,
            31
        ),
        64
    );
    let structured = ComponentVersion::with_prerelease(
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        Some(&pre31),
    )
    .expect("64-byte form must be accepted by constructor");
    let text = format_version(
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        Some(&pre31),
    );
    assert_eq!(text.len(), 64);
    let parsed = ComponentVersion::parse(&text).expect("64-byte form must be accepted by parser");
    assert_eq!(structured, parsed);
    assert_eq!(structured.cmp(&parsed), core::cmp::Ordering::Equal);
    assert_eq!(hash_of(&structured), hash_of(&parsed));
}

#[test]
fn max_prerelease_with_small_core_ok() {
    let pre32 = "a".repeat(32);
    // "1.0.0-" + 32 = 6 + 32 = 38 <= 64
    let structured = ComponentVersion::with_prerelease(1, 0, 0, Some(&pre32)).unwrap();
    let text = format_version(1, 0, 0, Some(&pre32));
    assert!(text.len() <= MAX_VERSION_TEXT_LEN as usize);
    assert_eq!(text.len(), 38);
    let parsed = ComponentVersion::parse(&text).unwrap();
    assert_eq!(structured, parsed);
}

#[test]
fn max_release_without_prerelease_constructor_and_parse() {
    let structured = ComponentVersion::new(
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
    )
    .unwrap();
    let text = format_version(
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        None,
    );
    assert_eq!(text.len(), 32);
    assert_eq!(text, "1000000000.1000000000.1000000000");
    let parsed = ComponentVersion::parse(&text).unwrap();
    assert_eq!(structured, parsed);
}

#[test]
fn constructor_parser_boundary_matrix() {
    let components: &[u32] = &[0, 1, 9, 10, 999_999_999, 1_000_000_000];
    let pre_lens: &[usize] = &[0, 1, 31, 32];

    for &maj in components {
        for &min in components {
            // Keep matrix tractable: patch mirrors minor transitions at extremes.
            for &pat in &[0u32, 1, 10, 1_000_000_000] {
                for &pre_len in pre_lens {
                    let pre: Option<String> = if pre_len == 0 {
                        None
                    } else {
                        Some("b".repeat(pre_len))
                    };
                    let pre_ref = pre.as_deref();
                    let text_len = expected_text_len(maj, min, pat, pre_len);
                    let structured = ComponentVersion::with_prerelease(maj, min, pat, pre_ref);
                    let text = format_version(maj, min, pat, pre_ref);
                    assert_eq!(text.len(), text_len, "format length mismatch for {text}");
                    let parsed = ComponentVersion::parse(&text);

                    if text_len > MAX_VERSION_TEXT_LEN as usize {
                        assert!(
                            structured.is_err(),
                            "constructor should reject text_len={text_len} for {text}"
                        );
                        assert!(
                            parsed.is_err(),
                            "parser should reject text_len={text_len} for {text}"
                        );
                        match (structured, parsed) {
                            (
                                Err(VersionError::TooLong {
                                    observed_len: o1,
                                    max: MAX_VERSION_TEXT_LEN,
                                    length_saturated: false,
                                }),
                                Err(VersionError::TooLong {
                                    observed_len: o2,
                                    max: MAX_VERSION_TEXT_LEN,
                                    length_saturated: false,
                                }),
                            ) => {
                                assert_eq!(o1 as usize, text_len);
                                assert_eq!(o2 as usize, text_len);
                            }
                            other => panic!("expected TooLong both sides, got {other:?}"),
                        }
                    } else {
                        let s = structured.unwrap_or_else(|e| {
                            panic!("constructor should accept text_len={text_len} {text}: {e:?}")
                        });
                        let p = parsed.unwrap_or_else(|e| {
                            panic!("parser should accept text_len={text_len} {text}: {e:?}")
                        });
                        assert_eq!(s, p, "mismatch for {text}");
                        assert_eq!(s.cmp(&p), core::cmp::Ordering::Equal);
                        assert_eq!(hash_of(&s), hash_of(&p));
                    }
                }
            }
        }
    }
}

#[test]
fn exact_64_accepted_exact_65_rejected() {
    // 64: max.core + 31 a's
    let pre31 = "c".repeat(31);
    let t64 = format_version(
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        Some(&pre31),
    );
    assert_eq!(t64.len(), 64);
    assert!(ComponentVersion::parse(&t64).is_ok());
    assert!(ComponentVersion::with_prerelease(
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        Some(&pre31),
    )
    .is_ok());

    // 65: max.core + 32 a's
    let pre32 = "c".repeat(32);
    let t65 = format_version(
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        MAX_VERSION_COMPONENT,
        Some(&pre32),
    );
    assert_eq!(t65.len(), 65);
    assert!(matches!(
        ComponentVersion::parse(&t65),
        Err(VersionError::TooLong {
            observed_len: 65,
            ..
        })
    ));
    assert!(matches!(
        ComponentVersion::with_prerelease(
            MAX_VERSION_COMPONENT,
            MAX_VERSION_COMPONENT,
            MAX_VERSION_COMPONENT,
            Some(&pre32),
        ),
        Err(VersionError::TooLong {
            observed_len: 65,
            ..
        })
    ));
}
