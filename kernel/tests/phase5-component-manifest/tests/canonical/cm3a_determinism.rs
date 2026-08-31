//! CM-3A determinism and panic-freedom.
//!
//! For ≥ 25 000 deterministically generated SourceManifests:
//! - canonicalize(s) == canonicalize(s) (run twice)
//! - catch_unwind proves zero panics
//!
//! Seed: 0xC3A0_DETER_0001

use crate::component_manifest_canonical::canonicalize;
use crate::component_manifest_test_support::{generate_valid_parts, SplitMix64};
use crate::component_manifest_types::SourceManifest;
use std::panic::catch_unwind;

const CASES: usize = 25_000;
const SEED: u64 = 0xC3A0_D000_0001;

#[test]
fn determinism_and_panic_freedom_25k() {
    let mut rng = SplitMix64::new(SEED);
    let mut panics: u64 = 0;
    let mut nondeterminism: u64 = 0;

    for i in 0..CASES {
        let parts = generate_valid_parts(&mut rng);
        let source = SourceManifest::try_from_parts(parts).unwrap();

        // catch_unwind: prove no panic
        let result = catch_unwind(|| {
            let c1 = canonicalize(&source);
            let c2 = canonicalize(&source);
            (c1, c2)
        });

        match result {
            Err(_) => {
                panics += 1;
                eprintln!("PANIC at iteration {i}, seed {SEED:#x}");
            }
            Ok((c1, c2)) => {
                if c1 != c2 {
                    nondeterminism += 1;
                    eprintln!(
                        "NONDETERMINISM at iteration {i}, seed {SEED:#x}\n\
                         source fields: id={:?} ver={:?} arch={:?} backend={:?}",
                        source.component_id(),
                        source.component_version(),
                        source.architecture(),
                        source.execution_backend(),
                    );
                }
            }
        }
    }

    assert_eq!(panics, 0, "expected 0 panics, got {panics}");
    assert_eq!(
        nondeterminism, 0,
        "expected 0 nondeterminism, got {nondeterminism}"
    );
}
