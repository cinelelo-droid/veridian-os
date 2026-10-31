//! CM-2A-R1: normative error precedence.

use crate::component_manifest_parse::{parse_manifest_default, ParseErrorKind, SourceField};

#[test]
fn first_non_mv_with_malformed_value() {
    let e = parse_manifest_default(b"component_id = [\n").unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::ManifestVersionMustBeFirst);
}

#[test]
fn duplicate_before_malformed_second() {
    let src = b"manifest_version = \"1.0\"\ncomponent_id = \"org.example.one\"\ncomponent_id = [\n";
    let e = parse_manifest_default(src).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::DuplicateField);
    assert_eq!(e.field(), Some(SourceField::ComponentId));
}

#[test]
fn unknown_before_malformed_value() {
    let src = b"manifest_version = \"1.0\"\nunknown_field = [\n";
    let e = parse_manifest_default(src).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::UnknownField);
}

#[test]
fn oversized_before_invalid_utf8() {
    let buf = vec![0xffu8; 20_000];
    let e = parse_manifest_default(&buf).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::InputTooLarge);
}

#[test]
fn missing_required_before_mismatch_not_reached() {
    // missing target: should be MissingField, not mismatch
    let src = r#"
manifest_version = "1.0"
component_id = "org.example.a"
component_version = "1.0.0"
architecture = "x86_64"
execution_backend = "native"
[entrypoint]
kind = "linux_executable"
"#;
    let e = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::MissingField);
    assert_eq!(e.field(), Some(SourceField::EntrypointTarget));
}
