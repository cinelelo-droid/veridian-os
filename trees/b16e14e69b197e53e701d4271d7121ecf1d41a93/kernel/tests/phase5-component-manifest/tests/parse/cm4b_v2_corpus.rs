//! CM-4B-R1 §6 — exact V2 corpus inventory.
//!
//! The on-disk `corpus/v2/{valid,invalid}` directories are compared against
//! explicit expected inventories. The listing rejects extra files, missing
//! files, unexpected extensions, subdirectories, symlinks (when detectable),
//! non-UTF-8 filenames and nested paths. After the inventory is proven exact,
//! every declared fixture is executed (valid → V2 parse; invalid → rejected with
//! a §8-consistent location).

mod common;

use common::assert_error_location_consistent;
use crate::component_manifest_parse::{parse_manifest, parse_manifest_document_default};
use crate::component_manifest_test_support::compare_inventory;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const V2_VALID_EXPECTED: &[&str] = &[
    "absent_arrays.toml",
    "crlf.toml",
    "duplicates_preserved.toml",
    "empty_arrays.toml",
    "empty_multiline.toml",
    "linux_backend.toml",
    "max_16_provided.toml",
    "max_32_required.toml",
    "multi_provided_multiline.toml",
    "multi_provided_single_line.toml",
    "multiline_blank_comment.toml",
    "multiline_crlf.toml",
    "multiline_trailing_comment.toml",
    "provided_and_required_same.toml",
    "required_component.toml",
    "required_mixed.toml",
    "required_multiline.toml",
    "required_service.toml",
    "root_order_variant.toml",
    "same_text_diff_kind.toml",
    "self_dependency_preserved.toml",
    "single_line_trailing_comment.toml",
    "single_provided.toml",
    "spaces_around.toml",
    "with_display_and_limits.toml",
];

const V2_INVALID_EXPECTED: &[&str] = &[
    "array_element.toml",
    "array_expected.toml",
    "array_value_close_bracket.toml",
    "assignment_inside_array.toml",
    "backend_mismatch.toml",
    "bad_component_id_00.toml",
    "bad_component_id_01.toml",
    "bad_component_id_02.toml",
    "bad_component_id_03.toml",
    "bad_component_id_04.toml",
    "bad_component_id_05.toml",
    "bad_component_id_06.toml",
    "bad_component_id_07.toml",
    "bad_component_id_08.toml",
    "bad_component_id_09.toml",
    "bad_component_id_10.toml",
    "bad_dep_service_id_00.toml",
    "bad_dep_service_id_01.toml",
    "bad_dep_service_id_02.toml",
    "bad_dep_service_id_03.toml",
    "bad_dep_service_id_04.toml",
    "bad_dep_service_id_05.toml",
    "bad_dep_service_id_06.toml",
    "bad_dep_service_id_07.toml",
    "bad_dep_service_id_08.toml",
    "bad_dep_service_id_09.toml",
    "bad_dep_service_id_10.toml",
    "bad_service_id_00.toml",
    "bad_service_id_01.toml",
    "bad_service_id_02.toml",
    "bad_service_id_03.toml",
    "bad_service_id_04.toml",
    "bad_service_id_05.toml",
    "bad_service_id_06.toml",
    "bad_service_id_07.toml",
    "bad_service_id_08.toml",
    "bad_service_id_09.toml",
    "bad_service_id_10.toml",
    "bool_element.toml",
    "dup_provided_field.toml",
    "dup_required_field.toml",
    "empty_string_element.toml",
    "escape_in_provided.toml",
    "escape_in_required.toml",
    "escape_newline.toml",
    "extra_bad_id_00.toml",
    "extra_bad_id_01.toml",
    "extra_bad_id_02.toml",
    "extra_bad_id_03.toml",
    "extra_bad_nested.toml",
    "extra_close_no_open.toml",
    "extra_escape_2.toml",
    "extra_multiline_string_2.toml",
    "extra_nonstring_2.toml",
    "extra_prefix_00.toml",
    "extra_prefix_01.toml",
    "extra_prefix_02.toml",
    "extra_prefix_03.toml",
    "extra_prefix_04.toml",
    "extra_prefix_05.toml",
    "extra_two_elem_required.toml",
    "extra_unterminated_2.toml",
    "field_after_entrypoint.toml",
    "garbage_after_close.toml",
    "garbage_after_multiline_close.toml",
    "int_element.toml",
    "int_element_required.toml",
    "literal_string.toml",
    "lone_comma_line.toml",
    "missing_comma_multiline.toml",
    "missing_comma_single.toml",
    "missing_id_component.toml",
    "missing_id_service.toml",
    "multiline_string_element.toml",
    "no_comma_two_single.toml",
    "table_inside_array.toml",
    "tokens_after_comma.toml",
    "too_many_provided_17.toml",
    "too_many_required_33.toml",
    "trailing_comma_single.toml",
    "trailing_comma_single2.toml",
    "two_elements_one_line.toml",
    "unknown_prefix_00.toml",
    "unknown_prefix_01.toml",
    "unknown_prefix_02.toml",
    "unknown_prefix_03.toml",
    "unknown_prefix_04.toml",
    "unknown_prefix_05.toml",
    "unknown_prefix_06.toml",
    "unknown_prefix_07.toml",
    "unknown_prefix_08.toml",
    "unknown_prefix_09.toml",
    "unknown_prefix_10.toml",
    "unknown_prefix_11.toml",
    "unknown_prefix_12.toml",
    "unknown_prefix_13.toml",
    "unknown_prefix_14.toml",
    "unknown_prefix_15.toml",
    "unterminated_multiline.toml",
    "unterminated_provided.toml",
    "unterminated_required.toml",
    "v1_with_v2_field.toml",
    "version_2_1.toml",
    "version_3_0.toml",
];

fn corpus_v2_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
        .join("v2")
}

/// Strictly list a directory, rejecting subdirectories, symlinks, non-UTF-8
/// filenames and nested paths. Returns every regular file name (including
/// non-`.toml`, so an unexpected extension shows up as an inventory extra).
fn list_dir_strict(dir: &Path, label: &str) -> BTreeSet<String> {
    let rd = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()));
    let mut found = BTreeSet::new();
    for entry in rd {
        let entry = entry.unwrap();
        let raw = entry.file_name();
        // Non-UTF-8 filename is rejected.
        let name = raw
            .to_str()
            .unwrap_or_else(|| panic!("{label}: non-UTF-8 filename {raw:?}"))
            .to_string();
        // Nested path (a directory entry name must never contain a separator).
        assert!(
            !name.contains('/') && !name.contains('\\'),
            "{label}: nested path entry {name:?}"
        );
        let ft = entry
            .file_type()
            .unwrap_or_else(|e| panic!("{label}: file_type {name}: {e}"));
        // Symlink (when detectable) is rejected.
        assert!(!ft.is_symlink(), "{label}: symlink not allowed: {name}");
        // Subdirectory is rejected.
        assert!(!ft.is_dir(), "{label}: subdirectory not allowed: {name}");
        // Only regular files remain.
        assert!(ft.is_file(), "{label}: not a regular file: {name}");
        found.insert(name);
    }
    found
}

fn assert_inventory(dir: &Path, expected: &[&str], label: &str) {
    let found = list_dir_strict(dir, label);
    let exp: BTreeSet<String> = expected.iter().map(|s| (*s).to_string()).collect();
    // Sanity: the expected inventory itself has no duplicates / is well-formed.
    assert_eq!(
        exp.len(),
        expected.len(),
        "{label}: duplicate expected name"
    );
    compare_inventory(&found, &exp).unwrap_or_else(|d| {
        panic!(
            "{label}: inventory mismatch\n  missing: {:?}\n  extra: {:?}",
            d.missing, d.extra
        )
    });
}

fn read_fixture(dir: &Path, name: &str) -> Vec<u8> {
    std::fs::read(dir.join(name)).unwrap_or_else(|e| panic!("read {name}: {e}"))
}

#[test]
fn v2_valid_inventory_exact_and_parses() {
    let dir = corpus_v2_root().join("valid");
    assert_inventory(&dir, V2_VALID_EXPECTED, "corpus/v2/valid");
    assert_eq!(V2_VALID_EXPECTED.len(), 25, "valid inventory size");
    for name in V2_VALID_EXPECTED {
        let bytes = read_fixture(&dir, name);
        let parsed = parse_manifest_document_default(&bytes)
            .unwrap_or_else(|e| panic!("valid fixture {name} failed: {e:?}"));
        assert!(
            parsed.as_v2().is_some(),
            "valid fixture {name} should be V2"
        );
    }
}

#[test]
fn v2_invalid_inventory_exact_and_rejected() {
    let dir = corpus_v2_root().join("invalid");
    assert_inventory(&dir, V2_INVALID_EXPECTED, "corpus/v2/invalid");
    assert_eq!(V2_INVALID_EXPECTED.len(), 104, "invalid inventory size");
    for name in V2_INVALID_EXPECTED {
        let bytes = read_fixture(&dir, name);
        if *name == "version_3_0.toml" {
            // The fixture remains part of the frozen V2 invalid inventory:
            // the V1-only API must reject a non-V1 version. The document API
            // now dispatches 3.0 to CM-5B and is tested by the V3 corpus.
            let error = parse_manifest(
                &bytes,
                crate::component_manifest_parse::ParseLimits::default_profile(),
            )
            .expect_err("V1-only API must reject Schema V3");
            assert_error_location_consistent(&bytes, &error);
            continue;
        }
        match parse_manifest_document_default(&bytes) {
            Ok(p) => panic!("invalid fixture {name} should be rejected, got Ok({p:?})"),
            Err(e) => assert_error_location_consistent(&bytes, &e),
        }
    }
}
