//! Canonical model, binary encoding, and fingerprint for component manifests.
//!
//! This crate provides three surfaces:
//!
//! - **CM-3A — canonical semantic model.** [`CanonicalManifest`] is the
//!   presentation-free semantic model produced by [`canonicalize`] from a valid
//!   `SourceManifest`. **CM-3A defines canonical semantics, not canonical
//!   bytes.** Canonical equality is semantic equality within Manifest Schema V1.
//! - **CM-3B — Canonical Binary Frame V1 encoding.** [`encode_v1_into`] turns a
//!   [`CanonicalManifest`] into a deterministic, injective, self-delimiting,
//!   platform-independent byte frame. [`encoded_len_v1`] computes the exact
//!   frame length and the [`CANONICAL_BINARY_V1_MAGIC`],
//!   [`CANONICAL_BINARY_V1_MAJOR`], [`CANONICAL_BINARY_V1_MINOR`], and
//!   [`MAX_CANONICAL_BINARY_V1_LEN`] constants describe the format.
//!   **CM-3B defines canonical bytes, not canonical hashing.**
//! - **CM-3C — Canonical Manifest Fingerprint V1.** [`fingerprint_v1`] computes
//!   the 32-byte SHA-256 digest of [`COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN`]
//!   followed by the Canonical Binary Frame V1, wrapped in the typed
//!   [`CanonicalManifestFingerprintV1`]. The fingerprint identifies canonical
//!   content; it is not a signature and does not establish authenticity, trust,
//!   policy approval, or authorization.
//!
//! # CM-4C V2 surface
//!
//! [`canonicalize_v2`] accepts only `ValidatedManifestV2` and produces the
//! private-field [`CanonicalManifestV2`] model. `encode_v2_into` and
//! `fingerprint_v2` are independently versioned V2 surfaces; CM-3B/CM-3C V1
//! remains frozen.
//!
//! # CM-3A surface
//!
//! - [`CanonicalManifest`] — the presentation-free semantic model.
//! - [`CanonicalResourceLimits`] — explicit presence/absence of resource ceilings.
//! - [`CanonicalEntrypoint`] — typed union of native symbol or Linux guest path.
//! - [`canonicalize`] — the sole public entry point to the semantic model;
//!   infallible, total, deterministic, stateless, allocation-free, panic-free.
//!
//! ## What is discarded
//!
//! All source-presentation state is dropped: comments, blank lines, LF vs CRLF,
//! indentation, root field order, trailing newline, source locations, offsets,
//! original TOML text, and `ParseError` state.
//!
//! ## What is preserved
//!
//! Exactly the semantic content: manifest schema version, component ID,
//! component version (including prerelease), display name presence/value,
//! architecture, execution backend, each resource limit (unspecified vs exact),
//! and the entrypoint variant + target.
//!
//! # Logical field order
//!
//! The CM-3A logical field order is also the CM-3B encoding order:
//!
//! 1. manifest version
//! 2. component ID
//! 3. component version
//! 4. display name presence + value
//! 5. architecture
//! 6. execution backend
//! 7. memory limit presence + value
//! 8. CPU limit presence + value
//! 9. storage limit presence + value
//! 10. entrypoint variant + target
//!
//! # CM-3B surface
//!
//! The Canonical Binary Frame V1 layout (header magic `VCMF`, explicit
//! little-endian integers, length-prefixed strings, presence-tagged optionals,
//! stable discriminant tags, maximum 506 bytes) is documented in
//! `docs/CANONICAL_BINARY_V1.md`.
//!
//! # CM-3C surface
//!
//! ```text
//! Canonical Manifest Fingerprint V1 =
//! SHA-256(
//!     b"veridian.component-manifest.fingerprint.v1\0"
//!     || Canonical Binary Frame V1
//! )
//! ```
//!
//! - [`fingerprint_v1`] — infallible, deterministic, allocation-free digest.
//! - [`CanonicalManifestFingerprintV1`] — typed 32-byte fingerprint with
//!   [`CanonicalManifestFingerprintV1::from_bytes`],
//!   [`CanonicalManifestFingerprintV1::as_bytes`], and
//!   [`CanonicalManifestFingerprintV1::into_bytes`].
//! - [`COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN`] — the 43-byte domain separator.
//! - [`COMPONENT_MANIFEST_FINGERPRINT_V1_LEN`] — 32.
//!
//! The fingerprint is a content identifier only. No signature, MAC, key,
//! certificate, authorization, or decoder API is provided. See
//! `docs/CANONICAL_FINGERPRINT_V1.md`.
//!
//! # Dependency boundary
//!
//! Production dependencies: `component-manifest-types`, local semantic
//! validation, and `sha2` (no default features, `no_std`). No `std`, `alloc`,
//! or `unsafe`.

// ported: no_std inherited from kernel crate
#![forbid(unsafe_code)]
#![deny(missing_docs)]

use crate::component::types::{
    Architecture, ByteCount, ComponentId, ComponentVersion, DisplayName, ExecutionBackend,
    LinuxGuestExecutable, ManifestVersion, MilliCores, NativeSymbol, OptionalLimit,
    SourceEntrypoint, SourceManifest,
};

/// Typed union of canonical entrypoint targets.
///
/// A `CanonicalEntrypoint` is always structurally compatible with its
/// [`ExecutionBackend`]: `Native` pairs with `ExecutionBackend::Native`,
/// `LinuxGuest` pairs with `ExecutionBackend::LinuxGuest`.
///
/// Empty or invalid targets cannot be represented because the underlying
/// [`NativeSymbol`] and [`LinuxGuestExecutable`] types enforce non-empty,
/// bounded, validated content at construction time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanonicalEntrypoint {
    /// Native binary entry symbol (validated, non-empty, ≤ 64 bytes).
    Native(NativeSymbol),
    /// Linux guest executable path (validated, non-empty, ≤ 192 bytes).
    LinuxGuest(LinuxGuestExecutable),
}

/// Explicit presence/absence of each resource ceiling.
///
/// `Unspecified` is semantically distinct from any numeric value: it means
/// "no ceiling declared". It is never silently converted to zero, maximum,
/// or any host-dependent default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanonicalResourceLimits {
    memory: OptionalLimit<ByteCount>,
    cpu: OptionalLimit<MilliCores>,
    storage: OptionalLimit<ByteCount>,
}

impl CanonicalResourceLimits {
    /// Memory ceiling: `Unspecified` or exact byte count.
    pub const fn memory(&self) -> OptionalLimit<ByteCount> {
        self.memory
    }

    /// CPU ceiling: `Unspecified` or exact millicores.
    pub const fn cpu(&self) -> OptionalLimit<MilliCores> {
        self.cpu
    }

    /// Storage ceiling: `Unspecified` or exact byte count.
    pub const fn storage(&self) -> OptionalLimit<ByteCount> {
        self.storage
    }
}

/// Presentation-free canonical semantic model of a component manifest.
///
/// A `CanonicalManifest` can only be produced by [`canonicalize`] from a valid
/// [`SourceManifest`]. There are no public constructors, public fields, setters,
/// or mutation paths. The source/canonical boundary is structurally enforced.
///
/// No source formatting state is retained: no comments, whitespace, line
/// endings, field order, source locations, or original TOML text.
///
/// # Invariants
///
/// 1. Always derived from a valid `SourceManifest`.
/// 2. No source formatting state is preserved.
/// 3. Display absent ≠ display present.
/// 4. Resource unspecified ≠ exact.
/// 5. Exact resource values are never zero (enforced by source types).
/// 6. Backend is always compatible with entrypoint variant.
/// 7. Native target is always `NativeSymbol`.
/// 8. Linux target is always `LinuxGuestExecutable`.
/// 9. Schema version is exactly 1.0 in the current domain.
/// 10. Two semantically equal source manifests produce equal canonical manifests.
/// 11. A semantic difference produces unequal canonical manifests.
/// 12. Canonicalization is deterministic (same input → same output).
/// 13. Cloning preserves equality.
/// 14. No public mutation path exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalManifest {
    manifest_version: ManifestVersion,
    component_id: ComponentId,
    component_version: ComponentVersion,
    display_name: Option<DisplayName>,
    architecture: Architecture,
    execution_backend: ExecutionBackend,
    resource_limits: CanonicalResourceLimits,
    entrypoint: CanonicalEntrypoint,
}

impl CanonicalManifest {
    /// Schema version (always 1.0 in the current domain).
    pub const fn manifest_version(&self) -> ManifestVersion {
        self.manifest_version
    }

    /// Component identity.
    pub const fn component_id(&self) -> ComponentId {
        self.component_id
    }

    /// Component release version (including prerelease, if present).
    pub const fn component_version(&self) -> ComponentVersion {
        self.component_version
    }

    /// Display name: `None` if absent, `Some` if present. Absence is never
    /// replaced by a default.
    pub const fn display_name(&self) -> Option<DisplayName> {
        self.display_name
    }

    /// Declared target architecture.
    pub const fn architecture(&self) -> Architecture {
        self.architecture
    }

    /// Declared execution backend.
    pub const fn execution_backend(&self) -> ExecutionBackend {
        self.execution_backend
    }

    /// Resource ceilings (each independently unspecified or exact).
    pub const fn resource_limits(&self) -> CanonicalResourceLimits {
        self.resource_limits
    }

    /// Typed entrypoint target, structurally paired with the backend.
    pub const fn entrypoint(&self) -> CanonicalEntrypoint {
        self.entrypoint
    }
}

/// Canonicalize a valid [`SourceManifest`] into a [`CanonicalManifest`].
///
/// This is the **sole public entry point** for producing a canonical manifest.
///
/// # Properties
///
/// - **Infallible**: `SourceManifest` already represents a valid CM-2 domain state.
/// - **Deterministic**: same input always yields the same output.
/// - **Total**: defined for every valid `SourceManifest`.
/// - **Stateless**: no I/O, no global state, no randomness.
/// - **Allocation-free**: all fields are `Copy`; no heap use.
/// - **Panic-free**: no `unwrap`, `expect`, index, or overflow paths.
/// - **O(1)**: fixed number of fields; no loops over input size.
///
/// # Field mapping
///
/// | Source              | Canonical           | Rule                               |
/// |---------------------|---------------------|------------------------------------|
/// | manifest version    | manifest version    | copy exactly                       |
/// | component ID        | component ID        | preserve validated value           |
/// | component version   | component version   | preserve components and prerelease |
/// | display absent      | display absent      | do not insert default              |
/// | display present     | display present     | preserve UTF-8 bytes               |
/// | architecture        | architecture        | preserve variant                   |
/// | execution backend   | execution backend   | preserve variant                   |
/// | memory unspecified  | memory unspecified  | do not convert                     |
/// | memory exact        | memory exact        | preserve value                     |
/// | CPU unspecified     | CPU unspecified     | do not convert                     |
/// | CPU exact           | CPU exact           | preserve value                     |
/// | storage unspecified | storage unspecified | do not convert                     |
/// | storage exact       | storage exact       | preserve value                     |
/// | native entrypoint   | canonical native    | preserve symbol                    |
/// | Linux entrypoint    | canonical Linux     | preserve path                      |
///
/// No normalization, reformatting, default injection, or policy filtering
/// is performed. CM-3A maps meaning; it does not reinterpret it.
pub fn canonicalize(source: &SourceManifest) -> CanonicalManifest {
    let entrypoint = match source.entrypoint() {
        SourceEntrypoint::Native(sym) => CanonicalEntrypoint::Native(sym),
        SourceEntrypoint::Linux(path) => CanonicalEntrypoint::LinuxGuest(path),
    };
    CanonicalManifest {
        manifest_version: source.manifest_version(),
        component_id: source.component_id(),
        component_version: source.component_version(),
        display_name: source.display_name(),
        architecture: source.architecture(),
        execution_backend: source.execution_backend(),
        resource_limits: CanonicalResourceLimits {
            memory: source.memory_limit(),
            cpu: source.cpu_limit(),
            storage: source.storage_limit(),
        },
        entrypoint,
    }
}

mod binary;
pub use binary::{
    encode_v1_into, encoded_len_v1, EncodeError, CANONICAL_BINARY_V1_MAGIC,
    CANONICAL_BINARY_V1_MAJOR, CANONICAL_BINARY_V1_MINOR, MAX_CANONICAL_BINARY_V1_LEN,
};

mod v2;
pub use v2::{
    canonicalize_v2, CanonicalManifestV2, CanonicalResourceLimitsV2, CanonicalServiceDependencies,
};

mod v2_writer;

mod binary_v2;
pub use binary_v2::{
    encode_v2_into, encoded_len_v2, CANONICAL_BINARY_V2_MAGIC, CANONICAL_BINARY_V2_MAJOR,
    CANONICAL_BINARY_V2_MINOR, MAX_CANONICAL_BINARY_V2_LEN,
};

mod fingerprint_v2;
pub use fingerprint_v2::{
    fingerprint_v2, CanonicalManifestFingerprintV2, COMPONENT_MANIFEST_FINGERPRINT_V2_DOMAIN,
    COMPONENT_MANIFEST_FINGERPRINT_V2_LEN,
};

mod v3;
pub use v3::{canonicalize_v3, CanonicalCapabilityRequests, CanonicalManifestV3};

mod v3_writer;

mod binary_v3;
pub use binary_v3::{
    encode_v3_into, encoded_len_v3, CANONICAL_BINARY_V3_MAGIC, CANONICAL_BINARY_V3_MAJOR,
    CANONICAL_BINARY_V3_MINOR, MAX_CANONICAL_BINARY_V3_LEN,
};

mod fingerprint_v3;
pub use fingerprint_v3::{
    fingerprint_v3, CanonicalManifestFingerprintV3, COMPONENT_MANIFEST_FINGERPRINT_V3_DOMAIN,
    COMPONENT_MANIFEST_FINGERPRINT_V3_LEN,
};

mod fingerprint;
pub use fingerprint::{
    fingerprint_v1, CanonicalManifestFingerprintV1, COMPONENT_MANIFEST_FINGERPRINT_V1_DOMAIN,
    COMPONENT_MANIFEST_FINGERPRINT_V1_LEN,
};

#[cfg(test)]
mod tests;
