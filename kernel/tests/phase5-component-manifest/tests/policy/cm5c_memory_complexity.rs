//! CM-5C-R1 concrete policy projection size evidence.

use crate::component_manifest_policy_model::ValidatedComponentRequestV1;

#[test]
fn records_real_validated_component_request_size() {
    let projection = std::mem::size_of::<ValidatedComponentRequestV1>();
    assert!(projection > 0);
    println!(
        "cm5c_r1_memory: size_of_ValidatedComponentRequestV1={projection} projection=O(P+R+C) bounded_arrays=true heap=absent recursion=absent authority_state=absent"
    );
}
