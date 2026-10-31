#![allow(missing_docs)]
//! CM-6C determinism campaign: 25,000 unique same-component pairs, every
//! artifact computed twice and compared, under `catch_unwind`.

mod common;

use common::dynamic::{canonical_owned, dynamic_pair};
use common::inspector::inspect;
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1,
    fingerprint_update_assessment_v1, update_assessment_v1,
};
use std::collections::HashSet;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[test]
fn determinism_25000_pairs() {
    let pairs = 25_000u64;
    let mut unique = HashSet::new();
    let mut assessment_nondeterminism = 0u64;
    let mut length_nondeterminism = 0u64;
    let mut frame_nondeterminism = 0u64;
    let mut fingerprint_nondeterminism = 0u64;
    let mut inspector_mismatches = 0u64;
    let mut panics = 0u64;

    for seed in 0..pairs {
        let result = catch_unwind(AssertUnwindSafe(|| {
            let (before_parts, after_parts) = dynamic_pair(seed);
            let before = canonical_owned(&before_parts);
            let after = canonical_owned(&after_parts);

            let a1 = update_assessment_v1(&before, &after).unwrap();
            let a2 = update_assessment_v1(&before, &after).unwrap();
            if a1 != a2 {
                return (1, 0, 0, 0, 0);
            }

            let l1 = encoded_len_update_assessment_v1(&a1);
            let l2 = encoded_len_update_assessment_v1(&a2);
            if l1 != l2 {
                return (0, 1, 0, 0, 0);
            }

            let mut b1 = vec![0u8; l1 as usize];
            let mut b2 = vec![0u8; l2 as usize];
            let f1 = encode_update_assessment_v1_into(&a1, &mut b1)
                .unwrap()
                .to_vec();
            let f2 = encode_update_assessment_v1_into(&a2, &mut b2)
                .unwrap()
                .to_vec();
            if f1 != f2 {
                return (0, 0, 1, 0, 0);
            }

            let fp1 = fingerprint_update_assessment_v1(&a1);
            let fp2 = fingerprint_update_assessment_v1(&a2);
            if fp1 != fp2 {
                return (0, 0, 0, 1, 0);
            }

            let i1 = inspect(&f1).unwrap();
            let i2 = inspect(&f2).unwrap();
            if i1 != i2 {
                return (0, 0, 0, 0, 1);
            }
            (0, 0, 0, 0, 0)
        }));
        match result {
            Ok((a, l, f, p, i)) => {
                assessment_nondeterminism += a;
                length_nondeterminism += l;
                frame_nondeterminism += f;
                fingerprint_nondeterminism += p;
                inspector_mismatches += i;
            }
            Err(_) => panics += 1,
        }

        // Uniqueness keyed on the bound revision fingerprints.
        let (before_parts, after_parts) = dynamic_pair(seed);
        let before = canonical_owned(&before_parts);
        let after = canonical_owned(&after_parts);
        let assessment = update_assessment_v1(&before, &after).unwrap();
        let mut key = [0u8; 64];
        key[..32].copy_from_slice(assessment.before_revision().fingerprint().as_bytes());
        key[32..].copy_from_slice(assessment.after_revision().fingerprint().as_bytes());
        unique.insert(key);
    }

    println!("pairs={pairs}");
    println!("unique_pairs={}", unique.len());
    println!("assessment_nondeterminism={assessment_nondeterminism}");
    println!("length_nondeterminism={length_nondeterminism}");
    println!("frame_nondeterminism={frame_nondeterminism}");
    println!("fingerprint_nondeterminism={fingerprint_nondeterminism}");
    println!("inspector_mismatches={inspector_mismatches}");
    println!("panics={panics}");

    assert_eq!(unique.len(), pairs as usize);
    assert_eq!(assessment_nondeterminism, 0);
    assert_eq!(length_nondeterminism, 0);
    assert_eq!(frame_nondeterminism, 0);
    assert_eq!(fingerprint_nondeterminism, 0);
    assert_eq!(inspector_mismatches, 0);
    assert_eq!(panics, 0);
}
