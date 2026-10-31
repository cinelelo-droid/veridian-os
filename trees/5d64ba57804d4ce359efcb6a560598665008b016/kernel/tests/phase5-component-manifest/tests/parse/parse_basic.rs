//! CM-2A basic parser tests.

use crate::component_manifest_parse::{
    parse_manifest, parse_manifest_default, ParseErrorKind, ParseLimits, SourceField,
};
use crate::component_manifest_types::{EntrypointKind, ExecutionBackend, OptionalLimit};

const NATIVE_MIN: &str = r#"
manifest_version = "1.0"
component_id = "org.example.application"
component_version = "1.2.3"
architecture = "x86_64"
execution_backend = "native"

[entrypoint]
kind = "native_symbol"
target = "main"
"#;

const LINUX_MIN: &str = r#"
manifest_version = "1.0"
component_id = "org.example.linux-application"
component_version = "1.0.0"
architecture = "x86_64"
execution_backend = "linux_guest"

[entrypoint]
kind = "linux_executable"
target = "/usr/bin/example"
"#;

#[test]
fn parse_native_minimal() {
    let m = parse_manifest_default(NATIVE_MIN.as_bytes()).unwrap();
    assert_eq!(m.component_id().as_str(), "org.example.application");
    assert_eq!(m.execution_backend(), ExecutionBackend::Native);
    assert_eq!(m.entrypoint().kind(), EntrypointKind::NativeSymbol);
    assert_eq!(m.entrypoint().target_str(), "main");
    assert!(m.memory_limit().is_unspecified());
}

#[test]
fn parse_linux_minimal() {
    let m = parse_manifest_default(LINUX_MIN.as_bytes()).unwrap();
    assert_eq!(m.execution_backend(), ExecutionBackend::LinuxGuest);
    assert_eq!(m.entrypoint().target_str(), "/usr/bin/example");
}

#[test]
fn parse_with_optionals_and_comments() {
    let src = r#"
# header comment
manifest_version = "1.0" # trailing
component_id = "org.example.app"
display_name = "Example # App"
component_version = "1.0.0"
architecture = "architecture_independent"
execution_backend = "native"
memory_limit_bytes = 67108864
cpu_limit_millicores = 1000
storage_limit_bytes = 268435456

[entrypoint]
kind = "native_symbol"
target = "main"
"#;
    let m = parse_manifest_default(src.as_bytes()).unwrap();
    assert_eq!(m.display_name().unwrap().as_str(), "Example # App");
    assert!(matches!(m.memory_limit(), OptionalLimit::Limited(_)));
    assert!(matches!(m.cpu_limit(), OptionalLimit::Limited(_)));
}

#[test]
fn crlf_and_key_order() {
    let src = "manifest_version = \"1.0\"\r\narchitecture = \"x86_64\"\r\ncomponent_id = \"org.example.application\"\r\ncomponent_version = \"1.2.3\"\r\nexecution_backend = \"native\"\r\n\r\n[entrypoint]\r\nkind = \"native_symbol\"\r\ntarget = \"main\"\r\n";
    let a = parse_manifest_default(src.as_bytes()).unwrap();
    let b = parse_manifest_default(NATIVE_MIN.as_bytes()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn rejects_missing_manifest_version() {
    let src = r#"
component_id = "org.example.a"
component_version = "1.0.0"
architecture = "x86_64"
execution_backend = "native"
[entrypoint]
kind = "native_symbol"
target = "main"
"#;
    let e = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::ManifestVersionMustBeFirst);
}

#[test]
fn rejects_duplicate_component_id() {
    let src = r#"
manifest_version = "1.0"
component_id = "org.example.one"
component_id = "org.example.two"
component_version = "1.0.0"
architecture = "x86_64"
execution_backend = "native"
[entrypoint]
kind = "native_symbol"
target = "main"
"#;
    let e = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::DuplicateField);
    assert_eq!(e.field(), Some(SourceField::ComponentId));
}

#[test]
fn rejects_backend_entrypoint_mismatch() {
    let src = r#"
manifest_version = "1.0"
component_id = "org.example.a"
component_version = "1.0.0"
architecture = "x86_64"
execution_backend = "native"
[entrypoint]
kind = "linux_executable"
target = "/usr/bin/x"
"#;
    let e = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::BackendEntrypointMismatch);
}

#[test]
fn rejects_unknown_field() {
    let src = r#"
manifest_version = "1.0"
component_id = "org.example.a"
component_version = "1.0.0"
architecture = "x86_64"
execution_backend = "native"
metadata = "nope"
[entrypoint]
kind = "native_symbol"
target = "main"
"#;
    let e = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::UnknownField);
}

#[test]
fn rejects_dotted_key() {
    let src = r#"
manifest_version = "1.0"
entrypoint.kind = "native_symbol"
"#;
    let e = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::UnexpectedSyntax);
}

#[test]
fn rejects_inline_table() {
    let src = r#"
manifest_version = "1.0"
component_id = "org.example.a"
component_version = "1.0.0"
architecture = "x86_64"
execution_backend = "native"
entrypoint = { kind = "native_symbol", target = "main" }
"#;
    let e = parse_manifest_default(src.as_bytes()).unwrap_err();
    // Precedence: unknown root key `entrypoint` before value parse.
    assert_eq!(e.kind(), ParseErrorKind::UnknownField);
}

#[test]
fn rejects_oversized_input() {
    let mut s = String::from("manifest_version = \"1.0\"\n");
    while s.len() < 20_000 {
        s.push_str("# pad\n");
    }
    let e = parse_manifest_default(s.as_bytes()).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::InputTooLarge);
}

#[test]
fn oversized_before_utf8() {
    // Prefer InputTooLarge over InvalidUtf8
    let mut buf = vec![0xffu8; 20_000];
    buf[0] = b'x';
    let e = parse_manifest_default(&buf).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::InputTooLarge);
}

#[test]
fn rejects_zero_resource() {
    let src = r#"
manifest_version = "1.0"
component_id = "org.example.a"
component_version = "1.0.0"
architecture = "x86_64"
execution_backend = "native"
memory_limit_bytes = 0
[entrypoint]
kind = "native_symbol"
target = "main"
"#;
    let e = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::InvalidFieldValue);
}

#[test]
fn rejects_leading_zero_integer() {
    let src = r#"
manifest_version = "1.0"
component_id = "org.example.a"
component_version = "1.0.0"
architecture = "x86_64"
execution_backend = "native"
cpu_limit_millicores = 01
[entrypoint]
kind = "native_symbol"
target = "main"
"#;
    let e = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::InvalidInteger);
}

#[test]
fn rejects_unsupported_schema() {
    let src = r#"
manifest_version = "2.0"
component_id = "org.example.a"
component_version = "1.0.0"
architecture = "x86_64"
execution_backend = "native"
[entrypoint]
kind = "native_symbol"
target = "main"
"#;
    let e = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::UnsupportedManifestVersion);
}

#[test]
fn rejects_table_redefinition() {
    let src = r#"
manifest_version = "1.0"
component_id = "org.example.a"
component_version = "1.0.0"
architecture = "x86_64"
execution_backend = "native"
[entrypoint]
kind = "native_symbol"
target = "main"
[entrypoint]
kind = "native_symbol"
target = "other"
"#;
    let e = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::TableRedefined);
}

#[test]
fn custom_limits() {
    let tiny = ParseLimits::new(100, 80, 8).unwrap();
    // Deliberately oversized fixture for this limit (not dependent on NATIVE_MIN size).
    let mut big = String::from("manifest_version = \"1.0\"\n");
    while big.len() <= 100 {
        big.push_str("#pad\n");
    }
    let e = parse_manifest(big.as_bytes(), tiny).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::InputTooLarge);
}

#[test]
fn rejects_bare_cr() {
    let src = b"manifest_version = \"1.0\"\rcomponent_id = \"org.example.a\"\n";
    let e = parse_manifest_default(src).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::InvalidLineEnding);
}

#[test]
fn precedence_first_field_not_mv_with_bad_value() {
    let src = b"component_id = [\n";
    let e = parse_manifest_default(src).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::ManifestVersionMustBeFirst);
}

#[test]
fn precedence_duplicate_before_bad_value() {
    let src = r#"
manifest_version = "1.0"
component_id = "org.example.one"
component_id = [
"#;
    let e = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_eq!(e.kind(), ParseErrorKind::DuplicateField);
    assert_eq!(e.field(), Some(SourceField::ComponentId));
}
