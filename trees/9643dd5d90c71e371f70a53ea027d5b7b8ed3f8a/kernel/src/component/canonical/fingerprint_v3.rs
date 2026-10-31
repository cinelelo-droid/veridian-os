//! Canonical Manifest Fingerprint V3 (CM-5C).

use sha2::{Digest, Sha256};

use super::v3_writer::{write_v3, V3Sink};
use super::CanonicalManifestV3;

/// Domain separator for Canonical Manifest Fingerprint V3, including NUL.
pub const COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN: [u8; 43] =
    *b"veridian.component-manifest.fingerprint.v3\0";

/// Length of a Canonical Manifest Fingerprint V3 digest.
pub const COMPONENT_MANIFEST_FINGERPRINT_V3_LEN: usize = 32;

/// Typed 32-byte Canonical Manifest Fingerprint V3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CanonicalManifestFingerprintV3 {
    bytes: [u8; COMPONENT_MANIFEST_FINGERPRINT_V3_LEN],
}

impl CanonicalManifestFingerprintV3 {
    /// Re-wrap an already stored digest without claiming authenticity.
    pub const fn from_bytes(bytes: [u8; COMPONENT_MANIFEST_FINGERPRINT_V3_LEN]) -> Self {
        Self { bytes }
    }

    /// Borrow the digest bytes.
    pub const fn as_bytes(&self) -> &[u8; COMPONENT_MANIFEST_FINGERPRINT_V3_LEN] {
        &self.bytes
    }

    /// Return the digest bytes by value.
    pub const fn into_bytes(self) -> [u8; COMPONENT_MANIFEST_FINGERPRINT_V3_LEN] {
        self.bytes
    }
}

struct HashSink<'a> {
    hasher: &'a mut Sha256,
}

impl V3Sink for HashSink<'_> {
    fn put(&mut self, bytes: &[u8]) {
        self.hasher.update(bytes);
    }
}

/// Compute SHA-256 of the exact V3 domain followed by the streamed V3 frame.
pub fn fingerprint_v3(manifest: &CanonicalManifestV3) -> CanonicalManifestFingerprintV3 {
    let mut hasher = Sha256::new();
    hasher.update(COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN);
    let mut sink = HashSink {
        hasher: &mut hasher,
    };
    let written = write_v3(manifest, &mut sink);
    debug_assert!(written <= super::MAX_CANONICAL_BINARY_V3_LEN);
    let digest = hasher.finalize();
    let mut bytes = [0u8; COMPONENT_MANIFEST_FINGERPRINT_V3_LEN];
    bytes.copy_from_slice(&digest);
    CanonicalManifestFingerprintV3 { bytes }
}
