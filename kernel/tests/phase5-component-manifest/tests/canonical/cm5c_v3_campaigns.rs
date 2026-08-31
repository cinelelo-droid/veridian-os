//! CM-5C-R1 high-volume V3 campaigns with independent semantic keys.

mod common;

use common::cm5c_r1::{case, display_pair, semantic_key, source_for};
use crate::component_manifest_canonical::{
    canonicalize_v3, encode_v3_into, encoded_len_v3, fingerprint_v3,
    COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN, COMPONENT_MANIFEST_FINGERPRINT_V2_DOMAIN,
    COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN,
};
use crate::component_manifest_parse::{parse_manifest_document_default, ParsedSourceManifest};
use crate::component_manifest_policy_model::{
    project_validated_component_request_v1, ValidatedComponentRequestV1,
};
use crate::component_manifest_types::SourceManifestV3;
use crate::component_manifest_validate::validate_manifest_v3;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Snapshot {
    validated: crate::component_manifest_validate::ValidatedManifestV3,
    canonical: crate::component_manifest_canonical::CanonicalManifestV3,
    encoded_len: u16,
    frame: Vec<u8>,
    fingerprint: crate::component_manifest_canonical::CanonicalManifestFingerprintV3,
    projection: ValidatedComponentRequestV1,
}

fn snapshot(validated: &crate::component_manifest_validate::ValidatedManifestV3) -> Snapshot {
    let canonical = canonicalize_v3(validated);
    let encoded_len = encoded_len_v3(&canonical);
    let mut buffer = vec![0; encoded_len as usize];
    let frame = encode_v3_into(&canonical, &mut buffer).unwrap().to_vec();
    let fingerprint = fingerprint_v3(&canonical);
    let projection = project_validated_component_request_v1(validated);
    Snapshot {
        validated: validated.clone(),
        canonical,
        encoded_len,
        frame,
        fingerprint,
        projection,
    }
}

fn assert_snapshot_equal(left: &Snapshot, right: &Snapshot, label: &str) {
    assert_eq!(left.validated, right.validated, "{label}: validated");
    assert_eq!(left.canonical, right.canonical, "{label}: canonical");
    assert_eq!(
        left.encoded_len, right.encoded_len,
        "{label}: encoded length"
    );
    assert_eq!(
        left.encoded_len as usize,
        left.frame.len(),
        "{label}: left frame length"
    );
    assert_eq!(
        right.encoded_len as usize,
        right.frame.len(),
        "{label}: right frame length"
    );
    assert_eq!(left.frame, right.frame, "{label}: binary");
    assert_eq!(left.fingerprint, right.fingerprint, "{label}: fingerprint");
    assert_eq!(left.projection, right.projection, "{label}: projection");
}

fn validate_structured(source: &SourceManifestV3) -> Snapshot {
    snapshot(&validate_manifest_v3(source).unwrap())
}

fn validate_parsed(text: &str) -> Snapshot {
    let parsed = parse_manifest_document_default(text.as_bytes())
        .unwrap_or_else(|error| panic!("parse error: {error:?}\nSOURCE:\n{text}"));
    let source = match parsed {
        ParsedSourceManifest::V3(value) => value,
        _ => panic!("expected Schema V3 source"),
    };
    validate_structured(&source)
}

#[test]
fn source_spelling_has_2000_unique_bases_and_24000_complete_pipelines() {
    let mut semantic_keys = BTreeSet::new();
    for index in 0..2_000 {
        assert!(semantic_keys.insert(semantic_key(index)));
    }
    assert_eq!(semantic_keys.len(), 2_000);

    let mut pipelines = 0usize;
    for index in 0..2_000 {
        let value = case(index);
        let expected = validate_structured(&value.manifest);
        for variant in 0..12 {
            let observed = validate_parsed(&source_for(&value, variant));
            assert_snapshot_equal(
                &observed,
                &expected,
                &format!("spelling base={index} variant={variant}"),
            );
            pipelines += 1;
        }
    }
    assert_eq!(pipelines, 24_000);
    println!("spelling_bases=2000 unique_semantic_keys=2000 pipelines=24000 mismatches=0 panics=0");
}

#[test]
fn structured_source_parity_has_10000_unique_semantic_keys() {
    let mut semantic_keys = BTreeSet::new();
    let mut comparisons = 0usize;
    for index in 0..10_000 {
        let value = case(10_000 + index);
        assert!(semantic_keys.insert(semantic_key(10_000 + index)));
        let structured = validate_structured(&value.manifest);
        let emitted = validate_parsed(&source_for(&value, index % 12));
        assert_snapshot_equal(
            &structured,
            &emitted,
            &format!("structured/source case={index}"),
        );
        comparisons += 1;
    }
    assert_eq!(semantic_keys.len(), 10_000);
    assert_eq!(comparisons, 10_000);
    println!("structured_source_cases=10000 unique_semantic_keys=10000 mismatches=0 validation_mismatches=0 canonical_mismatches=0 binary_mismatches=0 fingerprint_mismatches=0");
}

#[test]
fn display_only_has_10000_full_pipeline_inequalities_and_projection_equalities() {
    let mut pairs = BTreeSet::new();
    let mut canonical_inequalities = 0usize;
    let mut binary_inequalities = 0usize;
    let mut fingerprint_inequalities = 0usize;
    let mut projection_equalities = 0usize;
    for index in 0..10_000 {
        let (left_source, right_source) = display_pair(50_000 + index);
        assert!(pairs.insert(format!(
            "{:?}|{:?}",
            left_source.manifest, right_source.manifest
        )));
        let left = validate_structured(&left_source.manifest);
        let right = validate_structured(&right_source.manifest);
        assert_ne!(left.validated, right.validated);
        assert_ne!(left.canonical, right.canonical);
        canonical_inequalities += 1;
        assert_ne!(left.frame, right.frame);
        binary_inequalities += 1;
        assert_ne!(left.fingerprint, right.fingerprint);
        fingerprint_inequalities += 1;
        assert_eq!(left.projection, right.projection);
        projection_equalities += 1;
    }
    assert_eq!(pairs.len(), 10_000);
    assert_eq!(canonical_inequalities, 10_000);
    assert_eq!(binary_inequalities, 10_000);
    assert_eq!(fingerprint_inequalities, 10_000);
    assert_eq!(projection_equalities, 10_000);
    println!("display_only_pairs=10000 unique_pairs=10000 canonical_inequalities=10000 binary_inequalities=10000 fingerprint_inequalities=10000 projection_equalities=10000");
}

#[test]
fn permutation_campaign_has_10000_unique_sets_and_40000_executions() {
    let mut semantic_keys = BTreeSet::new();
    let mut executions = 0usize;
    let mut transformation_counts = [0usize; 4];
    let mut length_counts = [0usize; 33];
    for index in 0..10_000 {
        let value = case(20_000 + index);
        assert!(semantic_keys.insert(semantic_key(20_000 + index)));
        let expected = validate_structured(&value.manifest);
        for (order, transformation_count) in transformation_counts.iter_mut().enumerate() {
            let observed = validate_parsed(&source_for(&value, order));
            assert_snapshot_equal(
                &observed,
                &expected,
                &format!("permutation set={index} order={order}"),
            );
            executions += 1;
            *transformation_count += 1;
            length_counts[value.capabilities.len()] += 1;
        }
    }
    assert_eq!(semantic_keys.len(), 10_000);
    assert_eq!(executions, 40_000);
    assert_eq!(transformation_counts, [10_000; 4]);
    assert!(length_counts.iter().all(|count| *count > 0));
    println!("permutation_sets=10000 complete_executions=40000 original=10000 reverse=10000 rotation=10000 deterministic_shuffle=10000 lengths=all_0_to_32 mismatches=0 panics=0");
}

#[test]
fn determinism_has_25000_unique_validated_inputs_under_catch_unwind() {
    let mut semantic_keys = BTreeSet::new();
    let mut panics = 0usize;
    for index in 0..25_000 {
        assert!(semantic_keys.insert(semantic_key(30_000 + index)));
        let value = case(30_000 + index);
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            let first = validate_structured(&value.manifest);
            let second = validate_structured(&value.manifest);
            assert_snapshot_equal(&first, &second, &format!("determinism index={index}"));
        }));
        if outcome.is_err() {
            panics += 1;
        }
        assert!(outcome.is_ok(), "determinism panic at {index}");
    }
    assert_eq!(semantic_keys.len(), 25_000);
    assert_eq!(panics, 0);
    println!("determinism_inputs=25000 unique_validated=25000 panics=0 canonical_nondeterminism=0 length_nondeterminism=0 binary_nondeterminism=0 fingerprint_nondeterminism=0 projection_nondeterminism=0");
}

#[test]
fn streaming_fingerprint_parity_has_10000_unique_canonical_manifests() {
    let mut semantic_keys = BTreeSet::new();
    let mut comparisons = 0usize;
    for index in 0..10_000 {
        assert!(semantic_keys.insert(semantic_key(40_000 + index)));
        let value = case(40_000 + index);
        let validated = validate_manifest_v3(&value.manifest).unwrap();
        let canonical = canonicalize_v3(&validated);
        let mut frame_buffer = vec![0; encoded_len_v3(&canonical) as usize];
        let frame = encode_v3_into(&canonical, &mut frame_buffer).unwrap();
        let mut hasher = Sha256::new();
        hasher.update(COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN);
        hasher.update(frame);
        let external = hasher.finalize();
        assert_eq!(fingerprint_v3(&canonical).as_bytes(), external.as_slice());
        let v1_domain =
            Sha256::digest([COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN.as_slice(), frame].concat());
        let v2_domain =
            Sha256::digest([COMPONENT_MANIFEST_FINGERPRINT_V2_DOMAIN.as_slice(), frame].concat());
        assert_ne!(v1_domain.as_slice(), external.as_slice());
        assert_ne!(v2_domain.as_slice(), external.as_slice());
        assert_ne!(
            Sha256::digest(
                [
                    &COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN
                        [..COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN.len() - 1],
                    frame,
                ]
                .concat()
            )
            .as_slice(),
            external.as_slice()
        );
        let mut altered_domain = COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN;
        altered_domain[0] ^= 1;
        let mut altered = Sha256::new();
        altered.update(altered_domain);
        altered.update(frame);
        assert_ne!(altered.finalize().as_slice(), external.as_slice());
        assert_ne!(Sha256::digest(frame).as_slice(), external.as_slice());
        let mut tail = frame.to_vec();
        tail.extend_from_slice(&[0, 0xA5, 0xFF]);
        assert_ne!(
            Sha256::digest(
                [
                    COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN.as_slice(),
                    tail.as_slice()
                ]
                .concat()
            )
            .as_slice(),
            external.as_slice()
        );
        comparisons += 1;
    }
    assert_eq!(semantic_keys.len(), 10_000);
    assert_eq!(comparisons, 10_000);
    println!("streaming_inputs=10000 unique_canonical=10000 comparisons=10000 mismatches=0 domain_nul=checked v1_domain=checked v2_domain=checked altered_domain=checked raw_frame=checked caller_tail=checked");
}
