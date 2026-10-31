//! VIO-2 locked acceptance tests for split queue configuration.
//!
//! Invariant coverage: SQ-02, SQ-04 (config), SQ-08..12, SQ-15 (config),
//! DS-04 (via device-model set), FN-07 (RING_RESET).

use crate::virtio::core::{
    DeviceQueueOwner, DeviceStatusMachine, GuestAddress, GuestMemory, MemoryAccess, MemoryDomainId,
    MemoryError, RegionPermissions,
};
use crate::virtio::device::QueueSet;
use crate::virtio::queue::*;
use crate::virtio_test_support::{AllowedRegion, RecordingMemoryCell};

fn mem_for(layout: &SplitQueueLayout) -> RecordingMemoryCell {
    let m = RecordingMemoryCell::new();
    m.with_mut(|inner| {
        inner.add_region(AllowedRegion::new(
            layout.desc().start().raw(),
            layout.desc().length(),
            RegionPermissions::read_only(),
        ));
        inner.add_region(AllowedRegion::new(
            layout.avail().start().raw(),
            layout.avail().length(),
            RegionPermissions::read_only(),
        ));
        inner.add_region(AllowedRegion::new(
            layout.used().start().raw(),
            layout.used().length(),
            RegionPermissions::write_only(),
        ));
    });
    m
}

fn addrs(d: u64, a: u64, u: u64) -> SplitQueueAddresses {
    SplitQueueAddresses {
        desc: GuestAddress::new(d),
        avail: GuestAddress::new(a),
        used: GuestAddress::new(u),
    }
}

fn layout_ok(q: u16, d: u64, a: u64, u: u64) -> SplitQueueLayout {
    let size = QueueSize::new(q, QueueMaxSize::new(32768).unwrap()).unwrap();
    SplitQueueLayout::compute(size, addrs(d, a, u)).unwrap()
}

// --- SQ-08 / SQ-09 size ---

#[test]
fn sq08_sq09_size_boundaries() {
    let max = QueueMaxSize::new(32768).unwrap();
    assert!(QueueSize::new(1, max).is_ok());
    assert!(QueueSize::new(2, max).is_ok());
    assert!(QueueSize::new(32768, max).is_ok());
    assert!(matches!(
        QueueSize::new(0, max),
        Err(QueueConfigError::Size(QueueSizeError::Zero))
    ));
    assert!(matches!(
        QueueSize::new(3, max),
        Err(QueueConfigError::Size(QueueSizeError::NotPowerOfTwo {
            size: 3
        }))
    ));
    assert!(matches!(
        QueueSize::new(32767, max),
        Err(QueueConfigError::Size(QueueSizeError::NotPowerOfTwo { .. }))
    ));
    assert!(matches!(
        QueueSize::new(32769, max),
        Err(QueueConfigError::Size(QueueSizeError::NotPowerOfTwo { .. }))
    ));
    assert!(matches!(
        QueueSize::new(65535, max),
        Err(QueueConfigError::Size(QueueSizeError::NotPowerOfTwo { .. }))
    ));
    let m256 = QueueMaxSize::new(256).unwrap();
    assert!(matches!(
        QueueSize::new(512, m256),
        Err(QueueConfigError::Size(QueueSizeError::AboveDeviceMax {
            selected: 512,
            device_max: 256
        }))
    ));
    assert_eq!(QueueSize::new(256, m256).unwrap().get(), 256);
}

#[test]
fn area_byte_lengths() {
    for q in [1u16, 2, 256, 1024, 32768] {
        let s = QueueSize::new(q, QueueMaxSize::new(32768).unwrap()).unwrap();
        assert_eq!(desc_table_bytes(s).unwrap(), 16 * u64::from(q));
        assert_eq!(avail_ring_bytes(s).unwrap(), 6 + 2 * u64::from(q));
        assert_eq!(used_ring_bytes(s).unwrap(), 6 + 8 * u64::from(q));
    }
}

// --- SQ-10 / SQ-11 / SQ-12 layout ---

#[test]
fn sq10_alignment_each_area() {
    let s = QueueSize::new(4, QueueMaxSize::new(64).unwrap()).unwrap();
    // good
    assert!(SplitQueueLayout::compute(s, addrs(0x1000, 0x2000, 0x3000)).is_ok());
    // desc misaligned
    assert!(matches!(
        SplitQueueLayout::compute(s, addrs(0x1001, 0x2000, 0x3000)),
        Err(QueueConfigError::Misaligned {
            area: QueueArea::Descriptor,
            align: 16,
            ..
        })
    ));
    // avail misaligned
    assert!(matches!(
        SplitQueueLayout::compute(s, addrs(0x1000, 0x2001, 0x3000)),
        Err(QueueConfigError::Misaligned {
            area: QueueArea::Available,
            align: 2,
            ..
        })
    ));
    // used misaligned
    assert!(matches!(
        SplitQueueLayout::compute(s, addrs(0x1000, 0x2000, 0x3001)),
        Err(QueueConfigError::Misaligned {
            area: QueueArea::Used,
            align: 4,
            ..
        })
    ));
}

#[test]
fn sq11_overflow_identifies_area() {
    let s = QueueSize::new(2, QueueMaxSize::new(64).unwrap()).unwrap();
    // Bases aligned for each area but lengths overflow u64.
    // q=2: desc=32, avail=10, used=22 bytes.
    let desc_base = u64::MAX - 15; // aligned to 16; +32 overflows
    assert_eq!(desc_base % 16, 0);
    assert!(matches!(
        SplitQueueLayout::compute(s, addrs(desc_base, 0x100, 0x200)),
        Err(QueueConfigError::RangeOverflow {
            area: QueueArea::Descriptor
        })
    ));
    let avail_base = u64::MAX - 1; // aligned to 2; +10 overflows
    assert_eq!(avail_base % 2, 0);
    assert!(matches!(
        SplitQueueLayout::compute(s, addrs(0, avail_base, 0x200)),
        Err(QueueConfigError::RangeOverflow {
            area: QueueArea::Available
        })
    ));
    let used_base = u64::MAX - 15; // aligned to 4; +22 overflows
    assert_eq!(used_base % 4, 0);
    assert!(matches!(
        SplitQueueLayout::compute(s, addrs(0, 0x100, used_base)),
        Err(QueueConfigError::RangeOverflow {
            area: QueueArea::Used
        })
    ));
}

#[test]
fn sq12_overlap_pairs_and_adjacency() {
    let s = QueueSize::new(4, QueueMaxSize::new(64).unwrap()).unwrap();
    // desc 0..64, avail 64..78 → avail len = 6+8=14, used after
    let adjacent = SplitQueueLayout::compute(s, addrs(0, 64, 80));
    assert!(adjacent.is_ok(), "{adjacent:?}");

    // same base desc/avail
    assert!(matches!(
        SplitQueueLayout::compute(s, addrs(0, 0, 0x1000)),
        Err(QueueConfigError::Overlap { .. })
    ));

    // partial overlap desc/used
    let desc_len = desc_table_bytes(s).unwrap();
    assert!(matches!(
        SplitQueueLayout::compute(s, addrs(0x1000, 0x3000, 0x1000 + desc_len - 8)),
        Err(QueueConfigError::Overlap {
            a: QueueArea::Descriptor,
            b: QueueArea::Used
        })
    ));

    // containment: used inside desc region — use large desc by placing used inside
    assert!(matches!(
        SplitQueueLayout::compute(
            QueueSize::new(256, QueueMaxSize::new(256).unwrap()).unwrap(),
            addrs(0x0, 0x10000, 0x40)
        ),
        Err(QueueConfigError::Overlap { .. })
    ));

    // inverted physical order ok
    assert!(SplitQueueLayout::compute(s, addrs(0x5000, 0x2000, 0x1000)).is_ok());

    // large gaps ok
    assert!(SplitQueueLayout::compute(s, addrs(0x1000, 0x100000, 0x200000)).is_ok());
}

// --- SQ-02 activation / memory permissions ---

#[test]
fn sq02_invalid_not_activated() {
    let mut q = SplitQueue::new();
    let _owner_st = DeviceStatusMachine::try_new().unwrap();
    q.bind_owner(_owner_st.queue_owner()).unwrap();
    assert!(!q.is_ready());
    // activate without config
    assert_eq!(
        q.activate(&RecordingMemoryCell::new()).unwrap_err(),
        QueueConfigError::IncompleteConfig
    );
    assert!(!q.is_ready());

    q.stage_config(SplitQueueConfig::new(3, 64, addrs(0, 64, 128)))
        .unwrap();
    let m = RecordingMemoryCell::new();
    assert!(q.activate(&m).is_err());
    assert!(!q.is_ready());
}

#[test]
fn memory_permissions_and_third_area_failure_atomic() {
    let layout = layout_ok(4, 0x1000, 0x2000, 0x3000);

    // desc not readable
    let m = RecordingMemoryCell::new();
    m.with_mut(|inner| {
        inner.add_region(AllowedRegion::new(
            layout.desc().start().raw(),
            layout.desc().length(),
            RegionPermissions::write_only(),
        ));
        inner.add_region(AllowedRegion::new(
            layout.avail().start().raw(),
            layout.avail().length(),
            RegionPermissions::read_only(),
        ));
        inner.add_region(AllowedRegion::new(
            layout.used().start().raw(),
            layout.used().length(),
            RegionPermissions::write_only(),
        ));
    });
    let mut q = SplitQueue::new();
    let _owner_st = DeviceStatusMachine::try_new().unwrap();
    q.bind_owner(_owner_st.queue_owner()).unwrap();
    q.stage_config(SplitQueueConfig::new(4, 64, addrs(0x1000, 0x2000, 0x3000)))
        .unwrap();
    assert!(matches!(
        q.activate(&m),
        Err(QueueConfigError::Memory {
            area: QueueArea::Descriptor,
            source: MemoryError::PermissionDenied
        })
    ));
    assert!(!q.is_ready());

    // used not writable — fail third validation; still inactive
    let m2 = mem_for(&layout);
    m2.with_mut(|inner| {
        // replace used with read-only
        inner.regions.clear();
        // re-add via public API only — clear not public; rebuild
    });
    let m2 = RecordingMemoryCell::new();
    m2.with_mut(|inner| {
        inner.add_region(AllowedRegion::new(
            layout.desc().start().raw(),
            layout.desc().length(),
            RegionPermissions::read_only(),
        ));
        inner.add_region(AllowedRegion::new(
            layout.avail().start().raw(),
            layout.avail().length(),
            RegionPermissions::read_only(),
        ));
        inner.add_region(AllowedRegion::new(
            layout.used().start().raw(),
            layout.used().length(),
            RegionPermissions::read_only(),
        ));
    });
    let mut q2 = SplitQueue::new();
    let _owner = DeviceStatusMachine::try_new().unwrap();
    q2.bind_owner(_owner.queue_owner()).unwrap();
    q2.stage_config(SplitQueueConfig::new(4, 64, addrs(0x1000, 0x2000, 0x3000)))
        .unwrap();
    assert!(matches!(
        q2.activate(&m2),
        Err(QueueConfigError::Memory {
            area: QueueArea::Used,
            source: MemoryError::PermissionDenied
        })
    ));
    assert!(!q2.is_ready());
    assert_eq!(m2.calls().len(), 3);
}

#[test]
fn happy_path_activate() {
    let layout = layout_ok(8, 0x10000, 0x20000, 0x30000);
    let m = mem_for(&layout);
    let mut q = SplitQueue::new();
    let _owner_st = DeviceStatusMachine::try_new().unwrap();
    q.bind_owner(_owner_st.queue_owner()).unwrap();
    q.stage_config(SplitQueueConfig::new(
        8,
        256,
        addrs(0x10000, 0x20000, 0x30000),
    ))
    .unwrap();
    q.activate(&m).unwrap();
    assert!(q.is_ready());
    assert_eq!(q.active().unwrap().size().get(), 8);
}

// --- SQ-04 / SQ-15 / FN-07 reset ---

#[test]
fn sq04_sq15_reset_clears_config_and_generation() {
    let layout = layout_ok(4, 0x1000, 0x2000, 0x3000);
    let m = mem_for(&layout);
    let mut q = SplitQueue::new();
    let _owner_st = DeviceStatusMachine::try_new().unwrap();
    q.bind_owner(_owner_st.queue_owner()).unwrap();
    q.stage_config(SplitQueueConfig::new(4, 64, addrs(0x1000, 0x2000, 0x3000)))
        .unwrap();
    q.activate(&m).unwrap();
    let generation = q.generation().get();
    q.device_reset();
    assert!(!q.is_ready());
    assert_eq!(q.generation().get(), generation + 1);
    // old generation must not reappear as ready
    assert!(q.active().is_none());
    // owner cleared on reset; rebind before reconfigure
    q.bind_owner(_owner_st.queue_owner()).unwrap();
    q.stage_config(SplitQueueConfig::new(8, 64, addrs(0x1000, 0x2000, 0x3000)))
        .unwrap();
    let layout2 = layout_ok(8, 0x1000, 0x2000, 0x3000);
    let m2 = mem_for(&layout2);
    q.activate(&m2).unwrap();
    assert_eq!(q.active().unwrap().size().get(), 8);
}

fn negotiated(owner: DeviceQueueOwner, with_ring_reset: bool) -> crate::virtio::core::FeatureNegotiation {
    use crate::virtio::core::*;
    let offered = FeatureSet::empty()
        .with_bit(VIRTIO_F_VERSION_1)
        .unwrap()
        .with_bit(VIRTIO_F_RING_RESET)
        .unwrap();
    let mut neg =
        FeatureNegotiation::try_new(owner, offered, FeatureValidationPolicy::sandbox_default())
            .unwrap();
    let mut acked = FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap();
    if with_ring_reset {
        acked = acked.with_bit(VIRTIO_F_RING_RESET).unwrap();
    }
    neg.set_acknowledged(acked).unwrap();
    neg.accept_features_ok().unwrap();
    neg
}

#[test]
fn fn07_per_queue_reset_requires_ring_reset() {
    use crate::virtio::core::*;
    let layout = layout_ok(4, 0x1000, 0x2000, 0x3000);
    let m = mem_for(&layout);
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let mut q = SplitQueue::new();
    q.bind_owner(st.queue_owner()).unwrap();
    q.stage_config(SplitQueueConfig::new(4, 64, addrs(0x1000, 0x2000, 0x3000)))
        .unwrap();
    q.activate(&m).unwrap();

    let neg_no = negotiated(st.queue_owner(), false);
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
        .unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
        .unwrap();
    st.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
        Some(neg_no.negotiated().unwrap()),
    )
    .unwrap();
    st.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK),
        None,
    )
    .unwrap();
    let op_no = st.operational(neg_no.negotiated().unwrap()).unwrap();
    assert!(matches!(
        q.queue_reset_bound(&op_no),
        Err(RingError::FeatureNotNegotiated)
    ));
    assert!(q.is_ready());

    // New epoch: rebind after status still same epoch - use RING_RESET features
    let mut st2 = DeviceStatusMachine::try_new().unwrap();
    let mut q2 = SplitQueue::new();
    q2.bind_owner(st2.queue_owner()).unwrap();
    q2.stage_config(SplitQueueConfig::new(4, 64, addrs(0x1000, 0x2000, 0x3000)))
        .unwrap();
    q2.activate(&m).unwrap();
    let neg_yes = negotiated(st2.queue_owner(), true);
    st2.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
        .unwrap();
    st2.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
        .unwrap();
    st2.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK),
        Some(neg_yes.negotiated().unwrap()),
    )
    .unwrap();
    st2.driver_write(
        DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER | FEATURES_OK | DRIVER_OK),
        None,
    )
    .unwrap();
    let op_yes = st2.operational(neg_yes.negotiated().unwrap()).unwrap();
    q2.queue_reset_bound(&op_yes).unwrap();
    assert!(!q2.is_ready());
}

#[test]
fn reconfigure_while_active_fails_preserves() {
    let layout = layout_ok(4, 0x1000, 0x2000, 0x3000);
    let m = mem_for(&layout);
    let mut q = SplitQueue::new();
    let _owner_st = DeviceStatusMachine::try_new().unwrap();
    q.bind_owner(_owner_st.queue_owner()).unwrap();
    q.stage_config(SplitQueueConfig::new(4, 64, addrs(0x1000, 0x2000, 0x3000)))
        .unwrap();
    q.activate(&m).unwrap();
    assert_eq!(
        q.stage_config(SplitQueueConfig::new(8, 64, addrs(0x1000, 0x2000, 0x3000)))
            .unwrap_err(),
        QueueConfigError::ReconfigureWhileActive
    );
    assert!(q.is_ready());
}

// --- DS-04 ---

#[test]
fn ds04_device_reset_all_queues() {
    let st = DeviceStatusMachine::try_new().unwrap();
    let mut set = QueueSet::<3>::try_new(st.queue_owner()).unwrap();
    for (i, base) in [(0u16, 0x1000u64), (1, 0x10000), (2, 0x20000)] {
        let layout = layout_ok(4, base, base + 0x1000, base + 0x2000);
        let m = mem_for(&layout);
        set.stage(
            i,
            SplitQueueConfig::new(4, 64, addrs(base, base + 0x1000, base + 0x2000)),
        )
        .unwrap();
        set.activate(i, &m).unwrap();
    }
    assert_eq!(set.ready_count(), 3);
    set.device_reset_all();
    assert!(!set.any_ready());
}

#[test]
fn packed_enabled_from_vio7b() {
    // VIO-7B: the packed write-side lifecycle is complete; the capability gate
    // is now `true` (supersedes the pre-VIO-7B `packed_still_disabled` lock).
    assert!(packed_queue_supported());
}

/// Ensure GuestMemory trait object path only validate_range is used (no read/write).
#[test]
fn activation_does_not_read_or_write_guest_bytes() {
    struct CountMem {
        domain: MemoryDomainId,
        validates: core::cell::Cell<u32>,
        reads: core::cell::Cell<u32>,
        writes: core::cell::Cell<u32>,
    }
    impl GuestMemory for CountMem {
        fn domain_id(&self) -> MemoryDomainId {
            self.domain
        }
        fn validate_range(
            &self,
            _: GuestAddress,
            length: u64,
            _: MemoryAccess,
        ) -> core::result::Result<(), MemoryError> {
            self.validates.set(self.validates.get() + 1);
            if length == 0 {
                Err(MemoryError::OutOfRange)
            } else {
                Ok(())
            }
        }
        fn read_bytes(
            &self,
            _: GuestAddress,
            _: &mut [u8],
        ) -> core::result::Result<(), MemoryError> {
            self.reads.set(self.reads.get() + 1);
            Err(MemoryError::Backend)
        }
        fn write_bytes(
            &mut self,
            _: GuestAddress,
            _: &[u8],
        ) -> core::result::Result<(), MemoryError> {
            self.writes.set(self.writes.get() + 1);
            Err(MemoryError::Backend)
        }
    }
    let mem = CountMem {
        domain: MemoryDomainId::allocate().unwrap(),
        validates: core::cell::Cell::new(0),
        reads: core::cell::Cell::new(0),
        writes: core::cell::Cell::new(0),
    };
    let mut q = SplitQueue::new();
    let _owner_st = DeviceStatusMachine::try_new().unwrap();
    q.bind_owner(_owner_st.queue_owner()).unwrap();
    q.stage_config(SplitQueueConfig::new(4, 64, addrs(0x1000, 0x2000, 0x3000)))
        .unwrap();
    q.activate(&mem).unwrap();
    assert_eq!(mem.validates.get(), 3);
    assert_eq!(mem.reads.get(), 0);
    assert_eq!(mem.writes.get(), 0);
}
