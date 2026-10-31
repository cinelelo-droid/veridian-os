//! CM-3C source-spelling fingerprint equivalence (24 000) and structured/source
//! fingerprint parity (10 000).

use crate::component_manifest_canonical::{canonicalize, fingerprint_v1};
use crate::component_manifest_parse::parse_manifest_default;
use crate::component_manifest_test_support::{
    emit_source_toml, generate_valid_parts, EmitOptions, LineEnding, RootCommentPlacement,
    RootFieldOrder, SplitMix64, TrailingCommentField,
};
use crate::component_manifest_types::SourceManifest;

fn fp_bytes(source: &SourceManifest) -> [u8; 32] {
    let canon = canonicalize(source);
    fingerprint_v1(&canon).into_bytes()
}

fn variant_options() -> [EmitOptions; 12] {
    [
        EmitOptions::default(), // LF, schema order, spaces
        EmitOptions {
            line_ending: LineEnding::Crlf, // CRLF
            ..EmitOptions::default()
        },
        EmitOptions {
            spaces_around_eq: false, // tabs around =
            ..EmitOptions::default()
        },
        EmitOptions {
            header_comment: true, // header comment
            ..EmitOptions::default()
        },
        EmitOptions {
            blank_lines_after_mv: 3, // blank lines
            ..EmitOptions::default()
        },
        EmitOptions {
            comment_lines_after_mv: 2, // comment lines
            ..EmitOptions::default()
        },
        EmitOptions {
            root_order: RootFieldOrder::Reverse, // reverse order
            ..EmitOptions::default()
        },
        EmitOptions {
            root_order: RootFieldOrder::Rotated(3), // rotation
            ..EmitOptions::default()
        },
        EmitOptions {
            final_newline: false, // final newline absent
            ..EmitOptions::default()
        },
        EmitOptions {
            trailing_comment_on: TrailingCommentField::ComponentId, // trailing comment
            ..EmitOptions::default()
        },
        EmitOptions {
            trailing_comment_on: TrailingCommentField::EntrypointKind, // trailing comment 2
            ..EmitOptions::default()
        },
        EmitOptions {
            line_ending: LineEnding::Crlf,
            root_comment: RootCommentPlacement::AfterComponentId, // optional ordering / root comment
            blank_lines_after_mv: 1,
            ..EmitOptions::default()
        },
    ]
}

#[test]
fn source_spelling_fingerprint_equivalence_24k() {
    let mut rng = SplitMix64::new(0xC3C0_E000_0001);
    let variants = variant_options();
    let mut total: u64 = 0;
    let mut class_counts = [0u64; 12];

    for base_idx in 0..2_000usize {
        let parts = generate_valid_parts(&mut rng);
        let source = SourceManifest::try_from_parts(parts).unwrap();
        let reference = fp_bytes(&source);

        for (vi, opts) in variants.iter().enumerate() {
            let toml = emit_source_toml(&source, opts);
            let parsed = parse_manifest_default(toml.as_bytes())
                .unwrap_or_else(|e| panic!("base {base_idx} variant {vi}: parse error: {e:?}"));
            let fp = fp_bytes(&parsed);
            assert_eq!(
                fp, reference,
                "base {base_idx} variant {vi}: fingerprint mismatch"
            );
            total += 1;
            class_counts[vi] += 1;
        }
    }

    for (vi, &count) in class_counts.iter().enumerate() {
        assert_eq!(count, 2_000, "transformation class {vi} was ignored");
    }
    assert!(
        total >= 24_000,
        "expected ≥ 24 000 fingerprints, got {total}"
    );
}

#[test]
fn structured_source_fingerprint_parity_10k() {
    let mut rng = SplitMix64::new(0xC3C0_A000_0001);
    let mut mismatches: u64 = 0;

    for i in 0..10_000usize {
        let parts = generate_valid_parts(&mut rng);
        let source = SourceManifest::try_from_parts(parts).unwrap();

        let direct = fp_bytes(&source);

        let toml = emit_source_toml(&source, &EmitOptions::default());
        let parsed =
            parse_manifest_default(toml.as_bytes()).unwrap_or_else(|e| panic!("case {i}: {e:?}"));
        let via_parse = fp_bytes(&parsed);

        if direct != via_parse {
            mismatches += 1;
            eprintln!("MISMATCH at case {i}: direct={direct:02x?} via_parse={via_parse:02x?}");
        }
    }

    assert_eq!(mismatches, 0, "expected 0 mismatches, got {mismatches}");
}
