//! Canonical Update Assessment Fingerprint V1 (CM-6C).

use sha2::{Digest, Sha256};

use super::assessment::UpdateAssessmentV1;
use super::writer_v1::{write_update_assessment_v1, UpdateAssessmentV1Sink};

/// Domain separator for Update Assessment Fingerprint V1, including the NUL.
///
/// Exactly 52 bytes. It is distinct from the manifest fingerprint domain so an
/// assessment fingerprint can never collide with a manifest fingerprint.
pub const UPDATE_ASSESSMENT_FINGERPRINT_V1_DOMAIN: [u8; 52] =
    *b"veridian.component-update-assessment.fingerprint.v1\0";

/// Length of an Update Assessment Fingerprint V1 digest.
pub const UPDATE_ASSESSMENT_FINGERPRINT_V1_LEN: usize = 32;

/// Typed 32-byte Update Assessment Fingerprint V1.
///
/// A content identifier over the canonical assessment frame. It is not a
/// signature, MAC, anti-replay token, transaction ID, timestamp, or trust
/// decision. [`UpdateAssessmentFingerprintV1::from_bytes`] only re-wraps bytes
/// that were already stored; it does not verify or authenticate anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdateAssessmentFingerprintV1 {
    bytes: [u8; UPDATE_ASSESSMENT_FINGERPRINT_V1_LEN],
}

impl UpdateAssessmentFingerprintV1 {
    /// Re-wrap an already stored digest without claiming authenticity.
    pub const fn from_bytes(bytes: [u8; UPDATE_ASSESSMENT_FINGERPRINT_V1_LEN]) -> Self {
        Self { bytes }
    }

    /// Borrow the digest bytes.
    pub const fn as_bytes(&self) -> &[u8; UPDATE_ASSESSMENT_FINGERPRINT_V1_LEN] {
        &self.bytes
    }

    /// Return the digest bytes by value.
    pub const fn into_bytes(self) -> [u8; UPDATE_ASSESSMENT_FINGERPRINT_V1_LEN] {
        self.bytes
    }
}

struct HashSink<'a> {
    hasher: &'a mut Sha256,
}

impl UpdateAssessmentV1Sink for HashSink<'_> {
    fn put(&mut self, bytes: &[u8]) {
        self.hasher.update(bytes);
    }
}

/// Compute `SHA-256(domain || Canonical Update Assessment Binary Frame V1)`.
///
/// The frame is streamed through the same normative writer used by the
/// encoder; no full-frame stack buffer is materialized for hashing.
pub fn fingerprint_update_assessment_v1(
    assessment: &UpdateAssessmentV1<'_>,
) -> UpdateAssessmentFingerprintV1 {
    let mut hasher = Sha256::new();
    hasher.update(UPDATE_ASSESSMENT_FINGERPRINT_V1_DOMAIN);
    let mut sink = HashSink {
        hasher: &mut hasher,
    };
    let written = write_update_assessment_v1(assessment, &mut sink);
    debug_assert!(written <= super::MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN);
    let digest = hasher.finalize();
    let mut bytes = [0u8; UPDATE_ASSESSMENT_FINGERPRINT_V1_LEN];
    bytes.copy_from_slice(&digest);
    UpdateAssessmentFingerprintV1 { bytes }
}
