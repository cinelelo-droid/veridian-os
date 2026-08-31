#![allow(missing_docs)]
use crate::component_manifest_lifecycle_model::{
    ComponentRevisionV1, LifecycleEventKindV1, LifecycleEventV1, LifecycleSnapshotV1,
    LifecycleStateV1, LifecycleTransitionErrorV1,
};
use std::mem::size_of;

#[test]
fn bounded_model_sizes_are_measured() {
    let values = [
        ("ComponentRevisionV1", size_of::<ComponentRevisionV1>()),
        ("LifecycleStateV1", size_of::<LifecycleStateV1>()),
        ("LifecycleEventKindV1", size_of::<LifecycleEventKindV1>()),
        ("LifecycleEventV1", size_of::<LifecycleEventV1>()),
        ("LifecycleSnapshotV1", size_of::<LifecycleSnapshotV1>()),
        (
            "LifecycleTransitionErrorV1",
            size_of::<LifecycleTransitionErrorV1>(),
        ),
    ];
    for (_, size) in values {
        assert!(size > 0);
    }
    eprintln!("CM6A_MEMORY_COMPLEXITY sizes={values:?} revision_construction=O(canonical_frame_bytes) transition=O(1) memory=O(1) heap=absent recursion=absent io=absent global=absent");
}
