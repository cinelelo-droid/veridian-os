//! CM-3B structured/source byte parity (10 000 cases).
//!
//! encode(canonicalize(structured)) == encode(canonicalize(parse(emit(structured))))
//!
//! Seed: 0xC3B0_A000_0001

use crate::component_manifest_canonical::{canonicalize, encode_v1_into};
use crate::component_manifest_parse::parse_manifest_default;
use crate::component_manifest_test_support::{
    emit_source_toml, generate_valid_parts, EmitOptions, SplitMix64,
};
use crate::component_manifest_types::SourceManifest;

const CASES: usize = 10_000;
const SEED: u64 = 0xC3B0_A000_0001;

fn encode_bytes(source: &SourceManifest) -> Vec<u8> {
    let canon = canonicalize(source);
    let mut buf = [0u8; 506];
    encode_v1_into(&canon, &mut buf).unwrap().to_vec()
}

#[test]
fn structured_source_byte_parity_10k() {
    let mut rng = SplitMix64::new(SEED);
    let mut mismatches: u64 = 0;

    for i in 0..CASES {
        let parts = generate_valid_parts(&mut rng);
        let source = SourceManifest::try_from_parts(parts).unwrap();

        let direct = encode_bytes(&source);

        let toml = emit_source_toml(&source, &EmitOptions::default());
        let parsed = parse_manifest_default(toml.as_bytes())
            .unwrap_or_else(|e| panic!("case {i}: parse error: {e:?}"));
        let via_parse = encode_bytes(&parsed);

        if direct != via_parse {
            mismatches += 1;
            eprintln!(
                "MISMATCH at case {i}, seed {SEED:#x}\n  id={:?}\n  direct={:02x?}\n  via_parse={:02x?}",
                source.component_id(),
                direct,
                via_parse
            );
        }
    }

    assert_eq!(
        mismatches, 0,
        "expected 0 mismatches in {CASES}, got {mismatches}"
    );
}
