//! CM-2B: oversized typed values locate the first byte past the maximum.

use crate::component_manifest_parse::{
    parse_manifest_default, ParseErrorDetail, ParseErrorKind, SourceField,
};

fn assert_too_long(src: &str, field: SourceField, local: u16) {
    let err = parse_manifest_default(src.as_bytes()).unwrap_err();
    assert_eq!(err.kind(), ParseErrorKind::InvalidFieldValue, "{src}");
    assert_eq!(err.field(), Some(field), "{src}");
    assert_eq!(err.detail(), ParseErrorDetail::ValueTooLong, "{src}");
    // Content starts after opening quote of the value field on its line.
    // We only check relative: column of error - content start column == local + 1...
    // Simpler: find the oversized field value quote and add local.
    let needle = match field {
        SourceField::DisplayName => "display_name = \"",
        SourceField::ComponentId => "component_id = \"",
        SourceField::ComponentVersion => "component_version = \"",
        SourceField::ManifestVersion => "manifest_version = \"",
        SourceField::EntrypointTarget => "target = \"",
        _ => panic!("unexpected field"),
    };
    let pos = src.find(needle).expect("needle") + needle.len();
    assert_eq!(
        err.location().offset,
        (pos as u32) + u32::from(local),
        "{src}"
    );
}

#[test]
fn display_max_ok_plus_one() {
    let ok = format!(
        "manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ndisplay_name = \"{}\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n",
        "D".repeat(96)
    );
    parse_manifest_default(ok.as_bytes()).expect("96 ok");
    let bad = format!(
        "manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ndisplay_name = \"{}\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n",
        "D".repeat(97)
    );
    assert_too_long(&bad, SourceField::DisplayName, 96);
}

#[test]
fn display_multibyte_before_limit() {
    // "é" is 2 bytes; pad so total 97 bytes with first excess at index 96.
    let mut body = String::from("café"); // 5 bytes
    while body.len() < 97 {
        body.push('x');
    }
    assert_eq!(body.len(), 97);
    let bad = format!(
        "manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ndisplay_name = \"{body}\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n"
    );
    assert_too_long(&bad, SourceField::DisplayName, 96);
}

#[test]
fn native_symbol_max_ok_plus_one() {
    let ok = format!(
        "manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"{}\"\n",
        "s".repeat(64)
    );
    parse_manifest_default(ok.as_bytes()).expect("64 ok");
    let bad = format!(
        "manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"{}\"\n",
        "s".repeat(65)
    );
    assert_too_long(&bad, SourceField::EntrypointTarget, 64);
}

#[test]
fn linux_path_max_ok_plus_one() {
    // Read exact 192-byte valid path from corpus boundary fixture if needed;
    // construct multi-segment path of length 192.
    let mut body192 = String::from("/bin/");
    body192.push_str(&"a".repeat(32));
    body192.push('/');
    body192.push_str(&"b".repeat(32));
    body192.push('/');
    body192.push_str(&"c".repeat(32));
    body192.push('/');
    body192.push_str(&"d".repeat(32));
    body192.push('/');
    while body192.len() < 192 {
        body192.push('e');
    }
    body192.truncate(192);
    assert_eq!(body192.len(), 192);
    let ok = format!(
        "manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"linux_guest\"\n[entrypoint]\nkind = \"linux_executable\"\ntarget = \"{body192}\"\n"
    );
    parse_manifest_default(ok.as_bytes())
        .unwrap_or_else(|e| panic!("192 path: {e:?} len={}", body192.len()));
    let mut body193 = body192.clone();
    body193.push('x');
    let bad = format!(
        "manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"linux_guest\"\n[entrypoint]\nkind = \"linux_executable\"\ntarget = \"{body193}\"\n"
    );
    assert_too_long(&bad, SourceField::EntrypointTarget, 192);
}

#[test]
fn component_id_too_long() {
    // max 128; multi-segment with long content
    let mut id = String::from("org.");
    while id.len() < 129 {
        id.push('a');
    }
    id.truncate(129);
    // need a dot for multi segment - use org. + pad
    let id = format!("org.{}", "a".repeat(125)); // 4+125=129
    assert_eq!(id.len(), 129);
    let bad = format!(
        "manifest_version = \"1.0\"\ncomponent_id = \"{id}\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n"
    );
    assert_too_long(&bad, SourceField::ComponentId, 128);
}

#[test]
fn component_version_too_long() {
    // max 64 text; construct long prerelease-ish invalid or long major digits
    let ver = format!("1.0.0-{}", "a".repeat(60)); // longer than 64
    assert!(ver.len() > 64);
    let bad = format!(
        "manifest_version = \"1.0\"\ncomponent_id = \"org.example.a\"\ncomponent_version = \"{ver}\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n"
    );
    assert_too_long(&bad, SourceField::ComponentVersion, 64);
}

#[test]
fn manifest_version_too_long() {
    let ver = "1.0".to_string() + &"0".repeat(20);
    assert!(ver.len() > 16);
    let bad = format!("manifest_version = \"{ver}\"\n");
    let err = parse_manifest_default(bad.as_bytes()).unwrap_err();
    assert_eq!(err.kind(), ParseErrorKind::InvalidManifestVersion);
    assert_eq!(err.detail(), ParseErrorDetail::ValueTooLong);
    assert_eq!(err.field(), Some(SourceField::ManifestVersion));
    let pos = bad.find("manifest_version = \"").unwrap() + "manifest_version = \"".len();
    assert_eq!(err.location().offset, (pos as u32) + 16);
}

#[test]
fn oversized_with_indent_crlf() {
    let body = "D".repeat(97);
    let bad = format!(
        "manifest_version = \"1.0\"\r\n  component_id = \"org.example.a\"\r\n  display_name = \"{body}\"\r\n"
    );
    let err = parse_manifest_default(bad.as_bytes()).unwrap_err();
    assert_eq!(err.detail(), ParseErrorDetail::ValueTooLong);
    assert_eq!(err.field(), Some(SourceField::DisplayName));
    assert_eq!(err.location().line, 3);
}
