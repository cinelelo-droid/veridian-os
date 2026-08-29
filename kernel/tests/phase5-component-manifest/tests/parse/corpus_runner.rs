//! Corpus runner with exact inventory of expected files.

use crate::component_manifest_parse::{parse_manifest_default, ParseErrorKind};
use crate::component_manifest_test_support::compare_inventory;
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

fn corpus_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
}

const VALID_EXPECTED: &[&str] = &[
    "boundary_display_96.toml",
    "boundary_linux_192.toml",
    "boundary_native_64.toml",
    "boundary_resource_max.toml",
    "comments_and_trailing.toml",
    "crlf_order.toml",
    "display_hash.toml",
    "full_optionals.toml",
    "minimal_linux.toml",
    "minimal_native.toml",
];

/// Exact invalid inventory — every on-disk file must appear here, and every
/// entry here must exist on disk. Kinds are the minimum contract; full
/// location/field matrices live in `cm2a_r2_locations.rs`.
const INVALID_EXPECTED: &[(&str, ParseErrorKind)] = &[
    ("array_of_tables.toml", ParseErrorKind::UnexpectedSyntax),
    ("array_value.toml", ParseErrorKind::UnexpectedSyntax),
    (
        "backend_mismatch.toml",
        ParseErrorKind::BackendEntrypointMismatch,
    ),
    ("bare_cr.toml", ParseErrorKind::InvalidLineEnding),
    ("binary_int.toml", ParseErrorKind::InvalidInteger),
    ("boolean_value.toml", ParseErrorKind::InvalidInteger),
    ("cpu_above_u32_max.toml", ParseErrorKind::IntegerOverflow),
    ("cpu_u64_max.toml", ParseErrorKind::IntegerOverflow),
    ("cpu_u64_overflow.toml", ParseErrorKind::IntegerOverflow),
    (
        "cpu_very_large_integer.toml",
        ParseErrorKind::IntegerOverflow,
    ),
    ("crcrlf.toml", ParseErrorKind::InvalidLineEnding),
    ("datetime.toml", ParseErrorKind::UnexpectedSyntax),
    ("dependencies_field.toml", ParseErrorKind::UnknownField),
    ("display_del.toml", ParseErrorKind::InvalidFieldValue),
    ("display_empty.toml", ParseErrorKind::InvalidFieldValue),
    ("display_newline.toml", ParseErrorKind::InvalidString),
    ("display_nul.toml", ParseErrorKind::InvalidFieldValue),
    ("display_oversized.toml", ParseErrorKind::InvalidFieldValue),
    ("display_u0085.toml", ParseErrorKind::InvalidFieldValue),
    ("display_u061c.toml", ParseErrorKind::InvalidFieldValue),
    ("display_u200e.toml", ParseErrorKind::InvalidFieldValue),
    ("display_u200f.toml", ParseErrorKind::InvalidFieldValue),
    ("display_u2028.toml", ParseErrorKind::InvalidFieldValue),
    ("display_u2029.toml", ParseErrorKind::InvalidFieldValue),
    ("display_u202a.toml", ParseErrorKind::InvalidFieldValue),
    ("display_u202e.toml", ParseErrorKind::InvalidFieldValue),
    ("display_u2066.toml", ParseErrorKind::InvalidFieldValue),
    ("display_u2069.toml", ParseErrorKind::InvalidFieldValue),
    ("dotted_key.toml", ParseErrorKind::UnexpectedSyntax),
    ("double_slash_path.toml", ParseErrorKind::InvalidFieldValue),
    (
        "duplicate_architecture.toml",
        ParseErrorKind::DuplicateField,
    ),
    (
        "duplicate_component_id.toml",
        ParseErrorKind::DuplicateField,
    ),
    (
        "duplicate_component_version.toml",
        ParseErrorKind::DuplicateField,
    ),
    ("duplicate_cpu.toml", ParseErrorKind::DuplicateField),
    (
        "duplicate_display_name.toml",
        ParseErrorKind::DuplicateField,
    ),
    (
        "duplicate_entrypoint_table.toml",
        ParseErrorKind::TableRedefined,
    ),
    (
        "duplicate_entrypoint_target.toml",
        ParseErrorKind::DuplicateField,
    ),
    (
        "duplicate_execution_backend.toml",
        ParseErrorKind::DuplicateField,
    ),
    ("duplicate_kind.toml", ParseErrorKind::DuplicateField),
    (
        "duplicate_manifest_version.toml",
        ParseErrorKind::DuplicateField,
    ),
    ("duplicate_memory.toml", ParseErrorKind::DuplicateField),
    ("duplicate_storage.toml", ParseErrorKind::DuplicateField),
    ("empty_target.toml", ParseErrorKind::InvalidFieldValue),
    ("escape_string.toml", ParseErrorKind::UnexpectedSyntax),
    ("exponent.toml", ParseErrorKind::InvalidInteger),
    ("float_value.toml", ParseErrorKind::InvalidInteger),
    ("hex_int.toml", ParseErrorKind::InvalidInteger),
    ("inline_table.toml", ParseErrorKind::UnknownField),
    (
        "invalid_component_id.toml",
        ParseErrorKind::InvalidFieldValue,
    ),
    (
        "invalid_component_version.toml",
        ParseErrorKind::InvalidFieldValue,
    ),
    (
        "invalid_manifest_version_format.toml",
        ParseErrorKind::InvalidManifestVersion,
    ),
    ("invalid_utf8.bin", ParseErrorKind::InvalidUtf8),
    ("leading_zero.toml", ParseErrorKind::InvalidInteger),
    ("linux_backslash.toml", ParseErrorKind::UnexpectedSyntax),
    ("linux_dot.toml", ParseErrorKind::InvalidFieldValue),
    ("linux_dotdot.toml", ParseErrorKind::InvalidFieldValue),
    (
        "linux_native_mismatch.toml",
        ParseErrorKind::BackendEntrypointMismatch,
    ),
    ("linux_root_path.toml", ParseErrorKind::InvalidFieldValue),
    ("literal_string.toml", ParseErrorKind::UnexpectedSyntax),
    (
        "manifest_version_not_first.toml",
        ParseErrorKind::ManifestVersionMustBeFirst,
    ),
    ("missing_architecture.toml", ParseErrorKind::MissingField),
    ("missing_component_id.toml", ParseErrorKind::MissingField),
    (
        "missing_component_version.toml",
        ParseErrorKind::MissingField,
    ),
    ("missing_entrypoint_kind.toml", ParseErrorKind::MissingField),
    (
        "missing_entrypoint_table.toml",
        ParseErrorKind::MissingField,
    ),
    (
        "missing_entrypoint_target.toml",
        ParseErrorKind::MissingField,
    ),
    (
        "missing_execution_backend.toml",
        ParseErrorKind::MissingField,
    ),
    (
        "missing_manifest_version.toml",
        ParseErrorKind::ManifestVersionMustBeFirst,
    ),
    (
        "multiline_basic_string.toml",
        ParseErrorKind::UnexpectedSyntax,
    ),
    (
        "native_symbol_empty.toml",
        ParseErrorKind::InvalidFieldValue,
    ),
    (
        "native_symbol_invalid_char.toml",
        ParseErrorKind::InvalidFieldValue,
    ),
    (
        "native_symbol_oversized.toml",
        ParseErrorKind::InvalidFieldValue,
    ),
    ("negative_int.toml", ParseErrorKind::InvalidInteger),
    ("octal_int.toml", ParseErrorKind::InvalidInteger),
    ("path_traversal.toml", ParseErrorKind::InvalidFieldValue),
    ("plus_prefix.toml", ParseErrorKind::InvalidInteger),
    ("quoted_dotted_key.toml", ParseErrorKind::UnexpectedSyntax),
    ("quoted_key.toml", ParseErrorKind::UnexpectedSyntax),
    ("relative_path.toml", ParseErrorKind::InvalidFieldValue),
    (
        "root_after_entrypoint.toml",
        ParseErrorKind::UnexpectedSyntax,
    ),
    (
        "root_field_after_entrypoint.toml",
        ParseErrorKind::UnexpectedSyntax,
    ),
    ("trailing_garbage.toml", ParseErrorKind::UnexpectedSyntax),
    (
        "trailing_slash_path.toml",
        ParseErrorKind::InvalidFieldValue,
    ),
    ("u64_overflow.toml", ParseErrorKind::IntegerOverflow),
    ("underscore_int.toml", ParseErrorKind::InvalidInteger),
    ("unknown_arch.toml", ParseErrorKind::InvalidFieldValue),
    ("unknown_backend.toml", ParseErrorKind::InvalidFieldValue),
    (
        "unknown_entrypoint_field.toml",
        ParseErrorKind::UnknownField,
    ),
    (
        "unknown_entrypoint_kind.toml",
        ParseErrorKind::InvalidFieldValue,
    ),
    ("unknown_metadata.toml", ParseErrorKind::UnknownField),
    ("unknown_table.toml", ParseErrorKind::UnexpectedSyntax),
    (
        "unknown_table_prefix.toml",
        ParseErrorKind::UnexpectedSyntax,
    ),
    (
        "unsupported_schema.toml",
        ParseErrorKind::UnsupportedManifestVersion,
    ),
    ("unterminated_string.toml", ParseErrorKind::InvalidString),
    ("zero_cpu.toml", ParseErrorKind::InvalidFieldValue),
    ("zero_memory.toml", ParseErrorKind::InvalidFieldValue),
    ("zero_storage.toml", ParseErrorKind::InvalidFieldValue),
];

fn list_regular_files(dir: &std::path::Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let ft = entry.file_type().unwrap();
        assert!(
            !ft.is_dir(),
            "unexpected subdirectory in corpus: {:?}",
            entry.path()
        );
        // Symlinks: if detected as symlink, reject (Windows may not report).
        #[cfg(unix)]
        assert!(!ft.is_symlink(), "unexpected symlink: {:?}", entry.path());
        found.insert(entry.file_name().to_string_lossy().into_owned());
    }
    found
}

#[test]
fn exact_valid_inventory() {
    let dir = corpus_root().join("valid");
    let found = list_regular_files(&dir);
    let expected: BTreeSet<_> = VALID_EXPECTED.iter().map(|s| (*s).to_string()).collect();
    compare_inventory(&found, &expected).unwrap_or_else(|d| {
        panic!(
            "valid corpus mismatch missing={:?} extra={:?}",
            d.missing, d.extra
        )
    });
    for name in VALID_EXPECTED {
        let bytes = fs::read(dir.join(name)).unwrap();
        parse_manifest_default(&bytes).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    }
}

#[test]
fn exact_invalid_inventory_and_kinds() {
    let dir = corpus_root().join("invalid");
    let found = list_regular_files(&dir);
    let expected: BTreeSet<_> = INVALID_EXPECTED
        .iter()
        .map(|(n, _)| (*n).to_string())
        .collect();
    compare_inventory(&found, &expected).unwrap_or_else(|d| {
        panic!(
            "invalid corpus mismatch missing={:?} extra={:?}",
            d.missing, d.extra
        )
    });
    assert_eq!(
        INVALID_EXPECTED.len(),
        expected.len(),
        "duplicate names in INVALID_EXPECTED"
    );
    for (name, want) in INVALID_EXPECTED {
        let bytes = fs::read(dir.join(name)).unwrap();
        let err = parse_manifest_default(&bytes).expect_err(&format!("{name} unexpectedly OK"));
        assert_eq!(err.kind(), *want, "{name}");
    }
}
