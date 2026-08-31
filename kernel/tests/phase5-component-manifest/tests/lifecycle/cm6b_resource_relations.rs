#![allow(missing_docs)]
mod common;

use common::{base_parts, canonical};
use crate::component_manifest_lifecycle_model::{
    revision_delta_v1, update_compatibility_facts_v1, ResourceLimitRelationV1, RevisionChangeKindV1,
};
use crate::component_manifest_types::{ByteCount, MilliCores, OptionalLimit};

#[derive(Clone, Copy)]
enum Resource {
    Memory,
    Storage,
}

#[test]
fn all_three_resources_cover_all_six_relations() {
    let byte_cases = [
        (
            OptionalLimit::Unspecified,
            OptionalLimit::Unspecified,
            ResourceLimitRelationV1::Unchanged,
        ),
        (
            OptionalLimit::Unspecified,
            OptionalLimit::Limited(ByteCount::new(10).unwrap()),
            ResourceLimitRelationV1::Introduced,
        ),
        (
            OptionalLimit::Limited(ByteCount::new(10).unwrap()),
            OptionalLimit::Unspecified,
            ResourceLimitRelationV1::Removed,
        ),
        (
            OptionalLimit::Limited(ByteCount::new(10).unwrap()),
            OptionalLimit::Limited(ByteCount::new(10).unwrap()),
            ResourceLimitRelationV1::Unchanged,
        ),
        (
            OptionalLimit::Limited(ByteCount::new(10).unwrap()),
            OptionalLimit::Limited(ByteCount::new(20).unwrap()),
            ResourceLimitRelationV1::Increased,
        ),
        (
            OptionalLimit::Limited(ByteCount::new(20).unwrap()),
            OptionalLimit::Limited(ByteCount::new(10).unwrap()),
            ResourceLimitRelationV1::Decreased,
        ),
    ];
    let cpu_cases = [
        (
            OptionalLimit::Unspecified,
            OptionalLimit::Unspecified,
            ResourceLimitRelationV1::Unchanged,
        ),
        (
            OptionalLimit::Unspecified,
            OptionalLimit::Limited(MilliCores::new(10).unwrap()),
            ResourceLimitRelationV1::Introduced,
        ),
        (
            OptionalLimit::Limited(MilliCores::new(10).unwrap()),
            OptionalLimit::Unspecified,
            ResourceLimitRelationV1::Removed,
        ),
        (
            OptionalLimit::Limited(MilliCores::new(10).unwrap()),
            OptionalLimit::Limited(MilliCores::new(10).unwrap()),
            ResourceLimitRelationV1::Unchanged,
        ),
        (
            OptionalLimit::Limited(MilliCores::new(10).unwrap()),
            OptionalLimit::Limited(MilliCores::new(20).unwrap()),
            ResourceLimitRelationV1::Increased,
        ),
        (
            OptionalLimit::Limited(MilliCores::new(20).unwrap()),
            OptionalLimit::Limited(MilliCores::new(10).unwrap()),
            ResourceLimitRelationV1::Decreased,
        ),
    ];

    for resource in [Resource::Memory, Resource::Storage] {
        for (before_value, after_value, relation) in byte_cases {
            let mut before_parts = base_parts();
            let mut after_parts = base_parts();
            match resource {
                Resource::Memory => {
                    before_parts.memory = before_value;
                    after_parts.memory = after_value;
                }
                Resource::Storage => {
                    before_parts.storage = before_value;
                    after_parts.storage = after_value;
                }
            }
            let before = canonical(before_parts);
            let after = canonical(after_parts);
            let delta = revision_delta_v1(&before, &after).unwrap();
            let actual_relation = match resource {
                Resource::Memory => delta.memory_limit_relation(),
                Resource::Storage => delta.storage_limit_relation(),
            };
            assert_eq!(actual_relation, relation);
            let expected_kind = match resource {
                Resource::Memory => RevisionChangeKindV1::MemoryLimit,
                Resource::Storage => RevisionChangeKindV1::StorageLimit,
            };
            assert_eq!(
                delta.changed_iter().next(),
                (relation != ResourceLimitRelationV1::Unchanged).then_some(expected_kind)
            );
            let facts = update_compatibility_facts_v1(&delta);
            assert_eq!(
                facts.resource_declaration_changed(),
                relation != ResourceLimitRelationV1::Unchanged
            );
        }
    }

    for (before_value, after_value, relation) in cpu_cases {
        let mut before_parts = base_parts();
        let mut after_parts = base_parts();
        before_parts.cpu = before_value;
        after_parts.cpu = after_value;
        let before = canonical(before_parts);
        let after = canonical(after_parts);
        let delta = revision_delta_v1(&before, &after).unwrap();
        assert_eq!(delta.cpu_limit_relation(), relation);
        assert_eq!(
            delta.changed_iter().next(),
            (relation != ResourceLimitRelationV1::Unchanged)
                .then_some(RevisionChangeKindV1::CpuLimit)
        );
        let facts = update_compatibility_facts_v1(&delta);
        assert_eq!(
            facts.resource_declaration_changed(),
            relation != ResourceLimitRelationV1::Unchanged
        );
    }
}
