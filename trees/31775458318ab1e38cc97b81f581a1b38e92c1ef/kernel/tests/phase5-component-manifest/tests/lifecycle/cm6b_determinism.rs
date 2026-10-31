#![allow(missing_docs)]
mod common;

use common::cm6b_oracle::{reference_delta, ReferenceDelta, ReferenceFacts};
use common::{canonical, same_component_parts};
use crate::component_manifest_canonical::fingerprint_v3;
use crate::component_manifest_lifecycle_model::{
    revision_delta_v1, update_compatibility_facts_v1, RevisionDeltaV1,
};
use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct PairKey {
    before: [u8; 32],
    after: [u8; 32],
    id: Vec<u8>,
    before_version: (u32, u32, u32, Vec<u8>),
    after_version: (u32, u32, u32, Vec<u8>),
    list_counts: (u8, u8, u8, u8, u8, u8),
    scalar_profile: u8,
}

fn assert_delta_matches(delta: &RevisionDeltaV1<'_>, expected: &ReferenceDelta) {
    assert_eq!(
        delta.before_revision().component_id(),
        &expected.before_revision.component_id
    );
    assert_eq!(
        delta.after_revision().component_id(),
        &expected.after_revision.component_id
    );
    assert_eq!(
        delta.before_revision().component_version(),
        &expected.before_revision.component_version
    );
    assert_eq!(
        delta.after_revision().component_version(),
        &expected.after_revision.component_version
    );
    assert_eq!(
        *delta.before_revision().fingerprint().as_bytes(),
        expected.before_revision.fingerprint
    );
    assert_eq!(
        *delta.after_revision().fingerprint().as_bytes(),
        expected.after_revision.fingerprint
    );
    assert_eq!(delta.version_relation(), expected.version_relation);
    assert_eq!(
        delta.changed_iter().collect::<Vec<_>>(),
        expected.changed_kinds
    );
    assert_eq!(delta.memory_limit_relation(), expected.memory_relation);
    assert_eq!(delta.cpu_limit_relation(), expected.cpu_relation);
    assert_eq!(delta.storage_limit_relation(), expected.storage_relation);
    assert_eq!(
        delta.provided_services().added_iter().collect::<Vec<_>>(),
        expected.provided_added
    );
    assert_eq!(
        delta.provided_services().removed_iter().collect::<Vec<_>>(),
        expected.provided_removed
    );
    assert_eq!(
        delta
            .required_dependencies()
            .added_iter()
            .collect::<Vec<_>>(),
        expected.required_added
    );
    assert_eq!(
        delta
            .required_dependencies()
            .removed_iter()
            .collect::<Vec<_>>(),
        expected.required_removed
    );
    assert_eq!(
        delta.capability_requests().added_iter().collect::<Vec<_>>(),
        expected.capability_added
    );
    assert_eq!(
        delta
            .capability_requests()
            .removed_iter()
            .collect::<Vec<_>>(),
        expected.capability_removed
    );
    assert_facts(update_compatibility_facts_v1(delta), &expected.facts);
}

fn assert_facts(
    actual: crate::component_manifest_lifecycle_model::UpdateCompatibilityFactsV1,
    expected: &ReferenceFacts,
) {
    assert_eq!(
        actual.same_canonical_content(),
        expected.same_canonical_content
    );
    assert_eq!(
        actual.same_revision_identity(),
        expected.same_revision_identity
    );
    assert_eq!(actual.fingerprint_changed(), expected.fingerprint_changed);
    assert_eq!(actual.version_relation(), expected.version_relation);
    assert_eq!(
        actual.content_changed_without_version_change(),
        expected.content_changed_without_version_change
    );
    assert_eq!(actual.version_only_change(), expected.version_only_change);
    assert_eq!(actual.display_only_change(), expected.display_only_change);
    assert_eq!(
        actual.execution_declaration_changed(),
        expected.execution_declaration_changed
    );
    assert_eq!(
        actual.resource_declaration_changed(),
        expected.resource_declaration_changed
    );
    assert_eq!(
        actual.provided_services_added(),
        expected.provided_services_added
    );
    assert_eq!(
        actual.provided_services_removed(),
        expected.provided_services_removed
    );
    assert_eq!(
        actual.required_dependencies_added(),
        expected.required_dependencies_added
    );
    assert_eq!(
        actual.required_dependencies_removed(),
        expected.required_dependencies_removed
    );
    assert_eq!(
        actual.capability_requests_added(),
        expected.capability_requests_added
    );
    assert_eq!(
        actual.capability_requests_removed(),
        expected.capability_requests_removed
    );
}

fn key(
    before: &crate::component_manifest_canonical::CanonicalManifestV3,
    after: &crate::component_manifest_canonical::CanonicalManifestV3,
    seed: u64,
) -> PairKey {
    let before_version = before.component_version();
    let after_version = after.component_version();
    PairKey {
        before: *fingerprint_v3(before).as_bytes(),
        after: *fingerprint_v3(after).as_bytes(),
        id: before.component_id().as_bytes().to_vec(),
        before_version: (
            before_version.major(),
            before_version.minor(),
            before_version.patch(),
            before_version.prerelease_bytes().to_vec(),
        ),
        after_version: (
            after_version.major(),
            after_version.minor(),
            after_version.patch(),
            after_version.prerelease_bytes().to_vec(),
        ),
        list_counts: (
            before.service_dependencies().provided_len(),
            after.service_dependencies().provided_len(),
            before.service_dependencies().required_len(),
            after.service_dependencies().required_len(),
            before.capability_requests().len(),
            after.capability_requests().len(),
        ),
        scalar_profile: (seed % 251) as u8,
    }
}

#[test]
fn twenty_five_thousand_unique_same_component_pairs_are_deterministic() {
    let mut keys = BTreeSet::new();
    let mut oracle_mismatches = 0usize;
    let mut delta_nondeterminism = 0usize;
    let mut facts_nondeterminism = 0usize;
    let mut panics = 0usize;
    for seed in 0..25_000u64 {
        let before = canonical(same_component_parts(seed));
        let after = canonical(same_component_parts(seed + 100_000));
        assert!(keys.insert(key(&before, &after, seed)));
        let expected = reference_delta(&before, &after).unwrap();
        let first = catch_unwind(AssertUnwindSafe(|| revision_delta_v1(&before, &after)));
        let second = catch_unwind(AssertUnwindSafe(|| revision_delta_v1(&before, &after)));
        let (Ok(Ok(first)), Ok(Ok(second))) = (first, second) else {
            panics += 1;
            continue;
        };
        if first != second {
            delta_nondeterminism += 1;
        }
        let first_facts = update_compatibility_facts_v1(&first);
        let second_facts = update_compatibility_facts_v1(&second);
        if first_facts != second_facts {
            facts_nondeterminism += 1;
        }
        if catch_unwind(AssertUnwindSafe(|| assert_delta_matches(&first, &expected))).is_err() {
            oracle_mismatches += 1;
        }
    }
    assert_eq!(keys.len(), 25_000);
    assert_eq!(oracle_mismatches, 0);
    assert_eq!(delta_nondeterminism, 0);
    assert_eq!(facts_nondeterminism, 0);
    assert_eq!(panics, 0);
    eprintln!("CM6B_DETERMINISM pairs=25000 unique_pairs={} oracle_mismatches=0 delta_nondeterminism=0 facts_nondeterminism=0 panics=0", keys.len());
}
