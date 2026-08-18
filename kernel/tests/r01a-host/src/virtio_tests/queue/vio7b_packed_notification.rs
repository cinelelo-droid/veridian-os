//! VIO-7B locked notification-suppression regressions: device-side packed
//! notification decisions over the driver event-suppression structure
//! (Enable / Disable / Descriptor + `VIRTIO_F_EVENT_IDX`, wrap-aware).
//!
//! The driver event structure is device-**read** memory; these tests write it as
//! the driver would and assert the device's `should_notify_driver` decision,
//! including fail-open behaviour on driver-side wire garbage and exact
//! proof/authority errors.

use crate::virtio::core::{
    DeviceStatusMachine, FeatureNegotiation, FeatureSet, FeatureValidationPolicy, GuestAddress,
    GuestMemory, MemoryAccess, MemoryDomainId, MemoryError, VIRTIO_F_EVENT_IDX,
    VIRTIO_F_RING_PACKED, VIRTIO_F_VERSION_1,
};
use crate::virtio::queue::packed::{
    should_notify_driver, PackedEventError, PackedQueue, PackedQueueAddresses, PackedQueueConfig,
    PackedQueueSize, PackedRingError, PackedRingPosition, PackedWrapCounter, PACKED_MAX_QUEUE_SIZE,
};

// ---------------------------------------------------------------------------
// Test memory (per-byte permissions).
// ---------------------------------------------------------------------------

const P_READ: u8 = 1;
const P_WRITE: u8 = 2;

struct Mem {
    data: Vec<u8>,
    perms: Vec<u8>,
    domain: MemoryDomainId,
}

impl Mem {
    fn new(size: usize) -> Self {
        Self {
            data: vec![0u8; size],
            perms: vec![0u8; size],
            domain: MemoryDomainId::allocate().unwrap(),
        }
    }
    fn allow_rw(&mut self, s: u64, e: u64) {
        for i in s as usize..(e as usize).min(self.perms.len()) {
            self.perms[i] = P_READ | P_WRITE;
        }
    }
    fn allow_ro(&mut self, s: u64, e: u64) {
        for i in s as usize..(e as usize).min(self.perms.len()) {
            self.perms[i] = P_READ;
        }
    }
    fn put(&mut self, addr: u64, bytes: &[u8]) {
        let s = addr as usize;
        self.data[s..s + bytes.len()].copy_from_slice(bytes);
        for i in s..s + bytes.len() {
            self.perms[i] = P_READ | P_WRITE;
        }
    }
}

impl GuestMemory for Mem {
    fn domain_id(&self) -> MemoryDomainId {
        self.domain
    }
    fn validate_range(
        &self,
        address: GuestAddress,
        length: u64,
        access: MemoryAccess,
    ) -> Result<(), MemoryError> {
        let s = address.raw() as usize;
        let e = s
            .checked_add(length as usize)
            .ok_or(MemoryError::OutOfRange)?;
        if e > self.data.len() {
            return Err(MemoryError::OutOfRange);
        }
        for i in s..e {
            let p = self.perms[i];
            if p == 0 {
                return Err(MemoryError::OutOfRange);
            }
            if access.needs_read() && p & P_READ == 0 {
                return Err(MemoryError::PermissionDenied);
            }
            if access.needs_write() && p & P_WRITE == 0 {
                return Err(MemoryError::PermissionDenied);
            }
        }
        Ok(())
    }
    fn read_bytes(&self, address: GuestAddress, output: &mut [u8]) -> Result<(), MemoryError> {
        let s = address.raw() as usize;
        let e = s.checked_add(output.len()).ok_or(MemoryError::OutOfRange)?;
        if e > self.data.len() {
            return Err(MemoryError::OutOfRange);
        }
        for i in s..e {
            if self.perms[i] & P_READ == 0 {
                return Err(MemoryError::PermissionDenied);
            }
        }
        output.copy_from_slice(&self.data[s..e]);
        Ok(())
    }
    fn write_bytes(&mut self, address: GuestAddress, input: &[u8]) -> Result<(), MemoryError> {
        let s = address.raw() as usize;
        let e = s.checked_add(input.len()).ok_or(MemoryError::OutOfRange)?;
        if e > self.data.len() {
            return Err(MemoryError::OutOfRange);
        }
        for i in s..e {
            if self.perms[i] & P_WRITE == 0 {
                return Err(MemoryError::PermissionDenied);
            }
        }
        self.data[s..e].copy_from_slice(input);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Helpers.
// ---------------------------------------------------------------------------

const DESC_BASE: u64 = 0x1000;
const DRIVER_EVENT: u64 = 0x4000;
const DEVICE_EVENT: u64 = 0x5000;
const PAYLOAD: u64 = 0x1_0000;
const MEM_SIZE: usize = 0x2_0000;

const MODE_ENABLE: u16 = 0;
const MODE_DISABLE: u16 = 1;
const MODE_DESCRIPTOR: u16 = 2;
const WRAP_BIT: u16 = 1 << 15;

fn std_addrs() -> PackedQueueAddresses {
    PackedQueueAddresses {
        descriptor_ring: GuestAddress::new(DESC_BASE),
        driver_event: GuestAddress::new(DRIVER_EVENT),
        device_event: GuestAddress::new(DEVICE_EVENT),
    }
}

fn prepare(mem: &mut Mem, size: u16) {
    mem.allow_rw(DESC_BASE, DESC_BASE + 16 * u64::from(size));
    mem.allow_ro(DRIVER_EVENT, DRIVER_EVENT + 4);
    mem.allow_rw(DEVICE_EVENT, DEVICE_EVENT + 4);
    mem.allow_rw(PAYLOAD, PAYLOAD + 0x4000);
}

fn permissive_policy() -> FeatureValidationPolicy {
    FeatureValidationPolicy {
        reject_packed_until_supported: false,
        require_version_1_for_modern: true,
    }
}

fn negotiate_with(st: &DeviceStatusMachine, event_idx: bool, packed: bool) -> FeatureNegotiation {
    let mut offered = FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap();
    if packed {
        offered = offered.with_bit(VIRTIO_F_RING_PACKED).unwrap();
    }
    if event_idx {
        offered = offered.with_bit(VIRTIO_F_EVENT_IDX).unwrap();
    }
    let mut neg =
        FeatureNegotiation::try_new(st.queue_owner(), offered, permissive_policy()).unwrap();
    neg.set_acknowledged(offered).unwrap();
    neg.accept_features_ok().unwrap();
    neg
}

fn activate(mem: &Mem, owner: crate::virtio::core::DeviceQueueOwner, size: u16) -> PackedQueue {
    let qsize = PackedQueueSize::new(size, PACKED_MAX_QUEUE_SIZE).unwrap();
    let mut q = PackedQueue::new_bound(owner);
    q.stage_config(PackedQueueConfig::new(qsize, std_addrs()))
        .unwrap();
    q.activate(mem).unwrap();
    q
}

struct NotifFixture {
    mem: Mem,
    queue: PackedQueue,
    neg: FeatureNegotiation,
}

fn notif_fixture(size: u16, event_idx: bool, packed: bool) -> NotifFixture {
    let st = DeviceStatusMachine::try_new().unwrap();
    let neg = negotiate_with(&st, event_idx, packed);
    let mut mem = Mem::new(MEM_SIZE);
    prepare(&mut mem, size);
    let queue = activate(&mem, st.queue_owner(), size);
    NotifFixture { mem, queue, neg }
}

/// Write the driver event-suppression structure (device reads it).
fn write_driver_event(mem: &mut Mem, desc_event: u16, flags: u16) {
    mem.put(DRIVER_EVENT, &desc_event.to_le_bytes());
    mem.put(DRIVER_EVENT + 2, &flags.to_le_bytes());
}

// ===========================================================================
// Mode decisions.
// ===========================================================================

#[test]
fn enable_mode_always_notifies() {
    let mut f = notif_fixture(8, false, true);
    write_driver_event(&mut f.mem, 0, MODE_ENABLE);
    let nf = f.neg.negotiated().unwrap();
    let a = f.queue.active().unwrap();
    let old = PackedRingPosition::initial();
    // Even over an empty interval, Enable notifies.
    assert_eq!(should_notify_driver(a, &f.mem, nf, old, old), Ok(true));
}

#[test]
fn disable_mode_never_notifies() {
    let mut f = notif_fixture(8, false, true);
    write_driver_event(&mut f.mem, 0, MODE_DISABLE);
    let nf = f.neg.negotiated().unwrap();
    let a = f.queue.active().unwrap();
    let old = PackedRingPosition::initial();
    let new = old.advance(a.size(), 3).unwrap();
    assert_eq!(should_notify_driver(a, &f.mem, nf, old, new), Ok(false));
}

#[test]
fn descriptor_mode_notifies_iff_event_in_used_interval() {
    let mut f = notif_fixture(8, true, true); // EVENT_IDX + RING_PACKED
    let nf = f.neg.negotiated().unwrap();
    let a = f.queue.active().unwrap();
    let size = a.size();
    let old = PackedRingPosition::initial(); // (0, w1)
    let new = old.advance(size, 3).unwrap(); // (3, w1): used offsets 1,2,3

    // Event at offset 2, wrap One => inside (0, 3].
    write_driver_event(&mut f.mem, 2 | WRAP_BIT, MODE_DESCRIPTOR);
    assert_eq!(should_notify_driver(a, &f.mem, nf, old, new), Ok(true));

    // Event at offset 5 => beyond new.
    write_driver_event(&mut f.mem, 5 | WRAP_BIT, MODE_DESCRIPTOR);
    assert_eq!(should_notify_driver(a, &f.mem, nf, old, new), Ok(false));

    // Event at the old cursor (offset 0) => not newly used.
    write_driver_event(&mut f.mem, WRAP_BIT, MODE_DESCRIPTOR);
    assert_eq!(should_notify_driver(a, &f.mem, nf, old, new), Ok(false));
}

#[test]
fn descriptor_mode_empty_interval_does_not_notify() {
    let mut f = notif_fixture(8, true, true);
    let nf = f.neg.negotiated().unwrap();
    let a = f.queue.active().unwrap();
    let p = PackedRingPosition::initial();
    write_driver_event(&mut f.mem, 1 | WRAP_BIT, MODE_DESCRIPTOR);
    assert_eq!(should_notify_driver(a, &f.mem, nf, p, p), Ok(false));
}

#[test]
fn descriptor_mode_is_wrap_aware_across_a_lap() {
    let mut f = notif_fixture(4, true, true);
    let nf = f.neg.negotiated().unwrap();
    let a = f.queue.active().unwrap();
    let size = a.size();
    let old = PackedRingPosition::initial().advance(size, 3).unwrap(); // (3, w1)
    let new = old.advance(size, 2).unwrap(); // (1, w0)
    assert_eq!(new.wrap(), PackedWrapCounter::Zero);

    // Event at (0, w0): wrap Zero (bit15 clear) => newly used this lap.
    write_driver_event(&mut f.mem, 0, MODE_DESCRIPTOR);
    assert_eq!(should_notify_driver(a, &f.mem, nf, old, new), Ok(true));

    // Event at (0, w1): the previous lap (bit15 set) => not this interval.
    write_driver_event(&mut f.mem, WRAP_BIT, MODE_DESCRIPTOR);
    assert_eq!(should_notify_driver(a, &f.mem, nf, old, new), Ok(false));
}

// ===========================================================================
// Fail-open on driver-side garbage.
// ===========================================================================

#[test]
fn reserved_mode_fails_open() {
    let mut f = notif_fixture(8, true, true);
    write_driver_event(&mut f.mem, 0, 3); // mode 3 = reserved
    let nf = f.neg.negotiated().unwrap();
    let a = f.queue.active().unwrap();
    let old = PackedRingPosition::initial();
    let new = old.advance(a.size(), 1).unwrap();
    assert_eq!(should_notify_driver(a, &f.mem, nf, old, new), Ok(true));
}

#[test]
fn reserved_flag_bits_fail_open() {
    let mut f = notif_fixture(8, true, true);
    write_driver_event(&mut f.mem, 0, 1 << 2); // reserved high flag bit
    let nf = f.neg.negotiated().unwrap();
    let a = f.queue.active().unwrap();
    let old = PackedRingPosition::initial();
    let new = old.advance(a.size(), 1).unwrap();
    assert_eq!(should_notify_driver(a, &f.mem, nf, old, new), Ok(true));
}

#[test]
fn out_of_bounds_offset_fails_open() {
    let mut f = notif_fixture(8, true, true);
    write_driver_event(&mut f.mem, 100 | WRAP_BIT, MODE_DESCRIPTOR); // offset 100 >= size 8
    let nf = f.neg.negotiated().unwrap();
    let a = f.queue.active().unwrap();
    let old = PackedRingPosition::initial();
    let new = old.advance(a.size(), 1).unwrap();
    assert_eq!(should_notify_driver(a, &f.mem, nf, old, new), Ok(true));
}

// ===========================================================================
// Proof / authority errors (propagated, not fail-open).
// ===========================================================================

#[test]
fn descriptor_mode_requires_event_idx() {
    let mut f = notif_fixture(8, false, true); // RING_PACKED, NO EVENT_IDX
    write_driver_event(&mut f.mem, 2 | WRAP_BIT, MODE_DESCRIPTOR);
    let nf = f.neg.negotiated().unwrap();
    let a = f.queue.active().unwrap();
    let old = PackedRingPosition::initial();
    let new = old.advance(a.size(), 1).unwrap();
    assert_eq!(
        should_notify_driver(a, &f.mem, nf, old, new),
        Err(PackedRingError::Event(PackedEventError::MissingEventIdx))
    );
}

#[test]
fn split_proof_rejected() {
    let mut f = notif_fixture(8, true, false); // NO RING_PACKED
    write_driver_event(&mut f.mem, 0, MODE_ENABLE);
    let nf = f.neg.negotiated().unwrap();
    let a = f.queue.active().unwrap();
    let old = PackedRingPosition::initial();
    let new = old.advance(a.size(), 1).unwrap();
    assert_eq!(
        should_notify_driver(a, &f.mem, nf, old, new),
        Err(PackedRingError::Event(PackedEventError::NotPackedFormat))
    );
}

#[test]
fn foreign_memory_domain_rejected() {
    let mut f = notif_fixture(8, true, true);
    write_driver_event(&mut f.mem, 0, MODE_ENABLE);
    let nf = f.neg.negotiated().unwrap();
    let a = f.queue.active().unwrap();
    let mut foreign = Mem::new(MEM_SIZE);
    prepare(&mut foreign, 8); // different domain id
    let old = PackedRingPosition::initial();
    let new = old.advance(a.size(), 1).unwrap();
    assert!(matches!(
        should_notify_driver(a, &foreign, nf, old, new),
        Err(PackedRingError::MemoryDomainMismatch { .. })
    ));
}
