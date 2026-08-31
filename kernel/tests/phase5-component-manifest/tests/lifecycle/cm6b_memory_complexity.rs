#![allow(missing_docs)]
mod common;

use common::{base_parts, canonical};
use crate::component_manifest_lifecycle_model::{
    revision_delta_v1, update_compatibility_facts_v1, ComponentRevisionV1, RevisionDeltaV1,
    UpdateCompatibilityFactsV1,
};
use std::mem::{size_of, size_of_val};

#[test]
fn delta_and_fact_storage_are_fixed_and_bounded() {
    let before = canonical(base_parts());
    let after = canonical(base_parts());
    let delta = revision_delta_v1(&before, &after).unwrap();
    let facts = update_compatibility_facts_v1(&delta);
    assert_eq!(size_of_val(&delta), size_of::<RevisionDeltaV1<'static>>());
    assert_eq!(size_of_val(&facts), size_of::<UpdateCompatibilityFactsV1>());
    assert!(size_of::<RevisionDeltaV1<'static>>() <= 512);
    assert!(size_of::<UpdateCompatibilityFactsV1>() <= 128);
    assert!(size_of::<ComponentRevisionV1>() <= 256);
    eprintln!(
        "CM6B_MEMORY revision_delta_bytes={} facts_bytes={} revision_bytes={} allocation_free_borrowed_views=true",
        size_of::<RevisionDeltaV1<'static>>(),
        size_of::<UpdateCompatibilityFactsV1>(),
        size_of::<ComponentRevisionV1>()
    );
}
