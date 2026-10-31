//! CM-7 corpus semantic-stage campaign (validate crate).
//!
//! Pairs with the parse-crate corpus campaign:
//!
//! - Every `corpus/cm7/valid/` file parses AND passes `validate_manifest_v3`.
//! - Every `corpus/cm7/semantic_reject/` file parses but is rejected by
//!   `validate_manifest_v3` (capability conflict / redundancy rules and
//!   self-dependency rules).
//!
//! Validation is deterministic: repeated validation of the same parsed source
//! yields identical results.

use crate::component_manifest_parse::parse_manifest_document_default;
use crate::component_manifest_types::SourceManifestV3;
use crate::component_manifest_validate::validate_manifest_v3;
use std::path::{Path, PathBuf};

fn corpus_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
        .join("cm7")
}

fn list_files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_str().unwrap().to_owned())
        .collect();
    names.sort();
    names
}

fn parse_v3(dir: &Path, name: &str) -> SourceManifestV3 {
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let parsed = parse_manifest_document_default(&bytes)
        .unwrap_or_else(|error| panic!("fixture {name} failed to parse: {error:?}"));
    parsed
        .as_v3()
        .cloned()
        .unwrap_or_else(|| panic!("fixture {name} did not dispatch to V3"))
}

#[test]
fn cm7_valid_corpus_passes_validation() {
    let dir = corpus_root().join("valid");
    let names = list_files(&dir);
    assert_eq!(names.len(), 75, "valid corpus count");
    let mut validated = 0usize;
    for name in &names {
        let source = parse_v3(&dir, name);
        let first = validate_manifest_v3(&source)
            .unwrap_or_else(|error| panic!("valid fixture {name} rejected: {error:?}"));
        let second = validate_manifest_v3(&source).unwrap();
        assert_eq!(first, second, "validation of {name} is not deterministic");
        validated += 1;
    }
    println!("CM-7 corpus validation: validated={validated} deterministic={validated}");
}

#[test]
fn cm7_semantic_reject_corpus_fails_validation() {
    let dir = corpus_root().join("semantic_reject");
    let names = list_files(&dir);
    assert_eq!(names.len(), 8, "semantic corpus count");
    let mut rejected = 0usize;
    for name in &names {
        let source = parse_v3(&dir, name);
        let first = validate_manifest_v3(&source);
        let second = validate_manifest_v3(&source);
        assert!(
            first.is_err(),
            "semantic fixture {name} unexpectedly validated"
        );
        assert_eq!(
            format!("{first:?}"),
            format!("{second:?}"),
            "rejection of {name} is not deterministic"
        );
        rejected += 1;
    }
    println!("CM-7 corpus semantic rejection: rejected={rejected}");
}
