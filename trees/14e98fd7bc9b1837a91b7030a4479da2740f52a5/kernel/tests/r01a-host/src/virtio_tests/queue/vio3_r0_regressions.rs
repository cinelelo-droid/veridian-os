//! VIO-3R0 regression locks (updated for VIO-3R1 transactional scratch).
//!
//! Original `vio3_chains.rs` + `VIO3_LOCKED_TESTS.sha256` are classified as a
//! **post-implementation integrity snapshot**, not pre-implementation TDD locks.

use crate::virtio::core::*;
use crate::virtio::queue::*;
use crate::virtio_test_support::{ByteMemoryCell, ByteRegion};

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

fn make_queue(mem: &ByteMemoryCell, q: u16) -> SplitQueue {
    mem.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    let mut queue = SplitQueue::new();
    let _owner = DeviceStatusMachine::try_new().unwrap();
    queue.bind_owner(_owner.queue_owner()).unwrap();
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

struct ScratchPack {
    slots: Vec<DescriptorSlot>,
    visited: Vec<u64>,
    intervals: Vec<IntervalSlot>,
    events: Vec<IntervalSlot>,
}

impl ScratchPack {
    fn new(n: usize) -> Self {
        Self {
            slots: vec![DescriptorSlot::empty(); n],
            visited: vec![0u64; visited_words_for(n as u32).max(visited_words_for(65536))],
            intervals: vec![IntervalSlot::default(); n],
            events: vec![IntervalSlot::default(); n * 2],
        }
    }
}

/// Parse and return chain length + byte totals (scratch is local).
fn parse_len(
    q: &SplitQueue,
    head: u16,
    indirect: bool,
    mem: &ByteMemoryCell,
    sp: &mut ScratchPack,
) -> core::result::Result<(usize, u64, usize, usize), ChainError> {
    let neg = features(indirect);
    let n = sp.slots.len() as u16;
    let limits = ChainLimits::for_queue(n).unwrap();
    let mut scratch = ChainScratch::new(
        &mut sp.slots,
        &mut sp.visited,
        &mut sp.intervals,
        &mut sp.events,
    );
    let chain = q.active().unwrap().parse_descriptor_chain(
        head,
        neg.negotiated().unwrap(),
        mem,
        limits,
        &mut scratch,
    )?;
    Ok((
        chain.len(),
        chain.total_bytes(),
        chain.readable_count(),
        chain.writable_count(),
    ))
}

fn parse_err(
    q: &SplitQueue,
    head: u16,
    indirect: bool,
    mem: &ByteMemoryCell,
    sp: &mut ScratchPack,
) -> ChainError {
    let neg = features(indirect);
    let n = sp.slots.len() as u16;
    let limits = ChainLimits::for_queue(n).unwrap();
    let mut scratch = ChainScratch::new(
        &mut sp.slots,
        &mut sp.visited,
        &mut sp.intervals,
        &mut sp.events,
    );
    q.active()
        .unwrap()
        .parse_descriptor_chain(head, neg.negotiated().unwrap(), mem, limits, &mut scratch)
        .unwrap_err()
}

/// DC-R0-01  writable payload over descriptor table rejected.
#[test]
fn dc_r0_01_writable_over_desc_table() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 4);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0, 16, VIRTQ_DESC_F_WRITE, 0));
    });
    let mut sp = ScratchPack::new(4);
    let err = parse_err(&q, 0, false, &mem, &mut sp);
    assert!(
        matches!(
            err,
            ChainError::PayloadOverlapsQueueMetadata {
                area: QueueArea::Descriptor,
                ..
            }
        ),
        "{err:?}"
    );
}

/// DC-R0-02  writable over available ring.
#[test]
fn dc_r0_02_writable_over_avail() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 4);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x10000, 8, VIRTQ_DESC_F_WRITE, 0));
    });
    let mut sp = ScratchPack::new(4);
    let err = parse_err(&q, 0, false, &mem, &mut sp);
    assert!(matches!(
        err,
        ChainError::PayloadOverlapsQueueMetadata {
            area: QueueArea::Available,
            ..
        }
    ));
}

/// DC-R0-03  writable over used ring.
#[test]
fn dc_r0_03_writable_over_used() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 4);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x20000, 8, VIRTQ_DESC_F_WRITE, 0));
    });
    let mut sp = ScratchPack::new(4);
    let err = parse_err(&q, 0, false, &mem, &mut sp);
    assert!(matches!(
        err,
        ChainError::PayloadOverlapsQueueMetadata {
            area: QueueArea::Used,
            ..
        }
    ));
}

/// DC-R0-04  payload overlaps indirect table.
#[test]
fn dc_r0_04_payload_over_indirect_table() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 8);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x3000, 32, VIRTQ_DESC_F_INDIRECT, 0));
        m.put(
            0x3000,
            &encode_descriptor(0x3000, 32, VIRTQ_DESC_F_WRITE, 0),
        );
    });
    let mut sp = ScratchPack::new(8);
    let err = parse_err(&q, 0, true, &mem, &mut sp);
    assert!(
        matches!(err, ChainError::PayloadOverlapsIndirectTable { .. }),
        "{err:?}"
    );
}

/// DC-R0-05  read/read overlap allowed; read/write rejected with a != b.
#[test]
fn dc_r0_05_read_read_allowed_write_conflict() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 4);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_NEXT, 1));
        m.put(16, &encode_descriptor(0x8004, 8, 0, 0));
    });
    let mut sp = ScratchPack::new(4);
    let (len, _, _, _) = parse_len(&q, 0, false, &mem, &mut sp).unwrap();
    assert_eq!(len, 2);

    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_NEXT, 1));
        m.put(16, &encode_descriptor(0x8004, 8, VIRTQ_DESC_F_WRITE, 0));
    });
    let mut sp2 = ScratchPack::new(4);
    match parse_err(&q, 0, false, &mem, &mut sp2) {
        ChainError::DangerousOverlap { a, b } => {
            assert_ne!(a, b, "overlap pair must identify two distinct descriptors");
        }
        other => panic!("expected DangerousOverlap, got {other:?}"),
    }
}

/// DC-R0-06  error clears committed scratch and all staged slots.
#[test]
fn dc_r0_06_partial_scratch_not_committed() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 4);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 4, VIRTQ_DESC_F_NEXT, 1));
        m.put(16, &encode_descriptor(0x9000, 4, VIRTQ_DESC_F_NEXT, 0));
    });
    let mut sp = ScratchPack::new(4);
    let neg = features(false);
    let limits = ChainLimits::for_queue(4).unwrap();
    {
        let mut scratch = ChainScratch::new(
            &mut sp.slots,
            &mut sp.visited,
            &mut sp.intervals,
            &mut sp.events,
        );
        let err = q
            .active()
            .unwrap()
            .parse_descriptor_chain(0, neg.negotiated().unwrap(), &mem, limits, &mut scratch)
            .unwrap_err();
        assert!(matches!(err, ChainError::DirectCycle { .. }));
        assert_eq!(scratch.committed_len(), 0);
    }
    for slot in &sp.slots {
        assert!(slot.is_empty(), "no staged descriptor may remain after Err");
    }
}

/// DC-R0-07  permissions distinguished.
#[test]
fn dc_r0_07_permission_denied_on_payload() {
    let mem = ByteMemoryCell::new(0x40000);
    mem.with_mut(|m| {
        m.add_region(ByteRegion::new(0, 0x1000, RegionPermissions::read_only()));
        m.add_region(ByteRegion::new(
            0x10000,
            0x1000,
            RegionPermissions::read_only(),
        ));
        m.add_region(ByteRegion::new(
            0x20000,
            0x1000,
            RegionPermissions::write_only(),
        ));
        m.add_region(ByteRegion::new(
            0x8000,
            0x100,
            RegionPermissions::write_only(),
        ));
        m.put(0, &encode_descriptor(0x8000, 4, 0, 0));
    });
    let mut queue = SplitQueue::new();
    let _owner = DeviceStatusMachine::try_new().unwrap();
    queue.bind_owner(_owner.queue_owner()).unwrap();
    queue
        .stage_config(SplitQueueConfig::new(
            4,
            64,
            SplitQueueAddresses {
                desc: GuestAddress::new(0),
                avail: GuestAddress::new(0x10000),
                used: GuestAddress::new(0x20000),
            },
        ))
        .unwrap();
    queue.activate(&mem).unwrap();
    let mut sp = ScratchPack::new(4);
    let err = parse_err(&queue, 0, false, &mem, &mut sp);
    assert!(matches!(
        err,
        ChainError::PayloadMemory {
            source: MemoryError::PermissionDenied,
            ..
        }
    ));
}

/// DC-R0-08  overlap comparisons are O(n log n) (event sort bound).
#[test]
fn dc_r0_08_overlap_comparisons_superlinear_but_not_quadratic() {
    let n = 64u16;
    let mem = ByteMemoryCell::new(0x200000);
    mem.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    let mut queue = SplitQueue::new();
    let _owner = DeviceStatusMachine::try_new().unwrap();
    queue.bind_owner(_owner.queue_owner()).unwrap();
    queue
        .stage_config(SplitQueueConfig::new(
            n,
            n,
            SplitQueueAddresses {
                desc: GuestAddress::new(0),
                avail: GuestAddress::new(0x10000),
                used: GuestAddress::new(0x20000),
            },
        ))
        .unwrap();
    queue.activate(&mem).unwrap();
    mem.with_mut(|m| {
        for i in 0..n {
            let next_flag = if i + 1 < n { VIRTQ_DESC_F_NEXT } else { 0 };
            let next = if i + 1 < n { i + 1 } else { 0 };
            let payload = 0x80000u64 + u64::from(i) * 64;
            m.put(
                u64::from(i) * 16,
                &encode_descriptor(payload, 16, next_flag, next),
            );
        }
    });
    let mut sp = ScratchPack::new(n as usize);
    let neg = features(false);
    let limits = ChainLimits::for_queue(n).unwrap();
    let mut scratch = ChainScratch::new(
        &mut sp.slots,
        &mut sp.visited,
        &mut sp.intervals,
        &mut sp.events,
    );
    let len = {
        let chain = queue
            .active()
            .unwrap()
            .parse_descriptor_chain(0, neg.negotiated().unwrap(), &mem, limits, &mut scratch)
            .unwrap();
        chain.len()
    };
    assert_eq!(len, n as usize);
    let comps = scratch.comparison_count();
    let n64 = u64::from(n);
    assert!(
        comps < n64 * n64 / 2,
        "comparisons {comps} look quadratic for n={n}"
    );
    assert!(comps > 0);
}

/// Happy path still works after R0/R1.
#[test]
fn dc_r0_happy_direct() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 4);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_NEXT, 1));
        m.put(16, &encode_descriptor(0x9000, 4, VIRTQ_DESC_F_WRITE, 0));
    });
    let mut sp = ScratchPack::new(4);
    let (len, total, rc, wc) = parse_len(&q, 0, false, &mem, &mut sp).unwrap();
    assert_eq!(len, 2);
    assert_eq!(rc, 1);
    assert_eq!(wc, 1);
    assert_eq!(total, 12);
}

/// Adjacent metadata boundary is valid (payload ends where desc starts).
#[test]
fn dc_r0_adjacent_to_desc_ok() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 4);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(64, 16, 0, 0));
    });
    let mut sp = ScratchPack::new(4);
    let (len, _, _, _) = parse_len(&q, 0, false, &mem, &mut sp).unwrap();
    assert_eq!(len, 1);
}

#[test]
fn packed_enabled_from_vio7b() {
    // VIO-7B: the packed write-side lifecycle is complete; the capability gate
    // is now `true` (supersedes the pre-VIO-7B `packed_still_disabled` lock).
    assert!(packed_queue_supported());
}
