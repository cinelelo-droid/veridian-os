#![allow(missing_docs)]
mod common;

use common::cm6b_max::{
    capability_set_a_32, capability_set_b_32, required_set_a_32, required_set_b_32,
};
use common::{base_parts, canonical};
use crate::component_manifest_lifecycle_model::revision_delta_v1;

#[test]
fn two_disjoint_maximum_capability_sets_are_valid() {
    let capabilities_a = capability_set_a_32();
    let capabilities_b = capability_set_b_32();
    assert_eq!(capabilities_a.len(), 32);
    assert_eq!(capabilities_b.len(), 32);
    for (index, request) in capabilities_a.iter().enumerate() {
        assert!(!capabilities_a[..index].contains(request));
        assert!(!capabilities_b.contains(request));
    }
    for (index, request) in capabilities_b.iter().enumerate() {
        assert!(!capabilities_b[..index].contains(request));
    }

    let required_a = required_set_a_32();
    let required_b = required_set_b_32();
    let mut before_parts = base_parts();
    before_parts.required = &required_a;
    before_parts.capabilities = &capabilities_a;
    let mut after_parts = base_parts();
    after_parts.required = &required_b;
    after_parts.capabilities = &capabilities_b;
    let before = canonical(before_parts);
    let after = canonical(after_parts);
    let delta = revision_delta_v1(&before, &after).unwrap();
    assert_eq!(delta.capability_requests().added_len(), 32);
    assert_eq!(delta.capability_requests().removed_len(), 32);
    assert_eq!(delta.required_dependencies().added_len(), 32);
    assert_eq!(delta.required_dependencies().removed_len(), 32);
    eprintln!("CM6B_MAX_CAPABILITIES validated_a=32 validated_b=32 disjoint=true");
}
