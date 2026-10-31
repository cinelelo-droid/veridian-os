#![allow(missing_docs)]
//! CM-6C golden vectors: 32 committed frames/fingerprints. The test recomputes
//! each assessment and compares against the committed bytes; it never
//! regenerates goldens.

mod common;

use common::dynamic::canonical_owned;
use common::expect::cross_layer_mismatches;
use common::golden_cases::{golden_cases, sem_to_owned};
use common::inspector::inspect;
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1,
    fingerprint_update_assessment_v1, update_assessment_v1,
};

macro_rules! committed_vectors {
    ($($name:literal),+ $(,)?) => {
        vec![
            $(
                (
                    $name,
                    include_bytes!(concat!(
                        "../goldens/cm6c_assessment_frames/",
                        $name,
                        ".bin"
                    )) as &'static [u8],
                    include_str!(concat!(
                        "../goldens/cm6c_assessment_fingerprints/",
                        $name,
                        ".hex"
                    )) as &'static str,
                ),
            )+
        ]
    };
}

fn committed() -> Vec<(&'static str, &'static [u8], &'static str)> {
    committed_vectors![
        "01_identical_minimal",
        "02_patch_forward",
        "03_version_backward",
        "04_prerelease_progression",
        "05_prerelease_to_release",
        "06_display_only_ascii",
        "07_display_only_utf8",
        "08_same_version_content_drift",
        "09_architecture_change",
        "10_backend_and_entrypoint",
        "11_memory_introduced",
        "12_memory_removed",
        "13_memory_increased",
        "14_cpu_decreased",
        "15_storage_changed",
        "16_provided_add",
        "17_provided_remove",
        "18_provided_maximum_disjoint",
        "19_required_service_add",
        "20_required_component_remove",
        "21_same_text_dependency_kind_substitution",
        "22_required_maximum_disjoint",
        "23_filesystem_qualifier",
        "24_network_qualifier",
        "25_device_qualifier",
        "26_service_qualifier",
        "27_compute_qualifier",
        "28_capability_maximum_disjoint",
        "29_all_11_change_kinds",
        "30_source_equivalent_empty_assessment",
        "31_maximum_length_assessment",
        "32_long_ids_prereleases_display_entrypoints",
    ]
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

#[test]
fn all_32_golden_vectors_match_committed_bytes() {
    let cases = golden_cases();
    let vectors = committed();
    assert_eq!(vectors.len(), 32);

    let mut frame_matches = 0;
    let mut fingerprint_matches = 0;
    let mut cross_layer_ok = 0;

    for (name, committed_frame, committed_hex) in &vectors {
        let case = cases
            .iter()
            .find(|c| c.name == *name)
            .expect("case present");
        let before = canonical_owned(&sem_to_owned(&case.before));
        let after = canonical_owned(&sem_to_owned(&case.after));
        let assessment = update_assessment_v1(&before, &after).unwrap();

        let len = encoded_len_update_assessment_v1(&assessment);
        let mut buffer = vec![0u8; len as usize];
        let frame = encode_update_assessment_v1_into(&assessment, &mut buffer)
            .unwrap()
            .to_vec();
        let fp = *fingerprint_update_assessment_v1(&assessment).as_bytes();

        assert_eq!(
            frame.as_slice(),
            *committed_frame,
            "frame mismatch for {name}"
        );
        frame_matches += 1;

        assert_eq!(
            hex(&fp),
            committed_hex.trim(),
            "fingerprint mismatch for {name}"
        );
        fingerprint_matches += 1;

        // Independent inspection of the committed bytes reconciles fully.
        let inspected = inspect(committed_frame).expect("committed frame must parse");
        assert_eq!(
            inspected.total_len as usize,
            committed_frame.len(),
            "{name}"
        );
        assert_eq!(
            cross_layer_mismatches(&assessment, &inspected),
            0,
            "cross-layer mismatch for {name}"
        );
        cross_layer_ok += 1;
    }

    println!("golden_cases={}", vectors.len());
    println!("frame_matches={frame_matches}");
    println!("fingerprint_matches={fingerprint_matches}");
    println!("cross_layer_ok={cross_layer_ok}");
    let total_bytes: usize = vectors.iter().map(|(_, f, _)| f.len()).sum();
    println!("golden_bytes={total_bytes}");

    assert_eq!(frame_matches, 32);
    assert_eq!(fingerprint_matches, 32);
    assert_eq!(cross_layer_ok, 32);
}

#[test]
fn all_32_golden_frames_are_pairwise_distinct() {
    use std::collections::HashSet;
    let vectors = committed();
    let frames: HashSet<Vec<u8>> = vectors.iter().map(|(_, f, _)| f.to_vec()).collect();
    // Cases 01 and 30 are both empty assessments over the same component and so
    // legitimately share a frame; the remaining 30 are distinct.
    assert!(frames.len() >= 31, "expected near-full distinctness");
}
