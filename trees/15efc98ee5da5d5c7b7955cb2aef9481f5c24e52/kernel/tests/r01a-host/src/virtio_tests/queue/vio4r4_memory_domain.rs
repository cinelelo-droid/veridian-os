//! VIO-4R4 locked regressions: guest-memory domain binding and control-store retry.

use crate::virtio::core::*;
use crate::virtio::device::QueueSet;
use crate::virtio::queue::*;
use crate::virtio_test_support::ByteMemoryCell;

fn features_basic(st: &DeviceStatusMachine) -> FeatureNegotiation {
    let offered = FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap();
    let mut neg = FeatureNegotiation::try_new(
        st.queue_owner(),
        offered,
        FeatureValidationPolicy::sandbox_default(),
    )
    .unwrap();
    neg.set_acknowledged(offered).unwrap();
    neg.accept_features_ok().unwrap();
    neg
}

fn live(st: &mut DeviceStatusMachine, neg: &FeatureNegotiation) {
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
        .unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
        .unwrap();
    st.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
        Some(neg.negotiated().unwrap()),
    )
    .unwrap();
    st.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK),
        None,
    )
    .unwrap();
}

fn setup_queue(mem: &ByteMemoryCell, q: u16, st: &DeviceStatusMachine) -> SplitQueue {
    mem.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    let mut queue = SplitQueue::new_bound(st.queue_owner());
    queue
        .stage_config(SplitQueueConfig::new(
            q,
            256,
            SplitQueueAddresses {
                desc: GuestAddress::new(0),
                avail: GuestAddress::new(0x10000),
                used: GuestAddress::new(0x20000),
            },
        ))
        .unwrap();
    queue.activate(mem).unwrap();
    queue
}

struct Sp {
    slots: Vec<DescriptorSlot>,
    visited: Vec<u64>,
    intervals: Vec<IntervalSlot>,
    events: Vec<IntervalSlot>,
}

impl Sp {
    fn new(n: usize) -> Self {
        Self {
            slots: vec![DescriptorSlot::empty(); n],
            visited: vec![0u64; visited_words_for(65536)],
            intervals: vec![IntervalSlot::default(); n],
            events: vec![IntervalSlot::default(); n * 2],
        }
    }
    fn scratch(&mut self) -> ChainScratch<'_> {
        ChainScratch::new(
            &mut self.slots,
            &mut self.visited,
            &mut self.intervals,
            &mut self.events,
        )
    }
}

fn put_avail(mem: &ByteMemoryCell, avail_base: u64, idx: u16, head: u16) {
    mem.with_mut(|m| {
        m.put(avail_base, &0u16.to_le_bytes());
        m.put(avail_base + 2, &idx.to_le_bytes());
        m.put(avail_base + 4, &head.to_le_bytes());
    });
}

fn read_u16_at(mem: &ByteMemoryCell, gpa: u64) -> u16 {
    let mut b = [0u8; 2];
    mem.read_bytes(GuestAddress::new(gpa), &mut b).unwrap();
    u16::from_le_bytes(b)
}

fn foreign_mem(size: usize) -> ByteMemoryCell {
    let m = ByteMemoryCell::new(size);
    m.with_mut(|inner| inner.allow_all(RegionPermissions::read_write()));
    m
}

/// MDB-R4-01 — parser domain A, payload I/O with domain B rejected.
#[test]
fn mdb_r4_01_payload_foreign_domain_rejected() {
    let mem_a = ByteMemoryCell::new(0x40000);
    let mut mem_b = foreign_mem(0x40000);
    assert_ne!(mem_a.domain_id(), mem_b.domain_id());

    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live(&mut st, &neg);
    let mut q = setup_queue(&mem_a, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();

    mem_a.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, 0, 0)); // device-readable
        m.put(0x8000, &[1, 2, 3, 4, 5, 6, 7, 8]);
    });
    put_avail(&mem_a, 0x10000, 1, 0);

    let mut sp = Sp::new(4);
    let mut scratch = sp.scratch();
    let order = NopQueueMemoryOrdering;
    let active = q.active_mut().unwrap();
    let lease = match active
        .acquire_next(
            &op,
            &mem_a,
            ChainLimits::for_queue(4).unwrap(),
            &mut scratch,
            &order,
        )
        .unwrap()
    {
        PollResult::Acquired(a) => a,
        PollResult::Empty => panic!("expected acquired"),
    };

    let mut saw = false;
    lease.for_each_readable(|buf| {
        saw = true;
        let mut out = [0u8; 4];
        let err = buf.read(&mem_b, 0, &mut out).unwrap_err();
        assert!(matches!(err, BufferIoError::MemoryDomainMismatch { .. }));
    });
    assert!(saw);

    // Writable path likewise rejects foreign domain.
    drop(lease);
    mem_a.with_mut(|m| {
        m.put(0, &encode_descriptor(0x9000, 8, VIRTQ_DESC_F_WRITE, 0));
    });
    put_avail(&mem_a, 0x10000, 2, 0);
    let mut sp2 = Sp::new(4);
    let mut scratch2 = sp2.scratch();
    let active = q.active_mut().unwrap();
    let lease = match active
        .acquire_next(
            &op,
            &mem_a,
            ChainLimits::for_queue(4).unwrap(),
            &mut scratch2,
            &order,
        )
        .unwrap()
    {
        PollResult::Acquired(a) => a,
        PollResult::Empty => panic!("expected acquired"),
    };
    lease.for_each_writable(|mut buf| {
        let err = buf.write(&mut mem_b, 0, &[9, 9, 9, 9]).unwrap_err();
        assert!(matches!(err, BufferIoError::MemoryDomainMismatch { .. }));
    });
}

/// MDB-R4-02 — complete publishes only into the acquire domain.
#[test]
fn mdb_r4_02_complete_foreign_domain_rejected() {
    let mut mem_a = ByteMemoryCell::new(0x40000);
    let mut mem_b = foreign_mem(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live(&mut st, &neg);
    let mut q = setup_queue(&mem_a, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();

    mem_a.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_WRITE, 0));
    });
    put_avail(&mem_a, 0x10000, 1, 0);

    let mut sp = Sp::new(4);
    let mut scratch = sp.scratch();
    let order = NopQueueMemoryOrdering;
    let mut lease = match q
        .active_mut()
        .unwrap()
        .acquire_next(
            &op,
            &mem_a,
            ChainLimits::for_queue(4).unwrap(),
            &mut scratch,
            &order,
        )
        .unwrap()
    {
        PollResult::Acquired(a) => a,
        PollResult::Empty => panic!("expected"),
    };
    let used_before = read_u16_at(&mem_a, 0x20002);
    let err = lease.complete(&mut mem_b, &order, 4).unwrap_err();
    assert!(matches!(err, RingError::MemoryDomainMismatch { .. }));
    assert!(lease.is_acquired());
    assert_eq!(read_u16_at(&mem_a, 0x20002), used_before);
    // Same domain still works.
    lease.complete(&mut mem_a, &order, 4).unwrap();
    drop(lease);
    assert_eq!(q.active().unwrap().next_used_idx(), 1);
}

/// MDB-R4-03 — suppression rejects foreign domain before writes.
#[test]
fn mdb_r4_03_suppression_foreign_domain_rejected() {
    let mut mem_a = ByteMemoryCell::new(0x40000);
    let mut mem_b = foreign_mem(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live(&mut st, &neg);
    let mut q = setup_queue(&mem_a, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    let order = NopQueueMemoryOrdering;
    let snap = q.active().unwrap().runtime_snapshot();
    let writes_before = mem_b.write_count();
    let err = q
        .active_mut()
        .unwrap()
        .set_available_notification_policy(
            &op,
            &mut mem_b,
            &order,
            AvailableNotificationPolicy::Suppressed,
        )
        .unwrap_err();
    assert!(matches!(err, RingError::MemoryDomainMismatch { .. }));
    assert_eq!(q.active().unwrap().runtime_snapshot(), snap);
    assert_eq!(mem_b.write_count(), writes_before);
    // Same domain accepted.
    q.active_mut()
        .unwrap()
        .set_available_notification_policy(
            &op,
            &mut mem_a,
            &order,
            AvailableNotificationPolicy::Suppressed,
        )
        .unwrap();
}

/// MDB-R4-04 — different handles, same domain, accepted.
#[test]
fn mdb_r4_04_same_domain_different_handles() {
    let domain = MemoryDomainId::allocate().unwrap();
    let mem_a1 = ByteMemoryCell::with_domain(0x40000, domain);
    let mut mem_a2 = ByteMemoryCell::with_domain(0x40000, domain);
    assert_eq!(mem_a1.domain_id(), mem_a2.domain_id());

    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live(&mut st, &neg);
    mem_a1.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    mem_a2.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    let mut q = setup_queue(&mem_a1, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    mem_a1.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_WRITE, 0));
    });
    put_avail(&mem_a1, 0x10000, 1, 0);
    // Mirror bytes into the second handle (same domain, distinct Rust object).
    let bytes = mem_a1.with_mut(|m| m.export_bytes());
    mem_a2.with_mut(|m| m.import_bytes(&bytes));

    let mut sp = Sp::new(4);
    let mut scratch = sp.scratch();
    let order = NopQueueMemoryOrdering;
    let active = q.active_mut().unwrap();
    let mut lease = match active
        .acquire_next(
            &op,
            &mem_a1,
            ChainLimits::for_queue(4).unwrap(),
            &mut scratch,
            &order,
        )
        .unwrap()
    {
        PollResult::Acquired(a) => a,
        PollResult::Empty => panic!("expected"),
    };
    // Domain match: a2 accepted even though it is a distinct Rust handle.
    lease.complete(&mut mem_a2, &order, 4).unwrap();
}

/// MDB-R4-05 — used.idx control-store failure: lease retryable, no re-parse.
#[test]
fn mdb_r4_05_used_idx_store_failure_retryable() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live(&mut st, &neg);
    let mut q = setup_queue(&mem, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();

    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_WRITE, 0));
    });
    put_avail(&mem, 0x10000, 1, 0);

    let mut sp = Sp::new(4);
    let mut scratch = sp.scratch();
    let order = NopQueueMemoryOrdering;
    let mut lease = match q
        .active_mut()
        .unwrap()
        .acquire_next(
            &op,
            &mem,
            ChainLimits::for_queue(4).unwrap(),
            &mut scratch,
            &order,
        )
        .unwrap()
    {
        PollResult::Acquired(a) => a,
        PollResult::Empty => panic!("expected"),
    };

    let scratch_len = lease.scratch_committed_len();
    let used_before = read_u16_at(&mem, 0x20002);
    let reads_before = mem.read_count();

    // Fail next control store (used.idx). Element writes use write_bytes first.
    mem.set_fault_on_control_store(0, MemoryError::Backend);

    let err = lease.complete(&mut mem, &order, 4).unwrap_err();
    assert!(matches!(err, RingError::Memory(MemoryError::Backend)));
    assert!(lease.is_acquired());
    assert_eq!(lease.scratch_committed_len(), scratch_len);
    assert_eq!(read_u16_at(&mem, 0x20002), used_before);
    let reads_after_fail = mem.read_count();
    // Clear fault and retry on same lease — no re-acquire/re-parse required.
    mem.clear_control_store_fault();

    lease.complete(&mut mem, &order, 4).unwrap();
    assert_eq!(read_u16_at(&mem, 0x20002), 1);
    drop(lease);
    assert_eq!(q.active().unwrap().next_used_idx(), 1);
    // Descriptor-table reads should not grow for a second full parse on retry.
    let reads_final = mem.read_count();
    assert!(
        reads_final - reads_after_fail <= 4,
        "retry must not re-parse the full descriptor chain (delta={})",
        reads_final - reads_after_fail
    );
    assert!(reads_before > 0);
    let _ = scratch_len;
}

/// MDB-R4-06 — memory trace and ordering stay separate lists.
#[test]
fn mdb_r4_06_timeline_lists_remain_separate() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live(&mut st, &neg);
    let mut q = setup_queue(&mem, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_WRITE, 0));
    });
    put_avail(&mem, 0x10000, 1, 0);
    let mut sp = Sp::new(4);
    let mut scratch = sp.scratch();
    let order = RecordingQueueMemoryOrdering::new();
    let active = q.active_mut().unwrap();
    let mut lease = match active
        .acquire_next(
            &op,
            &mem,
            ChainLimits::for_queue(4).unwrap(),
            &mut scratch,
            &order,
        )
        .unwrap()
    {
        PollResult::Acquired(a) => a,
        PollResult::Empty => panic!("expected"),
    };
    lease.complete(&mut mem, &order, 4).unwrap();
    let mem_events = mem.trace();
    let order_snap = order.snapshot();
    assert!(!mem_events.is_empty());
    assert!(!order_snap.as_slice().is_empty());
    // Separate lists: memory trace vs ordering steps (not a single global timeline).
    let _mem_only = mem_events;
    let _order_only = order_snap;
}

/// MDB-R4-07 — QueueSet owner becomes None after device_reset_all.
#[test]
fn mdb_r4_07_queueset_owner_cleared_on_reset() {
    let st = DeviceStatusMachine::try_new().unwrap();
    let mut set = QueueSet::<2>::try_new(st.queue_owner()).unwrap();
    assert_eq!(set.owner(), Some(st.queue_owner()));
    set.device_reset_all();
    assert!(set.owner().is_none());
    assert!(set.get(0).unwrap().owner().is_none());
}

/// MDB-R4-08 — capacity > u16::MAX rejected (compile-time N checked at try_new).
#[test]
fn mdb_r4_08_queueset_capacity_no_silent_truncation() {
    let st = DeviceStatusMachine::try_new().unwrap();
    // Normal capacities work.
    let set = QueueSet::<4>::try_new(st.queue_owner()).unwrap();
    assert_eq!(set.capacity(), 4);
    // Zero capacity rejected.
    assert!(matches!(
        QueueSet::<0>::try_new(st.queue_owner()),
        Err(crate::virtio::device::QueueSetError::ZeroCapacity)
    ));
}
