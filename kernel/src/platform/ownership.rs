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

/// The platform ownership table. Leaf mutex: acquires nothing else.
/// Callers hold `CAP_SPACE` (the claim path and the creation/delegation
/// gates run inside it); the table itself is the broker/platform-layer
/// storage DQ-24-2 mandates.
static PLATFORM_OWNERSHIP: Mutex<OwnershipTable> = Mutex::new(OwnershipTable::new());

/// Read-only query: `(claim_generation, owner_root)` for `device`.
/// Callable under `CAP_SPACE` (leaf lock).
#[must_use]
pub fn owner_of(device: &DeviceId) -> Option<(u32, u64)> {
    PLATFORM_OWNERSHIP.lock().owner_of(device)
}

/// Read-only query: is `device` owned by `root` under a live generation?
#[must_use]
pub fn is_owned_by(device: &DeviceId, root: u64) -> bool {
    PLATFORM_OWNERSHIP.lock().is_owned_by(device, root)
}

/// Read-only query: does the device have any live ownership record?
#[must_use]
pub fn is_owned(device: &DeviceId) -> bool {
    PLATFORM_OWNERSHIP.lock().is_owned(device)
}

/// Write path reserved for `SYS_DEVICE_CLAIM` (Phase 24.3). Not wired to
/// any syscall yet.
pub fn grant_ownership(device: DeviceId, claim_generation: u32, root: u64) -> Result<()> {
    PLATFORM_OWNERSHIP
        .lock()
        .grant(device, claim_generation, root)
}

/// Release path reserved for the anchor-revoke coupling (Phase 24.5).
/// Not wired yet.
pub fn release_ownership(device: &DeviceId, claim_generation: u32) -> bool {
    PLATFORM_OWNERSHIP
        .lock()
        .release(device, claim_generation)
}

/// Boot-install reset: the table starts empty (idempotent; called from
/// `broker_init` so a re-init cannot leak stale ownership).
pub fn reset_ownership() {
    PLATFORM_OWNERSHIP.lock().clear();
}
