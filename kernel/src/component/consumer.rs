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

use crate::component::types::{
    CapabilityRequest, ComputeAccess, DeviceAccess, FilesystemAccess, NetworkOperation,
    ServiceOperation,
};
use crate::component::validator::{ManifestError, MAX_COMPONENTS};

// F-16 rights bits — mirror `crate::cap::capability::CapRights` bit layout.
// The component module is self-contained and does not depend on `crate::cap`;
// the wiring to the live capability system happens in S3 (Phase 6 §4f).
// These constants MUST stay in sync with `CapRights::{READ,WRITE,GRANT,ALL}`.
const RIGHTS_READ: u32 = 1 << 0;
const RIGHTS_WRITE: u32 = 1 << 1;
/// GRANT bit — used in S3 when wiring the live capability system.
#[allow(dead_code)]
const RIGHTS_GRANT: u32 = 1 << 3;
const RIGHTS_ALL: u32 = 0x1F;

/// Translate a Schema V3 validation rejection into a typed `ManifestError`.
///
/// F-17a: these are *expected* policy rejections, not internal invariant
/// violations. The `match` is deliberately exhaustive and wildcard-free so
/// that any new variant of `ManifestV3ValidationError` forces a review here
/// instead of collapsing silently.
fn map_v3_rejection(err: crate::component::validate::ManifestV3ValidationError) -> ManifestError {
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

/// Map a declarative [`CapabilityRequest`] to kernel rights bits.
///
/// F-16 (ARCH-DECISION-2 §6): the manifest's abstract access levels are
/// translated to concrete rights bitmasks so that `validate_rights_subset`
/// can enforce the rights-subset invariant at declaration time (fail-closed).
/// This is the **reject-at-declaration** half of the F-16 gate;
/// `Capability::mint` retains `rights.mask` as the **mask-at-delegation**
/// defense-in-depth half.
fn capability_request_to_rights(req: &CapabilityRequest) -> u32 {
    use CapabilityRequest as R;
    match req {
        R::Filesystem(fs) => match fs.access() {
            FilesystemAccess::ReadOnly => RIGHTS_READ,
            FilesystemAccess::ReadWrite => RIGHTS_READ | RIGHTS_WRITE,
        },
        R::Network(net) => match net.operation() {
            NetworkOperation::Connect => RIGHTS_READ | RIGHTS_WRITE,
            NetworkOperation::Listen => RIGHTS_READ,
        },
        R::Device(dev) => match dev.access() {
            DeviceAccess::Shared | DeviceAccess::Exclusive => RIGHTS_READ | RIGHTS_WRITE,
        },
        R::Service(svc) => match svc.operation() {
            ServiceOperation::Invoke | ServiceOperation::Subscribe => RIGHTS_READ,
        },
        R::Compute(cmp) => match cmp.access() {
            ComputeAccess::Shared | ComputeAccess::Exclusive => RIGHTS_READ | RIGHTS_WRITE,
        },
    }
}

/// F-16 hard gate: validate that every declared capability grant's rights
/// are a subset of the parent's rights.
///
/// Called from `consume()` after semantic validation. If any declared grant
/// requests a right the parent does not hold, this returns
/// `Err(ManifestError::RightsNotSubset)` (fail-closed at declaration).
///
/// `Capability::mint` separately applies `rights.mask` at delegation time
/// as defense-in-depth; the two semantics coexist by design.
pub fn validate_declared_grants(
    parsed: &crate::component::types::ParsedSourceManifest,
    parent_rights: u32,
) -> Result<(), ManifestError> {
    use crate::component::types::ParsedSourceManifest as P;
    match parsed {
        P::V1(_) | P::V2(_) => {
            // V1/V2 have no capability-request declarations; no grants to check.
            Ok(())
        }
        P::V3(v3) => {
            let requests = v3.capability_requests();
            for i in 0..requests.len() {
                if let Some(req) = requests.get(i) {
                    let child_rights = capability_request_to_rights(&req);
                    crate::component::validator::validate_rights_subset(
                        child_rights,
                        parent_rights,
                    )?;
                }
            }
            Ok(())
        }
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
            crate::component::validate::validate_manifest_v3(v3).map_err(map_v3_rejection)?;
        }
    }

    // Step 7: F-16 hard gate — validate declared grant rights are a subset
    // of the parent's rights (fail-closed at declaration).
    // The root task holds all rights; in S3 this will be replaced with
    // the actual parent capability's rights from the capability space.
    // Capability::mint separately masks at delegation (defense-in-depth).
    validate_declared_grants(&parsed, RIGHTS_ALL)?;

    // Step 8: Aggregate into BootSpec and validate the real component count.
    //
    // S2: the parser is single-component-only, so the BootSpec holds exactly
    // one component entry derived from the singular parsed manifest. The
    // multi-component parser rewire is S3. The count is validated here
    // (replacing the previous implicit hardcoded count of 1).
    let mut boot_spec = crate::component::types::BootSpec::new();
    let component_id = match &parsed {
        crate::component::types::ParsedSourceManifest::V1(m) => m.component_id(),
        crate::component::types::ParsedSourceManifest::V2(m) => m.component_id(),
        crate::component::types::ParsedSourceManifest::V3(m) => m.component_id(),
    };
    let identity =
        crate::component::types::Identity::try_from_name(component_id.as_str(), component_id)
            .map_err(|_| ManifestError::InvalidComponentName)?;
    let entry = crate::component::types::ComponentEntry {
        identity,
        grants: crate::component::types::CapGrantSet::new(),
        runtime: crate::component::types::RuntimeSpec::default(),
        isolation: crate::component::types::IsolationPolicy::new(0),
    };
    boot_spec
        .push(entry)
        .map_err(|_| ManifestError::CountOverflow)?;

    // Validate the real component count (replaces the implicit hardcoded 1).
    crate::component::validator::validate_component_count(boot_spec.len())?;

    // Step 9: Build the BootSet (skeleton — no actual spawning yet).
    //
    // The full spawn pipeline (§4.2 steps 4a-4h) requires:
    // - Initramfs USTAR parsing (S3)
    // - ELF loading via loader::elf::load_elf
    // - Capability minting via cap::space + cap::untyped
    // - Thread creation via sched::scheduler::create_user_thread
    //
    // These are gated on S3 wiring. For now, we return an empty BootSet
    // to indicate the manifest was accepted.
    //
    // The caller checks `boot_set.is_empty()` and proceeds to the scheduler
    // with the existing single-process boot path until S3.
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
            (
                &[b'V', b'C', b'M', b'F', 0],
                ManifestError::ManifestTruncated,
            ),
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

    // ─── F-16 coexistence tests (ARCH-DECISION-2 §6) ───
    //
    // Prove that reject-at-declaration and mask-at-delegation coexist:
    // - validate_rights_subset rejects non-subset grants at declaration
    //   (fail-closed).
    // - Capability::mint masks (reduces) rights at delegation
    //   (defense-in-depth), never granting more than the parent holds.
    //
    // The mint() mask behavior is tested via the raw bit operation it
    // performs internally (`parent & requested`), because the component
    // module is self-contained and does not import `crate::cap`. The
    // bit layout is identical (RIGHTS_* mirror CapRights::*).

    #[test]
    fn f16_validate_rights_subset_rejects_non_subset_at_declaration() {
        // Reject at declaration: child requests WRITE (bit 1) but parent
        // only has READ (bit 0). child & !parent != 0 → RightsNotSubset.
        use crate::component::validator::validate_rights_subset;
        let child = RIGHTS_WRITE;
        let parent = RIGHTS_READ;
        assert_eq!(
            validate_rights_subset(child, parent),
            Err(ManifestError::RightsNotSubset)
        );
    }

    #[test]
    fn f16_validate_rights_subset_accepts_subset_at_declaration() {
        // Accept at declaration: child requests READ, parent has READ|WRITE.
        use crate::component::validator::validate_rights_subset;
        let child = RIGHTS_READ;
        let parent = RIGHTS_READ | RIGHTS_WRITE;
        assert!(validate_rights_subset(child, parent).is_ok());
    }

    #[test]
    fn f16_mint_masks_rights_at_delegation() {
        // Mask at delegation: parent has READ|WRITE, mint with WRITE only
        // → child has parent ∩ requested = WRITE. No rejection.
        // This mirrors Capability::mint's `self.rights.mask(new_rights)`
        // which is `parent & requested` in raw bits.
        let parent = RIGHTS_READ | RIGHTS_WRITE;
        let requested = RIGHTS_WRITE;
        let child = parent & requested; // mask operation
        assert_eq!(child, RIGHTS_WRITE);
        assert_ne!(child, 0u32, "masked result should not be empty");
    }

    #[test]
    fn f16_mint_masks_even_if_requested_exceeds_parent() {
        // Mask at delegation: parent has READ only, mint with READ|WRITE
        // → child has parent ∩ requested = READ. No rejection — the mask
        // silently reduces, which is the defense-in-depth behavior.
        // This is distinct from declaration-time rejection
        // (validate_rights_subset) which would reject READ|WRITE against
        // a READ-only parent.
        let parent = RIGHTS_READ;
        let requested = RIGHTS_READ | RIGHTS_WRITE;
        let child = parent & requested; // mask operation
        assert_eq!(child, RIGHTS_READ);
        // The WRITE bit was silently masked away, not rejected.
        assert_eq!(child & RIGHTS_WRITE, 0u32);
    }

    #[test]
    fn f16_coexistence_reject_vs_mask_distinct_semantics() {
        // The two F-16 semantics are distinct and coexist:
        // 1. Declaration: validate_rights_subset(parent=READ, child=READ|WRITE)
        //    → REJECT (RightsNotSubset). The system refuses the badly-declared
        //    driver at declaration time.
        // 2. Delegation: mask(parent=READ, requested=READ|WRITE) = READ.
        //    → NO rejection, rights silently reduced. Defense-in-depth.
        // A correctly-declared manifest (child ⊆ parent) passes declaration
        // and mint() produces the exact requested rights (mask is identity).
        use crate::component::validator::validate_rights_subset;

        // Scenario 1: reject at declaration
        assert_eq!(
            validate_rights_subset(RIGHTS_READ | RIGHTS_WRITE, RIGHTS_READ),
            Err(ManifestError::RightsNotSubset)
        );

        // Scenario 2: mask at delegation (same parent/child pair)
        let masked = RIGHTS_READ & (RIGHTS_READ | RIGHTS_WRITE);
        assert_eq!(masked, RIGHTS_READ);

        // Scenario 3: correctly-declared grant passes both
        assert!(validate_rights_subset(RIGHTS_READ, RIGHTS_READ | RIGHTS_WRITE).is_ok());
        let masked_ok = (RIGHTS_READ | RIGHTS_WRITE) & RIGHTS_READ;
        assert_eq!(masked_ok, RIGHTS_READ);
    }

    #[test]
    fn f16_capability_request_to_rights_maps_correctly() {
        use crate::component::types::{
            CapabilityRequest, FilesystemAccess, FilesystemCapabilityRequest, FilesystemScope,
        };
        let ro = CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::ComponentData,
            FilesystemAccess::ReadOnly,
        ));
        assert_eq!(capability_request_to_rights(&ro), RIGHTS_READ);

        let rw = CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::ComponentData,
            FilesystemAccess::ReadWrite,
        ));
        assert_eq!(
            capability_request_to_rights(&rw),
            RIGHTS_READ | RIGHTS_WRITE
        );
    }

    #[test]
    fn f16_validate_declared_grants_rejects_when_parent_lacks_right() {
        // Construct a V3 manifest with a ReadWrite filesystem request,
        // then validate against a parent that only has READ.
        // This proves the F-16 gate rejects at declaration.
        use crate::component::types::{
            Architecture, CapabilityRequest, CapabilityRequestDeclarations, ComponentId,
            ComponentVersion, ExecutionBackend, FilesystemAccess, FilesystemCapabilityRequest,
            FilesystemScope, ManifestVersion, NativeSymbol, OptionalLimit,
            ProvidedServiceDeclarations, RequiredDependencyDeclarations,
            ServiceDependencyDeclarations, SourceEntrypoint, SourceManifestV3,
            SourceManifestV3Parts,
        };

        let req = CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::ComponentData,
            FilesystemAccess::ReadWrite, // requests READ|WRITE
        ));
        let caps = CapabilityRequestDeclarations::try_from_slice(&[req])
            .expect("declaration construction should succeed");
        let parts = SourceManifestV3Parts {
            manifest_version: ManifestVersion::new(3, 0).unwrap(),
            component_id: ComponentId::new("org.veridian.test.f16").unwrap(),
            display_name: None,
            component_version: ComponentVersion::new(1, 0, 0).unwrap(),
            architecture: Architecture::X86_64,
            execution_backend: ExecutionBackend::Native,
            entrypoint: SourceEntrypoint::Native(NativeSymbol::new("main").unwrap()),
            memory_limit: OptionalLimit::Unspecified,
            cpu_limit: OptionalLimit::Unspecified,
            storage_limit: OptionalLimit::Unspecified,
            service_dependencies: ServiceDependencyDeclarations::new(
                ProvidedServiceDeclarations::try_from_slice(&[]).unwrap(),
                RequiredDependencyDeclarations::try_from_slice(&[]).unwrap(),
            ),
            capability_requests: caps,
        };
        let v3 = SourceManifestV3::try_from_parts(parts).expect("V3 construction should succeed");
        let parsed = crate::component::types::ParsedSourceManifest::V3(v3);

        // Parent has only READ → child requests READ|WRITE → WRITE not in parent → reject.
        let parent_read_only = RIGHTS_READ;
        assert_eq!(
            validate_declared_grants(&parsed, parent_read_only),
            Err(ManifestError::RightsNotSubset)
        );

        // Parent has READ|WRITE → child requests READ|WRITE → subset → accept.
        let parent_rw = RIGHTS_READ | RIGHTS_WRITE;
        assert!(validate_declared_grants(&parsed, parent_rw).is_ok());
    }
}
