//! Lane-08: stress/edge coverage for the VirtIO queue + DMA window layer.
//!
//! Coverage contract from the task:
//!   (a) descriptor-chain edge cases — 0-length descriptors (legal to
//!       parse, typed error on non-empty I/O), a maximal chain that uses
//!       every slot, and chains whose `next` links wrap around the queue
//!       size (high index -> low index, full-ring traversal, cycle at the
//!       wrap boundary);
//!   (b) overlapping / double map attempts (`record_window` single-live-
//!       window refusal incl. overlapping vs disjoint second maps, and
//!       malformed window shapes) and partial-overlap unmap rejection at
//!       the `unmap_window_exact` gate;
//!   (c) used-ring wrap — slot wrap at queue size over repeated
//!       acquire/complete cycles AND the u16 `used.idx`/`avail.idx`
//!       wraparound after 2^16 completions;
//!   (d) unmap while a live window exists vs after retire — the gate's
//!       `Ok` does not retire; only the post-commit `retire_window` frees
//!       the single-window slot for a new map.
//!
//! Regression pins for the two record-layer fixes in this commit:
//!   - `record_window` rejects `len == 0` and end-overflowing windows —
//!     such records could never be retired by `retire_window`'s overlap
//!     math and would wedge the device's single-window slot while the
//!     exact-match unmap arm kept reporting success;
//!   - `retire_window` refuses `len == 0` unmaps — a zero-length range
//!     is the empty set and overlaps nothing.

use crate::pci::device::Bdf;
use crate::platform::broker::authority::IntegrationError;
use crate::virtio::core::*;
use crate::virtio::handoff::{
    authorize_range, record_window, register_device, retire_window, unmap_window_exact, DmaWindow,
    HandoffError, VIRTIO_DEVICES,
};
use crate::virtio::queue::*;
use crate::virtio::queue_gate::{
    mmio_within_grant, validate_queue_setup, ArmedQueue, QueueGateError, QueueSetupArgs, RingRegion,
    MAX_TRACKED_QUEUES,
};
use crate::virtio_test_support::ByteMemoryCell;
use crate::virtio_tests::handoff::{
    create_broker_mmio_grant, create_mock_authority, create_mock_device,
};

// ─── shared fixtures ────────────────────────────────────────────────────

const DESC_GPA: u64 = 0;
const AVAIL_GPA: u64 = 0x10000;
const USED_GPA: u64 = 0x20000;
const Q: u16 = 4;

fn mock_bdf() -> Bdf {
    Bdf {
        segment: 0,
        bus: 0,
        device: 4,
        function: 0,
    }
}

fn registered_handle() -> u64 {
    crate::virtio::handoff::reset_devices();
    let auth = create_mock_authority();
    let dev = create_mock_device();
    register_device(dev, auth, create_broker_mmio_grant(), mock_bdf()).expect("registration ok")
}

fn features(indirect: bool) -> FeatureNegotiation {
    let offered = FeatureSet::empty()
        .with_bit(VIRTIO_F_VERSION_1)
        .unwrap()
        .with_bit(VIRTIO_F_INDIRECT_DESC)
        .unwrap();
    let mut neg = FeatureNegotiation::try_new(
        DeviceStatusMachine::try_new().unwrap().queue_owner(),
        offered,
        FeatureValidationPolicy::sandbox_default(),
    )
    .unwrap();
    let mut acked = FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap();
    if indirect {
        acked = acked.with_bit(VIRTIO_F_INDIRECT_DESC).unwrap();
    }
    neg.set_acknowledged(acked).unwrap();
    neg.accept_features_ok().unwrap();
    neg
}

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

fn live_queue(mem: &ByteMemoryCell, q: u16, st: &DeviceStatusMachine) -> SplitQueue {
    mem.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    let mut queue = SplitQueue::new();
    queue.bind_owner(st.queue_owner()).unwrap();
    queue
        .stage_config(SplitQueueConfig::new(
            q,
            256,
            SplitQueueAddresses {
                desc: GuestAddress::new(DESC_GPA),
                avail: GuestAddress::new(AVAIL_GPA),
                used: GuestAddress::new(USED_GPA),
            },
        ))
        .unwrap();
    queue.activate(mem).unwrap();
    queue
}

/// Parse-only queue (no operational proof needed for the parse path).
fn parse_queue(mem: &ByteMemoryCell, q: u16) -> SplitQueue {
    mem.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    let mut queue = SplitQueue::new();
    let owner = DeviceStatusMachine::try_new().unwrap();
    queue.bind_owner(owner.queue_owner()).unwrap();
    queue
        .stage_config(SplitQueueConfig::new(
            q,
            256,
            SplitQueueAddresses {
                desc: GuestAddress::new(DESC_GPA),
                avail: GuestAddress::new(AVAIL_GPA),
                used: GuestAddress::new(USED_GPA),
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

fn read_u16_at(mem: &ByteMemoryCell, gpa: u64) -> u16 {
    let mut b = [0u8; 2];
    mem.read_bytes(GuestAddress::new(gpa), &mut b).unwrap();
    u16::from_le_bytes(b)
}

fn read_u32_at(mem: &ByteMemoryCell, gpa: u64) -> u32 {
    let mut b = [0u8; 4];
    mem.read_bytes(GuestAddress::new(gpa), &mut b).unwrap();
    u32::from_le_bytes(b)
}

/// The recorded window shape the G3/D1 driver flow produces.
const WIN_IOVA: u64 = 0x4002_0000;
const WIN_LEN: u64 = 0x1000;
const WIN_HPA: u64 = 0x0200_0000;

fn record_default_window(handle: u64) {
    record_window(
        handle,
        DmaWindow {
            iova: WIN_IOVA,
            hpa: WIN_HPA,
            len: WIN_LEN,
        },
    )
    .expect("record ok");
}

// ─── (a) descriptor-chain edge cases ────────────────────────────────────

/// A lone 0-length descriptor is parseable: it contributes one validated
/// descriptor and zero bytes. Spec-wise a driver should not produce it,
/// but the device-side parser must handle it deterministically.
#[test]
fn chain_zero_len_descriptor_parses() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = parse_queue(&mem, Q);
    mem.with_mut(|m| {
        m.put(DESC_GPA, &encode_descriptor(0x8000, 0, VIRTQ_DESC_F_WRITE, 0));
    });
    let mut sp = Sp::new(Q as usize);
    let mut scratch = sp.scratch();
    let chain = q
        .active()
        .unwrap()
        .parse_descriptor_chain(
            0,
            features(false).negotiated().unwrap(),
            &mem,
            ChainLimits::for_queue(Q).unwrap(),
            &mut scratch,
        )
        .unwrap();
    assert_eq!(chain.len(), 1);
    assert_eq!(chain.total_bytes(), 0);
    assert_eq!(chain.writable_count(), 1);
    assert_eq!(chain.writable_bytes(), 0);
    let d = chain.get(0).unwrap();
    assert_eq!(d.length(), 0);
    assert_eq!(d.address().raw(), 0x8000);
}

/// 0-length descriptors mid-chain do not break the walk: link, length and
/// per-direction accounting are all preserved.
#[test]
fn chain_zero_len_descriptors_mid_chain() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = parse_queue(&mem, Q);
    mem.with_mut(|m| {
        m.put(
            DESC_GPA,
            &encode_descriptor(0x8000, 0, VIRTQ_DESC_F_NEXT, 1),
        );
        m.put(
            DESC_GPA + 16,
            &encode_descriptor(0x9000, 0, VIRTQ_DESC_F_NEXT | VIRTQ_DESC_F_WRITE, 2),
        );
        m.put(
            DESC_GPA + 32,
            &encode_descriptor(0xA000, 8, VIRTQ_DESC_F_WRITE, 0),
        );
    });
    let mut sp = Sp::new(Q as usize);
    let mut scratch = sp.scratch();
    let chain = q
        .active()
        .unwrap()
        .parse_descriptor_chain(
            0,
            features(false).negotiated().unwrap(),
            &mem,
            ChainLimits::for_queue(Q).unwrap(),
            &mut scratch,
        )
        .unwrap();
    assert_eq!(chain.len(), 3);
    assert_eq!(chain.readable_count(), 1);
    assert_eq!(chain.readable_bytes(), 0);
    assert_eq!(chain.writable_count(), 2);
    assert_eq!(chain.writable_bytes(), 8);
    assert_eq!(chain.total_bytes(), 8);
    // Original chain order preserved through the 0-len links.
    assert_eq!(chain.get(1).unwrap().index(), 1);
    assert_eq!(chain.get(2).unwrap().index(), 2);
}

/// The read->write ordering rule keys off the WRITE flag, not the byte
/// count: a 0-length writable descriptor still flips the direction latch,
/// so a later readable descriptor is rejected.
#[test]
fn chain_zero_len_write_descriptor_still_latches_direction() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = parse_queue(&mem, Q);
    mem.with_mut(|m| {
        m.put(
            DESC_GPA,
            &encode_descriptor(0x8000, 0, VIRTQ_DESC_F_NEXT | VIRTQ_DESC_F_WRITE, 1),
        );
        m.put(DESC_GPA + 16, &encode_descriptor(0x9000, 4, 0, 0));
    });
    let mut sp = Sp::new(Q as usize);
    let mut scratch = sp.scratch();
    assert_eq!(
        q.active().unwrap().parse_descriptor_chain(
            0,
            features(false).negotiated().unwrap(),
            &mem,
            ChainLimits::for_queue(Q).unwrap(),
            &mut scratch,
        )
        .unwrap_err(),
        ChainError::WriteBeforeRead { index: 1 }
    );
    // Failed parses leave no committed descriptors behind.
    assert_eq!(scratch.committed_len(), 0);
    assert!(sp.slots.iter().all(|s| s.is_empty()));
}

/// A maximal chain: all `queue_size` descriptors linked in sequence,
/// traversed starting mid-table so `next` wraps the queue size
/// (5 -> 6 -> 7 -> 0 -> 1 -> 2 -> 3 -> 4). Wrap-around in the descriptor
/// table is legal — only revisiting an index is a cycle.
#[test]
fn chain_max_length_wraps_descriptor_table() {
    let mem = ByteMemoryCell::new(0x40000);
    let qsz: u16 = 8;
    let q = parse_queue(&mem, qsz);
    // Link order: 5,6,7,0,1,2,3,4 (desc i has next = (i+1) % qsz except
    // last which terminates).
    let order = [5u16, 6, 7, 0, 1, 2, 3, 4];
    mem.with_mut(|m| {
        for (pos, &idx) in order.iter().enumerate() {
            let last = pos == order.len() - 1;
            let next = if last { 0 } else { order[pos + 1] };
            let flags = if last {
                VIRTQ_DESC_F_WRITE
            } else {
                VIRTQ_DESC_F_NEXT
            };
            m.put(
                DESC_GPA + u64::from(idx) * 16,
                &encode_descriptor(0x8000 + u64::from(idx) * 0x100, 4, flags, next),
            );
        }
    });
    let mut sp = Sp::new(qsz as usize);
    let mut scratch = sp.scratch();
    let chain = q
        .active()
        .unwrap()
        .parse_descriptor_chain(
            5,
            features(false).negotiated().unwrap(),
            &mem,
            ChainLimits::for_queue(qsz).unwrap(),
            &mut scratch,
        )
        .unwrap();
    assert_eq!(chain.len(), usize::from(qsz));
    assert_eq!(chain.total_bytes(), u64::from(qsz) * 4);
    // Validated order follows the wrapped link order, not table order.
    for (pos, &idx) in order.iter().enumerate() {
        assert_eq!(chain.get(pos).unwrap().index(), idx);
    }
}

/// A chain of `queue_size` zero-length descriptors is legal: the work
/// limit counts descriptors, not bytes.
#[test]
fn chain_max_length_all_zero_len() {
    let mem = ByteMemoryCell::new(0x40000);
    let qsz: u16 = 8;
    let q = parse_queue(&mem, qsz);
    mem.with_mut(|m| {
        for i in 0..qsz {
            let last = i == qsz - 1;
            let flags = if last { 0 } else { VIRTQ_DESC_F_NEXT };
            let next = if last { 0 } else { i + 1 };
            m.put(
                DESC_GPA + u64::from(i) * 16,
                &encode_descriptor(0x8000, 0, flags, next),
            );
        }
    });
    let mut sp = Sp::new(qsz as usize);
    let mut scratch = sp.scratch();
    let chain = q
        .active()
        .unwrap()
        .parse_descriptor_chain(
            0,
            features(false).negotiated().unwrap(),
            &mem,
            ChainLimits::for_queue(qsz).unwrap(),
            &mut scratch,
        )
        .unwrap();
    assert_eq!(chain.len(), usize::from(qsz));
    assert_eq!(chain.total_bytes(), 0);
}

/// Wrap-around to an ALREADY-VISITED index is a cycle, not a work-limit
/// hit — the visited bitmap fires before the work counter on the
/// revisited index.
#[test]
fn chain_wraparound_cycle_detected() {
    let mem = ByteMemoryCell::new(0x40000);
    let qsz: u16 = 8;
    let q = parse_queue(&mem, qsz);
    mem.with_mut(|m| {
        // 5 -> 6 -> 7 -> 5: legal wrap in index space but revisits 5.
        m.put(
            DESC_GPA + 5 * 16,
            &encode_descriptor(0x8000, 4, VIRTQ_DESC_F_NEXT, 6),
        );
        m.put(
            DESC_GPA + 6 * 16,
            &encode_descriptor(0x8000, 4, VIRTQ_DESC_F_NEXT, 7),
        );
        m.put(
            DESC_GPA + 7 * 16,
            &encode_descriptor(0x8000, 4, VIRTQ_DESC_F_NEXT, 5),
        );
    });
    let mut sp = Sp::new(qsz as usize);
    let mut scratch = sp.scratch();
    assert_eq!(
        q.active().unwrap().parse_descriptor_chain(
            5,
            features(false).negotiated().unwrap(),
            &mem,
            ChainLimits::for_queue(qsz).unwrap(),
            &mut scratch,
        )
        .unwrap_err(),
        ChainError::DirectCycle { index: 5 }
    );
}

/// `next == queue_size` is out of bounds (valid indices are `0..qsz`);
/// `head == queue_size` is rejected the same way.
#[test]
fn chain_index_at_queue_size_rejected() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = parse_queue(&mem, Q);
    mem.with_mut(|m| {
        m.put(
            DESC_GPA,
            &encode_descriptor(0x8000, 4, VIRTQ_DESC_F_NEXT, Q),
        );
    });
    let mut sp = Sp::new(Q as usize);
    let mut scratch = sp.scratch();
    assert_eq!(
        q.active().unwrap().parse_descriptor_chain(
            0,
            features(false).negotiated().unwrap(),
            &mem,
            ChainLimits::for_queue(Q).unwrap(),
            &mut scratch,
        )
        .unwrap_err(),
        ChainError::NextOutOfBounds {
            table: DescriptorTableKind::Direct,
            index: Q,
            table_size: u32::from(Q),
        }
    );
    assert_eq!(
        q.active().unwrap().parse_descriptor_chain(
            Q,
            features(false).negotiated().unwrap(),
            &mem,
            ChainLimits::for_queue(Q).unwrap(),
            &mut scratch,
        )
        .unwrap_err(),
        ChainError::HeadOutOfBounds {
            index: Q,
            queue_size: Q,
        }
    );
}

/// Work/byte limit edges: `max_descriptors` is capped at queue size, a
/// descriptor count beyond it is `WorkLimit`, and byte accumulation past
/// `max_total_bytes` is `ByteLimit`.
#[test]
fn chain_limit_edges() {
    // Limits constructor validation.
    assert_eq!(
        ChainLimits::new(8, 0, 16),
        Err(ChainError::InvalidLimits)
    );
    assert_eq!(
        ChainLimits::new(8, 9, 16),
        Err(ChainError::InvalidLimits)
    );
    assert_eq!(
        ChainLimits::new(8, 8, 0),
        Err(ChainError::InvalidLimits)
    );
    assert_eq!(
        ChainLimits::new(8, 8, SPEC_MAX_TOTAL_BYTES + 1),
        Err(ChainError::InvalidLimits)
    );
    assert!(ChainLimits::new(8, 8, SPEC_MAX_TOTAL_BYTES).is_ok());

    let mem = ByteMemoryCell::new(0x40000);
    let qsz: u16 = 8;
    let q = parse_queue(&mem, qsz);
    // Five readable descriptors 0->1->2->3->4, len 8 each.
    mem.with_mut(|m| {
        for i in 0..5u16 {
            let last = i == 4;
            let flags = if last { 0 } else { VIRTQ_DESC_F_NEXT };
            m.put(
                DESC_GPA + u64::from(i) * 16,
                &encode_descriptor(0x8000, 8, flags, i + 1),
            );
        }
    });

    // Work limit: 5 descriptors with max_descriptors = 4 -> the fifth
    // push crosses the bound.
    let mut sp = Sp::new(qsz as usize);
    let mut scratch = sp.scratch();
    assert_eq!(
        q.active().unwrap().parse_descriptor_chain(
            0,
            features(false).negotiated().unwrap(),
            &mem,
            ChainLimits::new(qsz, 4, SPEC_MAX_TOTAL_BYTES).unwrap(),
            &mut scratch,
        )
        .unwrap_err(),
        ChainError::WorkLimit { limit: 4 }
    );

    // Byte limit boundary: total of exactly the limit parses, one byte
    // over fails.
    let mut scratch = sp.scratch();
    let res = q.active().unwrap().parse_descriptor_chain(
        0,
        features(false).negotiated().unwrap(),
        &mem,
        ChainLimits::new(qsz, qsz as u32, 40).unwrap(),
        &mut scratch,
    );
    assert_eq!(res.unwrap().total_bytes(), 40);
    let mut scratch = sp.scratch();
    assert_eq!(
        q.active().unwrap().parse_descriptor_chain(
            0,
            features(false).negotiated().unwrap(),
            &mem,
            ChainLimits::new(qsz, qsz as u32, 39).unwrap(),
            &mut scratch,
        )
        .unwrap_err(),
        ChainError::ByteLimit { limit: 39 }
    );
}

/// A payload whose `addr + len` wraps u64 is `PayloadOverflow`, never a
/// wrapped range check.
#[test]
fn chain_payload_address_overflow_rejected() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = parse_queue(&mem, Q);
    mem.with_mut(|m| {
        m.put(
            DESC_GPA,
            &encode_descriptor(0xFFFF_FFFF_FFFF_FFF0, 0x20, 0, 0),
        );
    });
    let mut sp = Sp::new(Q as usize);
    let mut scratch = sp.scratch();
    assert_eq!(
        q.active().unwrap().parse_descriptor_chain(
            0,
            features(false).negotiated().unwrap(),
            &mem,
            ChainLimits::for_queue(Q).unwrap(),
            &mut scratch,
        )
        .unwrap_err(),
        ChainError::PayloadOverflow {
            table: DescriptorTableKind::Direct,
            index: 0,
        }
    );
}

/// Indirect-table edges: a 0-length outer descriptor is rejected (the
/// indirect table must be non-empty), and a cycle inside the indirect
/// table is `IndirectCycle` — the visited bitmap is reset for the inner
/// walk so index 0 is fresh there but still detects the revisit.
#[test]
fn chain_indirect_edge_cases() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = parse_queue(&mem, Q);
    mem.with_mut(|m| {
        m.put(
            DESC_GPA,
            &encode_descriptor(0x3000, 0, VIRTQ_DESC_F_INDIRECT, 0),
        );
    });
    let mut sp = Sp::new(Q as usize);
    let mut scratch = sp.scratch();
    assert_eq!(
        q.active().unwrap().parse_descriptor_chain(
            0,
            features(true).negotiated().unwrap(),
            &mem,
            ChainLimits::for_queue(Q).unwrap(),
            &mut scratch,
        )
        .unwrap_err(),
        ChainError::IndirectLengthZero { index: 0 }
    );

    // Indirect table of 2 entries: entry0 -> next 1 -> entry1 write.
    mem.with_mut(|m| {
        m.put(
            DESC_GPA,
            &encode_descriptor(0x3000, 32, VIRTQ_DESC_F_INDIRECT, 0),
        );
        m.put(0x3000, &encode_descriptor(0x8000, 4, VIRTQ_DESC_F_NEXT, 1));
        m.put(0x3010, &encode_descriptor(0x9000, 4, VIRTQ_DESC_F_WRITE, 0));
    });
    let mut scratch = sp.scratch();
    let chain = q
        .active()
        .unwrap()
        .parse_descriptor_chain(
            0,
            features(true).negotiated().unwrap(),
            &mem,
            ChainLimits::for_queue(Q).unwrap(),
            &mut scratch,
        )
        .unwrap();
    assert_eq!(chain.len(), 2);

    // Cycle inside the indirect table: entry0 -> entry0.
    mem.with_mut(|m| {
        m.put(
            DESC_GPA,
            &encode_descriptor(0x3000, 16, VIRTQ_DESC_F_INDIRECT, 0),
        );
        m.put(0x3000, &encode_descriptor(0x8000, 4, VIRTQ_DESC_F_NEXT, 0));
    });
    let mut scratch = sp.scratch();
    assert_eq!(
        q.active().unwrap().parse_descriptor_chain(
            0,
            features(true).negotiated().unwrap(),
            &mem,
            ChainLimits::for_queue(Q).unwrap(),
            &mut scratch,
        )
        .unwrap_err(),
        ChainError::IndirectCycle { index: 0 }
    );
}

/// A 0-length writable descriptor commits with zero writable capacity:
/// `complete(0)` is legal, `complete(1)` is a typed
/// `UsedLenExceedsWritable`, and non-empty I/O on the buffer is
/// `EmptyDescriptor` while empty I/O succeeds.
#[test]
fn zero_len_chain_acquire_complete_and_io_edges() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = live_queue(&mem, Q, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();

    mem.with_mut(|m| {
        m.put(DESC_GPA, &encode_descriptor(0x8000, 0, VIRTQ_DESC_F_WRITE, 0));
        // avail: idx=1, ring[0]=0
        m.put(AVAIL_GPA + 2, &1u16.to_le_bytes());
        m.put(AVAIL_GPA + 4, &0u16.to_le_bytes());
    });

    let mut sp = Sp::new(Q as usize);
    let mut scratch = sp.scratch();
    let order = NopQueueMemoryOrdering;
    let mut lease = match q
        .active_mut()
        .unwrap()
        .acquire_next(
            &op,
            &mem,
            ChainLimits::for_queue(Q).unwrap(),
            &mut scratch,
            &order,
        )
        .unwrap()
    {
        PollResult::Acquired(a) => a,
        PollResult::Empty => panic!("expected acquired"),
    };
    assert_eq!(lease.writable_capacity(), 0);
    assert_eq!(lease.len(), 1);

    // Empty I/O on a 0-len buffer is a no-op Ok; non-empty is typed.
    let mut io_err = None;
    let mut io_ok = false;
    lease.for_each_writable(|mut b| {
        io_ok = b.write(&mut mem, 0, &[]).is_ok();
        io_err = Some(b.write(&mut mem, 0, &[0xAA]).unwrap_err());
    });
    assert!(io_ok);
    assert_eq!(io_err, Some(BufferIoError::EmptyDescriptor));

    // used_len above zero capacity -> typed rejection, lease stays live.
    assert_eq!(
        lease.complete(&mut mem, &order, 1).unwrap_err(),
        RingError::UsedLenExceedsWritable {
            used_len: 1,
            capacity: 0,
        }
    );
    assert!(lease.is_acquired());
    lease.complete(&mut mem, &order, 0).unwrap();
    drop(lease);
    assert_eq!(q.active().unwrap().next_used_idx(), 1);
    // The published used element carries len 0 for head 0.
    assert_eq!(read_u32_at(&mem, USED_GPA + 4), 0);
    assert_eq!(read_u32_at(&mem, USED_GPA + 8), 0);
}

/// Avail-ring boundary: `pending == queue_size` is a legal full ring;
/// `pending == queue_size + 1` is a driver bug (`AvailOverrun`).
#[test]
fn acquire_avail_overrun_boundary() {
    let mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = live_queue(&mem, Q, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();

    mem.with_mut(|m| {
        for i in 0..Q {
            m.put(
                DESC_GPA + u64::from(i) * 16,
                &encode_descriptor(0x8000, 4, VIRTQ_DESC_F_WRITE, 0),
            );
            m.put(AVAIL_GPA + 4 + 2 * u64::from(i), &i.to_le_bytes());
        }
    });
    let order = NopQueueMemoryOrdering;
    let limits = ChainLimits::for_queue(Q).unwrap();

    // pending == q: legal — first chain acquires.
    let mut sp = Sp::new(Q as usize);
    let mut scratch = sp.scratch();
    mem.with_mut(|m| m.put(AVAIL_GPA + 2, &Q.to_le_bytes()));
    let lease = match q
        .active_mut()
        .unwrap()
        .acquire_next(&op, &mem, limits, &mut scratch, &order)
        .unwrap()
    {
        PollResult::Acquired(a) => a,
        PollResult::Empty => panic!("full ring must acquire"),
    };
    lease.abort();

    // pending == q + 1: overrun — the delta can never be legal.
    mem.with_mut(|m| m.put(AVAIL_GPA + 2, &(Q + 1).to_le_bytes()));
    let mut scratch = sp.scratch();
    assert_eq!(
        q.active_mut()
            .unwrap()
            .acquire_next(&op, &mem, limits, &mut scratch, &order)
            .unwrap_err(),
        RingError::AvailOverrun {
            last: 0,
            observed: Q + 1,
        }
    );
}

// ─── (c) used-ring wrap ─────────────────────────────────────────────────

/// More completions than the queue size: used elements must land at
/// `idx % queue_size` — the ring wraps within its slots while `used.idx`
/// keeps counting monotonically.
#[test]
fn used_ring_slot_wraps_mod_queue_size() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = live_queue(&mem, Q, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();

    // Distinct heads and used lens per completion prove the wrap lands in
    // the right slot with the right contents.
    mem.with_mut(|m| {
        for i in 0..Q {
            m.put(
                DESC_GPA + u64::from(i) * 16,
                &encode_descriptor(0x8000 + u64::from(i) * 0x100, 8, VIRTQ_DESC_F_WRITE, 0),
            );
        }
    });
    let order = NopQueueMemoryOrdering;
    let limits = ChainLimits::for_queue(Q).unwrap();
    let mut sp = Sp::new(Q as usize);
    let mut scratch = sp.scratch();

    const ITERS: u16 = Q + 2; // drive slots 0,1,2,3,0,1
    for i in 0..ITERS {
        let head = i % Q; // head must be a valid descriptor index (< queue size)
        mem.with_mut(|m| {
            m.put(AVAIL_GPA + 2, &(i + 1).to_le_bytes());
            m.put(AVAIL_GPA + 4 + 2 * u64::from(i % Q), &head.to_le_bytes());
        });
        let mut lease = match q
            .active_mut()
            .unwrap()
            .acquire_next(&op, &mem, limits, &mut scratch, &order)
            .unwrap()
        {
            PollResult::Acquired(a) => a,
            PollResult::Empty => panic!("iteration {i}: expected acquired"),
        };
        assert_eq!(lease.head(), head);
        lease.complete(&mut mem, &order, u32::from(i) + 1).unwrap();
        drop(lease);
    }

    let a = q.active().unwrap();
    assert_eq!(a.next_avail_idx(), ITERS);
    assert_eq!(a.next_used_idx(), ITERS);
    assert!(!a.has_in_flight());
    // used.idx counts monotonically — no modulo applied to the counter.
    assert_eq!(read_u16_at(&mem, USED_GPA + 2), ITERS);
    // Slot s holds the LAST completion i with i % Q == s.
    // i=4 -> slot 0 (head 0, len 5); i=5 -> slot 1 (head 1, len 6);
    // i=2 -> slot 2 (head 2, len 3); i=3 -> slot 3 (head 3, len 4).
    let expected = [(0u16, 5u32), (1, 6), (2, 3), (3, 4)];
    for (slot, (head, len)) in expected.iter().enumerate() {
        let base = USED_GPA + 4 + 8 * slot as u64;
        assert_eq!(read_u32_at(&mem, base), u32::from(*head), "slot {slot} id");
        assert_eq!(read_u32_at(&mem, base + 4), *len, "slot {slot} len");
    }
}

/// Full u16 wrap: after 2^16 completions `next_used`/`next_avail` and the
/// guest-visible `used.idx` must wrap to 0 and keep counting — and the
/// elements around the wrap boundary must land in the right ring slots.
/// This is the long-haul wrap test: every u16 index value is exercised.
#[test]
fn used_ring_wraps_u16_index() {
    let mut mem = ByteMemoryCell::new(0x40000);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = features_basic(&st);
    live_status(&neg, &mut st);
    let mut q = live_queue(&mem, Q, &st);
    let op = st.operational(neg.negotiated().unwrap()).unwrap();

    mem.with_mut(|m| {
        for i in 0..Q as u64 {
            m.put(
                DESC_GPA + i * 16,
                &encode_descriptor(0x8000 + i * 0x100, 8, VIRTQ_DESC_F_WRITE, 0),
            );
        }
    });
    let order = NopQueueMemoryOrdering;
    let limits = ChainLimits::for_queue(Q).unwrap();
    let mut sp = Sp::new(Q as usize);
    let mut scratch = sp.scratch();

    // Track the expected (head, len) each used slot must hold at the end:
    // slot s's last writer is the largest i < total with i % Q == s.
    let mut expected = [(0u16, 0u32); 4];
    let total: u64 = 0x1_0002; // one full u16 wrap plus two extra completions
    for i in 0..total {
        let avail_idx = (i as u16).wrapping_add(1);
        let head = ((i * 3) % 4) as u16; // permuted, always < queue size
        let used_len = ((i % 8) + 1) as u32;
        expected[(i % 4) as usize] = (head, used_len);
        mem.with_mut(|m| {
            m.put(AVAIL_GPA + 2, &avail_idx.to_le_bytes());
            m.put(AVAIL_GPA + 4 + 2 * (i % Q as u64), &head.to_le_bytes());
        });
        let mut lease = match q
            .active_mut()
            .unwrap()
            .acquire_next(&op, &mem, limits, &mut scratch, &order)
            .unwrap()
        {
            PollResult::Acquired(a) => a,
            PollResult::Empty => panic!("iteration {i}: expected acquired"),
        };
        assert_eq!(
            lease.head(),
            head,
            "iteration {i}: avail entry must wrap mod queue size"
        );
        lease.complete(&mut mem, &order, used_len).unwrap();
        drop(lease);
        if i == 0xFFFF {
            // Completion 65536: the u16 index wrapped to 0 exactly once.
            let a = q.active().unwrap();
            assert_eq!(a.next_used_idx(), 0, "used idx must wrap u16 at 2^16");
            assert_eq!(a.next_avail_idx(), 0, "avail cursor must wrap u16 at 2^16");
            assert_eq!(read_u16_at(&mem, USED_GPA + 2), 0);
        }
    }
    let a = q.active().unwrap();
    assert_eq!(a.next_used_idx(), 2);
    assert_eq!(a.next_avail_idx(), 2);
    assert!(!a.has_in_flight());
    assert_eq!(read_u16_at(&mem, USED_GPA + 2), 2);
    for (slot, (head, len)) in expected.iter().enumerate() {
        let base = USED_GPA + 4 + 8 * slot as u64;
        assert_eq!(read_u32_at(&mem, base), u32::from(*head), "slot {slot} id");
        assert_eq!(read_u32_at(&mem, base + 4), *len, "slot {slot} len");
    }
}

/// `need_event` / `pending_avail` pure-function wrap boundaries (the
/// EVENT_IDX comparison and avail delta both use wrapping u16 math).
#[test]
fn wrap_arithmetic_boundaries() {
    let _g = crate::test_sync::lock();

    // pending: full u16 domain behaves correctly around the seam.
    assert_eq!(pending_avail(0xFFFF, 0), 1);
    assert_eq!(pending_avail(0xFFFE, 0x0001), 3);
    assert_eq!(pending_avail(7, 7), 0);

    // need_event is the spec formula (VirtIO 2.6.8.1, identical to Linux
    // vring_need_event): notify iff (new - event - 1) < (new - old) in
    // wrapping u16 math — the shifted index domain means event == old is
    // covered but event past new is not.
    assert!(need_event(0xFFFF, 0, 0xFFFE)); // (0-0xFFFF-1)=0 < (0-0xFFFE)=2
    assert!(need_event(0, 1, 0xFFFE)); // (1-0-1)=0 < (1-0xFFFE)=3
    assert!(need_event(0xFFFE, 0, 0xFFFE)); // 1 < 2
    assert!(!need_event(0, 0, 0xFFFE)); // 0xFFFF !< 2 — past the wrap seam
    assert!(!need_event(1, 0, 0xFFFE)); // 0xFFFE !< 2 — beyond new_idx
    assert!(need_event(3, 4, 2)); // 0 < 2
    assert!(!need_event(1, 4, 2)); // 2 !< 2 — outside
}

// ─── (b) map/unmap overlap contract ─────────────────────────────────────

/// REGRESSION PIN: `record_window` must refuse window shapes the retire
/// math can never clear — `len == 0` (empty record; the overlap test's
/// `iova < window_end` half can never hold for it) and `iova + len` /
/// `hpa + len` overflow (checked_add -> `None` -> never overlaps).
/// Previously such a record wedged the single-live-window slot forever:
/// every exact-match unmap reported success but retired nothing, and no
/// new map could be recorded.
#[test]
fn record_window_rejects_unretirable_shapes() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    // len == 0
    assert_eq!(
        record_window(
            handle,
            DmaWindow {
                iova: WIN_IOVA,
                hpa: WIN_HPA,
                len: 0,
            },
        ),
        Err(HandoffError::Integration(IntegrationError::EmptyDescriptor))
    );
    // iova + len overflow
    assert_eq!(
        record_window(
            handle,
            DmaWindow {
                iova: u64::MAX - 0x800,
                hpa: WIN_HPA,
                len: 0x1000,
            },
        ),
        Err(HandoffError::Integration(IntegrationError::RangeOverflow))
    );
    // hpa + len overflow
    assert_eq!(
        record_window(
            handle,
            DmaWindow {
                iova: WIN_IOVA,
                hpa: u64::MAX - 0x800,
                len: 0x1000,
            },
        ),
        Err(HandoffError::Integration(IntegrationError::RangeOverflow))
    );
    // The slot is still free: a well-formed record lands.
    record_default_window(handle);
    // Malformed shapes are refused even while a window is live — the
    // argument-shape check precedes the single-window liveness check.
    assert_eq!(
        record_window(
            handle,
            DmaWindow {
                iova: WIN_IOVA,
                hpa: WIN_HPA,
                len: 0,
            },
        ),
        Err(HandoffError::Integration(IntegrationError::EmptyDescriptor))
    );
    crate::virtio::handoff::reset_devices();
}

/// Double-map attempts are refused while a window is live — whether the
/// second window overlaps the first or is fully disjoint. The recorded
/// first window is never silently replaced.
#[test]
fn record_window_refuses_overlapping_and_disjoint_second_map() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    record_default_window(handle);
    // Overlapping the live window's tail.
    assert_eq!(
        record_window(
            handle,
            DmaWindow {
                iova: WIN_IOVA + 0x800,
                hpa: 0x0300_0000,
                len: 0x1000,
            },
        ),
        Err(HandoffError::OrderingViolation)
    );
    // Fully disjoint.
    assert_eq!(
        record_window(
            handle,
            DmaWindow {
                iova: 0x5000_0000,
                hpa: 0x0300_0000,
                len: 0x1000,
            },
        ),
        Err(HandoffError::OrderingViolation)
    );
    // Identity re-map of the very same window is still refused — the
    // first record is authoritative until retired.
    assert_eq!(
        record_window(
            handle,
            DmaWindow {
                iova: WIN_IOVA,
                hpa: WIN_HPA,
                len: WIN_LEN,
            },
        ),
        Err(HandoffError::OrderingViolation)
    );
    {
        let table = VIRTIO_DEVICES.lock();
        let w = table[handle as usize].as_ref().unwrap().window.unwrap();
        assert_eq!(w.hpa, WIN_HPA, "first record must not be clobbered");
    }
    crate::virtio::handoff::reset_devices();
}

/// Partial-overlap unmap requests are rejected by the exact-match gate —
/// the verb names the whole recorded window or it unmaps nothing.
/// (The overlap-based `retire_window` is the post-commit side; the gate
/// is the rejection point for anything that is not the whole window.)
#[test]
fn unmap_gate_rejects_partial_overlaps() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    record_default_window(handle);
    let table = VIRTIO_DEVICES.lock();
    let entry = table[handle as usize].as_ref().unwrap();
    // Starts inside the window, runs past its end.
    assert_eq!(
        unmap_window_exact(entry, WIN_IOVA + WIN_LEN / 2, WIN_LEN),
        Err(HandoffError::WindowNotMapped)
    );
    // Starts before the window, ends inside it.
    assert_eq!(
        unmap_window_exact(entry, WIN_IOVA - WIN_LEN / 2, WIN_LEN),
        Err(HandoffError::WindowNotMapped)
    );
    // Overlaps the window's head only (same end boundary, larger start
    // shift): [WIN_IOVA - 0x800, WIN_IOVA + 0x800).
    assert_eq!(
        unmap_window_exact(entry, WIN_IOVA - 0x800, WIN_LEN),
        Err(HandoffError::WindowNotMapped)
    );
    // Adjacent before (touching, not overlapping).
    assert_eq!(
        unmap_window_exact(entry, WIN_IOVA - WIN_LEN, WIN_LEN),
        Err(HandoffError::WindowNotMapped)
    );
    // Adjacent after (touching, not overlapping).
    assert_eq!(
        unmap_window_exact(entry, WIN_IOVA + WIN_LEN, WIN_LEN),
        Err(HandoffError::WindowNotMapped)
    );
    // Exact iova, shorter len — a prefix subrange is still not exact.
    assert_eq!(
        unmap_window_exact(entry, WIN_IOVA, WIN_LEN / 2),
        Err(HandoffError::WindowNotMapped)
    );
    drop(table);
    crate::virtio::handoff::reset_devices();
}

/// REGRESSION PIN: `retire_window` implements intersect-based record
/// invalidation (the emulated-IOMMU arm treats the record as the
/// authoritative translation). Pin its edge semantics precisely:
///   - ANY nonzero overlap retires (partial included — the record
///     describes one contiguous window, so a partial unmap invalidates
///     it whole);
///   - ranges that only TOUCH the window boundary do not overlap;
///   - REGRESSION: a `len == 0` unmap names the empty set — it overlaps
///     nothing even when positioned strictly inside the window.
#[test]
fn retire_window_overlap_and_empty_unmap_semantics() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    record_default_window(handle);
    // Empty unmap inside the window: must NOT retire.
    assert!(
        !retire_window(handle, WIN_IOVA + 1, 0),
        "zero-length unmap overlaps nothing"
    );
    {
        let table = VIRTIO_DEVICES.lock();
        assert!(
            table[handle as usize].as_ref().unwrap().window.is_some(),
            "empty unmap must leave the live record intact"
        );
    }
    // Touching-boundary ranges do not overlap.
    assert!(!retire_window(handle, WIN_IOVA + WIN_LEN, 0x800));
    assert!(!retire_window(handle, WIN_IOVA - 0x800, 0x800));
    {
        let table = VIRTIO_DEVICES.lock();
        assert!(table[handle as usize].as_ref().unwrap().window.is_some());
    }
    // Partial overlap retires the record whole (intersect semantics).
    assert!(retire_window(handle, WIN_IOVA + 0x800, 0x2000));
    {
        let table = VIRTIO_DEVICES.lock();
        assert!(table[handle as usize].as_ref().unwrap().window.is_none());
    }
    // Re-record, then an unmap fully containing the window retires it.
    record_default_window(handle);
    assert!(retire_window(handle, WIN_IOVA - 0x1000, 0x4000));
    // Repeated retire of an already-retired range: nothing to retire.
    assert!(!retire_window(handle, WIN_IOVA - 0x1000, 0x4000));
    // Retire on an unknown handle is false, never a panic.
    assert!(!retire_window(3, WIN_IOVA, WIN_LEN));
    assert!(!retire_window(u64::MAX, WIN_IOVA, WIN_LEN));
    crate::virtio::handoff::reset_devices();
}

/// The DMA authority's `add_range` surface rejects a second authorized
/// range overlapping an existing one — the map-path authorization step
/// fails closed before any window record exists.
#[test]
fn authorize_range_rejects_overlapping_add() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    // [0x1000_8000, 0x1000_9000) overlaps the mock RW window
    // [0x1000_0000, 0x1001_0000).
    assert_eq!(
        authorize_range(handle, 0x1000_8000, 0x1000),
        Err(HandoffError::Integration(
            IntegrationError::AuthorityRangeOverlap
        ))
    );
    // A disjoint range is still accepted.
    authorize_range(handle, 0x3000_0000, 0x1000).expect("disjoint range ok");
    crate::virtio::handoff::reset_devices();
}

/// Queue-gate DMA-window edge: a ring base whose byte extent overflows
/// u64 is `NotAuthorized(RangeOverflow)`, never a wrapped probe.
#[test]
fn setup_rejects_ring_extent_u64_overflow() {
    let _g = crate::test_sync::lock();

    let auth = create_mock_authority();
    let queues: [Option<ArmedQueue>; MAX_TRACKED_QUEUES] = [None; MAX_TRACKED_QUEUES];
    let args = QueueSetupArgs {
        queue_index: 0,
        queue_size: 8,
        desc_iova: 0xFFFF_FFFF_FFFF_FFF0, // 16-aligned, extent wraps u64
        avail_iova: 0x1000_0100,
        used_iova: 0x1000_0180,
    };
    assert_eq!(
        validate_queue_setup(&auth, 1, 256, &queues, &args),
        Err(QueueGateError::NotAuthorized {
            region: RingRegion::Desc,
            err: IntegrationError::RangeOverflow,
        })
    );
    // And the grant-bound helper itself treats overflow as out-of-bounds.
    assert!(!mmio_within_grant(u64::MAX - 1, 2, u64::MAX));
}

// ─── (d) live window vs post-retire ordering ────────────────────────────

/// The gate's `Ok` is NOT a retire: between `unmap_window_exact` success
/// and the post-commit `retire_window` call the record stays live — a
/// second map in that window is refused, and only after retire does the
/// device accept a new window. This is the commit-then-retire ordering
/// the dispatch arm depends on.
#[test]
fn unmap_gate_success_does_not_retire_until_commit() {
    let _g = crate::test_sync::lock();

    let handle = registered_handle();
    record_default_window(handle);

    // Gate passes but nothing has been retired yet.
    {
        let table = VIRTIO_DEVICES.lock();
        let entry = table[handle as usize].as_ref().unwrap();
        assert!(unmap_window_exact(entry, WIN_IOVA, WIN_LEN).is_ok());
        assert!(
            entry.window.is_some(),
            "gate Ok is not a retire — record must still be live"
        );
    }
    // While live (post-gate, pre-retire) a second map is still refused.
    assert_eq!(
        record_window(
            handle,
            DmaWindow {
                iova: 0x5000_0000,
                hpa: 0x0300_0000,
                len: 0x2000,
            },
        ),
        Err(HandoffError::OrderingViolation)
    );

    // Post-commit retire frees the slot.
    assert!(retire_window(handle, WIN_IOVA, WIN_LEN));
    {
        let table = VIRTIO_DEVICES.lock();
        let entry = table[handle as usize].as_ref().unwrap();
        assert!(entry.window.is_none());
        // The retired window no longer matches the gate.
        assert_eq!(
            unmap_window_exact(entry, WIN_IOVA, WIN_LEN),
            Err(HandoffError::WindowNotMapped)
        );
    }
    // After retire a new map is accepted — full map->unmap->map cycle.
    record_window(
        handle,
        DmaWindow {
            iova: 0x5000_0000,
            hpa: 0x0300_0000,
            len: 0x2000,
        },
    )
    .expect("re-map after retire ok");
    {
        let table = VIRTIO_DEVICES.lock();
        let entry = table[handle as usize].as_ref().unwrap();
        // The new window — not the retired one — is what unmaps now.
        assert_eq!(
            unmap_window_exact(entry, WIN_IOVA, WIN_LEN),
            Err(HandoffError::WindowNotMapped)
        );
        assert_eq!(
            unmap_window_exact(entry, 0x5000_0000, 0x2000)
                .unwrap()
                .hpa,
            0x0300_0000
        );
    }
    crate::virtio::handoff::reset_devices();
}
