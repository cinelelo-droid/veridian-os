//! Canonical Manifest Fingerprint V2 (CM-4C).
//!
//! The digest is computed as `SHA-256(domain V2 || Canonical Binary Frame V2)`
//! through the private shared V2 writer. The frame is streamed into SHA-256;
//! no maximum-sized frame buffer is allocated.

use sha2::{Digest, Sha256};

use super::v2_writer::{write_v2, V2Sink};
use super::CanonicalManifestV2;

/// Domain separator for Canonical Manifest Fingerprint V2, including NUL.
pub const COMPONENT_MANIFEST_FINGERPRINT_V2_DOMAIN: [u8; 43] =
    *b"veridian.component-manifest.fingerprint.v2\0";

/// Length of a Canonical Manifest Fingerprint V2 digest.
pub const COMPONENT_MANIFEST_FINGERPRINT_V2_LEN: usize = 32;

const MAX_HASH_INPUT_LEN: usize =
    COMPONENT_MANIFEST_FINGERPRINT_V2_DOMAIN.len() + super::MAX_CANONICAL_BINARY_V2_LEN as usize;
const _: () = assert!(MAX_HASH_INPUT_LEN == 6823);

/// Typed 32-byte Canonical Manifest Fingerprint V2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CanonicalManifestFingerprintV2 {
    bytes: [u8; COMPONENT_MANIFEST_FINGERPRINT_V2_LEN],
}

impl CanonicalManifestFingerprintV2 {
    /// Re-wrap an already stored digest without claiming authenticity.
    pub const fn from_bytes(bytes: [u8; COMPONENT_MANIFEST_FINGERPRINT_V2_LEN]) -> Self {
        Self { bytes }
    }

    /// Borrow the digest bytes.
    pub const fn as_bytes(&self) -> &[u8; COMPONENT_MANIFEST_FINGERPRINT_V2_LEN] {
        &self.bytes
    }

    /// Return the digest bytes by value.
    pub const fn into_bytes(self) -> [u8; COMPONENT_MANIFEST_FINGERPRINT_V2_LEN] {
        self.bytes
    }
}

struct HashSink<'a> {
    hasher: &'a mut Sha256,
}

impl V2Sink for HashSink<'_> {
    fn put(&mut self, bytes: &[u8]) {
        self.hasher.update(bytes);
    }
}

/// Compute the Canonical Manifest Fingerprint V2.
///
/// This is a content identifier only. It is not a signature, MAC, key,
/// certificate, authorization decision, or policy result.
pub fn fingerprint_v2(manifest: &CanonicalManifestV2) -> CanonicalManifestFingerprintV2 {
    let mut hasher = Sha256::new();
    hasher.update(COMPONENT_MANIFEST_FINGERPRINT_V2_DOMAIN);
    let mut sink = HashSink {
        hasher: &mut hasher,
    };
    let written = write_v2(manifest, &mut sink);
    debug_assert!(written <= super::MAX_CANONICAL_BINARY_V2_LEN);
    let digest = hasher.finalize();
    let mut bytes = [0u8; COMPONENT_MANIFEST_FINGERPRINT_V2_LEN];
    bytes.copy_from_slice(&digest);
    CanonicalManifestFingerprintV2 { bytes }
}
