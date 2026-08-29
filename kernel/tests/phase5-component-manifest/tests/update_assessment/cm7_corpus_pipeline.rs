//! CM-7 corpus-driven combined lifecycle/delta pipeline campaign.
//!
//! Consumes the ten committed before/after pairs under
//! `corpus/cm7/valid/pairNN_{before,after}.toml` and drives each through the
//! full stack: parse -> validate -> canonical V3 -> revision identity ->
//! lifecycle install/prepare/start -> revision delta -> facts -> update
//! assessment -> binary frame V1 -> fingerprint V1.
//!
//! Asserts end-to-end determinism (two runs, identical frame and fingerprint),
//! inspector agreement, facts/delta consistency, and the lifecycle binding of
//! the installed revision. Emits each pair's assessment fingerprint for the
//! evidence record.

mod common;

use common::inspector::inspect;
use crate::component_manifest_canonical::canonicalize_v3;
use crate::component_manifest_lifecycle_model::{
    apply_lifecycle_event_v1, component_revision_v1, revision_delta_v1,
    update_compatibility_facts_v1, ComponentVersionRelationV1, LifecycleEventV1,
    LifecycleSnapshotV1, LifecycleStateV1,
};
use crate::component_manifest_parse::parse_manifest_document_default;
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1,
    fingerprint_update_assessment_v1, update_assessment_v1, MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN,
};
use crate::component_manifest_validate::validate_manifest_v3;
use std::path::{Path, PathBuf};

const PAIR_COUNT: u32 = 10;

fn corpus_valid() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
        .join("cm7")
        .join("valid")
}

fn canonical_from_file(
    dir: &Path,
    name: &str,
) -> crate::component_manifest_canonical::CanonicalManifestV3 {
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let parsed = parse_manifest_document_default(&bytes)
        .unwrap_or_else(|error| panic!("pair fixture {name} failed to parse: {error:?}"));
    let v3 = parsed
        .as_v3()
        .unwrap_or_else(|| panic!("pair fixture {name} did not dispatch to V3"));
    canonicalize_v3(
        &validate_manifest_v3(v3)
            .unwrap_or_else(|error| panic!("pair fixture {name} failed validation: {error:?}")),
    )
}

fn run_pair(dir: &Path, index: u32) -> (Vec<u8>, [u8; 32]) {
    let before = canonical_from_file(dir, &format!("pair{index:02}_before.toml"));
    let after = canonical_from_file(dir, &format!("pair{index:02}_after.toml"));
    assert_eq!(
        before.component_id(),
        after.component_id(),
        "pair {index:02} must share one component identity"
    );

    // Lifecycle composition: install the before revision, prepare, start.
    let before_revision = component_revision_v1(&before);
    let snapshot = LifecycleSnapshotV1::absent();
    let snapshot = apply_lifecycle_event_v1(
        &snapshot,
        &LifecycleEventV1::Installed {
            revision: before_revision.clone(),
        },
    )
    .expect("install is legal from Absent");
    assert_eq!(snapshot.state(), LifecycleStateV1::Installed);
    assert_eq!(snapshot.revision(), Some(&before_revision));
    let snapshot =
        apply_lifecycle_event_v1(&snapshot, &LifecycleEventV1::Prepared).expect("prepare");
    assert_eq!(snapshot.state(), LifecycleStateV1::Ready);
    let snapshot = apply_lifecycle_event_v1(&snapshot, &LifecycleEventV1::Started).expect("start");
    assert_eq!(snapshot.state(), LifecycleStateV1::Running);
    assert_eq!(snapshot.generation(), 3);
    assert_eq!(snapshot.revision(), Some(&before_revision));

    // Delta, facts, assessment, frame, fingerprint.
    let delta = revision_delta_v1(&before, &after).expect("same-component delta");
    assert!(!delta.is_empty(), "pair {index:02} must differ");
    let facts = update_compatibility_facts_v1(&delta);
    assert_eq!(facts.version_relation(), delta.version_relation());
    let _ = ComponentVersionRelationV1::Equal; // relation value varies by pair design

    let assessment = update_assessment_v1(&before, &after).expect("assessment");
    assert_eq!(assessment.facts(), &facts);
    let required = encoded_len_update_assessment_v1(&assessment) as usize;
    let mut buffer = vec![0u8; MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN as usize];
    let frame = encode_update_assessment_v1_into(&assessment, &mut buffer).expect("encode");
    assert_eq!(frame.len(), required);
    let inspected = inspect(frame).expect("inspector accepts");
    assert_eq!(inspected.total_len as usize, frame.len());
    assert_eq!(
        inspected.changed_kinds.len(),
        delta.changed_len() as usize,
        "inspector changed-kind count disagrees with delta"
    );
    (
        frame.to_vec(),
        fingerprint_update_assessment_v1(&assessment).into_bytes(),
    )
}

#[test]
fn cm7_corpus_pairs_full_pipeline_deterministic() {
    let dir = corpus_valid();
    let mut pairs = 0u32;
    for index in 1..=PAIR_COUNT {
        let (frame1, fp1) = run_pair(&dir, index);
        let (frame2, fp2) = run_pair(&dir, index);
        assert_eq!(frame1, frame2, "pair {index:02} frame not deterministic");
        assert_eq!(fp1, fp2, "pair {index:02} fingerprint not deterministic");
        let hex: String = fp1.iter().map(|b| format!("{b:02x}")).collect();
        println!(
            "CM-7 corpus pair{index:02} assessment_fingerprint_v1 = {hex} (frame_len={})",
            frame1.len()
        );
        pairs += 1;
    }
    assert_eq!(pairs, PAIR_COUNT);
    println!("CM-7 corpus pipeline: pairs={pairs} deterministic={pairs} panics=0");
}
