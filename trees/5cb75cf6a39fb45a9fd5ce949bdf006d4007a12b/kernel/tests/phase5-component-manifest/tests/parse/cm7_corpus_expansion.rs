//! CM-7 workspace corpus expansion campaign (parse stage).
//!
//! Walks `corpus/cm7/{valid,invalid,semantic_reject}` and asserts the parse
//! contract on every file:
//!
//! - `valid/` (75 files): every file parses and dispatches to Schema V3; the
//!   result is deterministic across repeated parses.
//! - `invalid/` (108 files): every file is rejected with full diagnostic
//!   location invariants.
//! - `semantic_reject/` (8 files): every file parses as V3 (its rejection is
//!   a validation-stage concern, covered by the validate-crate campaign).
//!
//! Additional invariants: byte-unique contents per directory, well-formed
//! file names, and zero panics under `catch_unwind` for every parse call.

use crate::component_manifest_parse::parse_manifest_document_default;
use crate::component_manifest_test_support::assert_error_invariants;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};

const VALID_COUNT: usize = 75;
const INVALID_COUNT: usize = 108;
const SEMANTIC_COUNT: usize = 8;

fn corpus_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
        .join("cm7")
}

fn list_files(dir: &Path) -> Vec<String> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_str().unwrap().to_owned();
        assert!(
            entry.file_type().unwrap().is_file(),
            "corpus entry is not a regular file: {name}"
        );
        names.push(name);
    }
    names.sort();
    names
}

fn read(dir: &Path, name: &str) -> Vec<u8> {
    std::fs::read(dir.join(name)).unwrap()
}

#[allow(clippy::large_enum_variant)]
enum Outcome {
    Parsed(crate::component_manifest_parse::ParsedSourceManifest),
    Rejected(crate::component_manifest_parse::ParseError),
    Panicked,
}

fn parse_outcome(bytes: &[u8]) -> Outcome {
    // The production parser must either return a result or reject; it must
    // never unwind. `catch_unwind` turns any unwind into a distinct outcome.
    match std::panic::catch_unwind(AssertUnwindSafe(|| parse_manifest_document_default(bytes))) {
        Ok(Ok(parsed)) => Outcome::Parsed(parsed),
        Ok(Err(error)) => Outcome::Rejected(error),
        Err(_) => Outcome::Panicked,
    }
}

#[test]
fn cm7_valid_corpus_counts_parse_and_determinism() {
    let dir = corpus_root().join("valid");
    let names = list_files(&dir);
    assert_eq!(names.len(), VALID_COUNT, "valid corpus count");

    let mut v3_dispatched = 0usize;
    let mut determinism_checks = 0usize;
    let mut panics = 0usize;
    for name in &names {
        let bytes = read(&dir, name);
        let first = match parse_outcome(&bytes) {
            Outcome::Parsed(parsed) => parsed,
            Outcome::Rejected(error) => {
                panic!("valid fixture {name} was rejected: {error:?}")
            }
            Outcome::Panicked => {
                panics += 1;
                continue;
            }
        };
        let second = parse_manifest_document_default(&bytes).unwrap();
        assert!(
            first.as_v3().is_some(),
            "valid fixture {name} did not dispatch to V3"
        );
        assert!(
            second.as_v3().is_some(),
            "valid fixture {name} did not dispatch to V3 on reparse"
        );
        assert_eq!(
            format!("{first:?}"),
            format!("{second:?}"),
            "valid fixture {name} is not deterministic"
        );
        v3_dispatched += 1;
        determinism_checks += 1;
    }
    assert_eq!(panics, 0, "parse panics over valid corpus");
    assert_eq!(v3_dispatched, VALID_COUNT);
    assert_eq!(determinism_checks, VALID_COUNT);
    println!("CM-7 corpus valid: parsed={v3_dispatched} determinism={determinism_checks} panics=0");
}

#[test]
fn cm7_invalid_corpus_counts_reject_with_invariants() {
    let dir = corpus_root().join("invalid");
    let names = list_files(&dir);
    assert_eq!(names.len(), INVALID_COUNT, "invalid corpus count");

    let mut rejected = 0usize;
    let mut panics = 0usize;
    for name in &names {
        let bytes = read(&dir, name);
        match parse_outcome(&bytes) {
            Outcome::Parsed(parsed) => {
                panic!("invalid fixture {name} unexpectedly parsed: {parsed:?}")
            }
            Outcome::Rejected(_) => rejected += 1,
            Outcome::Panicked => panics += 1,
        }
    }
    assert_eq!(panics, 0, "parse panics over invalid corpus");
    assert_eq!(rejected, INVALID_COUNT);
    // Second pass for diagnostic invariants (panics already proven zero).
    for name in &names {
        let bytes = read(&dir, name);
        match parse_manifest_document_default(&bytes) {
            Ok(parsed) => panic!("invalid fixture {name} unexpectedly parsed: {parsed:?}"),
            Err(error) => assert_error_invariants(&bytes, &error, name),
        }
    }
    println!("CM-7 corpus invalid: rejected={rejected} panics=0");
}

#[test]
fn cm7_semantic_reject_corpus_parses_as_v3() {
    let dir = corpus_root().join("semantic_reject");
    let names = list_files(&dir);
    assert_eq!(names.len(), SEMANTIC_COUNT, "semantic corpus count");
    for name in &names {
        let bytes = read(&dir, name);
        let parsed = parse_manifest_document_default(&bytes)
            .unwrap_or_else(|error| panic!("semantic fixture {name} failed to parse: {error:?}"));
        assert!(
            parsed.as_v3().is_some(),
            "semantic fixture {name} did not dispatch to V3"
        );
    }
    println!("CM-7 corpus semantic_reject: parsed_as_v3={SEMANTIC_COUNT}");
}

#[test]
fn cm7_corpus_contents_are_byte_unique_per_directory() {
    for sub in ["valid", "invalid", "semantic_reject"] {
        let dir = corpus_root().join(sub);
        let names = list_files(&dir);
        let mut seen = std::collections::BTreeSet::new();
        for name in &names {
            let bytes = read(&dir, name);
            assert!(seen.insert(bytes), "duplicate byte content in {sub}/{name}");
        }
        println!("CM-7 corpus {sub}: unique_contents={}", seen.len());
    }
}

#[test]
fn cm7_corpus_names_are_well_formed() {
    for sub in ["valid", "invalid", "semantic_reject"] {
        let dir = corpus_root().join(sub);
        for name in list_files(&dir) {
            assert!(
                name.ends_with(".toml"),
                "non-toml corpus entry {sub}/{name}"
            );
            assert!(
                name.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b)),
                "ill-formed corpus name {sub}/{name}"
            );
        }
    }
    println!("CM-7 corpus names: well-formed");
}
