#![allow(missing_docs)]
mod common;

use common::cm6b_oracle::reference_delta;
use crate::component_manifest_lifecycle_model::{
    revision_delta_v1, update_compatibility_facts_v1, ComponentVersionRelationV1,
    RevisionChangeKindV1,
};
use std::collections::BTreeSet;

#[test]
fn five_thousand_unique_same_version_pairs_are_content_drift_only() {
    let mut keys = BTreeSet::new();
    for seed in 0..5_000u64 {
        let before = common::cm6b_dynamic::dynamic_manifest(seed, true);
        let after = common::cm6b_dynamic::dynamic_manifest(seed + 1, true);
        let key = (
            *crate::component_manifest_canonical::fingerprint_v3(&before).as_bytes(),
            *crate::component_manifest_canonical::fingerprint_v3(&after).as_bytes(),
        );
        assert!(keys.insert(key));
        let expected = reference_delta(&before, &after).unwrap();
        let delta = revision_delta_v1(&before, &after).unwrap();
        let facts = update_compatibility_facts_v1(&delta);
        assert_eq!(delta.version_relation(), ComponentVersionRelationV1::Equal);
        assert_eq!(facts.version_relation(), ComponentVersionRelationV1::Equal);
        assert!(!facts.same_canonical_content());
        assert!(!facts.same_revision_identity());
        assert!(facts.fingerprint_changed());
        assert!(facts.content_changed_without_version_change());
        assert!(!facts.version_only_change());
        assert!(delta
            .changed_iter()
            .all(|kind| kind != RevisionChangeKindV1::ComponentVersion));
        assert_eq!(
            delta.changed_iter().collect::<Vec<_>>(),
            expected.changed_kinds
        );
    }
    assert_eq!(keys.len(), 5_000);
    eprintln!("CM6B_SAME_VERSION_DRIFT pairs=5000 unique_pairs=5000 version_changes=0 content_drifts=5000");
}
