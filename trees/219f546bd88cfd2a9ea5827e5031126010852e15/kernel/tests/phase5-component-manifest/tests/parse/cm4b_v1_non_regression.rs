//! CM-4B-R1 §5 — V1 non-regression closure.
//!
//! Proves that adding Schema V2 did not change V1 behaviour:
//! 1. Every V1 valid fixture parses to the same `SourceManifest` via the
//!    V1-only API and via the version-dispatch API (as V1).
//! 2. (§5.1) Every V1 invalid fixture errors with the **full** identical
//!    `ParseError` (kind + field + detail + location) via both APIs, except the
//!    single corpus case intentionally reinterpreted as a valid V2 document.
//! 3. `parse_manifest_default` remains V1-only (rejects `2.0`).
//! 4. V2 fields used in a V1 document remain `UnknownField`.
//!
//! §5.2 (baseline comparison against the CM-4A head `cdde4f1`) is performed by
//! `cm4b_r1_v1_export.rs` + `scripts/run-cm4b-r1-v1-baseline.sh` and recorded in
//! `evidence/CM4B_R1_V1_NON_REGRESSION.md`.

use crate::component_manifest_parse::{
    parse_manifest_default, parse_manifest_document_default, ParseErrorKind,
};
use std::path::PathBuf;

fn corpus_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
}

/// Read every V1 fixture (regular files except `.gitkeep`), sorted by name.
/// Includes `invalid_utf8.bin` (97 invalid = 96 `.toml` + 1 `.bin`).
fn read_v1(sub: &str) -> Vec<(String, Vec<u8>)> {
    let dir = corpus_root().join(sub);
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let entry = entry.unwrap();
        if !entry.file_type().unwrap().is_file() {
            continue;
        }
        let name = entry.file_name().to_str().unwrap().to_string();
        if name == ".gitkeep" {
            continue;
        }
        out.push((name, std::fs::read(entry.path()).unwrap()));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// The single V1 invalid corpus fixture intentionally reinterpreted by the
/// version-dispatch API as a valid V2 document (`manifest_version = "2.0"`).
const REINTERPRETED_AS_V2: &str = "unsupported_schema.toml";

#[test]
fn v1_valid_fixtures_parse_identically() {
    let fixtures = read_v1("valid");
    assert_eq!(fixtures.len(), 10, "V1 valid fixture count");
    for (name, bytes) in &fixtures {
        let via_v1 = parse_manifest_default(bytes)
            .unwrap_or_else(|e| panic!("V1 API failed on valid {name}: {e:?}"));
        let via_doc = parse_manifest_document_default(bytes)
            .unwrap_or_else(|e| panic!("document API failed on valid {name}: {e:?}"));
        let as_v1 = via_doc
            .as_v1()
            .unwrap_or_else(|| panic!("valid {name} should dispatch to V1"));
        assert_eq!(&via_v1, as_v1, "V1 API and document API disagree on {name}");
    }
}

/// §5.1 — full `ParseError` parity between the V1-only API and the
/// version-dispatch API for every V1 invalid fixture (kind + field + detail +
/// location compared integrally), except the reinterpreted-as-V2 case.
#[test]
fn v1_invalid_api_parity_full_error() {
    let fixtures = read_v1("invalid");
    assert_eq!(fixtures.len(), 97, "V1 invalid fixture count");
    let mut compared = 0usize;
    let mut reinterpreted = 0usize;
    for (name, bytes) in &fixtures {
        let e1 = parse_manifest_default(bytes)
            .err()
            .unwrap_or_else(|| panic!("V1 API should reject invalid {name}"));
        if name == REINTERPRETED_AS_V2 {
            let p = parse_manifest_document_default(bytes)
                .unwrap_or_else(|e| panic!("{name} should now parse as V2: {e:?}"));
            assert!(p.as_v2().is_some(), "{name} should dispatch to V2");
            reinterpreted += 1;
            continue;
        }
        let e2 = parse_manifest_document_default(bytes)
            .err()
            .unwrap_or_else(|| panic!("document API should reject invalid {name}"));
        // Integral comparison: kind + field + detail + location.
        assert_eq!(e1, e2, "full ParseError parity mismatch on {name}");
        compared += 1;
    }
    assert_eq!(
        compared, 96,
        "96 invalid fixtures compared with full parity"
    );
    assert_eq!(reinterpreted, 1, "exactly one reinterpreted-as-V2 fixture");
}

#[test]
fn v1_only_api_rejects_2_0() {
    let src = "manifest_version = \"2.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let r = parse_manifest_default(src.as_bytes());
    assert!(matches!(
        r.err().map(|e| e.kind()),
        Some(ParseErrorKind::UnsupportedManifestVersion)
    ));
}

#[test]
fn v2_fields_in_v1_are_unknown() {
    let src = "manifest_version = \"1.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\nprovided_services = []\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n";
    let r = parse_manifest_default(src.as_bytes());
    let e = match r {
        Err(e) => e,
        Ok(_) => panic!("V1 with V2 field must error"),
    };
    assert_eq!(e.kind(), ParseErrorKind::UnknownField);

    let r2 = parse_manifest_document_default(src.as_bytes());
    let e2 = match r2 {
        Err(e) => e,
        Ok(_) => panic!("document API: V1 with V2 field must error"),
    };
    assert_eq!(e2.kind(), ParseErrorKind::UnknownField);
}

#[test]
fn v2_field_after_entrypoint_in_v1_unknown_or_root_after() {
    let src = "manifest_version = \"1.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\nrequired_dependencies = []\n";
    let r = parse_manifest_default(src.as_bytes());
    assert!(r.is_err());
}
