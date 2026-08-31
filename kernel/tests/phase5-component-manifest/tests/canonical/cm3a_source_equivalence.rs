//! CM-3A source-spelling equivalence.
//!
//! For ≥ 2 000 base manifests, emit ≥ 12 formatting variants each, parse each
//! variant, canonicalize, and prove all variants yield the same CanonicalManifest.
//!
//! Minimum: 2 000 bases × 12 variants = 24 000 canonicalizations.

use crate::component_manifest_canonical::canonicalize;
use crate::component_manifest_parse::parse_manifest_default;
use crate::component_manifest_test_support::{
    emit_source_toml, EmitOptions, LineEnding, RootCommentPlacement, RootFieldOrder,
    TrailingCommentField,
};
use crate::component_manifest_test_support::{generate_valid_parts, SplitMix64};
use crate::component_manifest_types::SourceManifest;

const BASES: usize = 2_000;
const SEED: u64 = 0xC3A0_E000_0001;

/// 12 distinct formatting variants per base.
fn variant_options() -> [EmitOptions; 12] {
    [
        // 0: plain LF, schema order
        EmitOptions::default(),
        // 1: CRLF
        EmitOptions {
            line_ending: LineEnding::Crlf,
            ..EmitOptions::default()
        },
        // 2: tabs around =
        EmitOptions {
            spaces_around_eq: false,
            ..EmitOptions::default()
        },
        // 3: header comment
        EmitOptions {
            header_comment: true,
            ..EmitOptions::default()
        },
        // 4: blank lines after MV
        EmitOptions {
            blank_lines_after_mv: 3,
            ..EmitOptions::default()
        },
        // 5: comment lines after MV
        EmitOptions {
            comment_lines_after_mv: 2,
            ..EmitOptions::default()
        },
        // 6: reverse root order
        EmitOptions {
            root_order: RootFieldOrder::Reverse,
            ..EmitOptions::default()
        },
        // 7: rotated root order
        EmitOptions {
            root_order: RootFieldOrder::Rotated(3),
            ..EmitOptions::default()
        },
        // 8: no final newline
        EmitOptions {
            final_newline: false,
            ..EmitOptions::default()
        },
        // 9: trailing comment on component_id
        EmitOptions {
            trailing_comment_on: TrailingCommentField::ComponentId,
            ..EmitOptions::default()
        },
        // 10: trailing comment on entrypoint_kind (always present)
        EmitOptions {
            trailing_comment_on: TrailingCommentField::EntrypointKind,
            ..EmitOptions::default()
        },
        // 11: root comment after component_id + CRLF + blank lines
        EmitOptions {
            line_ending: LineEnding::Crlf,
            root_comment: RootCommentPlacement::AfterComponentId,
            blank_lines_after_mv: 1,
            ..EmitOptions::default()
        },
    ]
}

#[test]
fn source_spelling_equivalence_24k() {
    let mut rng = SplitMix64::new(SEED);
    let variants = variant_options();
    let mut total_canonicalizations: u64 = 0;
    let mut class_counts = [0u64; 12];

    for base_idx in 0..BASES {
        let parts = generate_valid_parts(&mut rng);
        let source = SourceManifest::try_from_parts(parts).unwrap();

        // Canonicalize the structured source directly as reference
        let reference = canonicalize(&source);

        for (vi, opts) in variants.iter().enumerate() {
            let toml = emit_source_toml(&source, opts);
            let parsed = parse_manifest_default(toml.as_bytes())
                .unwrap_or_else(|e| panic!("base {base_idx} variant {vi}: parse error: {e:?}"));
            let canonical = canonicalize(&parsed);
            assert_eq!(
                canonical, reference,
                "base {base_idx} variant {vi}: canonical mismatch"
            );
            total_canonicalizations += 1;
            class_counts[vi] += 1;
        }
    }

    // Prove no class was ignored
    for (vi, &count) in class_counts.iter().enumerate() {
        assert_eq!(count, BASES as u64, "variant class {vi} was not exercised");
    }
    assert!(
        total_canonicalizations >= 24_000,
        "expected ≥ 24 000 canonicalizations, got {total_canonicalizations}"
    );
}
