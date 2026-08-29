#![allow(missing_docs)]
mod common;

use common::{canonical, same_component_parts};
use crate::component_manifest_lifecycle_model::{
    revision_delta_v1, update_compatibility_facts_v1, ComponentVersionRelationV1,
    ResourceLimitRelationV1,
};
use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};

fn inverse_relation(relation: ResourceLimitRelationV1) -> ResourceLimitRelationV1 {
    match relation {
        ResourceLimitRelationV1::Unchanged => ResourceLimitRelationV1::Unchanged,
        ResourceLimitRelationV1::Introduced => ResourceLimitRelationV1::Removed,
        ResourceLimitRelationV1::Removed => ResourceLimitRelationV1::Introduced,
        ResourceLimitRelationV1::Increased => ResourceLimitRelationV1::Decreased,
        ResourceLimitRelationV1::Decreased => ResourceLimitRelationV1::Increased,
    }
}

#[test]
fn ten_thousand_unique_pairs_satisfy_inverse_metamorphic_facts() {
    let mut keys = BTreeSet::new();
    let mut mismatches = 0usize;
    let mut panics = 0usize;
    for seed in 0..10_000u64 {
        let before = canonical(same_component_parts(seed));
        let after = canonical(same_component_parts(seed + 100_000));
        let key = (
            *crate::component_manifest_canonical::fingerprint_v3(&before).as_bytes(),
            *crate::component_manifest_canonical::fingerprint_v3(&after).as_bytes(),
        );
        assert!(keys.insert(key));
        let result = catch_unwind(AssertUnwindSafe(|| {
            let forward = revision_delta_v1(&before, &after).unwrap();
            let reverse = revision_delta_v1(&after, &before).unwrap();
            let forward_facts = update_compatibility_facts_v1(&forward);
            let reverse_facts = update_compatibility_facts_v1(&reverse);
            assert_eq!(forward.before_revision(), reverse.after_revision());
            assert_eq!(forward.after_revision(), reverse.before_revision());
            assert_eq!(
                forward.changed_iter().collect::<Vec<_>>(),
                reverse.changed_iter().collect::<Vec<_>>()
            );
            assert_eq!(
                forward.version_relation(),
                inverse_version(reverse.version_relation())
            );
            assert_eq!(
                forward.memory_limit_relation(),
                inverse_relation(reverse.memory_limit_relation())
            );
            assert_eq!(
                forward.cpu_limit_relation(),
                inverse_relation(reverse.cpu_limit_relation())
            );
            assert_eq!(
                forward.storage_limit_relation(),
                inverse_relation(reverse.storage_limit_relation())
            );
            assert_eq!(
                forward.provided_services().added_iter().collect::<Vec<_>>(),
                reverse
                    .provided_services()
                    .removed_iter()
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                forward
                    .provided_services()
                    .removed_iter()
                    .collect::<Vec<_>>(),
                reverse.provided_services().added_iter().collect::<Vec<_>>()
            );
            assert_eq!(
                forward
                    .required_dependencies()
                    .added_iter()
                    .collect::<Vec<_>>(),
                reverse
                    .required_dependencies()
                    .removed_iter()
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                forward
                    .required_dependencies()
                    .removed_iter()
                    .collect::<Vec<_>>(),
                reverse
                    .required_dependencies()
                    .added_iter()
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                forward
                    .capability_requests()
                    .added_iter()
                    .collect::<Vec<_>>(),
                reverse
                    .capability_requests()
                    .removed_iter()
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                forward
                    .capability_requests()
                    .removed_iter()
                    .collect::<Vec<_>>(),
                reverse
                    .capability_requests()
                    .added_iter()
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                forward_facts.same_canonical_content(),
                reverse_facts.same_canonical_content()
            );
            assert_eq!(
                forward_facts.same_revision_identity(),
                reverse_facts.same_revision_identity()
            );
            assert_eq!(
                forward_facts.version_only_change(),
                reverse_facts.version_only_change()
            );
            assert_eq!(
                forward_facts.display_only_change(),
                reverse_facts.display_only_change()
            );
            assert_eq!(
                forward_facts.execution_declaration_changed(),
                reverse_facts.execution_declaration_changed()
            );
            assert_eq!(
                forward_facts.resource_declaration_changed(),
                reverse_facts.resource_declaration_changed()
            );
        }));
        if result.is_err() {
            panics += 1;
            mismatches += 1;
        }
    }
    assert_eq!(keys.len(), 10_000);
    assert_eq!(mismatches, 0);
    assert_eq!(panics, 0);
    eprintln!(
        "CM6B_INVERSE pairs=10000 unique_pairs=10000 deltas=20000 inverse_mismatches=0 panics=0"
    );
}

fn inverse_version(relation: ComponentVersionRelationV1) -> ComponentVersionRelationV1 {
    match relation {
        ComponentVersionRelationV1::Equal => ComponentVersionRelationV1::Equal,
        ComponentVersionRelationV1::Forward => ComponentVersionRelationV1::Backward,
        ComponentVersionRelationV1::Backward => ComponentVersionRelationV1::Forward,
    }
}
