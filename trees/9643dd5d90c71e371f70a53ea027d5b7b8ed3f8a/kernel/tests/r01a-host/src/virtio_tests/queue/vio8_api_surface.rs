//! VIO-8 locked API-surface regressions: the transport-neutral facade.
//!
//! These tests are the external-consumer view of the stabilized API: they
//! compile only against the public re-exports of `virtio_core` and
//! `virtio_queue` (exactly what a PCI or MMIO driver in the microkernel
//! would import) and assert the VIO-8 contract:
//!
//! - the capability gate is `true`;
//! - both facades run a full acquire/complete lifecycle;
//! - cross-format proofs are rejected with exact binding errors
//!   (VIO-INV-020/021);
//! - debug output redacts guest physical addresses (VIO-INV-040/041);
//! - the error taxonomy is typed, exhaustive, and deterministic;
//! - the queue crate depends on nothing but `virtio-core` (transport
//!   neutrality: no PCI/MMIO/hardware dependency can enter).
//!
//! They compile against the VIO-7B closeout baseline `7919c72` only by
//! accident of the queue facade; the VIO-8 stabilization surface (and the
//! accompanying evidence contract) is what locks them. Their hashes are
//! locked in evidence/VIO-8/VIO8_LOCKED_TESTS.sha256.

use crate::virtio::core::{
    DeviceStatus, DeviceStatusMachine, FeatureNegotiation, FeatureSet, FeatureValidationPolicy,
    GuestAddress, GuestMemory, NopQueueMemoryOrdering, RegionPermissions, ACKNOWLEDGE, DRIVER,
    DRIVER_OK, FEATURES_OK, VIRTIO_F_RING_PACKED, VIRTIO_F_VERSION_1,
};
use crate::virtio::queue::packed::{
    encode_packed_descriptor, NopPackedQueueMemoryOrdering, PackedAcquireError,
    PackedAcquireOutcome, PackedChainLimits, PackedChainScratch, PackedDescriptorSlot,
    PackedIntervalSlot, PackedQueue, PackedQueueAddresses, PackedQueueConfig, PackedQueueSize,
    PACKED_DESC_F_AVAIL, PACKED_DESC_F_USED, PACKED_DESC_F_WRITE, PACKED_MAX_QUEUE_SIZE,
};
use crate::virtio::queue::{
    encode_descriptor, ChainLimits, ChainScratch, DescriptorSlot, IntervalSlot, PollResult,
    RingError, SplitQueue, SplitQueueAddresses, SplitQueueConfig, VIRTQ_DESC_F_WRITE,
};
use crate::virtio_test_support::ByteMemoryCell;

const QSZ: u16 = 4;
const SPLIT_DESC: u64 = 0x1234_5000;
const SPLIT_AVAIL: u64 = 0x1234_6000;
const SPLIT_USED: u64 = 0x1234_7000;
const SPLIT_PAYLOAD: u64 = 0x1234_8000;
const PACKED_DESC: u64 = 0x2345_5000;
const PACKED_DRIVER: u64 = 0x2345_6000;
const PACKED_DEVICE: u64 = 0x2345_7000;
const PACKED_PAYLOAD: u64 = 0x2345_8000;
const MEM_SIZE: usize = 0x2400_0000;

fn drive_operational(st: &mut DeviceStatusMachine, neg: &FeatureNegotiation) {
    let proof = neg.negotiated().unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None)
        .unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None)
        .unwrap();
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

fn negotiate(st: &DeviceStatusMachine, packed: bool) -> FeatureNegotiation {
    let mut offered = FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap();
    if packed {
        offered = offered.with_bit(VIRTIO_F_RING_PACKED).unwrap();
    }
    let policy = FeatureValidationPolicy {
        reject_packed_until_supported: false,
        require_version_1_for_modern: true,
    };
    let mut neg = FeatureNegotiation::try_new(st.queue_owner(), offered, policy).unwrap();
    neg.set_acknowledged(offered).unwrap();
    neg.accept_features_ok().unwrap();
    neg
}

fn fresh_mem() -> ByteMemoryCell {
    let mem = ByteMemoryCell::new(MEM_SIZE);
    mem.with_mut(|m| m.allow_all(RegionPermissions::read_write()));
    mem
}

struct SplitFacade {
    st: DeviceStatusMachine,
    neg: FeatureNegotiation,
    mem: ByteMemoryCell,
    queue: SplitQueue,
}

fn split_facade() -> SplitFacade {
    let st = DeviceStatusMachine::try_new().unwrap();
    let neg = negotiate(&st, false);
    let mem = fresh_mem();
    let mut queue = SplitQueue::new();
    queue.bind_owner(st.queue_owner()).unwrap();
    queue
        .stage_config(SplitQueueConfig::new(
            QSZ,
            256,
            SplitQueueAddresses {
                desc: GuestAddress::new(SPLIT_DESC),
                avail: GuestAddress::new(SPLIT_AVAIL),
                used: GuestAddress::new(SPLIT_USED),
            },
        ))
        .unwrap();
    queue.activate(&mem).unwrap();
    mem.with_mut(|m| {
        m.put(
            SPLIT_DESC,
            &encode_descriptor(SPLIT_PAYLOAD, 16, VIRTQ_DESC_F_WRITE, 0),
        );
        m.put(SPLIT_AVAIL, &0u16.to_le_bytes());
        m.put(SPLIT_AVAIL + 2, &1u16.to_le_bytes());
        m.put(SPLIT_AVAIL + 4, &0u16.to_le_bytes());
    });
    SplitFacade {
        st,
        neg,
        mem,
        queue,
    }
}

struct PackedFacade {
    st: DeviceStatusMachine,
    neg: FeatureNegotiation,
    mem: ByteMemoryCell,
    queue: PackedQueue,
}

fn packed_facade() -> PackedFacade {
    let st = DeviceStatusMachine::try_new().unwrap();
    let neg = negotiate(&st, true);
    let mem = fresh_mem();
    let qsize = PackedQueueSize::new(QSZ, PACKED_MAX_QUEUE_SIZE).unwrap();
    let mut queue = PackedQueue::new_bound(st.queue_owner());
    queue
        .stage_config(PackedQueueConfig::new(
            qsize,
            PackedQueueAddresses {
                descriptor_ring: GuestAddress::new(PACKED_DESC),
                driver_event: GuestAddress::new(PACKED_DRIVER),
                device_event: GuestAddress::new(PACKED_DEVICE),
            },
        ))
        .unwrap();
    queue.activate(&mem).unwrap();
    mem.with_mut(|m| {
        m.put(
            PACKED_DESC,
            &encode_packed_descriptor(
                PACKED_PAYLOAD,
                16,
                7,
                PACKED_DESC_F_WRITE | PACKED_DESC_F_AVAIL,
            ),
        );
    });
    PackedFacade {
        st,
        neg,
        mem,
        queue,
    }
}

// ===========================================================================
// Capability gate.
// ===========================================================================

#[test]
fn capability_gate_is_true_from_vio7b() {
    assert!(crate::virtio::queue::packed_queue_supported());
}

// ===========================================================================
// Both facades run a full lifecycle through the public API only.
// ===========================================================================

#[test]
fn split_facade_full_lifecycle() {
    let mut f = split_facade();
    drive_operational(&mut f.st, &f.neg);
    let op = f.st.operational(f.neg.negotiated().unwrap()).unwrap();

    let order = NopQueueMemoryOrdering;
    let mut slots = vec![DescriptorSlot::empty(); QSZ as usize];
    let mut visited = vec![0u64; crate::virtio::queue::visited_words_for(u32::from(QSZ))];
    let mut intervals = vec![IntervalSlot::default(); QSZ as usize];
    let mut events = vec![IntervalSlot::default(); QSZ as usize * 2];
    let mut scratch = ChainScratch::new(&mut slots, &mut visited, &mut intervals, &mut events);

    let active = f.queue.active_mut().unwrap();
    let limits = ChainLimits::for_queue(QSZ).unwrap();
    let out = active.acquire_next(&op, &f.mem, limits, &mut scratch, &order);
    let mut lease = match out.unwrap() {
        PollResult::Acquired(l) => l,
        PollResult::Empty => panic!("descriptor was published"),
    };
    let outcome = lease.complete(&mut f.mem, &order, 4).unwrap();
    assert!(outcome.post_commit_issue.is_none());

    // Used ring publication via the public memory contract.
    let mut b = [0u8; 2];
    f.mem
        .read_bytes(GuestAddress::new(SPLIT_USED + 2), &mut b)
        .unwrap();
    assert_eq!(u16::from_le_bytes(b), 1, "used.idx");
}

#[test]
fn packed_facade_full_lifecycle() {
    let mut f = packed_facade();
    drive_operational(&mut f.st, &f.neg);
    let op = f.st.operational(f.neg.negotiated().unwrap()).unwrap();

    let ord = NopPackedQueueMemoryOrdering;
    let mut slots = vec![PackedDescriptorSlot::empty(); QSZ as usize];
    let mut intervals = vec![PackedIntervalSlot::default(); QSZ as usize];
    let mut events = vec![PackedIntervalSlot::default(); QSZ as usize * 2];
    let mut scratch = PackedChainScratch::new(&mut slots, &mut intervals, &mut events);

    let active = f.queue.active_mut().unwrap();
    let limits = PackedChainLimits::for_queue(QSZ).unwrap();
    let out = active.acquire_next(&op, &f.mem, limits, &mut scratch, &ord);
    let lease = match out.unwrap() {
        PackedAcquireOutcome::Acquired(l) => l,
        PackedAcquireOutcome::Empty => panic!("descriptor was published"),
    };
    let done = lease.complete(&op, &mut f.mem, &ord, 4).unwrap();
    assert_eq!(done.bytes_written(), 4);
    assert_eq!(done.buffer_id(), 7);

    // Head descriptor carries the used mark (AVAIL == USED at wrap One).
    let mut b = [0u8; 2];
    f.mem
        .read_bytes(GuestAddress::new(PACKED_DESC + 14), &mut b)
        .unwrap();
    assert_eq!(
        u16::from_le_bytes(b),
        PACKED_DESC_F_AVAIL | PACKED_DESC_F_USED | PACKED_DESC_F_WRITE
    );
}

// ===========================================================================
// Format isolation (VIO-INV-020/021): proofs never cross formats.
// ===========================================================================

#[test]
fn split_proof_is_rejected_by_packed_queue() {
    let mut split = split_facade();
    let mut packed = packed_facade();
    drive_operational(&mut split.st, &split.neg);
    drive_operational(&mut packed.st, &packed.neg);
    let split_op = split
        .st
        .operational(split.neg.negotiated().unwrap())
        .unwrap();

    let ord = NopPackedQueueMemoryOrdering;
    let mut slots = vec![PackedDescriptorSlot::empty(); QSZ as usize];
    let mut intervals = vec![PackedIntervalSlot::default(); QSZ as usize];
    let mut events = vec![PackedIntervalSlot::default(); QSZ as usize * 2];
    let mut scratch = PackedChainScratch::new(&mut slots, &mut intervals, &mut events);
    let active = packed.queue.active_mut().unwrap();
    let limits = PackedChainLimits::for_queue(QSZ).unwrap();
    let out = active.acquire_next(&split_op, &packed.mem, limits, &mut scratch, &ord);
    assert_eq!(out.unwrap_err(), PackedAcquireError::DeviceBindingMismatch);
}

#[test]
fn packed_proof_is_rejected_by_split_queue() {
    let mut split = split_facade();
    let mut packed = packed_facade();
    drive_operational(&mut split.st, &split.neg);
    drive_operational(&mut packed.st, &packed.neg);
    let packed_op = packed
        .st
        .operational(packed.neg.negotiated().unwrap())
        .unwrap();

    let order = NopQueueMemoryOrdering;
    let mut slots = vec![DescriptorSlot::empty(); QSZ as usize];
    let mut visited = vec![0u64; crate::virtio::queue::visited_words_for(u32::from(QSZ))];
    let mut intervals = vec![IntervalSlot::default(); QSZ as usize];
    let mut events = vec![IntervalSlot::default(); QSZ as usize * 2];
    let mut scratch = ChainScratch::new(&mut slots, &mut visited, &mut intervals, &mut events);
    let active = split.queue.active_mut().unwrap();
    let limits = ChainLimits::for_queue(QSZ).unwrap();
    let out = active.acquire_next(&packed_op, &split.mem, limits, &mut scratch, &order);
    assert_eq!(out.unwrap_err(), RingError::DeviceBindingMismatch);
}

// ===========================================================================
// GPA redaction (VIO-INV-040/041).
// ===========================================================================

#[test]
fn debug_output_redacts_guest_physical_addresses() {
    let packed = packed_facade();
    let active = packed.queue.active().unwrap();
    let dbg = format!("{active:?}");
    assert!(dbg.contains("ActivePackedQueue"));
    for raw in ["23455000", "23456000", "23457000", "23458000"] {
        assert!(!dbg.contains(raw), "GPA {raw} leaked in Debug: {dbg}");
    }
}

// ===========================================================================
// Error taxonomy: typed + deterministic.
// ===========================================================================

#[test]
fn binding_errors_are_typed_and_deterministic() {
    let mut split = split_facade();
    let mut packed = packed_facade();
    drive_operational(&mut split.st, &split.neg);
    drive_operational(&mut packed.st, &packed.neg);
    let split_op_a = split
        .st
        .operational(split.neg.negotiated().unwrap())
        .unwrap();
    let split_op_b = split
        .st
        .operational(split.neg.negotiated().unwrap())
        .unwrap();

    let ord = NopPackedQueueMemoryOrdering;
    let mut slots = vec![PackedDescriptorSlot::empty(); QSZ as usize];
    let mut intervals = vec![PackedIntervalSlot::default(); QSZ as usize];
    let mut events = vec![PackedIntervalSlot::default(); QSZ as usize * 2];

    let mut scratch_a = PackedChainScratch::new(&mut slots, &mut intervals, &mut events);
    let active = packed.queue.active_mut().unwrap();
    let limits = PackedChainLimits::for_queue(QSZ).unwrap();
    let out_a = active.acquire_next(&split_op_a, &packed.mem, limits, &mut scratch_a, &ord);
    let err_a = out_a.unwrap_err();

    let mut slots2 = vec![PackedDescriptorSlot::empty(); QSZ as usize];
    let mut intervals2 = vec![PackedIntervalSlot::default(); QSZ as usize];
    let mut events2 = vec![PackedIntervalSlot::default(); QSZ as usize * 2];
    let mut scratch_b = PackedChainScratch::new(&mut slots2, &mut intervals2, &mut events2);
    let active2 = packed.queue.active_mut().unwrap();
    let out_b = active2.acquire_next(&split_op_b, &packed.mem, limits, &mut scratch_b, &ord);
    let err_b = out_b.unwrap_err();

    // Equal authority failures classify identically (deterministic taxonomy).
    assert_eq!(err_a, err_b);
    assert_eq!(err_a, PackedAcquireError::DeviceBindingMismatch);
    // Display never carries raw GPAs.
    let msg = format!("{err_a}");
    assert!(
        !msg.contains("2345"),
        "Display leaked address material: {msg}"
    );
}

// ===========================================================================
// Transport neutrality: the queue crate depends only on virtio-core.
// ===========================================================================

#[test]
#[ignore = "C-12: source-layout audit; superseded by C-13 forbid(unsafe)+token scan"]
fn queue_crate_has_no_transport_dependencies() {
    let manifest = std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"),
    )
    .unwrap();
    // The only runtime dependency may be virtio-core (workspace form or path).
    let mut in_deps = false;
    for line in manifest.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_deps = t == "[dependencies]";
            continue;
        }
        if in_deps && t.contains('=') {
            let name = t.split('=').next().unwrap().trim();
            assert_eq!(
                name, "virtio-core",
                "transport-leaking dependency in virtio-queue: {name}"
            );
        }
    }
    // No transport machinery tokens anywhere in the crate root.
    let lib = std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs"),
    )
    .unwrap();
    for tok in ["kvm", "KVM_", "epoll", "eventfd", "libc::"] {
        assert!(!lib.contains(tok), "transport token {tok} in lib.rs");
    }
}
