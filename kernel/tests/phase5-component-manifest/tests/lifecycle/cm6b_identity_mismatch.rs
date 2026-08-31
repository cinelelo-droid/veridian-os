#![allow(missing_docs)]
mod common;

use common::cm6b_oracle::reference_delta;
use common::{canonical, manifest_with_revision};
use crate::component_manifest_canonical::fingerprint_v3;
use crate::component_manifest_lifecycle_model::{revision_delta_v1, RevisionDeltaErrorV1};
use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[test]
fn five_thousand_unique_identity_mismatches_are_exact_and_transactional() {
    let mut keys = BTreeSet::new();
    let mut exact_errors = 0usize;
    let mut accepted = 0usize;
    let mut panics = 0usize;
    for seed in 0..5_000u64 {
        let before = canonical(manifest_with_revision(seed));
        let after = canonical(manifest_with_revision(seed + 1));
        assert_ne!(before.component_id(), after.component_id());
        let key = (
            before.component_id().as_bytes().to_vec(),
            after.component_id().as_bytes().to_vec(),
            *fingerprint_v3(&before).as_bytes(),
            *fingerprint_v3(&after).as_bytes(),
        );
        assert!(keys.insert(key));
        let expected = reference_delta(&before, &after);
        let actual = catch_unwind(AssertUnwindSafe(|| revision_delta_v1(&before, &after)));
        let Ok(actual) = actual else {
            panics += 1;
            continue;
        };
        match (actual, expected) {
            (
                Err(RevisionDeltaErrorV1::ComponentIdentityMismatch {
                    before: actual_before,
                    after: actual_after,
                }),
                Err(RevisionDeltaErrorV1::ComponentIdentityMismatch {
                    before: expected_before,
                    after: expected_after,
                }),
            ) => {
                assert_eq!(actual_before, expected_before);
                assert_eq!(actual_after, expected_after);
                exact_errors += 1;
            }
            (Ok(_), _) => accepted += 1,
            _ => panic!("identity mismatch result differed from independent oracle"),
        }
    }
    assert_eq!(keys.len(), 5_000);
    assert_eq!(exact_errors, 5_000);
    assert_eq!(accepted, 0);
    assert_eq!(panics, 0);
    eprintln!("CM6B_IDENTITY_MISMATCH generated=5000 unique_mismatch_keys=5000 exact_errors=5000 accepted=0 panics=0");
}
