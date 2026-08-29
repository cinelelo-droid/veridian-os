#![allow(missing_docs)]
//! CM-6C buffer profiles: 5,000 assessments exercised across zero-length,
//! every undersized boundary (or a deterministic boundary selection for large
//! frames), exact, and oversized buffers. Undersized buffers must not mutate.

mod common;

use common::dynamic::{canonical_owned, dynamic_pair};
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1, update_assessment_v1,
    UpdateAssessmentEncodeErrorV1,
};

const SENTINEL: u8 = 0x5A;

#[test]
fn buffer_profiles_5000() {
    let total = 5_000u64;
    let mut assessments = 0u64;
    let mut undersized_cases = 0u64;
    let mut undersized_mutations = 0u64;
    let mut exact_failures = 0u64;
    let mut tail_mutations = 0u64;
    let mut panics = 0u64;

    for seed in 0..total {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let (before_parts, after_parts) = dynamic_pair(seed);
            let before = canonical_owned(&before_parts);
            let after = canonical_owned(&after_parts);
            let assessment = update_assessment_v1(&before, &after).unwrap();
            let required = encoded_len_update_assessment_v1(&assessment) as usize;

            let mut local_undersized = 0u64;
            let mut local_mutations = 0u64;
            let mut local_exact_fail = 0u64;
            let mut local_tail = 0u64;

            // Zero-length buffer.
            let mut empty: Vec<u8> = Vec::new();
            let err = encode_update_assessment_v1_into(&assessment, &mut empty).unwrap_err();
            assert_eq!(
                err,
                UpdateAssessmentEncodeErrorV1::BufferTooSmall {
                    required: required as u16,
                    available: 0,
                    available_saturated: false,
                }
            );
            local_undersized += 1;

            // Undersized boundaries.
            let boundaries: Vec<usize> = if required <= 300 {
                (0..required).collect()
            } else {
                let mut v = vec![0usize, 1, 7, 8, required / 4, required / 2];
                if required >= 2 {
                    v.push(required - 2);
                }
                v.push(required - 1);
                v.sort_unstable();
                v.dedup();
                v
            };
            for size in boundaries {
                let mut buffer = vec![SENTINEL; size];
                match encode_update_assessment_v1_into(&assessment, &mut buffer) {
                    Err(UpdateAssessmentEncodeErrorV1::BufferTooSmall {
                        required: r,
                        available,
                        available_saturated,
                    }) => {
                        assert_eq!(r as usize, required);
                        assert_eq!(available as usize, size);
                        assert!(!available_saturated);
                        local_undersized += 1;
                        if buffer.iter().any(|b| *b != SENTINEL) {
                            local_mutations += 1;
                        }
                    }
                    Ok(_) => panic!("undersized buffer accepted"),
                }
            }

            // Exact buffer.
            let mut exact = vec![SENTINEL; required];
            let frame = match encode_update_assessment_v1_into(&assessment, &mut exact) {
                Ok(frame) => frame.to_vec(),
                Err(_) => {
                    local_exact_fail += 1;
                    Vec::new()
                }
            };
            if frame.len() != required {
                local_exact_fail += 1;
            }

            // Oversized buffer: prefix exact, tail preserved.
            let oversized = required + 16;
            let mut big = vec![SENTINEL; oversized];
            let prefix = encode_update_assessment_v1_into(&assessment, &mut big)
                .unwrap()
                .to_vec();
            if prefix != frame {
                local_exact_fail += 1;
            }
            if big[required..].iter().any(|b| *b != SENTINEL) {
                local_tail += 1;
            }

            (
                local_undersized,
                local_mutations,
                local_exact_fail,
                local_tail,
            )
        }));
        match result {
            Ok((u, m, e, t)) => {
                assessments += 1;
                undersized_cases += u;
                undersized_mutations += m;
                exact_failures += e;
                tail_mutations += t;
            }
            Err(_) => panics += 1,
        }
    }

    println!("assessments={assessments}");
    println!("undersized_cases={undersized_cases}");
    println!("undersized_mutations={undersized_mutations}");
    println!("exact_failures={exact_failures}");
    println!("tail_mutations={tail_mutations}");
    println!("panics={panics}");
    println!("note: available_saturated=true requires a buffer > u32::MAX bytes,");
    println!("      which is infeasible to allocate; the saturation branch mirrors");
    println!("      the frozen canonical encoder and is documented, not exercised.");

    assert_eq!(assessments, total);
    assert!(undersized_cases > 0);
    assert_eq!(undersized_mutations, 0);
    assert_eq!(exact_failures, 0);
    assert_eq!(tail_mutations, 0);
    assert_eq!(panics, 0);
}
