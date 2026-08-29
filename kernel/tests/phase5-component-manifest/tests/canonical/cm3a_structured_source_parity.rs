//! CM-3A structured/source canonical parity.
//!
//! For ≥ 10 000 deterministic cases:
//! 1. Generate SourceManifestParts
//! 2. Build SourceManifest::try_from_parts
//! 3. Canonicalize directly
//! 4. Emit source TOML (test-only)
//! 5. Parse the emitted TOML
//! 6. Canonicalize the parsed result
//! 7. Compare: canonicalize(structured) == canonicalize(parse(emit(structured)))
//!
//! Seed: 0xC3A0_PARITY_0001

use crate::component_manifest_canonical::canonicalize;
use crate::component_manifest_parse::parse_manifest_default;
use crate::component_manifest_test_support::{
    emit_source_toml, generate_valid_parts, EmitOptions, SplitMix64,
};
use crate::component_manifest_types::SourceManifest;

const CASES: usize = 10_000;
const SEED: u64 = 0xC3A0_A000_0001;

#[test]
fn structured_source_parity_10k() {
    let mut rng = SplitMix64::new(SEED);
    let mut mismatches: u64 = 0;

    for i in 0..CASES {
        let parts = generate_valid_parts(&mut rng);
        let source = SourceManifest::try_from_parts(parts).unwrap();

        // Step 3: canonicalize directly
        let canonical_direct = canonicalize(&source);

        // Step 4: emit source TOML
        let toml = emit_source_toml(&source, &EmitOptions::default());

        // Step 5: parse
        let parsed = parse_manifest_default(toml.as_bytes())
            .unwrap_or_else(|e| panic!("case {i}: parse error: {e:?}"));

        // Step 6: canonicalize parsed
        let canonical_parsed = canonicalize(&parsed);

        // Step 7: compare
        if canonical_direct != canonical_parsed {
            mismatches += 1;
            eprintln!(
                "MISMATCH at case {i}, seed {SEED:#x}\n\
                 source id={:?} ver={:?} arch={:?} backend={:?}",
                source.component_id(),
                source.component_version(),
                source.architecture(),
                source.execution_backend(),
            );
        }
    }

    assert_eq!(
        mismatches, 0,
        "expected 0 mismatches in {CASES} cases, got {mismatches}"
    );
}
