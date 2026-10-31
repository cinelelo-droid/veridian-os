//! CM-4B-R1 §5.2 — V1 baseline export.
//!
//! Emits a deterministic per-fixture V1 report (`filename` + `OK <manifest>` or
//! `ERR <full ParseError tuple>`) using ONLY the V1-only API
//! (`parse_manifest_default`), which exists unchanged in both the CM-4A baseline
//! (`cdde4f1`) and CM-4B-R1. Running this same file against both trees and
//! diffing the reports proves zero V1 semantic and zero V1 diagnostic
//! regression. The report is written when `CM4B_R1_V1_REPORT` is set; otherwise
//! the test self-validates the fixture counts (10 valid / 97 invalid).

use crate::component_manifest_parse::parse_manifest_default;
use std::path::PathBuf;

fn corpus_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
}

/// Read every V1 fixture (regular files except `.gitkeep`), sorted by name.
/// Includes the `invalid_utf8.bin` fixture (97 invalid = 96 `.toml` + 1 `.bin`).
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

#[test]
fn v1_export_report() {
    let valid = read_v1("valid");
    let invalid = read_v1("invalid");
    assert_eq!(valid.len(), 10, "V1 valid fixture count");
    assert_eq!(invalid.len(), 97, "V1 invalid fixture count");

    let mut lines: Vec<String> = Vec::new();
    let mut ok = 0usize;
    let mut err = 0usize;
    for (name, bytes) in &valid {
        match parse_manifest_default(bytes) {
            Ok(m) => {
                lines.push(format!("valid/{name}\tOK {m:?}"));
                ok += 1;
            }
            Err(e) => panic!("valid fixture {name} should parse: {e:?}"),
        }
    }
    for (name, bytes) in &invalid {
        match parse_manifest_default(bytes) {
            Ok(m) => panic!("invalid fixture {name} should error, got Ok({m:?})"),
            Err(e) => {
                lines.push(format!("invalid/{name}\tERR {e:?}"));
                err += 1;
            }
        }
    }
    assert_eq!(ok, 10, "V1 valid parsed");
    assert_eq!(err, 97, "V1 invalid rejected");

    lines.sort();
    let report = lines.join("\n") + "\n";
    if let Ok(path) = std::env::var("CM4B_R1_V1_REPORT") {
        std::fs::write(&path, &report).unwrap_or_else(|e| panic!("write {path}: {e}"));
        eprintln!("v1_export_report: wrote {} lines to {path}", lines.len());
    }
}
