//! CM-2A-R1 boundedness and saturation.

use crate::component_manifest_parse::{
    parse_manifest, parse_manifest_default, ParseErrorKind, ParseLimits, DEFAULT_MAX_SOURCE_BYTES,
    HARD_MAX_SOURCE_BYTES,
};
use crate::component_manifest_types::saturating_observed_len;

#[test]
fn saturating_observed_len_boundaries() {
    assert_eq!(saturating_observed_len(0), (0, false));
    assert_eq!(saturating_observed_len(96), (96, false));
    assert_eq!(saturating_observed_len(192), (192, false));
    assert_eq!(
        saturating_observed_len(u32::MAX as usize),
        (u32::MAX, false)
    );
    if (u32::MAX as usize) < usize::MAX {
        assert_eq!(
            saturating_observed_len((u32::MAX as usize) + 1),
            (u32::MAX, true)
        );
    }
    assert_eq!(saturating_observed_len(usize::MAX), (u32::MAX, true));
}

#[test]
fn source_above_default() {
    let mut s = String::from("manifest_version = \"1.0\"\n");
    while s.len() <= DEFAULT_MAX_SOURCE_BYTES as usize {
        s.push_str("#pad\n");
    }
    assert_eq!(
        parse_manifest_default(s.as_bytes()).unwrap_err().kind(),
        ParseErrorKind::InputTooLarge
    );
}

#[test]
fn source_above_hard() {
    let limits = ParseLimits::new(HARD_MAX_SOURCE_BYTES, 512, 16).unwrap();
    let mut s = String::from("manifest_version = \"1.0\"\n");
    while s.len() <= HARD_MAX_SOURCE_BYTES as usize {
        s.push_str("#pad\n");
    }
    // cannot construct ParseLimits above hard; use raw length check via default hard path
    // force by using maximum allowed limits with oversized buffer
    let e = parse_manifest(s.as_bytes(), limits).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::InputTooLarge);
}

#[test]
fn source_above_64kib() {
    let mut s = String::from("manifest_version = \"1.0\"\n");
    while s.len() <= 65_664 {
        s.push_str("#pad\n");
    }
    assert_eq!(
        parse_manifest_default(s.as_bytes()).unwrap_err().kind(),
        ParseErrorKind::InputTooLarge
    );
}

#[test]
fn line_one_over_limit() {
    let limits = ParseLimits::new(4096, 32, 16).unwrap();
    let long = format!("manifest_version = \"{}\"\n", "a".repeat(40));
    let e = parse_manifest(long.as_bytes(), limits).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::LineTooLong);
}

#[test]
fn statements_over_limit() {
    let limits = ParseLimits::new(4096, 512, 3).unwrap();
    let src = r#"
manifest_version = "1.0"
component_id = "org.example.a"
component_version = "1.0.0"
architecture = "x86_64"
"#;
    let e = parse_manifest(src.as_bytes(), limits).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::TooManyStatements);
}
