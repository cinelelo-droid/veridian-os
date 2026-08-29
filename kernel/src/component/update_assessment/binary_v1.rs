//! Canonical Update Assessment Binary Frame V1 encoding (CM-6C).

use super::assessment::UpdateAssessmentV1;
use super::writer_v1::{write_update_assessment_v1, SliceSink};

/// Magic bytes identifying a Canonical Update Assessment Binary Frame V1.
///
/// `VCUA` = Veridian Canonical Update Assessment. It is deliberately distinct
/// from the manifest frame magic `VCMF`: an assessment frame evaluates an
/// update between two manifests; it is not a manifest frame.
pub const UPDATE_ASSESSMENT_BINARY_V1_MAGIC: [u8; 4] = *b"VCUA";

/// Update Assessment Binary V1 major version.
pub const UPDATE_ASSESSMENT_BINARY_V1_MAJOR: u8 = 1;

/// Update Assessment Binary V1 minor version.
pub const UPDATE_ASSESSMENT_BINARY_V1_MINOR: u8 = 0;

/// Header length: magic (4) + major (1) + minor (1) + total length u16 (2).
pub(crate) const HEADER_LEN: u16 = 8;

// Per-component maximum sizes used by the compile-time formula.
const MANIFEST_VERSIONS_LEN: u16 = 2 * (2 + 2);
const COMPONENT_ID_MAX: u16 = 2 + 128;
const VERSION_FINGERPRINTS_MAX: u16 = 2 * (12 + 1 + 32) + 2 * 32;
const DISPLAYS_MAX: u16 = 2 * (1 + 2 + 96);
const ARCHITECTURES_LEN: u16 = 2;
const BACKENDS_LEN: u16 = 2;
const RESOURCE_TRIPLES_MAX: u16 = 2 * ((1 + 8) + (1 + 4) + (1 + 8));
const ENTRYPOINTS_MAX: u16 = 2 * (1 + 2 + 192);
const RELATIONS_LEN: u16 = 4;
// Maximum reachable profile keeps the backend equal, so at most ten other
// dimensions change (ExecutionBackend excluded): count byte + 10 tags.
const CHANGED_MAX: u16 = 1 + 10;
const PROVIDED_SETS_MAX: u16 = 2 * (1 + 16 * (2 + 128));
const REQUIRED_SETS_MAX: u16 = 2 * (1 + 32 * (1 + 2 + 128));
// Maximum capability request is the Service class: 1 + 2 + 128 + 1 = 132.
const SERVICE_CAPABILITY_MAX: u16 = 1 + 2 + 128 + 1;
const CAPABILITY_SETS_MAX: u16 = 2 * (1 + 32 * SERVICE_CAPABILITY_MAX);
const FACT_FLAGS_LEN: u16 = 2;

/// Maximum possible Canonical Update Assessment Binary V1 frame length.
///
/// The maximum reachable profile uses two maximum-length Linux entrypoints,
/// an unchanged backend, ten other changed dimensions, and all six set deltas
/// at their maximum and disjoint.
pub const MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN: u16 = 21_953;

// Alternative profile: backend changed (one Native max + one Linux max
// entrypoint) forces all eleven change kinds.
const ENTRYPOINTS_BACKEND_CHANGED: u16 = (1 + 2 + 64) + (1 + 2 + 192);
const CHANGED_ALL_KINDS: u16 = 1 + 11;

/// Length of the largest backend-changed profile (smaller than the global max).
pub const BACKEND_CHANGED_PROFILE_LEN: u16 =
    MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN - ENTRYPOINTS_MAX - CHANGED_MAX
        + ENTRYPOINTS_BACKEND_CHANGED
        + CHANGED_ALL_KINDS;

/// The maximum formula evaluated in `u32` so the `u16` fit check is explicit.
const MAX_FORMULA_SUM: u32 = HEADER_LEN as u32
    + MANIFEST_VERSIONS_LEN as u32
    + COMPONENT_ID_MAX as u32
    + VERSION_FINGERPRINTS_MAX as u32
    + DISPLAYS_MAX as u32
    + ARCHITECTURES_LEN as u32
    + BACKENDS_LEN as u32
    + RESOURCE_TRIPLES_MAX as u32
    + ENTRYPOINTS_MAX as u32
    + RELATIONS_LEN as u32
    + CHANGED_MAX as u32
    + PROVIDED_SETS_MAX as u32
    + REQUIRED_SETS_MAX as u32
    + CAPABILITY_SETS_MAX as u32
    + FACT_FLAGS_LEN as u32;

const _: () = assert!(MAX_FORMULA_SUM == MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN as u32);

const _: () = assert!(MAX_FORMULA_SUM <= u16::MAX as u32);

const _: () = assert!(BACKEND_CHANGED_PROFILE_LEN == 21_826);

const _: () = assert!(BACKEND_CHANGED_PROFILE_LEN < MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN);

/// Compute the exact encoded V1 assessment frame length.
///
/// The length counts only bytes actually present: real changed tags, real
/// set-delta items, and real optional values. It is allocation-free,
/// panic-free, deterministic, and O(changed items + scalar fields).
pub fn encoded_len_update_assessment_v1(assessment: &UpdateAssessmentV1<'_>) -> u16 {
    HEADER_LEN + super::writer_v1::payload_len(assessment)
}

/// Rejection returned when the caller buffer cannot hold the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateAssessmentEncodeErrorV1 {
    /// The buffer is smaller than the exact required frame length.
    BufferTooSmall {
        /// Exact frame length required.
        required: u16,
        /// Available buffer length, saturated to `u32::MAX`.
        available: u32,
        /// Whether the available length exceeded `u32::MAX` and was saturated.
        available_saturated: bool,
    },
}

/// Encode an assessment into a caller-owned buffer.
///
/// The whole frame is preflighted before any write, so an undersized buffer
/// remains byte-for-byte unchanged (transactional). On success the exact frame
/// prefix is returned and any caller tail bytes are left untouched.
pub fn encode_update_assessment_v1_into<'a>(
    assessment: &UpdateAssessmentV1<'_>,
    output: &'a mut [u8],
) -> Result<&'a [u8], UpdateAssessmentEncodeErrorV1> {
    let required = encoded_len_update_assessment_v1(assessment);
    let available_len = output.len();
    if available_len < required as usize {
        let (available, available_saturated) = if available_len > u32::MAX as usize {
            (u32::MAX, true)
        } else {
            (available_len as u32, false)
        };
        return Err(UpdateAssessmentEncodeErrorV1::BufferTooSmall {
            required,
            available,
            available_saturated,
        });
    }

    let mut sink = SliceSink::new(output);
    let written = write_update_assessment_v1(assessment, &mut sink);
    debug_assert_eq!(written, required);
    debug_assert_eq!(sink.position(), required as usize);
    Ok(sink.written())
}
