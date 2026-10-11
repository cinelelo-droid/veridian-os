//! # Boot-time manifest validator — fail-closed negative checks.
//!
//! Implements the policy invariants from DESIGN.md §5.2 and the negative/fail-closed
//! semantics from §5.3. Every check either returns `Ok(())` or a typed
//! [`ManifestError`] with a `reason()` string (mirroring the
//! `HpetPrereqError::reason()` / `PmTimerError::reason()` pattern).
//!
//! **No rejection is silently swallowed.** The caller halts BSP-only on any `Err`.
//!
//! ## Constraints
//!
//! - `#![no_std]` without `alloc` (inherited from kernel crate).
//! - `#![forbid(unsafe_code)]`.
//! - All collections are fixed-size arrays / `heapless`.
//! - No `Vec`, no `Box`, no heap growth.

#![forbid(unsafe_code)]

use crate::component::types::ManifestVersion;

/// Compile-time bounds (DECIDED per Q3 in DESIGN.md §8).
pub const MAX_COMPONENTS: usize = 32;
pub const MAX_CAPS_PER_COMPONENT: usize = 16;
pub const MAX_POLICY_DEPTH: usize = 4;
pub const MAX_DEPS: usize = 8;
pub const MAX_ALLOWLIST: usize = 8;
pub const MAX_NAME: usize = 64;

/// Typed manifest error with a `reason()` string for BSP-only halt diagnostics.
///
/// Mirrors the `HpetPrereqError::reason()` / `PmTimerError::reason()` pattern:
/// each variant maps to a short dash-separated diagnostic string emitted by
/// the caller as `[CM] rejected reason=…`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManifestError {
    /// Manifest blob is missing or empty.
    ManifestMissing,
    /// Manifest is truncated or structurally incomplete.
    ManifestTruncated,
    /// Magic bytes do not match the expected component-manifest magic.
    BadMagic,
    /// Manifest version is unsupported by this kernel build.
    UnsupportedVersion,
    /// `component_count` exceeds `MAX_COMPONENTS`.
    CountOverflow,
    /// Manifest hash (SHA-256) does not match recomputed hash.
    HashMismatch,
    /// A component's `content_hash` does not match its mapped ELF bytes.
    ComponentHashMismatch,
    /// Component is absent from the compiled boot allowlist (pinned
    /// hashes): the manifest alone never introduces executable identity.
    ComponentNotPinned,
    /// Duplicate component name within the manifest.
    DuplicateComponentName,
    /// `DeriveFrom` parent does not resolve to an already-spawned component.
    DanglingGrant,
    /// Parent component lacks `GRANT` right on the referenced slot.
    ParentLacksGrant,
    /// Dependency graph contains a cycle.
    DependencyCycle,
    /// Zero or more than one root task declared.
    RootTaskCountInvalid,
    /// Root task does not have the lowest phase/order.
    RootTaskNotLowestOrder,
    /// Memory quota over-commits the boot untyped pool.
    MemoryQuotaOverCommit,
    /// Referenced initramfs file is absent or truncated.
    InitramfsFileAbsent,
    /// Malformed USTAR header in the initramfs.
    MalformedUstarHeader,
    /// Component name is not valid UTF-8 or exceeds `MAX_NAME`.
    InvalidComponentName,
    /// A grant's rights are not a subset of the parent's rights (mint masking).
    RightsNotSubset,
    /// Bounded array overflow (e.g. `MAX_CAPS_PER_COMPONENT`, `MAX_DEPS`).
    ArrayOverflow,
    /// Schema V2 service/dependency validation rejected the manifest.
    ServiceDependencyRejected,
    /// Schema V3 capability-request validation rejected the manifest.
    CapabilityRequestRejected,
    /// Manifest document exceeds a bounded-parser size/line/statement
    /// limit. Distinct from `ManifestTruncated` (too short) — this is
    /// too large.
    ManifestTooLarge,
    /// Manifest document is well-formed enough to reach the parser but
    /// violates the strict profile (bad syntax, field, or value) without
    /// being attributable to truncation or an unsupported version.
    ManifestMalformed,
    /// The manifest's declared entrypoint/backend combination is not
    /// spawnable on this path (pre-V3 schema without an entrypoint
    /// declaration, or a Linux guest payload on the native component
    /// path).
    UnsupportedEntrypoint,
    /// F-LS-2: the declared grant/runtime/isolation policy cannot be
    /// installed by this spawn pipeline -- authority beyond the
    /// ADR-0005 Minimal root arrives only via the S6 broker, never the
    /// manifest, so a declared-but-unimplementable profile refuses the
    /// spawn rather than arming a component whose declared policy
    /// never lands.
    DeclaredPolicyUnimplementable,
    /// An internal invariant was violated (should never happen).
    InternalInvariant,
}

impl ManifestError {
    /// Return a short dash-separated diagnostic string for BSP-only halt.
    ///
    /// This mirrors the `reason()` pattern used by `HpetPrereqError` and
    /// `PmTimerError` in the pre-IF probe subsystem.
    pub const fn reason(self) -> &'static str {
        match self {
            Self::ManifestMissing => "cm-manifest-missing",
            Self::ManifestTruncated => "cm-manifest-truncated",
            Self::BadMagic => "cm-bad-magic",
            Self::UnsupportedVersion => "cm-unsupported-version",
            Self::CountOverflow => "cm-count-overflow",
            Self::HashMismatch => "cm-hash-mismatch",
            Self::ComponentHashMismatch => "cm-component-hash-mismatch",
            Self::ComponentNotPinned => "cm-component-not-pinned",
            Self::DuplicateComponentName => "cm-duplicate-component-name",
            Self::DanglingGrant => "cm-dangling-grant",
            Self::ParentLacksGrant => "cm-parent-lacks-grant",
            Self::DependencyCycle => "cm-dependency-cycle",
            Self::RootTaskCountInvalid => "cm-root-task-count-invalid",
            Self::RootTaskNotLowestOrder => "cm-root-task-not-lowest-order",
            Self::MemoryQuotaOverCommit => "cm-memory-quota-over-commit",
            Self::InitramfsFileAbsent => "cm-initramfs-file-absent",
            Self::MalformedUstarHeader => "cm-malformed-ustar-header",
            Self::InvalidComponentName => "cm-invalid-component-name",
            Self::RightsNotSubset => "cm-rights-not-subset",
            Self::ArrayOverflow => "cm-array-overflow",
            Self::ServiceDependencyRejected => "cm-service-dependency-rejected",
            Self::CapabilityRequestRejected => "cm-capability-request-rejected",
            Self::ManifestTooLarge => "cm-manifest-too-large",
            Self::ManifestMalformed => "cm-manifest-malformed",
            Self::UnsupportedEntrypoint => "cm-unsupported-entrypoint",
            Self::DeclaredPolicyUnimplementable => "cm-declared-policy-unimplementable",
            Self::InternalInvariant => "cm-internal-invariant",
        }
    }
}

/// Validate that a component name is valid UTF-8 and within `MAX_NAME` bytes.
pub fn validate_component_name(name: &[u8]) -> Result<(), ManifestError> {
    if name.is_empty() {
        return Err(ManifestError::InvalidComponentName);
    }
    if name.len() > MAX_NAME {
        return Err(ManifestError::InvalidComponentName);
    }
    // Check valid UTF-8 without alloc (manual check).
    if core::str::from_utf8(name).is_err() {
        return Err(ManifestError::InvalidComponentName);
    }
    Ok(())
}

/// Validate component count is within `MAX_COMPONENTS`.
///
/// F-CMP-5: a zero count refuses as `CountOverflow` -- an empty
/// component set violates the collection grammar's minimum arity,
/// which is a count-class rejection, not a truncation. The arm stays
/// live for non-collection callers: the consume path's `resolved`
/// can never be empty, but this validator is a shared preflight gate,
/// not a collection-local fast path, so it refuses the invalid input
/// in its own right.
pub fn validate_component_count(count: usize) -> Result<(), ManifestError> {
    if count == 0 {
        return Err(ManifestError::CountOverflow);
    }
    if count > MAX_COMPONENTS {
        return Err(ManifestError::CountOverflow);
    }
    Ok(())
}

/// Validate that a bounded array count is within the given limit.
pub fn validate_bounded_count(count: usize, limit: usize) -> Result<(), ManifestError> {
    if count > limit {
        return Err(ManifestError::ArrayOverflow);
    }
    Ok(())
}

/// Validate manifest version is supported by this kernel build.
pub fn validate_manifest_version(version: ManifestVersion) -> Result<(), ManifestError> {
    // Currently supports V1 (1.0), V2 (2.0), and V3 (3.0).
    let major = version.major();
    let minor = version.minor();
    match (major, minor) {
        (1, 0) | (2, 0) | (3, 0) => Ok(()),
        _ => Err(ManifestError::UnsupportedVersion),
    }
}

/// Validate that exactly one component is marked as root task and it has the
/// lowest order.
///
/// `is_root_task` is a slice of booleans indicating which components are root tasks.
/// `orders` is a slice of boot-phase order values (lower = earlier).
pub fn validate_root_task_uniqueness(
    is_root_task: &[bool],
    orders: &[u32],
) -> Result<(), ManifestError> {
    let root_count = is_root_task.iter().filter(|&&b| b).count();
    if root_count == 0 {
        return Err(ManifestError::RootTaskCountInvalid);
    }
    if root_count > 1 {
        return Err(ManifestError::RootTaskCountInvalid);
    }

    // Find the root task index and verify it has the lowest order.
    let root_idx = is_root_task.iter().position(|&b| b).ok_or(ManifestError::RootTaskCountInvalid)?;
    let root_order = orders.get(root_idx).ok_or(ManifestError::InternalInvariant)?;
    for (i, &order) in orders.iter().enumerate() {
        if i != root_idx && order < *root_order {
            return Err(ManifestError::RootTaskNotLowestOrder);
        }
    }
    Ok(())
}

/// Validate that component names are unique within the manifest.
///
/// `names` is a slice of byte slices. Returns `DuplicateComponentName` if any
/// two names are byte-identical.
pub fn validate_name_uniqueness(names: &[&[u8]]) -> Result<(), ManifestError> {
    for i in 0..names.len() {
        for j in (i + 1)..names.len() {
            if names[i] == names[j] {
                return Err(ManifestError::DuplicateComponentName);
            }
        }
    }
    Ok(())
}

/// Validate that a dependency graph is acyclic (DAG).
///
/// `deps` is an adjacency list: `deps[i]` is a slice of component indices that
/// component `i` depends on. Returns `DependencyCycle` if a cycle is detected.
///
/// Uses a simple DFS-based cycle detection with a fixed-size visited array
/// (no alloc). The caller must ensure `deps.len() <= MAX_COMPONENTS`.
pub fn validate_acyclic(deps: &[&[usize]]) -> Result<(), ManifestError> {
    let n = deps.len();
    if n > MAX_COMPONENTS {
        return Err(ManifestError::CountOverflow);
    }

    // State: 0 = unvisited, 1 = in-progress (on stack), 2 = done.
    let mut state = [0u8; MAX_COMPONENTS];

    fn dfs(
        node: usize,
        deps: &[&[usize]],
        state: &mut [u8; MAX_COMPONENTS],
    ) -> Result<(), ManifestError> {
        state[node] = 1; // in-progress
        for &dep in deps[node].iter() {
            if dep >= deps.len() {
                return Err(ManifestError::DanglingGrant);
            }
            match state[dep] {
                0 => dfs(dep, deps, state)?,
                1 => return Err(ManifestError::DependencyCycle),
                _ => {} // done
            }
        }
        state[node] = 2; // done
        Ok(())
    }

    for i in 0..n {
        if state[i] == 0 {
            dfs(i, deps, &mut state)?;
        }
    }
    Ok(())
}

/// Validate that grant rights are a subset of the parent's rights (mint masking).
///
/// `child_rights` and `parent_rights` are bitmasks. Returns `RightsNotSubset`
/// if `child_rights & !parent_rights != 0` (child has a right the parent lacks).
pub fn validate_rights_subset(child_rights: u32, parent_rights: u32) -> Result<(), ManifestError> {
    if child_rights & !parent_rights != 0 {
        return Err(ManifestError::RightsNotSubset);
    }
    Ok(())
}

/// Validate that the total memory quota across all components does not exceed
/// the available boot untyped pool.
///
/// `quotas` is a slice of per-component memory quota in pages.
/// `available` is the total available pages in the boot untyped pool.
pub fn validate_memory_quota(
    quotas: &[u64],
    available: u64,
) -> Result<(), ManifestError> {
    let mut total: u64 = 0;
    for &q in quotas.iter() {
        total = total.saturating_add(q);
        if total > available {
            return Err(ManifestError::MemoryQuotaOverCommit);
        }
    }
    Ok(())
}

/// Validate IPC allowlist consistency (DESIGN.md §5.2 invariant #7).
///
/// Each `ipc_allowlist` endpoint id must correspond to an endpoint granted
/// (or derived) in the same `CapGrantSet`. Returns `DanglingGrant` if any
/// allowlist entry references an endpoint id not present in the granted set.
///
/// `allowlist` is the per-component IPC allowlist (endpoint ids).
/// `granted_endpoints` is the set of endpoint ids granted to this component.
pub fn validate_ipc_allowlist_consistency(
    allowlist: &[u32],
    granted_endpoints: &[u32],
) -> Result<(), ManifestError> {
    for &allowed in allowlist.iter() {
        if !granted_endpoints.contains(&allowed) {
            return Err(ManifestError::DanglingGrant);
        }
    }
    Ok(())
}

/// Verify a SHA-256 hash match in constant time.
///
/// Returns `HashMismatch` if the computed hash does not match the expected hash.
/// Uses a constant-time comparison to avoid timing side-channels.
pub fn verify_hash_match(computed: &[u8; 32], expected: &[u8; 32]) -> Result<(), ManifestError> {
    let mut diff: u8 = 0;
    for i in 0..32 {
        diff |= computed[i] ^ expected[i];
    }
    if diff != 0 {
        return Err(ManifestError::HashMismatch);
    }
    Ok(())
}

/// Check the manifest magic bytes.
pub const MANIFEST_MAGIC: [u8; 4] = [b'V', b'C', b'M', b'F']; // Veridian Component Manifest Format

/// Validate that the manifest starts with the correct magic bytes.
pub fn validate_magic(data: &[u8]) -> Result<(), ManifestError> {
    if data.len() < 4 {
        return Err(ManifestError::ManifestTruncated);
    }
    if &data[0..4] != MANIFEST_MAGIC {
        return Err(ManifestError::BadMagic);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejection_variants_are_distinct_from_internal_invariant() {
        // F-17a: semantic rejection of V2/V3 must NOT surface as the
        // 'should never happen' sentinel. See PHASE5-C4-SCOPE-DECISION.md.
        assert_ne!(
            ManifestError::ServiceDependencyRejected,
            ManifestError::InternalInvariant
        );
        assert_ne!(
            ManifestError::CapabilityRequestRejected,
            ManifestError::InternalInvariant
        );
        assert_eq!(
            ManifestError::ServiceDependencyRejected.reason(),
            "cm-service-dependency-rejected"
        );
        assert_eq!(
            ManifestError::CapabilityRequestRejected.reason(),
            "cm-capability-request-rejected"
        );
    }

    #[test]
    fn reason_strings_are_nonempty() {
        let errors = [
            ManifestError::ManifestMissing,
            ManifestError::ManifestTruncated,
            ManifestError::BadMagic,
            ManifestError::UnsupportedVersion,
            ManifestError::CountOverflow,
            ManifestError::HashMismatch,
            ManifestError::ComponentHashMismatch,
            ManifestError::DuplicateComponentName,
            ManifestError::DanglingGrant,
            ManifestError::ParentLacksGrant,
            ManifestError::DependencyCycle,
            ManifestError::RootTaskCountInvalid,
            ManifestError::RootTaskNotLowestOrder,
            ManifestError::MemoryQuotaOverCommit,
            ManifestError::InitramfsFileAbsent,
            ManifestError::MalformedUstarHeader,
            ManifestError::InvalidComponentName,
            ManifestError::RightsNotSubset,
            ManifestError::ArrayOverflow,
            ManifestError::ServiceDependencyRejected,
            ManifestError::CapabilityRequestRejected,
            ManifestError::InternalInvariant,
        ];
        for e in &errors {
            let r = e.reason();
            assert!(r.starts_with("cm-"), "reason {:?} should start with cm-", r);
            assert!(r.len() > 3, "reason {:?} too short", r);
        }
    }

    #[test]
    fn validate_magic_accepts_correct() {
        assert!(validate_magic(&MANIFEST_MAGIC).is_ok());
    }

    #[test]
    fn validate_magic_rejects_bad() {
        assert_eq!(validate_magic(b"XXXX"), Err(ManifestError::BadMagic));
    }

    #[test]
    fn validate_magic_rejects_truncated() {
        assert_eq!(validate_magic(b"VC"), Err(ManifestError::ManifestTruncated));
    }

    #[test]
    fn validate_component_count_rejects_zero() {
        assert_eq!(validate_component_count(0), Err(ManifestError::CountOverflow));
    }

    #[test]
    fn validate_component_count_rejects_overflow() {
        assert_eq!(
            validate_component_count(MAX_COMPONENTS + 1),
            Err(ManifestError::CountOverflow)
        );
    }

    #[test]
    fn validate_component_count_accepts_valid() {
        assert!(validate_component_count(1).is_ok());
        assert!(validate_component_count(MAX_COMPONENTS).is_ok());
    }

    #[test]
    fn validate_name_rejects_empty() {
        assert_eq!(validate_component_name(b""), Err(ManifestError::InvalidComponentName));
    }

    #[test]
    fn validate_name_rejects_too_long() {
        let long = [b'a'; MAX_NAME + 1];
        assert_eq!(validate_component_name(&long), Err(ManifestError::InvalidComponentName));
    }

    #[test]
    fn validate_name_rejects_non_utf8() {
        assert_eq!(validate_component_name(&[0xff, 0xfe]), Err(ManifestError::InvalidComponentName));
    }

    #[test]
    fn validate_name_accepts_valid() {
        assert!(validate_component_name(b"org.example.app").is_ok());
    }

    #[test]
    fn validate_root_task_rejects_zero() {
        assert_eq!(
            validate_root_task_uniqueness(&[false, false], &[0, 1]),
            Err(ManifestError::RootTaskCountInvalid)
        );
    }

    #[test]
    fn validate_root_task_rejects_multiple() {
        assert_eq!(
            validate_root_task_uniqueness(&[true, true], &[0, 1]),
            Err(ManifestError::RootTaskCountInvalid)
        );
    }

    #[test]
    fn validate_root_task_accepts_single_lowest() {
        assert!(validate_root_task_uniqueness(&[true, false], &[0, 1]).is_ok());
    }

    #[test]
    fn validate_root_task_rejects_not_lowest() {
        assert_eq!(
            validate_root_task_uniqueness(&[false, true], &[0, 1]),
            Err(ManifestError::RootTaskNotLowestOrder)
        );
    }

    #[test]
    fn validate_acyclic_accepts_dag() {
        // 0 -> 1 -> 2 (linear DAG)
        let d0: [usize; 1] = [1];
        let d1: [usize; 1] = [2];
        let d2: [usize; 0] = [];
        let deps: [&[usize]; 3] = [&d0, &d1, &d2];
        assert!(validate_acyclic(&deps).is_ok());
    }

    #[test]
    fn validate_acyclic_rejects_cycle() {
        // 0 -> 1 -> 0 (cycle)
        let d0: [usize; 1] = [1];
        let d1: [usize; 1] = [0];
        let deps: [&[usize]; 2] = [&d0, &d1];
        assert_eq!(validate_acyclic(&deps), Err(ManifestError::DependencyCycle));
    }

    #[test]
    fn validate_rights_subset_accepts_subset() {
        assert!(validate_rights_subset(0b001, 0b011).is_ok());
        assert!(validate_rights_subset(0b000, 0b011).is_ok());
        assert!(validate_rights_subset(0b011, 0b011).is_ok());
    }

    #[test]
    fn validate_rights_subset_rejects_non_subset() {
        assert_eq!(validate_rights_subset(0b100, 0b011), Err(ManifestError::RightsNotSubset));
    }

    #[test]
    fn verify_hash_match_accepts_equal() {
        let h = [0u8; 32];
        assert!(verify_hash_match(&h, &h).is_ok());
    }

    #[test]
    fn verify_hash_match_rejects_unequal() {
        let a = [0u8; 32];
        let b = [1u8; 32];
        assert_eq!(verify_hash_match(&a, &b), Err(ManifestError::HashMismatch));
    }

    #[test]
    fn validate_memory_quota_accepts_within_bounds() {
        assert!(validate_memory_quota(&[100, 200, 300], 1000).is_ok());
    }

    #[test]
    fn validate_memory_quota_rejects_over_commit() {
        assert_eq!(
            validate_memory_quota(&[500, 600], 1000),
            Err(ManifestError::MemoryQuotaOverCommit)
        );
    }

    #[test]
    fn validate_ipc_allowlist_accepts_subset() {
        assert!(validate_ipc_allowlist_consistency(&[1, 3], &[1, 2, 3, 4]).is_ok());
        assert!(validate_ipc_allowlist_consistency(&[], &[1, 2]).is_ok());
    }

    #[test]
    fn validate_ipc_allowlist_rejects_dangling() {
        assert_eq!(
            validate_ipc_allowlist_consistency(&[1, 5], &[1, 2, 3]),
            Err(ManifestError::DanglingGrant)
        );
    }

    #[test]
    fn validate_ipc_allowlist_rejects_empty_granted_set() {
        assert_eq!(
            validate_ipc_allowlist_consistency(&[1], &[]),
            Err(ManifestError::DanglingGrant)
        );
    }
}
