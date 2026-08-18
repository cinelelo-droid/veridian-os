//! VIO-7A locked acceptance regressions for the packed virtqueue foundation,
//! **superseded at VIO-7A-R1** (head prior to this edit is locked in
//! `evidence/VIO-7A/VIO7A_LOCKED_TESTS.sha256`; the supersession + old/new
//! hashes are recorded in `evidence/VIO-7A-R1/SUPERSEDED_TESTS.txt`).
//!
//! R1 replaced the free-standing public parser (`parse_packed_chain`, arbitrary
//! head + arbitrary negotiation proof) with the exclusive, operational-proof-
//! bound [`ActivePackedQueue::acquire_next`]. All scenarios (and expectations)
//! are preserved; acquisition now flows through the R1 authority.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use crate::virtio::core::{
    DeviceStatusMachine, FeatureNegotiation, FeatureSet, FeatureValidationPolicy, GuestAddress,
    GuestMemory, MemoryAccess, MemoryDomainId, MemoryError, VIRTIO_F_INDIRECT_DESC,
    VIRTIO_F_RING_PACKED, VIRTIO_F_VERSION_1,
};
use crate::virtio::queue::packed::{
    classify_descriptor_state, encode_packed_descriptor, NopPackedQueueMemoryOrdering,
    PackedAcquireError, PackedAcquireOutcome, PackedChainError, PackedChainLimits,
    PackedChainScratch, PackedConfigError, PackedDescriptorFlags, PackedDescriptorSlot,
    PackedDescriptorState, PackedIntervalSlot, PackedPollOutcome, PackedQueue,
    PackedQueueAddresses, PackedQueueConfig, PackedQueueMemoryOrdering, PackedQueueSize,
    PackedRingPosition, PackedSizeError, PackedWrapCounter, QueueFormat, PACKED_DESC_F_AVAIL,
    PACKED_DESC_F_INDIRECT, PACKED_DESC_F_NEXT, PACKED_DESC_F_USED, PACKED_DESC_F_WRITE,
    PACKED_MAX_QUEUE_SIZE,
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn queue_lib_src() -> String {
    std::fs::read_to_string(root().join("crates/virtio-queue/src/lib.rs")).unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Test memory with per-byte permissions + optional read timeline recording.
// ---------------------------------------------------------------------------

const P_READ: u8 = 1;
const P_WRITE: u8 = 2;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    ReadFlags,
    Acquire,
    ReadBody,
}

struct Mem {
    data: Vec<u8>,
    perms: Vec<u8>,
    domain: MemoryDomainId,
    timeline: Option<Rc<RefCell<Vec<Step>>>>,
}

impl Mem {
    fn new(size: usize) -> Self {
        Self {
            data: vec![0u8; size],
            perms: vec![0u8; size],
            domain: MemoryDomainId::allocate().unwrap(),
            timeline: None,
        }
    }
    fn with_timeline(size: usize, tl: Rc<RefCell<Vec<Step>>>) -> Self {
        let mut m = Self::new(size);
        m.timeline = Some(tl);
        m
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
    fn domain(&self) -> MemoryDomainId {
        self.domain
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
        if let Some(tl) = &self.timeline {
            // The poll reads the 2-byte flags field first, then the 14-byte body.
            let step = if output.len() == 2 {
                Step::ReadFlags
            } else {
                Step::ReadBody
            };
            tl.borrow_mut().push(step);
        }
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
        Ok(())
    }
}

/// Ordering recorder sharing a timeline with the memory.
struct TimelineOrdering(Rc<RefCell<Vec<Step>>>);
impl PackedQueueMemoryOrdering for TimelineOrdering {
    fn acquire_after_available_flag(&self) {
        self.0.borrow_mut().push(Step::Acquire);
    }
}

// ---------------------------------------------------------------------------
// Helpers.
// ---------------------------------------------------------------------------

const DESC_BASE: u64 = 0x1000;
const DRIVER_EVENT: u64 = 0x4000;
const DEVICE_EVENT: u64 = 0x5000;
const PAYLOAD: u64 = 0x1_0000;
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
    for i in DEVICE_EVENT as usize..DEVICE_EVENT as usize + 4 {
        mem.perms[i] = P_WRITE;
    }
    mem.allow_rw(PAYLOAD, PAYLOAD + 0x8000);
}

fn permissive_policy() -> FeatureValidationPolicy {
    FeatureValidationPolicy {
        reject_packed_until_supported: false,
        require_version_1_for_modern: true,
    }
}

fn negotiate(st: &DeviceStatusMachine, indirect: bool) -> FeatureNegotiation {
    let mut offered = FeatureSet::empty()
        .with_bit(VIRTIO_F_VERSION_1)
        .unwrap()
        .with_bit(VIRTIO_F_RING_PACKED)
        .unwrap();
    if indirect {
        offered = offered.with_bit(VIRTIO_F_INDIRECT_DESC).unwrap();
    }
    let mut neg =
        FeatureNegotiation::try_new(st.queue_owner(), offered, permissive_policy()).unwrap();
    neg.set_acknowledged(offered).unwrap();
    neg.accept_features_ok().unwrap();
    neg
}

fn activate(mem: &Mem, owner: crate::virtio::core::DeviceQueueOwner, size: u16) -> PackedQueue {
    let qsize = PackedQueueSize::new(size, PACKED_MAX_QUEUE_SIZE).unwrap();
    let mut q = PackedQueue::new_bound(owner);
    q.stage_config(PackedQueueConfig::new(qsize, std_addrs()))
        .unwrap();
    q.activate(mem).unwrap();
    q
}

/// Descriptor published as Available at `wrap`.
fn avail_desc(addr: u64, len: u32, id: u16, extra: u16, wrap: PackedWrapCounter) -> [u8; 16] {
    let mut flags = extra;
    if wrap == PackedWrapCounter::One {
        flags |= PACKED_DESC_F_AVAIL; // AVAIL == wrap
    } else {
        flags |= PACKED_DESC_F_USED; // USED != wrap (wrap=0 -> USED=1)
    }
    encode_packed_descriptor(addr, len, id, flags)
}

/// Outcome of an exclusive acquisition (VIO-7A-R1).
#[derive(Debug)]
enum AcquireVerdict {
    Empty,
    Acquired(u16, u16, u16, u64, u64),
    Failed(PackedChainError),
}

fn acquire(mem: &Mem, size: u16, indirect: bool, limits: PackedChainLimits) -> AcquireVerdict {
    use crate::virtio::core::{DeviceStatus, ACKNOWLEDGE, DRIVER, DRIVER_OK, FEATURES_OK};
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = negotiate(&st, indirect);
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
    let op = st.operational(proof).unwrap();
    let mut q = activate(mem, st.queue_owner(), size);
    let active = q.active_mut().unwrap();
    let (mut slots, mut intervals, mut events) = (
        vec![PackedDescriptorSlot::empty(); limits.max_descriptors() as usize],
        vec![PackedIntervalSlot::default(); limits.max_descriptors() as usize],
        vec![PackedIntervalSlot::default(); limits.max_descriptors() as usize * 2],
    );
    let mut scratch = PackedChainScratch::new(&mut slots, &mut intervals, &mut events);
    let ord = NopPackedQueueMemoryOrdering;
    let out = active.acquire_next(&op, mem, limits, &mut scratch, &ord);
    match out {
        Ok(PackedAcquireOutcome::Empty) => AcquireVerdict::Empty,
        Ok(PackedAcquireOutcome::Acquired(lease)) => AcquireVerdict::Acquired(
            lease.descriptor_count(),
            lease.buffer_id(),
            lease.readable_count(),
            lease.readable_bytes(),
            lease.writable_bytes(),
        ),
        Err(PackedAcquireError::Chain(e)) => AcquireVerdict::Failed(e),
        Err(e) => panic!("unexpected authority rejection: {e:?}"),
    }
}

// ===========================================================================
// Production gates.
// ===========================================================================

#[test]
#[ignore = "C-12: source-layout audit; superseded by C-13 forbid(unsafe)+token scan"]
fn packed_support_gate_true_and_unsafe_forbidden() {
    // VIO-7B: the packed write-side lifecycle is complete; the gate is `true`
    // (supersedes the pre-VIO-7B `packed_support_gate_stays_false` lock).
    assert!(crate::virtio::queue::packed_queue_supported());
    let lib = queue_lib_src();
    assert!(
        lib.contains("forbid(unsafe_code)"),
        "virtio-queue must keep forbid(unsafe_code)"
    );
    // The frozen VIO-6R5 invariant: lib.rs must not contain the literal `pub mod packed`.
    assert!(
        !lib.contains("pub mod packed"),
        "lib.rs must not contain literal 'pub mod packed'"
    );
    // The packed module is wired via the pq_impl indirection + re-export.
    assert!(
        lib.contains("pub use pq_impl as packed"),
        "packed must be re-exported as `packed`"
    );
}

#[test]
fn operational_finalization_is_permitted() {
    let mut mem = Mem::new(MEM_SIZE);
    prepare(&mut mem, 4);
    let st = DeviceStatusMachine::try_new().unwrap();
    let q = activate(&mem, st.queue_owner(), 4);
    let a = q.active().unwrap();
    // VIO-7B: the write-side lifecycle is complete; finalization is permitted.
    assert_eq!(a.require_operational_finalization(), Ok(()));
}

// ===========================================================================
// Queue size.
// ===========================================================================

#[test]
fn packed_size_boundaries() {
    assert!(matches!(
        PackedQueueSize::new(0, 32768),
        Err(PackedSizeError::Zero)
    ));
    for ok in [1u16, 2, 3, 7, 8, 32767, 32768] {
        assert_eq!(
            PackedQueueSize::new(ok, 32768).unwrap().get(),
            ok,
            "size {ok}"
        );
    }
    // Non power-of-two is valid for packed.
    assert!(PackedQueueSize::new(3, 32768).is_ok());
    assert!(PackedQueueSize::new(7, 32768).is_ok());
    assert!(matches!(
        PackedQueueSize::new(32769, 65535),
        Err(PackedSizeError::AbovePackedMaximum { .. })
    ));
    assert!(matches!(
        PackedQueueSize::new(u16::MAX, u16::MAX),
        Err(PackedSizeError::AbovePackedMaximum { .. })
    ));
    // device_max = 0 -> nonzero selected exceeds it.
    assert!(matches!(
        PackedQueueSize::new(1, 0),
        Err(PackedSizeError::AboveDeviceMaximum {
            selected: 1,
            device_max: 0
        })
    ));
    assert!(matches!(
        PackedQueueSize::new(512, 256),
        Err(PackedSizeError::AboveDeviceMaximum { .. })
    ));
}

// ===========================================================================
// Position / wrap.
// ===========================================================================

#[test]
fn position_initial_is_offset_zero_wrap_one() {
    let p = PackedRingPosition::initial();
    assert_eq!(p.offset(), 0);
    assert_eq!(p.wrap(), PackedWrapCounter::One);
}

#[test]
fn position_advance_wraps_and_toggles() {
    let s = PackedQueueSize::new(4, PACKED_MAX_QUEUE_SIZE).unwrap();
    // zero count is identity
    assert_eq!(
        PackedRingPosition::initial().advance(s, 0).unwrap(),
        PackedRingPosition::initial()
    );
    // +4 -> one lap -> offset 0, wrap Zero
    let p = PackedRingPosition::initial().advance(s, 4).unwrap();
    assert_eq!(p.offset(), 0);
    assert_eq!(p.wrap(), PackedWrapCounter::Zero);
    // +8 -> two laps -> back to initial
    assert_eq!(
        PackedRingPosition::initial().advance(s, 8).unwrap(),
        PackedRingPosition::initial()
    );
    // chain crossing the end: +5 -> offset 1, wrap Zero
    let p = PackedRingPosition::initial().advance(s, 5).unwrap();
    assert_eq!(p.offset(), 1);
    assert_eq!(p.wrap(), PackedWrapCounter::Zero);
}

#[test]
fn position_offset_always_below_size() {
    let s = PackedQueueSize::new(7, PACKED_MAX_QUEUE_SIZE).unwrap();
    let mut p = PackedRingPosition::initial();
    for c in 0..50u16 {
        p = p.advance(s, c).unwrap();
        assert!(p.offset() < 7);
    }
}

#[test]
fn position_distance_distinguishes_wrap() {
    let s = PackedQueueSize::new(4, PACKED_MAX_QUEUE_SIZE).unwrap();
    let a = PackedRingPosition::initial();
    let b = a.advance(s, 4).unwrap(); // (0, Zero)
    assert_ne!(a, b);
    assert_eq!(a.forward_distance(b, s), 4);
    assert_eq!(a.forward_distance(a, s), 0);
    assert_eq!(b.forward_distance(a, s), 4); // period is 8
}

// ===========================================================================
// Descriptor-state classification.
// ===========================================================================

#[test]
fn classification_exhaustive_table() {
    use PackedDescriptorState::*;
    use PackedWrapCounter::*;
    let f = |avail: bool, used: bool| {
        let mut raw = 0u16;
        if avail {
            raw |= PACKED_DESC_F_AVAIL;
        }
        if used {
            raw |= PACKED_DESC_F_USED;
        }
        PackedDescriptorFlags::from_raw_direct(raw).unwrap()
    };
    // expected wrap One
    assert_eq!(classify_descriptor_state(f(false, false), One), Unavailable);
    assert_eq!(
        classify_descriptor_state(f(false, true), One),
        InvalidCombination
    );
    assert_eq!(classify_descriptor_state(f(true, false), One), Available);
    assert_eq!(classify_descriptor_state(f(true, true), One), Used);
    // expected wrap Zero
    assert_eq!(classify_descriptor_state(f(false, false), Zero), Used);
    assert_eq!(classify_descriptor_state(f(false, true), Zero), Available);
    assert_eq!(
        classify_descriptor_state(f(true, false), Zero),
        InvalidCombination
    );
    assert_eq!(classify_descriptor_state(f(true, true), Zero), Unavailable);
    // zero-init memory not available at the initial wrap (One)
    assert_eq!(
        classify_descriptor_state(
            PackedDescriptorFlags::from_raw_direct(0).unwrap(),
            PackedWrapCounter::initial()
        ),
        Unavailable
    );
}

// ===========================================================================
// QueueFormat selection.
// ===========================================================================

#[test]
fn queue_format_selected_from_features_only() {
    assert_eq!(
        QueueFormat::from_features(FeatureSet::empty()),
        QueueFormat::Split
    );
    let packed = FeatureSet::empty().with_bit(VIRTIO_F_RING_PACKED).unwrap();
    assert_eq!(QueueFormat::from_features(packed), QueueFormat::Packed);
    assert!(QueueFormat::from_features(packed).is_packed());
    // A single negotiation yields a single format (no mixed split/packed).
    let v1 = FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap();
    assert_eq!(QueueFormat::from_features(v1), QueueFormat::Split);
}

// ===========================================================================
// Layout.
// ===========================================================================

#[test]
fn layout_alignments_sizes_overlaps() {
    use crate::virtio::queue::packed::PackedQueueLayout;
    let size = PackedQueueSize::new(4, PACKED_MAX_QUEUE_SIZE).unwrap();
    // valid + adjacent: desc 0..64, driver 64..68, device 68..72
    assert!(PackedQueueLayout::compute(
        size,
        PackedQueueAddresses {
            descriptor_ring: GuestAddress::new(0),
            driver_event: GuestAddress::new(64),
            device_event: GuestAddress::new(68),
        }
    )
    .is_ok());
    // desc ring misaligned
    assert!(matches!(
        PackedQueueLayout::compute(
            size,
            PackedQueueAddresses {
                descriptor_ring: GuestAddress::new(8),
                driver_event: GuestAddress::new(0x1000),
                device_event: GuestAddress::new(0x2000),
            }
        ),
        Err(PackedConfigError::Misaligned { .. })
    ));
    // overflow near u64::MAX
    assert!(matches!(
        PackedQueueLayout::compute(
            size,
            PackedQueueAddresses {
                descriptor_ring: GuestAddress::new(u64::MAX - 15),
                driver_event: GuestAddress::new(0x1000),
                device_event: GuestAddress::new(0x2000),
            }
        ),
        Err(PackedConfigError::RangeOverflow { .. })
    ));
    // overlap desc/device
    assert!(matches!(
        PackedQueueLayout::compute(
            size,
            PackedQueueAddresses {
                descriptor_ring: GuestAddress::new(0),
                driver_event: GuestAddress::new(0x1000),
                device_event: GuestAddress::new(48),
            }
        ),
        Err(PackedConfigError::Overlap { .. })
    ));
}

#[test]
fn layout_activation_permission_and_domain_commit() {
    let st = DeviceStatusMachine::try_new().unwrap();
    // device-event region not writable -> permission failure
    let mut bad = Mem::new(MEM_SIZE);
    prepare(&mut bad, 4);
    for i in DEVICE_EVENT as usize..DEVICE_EVENT as usize + 4 {
        bad.perms[i] = P_READ; // read-only, not writable
    }
    let qsize = PackedQueueSize::new(4, PACKED_MAX_QUEUE_SIZE).unwrap();
    let mut q = PackedQueue::new_bound(st.queue_owner());
    q.stage_config(PackedQueueConfig::new(qsize, std_addrs()))
        .unwrap();
    assert!(matches!(
        q.activate(&bad),
        Err(PackedConfigError::Memory { .. })
    ));
    assert!(
        !q.is_ready(),
        "failed activation must not leave the queue active"
    );

    // successful activation commits the domain
    let mut good = Mem::new(MEM_SIZE);
    prepare(&mut good, 4);
    let domain = good.domain();
    let mut q2 = PackedQueue::new_bound(st.queue_owner());
    q2.stage_config(PackedQueueConfig::new(qsize, std_addrs()))
        .unwrap();
    q2.activate(&good).unwrap();
    assert_eq!(q2.active().unwrap().memory_domain(), domain);
}

// ===========================================================================
// Polling + acquire ordering.
// ===========================================================================

/// Drive a fresh status machine to operational, activate the queue bound to it,
/// and poll `poll_mem` (usually the same as `activate_mem`).
fn do_poll<O: PackedQueueMemoryOrdering>(
    activate_mem: &Mem,
    poll_mem: &Mem,
    size: u16,
    ord: &O,
) -> Result<PackedPollOutcome, crate::virtio::queue::packed::PackedRingError> {
    use crate::virtio::core::{DeviceStatus, ACKNOWLEDGE, DRIVER, DRIVER_OK, FEATURES_OK};
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = negotiate(&st, false);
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
    let op = st.operational(proof).unwrap();
    let q = activate(activate_mem, st.queue_owner(), size);
    let active = q.active().unwrap();
    active.poll_next(&op, poll_mem, ord)
}

#[test]
fn poll_zero_initialized_ring_is_empty() {
    // Zero memory: flags=0 -> at initial wrap One this is Unavailable -> Empty.
    let mut mem = Mem::new(MEM_SIZE);
    prepare(&mut mem, 4);
    let ord = NopPackedQueueMemoryOrdering;
    assert_eq!(
        do_poll(&mem, &mem, 4, &ord).unwrap(),
        PackedPollOutcome::Empty
    );
}

#[test]
fn poll_available_and_acquire_ordering_timeline() {
    let tl = Rc::new(RefCell::new(Vec::new()));
    let mut mem = Mem::with_timeline(MEM_SIZE, tl.clone());
    prepare(&mut mem, 4);
    // Publish an Available descriptor at slot 0 (wrap One): AVAIL=1, USED=0.
    mem.put(
        DESC_BASE,
        &avail_desc(PAYLOAD, 16, 7, 0, PackedWrapCounter::One),
    );
    let ord = TimelineOrdering(tl.clone());

    let out = do_poll(&mem, &mem, 4, &ord).unwrap();
    assert_eq!(
        out,
        PackedPollOutcome::Available {
            head: PackedRingPosition::initial()
        }
    );

    // Timeline: ReadFlags ... Acquire ... ReadBody, with NO ReadBody before Acquire.
    let log = tl.borrow().clone();
    let acquire_pos = log
        .iter()
        .position(|s| *s == Step::Acquire)
        .expect("acquire barrier fired");
    assert_eq!(
        log[0],
        Step::ReadFlags,
        "first read must be the flags field"
    );
    assert!(
        log[..acquire_pos].iter().all(|s| *s != Step::ReadBody),
        "no descriptor body may be read before the acquire barrier: {log:?}"
    );
    assert!(
        log[acquire_pos + 1..].contains(&Step::ReadBody),
        "descriptor body read after barrier: {log:?}"
    );
}

#[test]
fn poll_empty_does_not_read_body_or_barrier() {
    let tl = Rc::new(RefCell::new(Vec::new()));
    let mut mem = Mem::with_timeline(MEM_SIZE, tl.clone());
    prepare(&mut mem, 4); // flags stay 0 -> Unavailable at wrap One
    let ord = TimelineOrdering(tl.clone());
    assert_eq!(
        do_poll(&mem, &mem, 4, &ord).unwrap(),
        PackedPollOutcome::Empty
    );
    let log = tl.borrow().clone();
    assert!(
        !log.contains(&Step::Acquire),
        "no barrier on Empty: {log:?}"
    );
    assert!(
        !log.contains(&Step::ReadBody),
        "no body read on Empty: {log:?}"
    );
}

#[test]
fn poll_rejects_foreign_domain() {
    let mut good = Mem::new(MEM_SIZE);
    prepare(&mut good, 4);
    good.put(
        DESC_BASE,
        &avail_desc(PAYLOAD, 16, 7, 0, PackedWrapCounter::One),
    );
    let foreign = Mem::new(MEM_SIZE); // different domain
    let ord = NopPackedQueueMemoryOrdering;
    assert!(matches!(
        do_poll(&good, &foreign, 4, &ord),
        Err(crate::virtio::queue::packed::PackedRingError::MemoryDomainMismatch { .. })
    ));
}

// ===========================================================================
// Direct chain acquisition.
// ===========================================================================

#[test]
fn direct_one_readable_one_writable_and_id_from_last() {
    let mut mem = Mem::new(MEM_SIZE);
    prepare(&mut mem, 8);
    mem.put(
        DESC_BASE,
        &avail_desc(PAYLOAD, 8, 1, PACKED_DESC_F_NEXT, PackedWrapCounter::One),
    );
    mem.put(
        DESC_BASE + 16,
        &avail_desc(
            PAYLOAD + 0x100,
            24,
            9,
            PACKED_DESC_F_WRITE,
            PackedWrapCounter::One,
        ),
    );
    let limits = PackedChainLimits::for_queue(8).unwrap();
    let AcquireVerdict::Acquired(cnt, id, rd, rb, wb) = acquire(&mem, 8, false, limits) else {
        panic!("expected an acquired chain");
    };
    assert_eq!((cnt, id, rd, rb, wb), (2, 9, 1, 8, 24));
}

#[test]
fn direct_readable_after_writable_rejected() {
    let mut mem = Mem::new(MEM_SIZE);
    prepare(&mut mem, 8);
    mem.put(
        DESC_BASE,
        &avail_desc(
            PAYLOAD,
            8,
            1,
            PACKED_DESC_F_NEXT | PACKED_DESC_F_WRITE,
            PackedWrapCounter::One,
        ),
    );
    mem.put(
        DESC_BASE + 16,
        &avail_desc(PAYLOAD + 0x100, 8, 2, 0, PackedWrapCounter::One),
    );
    let limits = PackedChainLimits::for_queue(8).unwrap();
    assert!(matches!(
        acquire(&mem, 8, false, limits),
        AcquireVerdict::Failed(PackedChainError::WriteBeforeRead { .. })
    ));
}

#[test]
fn direct_bad_publication_rejected() {
    let limits = PackedChainLimits::for_queue(8).unwrap();
    // VIO-7A-R1 / availability-first: a Used head (AVAIL==USED==1 at wrap One)
    // is not a current publication for this wrap -> Empty, not a chain error.
    let mut mem = Mem::new(MEM_SIZE);
    prepare(&mut mem, 8);
    mem.put(
        DESC_BASE,
        &encode_packed_descriptor(PAYLOAD, 8, 1, PACKED_DESC_F_AVAIL | PACKED_DESC_F_USED),
    );
    assert!(matches!(
        acquire(&mem, 8, false, limits),
        AcquireVerdict::Empty
    ));

    // A non-published CONTINUATION descriptor remains PublicationMismatch.
    let mut mem = Mem::new(MEM_SIZE);
    prepare(&mut mem, 8);
    mem.put(
        DESC_BASE,
        &avail_desc(PAYLOAD, 8, 1, PACKED_DESC_F_NEXT, PackedWrapCounter::One),
    );
    mem.put(
        DESC_BASE + 16,
        &encode_packed_descriptor(
            PAYLOAD + 0x100,
            8,
            2,
            PACKED_DESC_F_AVAIL | PACKED_DESC_F_USED,
        ),
    );
    assert!(matches!(
        acquire(&mem, 8, false, limits),
        AcquireVerdict::Failed(PackedChainError::PublicationMismatch { index: 1 })
    ));
}

#[test]
fn direct_chain_longer_than_queue() {
    let size = 8u16;
    let mut mem = Mem::new(MEM_SIZE);
    prepare(&mut mem, size);
    // Every descriptor has NEXT -> the chain wraps past the ring.
    for i in 0..size {
        mem.put(
            DESC_BASE + 16 * u64::from(i),
            &avail_desc(PAYLOAD, 4, i, PACKED_DESC_F_NEXT, PackedWrapCounter::One),
        );
    }
    let limits = PackedChainLimits::for_queue(size).unwrap();
    assert!(matches!(
        acquire(&mem, size, false, limits),
        AcquireVerdict::Failed(PackedChainError::ChainLongerThanQueue { .. })
    ));
}

#[test]
fn direct_metadata_overlap_rejected() {
    let mut mem = Mem::new(MEM_SIZE);
    prepare(&mut mem, 8);
    mem.put(
        DESC_BASE,
        &avail_desc(DESC_BASE + 0x10, 8, 1, 0, PackedWrapCounter::One),
    );
    let limits = PackedChainLimits::for_queue(8).unwrap();
    assert!(matches!(
        acquire(&mem, 8, false, limits),
        AcquireVerdict::Failed(PackedChainError::PayloadOverlapsQueueMetadata { .. })
    ));
}

#[test]
fn direct_byte_and_work_limits() {
    let mut mem = Mem::new(MEM_SIZE);
    prepare(&mut mem, 8);
    mem.put(
        DESC_BASE,
        &avail_desc(PAYLOAD, 8, 1, PACKED_DESC_F_NEXT, PackedWrapCounter::One),
    );
    mem.put(
        DESC_BASE + 16,
        &avail_desc(PAYLOAD + 0x100, 8, 2, 0, PackedWrapCounter::One),
    );
    // byte limit 12 < 16 total
    let tight = PackedChainLimits::new(8, 8, 12).unwrap();
    assert!(matches!(
        acquire(&mem, 8, false, tight),
        AcquireVerdict::Failed(PackedChainError::ByteLimit { .. })
    ));
    // work limit 1 < 2 descriptors
    let work1 =
        PackedChainLimits::new(8, 1, crate::virtio::queue::packed::PACKED_SPEC_MAX_TOTAL_BYTES).unwrap();
    assert!(matches!(
        acquire(&mem, 8, false, work1),
        AcquireVerdict::Failed(PackedChainError::WorkLimit { .. })
    ));
}

// ===========================================================================
// Indirect table acquisition.
// ===========================================================================

const TABLE: u64 = 0x1_8000;

fn build_indirect(
    mem: &mut Mem,
    size: u16,
    outer_extra: u16,
    outer_len: u32,
    entries: &[[u8; 16]],
) {
    prepare(mem, size);
    mem.allow_ro(TABLE, TABLE + 0x1000);
    mem.put(
        DESC_BASE,
        &avail_desc(
            TABLE,
            outer_len,
            42,
            PACKED_DESC_F_INDIRECT | outer_extra,
            PackedWrapCounter::One,
        ),
    );
    for (i, e) in entries.iter().enumerate() {
        mem.put(TABLE + 16 * i as u64, e);
    }
}

fn entry(addr: u64, len: u32, write: bool) -> [u8; 16] {
    encode_packed_descriptor(addr, len, 0, if write { PACKED_DESC_F_WRITE } else { 0 })
}

#[test]
fn indirect_valid_multi_and_direction_order() {
    let mut mem = Mem::new(MEM_SIZE);
    build_indirect(
        &mut mem,
        8,
        0,
        32,
        &[entry(PAYLOAD, 8, false), entry(PAYLOAD + 0x100, 8, true)],
    );
    let AcquireVerdict::Acquired(cnt, id, ..) =
        acquire(&mem, 8, true, PackedChainLimits::for_queue(8).unwrap())
    else {
        panic!("expected an acquired chain");
    };
    assert_eq!(cnt, 2);
    assert_eq!(id, 42); // outer descriptor id is the buffer id
}

#[test]
fn indirect_missing_feature_rejected() {
    let mut mem = Mem::new(MEM_SIZE);
    build_indirect(&mut mem, 8, 0, 16, &[entry(PAYLOAD, 16, false)]);
    // negotiate WITHOUT indirect (but WITH packed, so acquisition proceeds to
    // the walker, which must reject the table).
    assert!(matches!(
        acquire(&mem, 8, false, PackedChainLimits::for_queue(8).unwrap()),
        AcquireVerdict::Failed(PackedChainError::IndirectNotNegotiated)
    ));
}

#[test]
fn indirect_zero_and_non_multiple_lengths() {
    let mut mem = Mem::new(MEM_SIZE);
    build_indirect(&mut mem, 8, 0, 0, &[]);
    assert!(matches!(
        acquire(&mem, 8, true, PackedChainLimits::for_queue(8).unwrap()),
        AcquireVerdict::Failed(PackedChainError::IndirectLengthZero { .. })
    ));
    let mut mem = Mem::new(MEM_SIZE);
    build_indirect(&mut mem, 8, 0, 24, &[entry(PAYLOAD, 16, false)]);
    assert!(matches!(
        acquire(&mem, 8, true, PackedChainLimits::for_queue(8).unwrap()),
        AcquireVerdict::Failed(PackedChainError::IndirectLengthNotMultiple { .. })
    ));
}

#[test]
fn indirect_outer_write_and_next_rejected() {
    let mut mem = Mem::new(MEM_SIZE);
    build_indirect(
        &mut mem,
        8,
        PACKED_DESC_F_WRITE,
        16,
        &[entry(PAYLOAD, 16, false)],
    );
    assert!(matches!(
        acquire(&mem, 8, true, PackedChainLimits::for_queue(8).unwrap()),
        AcquireVerdict::Failed(PackedChainError::IndirectOuterWrite { .. })
    ));
    let mut mem = Mem::new(MEM_SIZE);
    build_indirect(
        &mut mem,
        8,
        PACKED_DESC_F_NEXT,
        16,
        &[entry(PAYLOAD, 16, false)],
    );
    assert!(matches!(
        acquire(&mem, 8, true, PackedChainLimits::for_queue(8).unwrap()),
        AcquireVerdict::Failed(PackedChainError::IndirectWithNext { .. })
    ));
}

#[test]
fn indirect_nested_reserved_rejected() {
    let mut mem = Mem::new(MEM_SIZE);
    let nested = encode_packed_descriptor(PAYLOAD, 16, 0, PACKED_DESC_F_INDIRECT);
    build_indirect(&mut mem, 8, 0, 16, &[nested]);
    assert!(matches!(
        acquire(&mem, 8, true, PackedChainLimits::for_queue(8).unwrap()),
        AcquireVerdict::Failed(PackedChainError::InvalidFlags { .. })
    ));
}

// ===========================================================================
// Authority / source invariants (split vs packed separation).
// ===========================================================================

#[test]
#[ignore = "C-12: source-layout audit; superseded by C-13 forbid(unsafe)+token scan"]
fn authority_types_are_not_clone_and_separate_from_split() {
    let chain_src =
        std::fs::read_to_string(root().join("crates/virtio-queue/src/packed/chain.rs")).unwrap();
    let state_src =
        std::fs::read_to_string(root().join("crates/virtio-queue/src/packed/state.rs")).unwrap();
    // PackedChainLease must not derive Clone/Copy.
    let vpc = &chain_src[chain_src.find("pub struct PackedChainLease").unwrap()..];
    let vpc = &vpc[..vpc.find('{').unwrap()];
    assert!(!vpc.contains("Clone"), "PackedChainLease must not be Clone");
    // ActivePackedQueue must not derive Clone/Copy.
    let apq = &state_src[state_src.find("pub struct ActivePackedQueue").unwrap()..];
    let apq = &apq[..apq.find('{').unwrap()];
    assert!(
        !apq.contains("Clone"),
        "ActivePackedQueue must not be Clone"
    );
    // The packed chain authority is a distinct type from the split one.
    assert!(chain_src.contains("PackedChainLease"));
    let split_chain =
        std::fs::read_to_string(root().join("crates/virtio-queue/src/chain.rs")).unwrap();
    assert!(split_chain.contains("ValidatedDescriptorChain"));
    // Buffer proxies exist and hide the raw GPA (no address accessor on the proxy).
    assert!(chain_src.contains("pub struct PackedReadableBuffer"));
    assert!(chain_src.contains("pub struct PackedWritableBuffer"));
    let start = chain_src.find("impl PackedReadableBuffer").unwrap();
    let end = chain_src.find("impl PackedWritableBuffer").unwrap();
    let readable_impl = &chain_src[start..end];
    assert!(
        !readable_impl.contains("fn address"),
        "readable proxy must not expose raw GPA"
    );
}

#[test]
#[ignore = "C-12: source-layout audit; superseded by C-13 forbid(unsafe)+token scan"]
fn packed_uses_checked_arithmetic_not_saturating_authority() {
    let pos =
        std::fs::read_to_string(root().join("crates/virtio-queue/src/packed/position.rs")).unwrap();
    assert!(
        !pos.contains("saturating_add"),
        "position advance must use checked arithmetic"
    );
    assert!(
        pos.contains("checked_add"),
        "position advance must use checked_add"
    );
    // No modulo by an unchecked/zero size: size is validated >= 1 before division.
    assert!(!pos.contains("% 0"));
}
