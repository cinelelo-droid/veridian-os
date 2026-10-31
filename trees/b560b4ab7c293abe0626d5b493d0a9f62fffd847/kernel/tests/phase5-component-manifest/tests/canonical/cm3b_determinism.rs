//! CM-3B determinism and panic-freedom (25 000 cases).
//!
//! For each deterministic SourceManifest: compute length twice, encode into two
//! independent buffers, compare lengths and full bytes, under catch_unwind.
//!
//! Seed: 0xC3B0_D000_0001

use crate::component_manifest_canonical::{canonicalize, encode_v1_into, encoded_len_v1};
use crate::component_manifest_test_support::{generate_valid_parts, SplitMix64};
use crate::component_manifest_types::SourceManifest;
use std::panic::catch_unwind;

const CASES: usize = 25_000;
const SEED: u64 = 0xC3B0_D000_0001;

#[test]
fn determinism_and_panic_freedom_25k() {
    let mut rng = SplitMix64::new(SEED);
    let mut panics: u64 = 0;
    let mut len_nondeterminism: u64 = 0;
    let mut byte_nondeterminism: u64 = 0;

    for i in 0..CASES {
        let parts = generate_valid_parts(&mut rng);
        let source = SourceManifest::try_from_parts(parts).unwrap();
        let canon = canonicalize(&source);

        let result = catch_unwind(|| {
            let l1 = encoded_len_v1(&canon);
            let l2 = encoded_len_v1(&canon);
            let mut b1 = [0u8; 506];
            let mut b2 = [0u8; 506];
            let o1 = encode_v1_into(&canon, &mut b1).unwrap().to_vec();
            let o2 = encode_v1_into(&canon, &mut b2).unwrap().to_vec();
            (l1, l2, o1, o2)
        });

        match result {
            Err(_) => {
                panics += 1;
                eprintln!("PANIC at iteration {i}, seed {SEED:#x}");
            }
            Ok((l1, l2, o1, o2)) => {
                if l1 != l2 {
                    len_nondeterminism += 1;
                    eprintln!(
                        "LEN NONDETERMINISM at {i}, seed {SEED:#x}: {l1} vs {l2}\n  id={:?}",
                        source.component_id()
                    );
                }
                if o1 != o2 {
                    byte_nondeterminism += 1;
                    eprintln!(
                        "BYTE NONDETERMINISM at {i}, seed {SEED:#x}\n  expected len={}\n  expected hex={:02x?}\n  observed hex={:02x?}",
                        l1, o1, o2
                    );
                }
            }
        }
    }

    assert_eq!(panics, 0, "expected 0 panics, got {panics}");
    assert_eq!(
        len_nondeterminism, 0,
        "expected 0 length nondeterminism, got {len_nondeterminism}"
    );
    assert_eq!(
        byte_nondeterminism, 0,
        "expected 0 byte nondeterminism, got {byte_nondeterminism}"
    );
}
