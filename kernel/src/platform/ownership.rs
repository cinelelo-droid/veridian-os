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

/// One ownership record: `device` is owned by the CSpace rooted at
/// `owner_root` under `claim_generation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnershipRecord {
    device: DeviceId,
    claim_generation: u32,
    /// Registry id of the owning domain's root CNode (cap-space identity;
    /// the platform layer stores it as an opaque u64 to stay cap-agnostic).
    owner_root: u64,
}

impl OwnershipRecord {
    /// Construct a record.
    #[must_use]
    pub const fn new(device: DeviceId, claim_generation: u32, owner_root: u64) -> Self {
        Self {
            device,
            claim_generation,
            owner_root,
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

    /// The owning domain's root-CNode registry id.
    #[must_use]
    pub const fn owner_root(self) -> u64 {
        self.owner_root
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

    /// Return `(claim_generation, owner_root)` for `device`, if owned.
    #[must_use]
    pub fn owner_of(&self, device: &DeviceId) -> Option<(u32, u64)> {
        self.records
            .iter()
            .flatten()
            .find(|record| record.device() == *device)
            .map(|record| (record.claim_generation(), record.owner_root()))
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

    /// Record ownership (reserved for `SYS_DEVICE_CLAIM`, Phase 24.3):
    /// rejects a second live record for the same device — exclusivity is
    /// structural (INV-DD-2). Re-claim after release installs a new
    /// generation (INV-DD-13's `Revoked` path).
    pub fn grant(&mut self, device: DeviceId, claim_generation: u32, root: u64) -> Result<()> {
        if self.is_owned(&device) {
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

    /// Release the exact-generation record for `device` (reserved for the
    /// anchor-revoke → `Revoked` transition, Phase 24.5). Returns false
    /// when no matching live record exists.
    pub fn release(&mut self, device: &DeviceId, claim_generation: u32) -> bool {
        let Some(index) = self
            .records
            .iter()
            .position(|entry| {
                entry
                    .map(|record| {
                        record.device() == *device
                            && record.claim_generation() == claim_generation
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
}

impl Default for DeviceBindingTable {
    fn default() -> Self {
        Self::new()
    }
}

/// The claim state: ownership relation + cap bindings under ONE leaf
/// mutex, so the future claim path (24.3) installs both atomically.
/// Leaf lock: acquires nothing else; callers hold `CAP_SPACE`.
#[derive(Debug)]
struct ClaimTables {
    ownership: OwnershipTable,
    bindings: DeviceBindingTable,
}

impl ClaimTables {
    const fn new() -> Self {
        Self {
            ownership: OwnershipTable::new(),
            bindings: DeviceBindingTable::new(),
        }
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
/// `broker_init` so a re-init cannot leak stale ownership or bindings).
pub fn reset_ownership() {
    let mut tables = CLAIM_TABLES.lock();
    tables.ownership.clear();
    tables.bindings.clear();
}
