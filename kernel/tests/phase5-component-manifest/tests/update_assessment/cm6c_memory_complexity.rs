#![allow(missing_docs)]
//! CM-6C memory and complexity evidence.

use crate::component_manifest_update_assessment::{
    UpdateAssessmentEncodeErrorV1, UpdateAssessmentFingerprintV1,
};

#[test]
fn memory_sizes_and_structural_bounds() {
    let assessment_size =
        core::mem::size_of::<crate::component_manifest_update_assessment::UpdateAssessmentV1<'static>>();
    let error_size = core::mem::size_of::<UpdateAssessmentEncodeErrorV1>();
    let fingerprint_size = core::mem::size_of::<UpdateAssessmentFingerprintV1>();

    println!("size_of_UpdateAssessmentV1={assessment_size}");
    println!("size_of_UpdateAssessmentEncodeErrorV1={error_size}");
    println!("size_of_UpdateAssessmentFingerprintV1={fingerprint_size}");

    // The fingerprint is exactly 32 bytes.
    assert_eq!(fingerprint_size, 32);

    // The assessment borrows through RevisionDeltaV1; it must not embed a
    // canonical manifest or maximum-sized declaration arrays. RevisionDeltaV1
    // holds two references, two revisions, four relation enums, an 11-slot
    // changed-kind array, and six u8 counters. A canonical manifest alone is
    // far larger; assert the assessment stays small and borrowed.
    assert!(
        assessment_size < 512,
        "assessment must borrow, not own manifests/arrays (got {assessment_size})"
    );

    // The error is a small tagged value.
    assert!(error_size <= 16);
}
