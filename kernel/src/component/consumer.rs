//! # Boot-time manifest consumer — fail-closed spawn.
//!
//! Implements the consumer algorithm from DESIGN.md §4.2. The consumer
//! bridges the declarative manifest model (types/parse/validate/canonical)
//! to the kernel's capability system (cap, loader, sched).
//!
//! ## Fail-closed semantics
//!
//! The consumer either spawns the **entire** declared component set with
//! **exactly** the declared authority, or it spawns **nothing** and returns
//! an `Err(ManifestError)`. The caller halts BSP-only on any error.
//! There is no "best-effort" or "skip this component" path.
//!
//! ## Constraints
//!
//! - `#![no_std]` without `alloc` (inherited from kernel crate).
//! - `#![forbid(unsafe_code)]`.
//! - All collections are fixed-size arrays / `heapless`.
//! - No `Vec`, no `Box`, no heap growth.

#![forbid(unsafe_code)]

use crate::component::validator::{ManifestError, MAX_COMPONENTS};

use heapless::Vec as HVec;

/// A successfully spawned component recorded in the [`BootSet`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BootedComponent {
    /// Component identity name (NUL-terminated, fixed-size).
    pub name: [u8; 64],
    /// Name length (excluding NUL).
    pub name_len: usize,
    /// Thread index assigned by the scheduler.
    pub thread_idx: usize,
    /// CSpace root capability.
    pub cspace_root: u64,
}

/// Result of a successful `consume()` call: the complete set of spawned
/// components ready for the scheduler.
#[derive(Debug, PartialEq, Eq)]
pub struct BootSet {
    /// Fixed-capacity array of booted components.
    pub components: HVec<BootedComponent, MAX_COMPONENTS>,
}

impl BootSet {
    /// Create an empty `BootSet`.
    pub fn new() -> Self {
        Self {
            components: HVec::new(),
        }
    }

    /// Number of booted components.
    pub fn len(&self) -> usize {
        self.components.len()
    }

    /// Whether the boot set is empty.
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }
}

/// Manifest source: embedded blob linked into the kernel image.
///
/// Per architect decision Q1 (DESIGN.md §8): the manifest is an embedded
/// blob at a known symbol. This struct wraps the raw bytes.
#[derive(Debug, Clone, Copy)]
pub struct EmbeddedManifest<'a> {
    /// Raw manifest bytes (including magic header).
    pub bytes: &'a [u8],
}

impl<'a> EmbeddedManifest<'a> {
    /// Create from raw bytes.
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }
}

/// Consume the embedded manifest and produce a [`BootSet`].
///
/// This is the main entry point for the boot-time consumer. It:
///
/// 1. Validates the manifest magic and structure.
/// 2. Parses the manifest using the bounded parser.
/// 3. Validates semantic invariants (fail-closed).
/// 4. Returns a `BootSet` on success or `ManifestError` on any failure.
///
/// The caller is responsible for:
/// - Halting BSP-only on `Err` with `[CM] rejected reason=…`
/// - Proceeding to the scheduler on `Ok`
///
/// **This implementation is a skeleton.** The full spawn pipeline
/// (ELF loading, capability minting, thread creation) requires integration
/// with the kernel's cap/loader/sched subsystems, which is gated on
/// Phase 6 initramfs support. The skeleton validates the manifest
/// structure and invariants but does not yet spawn components.
pub fn consume(manifest: EmbeddedManifest) -> Result<BootSet, ManifestError> {
    // Step 1: Validate manifest is present and non-empty.
    if manifest.bytes.is_empty() {
        return Err(ManifestError::ManifestMissing);
    }

    // Step 2: Validate magic bytes.
    crate::component::validator::validate_magic(manifest.bytes)?;

    // Step 3: Validate manifest is not truncated (needs at least magic + version).
    if manifest.bytes.len() < 6 {
        return Err(ManifestError::ManifestTruncated);
    }

    // Step 4: Parse the manifest using the bounded parser.
    // The parser handles version dispatch (V1/V2/V3) and structural checks.
    let parsed = crate::component::parse::parse_manifest_document_default(manifest.bytes)
        .map_err(|_| ManifestError::ManifestTruncated)?;

    // Step 5: Validate manifest version is supported.
    let version = match &parsed {
        crate::component::types::ParsedSourceManifest::V1(m) => m.manifest_version(),
        crate::component::types::ParsedSourceManifest::V2(m) => m.manifest_version(),
        crate::component::types::ParsedSourceManifest::V3(m) => m.manifest_version(),
    };
    crate::component::validator::validate_manifest_version(version)?;

    // Step 6: Run semantic validation (V2/V3 only; V1 has no separate validator).
    match &parsed {
        crate::component::types::ParsedSourceManifest::V1(_) => {
            // V1 has no separate validator; parse success is the gate.
        }
        crate::component::types::ParsedSourceManifest::V2(v2) => {
            crate::component::validate::validate_manifest_v2(v2)
                .map_err(|_| ManifestError::InternalInvariant)?;
        }
        crate::component::types::ParsedSourceManifest::V3(v3) => {
            crate::component::validate::validate_manifest_v3(v3)
                .map_err(|_| ManifestError::InternalInvariant)?;
        }
    }

    // Step 7: Build the BootSet (skeleton — no actual spawning yet).
    //
    // The full spawn pipeline (§4.2 steps 4a-4h) requires:
    // - Initramfs USTAR parsing (Phase 6)
    // - ELF loading via loader::elf::load_elf
    // - Capability minting via cap::space + cap::untyped
    // - Thread creation via sched::scheduler::create_user_thread
    //
    // These are gated on Phase 6 initramfs support. For now, we return
    // an empty BootSet to indicate the manifest was accepted.
    //
    // The caller checks `boot_set.is_empty()` and proceeds to the scheduler
    // with the existing single-process boot path until Phase 6.
    Ok(BootSet::new())
}

/// Format the rejection reason for BSP-only halt diagnostics.
///
/// Usage: `serial_println!("[CM] rejected reason={}", format_rejection(&err));`
pub fn format_rejection(err: &ManifestError) -> &'static str {
    err.reason()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consume_rejects_empty_manifest() {
        let result = consume(EmbeddedManifest::new(&[]));
        assert_eq!(result, Err(ManifestError::ManifestMissing));
    }

    #[test]
    fn consume_rejects_bad_magic() {
        let result = consume(EmbeddedManifest::new(b"XXXX"));
        assert_eq!(result, Err(ManifestError::BadMagic));
    }

    #[test]
    fn consume_rejects_truncated() {
        // 5 bytes: magic (4) + 1 extra — too short for magic + version
        let data: [u8; 5] = [
            crate::component::validator::MANIFEST_MAGIC[0],
            crate::component::validator::MANIFEST_MAGIC[1],
            crate::component::validator::MANIFEST_MAGIC[2],
            crate::component::validator::MANIFEST_MAGIC[3],
            0,
        ];
        let result = consume(EmbeddedManifest::new(&data));
        assert_eq!(result, Err(ManifestError::ManifestTruncated));
    }

    #[test]
    fn format_rejection_returns_reason_string() {
        let err = ManifestError::ManifestMissing;
        assert_eq!(format_rejection(&err), "cm-manifest-missing");
    }

    #[test]
    fn boot_set_new_is_empty() {
        let bs = BootSet::new();
        assert!(bs.is_empty());
        assert_eq!(bs.len(), 0);
    }
}
