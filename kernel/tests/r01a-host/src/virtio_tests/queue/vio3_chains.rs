//! VIO-3 acceptance tests (updated for VIO-3R1: scratch-only, no out_descs).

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

fn setup(mem: &ByteMemoryCell, q: u16) -> SplitQueue {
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

struct Pack {
    slots: Vec<DescriptorSlot>,
    visited: Vec<u64>,
    intervals: Vec<IntervalSlot>,
    events: Vec<IntervalSlot>,
}

impl Pack {
    fn new(n: usize) -> Self {
        Self {
            slots: vec![DescriptorSlot::empty(); n],
            visited: vec![0u64; visited_words_for(65536)],
            intervals: vec![IntervalSlot::default(); n],
            events: vec![IntervalSlot::default(); n * 2],
        }
    }
}

fn run(
    q: &SplitQueue,
    head: u16,
    indirect: bool,
    mem: &ByteMemoryCell,
    p: &mut Pack,
) -> core::result::Result<usize, ChainError> {
    let neg = features(indirect);
    let n = p.slots.len() as u16;
    let limits = ChainLimits::for_queue(n).unwrap();
    let mut scratch = ChainScratch::new(
        &mut p.slots,
        &mut p.visited,
        &mut p.intervals,
        &mut p.events,
    );
    let chain = q.active().unwrap().parse_descriptor_chain(
        head,
        neg.negotiated().unwrap(),
        mem,
        limits,
        &mut scratch,
    )?;
    Ok(chain.len())
}

#[test]
fn direct_chain_happy_path() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = setup(&mem, 4);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 8, VIRTQ_DESC_F_NEXT, 1));
        m.put(16, &encode_descriptor(0x9000, 4, VIRTQ_DESC_F_WRITE, 0));
    });
    let mut p = Pack::new(4);
    assert_eq!(run(&q, 0, false, &mem, &mut p).unwrap(), 2);
}

#[test]
fn direct_cycle_detected() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = setup(&mem, 4);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x8000, 1, VIRTQ_DESC_F_NEXT, 1));
        m.put(16, &encode_descriptor(0x8001, 1, VIRTQ_DESC_F_NEXT, 0));
    });
    let mut p = Pack::new(4);
    assert!(matches!(
        run(&q, 0, false, &mem, &mut p),
        Err(ChainError::DirectCycle { .. })
    ));
}

#[test]
fn write_before_read_rejected() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = setup(&mem, 4);
    mem.with_mut(|m| {
        m.put(
            0,
            &encode_descriptor(0x8000, 4, VIRTQ_DESC_F_NEXT | VIRTQ_DESC_F_WRITE, 1),
        );
        m.put(16, &encode_descriptor(0x9000, 4, 0, 0));
    });
    let mut p = Pack::new(4);
    assert!(matches!(
        run(&q, 0, false, &mem, &mut p),
        Err(ChainError::WriteBeforeRead { .. })
    ));
}

#[test]
fn indirect_requires_feature() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = setup(&mem, 4);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x3000, 16, VIRTQ_DESC_F_INDIRECT, 0));
        m.put(0x3000, &encode_descriptor(0x8000, 4, 0, 0));
    });
    let mut p = Pack::new(4);
    assert_eq!(
        run(&q, 0, false, &mem, &mut p),
        Err(ChainError::IndirectNotNegotiated)
    );
}

#[test]
fn indirect_happy_and_recursive_rejected() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = setup(&mem, 8);
    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x3000, 32, VIRTQ_DESC_F_INDIRECT, 0));
        m.put(0x3000, &encode_descriptor(0x8000, 2, VIRTQ_DESC_F_NEXT, 1));
        m.put(0x3010, &encode_descriptor(0x9000, 2, VIRTQ_DESC_F_WRITE, 0));
    });
    let mut p = Pack::new(8);
    assert_eq!(run(&q, 0, true, &mem, &mut p).unwrap(), 2);

    mem.with_mut(|m| {
        m.put(0, &encode_descriptor(0x3000, 16, VIRTQ_DESC_F_INDIRECT, 0));
        m.put(
            0x3000,
            &encode_descriptor(0x4000, 16, VIRTQ_DESC_F_INDIRECT, 0),
        );
    });
    assert!(matches!(
        run(&q, 0, true, &mem, &mut p),
        Err(ChainError::NestedIndirect { .. })
    ));
}

#[test]
fn head_out_of_bounds() {
    let mem = ByteMemoryCell::new(0x40000);
    let q = setup(&mem, 4);
    let mut p = Pack::new(4);
    assert!(matches!(
        run(&q, 7, false, &mem, &mut p),
        Err(ChainError::HeadOutOfBounds { .. })
    ));
}

#[test]
fn packed_enabled_from_vio7b() {
    // VIO-7B: the packed write-side lifecycle is complete; the capability gate
    // is now `true` (supersedes the pre-VIO-7B `packed_still_disabled` lock).
    assert!(packed_queue_supported());
}
