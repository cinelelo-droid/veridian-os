//! CM-3B source-spelling byte equivalence (24 000 canonicalizations+encodings).
//!
//! Reuses the CM-3A equivalence campaign: for ≥ 2 000 bases × 12 formatting
//! variants, parse → canonicalize → encode must produce identical bytes.
//!
//! Seed: 0xC3B0_E000_0001

use crate::component_manifest_canonical::{canonicalize, encode_v1_into};
use crate::component_manifest_parse::parse_manifest_default;
use crate::component_manifest_test_support::{
    emit_source_toml, generate_valid_parts, EmitOptions, LineEnding, RootCommentPlacement,
    RootFieldOrder, SplitMix64, TrailingCommentField,
};
use crate::component_manifest_types::SourceManifest;

const BASES: usize = 2_000;
const SEED: u64 = 0xC3B0_E000_0001;

fn variant_options() -> [EmitOptions; 12] {
    [
        EmitOptions::default(),
        EmitOptions {
            line_ending: LineEnding::Crlf,
            ..EmitOptions::default()
        },
        EmitOptions {
            spaces_around_eq: false,
            ..EmitOptions::default()
        },
        EmitOptions {
            header_comment: true,
            ..EmitOptions::default()
        },
        EmitOptions {
            blank_lines_after_mv: 3,
            ..EmitOptions::default()
        },
        EmitOptions {
            comment_lines_after_mv: 2,
            ..EmitOptions::default()
        },
        EmitOptions {
            root_order: RootFieldOrder::Reverse,
            ..EmitOptions::default()
        },
        EmitOptions {
            root_order: RootFieldOrder::Rotated(3),
            ..EmitOptions::default()
        },
        EmitOptions {
            final_newline: false,
            ..EmitOptions::default()
        },
        EmitOptions {
            trailing_comment_on: TrailingCommentField::ComponentId,
            ..EmitOptions::default()
        },
        EmitOptions {
            trailing_comment_on: TrailingCommentField::EntrypointKind,
            ..EmitOptions::default()
        },
        EmitOptions {
            line_ending: LineEnding::Crlf,
            root_comment: RootCommentPlacement::AfterComponentId,
            blank_lines_after_mv: 1,
            ..EmitOptions::default()
        },
    ]
}

fn encode_bytes(source: &SourceManifest) -> Vec<u8> {
    let canon = canonicalize(source);
    let mut buf = [0u8; 506];
    encode_v1_into(&canon, &mut buf).unwrap().to_vec()
}

#[test]
fn source_spelling_byte_equivalence_24k() {
    let mut rng = SplitMix64::new(SEED);
    let variants = variant_options();
    let mut total: u64 = 0;
    let mut class_counts = [0u64; 12];

    for base_idx in 0..BASES {
        let parts = generate_valid_parts(&mut rng);
        let source = SourceManifest::try_from_parts(parts).unwrap();
        let reference = encode_bytes(&source);

        for (vi, opts) in variants.iter().enumerate() {
            let toml = emit_source_toml(&source, opts);
            let parsed = parse_manifest_default(toml.as_bytes())
                .unwrap_or_else(|e| panic!("base {base_idx} variant {vi}: parse error: {e:?}"));
            let encoded = encode_bytes(&parsed);
            assert_eq!(
                encoded, reference,
                "base {base_idx} variant {vi}: byte mismatch"
            );
            total += 1;
            class_counts[vi] += 1;
        }
    }

    for (vi, &count) in class_counts.iter().enumerate() {
        assert_eq!(count, BASES as u64, "variant class {vi} not exercised");
    }
    assert!(total >= 24_000, "expected ≥ 24 000, got {total}");
}
