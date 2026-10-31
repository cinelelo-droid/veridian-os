//! Host-side byte-backed guest memory with permissions (test only).
//!
//! Not an integration proof for VeridianOS.

use crate::virtio::core::{
    GuestAddress, GuestMemory, MemoryAccess, MemoryDomainId, MemoryError, QueueControlMemory,
    RegionPermissions,
};

/// Recorded validate_range call.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidateCall {
    /// GPA.
    pub address: u64,
    /// Length.
    pub length: u64,
    /// Access kind.
    pub access: MemoryAccess,
}

/// Recorded read call.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadCall {
    /// GPA.
    pub address: u64,
    /// Bytes requested.
    pub length: usize,
}

/// Recorded write call with content.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WriteCall {
    /// GPA.
    pub address: u64,
    /// Bytes written.
    pub bytes: Vec<u8>,
}

/// Unified memory trace event (VIO-4R1).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MemoryTraceEvent {
    /// validate_range.
    Validate {
        /// Address.
        address: u64,
        /// Length.
        length: u64,
        /// Access.
        access: MemoryAccess,
    },
    /// read_bytes.
    Read {
        /// Address.
        address: u64,
        /// Length.
        length: usize,
    },
    /// write_bytes.
    Write {
        /// Address.
        address: u64,
        /// Content.
        bytes: Vec<u8>,
    },
}

/// Permissioned region over a byte array.
#[derive(Clone, Debug)]
pub struct ByteRegion {
    /// Start GPA.
    pub start: u64,
    /// Length.
    pub length: u64,
    /// Permissions.
    pub perms: RegionPermissions,
}

impl ByteRegion {
    /// New region.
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
            return true;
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

/// Flat guest memory with per-region permissions and call logs.
#[derive(Clone, Debug)]
pub struct ByteMemory {
    domain: MemoryDomainId,
    data: Vec<u8>,
    regions: Vec<ByteRegion>,
    validates: Vec<ValidateCall>,
    reads: Vec<ReadCall>,
    write_log: Vec<WriteCall>,
    writes: usize,
    fault_on_validate: Option<(usize, MemoryError)>,
    fault_on_read: Option<(usize, MemoryError)>,
    fault_on_write: Option<(usize, MemoryError)>,
    fault_on_control_load: Option<(usize, MemoryError)>,
    fault_on_control_store: Option<(usize, MemoryError)>,
    control_loads: usize,
    control_stores: usize,
    trace: Vec<MemoryTraceEvent>,
}

impl ByteMemory {
    /// Allocate `size` zeroed bytes with no regions and a fresh domain id.
    #[must_use]
    pub fn new(size: usize) -> Self {
        Self::with_domain(size, MemoryDomainId::allocate().expect("domain id space"))
    }

    /// Allocate with an explicit domain (same domain for multi-handle tests).
    #[must_use]
    pub fn with_domain(size: usize, domain: MemoryDomainId) -> Self {
        Self {
            domain,
            data: vec![0; size],
            regions: Vec::new(),
            validates: Vec::new(),
            reads: Vec::new(),
            write_log: Vec::new(),
            writes: 0,
            fault_on_validate: None,
            fault_on_read: None,
            fault_on_write: None,
            fault_on_control_load: None,
            fault_on_control_store: None,
            control_loads: 0,
            control_stores: 0,
            trace: Vec::new(),
        }
    }

    /// Guest address-space domain for this map.
    #[inline]
    #[must_use]
    pub fn domain_id(&self) -> MemoryDomainId {
        self.domain
    }

    /// Allow the entire buffer with given permissions.
    pub fn allow_all(&mut self, perms: RegionPermissions) {
        let len = self.data.len() as u64;
        self.regions.clear();
        self.regions.push(ByteRegion::new(0, len, perms));
    }

    /// Add a permissioned region.
    pub fn add_region(&mut self, region: ByteRegion) {
        self.regions.push(region);
    }

    /// Write fixture bytes at GPA.
    pub fn put(&mut self, gpa: u64, bytes: &[u8]) {
        let s = gpa as usize;
        self.data[s..s + bytes.len()].copy_from_slice(bytes);
    }

    /// Fail the Nth validate_range (0-based).
    pub fn fault_on_validate(&mut self, index: usize, err: MemoryError) {
        self.fault_on_validate = Some((index, err));
    }

    /// Fail the Nth read_bytes (0-based).
    pub fn fault_on_read(&mut self, index: usize, err: MemoryError) {
        self.fault_on_read = Some((index, err));
    }

    /// Fail the Nth write_bytes (0-based).
    pub fn fault_on_write(&mut self, index: usize, err: MemoryError) {
        self.fault_on_write = Some((index, err));
    }

    /// Fail the Nth control load (0-based).
    pub fn fault_on_control_load(&mut self, index: usize, err: MemoryError) {
        self.fault_on_control_load = Some((index, err));
    }

    /// Fail the Nth control store (0-based). Does not tear bytes on Err.
    pub fn fault_on_control_store(&mut self, index: usize, err: MemoryError) {
        self.fault_on_control_store = Some((index, err));
    }

    /// Validate call log.
    #[must_use]
    pub fn validates(&self) -> &[ValidateCall] {
        &self.validates
    }

    /// Read call log.
    #[must_use]
    pub fn reads(&self) -> &[ReadCall] {
        &self.reads
    }

    /// Write log with content.
    #[must_use]
    pub fn write_log(&self) -> &[WriteCall] {
        &self.write_log
    }

    /// Unified memory trace.
    #[must_use]
    pub fn trace(&self) -> &[MemoryTraceEvent] {
        &self.trace
    }

    /// Number of write_bytes calls.
    #[must_use]
    pub fn write_count(&self) -> usize {
        self.writes
    }

    /// Clear logs.
    pub fn clear_logs(&mut self) {
        self.validates.clear();
        self.reads.clear();
        self.write_log.clear();
        self.trace.clear();
        self.writes = 0;
    }

    /// Clear control-store fault injection.
    pub fn clear_control_store_fault(&mut self) {
        self.fault_on_control_store = None;
    }

    /// Snapshot of guest bytes (test helper for same-domain multi-handle fixtures).
    #[must_use]
    pub fn export_bytes(&self) -> Vec<u8> {
        self.data.clone()
    }

    /// Replace guest bytes from a snapshot.
    pub fn import_bytes(&mut self, bytes: &[u8]) {
        let n = bytes.len().min(self.data.len());
        self.data[..n].copy_from_slice(&bytes[..n]);
    }

    /// Number of recorded descriptor/payload reads.
    #[must_use]
    pub fn read_count(&self) -> usize {
        self.reads.len()
    }

    /// Number of control stores (shared counters for multi-handle maps).
    #[must_use]
    pub fn control_store_count(&self) -> usize {
        self.control_stores
    }

    /// Direct validate (for shared-storage handles).
    pub fn validate_range_public(
        &mut self,
        address: GuestAddress,
        length: u64,
        access: MemoryAccess,
    ) -> Result<(), MemoryError> {
        let idx = self.validates.len();
        self.validates.push(ValidateCall {
            address: address.raw(),
            length,
            access,
        });
        self.trace.push(MemoryTraceEvent::Validate {
            address: address.raw(),
            length,
            access,
        });
        if let Some((n, err)) = self.fault_on_validate {
            if idx == n {
                return Err(err);
            }
        }
        self.lookup(address.raw(), length, access)
    }

    /// Direct read (for shared-storage handles).
    pub fn read_bytes_public(
        &mut self,
        address: GuestAddress,
        output: &mut [u8],
    ) -> Result<(), MemoryError> {
        let idx = self.reads.len();
        self.reads.push(ReadCall {
            address: address.raw(),
            length: output.len(),
        });
        self.trace.push(MemoryTraceEvent::Read {
            address: address.raw(),
            length: output.len(),
        });
        if let Some((n, err)) = self.fault_on_read {
            if idx == n {
                return Err(err);
            }
        }
        self.lookup(address.raw(), output.len() as u64, MemoryAccess::Read)?;
        let s = address.raw() as usize;
        let e = s + output.len();
        if e > self.data.len() {
            return Err(MemoryError::OutOfRange);
        }
        output.copy_from_slice(&self.data[s..e]);
        Ok(())
    }

    /// Direct write (for shared-storage handles).
    pub fn write_bytes_public(
        &mut self,
        address: GuestAddress,
        input: &[u8],
    ) -> Result<(), MemoryError> {
        let idx = self.writes;
        self.writes += 1;
        self.write_log.push(WriteCall {
            address: address.raw(),
            bytes: input.to_vec(),
        });
        self.trace.push(MemoryTraceEvent::Write {
            address: address.raw(),
            bytes: input.to_vec(),
        });
        if let Some((n, err)) = self.fault_on_write {
            if idx == n {
                return Err(err);
            }
        }
        self.lookup(address.raw(), input.len() as u64, MemoryAccess::Write)?;
        let s = address.raw() as usize;
        let e = s + input.len();
        if e > self.data.len() {
            return Err(MemoryError::OutOfRange);
        }
        self.data[s..e].copy_from_slice(input);
        Ok(())
    }

    /// Coherent control load.
    pub fn load_le16_public(&mut self, address: GuestAddress) -> Result<u16, MemoryError> {
        let idx = self.control_loads;
        self.control_loads = self.control_loads.saturating_add(1);
        if let Some((n, err)) = self.fault_on_control_load {
            if idx == n {
                return Err(err);
            }
        }
        let mut b = [0u8; 2];
        self.read_bytes_public(address, &mut b)?;
        Ok(u16::from_le_bytes(b))
    }

    /// All-or-nothing control store (never tears).
    pub fn store_le16_public(
        &mut self,
        address: GuestAddress,
        value: u16,
    ) -> Result<(), MemoryError> {
        let bytes = value.to_le_bytes();
        self.validate_range_public(address, 2, MemoryAccess::Write)?;
        let idx = self.control_stores;
        self.control_stores = self.control_stores.saturating_add(1);
        if let Some((n, err)) = self.fault_on_control_store {
            if idx == n {
                return Err(err);
            }
        }
        let s = address.raw() as usize;
        let e = s + 2;
        if e > self.data.len() {
            return Err(MemoryError::OutOfRange);
        }
        self.data[s..e].copy_from_slice(&bytes);
        self.writes += 1;
        self.write_log.push(WriteCall {
            address: address.raw(),
            bytes: bytes.to_vec(),
        });
        self.trace.push(MemoryTraceEvent::Write {
            address: address.raw(),
            bytes: bytes.to_vec(),
        });
        Ok(())
    }

    fn lookup(&self, address: u64, length: u64, access: MemoryAccess) -> Result<(), MemoryError> {
        if length > 0 {
            let end = address.checked_add(length).ok_or(MemoryError::OutOfRange)?;
            if end as usize > self.data.len() {
                return Err(MemoryError::OutOfRange);
            }
        }
        for reg in &self.regions {
            if reg.contains(address, length) {
                if !reg.perms.allows(access) {
                    return Err(MemoryError::PermissionDenied);
                }
                return Ok(());
            }
        }
        Err(MemoryError::OutOfRange)
    }
}

/// Interior-mutable [`ByteMemory`] implementing [`GuestMemory`] for tests.
#[derive(Debug)]
pub struct ByteMemoryCell {
    inner: core::cell::RefCell<ByteMemory>,
}

impl ByteMemoryCell {
    /// New memory of `size` bytes with a fresh domain.
    #[must_use]
    pub fn new(size: usize) -> Self {
        Self {
            inner: core::cell::RefCell::new(ByteMemory::new(size)),
        }
    }

    /// New handle with an explicit domain (same domain for multi-handle tests).
    #[must_use]
    pub fn with_domain(size: usize, domain: MemoryDomainId) -> Self {
        Self {
            inner: core::cell::RefCell::new(ByteMemory::with_domain(size, domain)),
        }
    }

    /// Domain of the underlying map.
    #[must_use]
    pub fn domain_id(&self) -> MemoryDomainId {
        self.inner.borrow().domain
    }

    /// Mutate underlying storage.
    pub fn with_mut<R>(&self, f: impl FnOnce(&mut ByteMemory) -> R) -> R {
        f(&mut self.inner.borrow_mut())
    }

    /// Snapshot validates.
    #[must_use]
    pub fn validates(&self) -> Vec<ValidateCall> {
        self.inner.borrow().validates.clone()
    }

    /// Write count.
    #[must_use]
    pub fn write_count(&self) -> usize {
        self.inner.borrow().writes
    }

    /// Fail Nth validate via interior mutability.
    pub fn set_fault_on_validate(&self, index: usize, err: MemoryError) {
        self.inner.borrow_mut().fault_on_validate(index, err);
    }
    /// Fail Nth read.
    pub fn set_fault_on_read(&self, index: usize, err: MemoryError) {
        self.inner.borrow_mut().fault_on_read(index, err);
    }
    /// Fail Nth write.
    pub fn set_fault_on_write(&self, index: usize, err: MemoryError) {
        self.inner.borrow_mut().fault_on_write(index, err);
    }
    /// Snapshot write log.
    #[must_use]
    pub fn write_log(&self) -> Vec<WriteCall> {
        self.inner.borrow().write_log.clone()
    }
    /// Snapshot unified trace.
    #[must_use]
    pub fn trace(&self) -> Vec<MemoryTraceEvent> {
        self.inner.borrow().trace.clone()
    }
}

impl GuestMemory for ByteMemoryCell {
    fn domain_id(&self) -> MemoryDomainId {
        self.inner.borrow().domain
    }

    fn validate_range(
        &self,
        address: GuestAddress,
        length: u64,
        access: MemoryAccess,
    ) -> Result<(), MemoryError> {
        let mut inner = self.inner.borrow_mut();
        let idx = inner.validates.len();
        inner.validates.push(ValidateCall {
            address: address.raw(),
            length,
            access,
        });
        inner.trace.push(MemoryTraceEvent::Validate {
            address: address.raw(),
            length,
            access,
        });
        if let Some((n, err)) = inner.fault_on_validate {
            if idx == n {
                return Err(err);
            }
        }
        inner.lookup(address.raw(), length, access)
    }

    fn read_bytes(&self, address: GuestAddress, output: &mut [u8]) -> Result<(), MemoryError> {
        let mut inner = self.inner.borrow_mut();
        let idx = inner.reads.len();
        inner.reads.push(ReadCall {
            address: address.raw(),
            length: output.len(),
        });
        inner.trace.push(MemoryTraceEvent::Read {
            address: address.raw(),
            length: output.len(),
        });
        if let Some((n, err)) = inner.fault_on_read {
            if idx == n {
                return Err(err);
            }
        }
        inner.lookup(address.raw(), output.len() as u64, MemoryAccess::Read)?;
        let s = address.raw() as usize;
        let e = s + output.len();
        if e > inner.data.len() {
            return Err(MemoryError::OutOfRange);
        }
        output.copy_from_slice(&inner.data[s..e]);
        Ok(())
    }

    fn write_bytes(&mut self, address: GuestAddress, input: &[u8]) -> Result<(), MemoryError> {
        let mut inner = self.inner.borrow_mut();
        let idx = inner.writes;
        inner.writes += 1;
        inner.write_log.push(WriteCall {
            address: address.raw(),
            bytes: input.to_vec(),
        });
        inner.trace.push(MemoryTraceEvent::Write {
            address: address.raw(),
            bytes: input.to_vec(),
        });
        if let Some((n, err)) = inner.fault_on_write {
            if idx == n {
                return Err(err);
            }
        }
        inner.lookup(address.raw(), input.len() as u64, MemoryAccess::Write)?;
        let s = address.raw() as usize;
        let e = s + input.len();
        if e > inner.data.len() {
            return Err(MemoryError::OutOfRange);
        }
        inner.data[s..e].copy_from_slice(input);
        Ok(())
    }
}

impl QueueControlMemory for ByteMemoryCell {
    fn load_le16_control(&self, address: GuestAddress) -> Result<u16, MemoryError> {
        {
            let mut inner = self.inner.borrow_mut();
            let idx = inner.control_loads;
            inner.control_loads = inner.control_loads.saturating_add(1);
            if let Some((n, err)) = inner.fault_on_control_load {
                if idx == n {
                    return Err(err);
                }
            }
        }
        let mut b = [0u8; 2];
        self.read_bytes(address, &mut b)?;
        Ok(u16::from_le_bytes(b))
    }

    fn store_le16_control(&mut self, address: GuestAddress, value: u16) -> Result<(), MemoryError> {
        let bytes = value.to_le_bytes();
        self.validate_range(address, 2, MemoryAccess::Write)?;
        let mut inner = self.inner.borrow_mut();
        let idx = inner.control_stores;
        inner.control_stores = inner.control_stores.saturating_add(1);
        if let Some((n, err)) = inner.fault_on_control_store {
            if idx == n {
                // Guest-visible value unchanged on Err.
                return Err(err);
            }
        }
        let s = address.raw() as usize;
        let e = s + 2;
        if e > inner.data.len() {
            return Err(MemoryError::OutOfRange);
        }
        inner.data[s..e].copy_from_slice(&bytes);
        inner.writes += 1;
        inner.write_log.push(WriteCall {
            address: address.raw(),
            bytes: bytes.to_vec(),
        });
        inner.trace.push(MemoryTraceEvent::Write {
            address: address.raw(),
            bytes: bytes.to_vec(),
        });
        Ok(())
    }
}

impl ByteMemoryCell {
    /// Fail Nth control store (0-based).
    pub fn set_fault_on_control_store(&self, index: usize, err: MemoryError) {
        self.inner.borrow_mut().fault_on_control_store(index, err);
    }

    /// Fail Nth control load (0-based).
    pub fn set_fault_on_control_load(&self, index: usize, err: MemoryError) {
        self.inner.borrow_mut().fault_on_control_load(index, err);
    }

    /// Control store count.
    #[must_use]
    pub fn control_store_count(&self) -> usize {
        self.inner.borrow().control_stores
    }

    /// Clear control-store fault injection.
    pub fn clear_control_store_fault(&self) {
        self.inner.borrow_mut().clear_control_store_fault();
    }

    /// Read call count.
    #[must_use]
    pub fn read_count(&self) -> usize {
        self.inner.borrow().read_count()
    }
}
