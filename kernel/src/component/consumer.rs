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
//! ### No-state-on-error proof
//!
//! `consume()` is a **pure function** over its input `EmbeddedManifest`. It:
//! - Holds no mutable global state (no `static`, no `AtomicUsize`, no global
//!   `THREADS` array mutation).
//! - Does not call `cap::space::create_process_root_cspace`,
//!   `cap::untyped::retype`, `loader::elf::load_elf`, or
//!   `sched::scheduler::create_user_thread` — these are Phase 6 spawn-pipeline
//!   calls that **would** install state.
//! - Returns `Err` **before** any spawn-pipeline step is reached. Every `?`
//!   operator is an early return; the `Ok(BootSet::new())` at the end is the
//!   only success path, and it installs nothing (empty BootSet).
//!
//! Therefore: when `consume()` returns `Err`, **zero** capabilities are minted,
//! **zero** threads are created, **zero** VSpaces are allocated, and **zero**
//! ELF segments are mapped. The kernel state is identical to before the call.
//!
//! ## Deferral boundary (skeleton vs. Phase 6)
//!
//! This skeleton implements DESIGN.md §4.2 **steps 1–3** (locate → parse →
//! verify structure) and **step 4c** (validate policy invariants via
//! `validate_manifest_v2`/`validate_manifest_v3`). The full spawn pipeline
//! (**steps 4a–4h**: initramfs USTAR resolution, ELF loading, capability
//! minting, thread creation) is **deferred to Phase 6** (initramfs support).
//!
//! This deferral is consistent with DESIGN.md §4.3: "the manifest is an
//! embedded blob… available before initramfs parsing" and §4.4: "the
//! consumer calls into the existing loader::elf::load_elf,
//! cap::space::create_process_root_cspace…" — these subsystems require
//! initramfs infrastructure that is Phase 6 territory.
//!
//! ## Constraints
//!
//! - `#![no_std]` without `alloc` (inherited from kernel crate).
//! - `#![forbid(unsafe_code)]`.
//! - All collections are fixed-size arrays / `heapless`.
//! - No `Vec`, no `Box`, no heap growth.

#![forbid(unsafe_code)]

use crate::component::validator::{ManifestError, MAX_COMPONENTS};

/// Translate a Schema V3 validation rejection into a typed `ManifestError`.
///
/// F-17a: these are *expected* policy rejections, not internal invariant
/// violations. The `match` is deliberately exhaustive and wildcard-free so
/// that any new variant of `ManifestV3ValidationError` forces a review here
/// instead of collapsing silently.
fn map_v3_rejection(
    err: crate::component::validate::ManifestV3ValidationError,
) -> ManifestError {
    use crate::component::validate::ManifestV3ValidationError as E;
    match err {
        E::ServiceDependencies(_) => ManifestError::ServiceDependencyRejected,
        E::CapabilityRequests(_) => ManifestError::CapabilityRequestRejected,
    }
}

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
                .map_err(|_| ManifestError::ServiceDependencyRejected)?;
        }
        crate::component::types::ParsedSourceManifest::V3(v3) => {
            crate::component::validate::validate_manifest_v3(v3)
                .map_err(map_v3_rejection)?;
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

    // ─── Fail-closed negative tests (CLARIFICATION 3) ───

    #[test]
    fn consume_no_manifest_returns_err_and_installs_no_state() {
        // CLARIFICATION 3: Prove that consume() with no manifest present
        // returns Err and installs NO state (no partial spawn, no caps minted).
        //
        // consume() is a pure function: it holds no mutable global state and
        // does not call any cap/loader/sched APIs. The only way state could
        // be installed is via the spawn pipeline (Phase 6), which is not
        // reached on any Err path. This test verifies the no-manifest path
        // specifically.
        let result = consume(EmbeddedManifest::new(&[]));
        assert_eq!(result, Err(ManifestError::ManifestMissing));

        // The Err variant contains no BootSet — no components were spawned.
        // There is no partial state to inspect because consume() does not
        // mutate any global. The caller receives Err and halts BSP-only.
        match result {
            Err(ManifestError::ManifestMissing) => { /* correct */ }
            _ => panic!("expected ManifestMissing, got {:?}", result),
        }
    }

    #[test]
    fn consume_bad_magic_returns_err_before_any_parse() {
        // The magic check (step 2) fires before parse (step 4), so the
        // parser is never invoked on bad-magic input. No state installed.
        let result = consume(EmbeddedManifest::new(b"XXXX"));
        assert_eq!(result, Err(ManifestError::BadMagic));
    }

    #[test]
    fn consume_truncated_returns_err_before_validate() {
        // The truncation check (step 3) fires before validate (step 6),
        // so no semantic validation runs on truncated input.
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
    fn consume_all_err_paths_return_typed_manifest_error() {
        // Every Err path returns a typed ManifestError with a reason() string.
        // No rejection is silently swallowed (DESIGN.md §5.3).
        let cases: [(&[u8], ManifestError); 3] = [
            (&[], ManifestError::ManifestMissing),
            (b"XXXX", ManifestError::BadMagic),
            (&[b'V', b'C', b'M', b'F', 0], ManifestError::ManifestTruncated),
        ];
        for (input, expected) in cases.iter() {
            let result = consume(EmbeddedManifest::new(input));
            assert_eq!(
                result,
                Err(*expected),
                "input {:?} should yield {:?}, got {:?}",
                input,
                expected,
                result
            );
            // Verify reason() is non-empty for every rejection.
            if let Err(e) = result {
                let r = e.reason();
                assert!(
                    r.starts_with("cm-") && r.len() > 3,
                    "reason() too short: {}",
                    r
                );
            }
        }
    }
}
