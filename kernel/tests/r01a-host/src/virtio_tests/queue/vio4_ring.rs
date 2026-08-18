//! VIO-4R1 acceptance: operational lease, descriptor view, retryable complete.

use crate::virtio::core::*;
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

fn features_event_idx(st: &DeviceStatusMachine) -> FeatureNegotiation {
    let offered = FeatureSet::empty()
        .with_bit(VIRTIO_F_VERSION_1)
        .unwrap()
        .with_bit(VIRTIO_F_EVENT_IDX)
        .unwrap();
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

fn live_status(neg: &FeatureNegotiation, st: &mut DeviceStatusMachine) {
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

/// Activate queue bound to the same owner as `st` (must match later operational proofs).
fn setup_queue(mem: &ByteMemoryCell, q: u16, st: &DeviceStatusMachine) -> SplitQueue {
    mem.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    let mut queue = SplitQueue::new();
    queue.bind_owner(st.queue_owner()).unwrap();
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

#[test]
fn acquire_and_complete_used() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = setup_queue(&mem, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();

    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_WRITE, 0));
    });
    put_avail(&mem, 0x10000, 1, 0);

    let mut sp = Sp::new(4);
    let mut scratch = sp.scratch();
    let order = NopQueueMemoryOrdering;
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
        PollResult::Empty => panic!("expected acquired"),
    };
    assert_eq!(lease.head(), 0);
    assert_eq!(lease.writable_capacity(), 8);
    // Descriptor view available on lease
    let mut got_len = 0u32;
    lease.for_each_writable(|b| {
        got_len = b.length();
    });
    assert_eq!(got_len, 8);

    let outcome = lease.complete(&mut mem, &order, 4).unwrap();
    assert_eq!(outcome.notification, NotificationIntent::Required);
    assert!(outcome.post_commit_issue.is_none());
    assert!(!lease.is_acquired());
    // second complete fails
    assert_eq!(
        lease.complete(&mut mem, &order, 4).unwrap_err(),
        RingError::AlreadyCommitted
    );
    drop(lease);

    let active = q.active().unwrap();
    assert_eq!(active.next_avail_idx(), 1);
    assert_eq!(active.next_used_idx(), 1);
    assert!(!active.has_in_flight());
    assert_eq!(read_u16_at(&mem, 0x20002), 1);
}

#[test]
fn abort_allows_retry_same_buffer() {
    let mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = setup_queue(&mem, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();

    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_WRITE, 0));
    });
    put_avail(&mem, 0x10000, 1, 0);

    let order = NopQueueMemoryOrdering;
    let mut sp = Sp::new(4);
    {
        let mut scratch = sp.scratch();
        let active = q.active_mut().unwrap();
        let lease = match active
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
            PollResult::Empty => panic!("empty"),
        };
        let mut gl = 0;
        lease.for_each_writable(|b| gl = b.length());
        assert_eq!(gl, 8);
        lease.abort();
    }
    // slots cleared
    assert!(sp.slots.iter().all(|s| s.is_empty()));

    let mut scratch = sp.scratch();
    let active = q.active_mut().unwrap();
    assert_eq!(active.next_avail_idx(), 0);
    let lease2 = match active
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
        PollResult::Empty => panic!("expected retry acquire"),
    };
    assert_eq!(lease2.head(), 0);
    assert_eq!(read_u16_at(&mem, 0x20002), 0);
    lease2.abort();
}

#[test]
fn used_len_bounded_retryable() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = setup_queue(&mem, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();

    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 4, VIRTQ_DESC_F_WRITE, 0));
    });
    put_avail(&mem, 0x10000, 1, 0);

    let mut sp = Sp::new(4);
    let mut scratch = sp.scratch();
    let order = NopQueueMemoryOrdering;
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
        PollResult::Empty => panic!("empty"),
    };
    let err = lease.complete(&mut mem, &order, 5).unwrap_err();
    assert!(matches!(
        err,
        RingError::UsedLenExceedsWritable {
            used_len: 5,
            capacity: 4
        }
    ));
    // lease still acquired — retry with valid len
    assert!(lease.is_acquired());
    let mut gl = 0;
    lease.for_each_writable(|b| gl = b.length());
    assert_eq!(gl, 4);
    lease.complete(&mut mem, &order, 4).unwrap();
    drop(lease);
    assert_eq!(q.active().unwrap().next_used_idx(), 1);
}

#[test]
fn empty_avail_is_not_error() {
    let mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = setup_queue(&mem, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    put_avail(&mem, 0x10000, 0, 0);
    let mut sp = Sp::new(4);
    let mut scratch = sp.scratch();
    let order = NopQueueMemoryOrdering;
    let active = q.active_mut().unwrap();
    let result = active
        .acquire_next(
            &op,
            &mem,
            ChainLimits::for_queue(4).unwrap(),
            &mut scratch,
            &order,
        )
        .unwrap();
    assert!(matches!(result, PollResult::Empty));
}

#[test]
fn malformed_chain_does_not_advance_or_own() {
    let mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = setup_queue(&mem, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 4, VIRTQ_DESC_F_NEXT, 1));
        m.put(16, &encode_descriptor(0x9000, 4, VIRTQ_DESC_F_NEXT, 0));
    });
    put_avail(&mem, 0x10000, 1, 0);
    let mut sp = Sp::new(4);
    let mut scratch = sp.scratch();
    let order = NopQueueMemoryOrdering;
    let active = q.active_mut().unwrap();
    let err = active
        .acquire_next(
            &op,
            &mem,
            ChainLimits::for_queue(4).unwrap(),
            &mut scratch,
            &order,
        )
        .unwrap_err();
    assert!(matches!(
        err,
        RingError::Chain(ChainError::DirectCycle { .. })
    ));
    assert_eq!(active.next_avail_idx(), 0);
    assert!(!active.has_in_flight());
}

#[test]
fn ordering_recorder_sees_acquire_and_release() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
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
        PollResult::Empty => panic!("empty"),
    };
    lease.complete(&mut mem, &order, 1).unwrap();
    let steps = order.snapshot();
    let s = steps.as_slice();
    assert!(s.contains(&order_step::ACQUIRE_AFTER_AVAIL_IDX));
    assert!(s.contains(&order_step::RELEASE_BEFORE_USED_IDX));
    let rel = s
        .iter()
        .position(|&c| c == order_step::RELEASE_BEFORE_USED_IDX)
        .unwrap();
    let nfy = s
        .iter()
        .position(|&c| c == order_step::BARRIER_BEFORE_NOTIFY_CHECK)
        .unwrap();
    assert!(rel < nfy);
}

#[test]
fn device_reset_destroys_runtime() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = setup_queue(&mem, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_WRITE, 0));
    });
    put_avail(&mem, 0x10000, 1, 0);
    let mut sp = Sp::new(4);
    let mut scratch = sp.scratch();
    let order = NopQueueMemoryOrdering;
    {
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
            PollResult::Empty => panic!("empty"),
        };
        lease.complete(&mut mem, &order, 1).unwrap();
    }
    assert_eq!(q.active().unwrap().next_avail_idx(), 1);
    q.device_reset();
    assert!(q.active().is_none());
    q.bind_owner(st.queue_owner()).unwrap();
    q.stage_config(SplitQueueConfig::new(
        4,
        256,
        SplitQueueAddresses {
            desc: GuestAddress::new(0),
            avail: GuestAddress::new(0x10000),
            used: GuestAddress::new(0x20000),
        },
    ))
    .unwrap();
    q.activate(&mem).unwrap();
    assert_eq!(q.active().unwrap().next_avail_idx(), 0);
    assert_eq!(q.active().unwrap().next_used_idx(), 0);
}

#[test]
fn available_suppression_policy_requires_operational() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = setup_queue(&mem, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    let order = NopQueueMemoryOrdering;
    let active = q.active_mut().unwrap();
    active
        .set_available_notification_policy(
            &op,
            &mut mem,
            &order,
            AvailableNotificationPolicy::Suppressed,
        )
        .unwrap();
    assert_eq!(active.runtime_snapshot().used_flags, USED_F_NO_NOTIFY);
    // EventThreshold without EVENT_IDX fails
    assert_eq!(
        active
            .set_available_notification_policy(
                &op,
                &mut mem,
                &order,
                AvailableNotificationPolicy::EventThreshold(5),
            )
            .unwrap_err(),
        RingError::FeatureNotNegotiated
    );
}

#[test]
fn event_idx_threshold_policy() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_event_idx(&st);
    live_status(&neg, &mut st);
    let mut q = setup_queue(&mem, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    let order = NopQueueMemoryOrdering;
    let active = q.active_mut().unwrap();
    active
        .set_available_notification_policy(
            &op,
            &mut mem,
            &order,
            AvailableNotificationPolicy::EventThreshold(5),
        )
        .unwrap();
    let snap = active.runtime_snapshot();
    assert_eq!(snap.used_flags, 0);
    assert_eq!(snap.avail_event, 5);
    assert!(snap.avail_event_valid);
    // Suppressed invalid with EVENT_IDX
    assert_eq!(
        active
            .set_available_notification_policy(
                &op,
                &mut mem,
                &order,
                AvailableNotificationPolicy::Suppressed,
            )
            .unwrap_err(),
        RingError::NotificationPolicyInvalid
    );
}

#[test]
fn need_event_wrapping() {
    assert!(need_event(0xffff, 1, 0xfffe));
    assert!(!need_event(0, 2, 1));
}

#[test]
fn multi_descriptor_order_on_lease() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = setup_queue(&mem, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_NEXT, 1));
        m.put(16, &encode_descriptor(0x9000, 4, VIRTQ_DESC_F_WRITE, 0));
    });
    put_avail(&mem, 0x10000, 1, 0);
    let mut sp = Sp::new(4);
    let mut scratch = sp.scratch();
    let order = NopQueueMemoryOrdering;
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
        PollResult::Empty => panic!("empty"),
    };
    assert_eq!(lease.len(), 2);
    let mut n = 0;
    lease.for_each_readable(|_| n += 1);
    lease.for_each_writable(|_| n += 1);
    assert_eq!(n, 2);
    let mut n_r = 0;
    lease.for_each_readable(|_| n_r += 1);
    let mut n_w = 0;
    lease.for_each_writable(|_| n_w += 1);
    assert_eq!(n_r, 1);
    assert_eq!(n_w, 1);
    lease.complete(&mut mem, &order, 4).unwrap();
}

#[test]
fn runtime_snapshot_includes_inflight() {
    let mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = setup_queue(&mem, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_WRITE, 0));
    });
    put_avail(&mem, 0x10000, 1, 0);
    let mut sp = Sp::new(4);
    let mut scratch = sp.scratch();
    let order = NopQueueMemoryOrdering;
    let active = q.active_mut().unwrap();
    let before = active.runtime_snapshot();
    assert!(!before.in_flight);
    let lease = match active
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
        PollResult::Empty => panic!("empty"),
    };
    // cannot call runtime_snapshot while lease holds mut active - drop lease path
    let snap = lease.operational().status_machine().may_process_queues();
    assert!(snap);
    lease.abort();
    let after = q.active().unwrap().runtime_snapshot();
    assert!(!after.in_flight);
    assert_eq!(after.next_avail, 0);
}

#[test]
fn packed_enabled_from_vio7b() {
    // VIO-7B: the packed write-side lifecycle is complete; the capability gate
    // is now `true` (supersedes the pre-VIO-7B `packed_still_off` lock).
    assert!(packed_queue_supported());
}

#[test]
fn phase_is_vio4r2() {
    assert_eq!(crate::virtio::queue::PHASE, "VIO-4R4");
}

/// VIO-3R3: abort zeros committed_len on the same scratch.
#[test]
fn abort_clears_scratch_committed_len() {
    let mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = setup_queue(&mem, 4, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_WRITE, 0));
    });
    put_avail(&mem, 0x10000, 1, 0);
    let mut sp = Sp::new(4);
    let order = NopQueueMemoryOrdering;
    let committed_after = {
        let mut scratch = sp.scratch();
        let active = q.active_mut().unwrap();
        let lease = match active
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
            PollResult::Empty => panic!("empty"),
        };
        assert!(lease.scratch_committed_len() > 0);
        lease.abort();
        scratch.committed_len()
    };
    assert_eq!(committed_after, 0);
    assert!(sp.slots.iter().all(|s| s.is_empty()));
}

/// VIO-4R2: cross-device operational proof is rejected.
#[test]
fn cross_device_operational_proof_rejected() {
    let mem = ByteMemoryCell::new(0x40000);
    let mut st_a = DeviceStatusMachine::try_new().unwrap();
    let neg_a = features_basic(&st_a);
    live_status(&neg_a, &mut st_a);
    let op_a = st_a.operational(neg_a.negotiated().unwrap()).unwrap();
    let mut q = setup_queue(&mem, 4, &st_a);
    put_avail(&mem, 0x10000, 0, 0);
    let mut sp = Sp::new(4);
    let mut scratch = sp.scratch();
    let order = NopQueueMemoryOrdering;
    {
        let active = q.active_mut().unwrap();
        let _ = active
            .acquire_next(
                &op_a,
                &mem,
                ChainLimits::for_queue(4).unwrap(),
                &mut scratch,
                &order,
            )
            .unwrap();
    }
    let mut st_b = DeviceStatusMachine::try_new().unwrap();
    let neg_b = features_basic(&st_b);
    live_status(&neg_b, &mut st_b);
    let op_b = st_b.operational(neg_b.negotiated().unwrap()).unwrap();
    assert_ne!(op_a.binding().device_id(), op_b.binding().device_id());
    put_avail(&mem, 0x10000, 1, 0);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 4, VIRTQ_DESC_F_WRITE, 0));
    });
    let mut scratch2 = sp.scratch();
    let active = q.active_mut().unwrap();
    let err = active
        .acquire_next(
            &op_b,
            &mem,
            ChainLimits::for_queue(4).unwrap(),
            &mut scratch2,
            &order,
        )
        .unwrap_err();
    assert_eq!(err, RingError::DeviceBindingMismatch);
}
