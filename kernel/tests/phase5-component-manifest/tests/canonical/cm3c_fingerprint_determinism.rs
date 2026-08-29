//! CM-3C determinism and panic-freedom (25 000 cases).
//!
//! For each deterministic SourceManifest: encode the frame twice, compute the
//! fingerprint twice, compare length + frame bytes + fingerprint bytes, all
//! under catch_unwind.
//!
//! Seed: 0xC3C0_D000_0001

use crate::component_manifest_canonical::{
    canonicalize, encode_v1_into, encoded_len_v1, fingerprint_v1, MAX_CANONICAL_BINARY_V1_LEN,
};
use crate::component_manifest_test_support::{generate_valid_parts, SplitMix64};
use crate::component_manifest_types::SourceManifest;
use std::panic::catch_unwind;

const CASES: usize = 25_000;
const SEED: u64 = 0xC3C0_D000_0001;

#[test]
fn determinism_and_panic_freedom_25k() {
    let mut rng = SplitMix64::new(SEED);
    let mut panics: u64 = 0;
    let mut frame_nondeterminism: u64 = 0;
    let mut fp_nondeterminism: u64 = 0;

    for i in 0..CASES {
        let parts = generate_valid_parts(&mut rng);
        let source = SourceManifest::try_from_parts(parts).unwrap();
        let canon = canonicalize(&source);

        let result = catch_unwind(|| {
            let l1 = encoded_len_v1(&canon);
            let l2 = encoded_len_v1(&canon);
            let mut b1 = [0u8; MAX_CANONICAL_BINARY_V1_LEN as usize];
            let mut b2 = [0u8; MAX_CANONICAL_BINARY_V1_LEN as usize];
            let f1 = encode_v1_into(&canon, &mut b1).unwrap().to_vec();
            let f2 = encode_v1_into(&canon, &mut b2).unwrap().to_vec();
            let fp1 = fingerprint_v1(&canon).into_bytes();
            let fp2 = fingerprint_v1(&canon).into_bytes();
            (l1, l2, f1, f2, fp1, fp2)
        });

        match result {
            Err(_) => {
                panics += 1;
                eprintln!("PANIC at iteration {i}, seed {SEED:#x}");
            }
            Ok((l1, l2, f1, f2, fp1, fp2)) => {
                if l1 != l2 || f1 != f2 {
                    frame_nondeterminism += 1;
                    eprintln!(
                        "FRAME NONDETERMINISM at {i}, seed {SEED:#x}\n  len {l1} vs {l2}\n  expected frame hex={f1:02x?}\n  observed frame hex={f2:02x?}"
                    );
                }
                if fp1 != fp2 {
                    fp_nondeterminism += 1;
                    eprintln!(
                        "FINGERPRINT NONDETERMINISM at {i}, seed {SEED:#x}\n  expected fp hex={fp1:02x?}\n  observed fp hex={fp2:02x?}"
                    );
                }
            }
        }
    }

    assert_eq!(panics, 0, "expected 0 panics, got {panics}");
    assert_eq!(
        frame_nondeterminism, 0,
        "expected 0 frame nondeterminism, got {frame_nondeterminism}"
    );
    assert_eq!(
        fp_nondeterminism, 0,
        "expected 0 fingerprint nondeterminism, got {fp_nondeterminism}"
    );
}
