#![allow(missing_docs)]
//! CM-6C identity mismatch: 5,000 unique different-component pairs, each
//! rejected with the exact ComponentIdentityMismatch, and no artifact produced.

mod common;

use common::dynamic::{canonical_owned, mismatched_pair};
use crate::component_manifest_lifecycle_model::RevisionDeltaErrorV1;
use crate::component_manifest_update_assessment::update_assessment_v1;

#[test]
fn identity_mismatch_5000() {
    let total = 5_000u64;
    let mut mismatches = 0u64;
    let mut wrong_errors = 0u64;
    let mut assessments_created = 0u64;
    let mut panics = 0u64;

    for seed in 0..total {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let (before_parts, after_parts) = mismatched_pair(seed);
            let before = canonical_owned(&before_parts);
            let after = canonical_owned(&after_parts);
            let before_id = before.component_id();
            let after_id = after.component_id();

            match update_assessment_v1(&before, &after) {
                Err(RevisionDeltaErrorV1::ComponentIdentityMismatch { before, after }) => {
                    if before == before_id && after == after_id {
                        1
                    } else {
                        -1
                    }
                }
                Ok(_) => -2,
            }
        }));
        match result {
            Ok(1) => mismatches += 1,
            Ok(-1) => wrong_errors += 1,
            Ok(-2) => assessments_created += 1,
            _ => panics += 1,
        }
    }

    println!("mismatches={mismatches}");
    println!("wrong_errors={wrong_errors}");
    println!("assessments_created={assessments_created}");
    println!("panics={panics}");

    assert_eq!(mismatches, total);
    assert_eq!(wrong_errors, 0);
    assert_eq!(assessments_created, 0);
    assert_eq!(panics, 0);
}
