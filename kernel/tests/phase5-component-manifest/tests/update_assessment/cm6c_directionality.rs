#![allow(missing_docs)]
//! CM-6C directionality campaign: 10,000 unique non-identical pairs, forward
//! vs reverse assessments reconciled. Directionality is structural; it is not
//! an update permission.

mod common;

use common::dynamic::{canonical_owned, nonidentical_pair};
use common::inspector::{inspect, InspectedAssessment};
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1,
    fingerprint_update_assessment_v1, update_assessment_v1, UpdateAssessmentFingerprintV1,
};

fn invert_version_relation(tag: u8) -> u8 {
    match tag {
        1 => 1, // Equal
        2 => 3, // Forward -> Backward
        3 => 2, // Backward -> Forward
        other => other,
    }
}

fn invert_resource_relation(tag: u8) -> u8 {
    match tag {
        1 => 1, // Unchanged
        2 => 3, // Introduced -> Removed
        3 => 2, // Removed -> Introduced
        4 => 5, // Increased -> Decreased
        5 => 4, // Decreased -> Increased
        other => other,
    }
}

fn encode(
    before: &crate::component_manifest_canonical::CanonicalManifestV3,
    after: &crate::component_manifest_canonical::CanonicalManifestV3,
) -> (Vec<u8>, UpdateAssessmentFingerprintV1, InspectedAssessment) {
    let assessment = update_assessment_v1(before, after).unwrap();
    let len = encoded_len_update_assessment_v1(&assessment);
    let mut buffer = vec![0u8; len as usize];
    let frame = encode_update_assessment_v1_into(&assessment, &mut buffer)
        .unwrap()
        .to_vec();
    let fp = fingerprint_update_assessment_v1(&assessment);
    let inspected = inspect(&frame).unwrap();
    (frame, fp, inspected)
}

#[test]
fn directionality_10000_pairs() {
    let total = 10_000u64;
    let mut assessments = 0u64;
    let mut direction_mismatches = 0u64;
    let mut unexpected_equal_frames = 0u64;
    let mut panics = 0u64;

    for seed in 0..total {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let (before_parts, after_parts) = nonidentical_pair(seed);
            let a = canonical_owned(&before_parts);
            let b = canonical_owned(&after_parts);

            let (f_frame, f_fp, f_ins) = encode(&a, &b);
            let (r_frame, r_fp, r_ins) = encode(&b, &a);

            let mut bad = 0u64;
            if f_frame == r_frame {
                return (0, 1);
            }
            if f_fp == r_fp {
                bad += 1;
            }
            // Revision positions swap.
            if f_ins.before_fingerprint != r_ins.after_fingerprint
                || f_ins.after_fingerprint != r_ins.before_fingerprint
            {
                bad += 1;
            }
            if f_ins.before_version != r_ins.after_version
                || f_ins.after_version != r_ins.before_version
            {
                bad += 1;
            }
            // Version relation inverts.
            if invert_version_relation(f_ins.version_relation) != r_ins.version_relation {
                bad += 1;
            }
            // Resource relations invert per resource.
            for i in 0..3 {
                if invert_resource_relation(f_ins.resource_relations[i])
                    != r_ins.resource_relations[i]
                {
                    bad += 1;
                }
            }
            // Changed-kind sequence equal.
            if f_ins.changed_kinds != r_ins.changed_kinds {
                bad += 1;
            }
            // Added <-> removed.
            if f_ins.provided_added != r_ins.provided_removed
                || f_ins.provided_removed != r_ins.provided_added
                || f_ins.required_added != r_ins.required_removed
                || f_ins.required_removed != r_ins.required_added
                || f_ins.capability_added != r_ins.capability_removed
                || f_ins.capability_removed != r_ins.capability_added
            {
                bad += 1;
            }
            // Scalar before/after declarations swap.
            if f_ins.before_architecture != r_ins.after_architecture
                || f_ins.after_architecture != r_ins.before_architecture
                || f_ins.before_backend != r_ins.after_backend
                || f_ins.after_backend != r_ins.before_backend
                || f_ins.before_memory != r_ins.after_memory
                || f_ins.after_memory != r_ins.before_memory
                || f_ins.before_cpu != r_ins.after_cpu
                || f_ins.after_cpu != r_ins.before_cpu
                || f_ins.before_storage != r_ins.after_storage
                || f_ins.after_storage != r_ins.before_storage
                || f_ins.before_display != r_ins.after_display
                || f_ins.after_display != r_ins.before_display
                || f_ins.before_entrypoint != r_ins.after_entrypoint
                || f_ins.after_entrypoint != r_ins.before_entrypoint
            {
                bad += 1;
            }
            // Symmetric fact flags remain equal (flags carry no direction).
            if f_ins.facts_flags != r_ins.facts_flags {
                bad += 1;
            }
            (bad, 0)
        }));
        match result {
            Ok((bad, equal_frames)) => {
                assessments += 2;
                direction_mismatches += bad;
                unexpected_equal_frames += equal_frames;
            }
            Err(_) => panics += 1,
        }
    }

    println!("pairs={total}");
    println!("assessments={assessments}");
    println!("direction_mismatches={direction_mismatches}");
    println!("unexpected_equal_frames={unexpected_equal_frames}");
    println!("panics={panics}");

    assert_eq!(assessments, total * 2);
    assert_eq!(direction_mismatches, 0);
    assert_eq!(unexpected_equal_frames, 0);
    assert_eq!(panics, 0);
}
