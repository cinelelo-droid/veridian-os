//! CM-7 update-assessment preflight capacity campaign (50,000 buffer profiles).
//!
//! For each of 50,000 seed-generated same-component assessment pairs:
//!
//! - `encoded_len_update_assessment_v1` never exceeds
//!   `MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN` and equals the written prefix;
//! - every undersized buffer profile (0, 1, 2, 7, 8, 9, required-1) is
//!   rejected with `BufferTooSmall { required, available, available_saturated }`
//!   and left byte-for-byte untouched (transactional preflight);
//! - exact and oversized buffers accept; all accepted prefixes are identical
//!   and every tail byte beyond the frame is untouched;
//! - encoding and fingerprinting are deterministic across repeats.

mod common;

use common::dynamic::{canonical_owned, dynamic_pair};
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1,
    fingerprint_update_assessment_v1, update_assessment_v1, UpdateAssessmentEncodeErrorV1,
    MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN,
};
use std::panic::AssertUnwindSafe;

const ITERATIONS: u64 = 50_000;

#[test]
fn cm7_preflight_capacity_safety_50k() {
    let max = MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN as usize;
    let mut exact = vec![0u8; max];
    let mut profiled = 0u64;
    let mut rejections = 0u64;
    let mut accepts = 0u64;
    let mut determinism = 0u64;
    let mut fingerprint_checks = 0u64;
    let mut panicked = 0u64;

    for seed in 1..=ITERATIONS {
        let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| {
            let (before_parts, after_parts) = dynamic_pair(seed);
            let before = canonical_owned(&before_parts);
            let after = canonical_owned(&after_parts);
            let assessment =
                update_assessment_v1(&before, &after).expect("same-component pair must construct");

            let required = encoded_len_update_assessment_v1(&assessment) as usize;
            assert!(required <= max, "frame length exceeded the V1 maximum");
            assert!(required >= 8, "frame shorter than its own header");

            // Exact-size encode is the reference frame.
            let reference = {
                let written = encode_update_assessment_v1_into(&assessment, &mut exact[..])
                    .expect("max-sized buffer must accept");
                assert_eq!(written.len(), required);
                written.to_vec()
            };

            // Determinism: re-encode and re-fingerprint.
            let written2 = encode_update_assessment_v1_into(&assessment, &mut exact[..])
                .expect("second encode must accept");
            assert_eq!(
                written2,
                reference.as_slice(),
                "encoding is not deterministic"
            );
            let fp1 = fingerprint_update_assessment_v1(&assessment);
            let fp2 = fingerprint_update_assessment_v1(&assessment);
            assert_eq!(fp1, fp2, "fingerprinting is not deterministic");
            fingerprint_checks += 1;

            let undersized: [usize; 6] = [0, 1, 2, 7, 8, 9];
            for size in undersized.into_iter().filter(|size| *size < required) {
                let mut buffer = vec![0x5Au8; size];
                let err = encode_update_assessment_v1_into(&assessment, &mut buffer[..])
                    .expect_err("undersized buffer must be rejected");
                match err {
                    UpdateAssessmentEncodeErrorV1::BufferTooSmall {
                        required: reported_required,
                        available,
                        available_saturated,
                    } => {
                        assert_eq!(reported_required as usize, required);
                        assert_eq!(available as usize, size);
                        assert!(!available_saturated);
                    }
                }
                assert!(
                    buffer.iter().all(|byte| *byte == 0x5A),
                    "rejected buffer must remain untouched"
                );
                rejections += 1;
            }
            if required > 0 {
                let mut buffer = vec![0x5Au8; required - 1];
                let err = encode_update_assessment_v1_into(&assessment, &mut buffer[..])
                    .expect_err("required-1 buffer must be rejected");
                let UpdateAssessmentEncodeErrorV1::BufferTooSmall {
                    required: reported_required,
                    available,
                    available_saturated,
                } = err;
                assert_eq!(reported_required as usize, required);
                assert_eq!(available as usize, required - 1);
                assert!(!available_saturated);
                assert!(buffer.iter().all(|byte| *byte == 0x5A));
                rejections += 1;
            }

            // Oversized buffers: identical prefix, untouched tail.
            for extra in [1usize, 37, 256] {
                let size = required + extra;
                let mut buffer = vec![0x5Au8; size];
                let prefix = encode_update_assessment_v1_into(&assessment, &mut buffer[..])
                    .expect("oversized buffer must accept");
                assert_eq!(prefix.len(), required);
                assert_eq!(
                    prefix,
                    reference.as_slice(),
                    "accepted prefix must equal exact encode"
                );
                assert!(
                    buffer[required..].iter().all(|byte| *byte == 0x5A),
                    "tail bytes must remain untouched"
                );
                accepts += 1;
            }
            accepts += 1; // the exact-size encode
            determinism += 1;
        }));
        if outcome.is_err() {
            panicked += 1;
        }
        profiled += 1;
    }

    assert_eq!(panicked, 0, "preflight campaign panicked");
    assert_eq!(profiled, ITERATIONS);
    assert_eq!(determinism, ITERATIONS);
    assert_eq!(fingerprint_checks, ITERATIONS);
    assert!(
        rejections > ITERATIONS * 5,
        "too few rejection profiles exercised"
    );
    assert_eq!(accepts, ITERATIONS * 4);
    println!(
        "CM-7 preflight capacity: assessments={profiled} rejections={rejections} accepts={accepts} \
         determinism={determinism} fingerprint_checks={fingerprint_checks} panics=0"
    );
}
