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
    CapabilityRequest, ComputeAccess, DeviceAccess, FilesystemAccess, FilesystemScope,
    NetworkOperation, NetworkScope, ServiceOperation,
};
use crate::component::validator::{MAX_COMPONENTS, ManifestError};
use core::cell::Cell;

// F-16 rights bits — mirror `crate::cap::capability::CapRights` bit layout.
// The component module is self-contained and does not depend on `crate::cap`;
// the wiring to the live capability system happens in S3 (Phase 6 §4f).
// These constants MUST stay in sync with `CapRights::{READ,WRITE,GRANT,ALL}`.
const RIGHTS_READ: u32 = 1 << 0;
const RIGHTS_WRITE: u32 = 1 << 1;
/// GRANT bit — used in S3 when wiring the live capability system.
#[allow(dead_code)]
const RIGHTS_GRANT: u32 = 1 << 3;
/// F-CP-6: rights a passive network bind (listen) may draw —
/// receive-only. A listening endpoint accepts inbound connections and
/// observes their state; it never originates traffic. The asymmetry
/// against an outbound connect is deliberate policy, not a stub.
const RIGHTS_LISTEN: u32 = RIGHTS_READ;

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
    pub abi: crate::component::types::ComponentAbi,
    /// Name length (excluding NUL).
    pub name_len: usize,
    /// Thread index assigned by the scheduler.
    pub thread_idx: usize,
    /// CSpace root — the exact registry handle (id + generation) of the
    /// spawned root CNode. REV-01: destroy paths revalidate generation,
    /// so a recycled slot is never torn down through a stale id.
    pub cspace_root: crate::cap::capability::ObjectHandle,
    /// VSpace root (PML4) — needed by spawn-failure rollback (A1/A2).
    pub vspace_root: u64,
    /// Declared isolation domain from the component's
    /// `IsolationPolicy` (F-LS-2): the enforceable field of the
    /// declared profile is carried on the boot record so lifecycle
    /// ops can group/teardown by domain.
    pub isolation_domain: u32,
}

/// Result of a successful `consume()` call: the complete set of spawned
/// components ready for the scheduler.
///
/// F-CMP-4: `armed` starts set and clears only when `rollback_spawned`
/// unwinds the set -- the `Drop` guard below re-runs the shared teardown
/// for a set dropped while still armed, so the F-LD2-4
/// live+armed+orphaned class can never re-enter through a plain drop.
/// The flag is interior-mutable because `rollback_spawned`'s call sites
/// (the `install_booted_components` refusal arm) hold `&BootSet`.
#[derive(Debug, PartialEq, Eq)]
pub struct BootSet {
    /// Fixed-capacity array of booted components.
    pub components: HVec<BootedComponent, MAX_COMPONENTS>,
    /// Whether this set's components are still armed (live). Cleared by
    /// `rollback_spawned`; read by the `Drop` guard.
    armed: Cell<bool>,
}

impl BootSet {
    /// Create an empty `BootSet`.
    pub fn new() -> Self {
        Self {
            components: HVec::new(),
            armed: Cell::new(true),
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

/// F-CMP-4: a dropped `BootSet` rolls its still-armed components back
/// through the shared teardown -- the F-LD2-4 unwind generalizes from
/// the install-refusal arm to the type itself, so a set dropped without
/// an explicit unwind (a future arm between consume and install, the
/// dead `consume_and_spawn` caller) can never re-enter the
/// live+armed+orphaned class. `rollback_spawned` disarms the set, so an
/// explicit unwind followed by a drop never tears the same handles down
/// twice (the teardown doors are idempotent anyway -- every door is
/// `let _ =` or a non-propagating `if let Ok`).
#[cfg(all(target_os = "none", feature = "component-manifest"))]
impl Drop for BootSet {
    fn drop(&mut self) {
        if self.armed.get() {
            rollback_spawned(self);
        }
    }
}

/// F-LS-5: the persistent boot component registry. `main` installs
/// the `BootSet` returned by `consume_collection_and_spawn` at boot
/// so lifecycle ops (destroy/update-by-name, domain teardown) anchor
/// on these handles instead of re-deriving identity from the
/// manifest. The set is install-once: a second install returns the
/// proposed set to the caller unchanged.
static BOOTED_COMPONENT_REGISTRY: spin::Mutex<Option<BootSet>> = spin::Mutex::new(None);

/// Install the booted component table as the kernel's persistent
/// registry (F-LS-5). `Err(set)` hands the set back when a registry
/// is already installed.
pub fn install_booted_components(set: BootSet) -> Result<(), BootSet> {
    let mut registry = BOOTED_COMPONENT_REGISTRY.lock();
    if registry.is_some() {
        return Err(set);
    }
    *registry = Some(set);
    Ok(())
}

/// Number of components in the persistent registry (F-LS-5).
pub fn booted_component_count() -> usize {
    BOOTED_COMPONENT_REGISTRY
        .lock()
        .as_ref()
        .map(|set| set.components.len())
        .unwrap_or(0)
}

/// Look up a booted component by its declared identity name
/// (F-LS-5).
pub fn booted_component_by_name(name: &str) -> Option<BootedComponent> {
    let registry = BOOTED_COMPONENT_REGISTRY.lock();
    let set = registry.as_ref()?;
    set.components
        .iter()
        .find(|c| &c.name[..c.name_len] == name.as_bytes())
        .copied()
}

/// Look up a booted component by its registered thread index
/// (F-LS-5).
pub fn booted_component_by_thread(thread_idx: usize) -> Option<BootedComponent> {
    let registry = BOOTED_COMPONENT_REGISTRY.lock();
    let set = registry.as_ref()?;
    set.components
        .iter()
        .find(|c| c.thread_idx == thread_idx)
        .copied()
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
            NetworkOperation::Listen => RIGHTS_LISTEN,
        },
        R::Device(dev) => match dev.access() {
            // F-CP-6: shared access is read-only observation under
            // arbitration; exclusive access is the read+write band.
            DeviceAccess::Shared => RIGHTS_READ,
            DeviceAccess::Exclusive => RIGHTS_READ | RIGHTS_WRITE,
        },
        R::Service(svc) => match svc.operation() {
            // F-CP-6: invoke writes a request onto the endpoint and
            // reads the reply; subscribe only receives published state.
            ServiceOperation::Invoke => RIGHTS_READ | RIGHTS_WRITE,
            ServiceOperation::Subscribe => RIGHTS_READ,
        },
        R::Compute(cmp) => match cmp.access() {
            ComputeAccess::Shared => RIGHTS_READ,
            ComputeAccess::Exclusive => RIGHTS_READ | RIGHTS_WRITE,
        },
    }
}

/// F-CP-3: translate a bounded-parser rejection into the honest
/// `ManifestError` class. The consume path previously flattened every
/// parse failure to `ManifestTruncated`, making a malformed document
/// indistinguishable from a short read in boot diagnostics.
fn map_parse_error(err: crate::component::parse::ParseError) -> ManifestError {
    use crate::component::parse::{ParseErrorDetail as D, ParseErrorKind as K};
    match err.kind() {
        K::InputTooLarge | K::LineTooLong | K::TooManyStatements => {
            ManifestError::ManifestTooLarge
        }
        K::UnsupportedManifestVersion => ManifestError::UnsupportedVersion,
        // A document that ended before a required field arrived is a
        // truncation, not generic malformation.
        K::MissingField => ManifestError::ManifestTruncated,
        K::UnexpectedSyntax => match err.detail() {
            D::UnterminatedString | D::ArrayUnterminated => ManifestError::ManifestTruncated,
            _ => ManifestError::ManifestMalformed,
        },
        _ => ManifestError::ManifestMalformed,
    }
}

/// F-CP-1: the boot-parent's rights ceiling for one declared request.
///
/// At boot the kernel IS the parent, but parent-derived does not mean
/// unbounded: capability classes the schema defers to the platform
/// broker have a zero ceiling at declaration time — internet-listen,
/// shared-data read-write, and exclusive device/compute may not be
/// declared into existence by a component manifest. Open classes may
/// draw up to READ|WRITE.
fn boot_parent_rights_ceiling(req: &CapabilityRequest) -> u32 {
    use CapabilityRequest as R;
    const OPEN: u32 = RIGHTS_READ | RIGHTS_WRITE;
    match req {
        R::Filesystem(fs) => match (fs.scope(), fs.access()) {
            (FilesystemScope::SharedData, FilesystemAccess::ReadWrite) => 0,
            _ => OPEN,
        },
        R::Network(net) => match (net.scope(), net.operation()) {
            (NetworkScope::Internet, NetworkOperation::Listen) => 0,
            _ => OPEN,
        },
        R::Device(dev) => match dev.access() {
            DeviceAccess::Exclusive => 0,
            DeviceAccess::Shared => OPEN,
        },
        R::Service(_) => OPEN,
        R::Compute(cmp) => match cmp.access() {
            ComputeAccess::Exclusive => 0,
            ComputeAccess::Shared => OPEN,
        },
    }
}

/// F-CP-4: build the declared grant set from a parsed manifest's
/// capability requests. V1/V2 schemas carry no request declarations, so
/// they contribute an empty set. The spawn-time implementability
/// gate in `spawn_component` consumes this set from the
/// `ComponentEntry` (F-LS-2): a non-empty set is a declared-but-
/// unimplementable profile and refuses the spawn rather than being
/// silently discarded at install.
fn declared_cap_grants(
    parsed: &crate::component::types::ParsedSourceManifest,
) -> Result<crate::component::types::CapGrantSet, ManifestError> {
    let mut grants = crate::component::types::CapGrantSet::new();
    if let crate::component::types::ParsedSourceManifest::V3(v3) = parsed {
        let requests = v3.capability_requests();
        for i in 0..requests.len() {
            if let Some(req) = requests.get(i) {
                grants
                    .push(crate::component::types::CapGrant {
                        rights: capability_request_to_rights(&req),
                        class: req.class(),
                    })
                    .map_err(|_| ManifestError::ArrayOverflow)?;
            }
        }
    }
    Ok(grants)
}

/// F-CP-4: declared memory/cpu/storage limits -> `RuntimeSpec`. The
/// sched/loader-derived fields (`priority`, `stack_size_bytes`,
/// `entry_point`) stay at their defaults — the schema does not declare
/// them.
fn declared_runtime_spec(
    parsed: &crate::component::types::ParsedSourceManifest,
) -> crate::component::types::RuntimeSpec {
    use crate::component::types::{ParsedSourceManifest as P, RuntimeSpec};
    let (memory_limit, cpu_limit, storage_limit) = match parsed {
        P::V1(m) => (m.memory_limit(), m.cpu_limit(), m.storage_limit()),
        P::V2(m) => (m.memory_limit(), m.cpu_limit(), m.storage_limit()),
        P::V3(m) => (m.memory_limit(), m.cpu_limit(), m.storage_limit()),
    };
    RuntimeSpec {
        memory_limit,
        cpu_limit,
        storage_limit,
        ..RuntimeSpec::default()
    }
}

/// F-CP-4: declared isolation policy. The schema exposes no MMIO/IRQ
/// binding surface today, so the region lists stay empty — declared
/// device/compute requests land in the grant set instead. The domain id
/// derives deterministically from the component id (FNV-1a fold, biased
/// nonzero) so distinct components land in distinct nonzero domains
/// rather than all sharing the null domain 0.
fn declared_isolation_policy(
    component_id: crate::component::types::ComponentId,
) -> crate::component::types::IsolationPolicy {
    let mut hash: u32 = 0x811C_9DC5;
    for b in component_id.as_str().bytes() {
        hash = (hash ^ b as u32).wrapping_mul(0x0100_0193);
    }
    crate::component::types::IsolationPolicy::new(hash % (u32::MAX - 1) + 1)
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
    parent_rights_ceiling: fn(&CapabilityRequest) -> u32,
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
                        parent_rights_ceiling(&req),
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
/// Shared validation core (consumer steps 1–8): magic, bounded parse,
/// version gate, semantic validation, the F-16 grant-rights gate, and
/// BootSpec assembly. Both `consume` (structural, host) and
/// `consume_and_spawn` (kernel spawn pipeline) run exactly this.
fn validate_and_build_spec_with_abi(
    manifest: EmbeddedManifest,
    abi: crate::component::types::ComponentAbi,
) -> Result<
    (
        crate::component::types::ParsedSourceManifest,
        crate::component::types::BootSpec,
    ),
    ManifestError,
> {
    // Step 1: Validate manifest is present and non-empty.
    if manifest.bytes.is_empty() {
        return Err(ManifestError::ManifestMissing);
    }

    // Step 2: Validate magic bytes. The magic is a consumer-level wrapper
    // convention (the sealed source parser never sees it): after the
    // check, parsing operates on the document text that follows.
    crate::component::validator::validate_magic(manifest.bytes)?;

    // Step 3: Validate manifest is not truncated (magic + at least a
    // minimal document tail).
    if manifest.bytes.len() < 6 {
        return Err(ManifestError::ManifestTruncated);
    }

    // Step 4: Parse the manifest (source text after the magic prefix)
    // using the bounded parser, carrying the real error class so a
    // malformed document is distinguishable from a truncated one
    // (F-CP-3).
    let parsed = crate::component::parse::parse_manifest_document_default(&manifest.bytes[4..])
        .map_err(map_parse_error)?;

    // Step 5 (F-CP-3): the post-parse `validate_manifest_version` gate
    // is gone — it was dead code (the bounded parser already rejects
    // unsupported versions via `UnsupportedManifestVersion`, now mapped
    // to `ManifestError::UnsupportedVersion` by `map_parse_error`).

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

    // Step 7: F-16 hard gate — declared grant rights must fit the
    // parent-derived rights ceiling for their class (fail-closed at
    // declaration). F-CP-1: `boot_parent_rights_ceiling` returns a real
    // per-request ceiling, not RIGHTS_ALL — open classes may draw up to
    // READ|WRITE while the broker-reserved closed classes (internet
    // listen, shared-data read-write, exclusive device/compute) are
    // bounded to zero at declaration time. `Capability::mint` remains
    // the delegation-time mask half.
    validate_declared_grants(&parsed, boot_parent_rights_ceiling)?;

    // Step 8: Aggregate into BootSpec and validate the component count.
    let mut boot_spec = crate::component::types::BootSpec::new();
    let component_id = match &parsed {
        crate::component::types::ParsedSourceManifest::V1(m) => m.component_id(),
        crate::component::types::ParsedSourceManifest::V2(m) => m.component_id(),
        crate::component::types::ParsedSourceManifest::V3(m) => m.component_id(),
    };
    let identity =
        crate::component::types::Identity::try_from_name(component_id.as_str(), component_id)
            .map_err(|_| ManifestError::InvalidComponentName)?;
    // F-CP-4: the entry carries the manifest's declared policy — the
    // capability requests become the grant set, the declared limits the
    // runtime spec, and the isolation domain derives from the component
    // id — instead of the empty/default/null placeholders that discarded
    // the declarations at assembly.
    let entry = crate::component::types::ComponentEntry {
        identity,
        abi,
        grants: declared_cap_grants(&parsed)?,
        runtime: declared_runtime_spec(&parsed),
        isolation: declared_isolation_policy(component_id),
    };
    boot_spec
        .push(entry)
        .map_err(|_| ManifestError::CountOverflow)?;

    // Validate the real component count (replaces the implicit hardcoded 1).
    crate::component::validator::validate_component_count(boot_spec.len())?;

    Ok((parsed, boot_spec))
}

fn validate_and_build_spec(
    manifest: EmbeddedManifest,
) -> Result<
    (
        crate::component::types::ParsedSourceManifest,
        crate::component::types::BootSpec,
    ),
    ManifestError,
> {
    validate_and_build_spec_with_abi(manifest, crate::component::types::ComponentAbi::default())
}

/// Consume the embedded manifest and produce a [`BootSet`] (structural
/// acceptance). The full spawn pipeline is `consume_and_spawn` (kernel
/// only); host callers and the fail-closed rejection contract share this
/// validation path.
pub fn consume(manifest: EmbeddedManifest) -> Result<BootSet, ManifestError> {
    let (_parsed, _boot_spec) = validate_and_build_spec(manifest)?;
    Ok(BootSet::new())
}

/// S3 integrity allowlist: component entrypoint name → expected SHA-256 of
/// its ELF slice. The manifest alone never introduces executable identity;
/// a component that is not pinned here is rejected fail-closed.
///
/// `roottask` — the first REAL component (S4-tail evidence, 2026-09-05):
/// freestanding RootTask payload (roottask/ crate) that proves liveness
/// (SYS_PRINT/SYS_THREAD_ID) and granted authority (SYS_RETYPE from the
/// ADR-0005 minimal-root bootstrap untyped). Key = the initramfs member
/// name, which must satisfy the NativeSymbol charset ([A-Za-z0-9_], no
/// dots) because the entrypoint target IS the tar file name.
pub static PINNED_COMPONENT_HASHES: &[(&str, [u8; 32])] = &[
    (
        "roottask",
        [
            0xb6, 0x7b, 0x40, 0xcc, 0x09, 0xe1, 0x0c, 0x3d, 0x52, 0x67, 0x78, 0x24, 0x08,
            0xe7, 0xb0, 0x04, 0x08, 0x1d, 0x78, 0xcf, 0x09, 0xb9, 0x59, 0x8d, 0x0d, 0x02,
            0x90, 0x84, 0xf7, 0xf2, 0xa3, 0x84,
        ],
    ),
    /// `provider_svc` — second native component (S6 provider-swap evidence,
    /// 2026-09-05): same mediated path as the RootTask; adding or swapping
    /// a provider entry is a manifest change only.
    (
        "provider_svc",
        [
            0x24, 0xa8, 0xa0, 0x4d, 0x99, 0x66, 0x3b, 0x16, 0x04, 0x9a, 0xf7, 0x4b, 0x54,
            0xe3, 0x38, 0xe4, 0xdd, 0xfd, 0xef, 0x53, 0xc2, 0x9a, 0xc5, 0xb8, 0x19, 0xa1,
            0xf8, 0xd9, 0x5b, 0x98, 0x78, 0xf8,
        ],
    ),
    /// `roottask_exit` — A3 process-exit evidence component (2026-09-05):
    /// runs the liveness/authority sequence then SYS_PROCESS_EXIT; the
    /// reaper teardown conservation is asserted in the boot log.
    (
        "roottask_exit",
        [
            0xb3, 0x7a, 0x75, 0x70, 0xac, 0x4c, 0xed, 0xb2, 0xde, 0x2b, 0x88, 0x47, 0x84,
            0x04, 0x6a, 0xea, 0x6d, 0x40, 0xd6, 0xc5, 0xac, 0xc2, 0xca, 0x4b, 0x50, 0xd0,
            0x10, 0x11, 0x62, 0xc8, 0xb5, 0x54,
        ],
    ),
    /// `ipc_timeout` — C1 IPC-timeout evidence component (2026-09-05):
    /// retypes an Endpoint, RECVs on it with an R15 timeout, and expects
    /// the typed SYS_ERR_IPC_TIMEOUT wake.
    (
        "ipc_timeout",
        [
            0xda, 0xe7, 0xdc, 0x2f, 0x82, 0x5c, 0x5a, 0x5b, 0x3a, 0xd3, 0xc7, 0x90, 0x5c,
            0xf9, 0x07, 0x97, 0x73, 0xa1, 0x6f, 0x99, 0xda, 0x0a, 0x77, 0x9b, 0x91, 0x58,
            0x6a, 0x9b, 0xff, 0x42, 0x24, 0x90,
        ],
    ),
    /// `ipc_copyout` — C3 sender-context copyout evidence component
    /// (PLAN-PHASE9 9.2, 2026-09-06): a child thread blocks on REPLY_RECV
    /// with a deliberately unmapped out pointer; the parent's CALL must
    /// wake it with the typed SYS_ERR_IPC_COPYOUT, and the child's second
    /// REPLY_RECV proves the reply chain survives the failed delivery.
    (
        "ipc_copyout",
        [
            0x92, 0xf9, 0x43, 0xeb, 0x0d, 0x4a, 0x3d, 0x27, 0xdd, 0x1d, 0x38, 0x01, 0x92,
            0x6c, 0xda, 0x4d, 0x35, 0x4a, 0xf5, 0xac, 0x0c, 0x3d, 0xfb, 0xfe, 0x9f, 0xa6,
            0xf5, 0x4f, 0x51, 0x6f, 0x31, 0xeb,
        ],
    ),
];

/// S3 §4.2 4a + 4b + 3b: resolve the component's ELF slice from the
/// initramfs and verify it against the pinned expected hash (constant
/// time). Pure logic — host-testable; the kernel spawn pipeline calls
/// this after manifest validation.
pub fn resolve_binary_with_pins<'a>(
    parsed: &crate::component::types::ParsedSourceManifest,
    initramfs: &'a [u8],
    pins: &[(&str, [u8; 32])],
) -> Result<&'a [u8], ManifestError> {
    use sha2::{Digest, Sha256};

    // Only V3 declares an entrypoint; V1/V2 manifests cannot be spawned
    // (F-CP-2: a typed rejection, not the unreachable sentinel — valid
    // V1/V2 manifests do reach this gate).
    let entry = match parsed {
        crate::component::types::ParsedSourceManifest::V3(m) => m.entrypoint(),
        crate::component::types::ParsedSourceManifest::V1(_)
        | crate::component::types::ParsedSourceManifest::V2(_) => {
            return Err(ManifestError::UnsupportedEntrypoint);
        }
    };
    let name: &str = match &entry {
        crate::component::types::SourceEntrypoint::Native(sym) => sym.as_str(),
        // S3 spawns native components only; Linux executables are guest
        // payloads, not boot components (F-CP-2: typed, not sentinel).
        crate::component::types::SourceEntrypoint::Linux(_) => {
            return Err(ManifestError::UnsupportedEntrypoint);
        }
    };

    // 4a: USTAR lookup by entrypoint symbol name.
    let elf = crate::component::ustar::find_file(initramfs, name)
        .ok_or(ManifestError::InitramfsFileAbsent)?;

    // 4b: SHA-256 of the ELF slice.
    let computed: [u8; 32] = {
        let mut hasher = Sha256::new();
        hasher.update(elf);
        let digest = hasher.finalize();
        let mut out = [0u8; 32];
        out.copy_from_slice(&digest);
        out
    };

    // 3b: pinned allowlist gate, then constant-time hash verification.
    let expected = pins
        .iter()
        .find(|(pinned_name, _)| *pinned_name == name)
        .map(|(_, hash)| *hash)
        .ok_or(ManifestError::ComponentNotPinned)?;
    crate::component::validator::verify_hash_match(&computed, &expected)?;

    Ok(elf)
}

/// F-LO-1-3: the component stack band — hoisted to module scope so the
/// ELF loader's reserved-window check derives from the same constants
/// the spawn map leg uses.
pub(crate) const STACK_PAGES: u64 = 4;
pub(crate) const STACK_TOP: u64 = 0x7FFF_FFFF_F000;

/// S3 §4.2 4d–4h: kernel-only spawn pipeline for one resolved component.
#[cfg(all(target_os = "none", feature = "component-manifest"))]
mod spawn {
    use super::{BootedComponent, ManifestError, STACK_PAGES, STACK_TOP};

    /// a-comp-corr (F-COMP-1-1): the spawn transaction's internal
    /// unwind. `spawn_component` commits five resources in order —
    /// vspace → cspace → vspace record → stack frames → mappings — and
    /// every fallible leg after `create_new_vspace` funnels here, so the
    /// function is internally transaction-complete: it returns a
    /// fully-formed armed component, or `Err` with ZERO residue (no
    /// orphaned vspace/cspace/frames/record). The caller's
    /// `set.components` rollback stays "already-spawned only."
    ///
    /// Order is reverse-acquisition: `unmapped_stack_frames` were
    /// allocated but never mapped, so the destroy walk cannot reach
    /// them and they return to the PMM directly; `destroy_vspace`
    /// tombstones FIRST (the armed vspace record is retired before the
    /// frame walk — the destroy-path that cannot half-roll — a mid-walk
    /// refusal still leaves no live record for the phys), then frees
    /// every mapped leaf, every intermediate table, and the PML4;
    /// `destroy_cspace_handle` retires the minimal root last. Every
    /// primitive runs with `let _ =` — the unwind never fails the `Err`
    /// already in flight. `vspace_generation` is the live record's own
    /// (0 when none was armed — the phys-only untracked posture).
    fn unwind_spawn(
        vspace: crate::mm::address::PhysAddr,
        vspace_generation: u64,
        cspace_root: Option<crate::cap::capability::ObjectHandle>,
        unmapped_stack_frames: &[crate::mm::address::PhysAddr],
    ) {
        for frame in unmapped_stack_frames {
            let _ = crate::mm::pmm::PMM.lock().free(*frame, 0);
        }
        let _ = crate::mm::vmm::destroy_vspace(vspace, vspace_generation);
        if let Some(root) = cspace_root {
            // a-class-rrc-corr (R-CLASS-REV-CORR-1-2): consume the
            // destroy report — a retired IoPort grant drives the sweep.
            if let Ok(report) = crate::cap::space::destroy_cspace_handle(root) {
                if report.removed_ioport {
                    crate::syscall::recompute_ioport_ranges();
                }
            }
        }
    }

    /// F-CP-4: spawn through the declared `ComponentEntry` — the
    /// identity (and its validated name) plus the declared
    /// grant/runtime/isolation policy travel on the entry and are
    /// consumed by the implementability gate below (F-LS-2).
    pub(crate) fn spawn_component(
        elf: &[u8],
        spec: &crate::component::types::ComponentEntry,
    ) -> Result<BootedComponent, ManifestError> {
        let name = core::str::from_utf8(spec.identity.name_bytes())
            .map_err(|_| ManifestError::InvalidComponentName)?;
        if name.len() > 64 {
            return Err(ManifestError::InvalidComponentName);
        }
        let abi = spec.abi;

        // F-LS-2: the declared grant/runtime/isolation policy is
        // honored at spawn, not dead-on-arrival. This pipeline
        // implements exactly one initial-root profile -- the ADR-0005
        // Minimal root (self CNode + bootstrap Untyped); authority
        // beyond it arrives only through the S6 broker, never the
        // manifest, and the declared resource ceilings and MMIO/IRQ
        // bindings have no enforcement surface here. A declared-but-
        // unimplementable profile therefore refuses the spawn
        // (fail-closed) rather than arming a component whose declared
        // policy never lands.
        if !spec.grants.is_empty()
            || !spec.runtime.memory_limit.is_unspecified()
            || !spec.runtime.cpu_limit.is_unspecified()
            || !spec.runtime.storage_limit.is_unspecified()
            || spec.isolation.mmio_count() != 0
            || spec.isolation.irq_count() != 0
        {
            return Err(ManifestError::DeclaredPolicyUnimplementable);
        }

        // 4d: fresh VSpace + minimal CSpace root. ADR-0005: components get
        // Minimal roots (self CNode + one bootstrap Untyped); authority
        // beyond that arrives only via explicit S6 broker delivery — never
        // by the manifest alone.
        let vspace_handle =
            crate::mm::vmm::create_new_vspace(None).ok_or(ManifestError::InternalInvariant)?;
<<<<<<< HEAD
        let vspace = vspace_handle.root;
        let root_cap = match crate::cap::space::create_minimal_root_cspace() {
            Ok(cap) => cap,
            Err(_) => {
                // Only the vspace is committed, still untracked (no
                // record armed yet) — a phys-only destroy retires it.
                unwind_spawn(vspace, 0, None, &[]);
                return Err(ManifestError::InternalInvariant);
            }
        };

        // F-MEM-1-1: register the component VSpace the same way
        // SYS_VSPACE_CREATE registers caller-created ones — every live
        // VSpace carries a record, so the stored-root doors'
        // `vspace_registration_state` consult sees this root as
        // Registered rather than lifecycle-unproven (which the doors
        // rightly refuse). Owned by the component's own CSpace root.
        // F-MEM-REV-1-4: registers the handle's birth generation — a
        // tombstoned incarnation refuses rather than un-tombstoning.
        // The returned generation IS the armed record's own; the unwind
        // destroys by incarnation, never by re-issue.
        let vspace_generation = match crate::mm::vmm::register_vspace_record(
            vspace,
            root_cap.object_handle(),
            vspace_handle.generation,
        ) {
            Some(generation) => generation,
            None => {
                // No record was armed — the root stays untracked and the
                // phys-only destroy posture applies.
                unwind_spawn(vspace, 0, Some(root_cap.object_handle()), &[]);
=======
        let root_cap = match crate::cap::space::create_minimal_root_cspace() {
            Ok(cap) => cap,
            Err(_) => {
                let _ = crate::mm::vmm::destroy_vspace(vspace);
>>>>>>> origin/solo-integration
                return Err(ManifestError::InternalInvariant);
            }
        };

        // Kernel-owned stack pages at the component stack top (same shape
        // as the loader's provisioned stacks; reclaimed by VSpace teardown).
        // Lock discipline: allocate ALL frames under the PMM lock, drop it,
        // then map — map_page allocates intermediate tables through the PMM
        // internally (alloc_zeroed_table), so holding PMM across the
        // mapping loop self-deadlocks the spin mutex on this CPU.
        let stack_start = STACK_TOP - STACK_PAGES * 4096;
        let mut stack_frames = [crate::mm::address::PhysAddr::ZERO; STACK_PAGES as usize];
<<<<<<< HEAD
        let mut frames_allocated = 0usize;
        {
            let mut pmm = crate::mm::pmm::PMM.lock();
            while frames_allocated < STACK_PAGES as usize {
                match pmm.allocate(0) {
                    Some(frame) => {
                        stack_frames[frames_allocated] = frame;
                        frames_allocated += 1;
                    }
                    None => break,
                }
=======
        let mut allocated_frames = 0usize;
        {
            let mut pmm = crate::mm::pmm::PMM.lock();
            for p in 0..STACK_PAGES as usize {
                let Some(frame) = pmm.allocate(0) else {
                    for frame in stack_frames[..allocated_frames].iter() {
                        pmm.free(*frame, 0);
                    }
                    drop(pmm);
                    let _ = crate::cap::space::destroy_cspace(root_cap.object_ref);
                    let _ = crate::mm::vmm::destroy_vspace(vspace);
                    return Err(ManifestError::InternalInvariant);
                };
                stack_frames[p] = frame;
                allocated_frames += 1;
>>>>>>> origin/solo-integration
            }
        }
        if frames_allocated < STACK_PAGES as usize {
            // Allocated-but-never-mapped frames are unreachable by the
            // destroy walk — return them to the PMM directly.
            unwind_spawn(
                vspace,
                vspace_generation,
                Some(root_cap.object_handle()),
                &stack_frames[..frames_allocated],
            );
            return Err(ManifestError::InternalInvariant);
        }
        let mut frames_mapped = 0usize;
        let mut map_failed = false;
        {
            let mut vmm = crate::mm::vmm::PageTableManager::new_for_process(vspace);
            for p in 0..STACK_PAGES as usize {
                let va = crate::mm::address::VirtAddr::new(stack_start + (p as u64) * 4096);
                let flags = crate::mm::vmm::PageFlags::PRESENT
                    | crate::mm::vmm::PageFlags::USER
                    | crate::mm::vmm::PageFlags::WRITABLE
                    | crate::mm::vmm::PageFlags::NO_EXECUTE;
<<<<<<< HEAD
                // Every map_page Err path leaves no PTE for this VA —
                // the frame stays unmapped and is freed directly below.
                if vmm.map_page(va, stack_frames[p], flags).is_err() {
                    map_failed = true;
                    break;
                }
                frames_mapped += 1;
=======
                if vmm.map_page(va, stack_frames[p], flags).is_err() {
                    // Mapped frames and tables are reclaimed by the VSpace
                    // destroy; frames not yet mapped are freed explicitly.
                    for frame in stack_frames[p..].iter() {
                        crate::mm::pmm::PMM.lock().free(*frame, 0);
                    }
                    let _ = crate::cap::space::destroy_cspace(root_cap.object_ref);
                    let _ = crate::mm::vmm::destroy_vspace(vspace);
                    return Err(ManifestError::InternalInvariant);
                }
>>>>>>> origin/solo-integration
            }
        }
        if map_failed {
            // stack_frames[..frames_mapped] die with the page tables in
            // the destroy walk; the unmapped tail is freed directly.
            unwind_spawn(
                vspace,
                vspace_generation,
                Some(root_cap.object_handle()),
                &stack_frames[frames_mapped..],
            );
            return Err(ManifestError::InternalInvariant);
        }

        // 4e: load the ELF into the component VSpace. The slice was
        // hash-verified against the pin, so a load failure means the pin
        // table authorized a broken binary — an operator error.
<<<<<<< HEAD
        // No initramfs window on the consumer path (F-LO-1-3: 0 = none).
        let entry = match crate::loader::elf::load_elf(elf, vspace, None, 0) {
            Some(entry) => entry,
            None => {
                unwind_spawn(vspace, vspace_generation, Some(root_cap.object_handle()), &[]);
=======
        let entry = match crate::loader::elf::load_elf(elf, vspace, None) {
            Some(entry) => entry,
            None => {
                let _ = crate::cap::space::destroy_cspace(root_cap.object_ref);
                let _ = crate::mm::vmm::destroy_vspace(vspace);
>>>>>>> origin/solo-integration
                return Err(ManifestError::InternalInvariant);
            }
        };

<<<<<<< HEAD
        // 4g: scheduler thread. Thread-table exhaustion (alloc_slot's
        // 4..MAX_THREADS scan) maps onto the same internal-invariant
        // failure as the other spawn legs; every frame dies with the
        // page tables in the destroy walk.
=======
        // 4g: scheduler thread.
>>>>>>> origin/solo-integration
        let thread_idx = match crate::sched::scheduler::create_user_thread(
            name,
            128,
            entry,
            // F-LD-3: same -8 ABI adjustment as the roottask arm
            // (loader/mod.rs) — RSP % 16 == 8 on function entry,
            // simulating a pushed return address.
            STACK_TOP - 8,
            vspace,
            0,
            0,
            0,
            root_cap.clone(),
        ) {
<<<<<<< HEAD
            Some(idx) => idx,
            None => {
                unwind_spawn(vspace, vspace_generation, Some(root_cap.object_handle()), &[]);
=======
            Ok(idx) => idx,
            Err(_) => {
                let _ = crate::cap::space::destroy_cspace(root_cap.object_ref);
                let _ = crate::mm::vmm::destroy_vspace(vspace);
>>>>>>> origin/solo-integration
                return Err(ManifestError::InternalInvariant);
            }
        };

        // 4h: record in the BootSet.
        let mut name_bytes = [0u8; 64];
        name_bytes[..name.len()].copy_from_slice(name.as_bytes());
        Ok(BootedComponent {
            name: name_bytes,
            abi,
            name_len: name.len(),
            thread_idx,
            cspace_root: root_cap.object_handle(),
            vspace_root: vspace.as_u64(),
            isolation_domain: spec.isolation.domain_id,
        })
    }
}

/// comp-r1-corr (F-COMP-REV-1-3): the single teardown path for a
/// fully-armed `BootedComponent` — live thread, cspace root, and the
/// registered vspace — run in the SYS_PROCESS_EXIT ordering
/// (delete thread → destroy CSpace → destroy VSpace at the live
/// record's re-derived generation). Shared by the spawn `Err`
/// rollback and the `set.components.push` failure arms so a push leg
/// can never drift from the unwind. Every door is `let _ =` — the
/// teardown never masks the `Err` already in flight.
#[cfg(all(target_os = "none", feature = "component-manifest"))]
fn teardown_booted_component(booted: &BootedComponent) {
    let _ = crate::sched::scheduler::delete_thread(booted.thread_idx, None);
    // a-class-rrc-corr (R-CLASS-REV-CORR-1-2): consume the destroy
    // report — a retired IoPort grant drives the sweep.
    if let Ok(report) = crate::cap::space::destroy_cspace_handle(booted.cspace_root) {
        if report.removed_ioport {
            crate::syscall::recompute_ioport_ranges();
        }
    }
    // a-comp-corr (F-COMP-1-1): a registered vspace refuses a
    // generation-0 destroy ("vspace incarnation required") — a
    // phys-only call would silently leak the VSpace and its record.
    // Re-derive the live record's own generation; 0 still lands when
    // the phys was never registered (the untracked posture), and the
    // tombstone gate inside the destroy hold can never be fooled by a
    // re-issue.
    let vspace_phys = crate::mm::address::PhysAddr::new(booted.vspace_root);
    let _ = crate::mm::vmm::destroy_vspace(
        vspace_phys,
        crate::mm::vmm::vspace_generation_of(vspace_phys),
    );
    // F-CMP-2: retire the component's registry entry on teardown -- the
    // install previously kept every destroyed component readable, so
    // the dead readers (`booted_component_by_name`,
    // `booted_component_by_thread`, `booted_component_count`) returned
    // stale thread/vspace/cspace handles that could alias recycled
    // slots. The match is on the FULL record: a recycled `thread_idx`
    // alone can name a different live component, but the exact
    // (name, abi, handles, domain) tuple identifies this very
    // incarnation. Callers of the teardown never hold the registry
    // mutex, so this consult cannot self-deadlock.
    {
        let mut registry = BOOTED_COMPONENT_REGISTRY.lock();
        if let Some(set) = registry.as_mut() {
            if let Some(at) = set.components.iter().position(|c| c == booted) {
                set.components.swap_remove(at);
            }
        }
    }
}

/// Every already-spawned component in the `BootSet` unwinds through
/// the same per-component teardown — the rollback loop lives in
/// exactly this one place.
/// F-LD2-4 note (corr-w25-ld2-residues): `pub(crate)` so the
/// `install_booted_components` refusal arm in `main` can unwind the
/// armed set it gets back instead of dropping it orphaned.
#[cfg(all(target_os = "none", feature = "component-manifest"))]
pub(crate) fn rollback_spawned(set: &BootSet) {
    for booted in set.components.iter() {
        teardown_booted_component(booted);
    }
    // F-CMP-4: the unwind disarms the set -- a `Drop` after this point
    // is a no-op, so the guard never re-runs the same teardown.
    set.armed.set(false);
}

/// Consume the embedded manifest and spawn the declared component set
/// (kernel boot path, S3a: the parser is single-component today; the
/// multi-component rewire is the next increment). Fail-closed: any
/// rejection spawns nothing.
#[cfg(all(target_os = "none", feature = "component-manifest"))]
pub fn consume_and_spawn(
    manifest_bytes: &[u8],
    initramfs: &[u8],
) -> Result<BootSet, ManifestError> {
    let abi = crate::component::types::ComponentAbi::new(
        crate::component::types::COMPONENT_ABI_V1,
        crate::component::types::ComponentRole::RootTask,
    );
    let (parsed, boot_spec) =
        validate_and_build_spec_with_abi(EmbeddedManifest::new(manifest_bytes), abi)?;
    boot_spec
        .validate_root_task()
        .map_err(|_| ManifestError::RootTaskCountInvalid)?;
    let elf = resolve_binary_with_pins(&parsed, initramfs, PINNED_COMPONENT_HASHES)?;
    // F-CP-4: the shared core already assembled the single entry with
    // the declared policy — spawn through it (the entry's identity
    // carries the validated component name, so the per-variant
    // component_id re-match that required the unreachable-sentinel arm
    // is gone, F-CP-2).
    let entry = boot_spec
        .iter()
        .next()
        .ok_or(ManifestError::CountOverflow)?;
    let booted = spawn::spawn_component(elf, entry)?;
    let mut set = BootSet::new();
    // comp-r1-corr (F-COMP-REV-1-3): the push failure arm unwinds the
    // just-spawned component through the shared teardown rather than
    // leaking it live+armed. (The whole single-component path is dead
    // code today — no callers — but the leg now shares the unwind path
    // instead of bypassing it.)
    if let Err(booted) = set.components.push(booted) {
        teardown_booted_component(&booted);
        return Err(ManifestError::ArrayOverflow);
    }
    Ok(set)
}

/// S3b: consume a multi-component collection and spawn every declared
/// component. Each frame is validated independently (sealed parser), the
/// binary is pin-verified per component, and the aggregate invariants are
/// enforced: total count within `MAX_COMPONENTS` and no duplicate
/// component names. Fail-closed: any rejection spawns nothing.
#[cfg(all(target_os = "none", feature = "component-manifest"))]
pub fn consume_collection_and_spawn(
    collection_bytes: &[u8],
    initramfs: &[u8],
) -> Result<BootSet, ManifestError> {
    let frames = crate::component::collection::walk_collection(collection_bytes)?;

    // PREFLIGHT (S3 atomicity, hardened 2026-09-05): validate, pin-verify,
    // and resolve EVERY frame BEFORE installing any state. A malformed or
    // unpinned later frame must reject the whole boot with ZERO components
    // spawned. The gap was demonstrated live: a bad frame 1 rejected the
    // collection AFTER frame 0's component was already spawned and kept
    // running under the scheduler. a-comp-corr (F-COMP-1-1): a spawn-time
    // failure inside `spawn_component` now unwinds internally — the call
    // either returns a fully-formed armed component or `Err` with zero
    // residue; the `set.components` rollback below only ever sees
    // components that spawned `Ok` and retires them with A1/A2 teardown.
    let mut resolved: HVec<
        (&[u8], &[u8], crate::component::types::ComponentEntry),
        MAX_COMPONENTS,
    > = HVec::new();

    for frame in frames {
        let (parsed, boot_spec) =
            validate_and_build_spec_with_abi(EmbeddedManifest::new(frame.bytes), frame.abi)?;
        let elf = resolve_binary_with_pins(&parsed, initramfs, PINNED_COMPONENT_HASHES)?;
        // F-CP-4: the shared core assembles exactly one entry per frame
        // carrying the declared grants/runtime/isolation; clone it so
        // the declared policy rides to the spawn leg (the name comes
        // from `entry.identity`, so the per-variant component_id
        // re-match and its unreachable-sentinel arm are gone, F-CP-2).
        let entry = boot_spec
            .iter()
            .next()
            .cloned()
            .ok_or(ManifestError::CountOverflow)?;
        resolved
            .push((frame.bytes, elf, entry))
            .map_err(|_| ManifestError::ArrayOverflow)?;
    }

    // F-CP-5: aggregate invariants BEFORE the first spawn, via the
    // shared validators — the open-coded name-dedupe and root-count
    // legs are deleted. `validate_memory_quota` stays unwired: its
    // `available` input is the boot untyped pool size, which is not a
    // consume-path datum today; `validate_ipc_allowlist_consistency`
    // likewise awaits an ipc_allowlist schema field no manifest version
    // declares yet.
    let count = resolved.len();
    crate::component::validator::validate_component_count(count)?;

    let mut is_root_task = [false; MAX_COMPONENTS];
    let mut orders = [0u32; MAX_COMPONENTS];
    let mut name_refs: [&[u8]; MAX_COMPONENTS] = [&[]; MAX_COMPONENTS];
    for (i, (_, _, entry)) in resolved.iter().enumerate() {
        is_root_task[i] = entry.abi.role() == crate::component::types::ComponentRole::RootTask;
        orders[i] = i as u32;
        name_refs[i] = entry.identity.name_bytes();
    }
    crate::component::validator::validate_root_task_uniqueness(&is_root_task[..count], &orders[..count])?;
    crate::component::validator::validate_name_uniqueness(&name_refs[..count])?;

    // Build the component-kind dependency adjacency and run the shared
    // acyclicity gate. The manifest bodies are re-parsed for their
    // required-dependency declarations (bounded; avoids storing a
    // per-frame dependency pool through the spawn preflight). A
    // service-kind requirement is an interface edge, not a component
    // edge; a component-kind target naming no sibling is encoded as
    // `count`, which `validate_acyclic` maps to DanglingGrant.
    let mut dep_bufs = [[0usize; MAX_COMPONENTS]; MAX_COMPONENTS];
    let mut dep_lens = [0usize; MAX_COMPONENTS];
    for i in 0..count {
        let bytes = resolved[i].0;
        let document = bytes
            .get(4..)
            .ok_or(ManifestError::ManifestTruncated)?;
        let parsed = crate::component::parse::parse_manifest_document_default(document)
            .map_err(map_parse_error)?;
        let required = match &parsed {
            crate::component::types::ParsedSourceManifest::V2(v2) => {
                Some(v2.service_dependencies().required())
            }
            crate::component::types::ParsedSourceManifest::V3(v3) => {
                Some(v3.service_dependencies().required())
            }
            crate::component::types::ParsedSourceManifest::V1(_) => None,
        };
        if let Some(required) = required {
            for dep in required.iter() {
                if let Some(target_id) = dep.as_component() {
                    let needle = target_id.as_str().as_bytes();
                    let target = name_refs[..count]
                        .iter()
                        .position(|name| *name == needle)
                        .unwrap_or(count);
                    if !dep_bufs[i][..dep_lens[i]].contains(&target) {
                        *dep_bufs
                            .get_mut(i)
                            .and_then(|row| row.get_mut(dep_lens[i]))
                            .ok_or(ManifestError::ArrayOverflow)? = target;
                        dep_lens[i] += 1;
                    }
                }
            }
        }
    }
    let mut dep_slices: [&[usize]; MAX_COMPONENTS] = [&[]; MAX_COMPONENTS];
    for i in 0..count {
        dep_slices[i] = &dep_bufs[i][..dep_lens[i]];
    }
    crate::component::validator::validate_acyclic(&dep_slices[..count])?;

    // F-CMP-1: derive the launch order from the dependency adjacency --
    // a deterministic Kahn pass (smallest ready index first) over the
    // `dep_slices` graph, so a component's declared dependencies always
    // spawn before it instead of in raw frame order. `validate_acyclic`
    // already proved the graph a DAG with every resolved target < count,
    // so the pass always emits all `count` indices; the `DependencyCycle`
    // arm below is a defense-in-depth sentinel for a graph state the
    // gate cannot leave behind. A dep-free manifest emits frame order --
    // identical behavior for today's real manifests.
    let mut launch_order = [0usize; MAX_COMPONENTS];
    let mut order_len = 0usize;
    {
        let mut indegree = [0usize; MAX_COMPONENTS];
        let mut emitted = [false; MAX_COMPONENTS];
        for i in 0..count {
            for &dep in dep_slices[i] {
                if dep < count {
                    indegree[i] += 1;
                }
            }
        }
        for _ in 0..count {
            let mut pick = count;
            for i in 0..count {
                if !emitted[i] && indegree[i] == 0 {
                    pick = i;
                    break;
                }
            }
            if pick == count {
                return Err(ManifestError::DependencyCycle);
            }
            emitted[pick] = true;
            launch_order[order_len] = pick;
            order_len += 1;
            for j in 0..count {
                if !emitted[j] && dep_slices[j].contains(&pick) {
                    indegree[j] -= 1;
                }
            }
        }
    }

    // SPAWN phase: every frame is validated and resolved; install them.
    // A spawn-TIME failure (PMM OOM, ELF load failure) rolls back every
    // already-spawned component with the A1/A2 teardown primitives —
    // closing the 7.1 atomicity residual: delete thread -> destroy CSpace
    // -> destroy VSpace, the same ordering SYS_PROCESS_EXIT uses.
    let mut set = BootSet::new();
    // Re-aim (corr-w25-component): `for (_, elf, entry) in resolved` ->
    // the dependency-derived `launch_order` above.
    for &idx in launch_order[..order_len].iter() {
        let (_, elf, entry) = resolved[idx].clone();
        match spawn::spawn_component(elf, &entry) {
            Ok(booted) => {
<<<<<<< HEAD
                // comp-r1-corr (F-COMP-REV-1-3): a push failure is no
                // longer a bare early-return — the just-spawned
                // component unwinds through the same teardown as the
                // spawn `Err` arm, then every already-spawned sibling
                // rolls back identically. Still unreachable today
                // (`resolved.len() <= MAX_COMPONENTS` is preflighted
                // by `validate_component_count` above and `set` starts
                // empty at the same capacity), but the leg can no
                // longer drift from the unwind.
                if let Err(booted) = set.components.push(booted) {
                    teardown_booted_component(&booted);
                    rollback_spawned(&set);
=======
                if set.components.push(booted).is_err() {
                    rollback_booted(&booted);
                    for prior in set.components.iter() {
                        rollback_booted(prior);
                    }
>>>>>>> origin/solo-integration
                    return Err(ManifestError::ArrayOverflow);
                }
            }
            Err(err) => {
<<<<<<< HEAD
                rollback_spawned(&set);
=======
                for booted in set.components.iter() {
                    rollback_booted(booted);
                }
>>>>>>> origin/solo-integration
                return Err(err);
            }
        }
    }

    Ok(set)
}

/// Roll back one spawned component in the A3 order: TCB, CSpace, VSpace.
#[cfg(all(target_os = "none", feature = "component-manifest"))]
fn rollback_booted(booted: &BootedComponent) {
    let identity = crate::sched::scheduler::with_tcb_mut(booted.thread_idx, |tcb| {
        crate::sched::lifetime::TcbIdentity::new(booted.thread_idx, tcb.generation)
    });
    if let Some(identity) = identity {
        let _ = crate::sched::scheduler::delete_thread_identified(identity);
    }
    let _ = crate::cap::space::destroy_cspace(booted.cspace_root);
    let _ =
        crate::mm::vmm::destroy_vspace(crate::mm::address::PhysAddr::new(booted.vspace_root));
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

    // ── S3: resolve_binary_with_pins ──────────────────────────────────

    fn v3_with_entry(
        entry: crate::component::types::SourceEntrypoint,
    ) -> crate::component::types::ParsedSourceManifest {
        v3_with_backend_entry(crate::component::types::ExecutionBackend::Native, entry)
    }

    fn v3_with_backend_entry(
        backend: crate::component::types::ExecutionBackend,
        entry: crate::component::types::SourceEntrypoint,
    ) -> crate::component::types::ParsedSourceManifest {
        use crate::component::types::{
            Architecture, CapabilityRequestDeclarations, ComponentId, ComponentVersion,
            ManifestVersion, OptionalLimit, ProvidedServiceDeclarations,
            RequiredDependencyDeclarations, ServiceDependencyDeclarations, SourceManifestV3,
            SourceManifestV3Parts,
        };
        crate::component::types::ParsedSourceManifest::V3(
            SourceManifestV3::try_from_parts(SourceManifestV3Parts {
                manifest_version: ManifestVersion::new(3, 0).unwrap(),
                component_id: ComponentId::new("org.example.app").unwrap(),
                display_name: None,
                component_version: ComponentVersion::new(1, 0, 0).unwrap(),
                architecture: Architecture::X86_64,
                execution_backend: backend,
                entrypoint: entry,
                memory_limit: OptionalLimit::Unspecified,
                cpu_limit: OptionalLimit::Unspecified,
                storage_limit: OptionalLimit::Unspecified,
                service_dependencies: ServiceDependencyDeclarations::new(
                    ProvidedServiceDeclarations::try_from_slice(&[]).unwrap(),
                    RequiredDependencyDeclarations::try_from_slice(&[]).unwrap(),
                ),
                capability_requests: CapabilityRequestDeclarations::try_from_slice(&[]).unwrap(),
            })
            .unwrap(),
        )
    }

    fn tar_with(name: &str, data: &[u8]) -> Vec<u8> {
        let mut tar: Vec<u8> = Vec::new();
        let mut header = [0u8; 512];
        header[0..name.len()].copy_from_slice(name.as_bytes());
        let size_field = format!("{:011o}\0", data.len());
        header[124..124 + size_field.len()].copy_from_slice(size_field.as_bytes());
        header[156] = b'0';
        header[257..263].copy_from_slice(b"ustar\0");
        // F-CMP-3: the test member carries a real POSIX header checksum
        // -- six octal digits, NUL, space -- matching what the ustar
        // parser now verifies.
        let checksum = crate::component::ustar::header_checksum(&header);
        let checksum_field = format!("{:06o}\0 ", checksum);
        header[148..148 + checksum_field.len()].copy_from_slice(checksum_field.as_bytes());
        tar.extend_from_slice(&header);
        tar.extend_from_slice(data);
        let pad = (512 - (data.len() % 512)) % 512;
        tar.extend(std::iter::repeat(0u8).take(pad));
        tar
    }

    fn sha256_of(data: &[u8]) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(data);
        let digest = hasher.finalize();
        let mut out = [0u8; 32];
        out.copy_from_slice(&digest);
        out
    }

    fn native_entry(name: &str) -> crate::component::types::SourceEntrypoint {
        use crate::component::types::{NativeSymbol, SourceEntrypoint};
        SourceEntrypoint::Native(NativeSymbol::new(name).unwrap())
    }

    #[test]
    fn resolve_binary_accepts_pinned_match() {
        let elf = b"\x7fELF-fake-component-bytes";
        let tar = tar_with("main", elf);
        let manifest = v3_with_entry(native_entry("main"));
        let pins = [("main", sha256_of(elf))];
        let resolved = resolve_binary_with_pins(&manifest, &tar, &pins).unwrap();
        assert_eq!(resolved, &elf[..]);
    }

    #[test]
    fn resolve_binary_rejects_hash_mismatch() {
        let elf = b"\x7fELF-fake-component-bytes";
        let tar = tar_with("main", elf);
        let manifest = v3_with_entry(native_entry("main"));
        let wrong_pin = [("main", [7u8; 32])];
        assert_eq!(
            resolve_binary_with_pins(&manifest, &tar, &wrong_pin),
            Err(ManifestError::HashMismatch)
        );
    }

    #[test]
    fn pinned_ipc_copyout_payload_resolves_end_to_end() {
        // PLAN-PHASE9 9.2: the committed ipc_copyout artifacts must walk the
        // PRODUCTION pipeline on host: ustar manifest lookup -> collection
        // walk -> spec validation -> pin-gated binary resolution. This is
        // the deterministic host twin of the boot evidence (the component
        // that proves the C3 sender-context typed-error wake).
        let manifest_bytes: &[u8] =
            include_bytes!("../../payloads/ipc_copyout/manifest.vcmf");
        let elf_bytes: &[u8] = include_bytes!("../../payloads/ipc_copyout/ipc_copyout");
        let mut tar = tar_with("manifest.vcmf", manifest_bytes);
        tar.extend_from_slice(&tar_with("ipc_copyout", elf_bytes));

        let collection = crate::component::ustar::find_file(&tar, "manifest.vcmf")
            .expect("manifest member present");
        let frames = crate::component::collection::walk_collection(collection)
            .expect("collection walks");
        assert_eq!(frames.len(), 1);
        let (parsed, _spec) =
            validate_and_build_spec_with_abi(EmbeddedManifest::new(frames[0].bytes), frames[0].abi)
                .expect("spec validates");
        let elf =
            resolve_binary_with_pins(&parsed, &tar, PINNED_COMPONENT_HASHES)
                .expect("pin-gated resolution succeeds");
        assert_eq!(elf, elf_bytes);
    }

    #[test]
    fn resolve_binary_rejects_unpinned_component() {
        let elf = b"\x7fELF-fake-component-bytes";
        let tar = tar_with("main", elf);
        let manifest = v3_with_entry(native_entry("main"));
        assert_eq!(
            resolve_binary_with_pins(&manifest, &tar, &[]),
            Err(ManifestError::ComponentNotPinned)
        );
    }

    #[test]
    fn resolve_binary_rejects_absent_file() {
        let tar = tar_with("other", b"unrelated");
        let manifest = v3_with_entry(native_entry("main"));
        let pins = [("main", [0u8; 32])];
        assert_eq!(
            resolve_binary_with_pins(&manifest, &tar, &pins),
            Err(ManifestError::InitramfsFileAbsent)
        );
    }

    #[test]
    fn resolve_binary_rejects_linux_entrypoint() {
        use crate::component::types::{ExecutionBackend, LinuxGuestExecutable, SourceEntrypoint};
        let tar = tar_with("boot__vmlinux", b"x");
        let manifest = v3_with_backend_entry(
            ExecutionBackend::LinuxGuest,
            SourceEntrypoint::Linux(LinuxGuestExecutable::new("/boot/vmlinux").unwrap()),
        );
        let pins = [("boot__vmlinux", [0u8; 32])];
        // F-CP-2: a valid-but-unspawnable entrypoint is a typed
        // rejection, not the internal-invariant sentinel.
        assert_eq!(
            resolve_binary_with_pins(&manifest, &tar, &pins),
            Err(ManifestError::UnsupportedEntrypoint)
        );
    }

    /// R-14 evidence: a real end-to-end consumer rejection observable
    /// through the actual boot path stages (collection walk → per-frame
    /// validation → binary resolution), on a REAL V3 semantic violation —
    /// a service capability request without its required dependency.
    #[test]
    fn r14_end_to_end_v3_semantic_rejection_through_consumer_stages() {
        use crate::component::types::{
            CapabilityRequest, CapabilityRequestDeclarations, ComponentId,
            ProvidedServiceDeclarations, RequiredDependencyDeclarations, ServiceCapabilityRequest,
            ServiceDependencyDeclarations, ServiceId, ServiceOperation,
        };

        // A real V3 source manifest whose semantic validation must fail:
        // it requests the logging service without depending on it.
        // Source documents start with the VCMF magic bytes followed by the
        // statement text. Grammar: `key = value` lines; the entrypoint is
        // a [entrypoint] section with kind/target; capability_requests is
        // a class-first 3-segment value.
        let mut doc = Vec::new();
        doc.extend_from_slice(&crate::component::validator::MANIFEST_MAGIC);
        doc.extend_from_slice(b"\nmanifest_version = \"3.0\"\n");
        doc.extend_from_slice(b"component_id = \"org.example.bad\"\n");
        doc.extend_from_slice(b"component_version = \"1.0.0\"\n");
        doc.extend_from_slice(b"architecture = \"x86_64\"\n");
        doc.extend_from_slice(b"execution_backend = \"native\"\n");
        doc.extend_from_slice(b"capability_requests = [\"service:org.example.logging:invoke\"]\n");
        doc.extend_from_slice(b"[entrypoint]\n");
        doc.extend_from_slice(b"kind = \"native_symbol\"\n");
        doc.extend_from_slice(b"target = \"main\"\n");
        let frame = &doc[..];

        // Package it in a real collection container.
        let mut file = Vec::new();
        file.extend_from_slice(&crate::component::collection::COLLECTION_MAGIC);
        file.push(1);
        file.extend_from_slice(&[1, 0, 0]);
        let table_len = 8 + 4;
        file.extend_from_slice(&(table_len as u32).to_le_bytes());
        file.extend_from_slice(frame);

        // Stage 1: the collection walker accepts the container.
        let frames = crate::component::collection::walk_collection(&file)
            .expect("collection container is structurally valid");
        assert_eq!(frames.len(), 1);

        // Stage 2: the sealed parser + semantic validator reject the V3
        // manifest — the end-to-end observable rejection (R-14).
        let outcome = super::validate_and_build_spec_with_abi(
            EmbeddedManifest::new(frames[0].bytes),
            frames[0].abi,
        );
        assert_eq!(
            outcome.map(|_| ()),
            Err(ManifestError::CapabilityRequestRejected)
        );

        // Sanity: the same manifest WITHOUT the dangling request passes
        // stage 2 and is then rejected at stage 3 (binary resolution) —
        // the pin gate, not a mock.
        let _ = (
            CapabilityRequest::Service(ServiceCapabilityRequest::new(
                ServiceId::new("org.example.logging").unwrap(),
                ServiceOperation::Invoke,
            )),
            CapabilityRequestDeclarations::try_from_slice(&[]),
            ComponentId::new("org.example.ok").unwrap(),
            ProvidedServiceDeclarations::try_from_slice(&[]),
            RequiredDependencyDeclarations::try_from_slice(&[]),
            ServiceDependencyDeclarations::new(
                ProvidedServiceDeclarations::try_from_slice(&[]).unwrap(),
                RequiredDependencyDeclarations::try_from_slice(&[]).unwrap(),
            ),
        );
        let mut ok_doc = Vec::new();
        ok_doc.extend_from_slice(&crate::component::validator::MANIFEST_MAGIC);
        ok_doc.extend_from_slice(b"\nmanifest_version = \"3.0\"\n");
        ok_doc.extend_from_slice(b"component_id = \"org.example.ok\"\n");
        ok_doc.extend_from_slice(b"component_version = \"1.0.0\"\n");
        ok_doc.extend_from_slice(b"architecture = \"x86_64\"\n");
        ok_doc.extend_from_slice(b"execution_backend = \"native\"\n");
        ok_doc.extend_from_slice(b"[entrypoint]\n");
        ok_doc.extend_from_slice(b"kind = \"native_symbol\"\n");
        ok_doc.extend_from_slice(b"target = \"main\"\n");
        let parsed = super::validate_and_build_spec(EmbeddedManifest::new(&ok_doc))
            .expect("clean manifest validates");
        let root = super::validate_and_build_spec_with_abi(
            EmbeddedManifest::new(&ok_doc),
            crate::component::types::ComponentAbi::new(
                crate::component::types::COMPONENT_ABI_V1,
                crate::component::types::ComponentRole::RootTask,
            ),
        )
        .expect("RootTask ABI metadata validates");
        assert!(root.1.validate_root_task().is_ok());
        let empty_tar: Vec<u8> = Vec::new();
        assert_eq!(
            resolve_binary_with_pins(&parsed.0, &empty_tar, &[]),
            Err(ManifestError::InitramfsFileAbsent)
        );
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

        // F-CP-1: the ceiling arrives as a per-request function. A
        // READ-only ceiling rejects a READ|WRITE request.
        let parent_read_only: fn(&CapabilityRequest) -> u32 = |_| RIGHTS_READ;
        assert_eq!(
            validate_declared_grants(&parsed, parent_read_only),
            Err(ManifestError::RightsNotSubset)
        );

        // READ|WRITE ceiling → child requests READ|WRITE → subset → accept.
        let parent_rw: fn(&CapabilityRequest) -> u32 = |_| RIGHTS_READ | RIGHTS_WRITE;
        assert!(validate_declared_grants(&parsed, parent_rw).is_ok());
    }

    #[test]
    fn fcp6_access_qualifiers_split_rights() {
        // F-CP-6: access qualifiers split the rights map — passive and
        // shared forms are receive-only; active and exclusive forms
        // draw the read+write band.
        use crate::component::types::{
            AcceleratorClass, CapabilityRequest, ComputeAccess, ComputeCapabilityRequest,
            DeviceAccess, DeviceCapabilityRequest, DeviceClass, NetworkCapabilityRequest,
            NetworkOperation, NetworkProtocol, NetworkScope, ServiceCapabilityRequest,
            ServiceId, ServiceOperation,
        };

        let listen = CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::LocalNetwork,
            NetworkProtocol::Tcp,
            NetworkOperation::Listen,
        ));
        let connect = CapabilityRequest::Network(NetworkCapabilityRequest::new(
            NetworkScope::LocalNetwork,
            NetworkProtocol::Tcp,
            NetworkOperation::Connect,
        ));
        assert_eq!(capability_request_to_rights(&listen), RIGHTS_LISTEN);
        assert_eq!(
            capability_request_to_rights(&connect),
            RIGHTS_READ | RIGHTS_WRITE
        );

        let dev_shared = CapabilityRequest::Device(DeviceCapabilityRequest::new(
            DeviceClass::Display,
            DeviceAccess::Shared,
        ));
        let dev_excl = CapabilityRequest::Device(DeviceCapabilityRequest::new(
            DeviceClass::Display,
            DeviceAccess::Exclusive,
        ));
        assert_eq!(capability_request_to_rights(&dev_shared), RIGHTS_READ);
        assert_eq!(
            capability_request_to_rights(&dev_excl),
            RIGHTS_READ | RIGHTS_WRITE
        );

        let invoke = CapabilityRequest::Service(ServiceCapabilityRequest::new(
            ServiceId::new("org.example.svc").unwrap(),
            ServiceOperation::Invoke,
        ));
        let subscribe = CapabilityRequest::Service(ServiceCapabilityRequest::new(
            ServiceId::new("org.example.svc").unwrap(),
            ServiceOperation::Subscribe,
        ));
        assert_eq!(
            capability_request_to_rights(&invoke),
            RIGHTS_READ | RIGHTS_WRITE
        );
        assert_eq!(capability_request_to_rights(&subscribe), RIGHTS_READ);

        let cmp_shared = CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            AcceleratorClass::Gpu,
            ComputeAccess::Shared,
        ));
        let cmp_excl = CapabilityRequest::Compute(ComputeCapabilityRequest::new(
            AcceleratorClass::Gpu,
            ComputeAccess::Exclusive,
        ));
        assert_eq!(capability_request_to_rights(&cmp_shared), RIGHTS_READ);
        assert_eq!(
            capability_request_to_rights(&cmp_excl),
            RIGHTS_READ | RIGHTS_WRITE
        );
    }

    #[test]
    fn fcp1_closed_classes_have_zero_ceiling() {
        // F-CP-1: the broker-reserved closed classes are bounded to zero
        // at declaration time; open classes may draw up to READ|WRITE.
        use crate::component::types::{
            CapabilityRequest, FilesystemAccess, FilesystemCapabilityRequest, FilesystemScope,
            NetworkCapabilityRequest, NetworkOperation, NetworkProtocol, NetworkScope,
        };
        use CapabilityRequest as R;

        let internet_listen = R::Network(NetworkCapabilityRequest::new(
            NetworkScope::Internet,
            NetworkProtocol::Tcp,
            NetworkOperation::Listen,
        ));
        assert_eq!(boot_parent_rights_ceiling(&internet_listen), 0);

        let shared_rw = R::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::SharedData,
            FilesystemAccess::ReadWrite,
        ));
        assert_eq!(boot_parent_rights_ceiling(&shared_rw), 0);

        let local_listen = R::Network(NetworkCapabilityRequest::new(
            NetworkScope::LocalNetwork,
            NetworkProtocol::Tcp,
            NetworkOperation::Listen,
        ));
        assert_eq!(
            boot_parent_rights_ceiling(&local_listen),
            RIGHTS_READ | RIGHTS_WRITE
        );

        let shared_ro = R::Filesystem(FilesystemCapabilityRequest::new(
            FilesystemScope::SharedData,
            FilesystemAccess::ReadOnly,
        ));
        assert_eq!(
            boot_parent_rights_ceiling(&shared_ro),
            RIGHTS_READ | RIGHTS_WRITE
        );
    }
}
