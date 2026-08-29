#![allow(missing_docs)]
//! CM-6C cross-layer consistency: 10,000 assessments, every inspector field
//! reconciled against the production getters.

mod common;

use common::dynamic::{canonical_owned, dynamic_pair};
use common::expect::cross_layer_mismatches;
use common::inspector::inspect;
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1, update_assessment_v1,
};

#[test]
fn cross_layer_10000_assessments() {
    let total = 10_000u64;
    let mut inspections = 0u64;
    let mut field_mismatches = 0u64;
    let mut relation_mismatches = 0u64;
    let mut set_mismatches = 0u64;
    let mut fact_mismatches = 0u64;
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
            cross_layer_mismatches(&assessment, &inspected)
        }));
        match result {
            Ok(m) => {
                inspections += 1;
                // cross_layer_mismatches aggregates; bucket any mismatch.
                if m > 0 {
                    field_mismatches += m as u64;
                    relation_mismatches += 1;
                    set_mismatches += 1;
                    fact_mismatches += 1;
                }
            }
            Err(_) => panics += 1,
        }
    }

    println!("frame_inspections={inspections}");
    println!("field_mismatches={field_mismatches}");
    println!("relation_mismatches={relation_mismatches}");
    println!("set_mismatches={set_mismatches}");
    println!("fact_mismatches={fact_mismatches}");
    println!("panics={panics}");

    assert_eq!(inspections, total);
    assert_eq!(field_mismatches, 0);
    assert_eq!(relation_mismatches, 0);
    assert_eq!(set_mismatches, 0);
    assert_eq!(fact_mismatches, 0);
    assert_eq!(panics, 0);
}
