//! VIO-7A-R2 locked regressions: format enforcement, EVENT_IDX authority,
//! Debug GPA redaction, type audit, and behavioral verifier tests.
//!
//! Coverage: R2-01..R2-10f

use std::path::PathBuf;

use crate::virtio::core::*;
use crate::virtio::queue::packed::*;
use crate::virtio::queue::*;
use crate::virtio_test_support::ByteMemoryCell;

#[path = "support/mod.rs"]
mod support;
use support::vio7ar2_evidence_fixture::*;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn read_src(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_default()
}

const DESC_BASE: u64 = 0x1000;
const DRIVER_EVENT: u64 = 0x4000;
const DEVICE_EVENT: u64 = 0x5000;
const SENTINEL_GPA: u64 = 0x1_BEEF;
const WRITABLE_GPA: u64 = 0x1_C000;

fn policy_permissive() -> FeatureValidationPolicy {
    FeatureValidationPolicy {
        reject_packed_until_supported: false,
        require_version_1_for_modern: true,
    }
}

fn negotiate_packed(st: &DeviceStatusMachine, event_idx: bool) -> FeatureNegotiation {
    let mut offered = FeatureSet::empty()
        .with_bit(VIRTIO_F_VERSION_1)
        .unwrap()
        .with_bit(VIRTIO_F_RING_PACKED)
        .unwrap()
        .with_bit(VIRTIO_F_INDIRECT_DESC)
        .unwrap();
    if event_idx {
        offered = offered.with_bit(VIRTIO_F_EVENT_IDX).unwrap();
    }
    let mut neg =
        FeatureNegotiation::try_new(st.queue_owner(), offered, policy_permissive()).unwrap();
    neg.set_acknowledged(offered).unwrap();
    neg.accept_features_ok().unwrap();
    neg
}

fn negotiate_split_with_event_idx(st: &DeviceStatusMachine) -> FeatureNegotiation {
    let offered = FeatureSet::empty()
        .with_bit(VIRTIO_F_VERSION_1)
        .unwrap()
        .with_bit(VIRTIO_F_EVENT_IDX)
        .unwrap();
    let mut neg =
        FeatureNegotiation::try_new(st.queue_owner(), offered, policy_permissive()).unwrap();
    neg.set_acknowledged(offered).unwrap();
    neg.accept_features_ok().unwrap();
    neg
}

fn negotiate_packed_with_ring_reset(st: &DeviceStatusMachine) -> FeatureNegotiation {
    let offered = FeatureSet::empty()
        .with_bit(VIRTIO_F_VERSION_1)
        .unwrap()
        .with_bit(VIRTIO_F_RING_PACKED)
        .unwrap()
        .with_bit(VIRTIO_F_RING_RESET)
        .unwrap();
    let mut neg =
        FeatureNegotiation::try_new(st.queue_owner(), offered, policy_permissive()).unwrap();
    neg.set_acknowledged(offered).unwrap();
    neg.accept_features_ok().unwrap();
    neg
}

fn negotiate_split_ring_reset(st: &DeviceStatusMachine) -> FeatureNegotiation {
    let offered = FeatureSet::empty()
        .with_bit(VIRTIO_F_VERSION_1)
        .unwrap()
        .with_bit(VIRTIO_F_RING_RESET)
        .unwrap();
    let mut neg =
        FeatureNegotiation::try_new(st.queue_owner(), offered, policy_permissive()).unwrap();
    neg.set_acknowledged(offered).unwrap();
    neg.accept_features_ok().unwrap();
    neg
}

fn drive_operational(st: &mut DeviceStatusMachine, neg: &FeatureNegotiation) {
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

fn operational<'s, 'f>(
    st: &'s mut DeviceStatusMachine,
    neg: &'f FeatureNegotiation,
) -> crate::virtio::core::OperationalDevice<'s, 'f> {
    if !st.status().is_driver_ok() {
        drive_operational(st, neg);
    }
    st.operational(neg.negotiated().unwrap()).unwrap()
}

fn packed_addrs() -> PackedQueueAddresses {
    PackedQueueAddresses {
        descriptor_ring: GuestAddress::new(DESC_BASE),
        driver_event: GuestAddress::new(DRIVER_EVENT),
        device_event: GuestAddress::new(DEVICE_EVENT),
    }
}

fn activate_packed(mem: &ByteMemoryCell, owner: DeviceQueueOwner, size: u16) -> PackedQueue {
    mem.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    let qsize = PackedQueueSize::new(size, PACKED_MAX_QUEUE_SIZE).unwrap();
    let mut q = PackedQueue::new_bound(owner);
    q.stage_config(PackedQueueConfig::new(qsize, packed_addrs()))
        .unwrap();
    q.activate(mem).unwrap();
    q
}

fn avail_desc(addr: u64, len: u32, id: u16, extra: u16) -> [u8; 16] {
    encode_packed_descriptor(addr, len, id, extra | PACKED_DESC_F_AVAIL)
}

fn packed_scratch(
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

// ===========================================================================
// R2-01: Packed proof rejected by split queue
// ===========================================================================
#[test]
fn r2_01_packed_proof_rejected_by_split_queue() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg_packed = negotiate_packed(&st, false);
    let mem = ByteMemoryCell::new(0x40000);
    mem.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    let mut q = SplitQueue::new_bound(st.queue_owner());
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
    let op_packed = operational(&mut st, &neg_packed);
    let limits = ChainLimits::for_queue(4).unwrap();
    let mut slots = vec![DescriptorSlot::empty(); 4];
    let mut visited = vec![0u64; visited_words_for(65536)];
    let mut intervals = vec![IntervalSlot::default(); 4];
    let mut events = vec![IntervalSlot::default(); 8];
    let mut scratch = ChainScratch::new(&mut slots, &mut visited, &mut intervals, &mut events);
    let a = q.active_mut().unwrap();
    let result = a.acquire_next(
        &op_packed,
        &mem,
        limits,
        &mut scratch,
        &NopQueueMemoryOrdering,
    );
    assert!(
        matches!(result, Err(RingError::QueueFormatMismatch { .. })),
        "R2-01: {result:?}"
    );
}

// ===========================================================================
// R2-02a: Packed proof split rejected, packed accepted
// ===========================================================================
#[test]
fn r2_02_packed_proof_split_rejected_packed_accepted() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg_packed = negotiate_packed(&st, false);
    let mem = ByteMemoryCell::new(0x40000);
    mem.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    let mut split_q = SplitQueue::new_bound(st.queue_owner());
    split_q
        .stage_config(SplitQueueConfig::new(
            4,
            256,
            SplitQueueAddresses {
                desc: GuestAddress::new(0),
                avail: GuestAddress::new(0x10000),
                used: GuestAddress::new(0x20000),
            },
        ))
        .unwrap();
    split_q.activate(&mem).unwrap();
    let mut packed_q = activate_packed(&mem, st.queue_owner(), 4);
    let op_packed = operational(&mut st, &neg_packed);
    {
        let a = split_q.active_mut().unwrap();
        let limits = ChainLimits::for_queue(4).unwrap();
        let mut slots = vec![DescriptorSlot::empty(); 4];
        let mut visited = vec![0u64; visited_words_for(65536)];
        let mut intervals = vec![IntervalSlot::default(); 4];
        let mut events = vec![IntervalSlot::default(); 8];
        let mut scratch = ChainScratch::new(&mut slots, &mut visited, &mut intervals, &mut events);
        let result = a.acquire_next(
            &op_packed,
            &mem,
            limits,
            &mut scratch,
            &NopQueueMemoryOrdering,
        );
        assert!(
            matches!(result, Err(RingError::QueueFormatMismatch { .. })),
            "R2-02a: {result:?}"
        );
    }
    {
        let a = packed_q.active_mut().unwrap();
        let limits = PackedChainLimits::for_queue(4).unwrap();
        let (mut s0, mut i0, mut e0) = packed_scratch(4);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        let out = a
            .acquire_next(
                &op_packed,
                &mem,
                limits,
                &mut scratch,
                &NopPackedQueueMemoryOrdering,
            )
            .unwrap();
        assert!(matches!(out, PackedAcquireOutcome::Empty), "R2-02a packed");
    }
}

// ===========================================================================
// R2-02b: Split proof split accepted, packed rejected
// ===========================================================================
#[test]
fn r2_02_split_proof_split_accepted_packed_rejected() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg_split = negotiate_split_ring_reset(&st);
    let mem = ByteMemoryCell::new(0x40000);
    mem.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    let mut split_q = SplitQueue::new_bound(st.queue_owner());
    split_q
        .stage_config(SplitQueueConfig::new(
            4,
            256,
            SplitQueueAddresses {
                desc: GuestAddress::new(0),
                avail: GuestAddress::new(0x10000),
                used: GuestAddress::new(0x20000),
            },
        ))
        .unwrap();
    split_q.activate(&mem).unwrap();
    let mut packed_q = activate_packed(&mem, st.queue_owner(), 4);
    let op_split = operational(&mut st, &neg_split);
    {
        let a = split_q.active_mut().unwrap();
        let mut slots = vec![DescriptorSlot::empty(); 4];
        let mut visited = vec![0u64; visited_words_for(65536)];
        let mut intervals = vec![IntervalSlot::default(); 4];
        let mut events = vec![IntervalSlot::default(); 8];
        let mut scratch = ChainScratch::new(&mut slots, &mut visited, &mut intervals, &mut events);
        let limits = ChainLimits::for_queue(4).unwrap();
        let result = a.acquire_next(
            &op_split,
            &mem,
            limits,
            &mut scratch,
            &NopQueueMemoryOrdering,
        );
        assert!(result.is_ok(), "R2-02b split: {result:?}");
    }
    {
        let a = packed_q.active_mut().unwrap();
        let limits = PackedChainLimits::for_queue(4).unwrap();
        let (mut s0, mut i0, mut e0) = packed_scratch(4);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        let err = a
            .acquire_next(
                &op_split,
                &mem,
                limits,
                &mut scratch,
                &NopPackedQueueMemoryOrdering,
            )
            .expect_err("R2-02b packed");
        assert_eq!(err, PackedAcquireError::PackedFeatureNotNegotiated);
    }
}

// ===========================================================================
// R2-03: Split notification under packed proof rejected
// ===========================================================================
#[test]
fn r2_03_split_notification_rejects_packed_proof() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg_packed = negotiate_packed(&st, false);
    let mut mem = ByteMemoryCell::new(0x40000);
    mem.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    let mut split_q = SplitQueue::new_bound(st.queue_owner());
    split_q
        .stage_config(SplitQueueConfig::new(
            4,
            256,
            SplitQueueAddresses {
                desc: GuestAddress::new(0),
                avail: GuestAddress::new(0x10000),
                used: GuestAddress::new(0x20000),
            },
        ))
        .unwrap();
    split_q.activate(&mem).unwrap();
    let op_packed = operational(&mut st, &neg_packed);
    let a = split_q.active_mut().unwrap();
    let result = a.set_available_notification_policy(
        &op_packed,
        &mut mem,
        &NopQueueMemoryOrdering,
        AvailableNotificationPolicy::Enabled,
    );
    assert!(
        matches!(result, Err(RingError::QueueFormatMismatch { .. })),
        "R2-03: {result:?}"
    );
}

// ===========================================================================
// R2-04: Split reset under packed proof rejected
// ===========================================================================
#[test]
fn r2_04_split_reset_rejects_packed_proof() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg_packed = negotiate_packed_with_ring_reset(&st);
    let mem = ByteMemoryCell::new(0x40000);
    mem.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    let mut split_q = SplitQueue::new_bound(st.queue_owner());
    split_q
        .stage_config(SplitQueueConfig::new(
            4,
            256,
            SplitQueueAddresses {
                desc: GuestAddress::new(0),
                avail: GuestAddress::new(0x10000),
                used: GuestAddress::new(0x20000),
            },
        ))
        .unwrap();
    split_q.activate(&mem).unwrap();
    let op_packed = operational(&mut st, &neg_packed);
    let result = split_q.queue_reset_bound(&op_packed);
    assert!(
        matches!(result, Err(RingError::QueueFormatMismatch { .. })),
        "R2-04: {result:?}"
    );
}

// ===========================================================================
// R2-05: peek_avail_idx documented as diagnostic
// ===========================================================================
#[test]
#[ignore = "C-12: source-layout audit; superseded by C-13 forbid(unsafe)+token scan"]
fn r2_05_peek_avail_idx_documented_as_non_lifecycle() {
    let src = read_src("crates/virtio-queue/src/ring.rs");
    assert!(src.contains("pure diagnostic helper"), "R2-05");
}

// ===========================================================================
// R2-06: EVENT_IDX boolean bypass closed
// ===========================================================================
#[test]
fn r2_06_no_boolean_event_idx_decode() {
    let st = DeviceStatusMachine::try_new().unwrap();
    let neg = negotiate_packed(&st, true);
    let qsz = PackedQueueSize::new(4, PACKED_MAX_QUEUE_SIZE).unwrap();
    let _mode = PackedEventMode::decode(0, 0, qsz, neg.negotiated().unwrap()).unwrap();
}

// ===========================================================================
// R2-06b: Split+EVENT_IDX proof rejected by packed event mode
// ===========================================================================
#[test]
fn r2_06b_split_event_idx_rejected_by_packed_event_mode() {
    let st = DeviceStatusMachine::try_new().unwrap();
    let neg_split_ei = negotiate_split_with_event_idx(&st);
    let nf = neg_split_ei.negotiated().unwrap();
    let qsz = PackedQueueSize::new(4, PACKED_MAX_QUEUE_SIZE).unwrap();
    assert_eq!(
        PackedEventMode::decode(0, 0, qsz, nf).unwrap_err(),
        PackedEventError::NotPackedFormat
    );
    let pos = PackedRingPosition::initial();
    assert_eq!(
        PackedEventMode::try_descriptor(pos, qsz, nf).unwrap_err(),
        PackedEventError::NotPackedFormat
    );
}

// ===========================================================================
// R2-07: Descriptor event from wrong queue size — REJECTED
// ===========================================================================
#[test]
fn r2_07_descriptor_event_rejects_wrong_queue_size() {
    let st = DeviceStatusMachine::try_new().unwrap();
    let neg = negotiate_packed(&st, true);
    let nf = neg.negotiated().unwrap();
    let s4 = PackedQueueSize::new(4, PACKED_MAX_QUEUE_SIZE).unwrap();
    let s8 = PackedQueueSize::new(8, PACKED_MAX_QUEUE_SIZE).unwrap();
    let pos = PackedRingPosition::initial().advance(s8, 7).unwrap();
    assert!(PackedEventMode::try_descriptor(pos, s8, nf).is_ok());
    assert_eq!(
        PackedEventMode::try_descriptor(pos, s4, nf).unwrap_err(),
        PackedEventError::OffsetOutOfBounds {
            offset: 7,
            queue_size: 4
        }
    );
}

// ===========================================================================
// R2-08: Debug GPA redaction — real writable lease + authority types
// ===========================================================================
#[test]
fn r2_08_debug_gpa_redaction_real_writable_lease() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = negotiate_packed(&st, false);
    let mem = ByteMemoryCell::new(0x20000);
    mem.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    mem.with_mut(|m| {
        m.put(
            DESC_BASE,
            &avail_desc(SENTINEL_GPA, 64, 1, PACKED_DESC_F_NEXT),
        );
        m.put(
            DESC_BASE + 16,
            &avail_desc(WRITABLE_GPA, 32, 7, PACKED_DESC_F_WRITE),
        );
    });
    let mut pq = activate_packed(&mem, st.queue_owner(), 4);
    let op = operational(&mut st, &neg);
    let limits = PackedChainLimits::for_queue(4).unwrap();

    let (outcome_dbg, lease_dbg, saw_readable, saw_writable) = {
        let a = pq.active_mut().unwrap();
        let (mut s0, mut i0, mut e0) = packed_scratch(4);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        let outcome = a
            .acquire_next(
                &op,
                &mem,
                limits,
                &mut scratch,
                &NopPackedQueueMemoryOrdering,
            )
            .unwrap();
        let outcome_dbg = format!("{outcome:?}");
        let lease = match outcome {
            PackedAcquireOutcome::Acquired(l) => l,
            PackedAcquireOutcome::Empty => panic!("R2-08"),
        };
        let lease_dbg = format!("{lease:?}");
        let mut sr = false;
        lease.for_each_readable(|b| {
            sr = true;
            let s = format!("{b:?}");
            assert_gpa_redacted("R2-08 readable", &s);
        });
        let mut sw = false;
        lease.for_each_writable(|b| {
            sw = true;
            let s = format!("{b:?}");
            assert_gpa_redacted("R2-08 writable", &s);
        });
        drop(lease);
        (outcome_dbg, lease_dbg, sr, sw)
    };

    assert_gpa_redacted("R2-08 outcome", &outcome_dbg);
    assert_gpa_redacted("R2-08 lease", &lease_dbg);
    assert!(lease_dbg.contains("head"), "R2-08 lease: head missing");
    assert!(lease_dbg.contains("descriptor_count"), "R2-08 lease");
    assert!(lease_dbg.contains("buffer_id"), "R2-08 lease");
    assert!(lease_dbg.contains("memory_domain"), "R2-08 lease");
    assert!(saw_readable, "R2-08: no readable buffer");
    assert!(saw_writable, "R2-08: no writable buffer");

    let active = pq.active().unwrap();
    let aq_dbg = format!("{active:?}");
    assert_gpa_redacted("R2-08 ActivePackedQueue", &aq_dbg);
    assert!(
        aq_dbg.contains("ActivePackedQueue"),
        "R2-08 ActivePackedQueue"
    );
    assert!(aq_dbg.contains("size"), "R2-08 ActivePackedQueue size");
    assert!(
        !aq_dbg.contains("PackedQueueLayout"),
        "R2-08 ActivePackedQueue leaked layout"
    );

    let pq_dbg = format!("{pq:?}");
    assert_gpa_redacted("R2-08 PackedQueue", &pq_dbg);
    assert!(pq_dbg.contains("PackedQueue::Active"), "R2-08 PackedQueue");
    assert!(
        !pq_dbg.contains("descriptor_ring"),
        "R2-08 PackedQueue leaked GPA"
    );

    // The backend-facing summary is also deliberately GPA-free.
    let mut pq_summary = activate_packed(&mem, st.queue_owner(), 4);
    let op_summary = operational(&mut st, &neg);
    let summary_dbg = {
        let a = pq_summary.active_mut().unwrap();
        let (mut s0, mut i0, mut e0) = packed_scratch(4);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        let out = a
            .acquire_next(
                &op_summary,
                &mem,
                limits,
                &mut scratch,
                &NopPackedQueueMemoryOrdering,
            )
            .unwrap();
        let lease = match out {
            PackedAcquireOutcome::Acquired(l) => l,
            PackedAcquireOutcome::Empty => panic!("R2-08 summary"),
        };
        format!("{:?}", lease.descriptor_summary(0))
    };
    assert_gpa_redacted("R2-08 descriptor summary", &summary_dbg);
}

// ===========================================================================
// R2-09: Comprehensive Debug / Display audit — all authority types
// ===========================================================================
#[test]
fn r2_09_comprehensive_type_audit_no_gpa_leaks() {
    let empty_slot = PackedDescriptorSlot::empty();
    let empty_dbg = format!("{empty_slot:?}");
    assert_gpa_redacted("R2-09 empty slot", &empty_dbg);
    assert!(empty_dbg.contains("<empty>"), "R2-09 empty slot");
    assert!(!empty_dbg.contains("0x"), "R2-09 empty slot has hex");

    let iv = PackedIntervalSlot::default();
    let iv_dbg = format!("{iv:?}");
    assert_gpa_redacted("R2-09 interval", &iv_dbg);
    assert!(!iv_dbg.contains("start"), "R2-09 interval");

    let cfg = PackedQueueConfig::new(
        PackedQueueSize::new(4, PACKED_MAX_QUEUE_SIZE).unwrap(),
        packed_addrs(),
    );
    let cfg_dbg = format!("{cfg:?}");
    assert_gpa_redacted("R2-09 PackedQueueConfig", &cfg_dbg);
    assert!(
        !cfg_dbg.contains("0x1000"),
        "R2-09 PackedQueueConfig leaked GPA"
    );

    let addrs = packed_addrs();
    let addrs_dbg = format!("{addrs:?}");
    assert_gpa_redacted("R2-09 PackedQueueAddresses", &addrs_dbg);
    assert!(
        !addrs_dbg.contains("0x1000"),
        "R2-09 PackedQueueAddresses leaked GPA"
    );

    let layout = cfg.validate_layout().unwrap();
    let layout_dbg = format!("{layout:?}");
    assert_gpa_redacted("R2-09 PackedQueueLayout", &layout_dbg);
    assert!(layout_dbg.contains("size"), "R2-09 PackedQueueLayout");
    assert!(
        !layout_dbg.contains("0x1000"),
        "R2-09 PackedQueueLayout leaked GPA"
    );

    let runtime_dbg = format!("{:?}", PackedQueueRuntime::new());
    assert_gpa_redacted("R2-09 PackedQueueRuntime", &runtime_dbg);
    let limits_dbg = format!("{:?}", PackedChainLimits::for_queue(4).unwrap());
    assert_gpa_redacted("R2-09 PackedChainLimits", &limits_dbg);
    let event_dbg = format!(
        "{:?} {:?}",
        PackedEventMode::enable(),
        PackedEventMode::disable()
    );
    assert_gpa_redacted("R2-09 PackedEventMode", &event_dbg);

    let inactive = PackedQueue::new();
    let inact_dbg = format!("{inactive:?}");
    assert_gpa_redacted("R2-09 PackedQueue::Inactive", &inact_dbg);
    assert!(inact_dbg.contains("Inactive"), "R2-09 Inactive");

    assert_gpa_redacted(
        "R2-09 qfm",
        &format!(
            "{}",
            PackedRingError::QueueFormatMismatch {
                expected: QueueFormat::Packed,
                actual: QueueFormat::Split
            }
        ),
    );
    assert_gpa_redacted(
        "R2-09 ae",
        &format!("{}", PackedAcquireError::PackedFeatureNotNegotiated),
    );
    assert_gpa_redacted("R2-09 ce", &format!("{}", PackedChainError::InvalidLimits));
    assert_gpa_redacted(
        "R2-09 be",
        &format!("{}", PackedBufferError::OffsetOutOfRange),
    );
    assert_gpa_redacted(
        "R2-09 ee",
        &format!("{}", PackedEventError::NotPackedFormat),
    );
    assert_gpa_redacted("R2-09 qfe", &format!("{}", QueueFormatError::ExpectedSplit));

    let mis = PackedConfigError::Misaligned {
        area: PackedArea::DescriptorRing,
        align: 16,
        address: 0x1004,
    };
    assert_gpa_redacted("R2-09 PackedConfigError Display", &format!("{mis}"));
    assert_gpa_redacted("R2-09 PackedConfigError Debug", &format!("{mis:?}"));
    assert_gpa_redacted(
        "R2-09 PackedChainError Display",
        &format!("{}", PackedChainError::Config(mis)),
    );
    assert_gpa_redacted(
        "R2-09 PackedAcquireError Display",
        &format!(
            "{}",
            PackedAcquireError::Chain(PackedChainError::Config(mis))
        ),
    );
    assert_gpa_redacted(
        "R2-09 PackedRingError Display",
        &format!("{}", PackedRingError::Config(mis)),
    );

    let split_mis = QueueConfigError::Misaligned {
        area: QueueArea::Descriptor,
        align: 16,
        address: SENTINEL_GPA,
    };
    assert_gpa_redacted("R2-09 QueueConfigError Display", &format!("{split_mis}"));
    assert_gpa_redacted("R2-09 QueueConfigError Debug", &format!("{split_mis:?}"));
    assert_gpa_redacted(
        "R2-09 RingError Config Debug",
        &format!("{:?}", RingError::Config(split_mis)),
    );

    assert_gpa_redacted(
        "R2-09 RingError",
        &format!(
            "{:?}",
            RingError::QueueFormatMismatch {
                expected: QueueFormat::Split,
                actual: QueueFormat::Packed
            }
        ),
    );
}

// ===========================================================================
// R2-10: Behavioral verifier tests (shared Vio7ar2EvidenceFixture builder)
// ===========================================================================

/// Paths to the two locked test files (relative to workspace root).
const LOCKED_TEST_PATH: &str = "crates/virtio-queue/tests/vio7a_r2_format_event_debug.rs";
const FIXTURE_HELPER_PATH: &str = "crates/virtio-queue/tests/support/vio7ar2_evidence_fixture.rs";

/// Convenience: write locked files into the temp repo and return their hashes.
fn setup_locked_files(repo: &Vio7ar2EvidenceFixture) -> (String, String) {
    let root = workspace_root();
    let locked = std::fs::read_to_string(root.join(LOCKED_TEST_PATH)).unwrap();
    let fixture = std::fs::read_to_string(root.join(FIXTURE_HELPER_PATH)).unwrap();
    let lh = sha256_str(locked.as_bytes());
    let fh = sha256_str(fixture.as_bytes());
    repo.write(LOCKED_TEST_PATH, &locked);
    repo.write(FIXTURE_HELPER_PATH, &fixture);
    (lh, fh)
}

// ===========================================================================
// R2-10a: FULL/CODE_HEAD mode — valid pack, no final-head needed, success
// ===========================================================================
#[test]
#[ignore = "C-12: evidence-verifier tooling; not part of VirtIO core surface"]
fn r2_10a_full_mode_valid_pack_succeeds() {
    let repo = Vio7ar2EvidenceFixture::new("10a");
    let (lh, fh) = setup_locked_files(&repo);
    let pack = repo.build_full_pack(LOCKED_TEST_PATH, &lh, FIXTURE_HELPER_PATH, &fh);

    // Evidence is uncommitted after build_full_pack (CODE_HEAD only).
    // FULL mode does not require clean worktree.
    let (ok, stdout) = repo.verify(&["evidence/VIO-7A-R2"]);
    assert!(ok, "R2-10a: verifier must exit 0: {stdout}");
    assert!(
        stdout.contains("Evidence verification OK"),
        "R2-10a: {stdout}"
    );
    assert!(stdout.contains("[full]"), "R2-10a: not full mode: {stdout}");
    assert!(
        !stdout.contains("final-pack"),
        "R2-10a: leaked final-pack: {stdout}"
    );
    let _ = pack.code_head;
}

// ===========================================================================
// R2-10b: READ-ONLY mode succeeds without the final transcript
// ===========================================================================
#[test]
#[ignore = "C-12: evidence-verifier tooling; not part of VirtIO core surface"]
fn r2_10b_read_only_succeeds_without_transcript() {
    let repo = Vio7ar2EvidenceFixture::new("10b");
    let (lh, fh) = setup_locked_files(&repo);
    let pack = repo.build_and_commit_evidence(LOCKED_TEST_PATH, &lh, FIXTURE_HELPER_PATH, &fh);

    // build_and_commit_evidence already asserts FULL passes, worktree clean,
    // SUMMARY tracked, and READ-ONLY passes internally.
    // Deliberately NO evidence-verifier-final-head.txt — this must not be required.
    assert!(
        !repo
            .dir
            .join("evidence/VIO-7A-R2/evidence-verifier-final-head.txt")
            .exists(),
        "R2-10b: final transcript unexpectedly exists"
    );

    let (ok, stdout) = repo.verify(&["-r", "evidence/VIO-7A-R2"]);
    assert!(ok, "R2-10b: read-only must pass: {stdout}");
    assert!(
        stdout.contains("Evidence verification OK"),
        "R2-10b: missing OK: {stdout}"
    );
    assert!(
        stdout.contains("[read-only]"),
        "R2-10b: not read-only mode: {stdout}"
    );
    assert!(
        stdout.contains("worktree: clean"),
        "R2-10b: worktree not clean: {stdout}"
    );
    assert!(
        stdout.contains(&format!("git_head: {}", pack.evidence_head)),
        "R2-10b: git_head missing: {stdout}"
    );
}

// ===========================================================================
// R2-10c: FINAL-PACK — read-only output becomes transcript, parent validated
// ===========================================================================
#[test]
#[ignore = "C-12: evidence-verifier tooling; not part of VirtIO core surface"]
fn r2_10c_final_pack_validates_transcript_against_parent() {
    // Case (a): valid FINAL-PACK flow.
    let repo = Vio7ar2EvidenceFixture::new("10c");
    let (lh, fh) = setup_locked_files(&repo);
    let _pack = repo.build_and_commit_evidence(LOCKED_TEST_PATH, &lh, FIXTURE_HELPER_PATH, &fh);

    // Run READ-ONLY on EVIDENCE_HEAD and capture its output.
    let (ro_ok, ro_stdout) = repo.verify(&["-r", "evidence/VIO-7A-R2"]);
    assert!(ro_ok, "R2-10c(a): read-only must pass: {ro_stdout}");
    let transcript_path = repo
        .dir
        .join("evidence/VIO-7A-R2/evidence-verifier-final-head.txt");
    std::fs::write(&transcript_path, ro_stdout.as_bytes()).unwrap();

    // Commit FINAL_HEAD containing only the transcript.
    repo.git_add_all();
    let _final_head = repo.git_commit("FINAL_HEAD: add read-only transcript");

    // FINAL-PACK must succeed and confirm the parent relationship.
    let (ok, stdout) = repo.verify(&["-f", "evidence/VIO-7A-R2"]);
    assert!(ok, "R2-10c(a): final-pack must pass: {stdout}");
    assert!(
        stdout.contains("Evidence verification OK (VIO-7A-R2, final-pack)"),
        "R2-10c(a): final-pack OK missing: {stdout}"
    );

    // Case (b): transcript git_head does not match FINAL_HEAD's parent.
    let repo_b = Vio7ar2EvidenceFixture::new("10c_b");
    let (lh_b, fh_b) = setup_locked_files(&repo_b);
    let _pack_b =
        repo_b.build_and_commit_evidence(LOCKED_TEST_PATH, &lh_b, FIXTURE_HELPER_PATH, &fh_b);
    let fake_transcript = "exit_code: 0\ngit_head: 9999999999999999999999999999999999999999\nmode: read-only\nworktree: clean\nEvidence verification OK (VIO-7A-R2, read-only).\n".to_string();
    std::fs::write(
        repo_b
            .dir
            .join("evidence/VIO-7A-R2/evidence-verifier-final-head.txt"),
        fake_transcript,
    )
    .unwrap();
    repo_b.git_add_all();
    let _final_head_b = repo_b.git_commit("FINAL_HEAD: add fake transcript");
    let (ok_b, stdout_b) = repo_b.verify(&["-f", "evidence/VIO-7A-R2"]);
    assert!(
        !ok_b,
        "R2-10c(b): final-pack must fail with mismatched parent"
    );
    assert!(
        stdout_b.contains("parent"),
        "R2-10c(b): expected parent mismatch failure: {stdout_b}"
    );

    // Case (c): non-transcript file changed between EVIDENCE_HEAD and FINAL_HEAD.
    let repo_c = Vio7ar2EvidenceFixture::new("10c_c");
    let (lh_c, fh_c) = setup_locked_files(&repo_c);
    let _pack_c =
        repo_c.build_and_commit_evidence(LOCKED_TEST_PATH, &lh_c, FIXTURE_HELPER_PATH, &fh_c);
    let (ro_ok_c, ro_stdout_c) = repo_c.verify(&["-r", "evidence/VIO-7A-R2"]);
    assert!(ro_ok_c, "R2-10c(c): read-only must pass: {ro_stdout_c}");
    std::fs::write(
        repo_c
            .dir
            .join("evidence/VIO-7A-R2/evidence-verifier-final-head.txt"),
        ro_stdout_c.as_bytes(),
    )
    .unwrap();
    // Add a spurious production file in the FINAL_HEAD commit.
    std::fs::write(repo_c.dir.join("src/dirty.rs"), "// dirty\n").unwrap();
    repo_c.git_add_all();
    let _final_head_c = repo_c.git_commit("FINAL_HEAD: add transcript plus extra file");
    let (ok_c, stdout_c) = repo_c.verify(&["-f", "evidence/VIO-7A-R2"]);
    assert!(
        !ok_c,
        "R2-10c(c): final-pack must reject extra production file"
    );
    assert!(
        stdout_c.contains("non-transcript file"),
        "R2-10c(c): expected diff-scope failure: {stdout_c}"
    );
}

// ===========================================================================
// R2-10d: Recursive content seal — subdirectory files included, alteration detected
// ===========================================================================
#[test]
#[ignore = "C-12: evidence-verifier tooling; not part of VirtIO core surface"]
fn r2_10d_recursive_seal_detects_subdirectory_changes() {
    let repo = Vio7ar2EvidenceFixture::new("10d");
    let (lh, fh) = setup_locked_files(&repo);
    repo.write("src/lib.rs", "// VIO-7A-R2 source\npub fn dummy() {}\n");
    repo.git_add_all();
    let code_head = repo.git_commit("CODE_HEAD: source files");
    repo.build_complete_evidence(LOCKED_TEST_PATH, &lh, FIXTURE_HELPER_PATH, &fh, &code_head);
    repo.finalize_summary(&code_head);

    // Evidence is uncommitted; FULL mode passes
    let (ok1, stdout1) = repo.verify(&["evidence/VIO-7A-R2"]);
    assert!(ok1, "R2-10d: seal should pass before change: {stdout1}");

    // Now modify a file in the subdirectory
    let subdir = repo.ev_dir.join("mutation-transcripts");
    std::fs::write(subdir.join("S01.txt"), "altered mutation transcript\n").unwrap();

    // Seal should now fail
    let (ok2, stdout2) = repo.verify(&["evidence/VIO-7A-R2"]);
    assert!(!ok2, "R2-10d: seal must fail after change: {stdout2}");
    assert!(
        stdout2.contains("EVIDENCE_CONTENT_SEAL mismatch"),
        "R2-10d: must fail by seal mismatch"
    );
}

// ===========================================================================
// R2-10e: READ-ONLY mode on EVIDENCE_HEAD — passes, worktree clean, no files created
// ===========================================================================
#[test]
#[ignore = "C-12: evidence-verifier tooling; not part of VirtIO core surface"]
fn r2_10e_read_only_passes_on_evidence_head() {
    let repo = Vio7ar2EvidenceFixture::new("10e");
    let (lh, fh) = setup_locked_files(&repo);
    let _pack = repo.build_and_commit_evidence(LOCKED_TEST_PATH, &lh, FIXTURE_HELPER_PATH, &fh);

    // Worktree must be clean before read-only
    assert!(
        repo.git_status_porcelain().is_empty(),
        "R2-10e: worktree not clean before read-only"
    );

    let (ok, stdout) = repo.verify(&["-r", "evidence/VIO-7A-R2"]);
    assert!(ok, "R2-10e: read-only must pass: {stdout}");
    assert!(
        stdout.contains("Evidence verification OK"),
        "R2-10e: {stdout}"
    );
    assert!(
        stdout.contains("[read-only]"),
        "R2-10e: not read-only: {stdout}"
    );
    assert!(
        stdout.contains("worktree: clean"),
        "R2-10e: worktree: {stdout}"
    );

    // Worktree still clean after verifier
    assert!(
        repo.git_status_porcelain().is_empty(),
        "R2-10e: worktree not clean after read-only"
    );
}

// ===========================================================================
// R2-10f: Dirty worktree rejected by READ-ONLY
// ===========================================================================
#[test]
#[ignore = "C-12: evidence-verifier tooling; not part of VirtIO core surface"]
fn r2_10f_read_only_rejects_dirty_worktree() {
    let repo = Vio7ar2EvidenceFixture::new("10f");
    let (lh, fh) = setup_locked_files(&repo);
    let _pack = repo.build_and_commit_evidence(LOCKED_TEST_PATH, &lh, FIXTURE_HELPER_PATH, &fh);

    // Add a production file — worktree becomes dirty
    repo.write(
        "src/dirty-after-evidence-head.rs",
        "// must make read-only fail\n",
    );
    let (ok, stdout) = repo.verify(&["-r", "evidence/VIO-7A-R2"]);
    assert!(!ok, "R2-10f: dirty worktree must fail: {stdout}");
    assert!(
        stdout.contains("clean worktree"),
        "R2-10f: wrong failure: {stdout}"
    );
}

// ===========================================================================
// Helpers
// ===========================================================================
fn assert_gpa_redacted(label: &str, s: &str) {
    let lower = s.to_lowercase();
    assert!(
        !lower.contains("guestaddress"),
        "{label}: contains GuestAddress: {s}"
    );
    assert!(!s.contains("address:"), "{label}: contains address:: {s}");
    assert!(!s.contains("address="), "{label}: contains address=: {s}");
    assert!(
        !lower.contains(&format!("guestaddress(0x{:x})", SENTINEL_GPA)),
        "{label}: GuestAddress sentinel: {s}"
    );
    assert!(
        !lower.contains(&format!("0x{:x}", SENTINEL_GPA)),
        "{label}: sentinel hex: {s}"
    );
    assert!(
        !s.contains(&format!("0x{:X}", SENTINEL_GPA)),
        "{label}: sentinel uppercase hex: {s}"
    );
    assert!(
        !lower.contains(&format!("{:x}", SENTINEL_GPA)),
        "{label}: sentinel hex: {s}"
    );
    assert!(
        !s.contains(&SENTINEL_GPA.to_string()),
        "{label}: sentinel decimal: {s}"
    );
    assert!(
        !lower.contains(&format!("guestaddress(0x{:x})", WRITABLE_GPA)),
        "{label}: GuestAddress writable: {s}"
    );
    assert!(
        !lower.contains(&format!("0x{:x}", WRITABLE_GPA)),
        "{label}: writable hex: {s}"
    );
    assert!(
        !s.contains(&format!("0x{:X}", WRITABLE_GPA)),
        "{label}: writable uppercase hex: {s}"
    );
    assert!(
        !lower.contains(&format!("{:x}", WRITABLE_GPA)),
        "{label}: writable hex: {s}"
    );
    assert!(
        !s.contains(&WRITABLE_GPA.to_string()),
        "{label}: writable decimal: {s}"
    );
}
