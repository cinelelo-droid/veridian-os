#![allow(missing_docs)]
//! CM-6C fact/frame consistency: 25,000 assessments, each fact bit reconciled
//! with its getter, reserved bits zero, and set-section counts equal to the
//! six fact counters.

mod common;

use common::dynamic::{canonical_owned, dynamic_pair};
use common::inspector::inspect;
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1, update_assessment_v1,
};

#[test]
fn fact_frame_consistency_25000() {
    let total = 25_000u64;
    let mut observations = 0u64;
    let mut bit_mismatches = 0u64;
    let mut reserved_nonzero = 0u64;
    let mut counter_mismatches = 0u64;
    let mut panics = 0u64;

    for seed in 0..total {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let (before_parts, after_parts) = dynamic_pair(seed);
            let before = canonical_owned(&before_parts);
            let after = canonical_owned(&after_parts);
            let assessment = update_assessment_v1(&before, &after).unwrap();
            let len = encoded_len_update_assessment_v1(&assessment);
            let mut buffer = vec![0u8; len as usize];
            let frame = encode_update_assessment_v1_into(&assessment, &mut buffer)
                .unwrap()
                .to_vec();
            let inspected = inspect(&frame).unwrap();
            let facts = assessment.facts();
            let flags = inspected.facts_flags;

            let mut bit_bad = 0u64;
            let expect = [
                facts.same_canonical_content(),
                facts.same_revision_identity(),
                facts.fingerprint_changed(),
                facts.version_changed(),
                facts.content_changed_without_version_change(),
                facts.version_only_change(),
                facts.display_only_change(),
                facts.execution_declaration_changed(),
                facts.resource_declaration_changed(),
            ];
            for (i, expected) in expect.iter().enumerate() {
                let bit = (flags >> i) & 1 == 1;
                if bit != *expected {
                    bit_bad += 1;
                }
            }
            let reserved_bad = if flags & 0xFE00 != 0 { 1 } else { 0 };
            let counter_bad = if inspected.provided_added.len()
                != facts.provided_services_added() as usize
                || inspected.provided_removed.len() != facts.provided_services_removed() as usize
                || inspected.required_added.len() != facts.required_dependencies_added() as usize
                || inspected.required_removed.len()
                    != facts.required_dependencies_removed() as usize
                || inspected.capability_added.len() != facts.capability_requests_added() as usize
                || inspected.capability_removed.len()
                    != facts.capability_requests_removed() as usize
            {
                1
            } else {
                0
            };
            (bit_bad, reserved_bad, counter_bad)
        }));
        match result {
            Ok((b, r, c)) => {
                observations += 1;
                bit_mismatches += b;
                reserved_nonzero += r;
                counter_mismatches += c;
            }
            Err(_) => panics += 1,
        }
    }

    println!("fact_observations={observations}");
    println!("bit_mismatches={bit_mismatches}");
    println!("reserved_nonzero={reserved_nonzero}");
    println!("counter_mismatches={counter_mismatches}");
    println!("panics={panics}");

    assert_eq!(observations, total);
    assert_eq!(bit_mismatches, 0);
    assert_eq!(reserved_nonzero, 0);
    assert_eq!(counter_mismatches, 0);
    assert_eq!(panics, 0);
}
