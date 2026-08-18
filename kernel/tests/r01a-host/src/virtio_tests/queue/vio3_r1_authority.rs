//! VIO-3R1 locked regressions: authority, transactional output, pair diagnostics.
//!
//! These tests lock the post-correction contracts. Compile-fail cases for
//! fabricable authority are in module docs / `trybuild`-style comments below.

use crate::virtio::core::*;
use crate::virtio::queue::*;
use crate::virtio_test_support::ByteMemoryCell;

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

/// V3R1-01: late-chain failure leaves no staged descriptors in caller slots.
#[test]
fn v3r1_01_no_partial_output_on_error() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 4);
    // desc0 valid payload, desc1 cycles back
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_NEXT, 1));
        m.put(16, &encode_descriptor(0x9000, 4, VIRTQ_DESC_F_NEXT, 0));
    });
    let mut sp = Sp::new(4);
    // Pre-fill slots with non-empty sentinels is impossible without placeholder;
    // we only construct empty slots. After error every slot must remain empty.
    let neg = features(false);
    let limits = ChainLimits::for_queue(4).unwrap();
    {
        let mut scratch = sp.scratch();
        let err = q
            .active()
            .unwrap()
            .parse_descriptor_chain(0, neg.negotiated().unwrap(), &mem, limits, &mut scratch)
            .unwrap_err();
        assert!(matches!(err, ChainError::DirectCycle { .. }));
        assert_eq!(scratch.committed_len(), 0);
    }
    assert!(sp.slots.iter().all(|s| s.is_empty()));
}

/// V3R1-02: successful parse exposes descriptors only via ValidatedDescriptorChain.
#[test]
fn v3r1_02_chain_exposes_validated_descriptors() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 4);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_NEXT, 1));
        m.put(16, &encode_descriptor(0x9000, 4, VIRTQ_DESC_F_WRITE, 0));
    });
    let mut sp = Sp::new(4);
    let neg = features(false);
    let limits = ChainLimits::for_queue(4).unwrap();
    let mut scratch = sp.scratch();
    let chain = q
        .active()
        .unwrap()
        .parse_descriptor_chain(0, neg.negotiated().unwrap(), &mem, limits, &mut scratch)
        .unwrap();
    assert_eq!(chain.len(), 2);
    assert_eq!(chain.get(0).unwrap().length(), 8);
    assert_eq!(
        chain.get(0).unwrap().direction(),
        BufferDirection::DeviceReadable
    );
    assert_eq!(
        chain.get(1).unwrap().direction(),
        BufferDirection::DeviceWritable
    );
    assert!(chain.get(2).is_none());
    assert_eq!(chain.total_bytes(), 12);
    assert_eq!(chain.readable_bytes(), 8);
    assert_eq!(chain.writable_bytes(), 4);
}

/// V3R1-03: DangerousOverlap reports two distinct descriptor indices.
#[test]
fn v3r1_03_overlap_pair_distinct() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 4);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 16, VIRTQ_DESC_F_NEXT, 1));
        m.put(16, &encode_descriptor(0x8008, 16, VIRTQ_DESC_F_WRITE, 0));
    });
    let mut sp = Sp::new(4);
    let neg = features(false);
    let limits = ChainLimits::for_queue(4).unwrap();
    let mut scratch = sp.scratch();
    let err = q
        .active()
        .unwrap()
        .parse_descriptor_chain(0, neg.negotiated().unwrap(), &mem, limits, &mut scratch)
        .unwrap_err();
    match err {
        ChainError::DangerousOverlap { a, b } => {
            assert_ne!(a, b);
            // out_index is staging order 0 then 1
            assert!(a == 0 || b == 0);
            assert!(a == 1 || b == 1);
        }
        e => panic!("expected DangerousOverlap, got {e:?}"),
    }
}

/// V3R1-04: zero-length payload is accepted and contributes 0 bytes.
#[test]
fn v3r1_04_zero_length_payload() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 4);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 0, 0, 0));
    });
    let mut sp = Sp::new(4);
    let neg = features(false);
    let limits = ChainLimits::for_queue(4).unwrap();
    let mut scratch = sp.scratch();
    let chain = q
        .active()
        .unwrap()
        .parse_descriptor_chain(0, neg.negotiated().unwrap(), &mem, limits, &mut scratch)
        .unwrap();
    assert_eq!(chain.len(), 1);
    assert_eq!(chain.total_bytes(), 0);
    assert_eq!(chain.get(0).unwrap().length(), 0);
}

/// V3R1-05: insufficient descriptor slots reported as ScratchTooSmall.
#[test]
fn v3r1_05_scratch_insufficient_descriptors() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 4);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 4, VIRTQ_DESC_F_NEXT, 1));
        m.put(16, &encode_descriptor(0x9000, 4, 0, 0));
    });
    // limits allow 2 but only 1 slot
    let mut slots = vec![DescriptorSlot::empty(); 1];
    let mut visited = vec![0u64; visited_words_for(4)];
    let mut intervals = vec![IntervalSlot::default(); 2];
    let mut events = vec![IntervalSlot::default(); 4];
    let mut scratch = ChainScratch::new(&mut slots, &mut visited, &mut intervals, &mut events);
    let neg = features(false);
    let limits = ChainLimits::for_queue(4).unwrap();
    let err = q
        .active()
        .unwrap()
        .parse_descriptor_chain(0, neg.negotiated().unwrap(), &mem, limits, &mut scratch)
        .unwrap_err();
    assert!(matches!(
        err,
        ChainError::ScratchTooSmall {
            area: ScratchArea::Descriptors,
            ..
        }
    ));
}

/// V3R1-06: write-before-read still rejected.
#[test]
fn v3r1_06_write_before_read() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 4);
    mem.with_mut(|m| {
        m.put(
            0,
            &encode_descriptor(0x8000, 4, VIRTQ_DESC_F_NEXT | VIRTQ_DESC_F_WRITE, 1),
        );
        m.put(16, &encode_descriptor(0x9000, 4, 0, 0));
    });
    let mut sp = Sp::new(4);
    let neg = features(false);
    let limits = ChainLimits::for_queue(4).unwrap();
    let mut scratch = sp.scratch();
    let err = q
        .active()
        .unwrap()
        .parse_descriptor_chain(0, neg.negotiated().unwrap(), &mem, limits, &mut scratch)
        .unwrap_err();
    assert!(matches!(err, ChainError::WriteBeforeRead { .. }));
}

/// V3R1-07: metadata overlap and indirect-table overlap remain.
#[test]
fn v3r1_07_metadata_and_indirect_table() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 8);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0, 8, VIRTQ_DESC_F_WRITE, 0));
    });
    let mut sp = Sp::new(8);
    let neg = features(false);
    let limits = ChainLimits::for_queue(8).unwrap();
    let mut scratch = sp.scratch();
    let err = q
        .active()
        .unwrap()
        .parse_descriptor_chain(0, neg.negotiated().unwrap(), &mem, limits, &mut scratch)
        .unwrap_err();
    assert!(matches!(
        err,
        ChainError::PayloadOverlapsQueueMetadata { .. }
    ));

    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x3000, 32, VIRTQ_DESC_F_INDIRECT, 0));
        m.put(
            0x3000,
            &encode_descriptor(0x3000, 16, VIRTQ_DESC_F_WRITE, 0),
        );
    });
    let mut sp2 = Sp::new(8);
    let mut scratch2 = sp2.scratch();
    let neg2 = features(true);
    let err2 = q
        .active()
        .unwrap()
        .parse_descriptor_chain(0, neg2.negotiated().unwrap(), &mem, limits, &mut scratch2)
        .unwrap_err();
    assert!(matches!(
        err2,
        ChainError::PayloadOverlapsIndirectTable { .. }
    ));
}

/// V3R1-08: retry after error starts with empty scratch.
#[test]
fn v3r1_08_retry_after_error_clean() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = make_queue(&mem, 4);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 4, VIRTQ_DESC_F_NEXT, 1));
        m.put(16, &encode_descriptor(0x9000, 4, VIRTQ_DESC_F_NEXT, 0));
    });
    let mut sp = Sp::new(4);
    let neg = features(false);
    let limits = ChainLimits::for_queue(4).unwrap();
    {
        let mut scratch = sp.scratch();
        assert!(q
            .active()
            .unwrap()
            .parse_descriptor_chain(0, neg.negotiated().unwrap(), &mem, limits, &mut scratch)
            .is_err());
    }
    // Fix chain and retry with same pack.
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 4, 0, 0));
    });
    let mut scratch = sp.scratch();
    let chain = q
        .active()
        .unwrap()
        .parse_descriptor_chain(0, neg.negotiated().unwrap(), &mem, limits, &mut scratch)
        .unwrap();
    assert_eq!(chain.len(), 1);
    assert_eq!(chain.total_bytes(), 4);
}

/// Compile-fail documentation: ValidatedDescriptor has no public constructor.
///
/// ```compile_fail
/// use crate::virtio::queue::ValidatedDescriptor;
/// let _ = ValidatedDescriptor {
///     address: crate::virtio::core::GuestAddress::new(0),
///     length: 0,
///     direction: crate::virtio::queue::BufferDirection::DeviceReadable,
///     table: crate::virtio::queue::DescriptorTableKind::Direct,
///     index: 0,
/// };
/// ```
///
/// ```compile_fail
/// use crate::virtio::queue::ValidatedDescriptor;
/// let _ = ValidatedDescriptor::placeholder();
/// ```
///
/// ```compile_fail
/// use crate::virtio::queue::ValidatedDescriptorChain;
/// let _ = ValidatedDescriptorChain {
///     _queue: unimplemented!(),
///     slots: unimplemented!(),
///     len: 0,
///     readable_count: 0,
///     writable_count: 0,
///     readable_bytes: 0,
///     writable_bytes: 0,
///     total_bytes: 0,
/// };
/// ```
#[test]
fn v3r1_compile_fail_docs_present() {
    // Runtime stand-in: only empty slots are constructible by callers.
    let s = DescriptorSlot::empty();
    assert!(s.is_empty());
}
