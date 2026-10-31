//! Canonical Update Assessment envelope, Binary Frame V1, and Fingerprint V1
//! (CM-6C).
//!
//! This crate turns the CM-6B declaration facts into one canonical,
//! persistable, fingerprintable evidence artifact: [`UpdateAssessmentV1`].
//!
//! # What this crate is
//!
//! [`UpdateAssessmentV1`] is a deterministic declaration-comparison artifact
//! constructed only from two borrowed `CanonicalManifestV3` values via
//! [`update_assessment_v1`]. It binds exactly the two `ComponentRevisionV1`
//! identities, preserves the whole `RevisionDeltaV1`, preserves the whole
//! `UpdateCompatibilityFactsV1`, and records the exact before/after scalar
//! declarations and the exact added/removed declaration items.
//!
//! The binary frame ([`encode_update_assessment_v1_into`],
//! [`encoded_len_update_assessment_v1`]) is canonical evidence. The
//! fingerprint ([`fingerprint_update_assessment_v1`]) is a content identifier:
//!
//! ```text
//! SHA-256(
//!     b"veridian.component-update-assessment.fingerprint.v1\0"
//!     || Canonical Update Assessment Binary Frame V1
//! )
//! ```
//!
//! # What this crate is not
//!
//! It does not approve or reject an update, authenticate a publisher, prove
//! that either manifest is trusted, prove that an update occurred, authorize
//! lifecycle changes, grant or revoke capabilities, resolve dependencies,
//! reserve resources, or create a process. The fingerprint is not a signature,
//! MAC, anti-replay token, transaction ID, timestamp, or trust decision.
//! Before/after manifest fingerprints bind the assessment to canonical content,
//! but authenticity still requires a future external signature/trust layer.
//!
//! There is no decoder, parser, wire protocol, generic digest API, verdict, or
//! update-execution surface.
//!
//! # Engineering boundary
//!
//! `no_std`, `forbid(unsafe_code)`, no `alloc`, no heap, no I/O, no global
//! state, no recursion. Encoding is allocation-free and transactional. The
//! encoder and fingerprint share one normative private writer, so there is a
//! single V1 layout. Maximum frame length is 21,953 bytes.

// ported: no_std inherited from kernel crate
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod assessment;
mod binary_v1;
mod fingerprint_v1;
mod writer_v1;

pub use assessment::{update_assessment_v1, UpdateAssessmentV1};
pub use binary_v1::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1,
    UpdateAssessmentEncodeErrorV1, MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN,
    UPDATE_ASSESSMENT_BINARY_V1_MAGIC, UPDATE_ASSESSMENT_BINARY_V1_MAJOR,
    UPDATE_ASSESSMENT_BINARY_V1_MINOR,
};
pub use fingerprint_v1::{
    fingerprint_update_assessment_v1, UpdateAssessmentFingerprintV1,
    UPDATE_ASSESSMENT_FINGERPRINT_V1_DOMAIN, UPDATE_ASSESSMENT_FINGERPRINT_V1_LEN,
};

pub(crate) use binary_v1::HEADER_LEN;
