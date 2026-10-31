//! Canonical Binary Frame V1 encoding (CM-3B).
//!
//! **CM-3B defines canonical bytes, not canonical hashing.**
//!
//! **Canonical Binary V1 is immutable once accepted. Any incompatible encoding
//! change requires a new encoding major version.**
//!
//! This module turns a closed [`CanonicalManifest`] into a deterministic,
//! injective, self-delimiting, platform-independent byte frame. The frame is
//! suitable to later become the input of hashing/signing (CM-3C), but no
//! hashing, digest, or signature API is provided here.
//!
//! # Properties
//!
//! - Deterministic: same manifest → same bytes.
//! - Injective within the `CanonicalManifest` domain.
//! - Self-delimited by the `total frame length` header field.
//! - Versioned (`VCMF` magic + major/minor).
//! - Little-endian explicit for every multibyte integer.
//! - `no_std`, no `alloc`, no `unsafe`, no heap.
//!
//! # Layout (normative)
//!
//! Header (8 bytes): magic `VCMF`, major `1`, minor `0`, total length `u16` LE.
//! Payload follows the CM-3A logical field order exactly. See
//! `docs/CANONICAL_BINARY_V1.md`.

use super::{CanonicalEntrypoint, CanonicalManifest};
use crate::component::types::OptionalLimit;

/// Magic bytes identifying a Canonical Binary Frame V1.
///
/// The magic identifies the frame format; it is **not** a hashing API.
pub const CANONICAL_BINARY_V1_MAGIC: [u8; 4] = *b"VCMF";

/// Encoding major version.
pub const CANONICAL_BINARY_V1_MAJOR: u8 = 1;

/// Encoding minor version.
pub const CANONICAL_BINARY_V1_MINOR: u8 = 0;

// ── Per-field bounded maxima (from component-manifest-types) ────────────────

const HEADER_LEN: u16 = 8;
const MANIFEST_VERSION_LEN: u16 = 4; // u16 major + u16 minor
const COMPONENT_ID_MAX: u16 = 2 + 128; // u16 len + MAX_ID_LEN
const COMPONENT_VERSION_MAX: u16 = 12 + 1 + 32; // 3×u32 + u8 prelen + MAX_PRERELEASE_LEN
const DISPLAY_MAX: u16 = 1 + 2 + 96; // presence + u16 len + MAX_DISPLAY_NAME_BYTES
const ARCH_LEN: u16 = 1;
const BACKEND_LEN: u16 = 1;
const MEMORY_MAX: u16 = 1 + 8; // presence + u64
const CPU_MAX: u16 = 1 + 4; // presence + u32
const STORAGE_MAX: u16 = 1 + 8; // presence + u64
const ENTRYPOINT_MAX: u16 = 1 + 2 + 192; // variant + u16 len + MAX_LINUX_EXECUTABLE_BYTES

/// Maximum possible encoded frame length in bytes (V1).
///
/// Computed from the fixed field maxima; no valid manifest can exceed this.
pub const MAX_CANONICAL_BINARY_V1_LEN: u16 = HEADER_LEN
    + MANIFEST_VERSION_LEN
    + COMPONENT_ID_MAX
    + COMPONENT_VERSION_MAX
    + DISPLAY_MAX
    + ARCH_LEN
    + BACKEND_LEN
    + MEMORY_MAX
    + CPU_MAX
    + STORAGE_MAX
    + ENTRYPOINT_MAX;

// Compile-time proof that the normative maximum is exactly 506.
const _: () = assert!(MAX_CANONICAL_BINARY_V1_LEN == 506);

/// The single public error: the caller-provided buffer is too small.
///
/// No other error condition is possible because a `CanonicalManifest` is
/// already a closed, valid semantic state (no invalid UTF-8, no backend
/// mismatch, no overflow — all bounded by construction).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeError {
    /// The output buffer cannot hold the full frame.
    BufferTooSmall {
        /// Exact number of bytes required.
        required: u16,
        /// Bytes available, saturating at `u32::MAX` for slices longer than that.
        available: u32,
        /// True when the real buffer length exceeded `u32::MAX` and was saturated.
        available_saturated: bool,
    },
}

/// Compute the exact encoded length (in bytes) of `manifest` under V1.
///
/// Bounded by [`MAX_CANONICAL_BINARY_V1_LEN`] (506). Uses fixed-width `u16`
/// arithmetic; the domain is closed so the sum cannot overflow `u16`.
pub fn encoded_len_v1(manifest: &CanonicalManifest) -> u16 {
    let id = manifest.component_id();
    let version = manifest.component_version();
    let pre_len = version.prerelease_bytes().len() as u16;

    let id_len: u16 = 2 + (id.as_bytes().len() as u16);
    let version_len: u16 = 12 + 1 + pre_len;

    let display_len: u16 = match manifest.display_name() {
        None => 1,
        Some(d) => 1 + 2 + (d.as_bytes().len() as u16),
    };

    let limits = manifest.resource_limits();
    let memory_len: u16 = match limits.memory() {
        OptionalLimit::Unspecified => 1,
        OptionalLimit::Limited(_) => 1 + 8,
    };
    let cpu_len: u16 = match limits.cpu() {
        OptionalLimit::Unspecified => 1,
        OptionalLimit::Limited(_) => 1 + 4,
    };
    let storage_len: u16 = match limits.storage() {
        OptionalLimit::Unspecified => 1,
        OptionalLimit::Limited(_) => 1 + 8,
    };

    let entrypoint_target_len: u16 = match manifest.entrypoint() {
        CanonicalEntrypoint::Native(s) => s.as_bytes().len() as u16,
        CanonicalEntrypoint::LinuxGuest(p) => p.as_bytes().len() as u16,
    };
    let entrypoint_len: u16 = 1 + 2 + entrypoint_target_len;

    // Every addend is bounded; the total is ≤ MAX_CANONICAL_BINARY_V1_LEN (506),
    // far below u16::MAX, so this sum cannot overflow by construction.
    HEADER_LEN
        + MANIFEST_VERSION_LEN
        + id_len
        + version_len
        + display_len
        + ARCH_LEN
        + BACKEND_LEN
        + memory_len
        + cpu_len
        + storage_len
        + entrypoint_len
}

/// Bounded write cursor over a caller-provided buffer.
///
/// Construction is gated by the global preflight in [`encode_v1_into`], which
/// guarantees `buf.len() >= required`. The write sequence is deterministic and
/// emits exactly `required` bytes, so every individual slice below is in bounds
/// by construction; no per-write capacity re-check is needed.
struct Cursor<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn put_u8(&mut self, v: u8) {
        self.buf[self.pos] = v;
        self.pos += 1;
    }

    fn put_u16_le(&mut self, v: u16) {
        let b = v.to_le_bytes();
        self.buf[self.pos..self.pos + 2].copy_from_slice(&b);
        self.pos += 2;
    }

    fn put_u32_le(&mut self, v: u32) {
        let b = v.to_le_bytes();
        self.buf[self.pos..self.pos + 4].copy_from_slice(&b);
        self.pos += 4;
    }

    fn put_u64_le(&mut self, v: u64) {
        let b = v.to_le_bytes();
        self.buf[self.pos..self.pos + 8].copy_from_slice(&b);
        self.pos += 8;
    }

    fn put_bytes(&mut self, bytes: &[u8]) {
        let n = bytes.len();
        self.buf[self.pos..self.pos + n].copy_from_slice(bytes);
        self.pos += n;
    }
}

/// Shared infallible field-by-field writer for Canonical Binary Frame V1.
///
/// Writes the header and all payload fields into `c` and returns the total
/// frame length. This is the single source of truth for the V1 layout: both
/// [`encode_v1_into`] and [`encode_v1_preflighted`] delegate to it, so the
/// fingerprint never reimplements the format.
///
/// Callers must guarantee the cursor's backing buffer has at least
/// `encoded_len_v1(manifest)` bytes available; the write sequence then emits
/// exactly that many bytes and never indexes out of bounds.
fn write_v1(manifest: &CanonicalManifest, c: &mut Cursor) -> u16 {
    let required = encoded_len_v1(manifest);

    // ── Header (8 bytes) ──
    c.put_bytes(&CANONICAL_BINARY_V1_MAGIC);
    c.put_u8(CANONICAL_BINARY_V1_MAJOR);
    c.put_u8(CANONICAL_BINARY_V1_MINOR);
    c.put_u16_le(required);

    // ── 1. Manifest schema version ──
    let mv = manifest.manifest_version();
    c.put_u16_le(mv.major());
    c.put_u16_le(mv.minor());

    // ── 2. Component ID ──
    let component_id = manifest.component_id();
    let id_bytes = component_id.as_bytes();
    c.put_u16_le(id_bytes.len() as u16);
    c.put_bytes(id_bytes);

    // ── 3. Component version ──
    let version = manifest.component_version();
    c.put_u32_le(version.major());
    c.put_u32_le(version.minor());
    c.put_u32_le(version.patch());
    let pre = version.prerelease_bytes();
    c.put_u8(pre.len() as u8);
    c.put_bytes(pre);

    // ── 4. Display name ──
    match manifest.display_name() {
        None => c.put_u8(0),
        Some(d) => {
            c.put_u8(1);
            let db = d.as_bytes();
            c.put_u16_le(db.len() as u16);
            c.put_bytes(db);
        }
    }

    // ── 5. Architecture ──
    c.put_u8(manifest.architecture().discriminant());

    // ── 6. Execution backend ──
    c.put_u8(manifest.execution_backend().discriminant());

    // ── 7. Memory limit ──
    let limits = manifest.resource_limits();
    match limits.memory() {
        OptionalLimit::Unspecified => c.put_u8(0),
        OptionalLimit::Limited(b) => {
            c.put_u8(1);
            c.put_u64_le(b.get());
        }
    }

    // ── 8. CPU limit ──
    match limits.cpu() {
        OptionalLimit::Unspecified => c.put_u8(0),
        OptionalLimit::Limited(m) => {
            c.put_u8(1);
            c.put_u32_le(m.get());
        }
    }

    // ── 9. Storage limit ──
    match limits.storage() {
        OptionalLimit::Unspecified => c.put_u8(0),
        OptionalLimit::Limited(b) => {
            c.put_u8(1);
            c.put_u64_le(b.get());
        }
    }

    // ── 10. Entrypoint ──
    match manifest.entrypoint() {
        CanonicalEntrypoint::Native(s) => {
            c.put_u8(1);
            let tb = s.as_bytes();
            c.put_u16_le(tb.len() as u16);
            c.put_bytes(tb);
        }
        CanonicalEntrypoint::LinuxGuest(p) => {
            c.put_u8(2);
            let tb = p.as_bytes();
            c.put_u16_le(tb.len() as u16);
            c.put_bytes(tb);
        }
    }

    required
}

/// Encode into a fixed maximum-size buffer after capacity is established.
///
/// Infallible: the buffer is `[u8; MAX_CANONICAL_BINARY_V1_LEN]`, which always
/// holds any valid frame. Returns the number of bytes written. Used internally
/// by the fingerprint so it can hash the frame without a fallible path; not a
/// public API.
pub(crate) fn encode_v1_preflighted(
    manifest: &CanonicalManifest,
    output: &mut [u8; MAX_CANONICAL_BINARY_V1_LEN as usize],
) -> u16 {
    let mut c = Cursor {
        buf: output,
        pos: 0,
    };
    let written = write_v1(manifest, &mut c);
    // The cursor must have advanced exactly to the predicted length.
    debug_assert_eq!(c.pos, written as usize);
    written
}

/// Encode `manifest` into `output` as a Canonical Binary Frame V1.
///
/// On success returns the written prefix (`output[..required]`). On
/// insufficient capacity returns [`EncodeError::BufferTooSmall`] without
/// writing a single byte. Bytes beyond the written prefix are never touched.
///
/// Infallible with respect to manifest content: a `CanonicalManifest` is a
/// closed valid state. Allocation-free and panic-free.
pub fn encode_v1_into<'a>(
    manifest: &CanonicalManifest,
    output: &'a mut [u8],
) -> Result<&'a [u8], EncodeError> {
    let required = encoded_len_v1(manifest);

    // Global preflight: reject undersized buffers before writing anything.
    let out_len = output.len();
    if out_len < required as usize {
        let (available, saturated) = if out_len > u32::MAX as usize {
            (u32::MAX, true)
        } else {
            (out_len as u32, false)
        };
        return Err(EncodeError::BufferTooSmall {
            required,
            available,
            available_saturated: saturated,
        });
    }

    let mut c = Cursor {
        buf: output,
        pos: 0,
    };
    let written = write_v1(manifest, &mut c);

    // The cursor must have advanced exactly to the predicted length.
    debug_assert_eq!(written, required);
    debug_assert_eq!(c.pos, required as usize);

    Ok(&c.buf[..required as usize])
}
