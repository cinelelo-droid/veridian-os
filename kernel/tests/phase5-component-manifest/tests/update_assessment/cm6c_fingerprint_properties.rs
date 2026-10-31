#![allow(missing_docs)]
//! CM-6C fingerprint properties: domain shape, domain separation, direction
//! sensitivity, source-equivalence stability, one-dimension sensitivity, and
//! typed roundtrip. No cryptographic-resistance claim is made.

mod common;

use common::dynamic::{base_owned, canonical_owned, OwnedParts};
use crate::component_manifest_canonical::COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN;
use crate::component_manifest_types::{Architecture, ByteCount, OptionalLimit};
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1,
    fingerprint_update_assessment_v1, update_assessment_v1, UpdateAssessmentFingerprintV1,
    UPDATE_ASSESSMENT_FINGERPRINT_V1_DOMAIN, UPDATE_ASSESSMENT_FINGERPRINT_V1_LEN,
};
use sha2::{Digest, Sha256};

fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part);
    }
    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn frame_of(before: &OwnedParts, after: &OwnedParts) -> Vec<u8> {
    let b = canonical_owned(before);
    let a = canonical_owned(after);
    let assessment = update_assessment_v1(&b, &a).unwrap();
    let len = encoded_len_update_assessment_v1(&assessment);
    let mut buffer = vec![0u8; len as usize];
    encode_update_assessment_v1_into(&assessment, &mut buffer)
        .unwrap()
        .to_vec()
}

fn fingerprint_of(before: &OwnedParts, after: &OwnedParts) -> UpdateAssessmentFingerprintV1 {
    let b = canonical_owned(before);
    let a = canonical_owned(after);
    let assessment = update_assessment_v1(&b, &a).unwrap();
    fingerprint_update_assessment_v1(&assessment)
}

#[test]
fn fingerprint_properties() {
    // 1. Domain is exactly 52 bytes.
    assert_eq!(UPDATE_ASSESSMENT_FINGERPRINT_V1_DOMAIN.len(), 52);
    assert_eq!(UPDATE_ASSESSMENT_FINGERPRINT_V1_LEN, 32);

    // 2. Trailing NUL included.
    assert_eq!(UPDATE_ASSESSMENT_FINGERPRINT_V1_DOMAIN[51], 0);

    let before = base_owned("org.example.cm6c.fp");
    let mut after = base_owned("org.example.cm6c.fp");
    after.version.0 = 2;
    let frame = frame_of(&before, &after);
    let fp = fingerprint_of(&before, &after);

    // Fingerprint definition: SHA-256(domain || frame).
    assert_eq!(
        fp.as_bytes(),
        &sha256(&[&UPDATE_ASSESSMENT_FINGERPRINT_V1_DOMAIN, &frame])
    );

    // 3. Domain without trailing NUL differs.
    let domain_no_nul = &UPDATE_ASSESSMENT_FINGERPRINT_V1_DOMAIN[..51];
    assert_ne!(fp.as_bytes(), &sha256(&[domain_no_nul, &frame]));

    // 4. Frame without domain differs.
    assert_ne!(fp.as_bytes(), &sha256(&[&frame]));

    // 5. Manifest fingerprint domain differs.
    assert_ne!(
        fp.as_bytes(),
        &sha256(&[&COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN, &frame])
    );

    // 6. before/after reversal differs for a non-identical pair.
    let reversed = fingerprint_of(&after, &before);
    assert_ne!(fp, reversed);

    // 7. Source-equivalent (identical canonical content) gives the same digest.
    let before_again = before.clone();
    let after_again = after.clone();
    assert_eq!(fp, fingerprint_of(&before_again, &after_again));

    // 8. Any one-dimension change changes the digest.
    let mut v = before.clone();
    v.version.0 = 9; // version dimension on the before side
    assert_ne!(fp, fingerprint_of(&v, &after));

    let mut d = before.clone();
    d.display = Some("Changed Display".to_string());
    assert_ne!(fp, fingerprint_of(&d, &after));

    let mut arch = before.clone();
    arch.architecture = Architecture::Aarch64;
    assert_ne!(fp, fingerprint_of(&arch, &after));

    let mut memc = before.clone();
    memc.memory = OptionalLimit::Limited(ByteCount::new(1024).unwrap());
    assert_ne!(fp, fingerprint_of(&memc, &after));

    // 9. from_bytes roundtrip.
    let bytes = *fp.as_bytes();
    assert_eq!(UpdateAssessmentFingerprintV1::from_bytes(bytes), fp);

    // 10. as_bytes and into_bytes preserve the 32 bytes.
    assert_eq!(fp.into_bytes(), bytes);
    assert_eq!(fp.as_bytes(), &bytes);
}
