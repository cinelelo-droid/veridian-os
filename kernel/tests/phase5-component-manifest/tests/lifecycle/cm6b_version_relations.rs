#![allow(missing_docs)]
mod common;

use common::{base_parts, canonical};
use crate::component_manifest_lifecycle_model::{
    revision_delta_v1, update_compatibility_facts_v1, ComponentVersionRelationV1,
    RevisionChangeKindV1,
};

#[test]
fn semver_relations_cover_equal_forward_backward_and_prerelease() {
    let cases = [
        (
            (1, 0, 0, None),
            (1, 0, 0, None),
            ComponentVersionRelationV1::Equal,
        ),
        (
            (1, 0, 0, None),
            (1, 0, 1, None),
            ComponentVersionRelationV1::Forward,
        ),
        (
            (1, 0, 0, None),
            (1, 1, 0, None),
            ComponentVersionRelationV1::Forward,
        ),
        (
            (1, 0, 0, None),
            (2, 0, 0, None),
            ComponentVersionRelationV1::Forward,
        ),
        (
            (1, 0, 0, Some("alpha")),
            (1, 0, 0, Some("beta")),
            ComponentVersionRelationV1::Forward,
        ),
        (
            (1, 0, 0, Some("alpha")),
            (1, 0, 0, None),
            ComponentVersionRelationV1::Forward,
        ),
        (
            (1, 0, 0, None),
            (1, 0, 0, Some("alpha")),
            ComponentVersionRelationV1::Backward,
        ),
        (
            (2, 0, 0, None),
            (1, 0, 0, None),
            ComponentVersionRelationV1::Backward,
        ),
    ];
    for (before_version, after_version, expected) in cases {
        let mut before = base_parts();
        before.version = before_version;
        let mut after = base_parts();
        after.version = after_version;
        let before = canonical(before);
        let after = canonical(after);
        let delta = revision_delta_v1(&before, &after).unwrap();
        assert_eq!(delta.version_relation(), expected);
        assert_eq!(
            delta.changed_iter().collect::<Vec<_>>(),
            if expected == ComponentVersionRelationV1::Equal {
                Vec::new()
            } else {
                vec![RevisionChangeKindV1::ComponentVersion]
            }
        );
        let facts = update_compatibility_facts_v1(&delta);
        assert_eq!(facts.version_relation(), expected);
        assert_eq!(
            facts.version_changed(),
            expected != ComponentVersionRelationV1::Equal
        );
    }
}

#[test]
fn version_only_is_fact_not_verdict() {
    let mut after = base_parts();
    after.version = (9, 0, 0, None);
    let before = canonical(base_parts());
    let after = canonical(after);
    let delta = revision_delta_v1(&before, &after).unwrap();
    let facts = update_compatibility_facts_v1(&delta);
    assert!(facts.version_only_change());
    assert!(!facts.content_changed_without_version_change());
    assert!(!facts.display_only_change());
}
