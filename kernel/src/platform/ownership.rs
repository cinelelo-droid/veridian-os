//! R0.8 / Phase 24.1: device-ownership storage (DQ-24-2).
//!
//! Holds the contract's ownership relation `owns(DeviceId,
//! claim_generation) -> OwningRoot` (R0_8_DRIVER_DOMAINS §1.1) in the
//! platform layer — deliberately NOT inside `CapabilitySpace` (no second
//! ownership copy). `cap/space` consults through the narrow read-only
//! query surface; the write path is reserved for `SYS_DEVICE_CLAIM`
//! (Phase 24.3) and the release path for the anchor-revoke coupling
//! (Phase 24.5). All callers hold `CAP_SPACE`; the table's own mutex is a
//! leaf that never acquires anything.
//!
//! Phase 24.1 is data-model only: the table starts empty at boot and
//! nothing consults it outside tests. Concurrency-contract note: when
//! the gates land (24.4), `PLATFORM_OWNERSHIP` becomes a leaf lock
//! acquired under `CAP_SPACE` — the R0.10 contract is amended then.

use spin::Mutex;

use crate::platform::device_tree::DeviceId;
use crate::platform::error::{PlatformError, Result};

/// Bounded ownership records (one live generation per device).
pub const MAX_OWNERSHIP_RECORDS: usize = 64;

/// R0.8 §4.1 lifecycle state carried by an ownership record (Phase 24.3).
/// `Revoked` is not a stored state — release removes the record, which
/// IS the cleanup-confirmed transition (a re-claim then installs a fresh
/// generation, §2.6). `Indeterminate`/`Failed` persist as tombstones so
/// the claim op can fail-closed on them (`DEVICE_INDETERMINATE` /
/// `DEVICE_FAILED`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimRecordState {
    /// A live claim generation owns the device.
    Live,
    /// GCP-6: the previous generation's revocation is indeterminate —
    /// re-claim is blocked until the lifecycle resolves (24.5 wires the
    /// transition; today no path marks it).
    Indeterminate,
    /// Terminal lifecycle state — re-claim always fails.
    Failed,
}

/// Pack a CSpace-root identity for `owner_root` storage: the full
/// `(id, generation)` handle so a recycled root CNode can never alias a
/// stale ownership record (R-19-1 exactness, stored opaquely as u64 —
/// the platform layer stays cap-agnostic).
#[must_use]
pub const fn pack_owner_root(root_id: u64, root_generation: u32) -> u64 {
    ((root_generation as u64) << 32) | root_id
}

/// Inverse of [`pack_owner_root`]: `(root_id, root_generation)`.
#[must_use]
pub const fn unpack_owner_root(packed: u64) -> (u64, u32) {
    (packed & 0xFFFF_FFFF, (packed >> 32) as u32)
}

/// One ownership record: `device` is owned by the CSpace rooted at
/// `owner_root` under `claim_generation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnershipRecord {
    device: DeviceId,
    claim_generation: u32,
    /// Packed `(id, generation)` of the owning domain's root CNode —
    /// see [`pack_owner_root`]. Opaque to the platform layer.
    owner_root: u64,
    /// Lifecycle state (§4.1); only `Live` counts as "owned" for the
    /// read queries — the claim op consults [`Self::claim_state`].
    state: ClaimRecordState,
}

impl OwnershipRecord {
    /// Construct a live record.
    #[must_use]
    pub const fn new(device: DeviceId, claim_generation: u32, owner_root: u64) -> Self {
        Self {
            device,
            claim_generation,
            owner_root,
            state: ClaimRecordState::Live,
        }
    }

    /// The owned device identity.
    #[must_use]
    pub const fn device(self) -> DeviceId {
        self.device
    }

    /// The claim generation this ownership belongs to.
    #[must_use]
    pub const fn claim_generation(self) -> u32 {
        self.claim_generation
    }

    /// The owning domain's root-CNode registry id (packed — use
    /// [`unpack_owner_root`]).
    #[must_use]
    pub const fn owner_root(self) -> u64 {
        self.owner_root
    }

    /// The record's lifecycle state.
    #[must_use]
    pub const fn claim_state(self) -> ClaimRecordState {
        self.state
    }
}

/// The bounded ownership table.
#[derive(Debug)]
pub struct OwnershipTable {
    records: [Option<OwnershipRecord>; MAX_OWNERSHIP_RECORDS],
    count: usize,
}

impl OwnershipTable {
    /// Construct an empty table.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            records: [None; MAX_OWNERSHIP_RECORDS],
            count: 0,
        }
    }

    /// The device's record, if any state of one exists (Live or a
    /// persisted tombstone).
    #[must_use]
    fn record_of(&self, device: &DeviceId) -> Option<OwnershipRecord> {
        self.records
            .iter()
            .flatten()
            .find(|record| record.device() == *device)
            .copied()
    }

    /// Return `(claim_generation, owner_root)` for `device`, if owned by
    /// a LIVE generation (tombstone records are not ownership).
    #[must_use]
    pub fn owner_of(&self, device: &DeviceId) -> Option<(u32, u64)> {
        self.record_of(device)
            .filter(|record| record.claim_state() == ClaimRecordState::Live)
            .map(|record| (record.claim_generation(), record.owner_root()))
    }

    /// The device's lifecycle state for the claim op's §2.6 matrix —
    /// `Some(Live)` → claimed, `Some(Indeterminate)` → cleanup
    /// unconfirmed, `Some(Failed)` → terminal; `None` → claimable.
    #[must_use]
    pub fn claim_state(&self, device: &DeviceId) -> Option<ClaimRecordState> {
        self.record_of(device).map(|record| record.claim_state())
    }

    /// Whether `device` is currently owned by `root` under a live
    /// generation. Generation-exactness of caps is checked cap-side
    /// (R-19-1); this answers the coarse ownership question.
    #[must_use]
    pub fn is_owned_by(&self, device: &DeviceId, root: u64) -> bool {
        self.owner_of(device)
            .map(|(_, owner)| owner == root)
            .unwrap_or(false)
    }

    /// Whether the device has any live ownership record.
    #[must_use]
    pub fn is_owned(&self, device: &DeviceId) -> bool {
        self.owner_of(device).is_some()
    }

    /// Free record slots — claim preflights this so a capacity failure
    /// can never strand a half-installed window (§2.3).
    #[must_use]
    pub fn free_slots(&self) -> usize {
        MAX_OWNERSHIP_RECORDS - self.count
    }

    /// Record ownership (reserved for `SYS_DEVICE_CLAIM`, Phase 24.3):
    /// rejects when ANY record exists for the device — a `Live` record
    /// is exclusivity (INV-DD-2); a persisted `Indeterminate`/`Failed`
    /// tombstone is terminal for this call too (the claim op maps the
    /// typed error before reaching here). Re-claim after release
    /// installs a new generation (INV-DD-13's `Revoked` path).
    pub fn grant(&mut self, device: DeviceId, claim_generation: u32, root: u64) -> Result<()> {
        if self.record_of(&device).is_some() {
            return Err(PlatformError::DuplicateDevice);
        }
        let slot = self
            .records
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(PlatformError::DeviceCapacityExceeded)?;
        *slot = Some(OwnershipRecord::new(device, claim_generation, root));
        self.count += 1;
        Ok(())
    }

    /// Transition a live record to `Indeterminate` (GCP-6 — reserved for
    /// the Phase 24.5 revoke-cleanup path). Returns false when no live
    /// record matches the exact generation.
    pub fn mark_indeterminate(&mut self, device: &DeviceId, claim_generation: u32) -> bool {
        let Some(record) = self.records.iter_mut().flatten().find(|record| {
            record.device() == *device
                && record.claim_generation() == claim_generation
                && record.state == ClaimRecordState::Live
        }) else {
            return false;
        };
        record.state = ClaimRecordState::Indeterminate;
        true
    }

    /// Transition a record to terminal `Failed` (reserved for Phase
    /// 24.5's lifecycle wiring). Returns false when no record matches.
    pub fn mark_failed(&mut self, device: &DeviceId, claim_generation: u32) -> bool {
        let Some(record) = self
            .records
            .iter_mut()
            .flatten()
            .find(|record| {
                record.device() == *device && record.claim_generation() == claim_generation
            })
        else {
            return false;
        };
        record.state = ClaimRecordState::Failed;
        true
    }

    /// Release the exact-generation LIVE record for `device` (reserved
    /// for the anchor-revoke → `Revoked` transition, Phase 24.5). A
    /// tombstone (`Indeterminate`/`Failed`) is not releasable through
    /// this path — it persists by definition. Returns false when no
    /// matching live record exists.
    pub fn release(&mut self, device: &DeviceId, claim_generation: u32) -> bool {
        let Some(index) = self
            .records
            .iter()
            .position(|entry| {
                entry
                    .map(|record| {
                        record.device() == *device
                            && record.claim_generation() == claim_generation
                            && record.claim_state() == ClaimRecordState::Live
                    })
                    .unwrap_or(false)
            })
        else {
            return false;
        };
        self.records[index] = None;
        self.count -= 1;
        true
    }

    /// Drop all records (boot install path only — the table starts empty).
    pub fn clear(&mut self) {
        self.records = [None; MAX_OWNERSHIP_RECORDS];
        self.count = 0;
    }

    /// Number of live ownership records.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.count
    }
}

impl Default for OwnershipTable {
    fn default() -> Self {
        Self::new()
    }
}

// ─── DQ-24-3: cap↔device binding carrier ─────────────────────────────
//
// The contract (R0.8 §1.4) requires device-resource caps to carry a
// `(DeviceId, claim_generation)` binding so the delegation gates can
// confine them to the OwningRoot's CSpace. Carrier decision (recorded
// for the architect): a SIDE RECORD keyed by the cap's CDT identity
// `(cdt_node, cdt_gen)` — NOT a `Capability` field.
//
// Why not on `Capability`: the struct is pinned at 40 bytes including
// `Option` niche (`capability.rs` compile-time assert); a
// `(DeviceId, u32)` binding would bust it — a cap-layout change beyond
// current machinery. `object_ref` cannot pack it either: `IoMem` uses it
// as a frames-table handle, `Interrupt` as a packed range.
//
// Why (cdt_node, cdt_gen) is the right key: it is the cap instance's
// generation-exact identity under R-19-1 — a recycled CDT node carries a
// new generation, so a stale binding can never alias a new derivation
// (lookups fail closed). Revocation orphans become unreachable on lookup;
// `unbind_cap` is the sweep hook for Phase 24.5 cleanup.
pub const MAX_DEVICE_BINDINGS: usize = 64;

/// One cap→device binding: the cap instance at `(cdt_node, cdt_gen)`
/// derives from `device`'s claim at `claim_gen`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceBinding {
    cdt_node: u32,
    cdt_gen: u32,
    device: DeviceId,
    claim_gen: u32,
}

impl DeviceBinding {
    /// Construct a binding record.
    #[must_use]
    pub const fn new(cdt_node: u32, cdt_gen: u32, device: DeviceId, claim_gen: u32) -> Self {
        Self {
            cdt_node,
            cdt_gen,
            device,
            claim_gen,
        }
    }

    /// The bound device identity.
    #[must_use]
    pub const fn device(self) -> DeviceId {
        self.device
    }

    /// The claim generation this binding belongs to.
    #[must_use]
    pub const fn claim_generation(self) -> u32 {
        self.claim_gen
    }
}

/// The bounded cap-binding table.
#[derive(Debug)]
pub struct DeviceBindingTable {
    records: [Option<DeviceBinding>; MAX_DEVICE_BINDINGS],
    count: usize,
}

impl DeviceBindingTable {
    /// Construct an empty table.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            records: [None; MAX_DEVICE_BINDINGS],
            count: 0,
        }
    }

    /// `(DeviceId, claim_generation)` bound to the cap instance at
    /// `(cdt_node, cdt_gen)`, if any.
    #[must_use]
    pub fn binding_of(&self, cdt_node: u32, cdt_gen: u32) -> Option<(DeviceId, u32)> {
        self.records
            .iter()
            .flatten()
            .find(|record| record.cdt_node == cdt_node && record.cdt_gen == cdt_gen)
            .map(|record| (record.device(), record.claim_generation()))
    }

    /// Whether `(device, claim_gen)` exactly matches the cap's binding.
    #[must_use]
    pub fn bound_to(&self, cdt_node: u32, cdt_gen: u32, device: &DeviceId, claim_gen: u32) -> bool {
        self.binding_of(cdt_node, cdt_gen)
            .map(|(d, g)| d == *device && g == claim_gen)
            .unwrap_or(false)
    }

    /// Bind a cap instance to `(device, claim_gen)` (reserved for the
    /// `SYS_DEVICE_CLAIM` install path, Phase 24.3). A CDT identity binds
    /// at most once — a recycled node carries a new generation.
    pub fn bind(
        &mut self,
        cdt_node: u32,
        cdt_gen: u32,
        device: DeviceId,
        claim_gen: u32,
    ) -> Result<()> {
        if self.binding_of(cdt_node, cdt_gen).is_some() {
            return Err(PlatformError::DuplicateDevice);
        }
        let slot = self
            .records
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(PlatformError::DeviceCapacityExceeded)?;
        *slot = Some(DeviceBinding::new(cdt_node, cdt_gen, device, claim_gen));
        self.count += 1;
        Ok(())
    }

    /// Propagate a parent cap's binding to a derived child node
    /// (reserved for the Phase 24.4 delegation gate: a legal intra-domain
    /// COPY/MINT of a device-resource cap keeps the binding so the child
    /// is also confined; the binding never crosses OwningRoots).
    pub fn rebind(
        &mut self,
        parent_node: u32,
        parent_gen: u32,
        child_node: u32,
        child_gen: u32,
    ) -> Result<()> {
        let Some((device, claim_gen)) = self.binding_of(parent_node, parent_gen) else {
            return Err(PlatformError::InvalidProperty);
        };
        self.bind(child_node, child_gen, device, claim_gen)
    }

    /// Drop the binding for a swept cap identity (reserved for the
    /// Phase 24.5 revoke sweep; returns false when nothing was bound).
    pub fn unbind(&mut self, cdt_node: u32, cdt_gen: u32) -> bool {
        let Some(index) = self.records.iter().position(|entry| {
            entry
                .map(|record| record.cdt_node == cdt_node && record.cdt_gen == cdt_gen)
                .unwrap_or(false)
        }) else {
            return false;
        };
        self.records[index] = None;
        self.count -= 1;
        true
    }

    /// Drop all bindings (boot/reset path).
    pub fn clear(&mut self) {
        self.records = [None; MAX_DEVICE_BINDINGS];
        self.count = 0;
    }

    /// Number of live bindings.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.count
    }

    /// Free binding slots — claim preflights `installed_caps + anchor`
    /// against this so a capacity failure can never strand a
    /// half-installed window (§2.3).
    #[must_use]
    pub fn free_slots(&self) -> usize {
        MAX_DEVICE_BINDINGS - self.count
    }
}

impl Default for DeviceBindingTable {
    fn default() -> Self {
        Self::new()
    }
}

/// The claim state: ownership relation + cap bindings + the claim
/// generation counter under ONE leaf mutex, so the claim path (24.3)
/// installs both atomically. Leaf lock: acquires nothing else; callers
/// hold `CAP_SPACE`.
#[derive(Debug)]
struct ClaimTables {
    ownership: OwnershipTable,
    bindings: DeviceBindingTable,
    /// R0.8 §2.5: the per-claim generation allocator. Monotonic; every
    /// claim stamps a fresh value so a stale generation can never name
    /// a live one. Starts at 1 — 0 is reserved as "no generation".
    next_claim_gen: u32,
}

impl ClaimTables {
    const fn new() -> Self {
        Self {
            ownership: OwnershipTable::new(),
            bindings: DeviceBindingTable::new(),
            next_claim_gen: 1,
        }
    }

    /// Allocate the next claim generation. `None` on exhaustion —
    /// fail-closed; with `MAX_OWNERSHIP_RECORDS` live records the u32
    /// space is unreachable in practice.
    fn allocate_generation(&mut self) -> Option<u32> {
        let generation = self.next_claim_gen;
        self.next_claim_gen = self.next_claim_gen.checked_add(1)?;
        Some(generation)
    }
}

static CLAIM_TABLES: Mutex<ClaimTables> = Mutex::new(ClaimTables::new());

/// Read-only query: `(claim_generation, owner_root)` for `device`.
/// Callable under `CAP_SPACE` (leaf lock).
#[must_use]
pub fn owner_of(device: &DeviceId) -> Option<(u32, u64)> {
    CLAIM_TABLES.lock().ownership.owner_of(device)
}

/// Read-only query: is `device` owned by `root` under a live generation?
#[must_use]
pub fn is_owned_by(device: &DeviceId, root: u64) -> bool {
    CLAIM_TABLES.lock().ownership.is_owned_by(device, root)
}

/// Read-only query: does the device have any live ownership record?
#[must_use]
pub fn is_owned(device: &DeviceId) -> bool {
    CLAIM_TABLES.lock().ownership.is_owned(device)
}

/// The device's lifecycle state for the §2.6 re-claim matrix
/// (`Some(Live)` → claimed; `Some(Indeterminate)` → cleanup unconfirmed;
/// `Some(Failed)` → terminal; `None` → claimable). Callable under
/// `CAP_SPACE` (leaf lock).
#[must_use]
pub fn claim_state(device: &DeviceId) -> Option<ClaimRecordState> {
    CLAIM_TABLES.lock().ownership.claim_state(device)
}

/// Write path reserved for `SYS_DEVICE_CLAIM` (Phase 24.3). Not wired to
/// any syscall yet.
pub fn grant_ownership(device: DeviceId, claim_generation: u32, root: u64) -> Result<()> {
    CLAIM_TABLES
        .lock()
        .ownership
        .grant(device, claim_generation, root)
}

/// Release path reserved for the anchor-revoke coupling (Phase 24.5).
/// Not wired yet.
pub fn release_ownership(device: &DeviceId, claim_generation: u32) -> bool {
    CLAIM_TABLES
        .lock()
        .ownership
        .release(device, claim_generation)
}

/// GCP-6 transition reserved for the Phase 24.5 revoke path. Not wired.
pub fn mark_claim_indeterminate(device: &DeviceId, claim_generation: u32) -> bool {
    CLAIM_TABLES
        .lock()
        .ownership
        .mark_indeterminate(device, claim_generation)
}

/// Terminal lifecycle transition reserved for Phase 24.5. Not wired.
pub fn mark_claim_failed(device: &DeviceId, claim_generation: u32) -> bool {
    CLAIM_TABLES
        .lock()
        .ownership
        .mark_failed(device, claim_generation)
}

/// R0.8 §2.5: allocate the next claim generation. Callable under
/// `CAP_SPACE` (leaf lock); `None` is exhaustion (fail-closed).
pub fn allocate_claim_generation() -> Option<u32> {
    CLAIM_TABLES.lock().allocate_generation()
}

/// Claim-time capacity preflight: free ownership and binding slots, in
/// that order. The install path checks these before mutating so a
/// capacity failure can never strand a half-installed window (§2.3).
#[must_use]
pub fn claim_capacity_free() -> (usize, usize) {
    let tables = CLAIM_TABLES.lock();
    (tables.ownership.free_slots(), tables.bindings.free_slots())
}

/// Read-only binding query (DQ-24-3): `(DeviceId, claim_generation)` bound
/// to the cap instance at `(cdt_node, cdt_gen)`. Callable under
/// `CAP_SPACE` (leaf lock); this is the lookup the Phase 24.4 delegation
/// gates use to recognize device-resource caps.
#[must_use]
pub fn binding_of(cdt_node: u32, cdt_gen: u32) -> Option<(DeviceId, u32)> {
    CLAIM_TABLES.lock().bindings.binding_of(cdt_node, cdt_gen)
}

/// Binding write path reserved for the claim install set (Phase 24.3).
/// Not wired yet.
pub fn bind_cap(
    cdt_node: u32,
    cdt_gen: u32,
    device: DeviceId,
    claim_generation: u32,
) -> Result<()> {
    CLAIM_TABLES
        .lock()
        .bindings
        .bind(cdt_node, cdt_gen, device, claim_generation)
}

/// Binding propagation reserved for the Phase 24.4 delegation gate
/// (legal intra-domain derivation re-keys the binding to the child node).
/// Not wired yet.
pub fn rebind_cap(
    parent_node: u32,
    parent_gen: u32,
    child_node: u32,
    child_gen: u32,
) -> Result<()> {
    CLAIM_TABLES
        .lock()
        .bindings
        .rebind(parent_node, parent_gen, child_node, child_gen)
}

/// Binding drop reserved for the Phase 24.5 revoke sweep. Not wired yet.
pub fn unbind_cap(cdt_node: u32, cdt_gen: u32) -> bool {
    CLAIM_TABLES.lock().bindings.unbind(cdt_node, cdt_gen)
}

/// Boot-install reset: both tables start empty (idempotent; called from
/// `broker_init` so a re-init cannot leak stale ownership or bindings)
/// and the claim-generation allocator restarts at 1.
pub fn reset_ownership() {
    let mut tables = CLAIM_TABLES.lock();
    tables.ownership.clear();
    tables.bindings.clear();
    tables.next_claim_gen = 1;
}
