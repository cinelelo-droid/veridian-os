//! CM-5B V1/V2 compatibility and explicit version-field behavior.

use crate::component_manifest_parse::{
    parse_manifest_default, parse_manifest_document_default, ParseErrorDetail, ParseErrorKind,
    SourceField, SourceLocation,
};
use std::path::PathBuf;

fn corpus(subdirectory: &str) -> Vec<(String, Vec<u8>)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("corpus");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(root.join(subdirectory)).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file() && entry.file_name() != ".gitkeep" {
            files.push((
                entry.file_name().to_str().unwrap().to_string(),
                std::fs::read(entry.path()).unwrap(),
            ));
        }
    }
    files.sort_by(|left, right| left.0.cmp(&right.0));
    files
}

#[test]
fn v1_and_v2_corpus_dispatch_remains_stable() {
    let v1_valid = corpus("valid");
    assert_eq!(v1_valid.len(), 10);
    for (name, bytes) in v1_valid {
        let v1 = parse_manifest_default(&bytes).unwrap_or_else(|e| panic!("V1 {name}: {e:?}"));
        let document = parse_manifest_document_default(&bytes)
            .unwrap_or_else(|e| panic!("document {name}: {e:?}"));
        assert_eq!(document.as_v1(), Some(&v1));
    }

    let v2_valid = corpus("v2/valid");
    assert_eq!(v2_valid.len(), 25);
    for (name, bytes) in v2_valid {
        let document =
            parse_manifest_document_default(&bytes).unwrap_or_else(|e| panic!("V2 {name}: {e:?}"));
        assert!(document.as_v2().is_some(), "{name} must remain V2");
        assert!(
            parse_manifest_default(&bytes).is_err(),
            "V1 API accepted V2 {name}"
        );
    }
}

#[test]
fn capability_requests_are_unknown_in_v1_and_v2_and_v1_api_rejects_v3() {
    for version in ["1.0", "2.0"] {
        let source = format!(
            "manifest_version = \"{version}\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\ncapability_requests = []\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n"
        );
        let error = parse_manifest_document_default(source.as_bytes()).unwrap_err();
        assert_eq!(
            error.kind(),
            ParseErrorKind::UnknownField,
            "version {version}"
        );
    }
    let v3 = "manifest_version = \"3.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\ncapability_requests = []\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    assert!(parse_manifest_document_default(v3.as_bytes())
        .unwrap()
        .as_v3()
        .is_some());
    assert_eq!(
        parse_manifest_default(v3.as_bytes()).unwrap_err().kind(),
        ParseErrorKind::UnsupportedManifestVersion
    );
}

#[test]
fn capability_field_after_entrypoint_is_version_aware_for_lf_and_crlf() {
    for newline in ["\n", "\r\n"] {
        for version in ["1.0", "2.0", "3.0"] {
            let source = format!(
                "manifest_version = \"{version}\"{newline}component_id = \"org.example.app\"{newline}component_version = \"1.0.0\"{newline}architecture = \"x86_64\"{newline}execution_backend = \"native\"{newline}[entrypoint]{newline}kind = \"native_symbol\"{newline}target = \"main\"{newline}capability_requests = []{newline}"
            );
            let offset = source.find("capability_requests").unwrap();
            let error = parse_manifest_document_default(source.as_bytes()).unwrap_err();
            let expected = if version == "3.0" {
                crate::component_manifest_parse::ParseError::new(
                    ParseErrorKind::UnexpectedSyntax,
                    SourceLocation::new(
                        offset as u32,
                        source[..offset]
                            .bytes()
                            .filter(|byte| *byte == b'\n')
                            .count() as u32
                            + 1,
                        (offset - source[..offset].rfind('\n').map_or(0, |index| index + 1)) as u16
                            + 1,
                    ),
                    Some(SourceField::CapabilityRequests),
                    ParseErrorDetail::RootAfterEntrypoint,
                )
            } else {
                crate::component_manifest_parse::ParseError::new(
                    ParseErrorKind::UnknownField,
                    SourceLocation::new(
                        offset as u32,
                        source[..offset]
                            .bytes()
                            .filter(|byte| *byte == b'\n')
                            .count() as u32
                            + 1,
                        (offset - source[..offset].rfind('\n').map_or(0, |index| index + 1)) as u16
                            + 1,
                    ),
                    None,
                    ParseErrorDetail::None,
                )
            };
            assert_eq!(error, expected, "version={version}, newline={newline:?}");
        }
    }
}
