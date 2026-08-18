//! VIO-7A locked feature-model regressions (virtio-core).
//!
//! These tests compile against the VIO-7A baseline `e9dd89c`. They pin the packed
//! feature bit (34), the negotiation policy that keeps packed non-operational by
//! default, and the reconciliation that `FeatureBit` is a `u16` alias (so the bit
//! is a plain constant, not a `FeatureBit::new(34)` newtype call). Their hash is
//! locked in evidence/VIO-7A/VIO7A_LOCKED_TESTS.sha256.

use std::path::PathBuf;

use crate::virtio::core::{
    validate_acknowledged, FeatureError, FeatureSet, FeatureValidationPolicy, VIRTIO_F_RING_PACKED,
    VIRTIO_F_VERSION_1,
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn features_src() -> String {
    std::fs::read_to_string(root().join("crates/virtio-core/src/features.rs")).unwrap_or_default()
}

#[test]
fn packed_feature_bit_is_34() {
    assert_eq!(VIRTIO_F_RING_PACKED, 34);
}

#[test]
fn feature_set_models_bit_34() {
    let empty = FeatureSet::empty();
    assert!(!empty.get(VIRTIO_F_RING_PACKED));
    let with = empty.with_bit(VIRTIO_F_RING_PACKED).unwrap();
    assert!(with.get(VIRTIO_F_RING_PACKED));
    // A distinct bit does not alias packed.
    let v1 = empty.with_bit(VIRTIO_F_VERSION_1).unwrap();
    assert!(!v1.get(VIRTIO_F_RING_PACKED));
}

#[test]
fn default_sandbox_policy_rejects_packed() {
    // Packed stays non-operational under the default sandbox policy.
    let offered = FeatureSet::empty()
        .with_bit(VIRTIO_F_VERSION_1)
        .unwrap()
        .with_bit(VIRTIO_F_RING_PACKED)
        .unwrap();
    let err = validate_acknowledged(offered, offered, FeatureValidationPolicy::sandbox_default())
        .unwrap_err();
    assert!(matches!(err, FeatureError::Incompatible { .. }));
    assert!(FeatureValidationPolicy::sandbox_default().reject_packed_until_supported);
}

#[test]
fn permissive_policy_accepts_packed_for_validation_only() {
    // A policy with the gate lifted accepts packed (used for read-side validation
    // and tests). This does NOT make packed operational device-wide.
    let offered = FeatureSet::empty()
        .with_bit(VIRTIO_F_VERSION_1)
        .unwrap()
        .with_bit(VIRTIO_F_RING_PACKED)
        .unwrap();
    let policy = FeatureValidationPolicy {
        reject_packed_until_supported: false,
        require_version_1_for_modern: true,
    };
    assert!(validate_acknowledged(offered, offered, policy).is_ok());
}

#[test]
#[ignore = "C-12: source-layout audit; superseded by C-13 forbid(unsafe)+token scan"]
fn packed_bit_is_a_plain_u16_alias_constant() {
    // FeatureBit is `pub type FeatureBit = u16` - the packed bit is a plain
    // constant, NOT a `FeatureBit::new(34)` newtype constructor (which would not
    // compile against a type alias). Document the reconciliation explicitly.
    let src = features_src();
    assert!(
        src.contains("pub type FeatureBit = u16"),
        "FeatureBit must remain a u16 alias"
    );
    assert!(
        src.contains("pub const VIRTIO_F_RING_PACKED: FeatureBit = 34;"),
        "packed bit is a plain constant = 34"
    );
    assert!(
        !src.contains("FeatureBit::new(34)"),
        "no newtype constructor for the packed bit (FeatureBit is a u16 alias)"
    );
}
