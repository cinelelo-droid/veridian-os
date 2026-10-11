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
///
/// R0.8 §4 splits the live record into the Ring-3-facing
/// `Bound → Active` typestate facet ([`ClaimPhase`]) — claim install
/// publishes `Bound`, the first successful delivered-cap verb edges it
/// to `Active` ([`mark_claim_active`] via [`note_bound_cap_use`]).
/// `Indeterminate` and `Failed` are terminal tombstones; the phase
/// facet is frozen at its last value once either is recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimRecordState {
    /// A live claim generation owns the device.
    Live,
    /// GCP-6: the previous generation's revocation is indeterminate —
    /// re-claim is blocked until containment evidence arrives
    /// (`recheck_indeterminate_claim` completes the pending revoke).
    Indeterminate,
    /// Terminal lifecycle state — re-claim always fails.
    Failed,
}

/// R0.8 §4's Ring-3-facing claim typestate: `Bound` from claim install
/// until the first successful delivered-cap verb, `Active` after.
/// Carried on the record alongside [`ClaimRecordState`] so the broker
/// can report "delivered but unused" vs "in use" for a live generation.
/// `Revoked`/`RevokeIndeterminate`/`Failed` are expressed by the record
/// state itself, not by this facet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimPhase {
    /// Installed, no delivered cap has fired a verb yet.
    Bound,
    /// At least one delivered cap fired a verb successfully.
    Active,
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
    /// §4 Ring-3-facing typestate facet (`Bound → Active`); frozen at
    /// its last value once a tombstone state is recorded.
    phase: ClaimPhase,
}

impl OwnershipRecord {
    /// Construct a live record. A freshly granted claim is `Bound` —
    /// §4's delivered-but-unused typestate.
    #[must_use]
    pub const fn new(device: DeviceId, claim_generation: u32, owner_root: u64) -> Self {
        Self {
            device,
            claim_generation,
            owner_root,
            state: ClaimRecordState::Live,
            phase: ClaimPhase::Bound,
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

    /// The record's §4 typestate facet (`Bound`/`Active`).
    #[must_use]
    pub const fn phase(self) -> ClaimPhase {
        self.phase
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

    /// The exact-generation record's §4 typestate facet — the
    /// Ring-3-facing `Bound`/`Active` projection the lifecycle coupling
    /// consults. Generation-exact so a recycled claim cannot read the
    /// previous epoch's phase.
    #[must_use]
    pub fn phase_of(&self, device: &DeviceId, claim_generation: u32) -> Option<ClaimPhase> {
        self.records
            .iter()
            .flatten()
            .find(|record| {
                record.device() == *device && record.claim_generation() == claim_generation
            })
            .map(|record| record.phase())
    }

    /// Every LIVE claim owned by `owner_root` (packed via
    /// [`pack_owner_root`]) — the driver-death coupling's enumeration:
    /// destroying the OwningRoot's CSpace must also retire the claims it
    /// carried, including the `BROKER_FACING` anchor living in the
    /// caller's root outside the destroyed tree.
    #[must_use]
    pub fn live_claims_of(
        &self,
        owner_root: u64,
    ) -> heapless::Vec<(DeviceId, u32), MAX_OWNERSHIP_RECORDS> {
        self.records
            .iter()
            .flatten()
            .filter(|record| {
                record.owner_root() == owner_root && record.claim_state() == ClaimRecordState::Live
            })
            .map(|record| (record.device(), record.claim_generation()))
            .collect()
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

    /// Edge the exact-generation LIVE record's §4 typestate facet to
    /// `Active` — the first-delivered-cap-use transition (R0.8 §4).
    /// Idempotent (`Active → Active` stays `Active`); returns false
    /// when no live record matches the exact generation — tombstones
    /// keep their frozen phase.
    pub fn mark_active(&mut self, device: &DeviceId, claim_generation: u32) -> bool {
        let Some(record) = self.records.iter_mut().flatten().find(|record| {
            record.device() == *device
                && record.claim_generation() == claim_generation
                && record.state == ClaimRecordState::Live
        }) else {
            return false;
        };
        record.phase = ClaimPhase::Active;
        true
    }

    /// Transition a live record to `Indeterminate` (GCP-6 — wired by
    /// the Phase 24.5c revoke-cleanup path). Returns false when no live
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

    /// Transition a record to terminal `Failed` (R0.8 §4 — matches any
    /// record state, including a pending `Indeterminate`, since a
    /// failed device is terminal regardless of cleanup progress).
    /// Returns false when no record matches the exact generation.
    pub fn mark_failed(&mut self, device: &DeviceId, claim_generation: u32) -> bool {
        let Some(record) = self.records.iter_mut().flatten().find(|record| {
            record.device() == *device && record.claim_generation() == claim_generation
        }) else {
            return false;
        };
        record.state = ClaimRecordState::Failed;
        true
    }

    /// GCP-6 pending completion (§4.3): an `Indeterminate` tombstone is
    /// lifted when late containment confirmation arrives — "a late
    /// confirmation can only move the record to `Revoked`", which is
    /// removal here, same as `release` but sourced from the tombstone.
    /// Returns false when no `Indeterminate` record matches the exact
    /// generation — `Failed` is terminal and can never complete.
    pub fn complete_indeterminate(&mut self, device: &DeviceId, claim_generation: u32) -> bool {
        let Some(index) = self.records.iter().position(|entry| {
            entry
                .map(|record| {
                    record.device() == *device
                        && record.claim_generation() == claim_generation
                        && record.claim_state() == ClaimRecordState::Indeterminate
                })
                .unwrap_or(false)
        }) else {
            return false;
        };
        self.records[index] = None;
        self.count -= 1;
        true
    }

    /// Release the exact-generation LIVE record for `device` (the
    /// anchor-death → `Revoked` transition, Phase 24.5c). A tombstone
    /// (`Indeterminate`/`Failed`) is not releasable through this path —
    /// `Indeterminate` completes through [`Self::complete_indeterminate`];
    /// `Failed` persists by definition. Returns false when no matching
    /// live record exists.
    pub fn release(&mut self, device: &DeviceId, claim_generation: u32) -> bool {
        let Some(index) = self.records.iter().position(|entry| {
            entry
                .map(|record| {
                    record.device() == *device
                        && record.claim_generation() == claim_generation
                        && record.claim_state() == ClaimRecordState::Live
                })
                .unwrap_or(false)
        }) else {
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
/// Bound on live cap→device bindings across all claims (33.3 /
/// DQ-33-3, re-sung by A-38-1): every minted cap binds once — the
/// A-38-1 mint budget (192 chunk caps + irq + dma + handle + anchor)
/// makes 196 the single-claim ceiling, so the table covers the real
/// program plus a sibling claim's headroom.
pub const MAX_DEVICE_BINDINGS: usize = 256;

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

    /// The first `(DeviceId, claim_generation)` bound to the cap instance
    /// at `(cdt_node, cdt_gen)`, if any. A cap edge may carry several
    /// bindings (Phase 24.8a: an IoMem retype cap covers every declared
    /// device window it overlaps) — this is the confinement-gate view,
    /// sufficient because all bindings of one edge share the same
    /// OwningRoot by construction.
    #[must_use]
    pub fn binding_of(&self, cdt_node: u32, cdt_gen: u32) -> Option<(DeviceId, u32)> {
        self.records
            .iter()
            .flatten()
            .find(|record| record.cdt_node == cdt_node && record.cdt_gen == cdt_gen)
            .map(|record| (record.device(), record.claim_generation()))
    }

    /// EVERY `(DeviceId, claim_generation)` bound to the cap instance at
    /// `(cdt_node, cdt_gen)` — the sweep/propagation view: a multi-bound
    /// edge (F-24.8a-1) must release or rebind every claim it names, so
    /// lifecycle paths iterate this list rather than the first match.
    #[must_use]
    pub fn bindings_of(
        &self,
        cdt_node: u32,
        cdt_gen: u32,
    ) -> heapless::Vec<(DeviceId, u32), MAX_DEVICE_BINDINGS> {
        self.records
            .iter()
            .flatten()
            .filter(|record| record.cdt_node == cdt_node && record.cdt_gen == cdt_gen)
            .map(|record| (record.device(), record.claim_generation()))
            .collect()
    }

    /// Whether `(device, claim_gen)` exactly matches one of the cap's
    /// bindings.
    #[must_use]
    pub fn bound_to(&self, cdt_node: u32, cdt_gen: u32, device: &DeviceId, claim_gen: u32) -> bool {
        self.records
            .iter()
            .flatten()
            .any(|record| {
                record.cdt_node == cdt_node
                    && record.cdt_gen == cdt_gen
                    && record.device == *device
                    && record.claim_gen == claim_gen
            })
    }

    /// Bind a cap instance to `(device, claim_gen)` (reserved for the
    /// `SYS_DEVICE_CLAIM` install path, Phase 24.3 — and for
    /// retype-minted IoMem caps since Phase 24.8a). One CDT identity
    /// may bind to several devices (a retype window can cover several
    /// declared windows); only an exact `(edge, device, gen)` duplicate
    /// is rejected — a recycled node carries a new generation.
    pub fn bind(
        &mut self,
        cdt_node: u32,
        cdt_gen: u32,
        device: DeviceId,
        claim_gen: u32,
    ) -> Result<()> {
        let exact_dup = self.records.iter().flatten().any(|record| {
            record.cdt_node == cdt_node
                && record.cdt_gen == cdt_gen
                && record.device == device
                && record.claim_gen == claim_gen
        });
        if exact_dup {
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

    /// Propagate ALL of a parent cap's bindings to a derived child node
    /// (reserved for the Phase 24.4 delegation gate: a legal intra-domain
    /// COPY/MINT of a device-resource cap keeps the binding so the child
    /// is also confined; the binding never crosses OwningRoots). Atomic:
    /// capacity is preflighted and a mid-loop failure unwinds the child
    /// edge's partial set.
    pub fn rebind(
        &mut self,
        parent_node: u32,
        parent_gen: u32,
        child_node: u32,
        child_gen: u32,
    ) -> Result<()> {
        let parent_bindings = self.bindings_of(parent_node, parent_gen);
        if parent_bindings.is_empty() {
            return Err(PlatformError::InvalidProperty);
        }
        if self.free_slots() < parent_bindings.len() {
            return Err(PlatformError::DeviceCapacityExceeded);
        }
        let mut inserted: heapless::Vec<(DeviceId, u32), MAX_DEVICE_BINDINGS> =
            heapless::Vec::new();
        for (device, claim_gen) in parent_bindings.iter().copied() {
            if self.bind(child_node, child_gen, device, claim_gen).is_err() {
                // Unreachable after the capacity preflight -- unwind
                // defensively, but only the entries THIS call inserted
                // (F-PLT-4): a wholesale unbind of the edge would also
                // drop pre-existing bindings the operation never
                // touched, so the partial set is scoped by identity.
                for entry in self.records.iter_mut() {
                    let ours = entry
                        .as_ref()
                        .map(|record| {
                            record.cdt_node == child_node
                                && record.cdt_gen == child_gen
                                && inserted.iter().any(|&(d, g)| {
                                    d == record.device && g == record.claim_gen
                                })
                        })
                        .unwrap_or(false);
                    if ours {
                        *entry = None;
                        self.count -= 1;
                    }
                }
                return Err(PlatformError::DeviceCapacityExceeded);
            }
            let _ = inserted.push((device, claim_gen));
        }
        Ok(())
    }

    /// Drop EVERY binding of a swept cap identity (reserved for the
    /// Phase 24.5 revoke sweep; returns false when nothing was bound).
    /// A multi-bound edge releases every claim it carried.
    pub fn unbind(&mut self, cdt_node: u32, cdt_gen: u32) -> bool {
        let mut removed = false;
        for entry in self.records.iter_mut() {
            if entry
                .map(|record| record.cdt_node == cdt_node && record.cdt_gen == cdt_gen)
                .unwrap_or(false)
            {
                *entry = None;
                self.count -= 1;
                removed = true;
            }
        }
        removed
    }

    /// Whether any binding still references `(device, claim_gen)` —
    /// the claim's installed-set liveness query: after the anchor dies
    /// the CDT cascade + sweep unbind every delivered cap, so a live
    /// residue means a bound cap survived outside the anchor subtree
    /// (e.g. the broker-side anchor on a driver-death teardown, or a
    /// bound cap outside the cascade). Consulted by the Phase 24.5c
    /// lifecycle resolution: survivors make cap-death unconfirmed.
    #[must_use]
    pub fn bindings_remaining(&self, device: &DeviceId, claim_gen: u32) -> bool {
        self.records
            .iter()
            .flatten()
            .any(|record| record.device == *device && record.claim_gen == claim_gen)
    }

    /// Every cap identity still bound to `(device, claim_gen)` — the
    /// survivor list the driver-death coupling revokes (the
    /// `BROKER_FACING` anchor lives in the caller's root, outside the
    /// dying OwningRoot's teardown reach, so it must be found through
    /// the binding table rather than the cap graph).
    #[must_use]
    pub fn claim_binding_keys(
        &self,
        device: &DeviceId,
        claim_gen: u32,
    ) -> heapless::Vec<(u32, u32), MAX_DEVICE_BINDINGS> {
        self.records
            .iter()
            .flatten()
            .filter(|record| record.device == *device && record.claim_gen == claim_gen)
            .map(|record| (record.cdt_node, record.cdt_gen))
            .collect()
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
///
/// Callers-above set (F-COMP-1-4, a-comp-corr): `owner_of` is
/// consulted from `Broker::issue_dma_attachment` under
/// `CAP_SPACE → PHASE2_BROKER → CLAIM_TABLES` — alongside the
/// `CAP_SPACE → CLAIM_TABLES` leaf reads on this surface. Both
/// edges terminate in this leaf, so the ordering stays acyclic.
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

/// The exact-generation record's §4 typestate facet — the
/// Ring-3-facing `Bound`/`Active` projection. Callable under
/// `CAP_SPACE` (leaf lock).
#[must_use]
pub fn phase_of(device: &DeviceId, claim_generation: u32) -> Option<ClaimPhase> {
    CLAIM_TABLES
        .lock()
        .ownership
        .phase_of(device, claim_generation)
}

/// The driver-death enumeration (Phase 24.5c): every LIVE claim whose
/// OwningRoot is `packed_owner_root` — the claims a CSpace teardown
/// must retire alongside the dying root. Callable under `CAP_SPACE`
/// (leaf lock); the caller drops the lock before taking CDT.
#[must_use]
pub fn live_claims_of(
    packed_owner_root: u64,
) -> heapless::Vec<(DeviceId, u32), MAX_OWNERSHIP_RECORDS> {
    CLAIM_TABLES
        .lock()
        .ownership
        .live_claims_of(packed_owner_root)
}

/// Write path reserved for `SYS_DEVICE_CLAIM` (Phase 24.3).
pub fn grant_ownership(device: DeviceId, claim_generation: u32, root: u64) -> Result<()> {
    CLAIM_TABLES
        .lock()
        .ownership
        .grant(device, claim_generation, root)
}

/// §4.1 `Revoked` transition — the record's removal IS the
/// cleanup-confirmed edge; called by the Phase 24.5c lifecycle
/// resolution once cap-death AND containment are both confirmed.
pub fn release_ownership(device: &DeviceId, claim_generation: u32) -> bool {
    CLAIM_TABLES
        .lock()
        .ownership
        .release(device, claim_generation)
}

/// §4 `Bound → Active` edge — fires on the first successful verb of a
/// delivered (binding-carrying) cap. Generation-exact; a stale cap can
/// never activate a recycled claim (its binding names the dead
/// generation). Returns false when the generation is not live.
pub fn mark_claim_active(device: &DeviceId, claim_generation: u32) -> bool {
    CLAIM_TABLES
        .lock()
        .ownership
        .mark_active(device, claim_generation)
}

/// The first-use hook (Phase 24.5c): a delivered cap just fired a verb
/// successfully. Looks up the cap's claim bindings and edges every
/// claim it names to `Active` — a multi-bound edge (F-24.8a-1)
/// activates all covered claims in one leaf-lock hold so the binding
/// read and the phase writes cannot interleave. Unbound caps are not
/// delivered caps: the lookup misses and nothing is marked.
pub fn note_bound_cap_use(cdt_node: u32, cdt_gen: u32) {
    let mut tables = CLAIM_TABLES.lock();
    for (device, claim_gen) in tables.bindings.bindings_of(cdt_node, cdt_gen) {
        let _ = tables.ownership.mark_active(&device, claim_gen);
    }
}

/// GCP-6 transition — the Phase 24.5c lifecycle resolution marks the
/// generation `Indeterminate` when cap-death is confirmed but
/// containment evidence cannot be produced; re-claim blocks while the
/// tombstone stands and the record never restores authority.
pub fn mark_claim_indeterminate(device: &DeviceId, claim_generation: u32) -> bool {
    CLAIM_TABLES
        .lock()
        .ownership
        .mark_indeterminate(device, claim_generation)
}

/// GCP-6 pending completion (§4.3): late containment confirmation moves
/// the `Indeterminate` tombstone to `Revoked` — removal of the record,
/// which makes the device re-claimable under a new generation. Called
/// by `recheck_indeterminate_claim` when the last referencing
/// `DmaDomain` completes its confirming teardown.
pub fn complete_indeterminate_revoke(device: &DeviceId, claim_generation: u32) -> bool {
    CLAIM_TABLES
        .lock()
        .ownership
        .complete_indeterminate(device, claim_generation)
}

/// Terminal `Failed` transition (R0.8 §4). Present and functional, but
/// no software path produces it in this phase: the only
/// failure-observing machinery (DMA fault quarantine) lands on
/// containment-unconfirmed, which the revoke path maps to GCP-6
/// `Indeterminate`, not `Failed`. The hardware reset/recovery path is
/// the deferred producer — recorded here so the wiring point exists.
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

/// Read-only binding query: EVERY `(DeviceId, claim_generation)` bound to
/// the cap instance at `(cdt_node, cdt_gen)` — empty when unbound. A
/// retype-minted IoMem cap can carry one binding per covered declared
/// device (F-24.8a-1); lifecycle paths must observe the whole set.
/// Callable under `CAP_SPACE` (leaf lock).
#[must_use]
pub fn bindings_of(
    cdt_node: u32,
    cdt_gen: u32,
) -> heapless::Vec<(DeviceId, u32), MAX_DEVICE_BINDINGS> {
    CLAIM_TABLES.lock().bindings.bindings_of(cdt_node, cdt_gen)
}

/// Whether any cap is still bound to `(device, claim_gen)` — the
/// cap-death confirmation the Phase 24.5c lifecycle resolution
/// requires: `false` after the sweep means every delivered cap is gone.
/// Callable under `CAP_SPACE` (leaf lock).
#[must_use]
pub fn bindings_remaining(device: &DeviceId, claim_gen: u32) -> bool {
    CLAIM_TABLES
        .lock()
        .bindings
        .bindings_remaining(device, claim_gen)
}

/// Every cap identity still bound to `(device, claim_gen)` — the
/// driver-death coupling revokes the survivors (the `BROKER_FACING`
/// anchor in the caller's root is the contract-required casualty).
/// Callable under `CAP_SPACE` (leaf lock); callers drop the lock
/// before taking CDT.
#[must_use]
pub fn claim_binding_keys(
    device: &DeviceId,
    claim_gen: u32,
) -> heapless::Vec<(u32, u32), MAX_DEVICE_BINDINGS> {
    CLAIM_TABLES
        .lock()
        .bindings
        .claim_binding_keys(device, claim_gen)
}

/// Binding write path reserved for the claim install set (Phase 24.3).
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

/// Binding propagation for the Phase 24.4 delegation gate (legal
/// intra-domain derivation re-keys the binding to the child node).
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

/// Binding drop — the Phase 24.5c sweep hook: every cap the revoke or
/// teardown sweep removes drops its binding here so a recycled CDT
/// node can never alias the swept cap's claim.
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
