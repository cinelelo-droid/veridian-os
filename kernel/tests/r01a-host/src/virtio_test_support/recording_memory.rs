//! Minimal validate-only guest memory for VIO-2 tests (not integration proof).
//!
//! Host-only helper: records `validate_range` calls, enforces simple permission
//! maps, and supports deterministic fault injection.

use crate::virtio::core::{
    GuestAddress, GuestMemory, MemoryAccess, MemoryDomainId, MemoryError, RegionPermissions,
};

/// One recorded validation attempt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidateCall {
    /// GPA start.
    pub address: u64,
    /// Length.
    pub length: u64,
    /// Access kind.
    pub access: MemoryAccess,
}

/// Single allowed region with permissions.
#[derive(Clone, Debug)]
pub struct AllowedRegion {
    /// Start GPA.
    pub start: u64,
    /// Length in bytes.
    pub length: u64,
    /// Permissions.
    pub perms: RegionPermissions,
}

impl AllowedRegion {
    /// Construct a region.
    #[must_use]
    pub const fn new(start: u64, length: u64, perms: RegionPermissions) -> Self {
        Self {
            start,
            length,
            perms,
        }
    }

    fn contains(&self, address: u64, length: u64) -> bool {
        if length == 0 {
            return false;
        }
        let end = match address.checked_add(length) {
            Some(e) => e,
            None => return false,
        };
        let reg_end = match self.start.checked_add(self.length) {
            Some(e) => e,
            None => return false,
        };
        address >= self.start && end <= reg_end
    }
}

/// Internal storage for [`RecordingMemoryCell`].
#[derive(Clone, Debug)]
pub struct RecordingMemory {
    /// Guest address-space domain.
    pub domain: MemoryDomainId,
    /// Allowed regions.
    pub regions: Vec<AllowedRegion>,
    calls: Vec<ValidateCall>,
    /// If set, the Nth validate call (0-based) fails with this error.
    fault_on_call: Option<(usize, MemoryError)>,
}

impl Default for RecordingMemory {
    fn default() -> Self {
        Self {
            domain: MemoryDomainId::allocate().expect("domain id space"),
            regions: Vec::new(),
            calls: Vec::new(),
            fault_on_call: None,
        }
    }
}

impl RecordingMemory {
    /// Empty map (everything out of range).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Add an allowed region.
    pub fn add_region(&mut self, region: AllowedRegion) {
        self.regions.push(region);
    }

    /// Fail on the `index`-th `validate_range` call.
    pub fn fault_on(&mut self, index: usize, err: MemoryError) {
        self.fault_on_call = Some((index, err));
    }

    /// Recorded calls.
    #[must_use]
    pub fn calls(&self) -> &[ValidateCall] {
        &self.calls
    }

    /// Clear call log.
    pub fn clear_calls(&mut self) {
        self.calls.clear();
    }
}

/// `GuestMemory` with call recording via `RefCell` (host tests only).
#[derive(Debug, Default)]
pub struct RecordingMemoryCell {
    inner: core::cell::RefCell<RecordingMemory>,
}

impl RecordingMemoryCell {
    /// Empty.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Borrow mutably for setup.
    pub fn with_mut<R>(&self, f: impl FnOnce(&mut RecordingMemory) -> R) -> R {
        f(&mut self.inner.borrow_mut())
    }

    /// Snapshot of calls.
    #[must_use]
    pub fn calls(&self) -> Vec<ValidateCall> {
        self.inner.borrow().calls.clone()
    }
}

impl GuestMemory for RecordingMemoryCell {
    fn domain_id(&self) -> MemoryDomainId {
        self.inner.borrow().domain
    }

    fn validate_range(
        &self,
        address: GuestAddress,
        length: u64,
        access: MemoryAccess,
    ) -> core::result::Result<(), MemoryError> {
        let mut inner = self.inner.borrow_mut();
        let call_index = inner.calls.len();
        inner.calls.push(ValidateCall {
            address: address.raw(),
            length,
            access,
        });
        if let Some((idx, err)) = inner.fault_on_call {
            if call_index == idx {
                return Err(err);
            }
        }
        if length == 0 {
            return Err(MemoryError::OutOfRange);
        }
        for reg in &inner.regions {
            if reg.contains(address.raw(), length) {
                if !reg.perms.allows(access) {
                    return Err(MemoryError::PermissionDenied);
                }
                return Ok(());
            }
        }
        Err(MemoryError::OutOfRange)
    }

    fn read_bytes(&self, _: GuestAddress, _: &mut [u8]) -> core::result::Result<(), MemoryError> {
        Err(MemoryError::Backend)
    }

    fn write_bytes(&mut self, _: GuestAddress, _: &[u8]) -> core::result::Result<(), MemoryError> {
        Err(MemoryError::Backend)
    }
}
