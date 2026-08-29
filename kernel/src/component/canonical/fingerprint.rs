//! Canonical Manifest Fingerprint V1 (CM-3C).
//!
//! **Canonical Manifest Fingerprint V1 =**
//! ```text
//! SHA-256(
//!     b"veridian.component-manifest.fingerprint.v1\0"
//!     || Canonical Binary Frame V1
//! )
//! ```
//!
//! **Fingerprint V1 identifies canonical content. It does not establish
//! authenticity, trust, policy approval, or authorization.** It is not a
//! signature, not a MAC, and does not prove origin.
//!
//! The fingerprint is computed exclusively over the Canonical Binary Frame V1
//! produced by the shared V1 writer behind [`super::encode_v1_into`]; it never
//! re-derives the layout and never hashes source text or a source manifest. A
//! fixed 43-byte domain separator (including its trailing NUL) is prefixed so
//! that this digest cannot collide with digests of other protocols.
//!
//! Properties: deterministic, typed, fixed-width (32 bytes), `no_std`,
//! allocation-free, platform-independent, infallible, panic-free.

use super::binary::encode_v1_preflighted;
use super::CanonicalManifest;
use super::MAX_CANONICAL_BINARY_V1_LEN;
use sha2::{Digest, Sha256};

/// Domain separator for Canonical Manifest Fingerprint V1.
///
/// Exactly 43 bytes: ASCII lowercase label plus a trailing NUL. The NUL is part
/// of the hashed input. There is no newline, no length prefix, and no other
/// terminator. Changing this value (or the algorithm) requires a new
/// fingerprint version; V1 is immutable.
pub const COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN: [u8; 43] =
    *b"veridian.component-manifest.fingerprint.v1\0";

/// Length in bytes of a Canonical Manifest Fingerprint V1 (SHA-256 output).
pub const COMPONENT_MANIFEST_FINGERPRINT_V1_LEN: usize = 32;

/// A Canonical Manifest Fingerprint V1: the 32-byte SHA-256 digest of
/// `DOMAIN || Canonical Binary Frame V1`.
///
/// This is a content identifier only. It is not a signature and confers no
/// authority. The inner field is private; construct via [`fingerprint_v1`] or
/// re-wrap a stored digest with [`CanonicalManifestFingerprintV1::from_bytes`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CanonicalManifestFingerprintV1 {
    bytes: [u8; COMPONENT_MANIFEST_FINGERPRINT_V1_LEN],
}

impl CanonicalManifestFingerprintV1 {
    /// Reconstruct a typed fingerprint from an already-stored 32-byte digest.
    ///
    /// This only re-wraps bytes; it does not validate authenticity or recompute
    /// anything.
    pub const fn from_bytes(bytes: [u8; COMPONENT_MANIFEST_FINGERPRINT_V1_LEN]) -> Self {
        Self { bytes }
    }

    /// Borrow the 32-byte digest.
    pub const fn as_bytes(&self) -> &[u8; COMPONENT_MANIFEST_FINGERPRINT_V1_LEN] {
        &self.bytes
    }

    /// Consume the fingerprint and return the 32-byte digest by value.
    pub const fn into_bytes(self) -> [u8; COMPONENT_MANIFEST_FINGERPRINT_V1_LEN] {
        self.bytes
    }
}

/// Compute the Canonical Manifest Fingerprint V1 of `manifest`.
///
/// Infallible, deterministic, allocation-free, and panic-free:
///
/// 1. encode the manifest into a fixed 506-byte stack buffer (the shared
///    infallible V1 writer);
/// 2. hash `COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN` followed by exactly the
///    `encoded_len_v1` produced frame prefix (never the trailing buffer bytes);
/// 3. wrap the 32-byte SHA-256 digest in the typed fingerprint.
///
/// The manifest is not mutated and the Canonical Binary V1 layout is unchanged.
pub fn fingerprint_v1(manifest: &CanonicalManifest) -> CanonicalManifestFingerprintV1 {
    let mut frame = [0u8; MAX_CANONICAL_BINARY_V1_LEN as usize];
    let len = encode_v1_preflighted(manifest, &mut frame);

    let mut hasher = Sha256::new();
    hasher.update(COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN);
    hasher.update(&frame[..len as usize]);
    let digest = hasher.finalize();

    let mut bytes = [0u8; COMPONENT_MANIFEST_FINGERPRINT_V1_LEN];
    bytes.copy_from_slice(digest.as_slice());
    CanonicalManifestFingerprintV1 { bytes }
}
