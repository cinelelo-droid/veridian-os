//! VIO-7B locked completion regressions: transactional packed chain completion
//! with head-last used publication (VIO-INV-080), device ring / `next_used`
//! progress, lease release, and the full completion authority matrix.
//!
//! These tests exercise the VIO-7B write side end to end against a per-byte
//! permission guest memory that records the exact order of device writes, so the
//! head-last ordering invariant is asserted observationally (the head descriptor
//! is the last slot the device touches).

use std::cell::RefCell;
use std::rc::Rc;

use crate::virtio::core::{
    DeviceStatus, DeviceStatusMachine, FeatureNegotiation, FeatureSet, FeatureValidationPolicy,
    GuestAddress, GuestMemory, MemoryAccess, MemoryDomainId, MemoryError, ACKNOWLEDGE, DRIVER,
    DRIVER_OK, FEATURES_OK, VIRTIO_F_INDIRECT_DESC, VIRTIO_F_RING_PACKED, VIRTIO_F_VERSION_1,
};
use crate::virtio::queue::packed::{
    encode_packed_descriptor, NopPackedQueueMemoryOrdering, PackedAcquireOutcome,
    PackedChainLimits, PackedChainScratch, PackedCompletionError, PackedDescriptorSlot,
    PackedIntervalSlot, PackedQueue, PackedQueueAddresses, PackedQueueConfig, PackedQueueSize,
    PackedRingPosition, PackedWrapCounter, RecordingPackedQueueMemoryOrdering, PACKED_DESC_F_AVAIL,
    PACKED_DESC_F_INDIRECT, PACKED_DESC_F_NEXT, PACKED_DESC_F_USED, PACKED_DESC_F_WRITE,
    PACKED_MAX_QUEUE_SIZE,
};

// ---------------------------------------------------------------------------
// Test memory: per-byte permissions + ordered write-address log.
// ---------------------------------------------------------------------------

const P_READ: u8 = 1;
const P_WRITE: u8 = 2;

struct Mem {
    data: Vec<u8>,
    perms: Vec<u8>,
    domain: MemoryDomainId,
    write_log: Rc<RefCell<Vec<u64>>>,
}

impl Mem {
    fn new(size: usize) -> Self {
        Self {
            data: vec![0u8; size],
            perms: vec![0u8; size],
            domain: MemoryDomainId::allocate().unwrap(),
            write_log: Rc::new(RefCell::new(Vec::new())),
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
    fn log(&self) -> Vec<u64> {
        self.write_log.borrow().clone()
    }
    fn clear_log(&self) {
        self.write_log.borrow_mut().clear();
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
        self.write_log.borrow_mut().push(address.raw());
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
const TABLE: u64 = 0x1_8000;
const MEM_SIZE: usize = 0x2_0000;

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
    mem.allow_ro(TABLE, TABLE + 0x100);
}

fn permissive_policy() -> FeatureValidationPolicy {
    FeatureValidationPolicy {
        reject_packed_until_supported: false,
        require_version_1_for_modern: true,
    }
}

/// Negotiate packed + indirect (the common case for completion tests).
fn negotiate_packed(st: &DeviceStatusMachine) -> FeatureNegotiation {
    let offered = FeatureSet::empty()
        .with_bit(VIRTIO_F_VERSION_1)
        .unwrap()
        .with_bit(VIRTIO_F_RING_PACKED)
        .unwrap()
        .with_bit(VIRTIO_F_INDIRECT_DESC)
        .unwrap();
    let mut neg =
        FeatureNegotiation::try_new(st.queue_owner(), offered, permissive_policy()).unwrap();
    neg.set_acknowledged(offered).unwrap();
    neg.accept_features_ok().unwrap();
    neg
}

fn st_drive_operational(st: &mut DeviceStatusMachine, neg: &FeatureNegotiation) {
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
        .unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
        .unwrap();
    let proof = neg.negotiated().unwrap();
    st.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
        Some(proof),
    )
    .unwrap();
    st.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK),
        None,
    )
    .unwrap();
}

fn make_operational<'s, 'f>(
    st: &'s mut DeviceStatusMachine,
    neg: &'f FeatureNegotiation,
) -> crate::virtio::core::OperationalDevice<'s, 'f> {
    if !st.status().is_driver_ok() {
        st_drive_operational(st, neg);
    }
    st.operational(neg.negotiated().unwrap()).unwrap()
}

fn activate(mem: &Mem, owner: crate::virtio::core::DeviceQueueOwner, size: u16) -> PackedQueue {
    let qsize = PackedQueueSize::new(size, PACKED_MAX_QUEUE_SIZE).unwrap();
    let mut q = PackedQueue::new_bound(owner);
    q.stage_config(PackedQueueConfig::new(qsize, std_addrs()))
        .unwrap();
    q.activate(mem).unwrap();
    q
}

/// Descriptor published as Available at the device's initial wrap (`One`).
fn avail_desc(addr: u64, len: u32, id: u16, extra: u16) -> [u8; 16] {
    encode_packed_descriptor(addr, len, id, extra | PACKED_DESC_F_AVAIL)
}

fn publish_single(mem: &mut Mem) {
    // One device-writable buffer, id 7, 16 bytes.
    mem.put(DESC_BASE, &avail_desc(PAYLOAD, 16, 7, PACKED_DESC_F_WRITE));
}

fn publish_two(mem: &mut Mem) {
    // Head (readable, NEXT) -> tail (writable). Significant id = tail's id (9).
    mem.put(DESC_BASE, &avail_desc(PAYLOAD, 8, 1, PACKED_DESC_F_NEXT));
    mem.put(
        DESC_BASE + 16,
        &avail_desc(PAYLOAD + 0x100, 24, 9, PACKED_DESC_F_WRITE),
    );
}

fn publish_indirect(mem: &mut Mem) {
    // Outer descriptor: INDIRECT (no NEXT, no WRITE), id 5, table of 2 entries.
    mem.put(
        DESC_BASE,
        &encode_packed_descriptor(TABLE, 32, 5, PACKED_DESC_F_INDIRECT | PACKED_DESC_F_AVAIL),
    );
    // Table entry 0: device-readable (flags 0); entry 1: device-writable (WRITE).
    mem.put(TABLE, &encode_packed_descriptor(PAYLOAD, 8, 0, 0));
    mem.put(
        TABLE + 16,
        &encode_packed_descriptor(PAYLOAD + 0x100, 16, 0, PACKED_DESC_F_WRITE),
    );
}

fn scratch_pair(
    cap: usize,
) -> (
    Vec<PackedDescriptorSlot>,
    Vec<PackedIntervalSlot>,
    Vec<PackedIntervalSlot>,
) {
    (
        vec![PackedDescriptorSlot::empty(); cap],
        vec![PackedIntervalSlot::default(); cap],
        vec![PackedIntervalSlot::default(); cap * 2],
    )
}

struct Fixture {
    st: DeviceStatusMachine,
    neg: FeatureNegotiation,
    mem: Mem,
    queue: PackedQueue,
}

fn fixture(size: u16, publish: fn(&mut Mem)) -> Fixture {
    let st = DeviceStatusMachine::try_new().unwrap();
    let neg = negotiate_packed(&st);
    let mut mem = Mem::new(MEM_SIZE);
    prepare(&mut mem, size);
    publish(&mut mem);
    let queue = activate(&mem, st.queue_owner(), size);
    Fixture {
        st,
        neg,
        mem,
        queue,
    }
}

// Slot field readers (descriptor wire layout: addr@0, len@8, id@12, flags@14).
fn slot_flags(mem: &Mem, off: u16) -> u16 {
    let mut b = [0u8; 2];
    mem.read_bytes(
        GuestAddress::new(DESC_BASE + 16 * u64::from(off) + 14),
        &mut b,
    )
    .unwrap();
    u16::from_le_bytes(b)
}
fn slot_len(mem: &Mem, off: u16) -> u32 {
    let mut b = [0u8; 4];
    mem.read_bytes(
        GuestAddress::new(DESC_BASE + 16 * u64::from(off) + 8),
        &mut b,
    )
    .unwrap();
    u32::from_le_bytes(b)
}
fn slot_id(mem: &Mem, off: u16) -> u16 {
    let mut b = [0u8; 2];
    mem.read_bytes(
        GuestAddress::new(DESC_BASE + 16 * u64::from(off) + 12),
        &mut b,
    )
    .unwrap();
    u16::from_le_bytes(b)
}

const USED_MARK_ONE: u16 = PACKED_DESC_F_AVAIL | PACKED_DESC_F_USED;

// ===========================================================================
// Happy path: single, multi (head-last), indirect.
// ===========================================================================

#[test]
fn complete_single_chain_writes_len_id_and_used_mark() {
    let mut f = fixture(4, publish_single);
    let op = make_operational(&mut f.st, &f.neg);
    let ord = NopPackedQueueMemoryOrdering;
    let done = {
        let a = f.queue.active_mut().unwrap();
        let (mut s0, mut i0, mut e0) = scratch_pair(4);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        let lease = match a
            .acquire_next(
                &op,
                &f.mem,
                PackedChainLimits::for_queue(4).unwrap(),
                &mut scratch,
                &ord,
            )
            .unwrap()
        {
            PackedAcquireOutcome::Acquired(l) => l,
            PackedAcquireOutcome::Empty => panic!("descriptor was published"),
        };
        assert_eq!(lease.descriptor_count(), 1);
        lease.complete(&op, &mut f.mem, &ord, 10).unwrap()
    };

    // Write-back recorded on the head descriptor.
    assert_eq!(done.bytes_written(), 10);
    assert_eq!(done.buffer_id(), 7);
    assert_eq!(done.ring_len(), 1);
    assert!(!done.indirect());
    assert_eq!(slot_len(&f.mem, 0), 10);
    assert_eq!(slot_id(&f.mem, 0), 7);
    // Used mark: AVAIL == USED == wrap One (preserve WRITE bit).
    assert_eq!(slot_flags(&f.mem, 0), USED_MARK_ONE | PACKED_DESC_F_WRITE);

    // Cursors advanced by one; used == available; lease released.
    let a = f.queue.active().unwrap();
    assert_eq!(done.used_before(), PackedRingPosition::initial());
    assert_eq!(done.used_after(), a.next_available());
    assert_eq!(a.next_available().offset(), 1);
    assert_eq!(a.next_available().wrap(), PackedWrapCounter::One);
    assert_eq!(a.next_used(), a.next_available());
    assert!(a.runtime().in_flight().is_none());
}

#[test]
fn complete_multi_chain_marks_secondaries_before_head() {
    let mut f = fixture(4, publish_two);
    let op = make_operational(&mut f.st, &f.neg);
    let ord = NopPackedQueueMemoryOrdering;
    f.mem.clear_log();
    let done = {
        let a = f.queue.active_mut().unwrap();
        let (mut s0, mut i0, mut e0) = scratch_pair(4);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        let lease = match a
            .acquire_next(
                &op,
                &f.mem,
                PackedChainLimits::for_queue(4).unwrap(),
                &mut scratch,
                &ord,
            )
            .unwrap()
        {
            PackedAcquireOutcome::Acquired(l) => l,
            PackedAcquireOutcome::Empty => panic!("descriptors were published"),
        };
        assert_eq!(lease.descriptor_count(), 2);
        lease.complete(&op, &mut f.mem, &ord, 20).unwrap()
    };

    assert_eq!(done.ring_len(), 2);
    assert_eq!(done.buffer_id(), 9, "significant id is the tail's id");

    // VIO-INV-080 head-last: every write to the head slot (slot 0) happens AFTER
    // every write to the secondary slot (slot 1).
    let log = f.mem.log();
    let head_lo = DESC_BASE;
    let head_hi = DESC_BASE + 16;
    let sec_lo = DESC_BASE + 16;
    let sec_hi = DESC_BASE + 32;
    let last_secondary = log
        .iter()
        .enumerate()
        .filter(|(_, a)| **a >= sec_lo && **a < sec_hi)
        .map(|(i, _)| i)
        .max()
        .expect("secondary slot was written");
    let first_head = log
        .iter()
        .enumerate()
        .filter(|(_, a)| **a >= head_lo && **a < head_hi)
        .map(|(i, _)| i)
        .min()
        .expect("head slot was written");
    assert!(
        first_head > last_secondary,
        "head write ({first_head}) must follow the last secondary write ({last_secondary}); log={log:?}"
    );

    // Both slots carry the used mark; head preserves NEXT, tail preserves WRITE.
    assert_eq!(slot_flags(&f.mem, 0), USED_MARK_ONE | PACKED_DESC_F_NEXT);
    assert_eq!(slot_flags(&f.mem, 1), USED_MARK_ONE | PACKED_DESC_F_WRITE);
    assert_eq!(slot_len(&f.mem, 0), 20);
    assert_eq!(slot_id(&f.mem, 0), 9);

    let a = f.queue.active().unwrap();
    assert_eq!(a.next_available().offset(), 2);
    assert_eq!(a.next_used(), a.next_available());
}

#[test]
fn complete_indirect_chain_advances_by_one_slot() {
    let mut f = fixture(4, publish_indirect);
    let op = make_operational(&mut f.st, &f.neg);
    let ord = NopPackedQueueMemoryOrdering;
    let done = {
        let a = f.queue.active_mut().unwrap();
        let (mut s0, mut i0, mut e0) = scratch_pair(4);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        let lease = match a
            .acquire_next(
                &op,
                &f.mem,
                PackedChainLimits::for_queue(4).unwrap(),
                &mut scratch,
                &ord,
            )
            .unwrap()
        {
            PackedAcquireOutcome::Acquired(l) => l,
            PackedAcquireOutcome::Empty => panic!("indirect descriptor was published"),
        };
        assert_eq!(lease.descriptor_count(), 2, "two table entries");
        lease.complete(&op, &mut f.mem, &ord, 12).unwrap()
    };

    // Indirect: one ring slot; table entries carry no publication bits.
    assert!(done.indirect());
    assert_eq!(done.ring_len(), 1);
    assert_eq!(done.buffer_id(), 5, "outer descriptor id");
    // Head keeps INDIRECT and gains the used mark.
    assert_eq!(
        slot_flags(&f.mem, 0),
        USED_MARK_ONE | PACKED_DESC_F_INDIRECT
    );
    assert_eq!(slot_len(&f.mem, 0), 12);
    assert_eq!(slot_id(&f.mem, 0), 5);
    // Cursor advanced by exactly one physical slot.
    let a = f.queue.active().unwrap();
    assert_eq!(a.next_available().offset(), 1);
    assert_eq!(a.next_used(), a.next_available());
}

#[test]
fn complete_records_release_fence_before_head_publication() {
    let mut f = fixture(4, publish_two);
    let op = make_operational(&mut f.st, &f.neg);
    let ord = RecordingPackedQueueMemoryOrdering::new();
    let _ = {
        let a = f.queue.active_mut().unwrap();
        let (mut s0, mut i0, mut e0) = scratch_pair(4);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        let lease = match a
            .acquire_next(
                &op,
                &f.mem,
                PackedChainLimits::for_queue(4).unwrap(),
                &mut scratch,
                &ord,
            )
            .unwrap()
        {
            PackedAcquireOutcome::Acquired(l) => l,
            PackedAcquireOutcome::Empty => panic!("published"),
        };
        lease.complete(&op, &mut f.mem, &ord, 4).unwrap()
    };
    // Acquisition records one acquire barrier; completion records one release
    // fence (secondaries -> head).
    assert_eq!(ord.acquire_count(), 1);
    assert_eq!(ord.release_count(), 1);
}

// ===========================================================================
// Wrap-counter transitions across a lap.
// ===========================================================================

#[test]
fn completion_toggles_wrap_and_matches_used_mark_per_lap() {
    // size = 2 so a single completion of a 1-slot chain crosses a lap boundary
    // on the second round.
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = negotiate_packed(&st);
    let mut mem = Mem::new(MEM_SIZE);
    prepare(&mut mem, 2);
    // Round 1, slot 0, wrap One.
    mem.put(DESC_BASE, &avail_desc(PAYLOAD, 16, 1, PACKED_DESC_F_WRITE));
    let mut queue = activate(&mem, st.queue_owner(), 2);
    let op = make_operational(&mut st, &neg);

    // Complete slot 0 -> cursor (1, w1).
    let d1 = {
        let a = queue.active_mut().unwrap();
        let (mut s0, mut i0, mut e0) = scratch_pair(2);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        let lease = match a
            .acquire_next(
                &op,
                &mem,
                PackedChainLimits::for_queue(2).unwrap(),
                &mut scratch,
                &NopPackedQueueMemoryOrdering,
            )
            .unwrap()
        {
            PackedAcquireOutcome::Acquired(l) => l,
            PackedAcquireOutcome::Empty => panic!("slot0 published"),
        };
        lease
            .complete(&op, &mut mem, &NopPackedQueueMemoryOrdering, 3)
            .unwrap()
    };
    assert_eq!(d1.used_after().offset(), 1);
    assert_eq!(d1.used_after().wrap(), PackedWrapCounter::One);
    assert_eq!(slot_flags(&mem, 0), USED_MARK_ONE | PACKED_DESC_F_WRITE);

    // Round 2, slot 1, wrap One -> cursor wraps to (0, w0).
    mem.put(
        DESC_BASE + 16,
        &avail_desc(PAYLOAD, 16, 2, PACKED_DESC_F_WRITE),
    );
    let d2 = {
        let a = queue.active_mut().unwrap();
        let (mut s0, mut i0, mut e0) = scratch_pair(2);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        let lease = match a
            .acquire_next(
                &op,
                &mem,
                PackedChainLimits::for_queue(2).unwrap(),
                &mut scratch,
                &NopPackedQueueMemoryOrdering,
            )
            .unwrap()
        {
            PackedAcquireOutcome::Acquired(l) => l,
            PackedAcquireOutcome::Empty => panic!("slot1 published"),
        };
        lease
            .complete(&op, &mut mem, &NopPackedQueueMemoryOrdering, 5)
            .unwrap()
    };
    assert_eq!(d2.used_after().offset(), 0);
    assert_eq!(
        d2.used_after().wrap(),
        PackedWrapCounter::Zero,
        "wrap toggled"
    );
    assert_eq!(slot_flags(&mem, 1), USED_MARK_ONE | PACKED_DESC_F_WRITE);

    // Round 3, slot 0 again but now at wrap Zero: driver publishes AVAIL=0/USED=1.
    mem.put(
        DESC_BASE,
        &encode_packed_descriptor(PAYLOAD, 16, 3, PACKED_DESC_F_USED | PACKED_DESC_F_WRITE),
    );
    let d3 = {
        let a = queue.active_mut().unwrap();
        let (mut s0, mut i0, mut e0) = scratch_pair(2);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        let lease = match a
            .acquire_next(
                &op,
                &mem,
                PackedChainLimits::for_queue(2).unwrap(),
                &mut scratch,
                &NopPackedQueueMemoryOrdering,
            )
            .unwrap()
        {
            PackedAcquireOutcome::Acquired(l) => l,
            PackedAcquireOutcome::Empty => panic!("slot0 (wrap0) published"),
        };
        lease
            .complete(&op, &mut mem, &NopPackedQueueMemoryOrdering, 6)
            .unwrap()
    };
    // Used mark at wrap Zero clears BOTH AVAIL and USED bits (== wrap counter 0).
    assert_eq!(slot_flags(&mem, 0), PACKED_DESC_F_WRITE);
    assert_eq!(d3.used_after().offset(), 1);
    assert_eq!(d3.used_after().wrap(), PackedWrapCounter::Zero);

    let a = queue.active().unwrap();
    assert_eq!(a.next_available(), d3.used_after());
    assert_eq!(a.next_used(), d3.used_after());
}

// ===========================================================================
// Authority + capacity matrix (all fail-closed, no guest writes, cursor intact).
// ===========================================================================

fn acquire_one<'q, 's, 'b: 's>(
    queue: &'q mut PackedQueue,
    op: &crate::virtio::core::OperationalDevice<'_, '_>,
    mem: &Mem,
    scratch: &'s mut PackedChainScratch<'b>,
) -> crate::virtio::queue::packed::PackedChainLease<'q, 's, 'b> {
    let a = queue.active_mut().unwrap();
    match a
        .acquire_next(
            op,
            mem,
            PackedChainLimits::for_queue(4).unwrap(),
            scratch,
            &NopPackedQueueMemoryOrdering,
        )
        .unwrap()
    {
        PackedAcquireOutcome::Acquired(l) => l,
        PackedAcquireOutcome::Empty => panic!("descriptor was published"),
    }
}

#[test]
fn complete_rejects_bytes_written_over_capacity() {
    let mut f = fixture(4, publish_single); // writable capacity = 16
    let op = make_operational(&mut f.st, &f.neg);
    f.mem.clear_log();
    {
        let (mut s0, mut i0, mut e0) = scratch_pair(4);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        let lease = acquire_one(&mut f.queue, &op, &f.mem, &mut scratch);
        let err = lease
            .complete(&op, &mut f.mem, &NopPackedQueueMemoryOrdering, 17)
            .expect_err("17 > writable capacity 16");
        assert_eq!(
            err,
            PackedCompletionError::UsedLenExceedsWritable {
                used_len: 17,
                capacity: 16
            }
        );
    }
    // Fail-closed: no guest writes, cursor unchanged, lease released.
    assert!(f.mem.log().is_empty());
    let a = f.queue.active().unwrap();
    assert_eq!(a.next_available(), PackedRingPosition::initial());
    assert!(a.runtime().in_flight().is_none());
}

#[test]
fn complete_rejects_foreign_device_proof() {
    let mut f = fixture(4, publish_single);
    let op = make_operational(&mut f.st, &f.neg);
    // Foreign device B.
    let mut st_b = DeviceStatusMachine::try_new().unwrap();
    let neg_b = negotiate_packed(&st_b);
    let op_b = make_operational(&mut st_b, &neg_b);
    {
        let (mut s0, mut i0, mut e0) = scratch_pair(4);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        let lease = acquire_one(&mut f.queue, &op, &f.mem, &mut scratch);
        let err = lease
            .complete(&op_b, &mut f.mem, &NopPackedQueueMemoryOrdering, 4)
            .expect_err("foreign device proof must be rejected");
        assert_eq!(err, PackedCompletionError::DeviceBindingMismatch);
    }
    let a = f.queue.active().unwrap();
    assert_eq!(a.next_available(), PackedRingPosition::initial());
}

#[test]
fn complete_rejects_stale_epoch_proof() {
    let mut f = fixture(4, publish_single);
    {
        let (mut s0, mut i0, mut e0) = scratch_pair(4);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        // Acquire under the current epoch; the proof's exclusive borrow of the
        // machine ends with this block (the lease does not hold the proof).
        let lease = {
            let op = make_operational(&mut f.st, &f.neg);
            acquire_one(&mut f.queue, &op, &f.mem, &mut scratch)
        };
        // Reset + renegotiate: same device, newer epoch.
        f.st.try_reset().unwrap();
        let neg_new = negotiate_packed(&f.st);
        let op_new = make_operational(&mut f.st, &neg_new);
        let err = lease
            .complete(&op_new, &mut f.mem, &NopPackedQueueMemoryOrdering, 4)
            .expect_err("post-reset proof is a stale epoch");
        assert_eq!(err, PackedCompletionError::EpochMismatch);
    }
    let a = f.queue.active().unwrap();
    assert_eq!(a.next_available(), PackedRingPosition::initial());
}

#[test]
fn complete_rejects_foreign_memory_domain() {
    let mut f = fixture(4, publish_single);
    let op = make_operational(&mut f.st, &f.neg);
    let mut foreign = Mem::new(MEM_SIZE);
    prepare(&mut foreign, 4); // same layout, DIFFERENT domain id
    {
        let (mut s0, mut i0, mut e0) = scratch_pair(4);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        let lease = acquire_one(&mut f.queue, &op, &f.mem, &mut scratch);
        let err = lease
            .complete(&op, &mut foreign, &NopPackedQueueMemoryOrdering, 4)
            .expect_err("foreign memory domain must be rejected");
        assert!(matches!(
            err,
            PackedCompletionError::MemoryDomainMismatch { .. }
        ));
    }
    let a = f.queue.active().unwrap();
    assert_eq!(a.next_available(), PackedRingPosition::initial());
}

#[test]
fn complete_capability_gate_is_true() {
    assert!(crate::virtio::queue::packed_queue_supported());
}
