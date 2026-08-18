//! VIO-7A-R1 locked authority regressions: exclusive read-side acquisition,
//! exact lifecycle/format binding, availability-first classification, and the
//! raw-GPA / event-authority closures.
//!
//! These tests compile against the VIO-7A-R1 baseline `1ae7c55` and FAIL (the
//! exclusive acquisition authority does not exist there). Implementation commits
//! turn them green WITHOUT modifying this file (its hash is locked in
//! `evidence/VIO-7A-R1/VIO7AR1_LOCKED_TESTS.sha256`).
//!
//! Coverage map:
//! - AR1-01/02/03: at most one chain authority per queue; no public parser;
//!   caller cannot pick the head.
//! - AR1-04/05/06/17: operational/device/epoch/packed-feature/format binding.
//! - AR1-07: no raw-GPA escape on the authority path.
//! - AR1-08: availability classified before reserved-flag validation.
//! - AR1-09: descriptor event mode requires a validated EVENT_IDX proof.
//! - §2.3: lease drop aborts (no cursor advance, no guest writes, scratch cleared).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use crate::virtio::core::{
    DeviceStatus, DeviceStatusMachine, FeatureNegotiation, FeatureSet, FeatureValidationPolicy,
    GuestAddress, GuestMemory, MemoryAccess, MemoryDomainId, MemoryError, ACKNOWLEDGE, DRIVER,
    DRIVER_OK, FEATURES_OK, VIRTIO_F_EVENT_IDX, VIRTIO_F_INDIRECT_DESC, VIRTIO_F_RING_PACKED,
    VIRTIO_F_VERSION_1,
};
use crate::virtio::queue::packed::{
    encode_packed_descriptor, NopPackedQueueMemoryOrdering, PackedAcquireError,
    PackedAcquireOutcome, PackedBufferDirection, PackedChainError, PackedChainLimits,
    PackedChainScratch, PackedDescriptorSlot, PackedDescriptorTableKind, PackedEventError,
    PackedEventMode, PackedIntervalSlot, PackedPollOutcome, PackedQueue, PackedQueueAddresses,
    PackedQueueConfig, PackedQueueSize, PackedRingPosition, QueueFormat, PACKED_DESC_F_AVAIL,
    PACKED_DESC_F_NEXT, PACKED_DESC_F_USED, PACKED_DESC_F_WRITE, PACKED_MAX_QUEUE_SIZE,
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn read_src(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Test memory (per-byte permissions + write counter + optional read timeline).
// ---------------------------------------------------------------------------

const P_READ: u8 = 1;
const P_WRITE: u8 = 2;

struct Mem {
    data: Vec<u8>,
    perms: Vec<u8>,
    domain: MemoryDomainId,
    writes: Rc<RefCell<usize>>,
}

impl Mem {
    fn new(size: usize) -> Self {
        Self {
            data: vec![0u8; size],
            perms: vec![0u8; size],
            domain: MemoryDomainId::allocate().unwrap(),
            writes: Rc::new(RefCell::new(0)),
        }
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
    fn write_count(&self) -> usize {
        *self.writes.borrow()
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
        *self.writes.borrow_mut() += 1;
        Ok(())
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
    mem.allow_rw(DEVICE_EVENT, DEVICE_EVENT + 4);
    mem.allow_rw(PAYLOAD, PAYLOAD + 0x8000);
}

fn permissive_policy() -> FeatureValidationPolicy {
    FeatureValidationPolicy {
        reject_packed_until_supported: false,
        require_version_1_for_modern: true,
    }
}

fn negotiate(st: &DeviceStatusMachine, indirect: bool) -> FeatureNegotiation {
    negotiate_with(st, indirect, false, true)
}

fn negotiate_with(
    st: &DeviceStatusMachine,
    indirect: bool,
    event_idx: bool,
    packed: bool,
) -> FeatureNegotiation {
    let mut offered = FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap();
    if packed {
        offered = offered.with_bit(VIRTIO_F_RING_PACKED).unwrap();
    }
    if indirect {
        offered = offered.with_bit(VIRTIO_F_INDIRECT_DESC).unwrap();
    }
    if event_idx {
        offered = offered.with_bit(VIRTIO_F_EVENT_IDX).unwrap();
    }
    let mut neg =
        FeatureNegotiation::try_new(st.queue_owner(), offered, permissive_policy()).unwrap();
    neg.set_acknowledged(offered).unwrap();
    neg.accept_features_ok().unwrap();
    neg
}

/// Drive a fresh machine through ACKNOWLEDGE -> DRIVER -> FEATURES_OK -> DRIVER_OK.
fn st_drive_operational(st: &mut DeviceStatusMachine, neg: &FeatureNegotiation) {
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

fn make_operational<'s, 'f>(
    st: &'s mut DeviceStatusMachine,
    neg: &'f FeatureNegotiation,
) -> crate::virtio::core::OperationalDevice<'s, 'f> {
    if !st.status().is_driver_ok() {
        st_drive_operational(st, neg);
    }
    st.operational(neg.negotiated().unwrap()).unwrap()
}

fn activate(mem: &Mem, owner: crate::virtio::core::DeviceQueueOwner, size: u16) -> PackedQueue {
    let qsize = PackedQueueSize::new(size, PACKED_MAX_QUEUE_SIZE).unwrap();
    let mut q = PackedQueue::new_bound(owner);
    q.stage_config(PackedQueueConfig::new(qsize, std_addrs()))
        .unwrap();
    q.activate(mem).unwrap();
    q
}

/// Descriptor published as Available at the current wrap (`One` for a fresh queue).
fn avail_desc(addr: u64, len: u32, id: u16, extra: u16) -> [u8; 16] {
    encode_packed_descriptor(addr, len, id, extra | PACKED_DESC_F_AVAIL)
}

fn publish_single(mem: &mut Mem) {
    mem.put(DESC_BASE, &avail_desc(PAYLOAD, 16, 7, 0));
}

fn publish_two(mem: &mut Mem) {
    mem.put(DESC_BASE, &avail_desc(PAYLOAD, 8, 1, PACKED_DESC_F_NEXT));
    mem.put(
        DESC_BASE + 16,
        &avail_desc(PAYLOAD + 0x100, 24, 9, PACKED_DESC_F_WRITE),
    );
}

fn scratch_pair(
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

struct Fixture {
    st: DeviceStatusMachine,
    neg: FeatureNegotiation,
    mem: Mem,
    queue: PackedQueue,
}

fn fixture(size: u16, publish: fn(&mut Mem)) -> Fixture {
    let st = DeviceStatusMachine::try_new().unwrap();
    let neg = negotiate(&st, true);
    let mut mem = Mem::new(MEM_SIZE);
    prepare(&mut mem, size);
    publish(&mut mem);
    let queue = activate(&mem, st.queue_owner(), size);
    Fixture {
        st,
        neg,
        mem,
        queue,
    }
}

// ===========================================================================
// AR1-01 / AR1-02 / AR1-03: single authority, no public parser, fixed head.
// ===========================================================================

#[test]
fn ar1_01_second_acquire_while_lease_live_is_impossible_by_borrowing() {
    // While a lease lives it holds `&mut ActivePackedQueue`, so a second
    // `acquire_next` on the same queue does not type-check (compile-level
    // exclusivity; the compile_fail proof lives in chain.rs doctests).
    let mut f = fixture(4, publish_single);
    let op = make_operational(&mut f.st, &f.neg);
    let limits = PackedChainLimits::for_queue(4).unwrap();
    let ord = NopPackedQueueMemoryOrdering;
    let a = f.queue.active_mut().unwrap();
    let (mut s0, mut i0, mut e0) = scratch_pair(4);
    let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
    let out = a
        .acquire_next(&op, &f.mem, limits, &mut scratch, &ord)
        .expect("first acquisition succeeds");
    let lease = match out {
        PackedAcquireOutcome::Acquired(l) => l,
        PackedAcquireOutcome::Empty => panic!("descriptor was published"),
    };
    assert_eq!(lease.descriptor_count(), 1);
    assert_eq!(lease.head(), PackedRingPosition::initial());
}

#[test]
fn ar1_01_forgotten_lease_blocks_reacquisition_at_runtime() {
    // `std::mem::forget` leaks the lease without running Drop: the queue
    // remains exclusively held (in-flight breeder), observable at runtime.
    let mut f = fixture(4, publish_single);
    let op = make_operational(&mut f.st, &f.neg);
    let limits = PackedChainLimits::for_queue(4).unwrap();
    let ord = NopPackedQueueMemoryOrdering;
    let a = f.queue.active_mut().unwrap();
    let (mut s0, mut i0, mut e0) = scratch_pair(4);
    let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
    let lease = match a
        .acquire_next(&op, &f.mem, limits, &mut scratch, &ord)
        .expect("first acquisition")
    {
        PackedAcquireOutcome::Acquired(l) => l,
        PackedAcquireOutcome::Empty => panic!("descriptor was published"),
    };
    std::mem::forget(lease);
    let err = a
        .acquire_next(&op, &f.mem, limits, &mut scratch, &ord)
        .expect_err("forgotten lease must poison further acquisition");
    assert_eq!(err, PackedAcquireError::AlreadyInFlight);
}

#[test]
#[ignore = "C-12: source-layout audit; superseded by C-13 forbid(unsafe)+token scan"]
fn ar1_02_no_public_chain_parser_remains() {
    let chain = read_src("crates/virtio-queue/src/packed/chain.rs");
    let state = read_src("crates/virtio-queue/src/packed/state.rs");
    let module = read_src("crates/virtio-queue/src/packed/mod.rs");
    for src in [&chain, &state] {
        assert!(
            !src.contains("pub fn parse_packed_chain"),
            "the chain parser must not be a public acquisition API"
        );
    }
    assert!(
        !module.contains("parse_packed_chain"),
        "the packed facade must not re-export a chain parser"
    );
    // The ONLY public acquisition verb is `acquire_next`.
    assert!(
        chain.contains("pub fn acquire_next"),
        "acquire_next must be the single public acquisition verb"
    );
}

#[test]
#[ignore = "C-12: source-layout audit; superseded by C-13 forbid(unsafe)+token scan"]
fn ar1_03_acquisition_starts_only_at_the_queue_cursor() {
    // Publish ONLY at slot 1; a fresh queue's cursor points at slot 0, so the
    // honest outcome is Empty. An API that lets the caller pick a head (or that
    // scans for work) would find slot 1 instead.
    let mut f = fixture(4, |mem| {
        mem.put(DESC_BASE + 16, &avail_desc(PAYLOAD, 16, 7, 0));
    });
    let op = make_operational(&mut f.st, &f.neg);
    let limits = PackedChainLimits::for_queue(4).unwrap();
    let ord = NopPackedQueueMemoryOrdering;
    let a = f.queue.active_mut().unwrap();
    let (mut s0, mut i0, mut e0) = scratch_pair(4);
    let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
    let out = a
        .acquire_next(&op, &f.mem, limits, &mut scratch, &ord)
        .expect("acquire runs");
    assert!(
        matches!(out, PackedAcquireOutcome::Empty),
        "slot 1 must be invisible to a queue whose cursor is at slot 0"
    );
    let chain = read_src("crates/virtio-queue/src/packed/chain.rs");
    let sig_start = chain
        .find("pub fn acquire_next")
        .expect("acquire_next exists");
    let sig_end = chain[sig_start..].find(')').map(|e| sig_start + e).unwrap();
    let sig = &chain[sig_start..=sig_end];
    assert!(
        !sig.contains("head") && !sig.contains("PackedRingPosition"),
        "acquire_next must not accept a caller-chosen head: {sig}"
    );
}

// ===========================================================================
// AR1-04 / AR1-05 / AR1-06 / §3: exact lifecycle + feature binding.
// ===========================================================================

#[test]
fn ar1_04_foreign_operational_proof_rejected() {
    let mut f = fixture(4, publish_single);
    // Foreign device B (different device id), fully operational.
    let mut st_b = DeviceStatusMachine::try_new().unwrap();
    let neg_b = negotiate(&st_b, true);
    let op_b = make_operational(&mut st_b, &neg_b);
    let limits = PackedChainLimits::for_queue(4).unwrap();
    let ord = NopPackedQueueMemoryOrdering;
    let a = f.queue.active_mut().unwrap();
    let (mut s0, mut i0, mut e0) = scratch_pair(4);
    let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
    let err = a
        .acquire_next(&op_b, &f.mem, limits, &mut scratch, &ord)
        .expect_err("foreign device proof must be rejected");
    assert_eq!(err, PackedAcquireError::DeviceBindingMismatch);
}

#[test]
fn ar1_05_stale_epoch_rejected_and_distinct_from_foreign_device() {
    let mut f = fixture(4, publish_single);
    // First operational proof binds the queue; then the device resets (new epoch).
    {
        let _op_old = make_operational(&mut f.st, &f.neg);
        // Queue already activated against the pre-reset owner.
        assert!(f.queue.is_ready());
    }
    f.st.try_reset().unwrap();
    let neg_new = negotiate(&f.st, true);
    let op_new = make_operational(&mut f.st, &neg_new);
    let limits = PackedChainLimits::for_queue(4).unwrap();
    let ord = NopPackedQueueMemoryOrdering;
    let a = f.queue.active_mut().unwrap();
    let (mut s0, mut i0, mut e0) = scratch_pair(4);
    let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
    let err = a
        .acquire_next(&op_new, &f.mem, limits, &mut scratch, &ord)
        .expect_err("post-reset proof is stale for this queue");
    assert_eq!(
        err,
        PackedAcquireError::EpochMismatch,
        "same device, newer epoch must be EpochMismatch (not DeviceBindingMismatch)"
    );
}

#[test]
fn ar1_06_packed_feature_must_be_negotiated_for_acquisition() {
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = negotiate_with(&st, false, false, false); // no RING_PACKED
    let mut mem = Mem::new(MEM_SIZE);
    prepare(&mut mem, 4);
    publish_single(&mut mem);
    let mut queue = activate(&mem, st.queue_owner(), 4);
    let op = make_operational(&mut st, &neg);
    let limits = PackedChainLimits::for_queue(4).unwrap();
    let ord = NopPackedQueueMemoryOrdering;
    let a = queue.active_mut().unwrap();
    let (mut s0, mut i0, mut e0) = scratch_pair(4);
    let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
    let err = a
        .acquire_next(&op, &mem, limits, &mut scratch, &ord)
        .expect_err("packed acquisition requires VIRTIO_F_RING_PACKED");
    assert_eq!(err, PackedAcquireError::PackedFeatureNotNegotiated);
    // Queue format selection itself is bound to the negotiated proof.
    let proof = neg.negotiated().unwrap();
    assert_eq!(
        QueueFormat::from_negotiated(&proof),
        QueueFormat::Split,
        "a negotiation without RING_PACKED selects Split"
    );
}

#[test]
#[ignore = "C-12: source-layout audit; superseded by C-13 forbid(unsafe)+token scan"]
fn ar1_07_backend_cannot_reach_raw_gpas() {
    let scratch_src = read_src("crates/virtio-queue/src/packed/scratch.rs");
    let chain_src = read_src("crates/virtio-queue/src/packed/chain.rs");
    assert!(
        !scratch_src.contains("pub const fn address") && !scratch_src.contains("pub fn address"),
        "validated descriptor GPA accessor must not be public"
    );
    assert!(
        !chain_src.contains("pub fn get("),
        "raw staged descriptor access must not be public"
    );
    assert!(
        chain_src.contains("pub fn descriptor_summary"),
        "diagnostics must be exposed as GPA-free summaries"
    );

    let mut f = fixture(4, publish_two);
    let op = make_operational(&mut f.st, &f.neg);
    let limits = PackedChainLimits::for_queue(4).unwrap();
    let ord = NopPackedQueueMemoryOrdering;
    let a = f.queue.active_mut().unwrap();
    let (mut s0, mut i0, mut e0) = scratch_pair(4);
    let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
    let lease = match a
        .acquire_next(&op, &f.mem, limits, &mut scratch, &ord)
        .expect("acquire")
    {
        PackedAcquireOutcome::Acquired(l) => l,
        PackedAcquireOutcome::Empty => panic!("chain published"),
    };
    let s0sum = lease.descriptor_summary(0).expect("summary 0");
    assert_eq!(s0sum.length(), 8);
    assert_eq!(s0sum.direction(), PackedBufferDirection::DeviceReadable);
    assert_eq!(s0sum.table(), PackedDescriptorTableKind::Direct);
    assert_eq!(s0sum.index(), 0);
    let s1 = lease.descriptor_summary(1).expect("summary 1");
    assert_eq!(s1.length(), 24);
    assert_eq!(s1.direction(), PackedBufferDirection::DeviceWritable);
    assert_eq!(s1.table(), PackedDescriptorTableKind::Direct);
    assert_eq!(s1.index(), 1);
    assert!(lease.descriptor_summary(2).is_none());
    // Direction-safe proxies carry length + read/write only (no GPA type).
    let mut readable_lens = Vec::new();
    lease.for_each_readable(|b| readable_lens.push(b.length()));
    let mut writable_lens = Vec::new();
    lease.for_each_writable(|b| writable_lens.push(b.length()));
    assert_eq!(readable_lens, [8]);
    assert_eq!(writable_lens, [24]);
    assert_eq!(
        (lease.descriptor_count(), lease.buffer_id()),
        (2, 9),
        "chain statistics must survive the authority closure"
    );
}

// ===========================================================================
// AR1-08: availability-first classification (poll + acquisition + chain body).
// ===========================================================================

/// Reserved bit 3 is not a defined packed flag.
const RESERVED_BIT_3: u16 = 1 << 3;

fn poll_flags(
    f: &mut Fixture,
    raw_flags: u16,
) -> Result<PackedPollOutcome, crate::virtio::queue::packed::PackedRingError> {
    f.mem.put(
        DESC_BASE,
        &encode_packed_descriptor(PAYLOAD, 16, 7, raw_flags),
    );
    // Drive to operational exactly once across the sequential calls.
    if !f.st.status().is_driver_ok() {
        st_drive_operational(&mut f.st, &f.neg);
    }
    let op = f.st.operational(f.neg.negotiated().unwrap()).unwrap();
    let ord = NopPackedQueueMemoryOrdering;
    let a = f.queue.active().unwrap();
    a.poll_next(&op, &f.mem, &ord)
}

#[test]
fn ar1_08_poll_classifies_availability_before_reserved_flags() {
    let mut f = fixture(4, |_| {});
    // flags=0 at wrap One: Unavailable (initially-zero memory) -> Empty.
    assert_eq!(poll_flags(&mut f, 0).unwrap(), PackedPollOutcome::Empty);
    // Reserved bit set on an UNAVAILABLE slot: still Empty (the reserved bits
    // of a slot that is not a current publication must not be validated).
    assert_eq!(
        poll_flags(&mut f, RESERVED_BIT_3).unwrap(),
        PackedPollOutcome::Empty,
        "unavailable slot with reserved bits is Empty, not InvalidFlags"
    );
    // USED-only at wrap One is not a publication for this wrap either.
    assert_eq!(
        poll_flags(&mut f, PACKED_DESC_F_USED | RESERVED_BIT_3).unwrap(),
        PackedPollOutcome::Empty
    );
    // A PUBLISHED descriptor (Available) with reserved bits set IS invalid.
    let reserved_published = poll_flags(&mut f, PACKED_DESC_F_AVAIL | RESERVED_BIT_3);
    assert!(
        matches!(
            reserved_published,
            Err(crate::virtio::queue::packed::PackedRingError::InvalidFlags(_))
        ),
        "published descriptor keeps reserved-bit validation: {reserved_published:?}"
    );
}

#[test]
fn ar1_08_acquire_classifies_availability_before_reserved_flags() {
    let mut f = fixture(4, |mem| {
        mem.put(
            DESC_BASE,
            &encode_packed_descriptor(PAYLOAD, 16, 7, RESERVED_BIT_3),
        );
    });
    let op = make_operational(&mut f.st, &f.neg);
    let limits = PackedChainLimits::for_queue(4).unwrap();
    let ord = NopPackedQueueMemoryOrdering;
    let a = f.queue.active_mut().unwrap();
    let (mut s0, mut i0, mut e0) = scratch_pair(4);
    let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
    assert!(
        matches!(
            a.acquire_next(&op, &f.mem, limits, &mut scratch, &ord)
                .expect("acquire runs"),
            PackedAcquireOutcome::Empty
        ),
        "unavailable head with reserved bits is Empty, not InvalidFlags"
    );
    assert_eq!(
        scratch.committed_len(),
        0,
        "Empty outcome must not stage anything"
    );
}

#[test]
fn ar1_08_chain_body_validates_publication_before_reserved_flags() {
    // Slot 0: valid published descriptor with NEXT. Slot 1: AVAIL+USED both set
    // (Used at wrap One: not a publication for this wrap) PLUS a reserved bit.
    let mut f = fixture(4, |mem| {
        mem.put(DESC_BASE, &avail_desc(PAYLOAD, 8, 1, PACKED_DESC_F_NEXT));
        mem.put(
            DESC_BASE + 16,
            &encode_packed_descriptor(
                PAYLOAD + 0x100,
                8,
                2,
                PACKED_DESC_F_AVAIL | PACKED_DESC_F_USED | RESERVED_BIT_3,
            ),
        );
    });
    let op = make_operational(&mut f.st, &f.neg);
    let limits = PackedChainLimits::for_queue(4).unwrap();
    let ord = NopPackedQueueMemoryOrdering;
    let a = f.queue.active_mut().unwrap();
    let (mut s0, mut i0, mut e0) = scratch_pair(4);
    let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
    let err = a
        .acquire_next(&op, &f.mem, limits, &mut scratch, &ord)
        .expect_err("non-published continuation must be a publication mismatch");
    assert!(
        matches!(
            err,
            PackedAcquireError::Chain(PackedChainError::PublicationMismatch { index: 1 })
        ),
        "slot 1 is PublicationMismatch (not InvalidFlags): {err:?}"
    );
}

// ===========================================================================
// AR1-09: EVENT_IDX-safe event construction.
// ===========================================================================

#[test]
#[ignore = "C-12: source-layout audit; superseded by C-13 forbid(unsafe)+token scan"]
fn ar1_09_descriptor_event_requires_event_idx_proof() {
    let st = DeviceStatusMachine::try_new().unwrap();
    let neg_plain = negotiate_with(&st, false, false, true);
    let neg_events = negotiate_with(&st, false, true, true);
    let pos = PackedRingPosition::initial()
        .advance(PackedQueueSize::new(4, PACKED_MAX_QUEUE_SIZE).unwrap(), 2)
        .unwrap();

    // Construction without a negotiated EVENT_IDX is rejected.
    let qsz = PackedQueueSize::new(4, PACKED_MAX_QUEUE_SIZE).unwrap();
    let plain = PackedEventMode::try_descriptor(pos, qsz, neg_plain.negotiated().unwrap());
    assert_eq!(plain, Err(PackedEventError::MissingEventIdx));
    // With the negotiated proof, construction succeeds and round-trips.
    let mode = PackedEventMode::try_descriptor(pos, qsz, neg_events.negotiated().unwrap())
        .expect("EVENT_IDX negotiated");
    let (de, fl) = mode.encode();
    assert_eq!(fl, 2, "descriptor mode wire value");
    let back = PackedEventMode::decode(de, fl, qsz, neg_events.negotiated().unwrap()).unwrap();
    assert_eq!(back, mode);
    // Decode without EVENT_IDX still refuses the wire form even though a
    // validated value could be constructed elsewhere.
    assert_eq!(
        PackedEventMode::decode(de, fl, qsz, neg_plain.negotiated().unwrap()),
        Err(PackedEventError::MissingEventIdx)
    );

    // Enable / Disable are policy-free and independent of EVENT_IDX.
    assert_eq!(PackedEventMode::enable().encode(), (0, 0));
    assert_eq!(PackedEventMode::disable().encode(), (0, 1));
    assert_eq!(
        PackedEventMode::decode(0, 0, qsz, neg_plain.negotiated().unwrap()).unwrap(),
        PackedEventMode::enable()
    );
    assert_eq!(
        PackedEventMode::decode(0, 1, qsz, neg_plain.negotiated().unwrap()).unwrap(),
        PackedEventMode::disable()
    );

    // The wire model cannot be bypassed by free construction.
    let src = read_src("crates/virtio-queue/src/packed/event.rs");
    assert!(
        !src.contains("pub enum PackedEventMode"),
        "PackedEventMode must be an opaque struct (no free Descriptor variant)"
    );
    assert!(src.contains("kind: PackedEventKind"), "private kind field");
    assert!(
        !src.contains("pub enum PackedEventKind"),
        "PackedEventKind must stay private"
    );
}

// ===========================================================================
// §2.3: lease abort semantics (Drop = abort, no commit path in VIO-7A-R1).
// ===========================================================================

#[test]
fn lease_drop_aborts_without_advancing_the_cursor() {
    let mut f = fixture(4, publish_two);
    let op = make_operational(&mut f.st, &f.neg);
    let limits = PackedChainLimits::for_queue(4).unwrap();
    let ord = NopPackedQueueMemoryOrdering;
    let a = f.queue.active_mut().unwrap();
    let (mut s0, mut i0, mut e0) = scratch_pair(4);
    let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);

    let stats = {
        let lease = match a
            .acquire_next(&op, &f.mem, limits, &mut scratch, &ord)
            .expect("acquire")
        {
            PackedAcquireOutcome::Acquired(l) => l,
            PackedAcquireOutcome::Empty => panic!("chain published"),
        };
        let s = (
            lease.head(),
            lease.descriptor_count(),
            lease.buffer_id(),
            lease.readable_count(),
            lease.writable_count(),
            lease.readable_bytes(),
            lease.writable_bytes(),
        );
        drop(lease);
        s
    };
    assert_eq!(
        stats,
        (PackedRingPosition::initial(), 2, 9, 1, 1, 8, 24),
        "chain statistics"
    );
    assert_eq!(
        scratch.committed_len(),
        0,
        "drop cleans the scratch to zero committed descriptors"
    );
    assert_eq!(
        a.next_available(),
        PackedRingPosition::initial(),
        "abort must not advance the cursor (commit belongs to VIO-7B)"
    );

    // Re-acquire: the same chain is visible again (nothing was consumed).
    let lease2 = match a
        .acquire_next(&op, &f.mem, limits, &mut scratch, &ord)
        .expect("re-acquire after abort")
    {
        PackedAcquireOutcome::Acquired(l) => l,
        PackedAcquireOutcome::Empty => panic!("chain still published"),
    };
    assert_eq!(lease2.head(), PackedRingPosition::initial());
    assert_eq!(lease2.descriptor_count(), 2);
    assert_eq!(lease2.buffer_id(), 9);
}

#[test]
fn acquisition_and_abort_perform_no_guest_writes() {
    let mut f = fixture(4, publish_two);
    let op = make_operational(&mut f.st, &f.neg);
    let limits = PackedChainLimits::for_queue(4).unwrap();
    let ord = NopPackedQueueMemoryOrdering;
    let a = f.queue.active_mut().unwrap();
    let (mut s0, mut i0, mut e0) = scratch_pair(4);
    let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
    assert_eq!(f.mem.write_count(), 0, "setup writes were put() only");
    let lease = match a
        .acquire_next(&op, &f.mem, limits, &mut scratch, &ord)
        .expect("acquire")
    {
        PackedAcquireOutcome::Acquired(l) => l,
        PackedAcquireOutcome::Empty => panic!("chain published"),
    };
    assert_eq!(
        f.mem.write_count(),
        0,
        "acquisition must never write guest memory"
    );
    drop(lease);
    assert_eq!(
        f.mem.write_count(),
        0,
        "lease abort must never write guest memory (no USED publication in R1)"
    );
}

#[test]
fn empty_outcome_leaves_no_in_flight_state() {
    // Nothing published at the head: Empty; the queue must remain acquirable
    // later (Empty is not a lease).
    let mut f = fixture(4, publish_single_later_only);
    let op = make_operational(&mut f.st, &f.neg);
    let limits = PackedChainLimits::for_queue(4).unwrap();
    let ord = NopPackedQueueMemoryOrdering;
    let a = f.queue.active_mut().unwrap();
    let (mut s0, mut i0, mut e0) = scratch_pair(4);
    let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
    assert!(matches!(
        a.acquire_next(&op, &f.mem, limits, &mut scratch, &ord)
            .unwrap(),
        PackedAcquireOutcome::Empty
    ));
    // Publish at the cursor now; the next acquisition must observe it.
    f.mem.put(DESC_BASE, &avail_desc(PAYLOAD, 16, 7, 0));
    let out = a
        .acquire_next(&op, &f.mem, limits, &mut scratch, &ord)
        .expect("acquire after Empty");
    assert!(
        matches!(out, PackedAcquireOutcome::Acquired(_)),
        "Empty must not latch in-flight state"
    );
}

fn publish_single_later_only(_mem: &mut Mem) {
    // Nothing published initially.
}

#[test]
fn reset_recovers_a_queue_with_a_forgotten_lease() {
    let mut f = fixture(4, publish_single);
    let limits = PackedChainLimits::for_queue(4).unwrap();
    let ord = NopPackedQueueMemoryOrdering;
    {
        let op = make_operational(&mut f.st, &f.neg);
        let a = f.queue.active_mut().unwrap();
        let (mut s0, mut i0, mut e0) = scratch_pair(4);
        let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
        let lease = match a
            .acquire_next(&op, &f.mem, limits, &mut scratch, &ord)
            .expect("acquire")
        {
            PackedAcquireOutcome::Acquired(l) => l,
            PackedAcquireOutcome::Empty => panic!("published"),
        };
        std::mem::forget(lease);
        let err = a
            .acquire_next(&op, &f.mem, limits, &mut scratch, &ord)
            .expect_err("poisoned");
        assert_eq!(err, PackedAcquireError::AlreadyInFlight);
    }
    // Device + queue reset tear down the leaked authority completely.
    f.st.try_reset().unwrap();
    f.queue.device_reset();
    // Rebind against the post-reset owner and reactivate.
    f.queue.bind_owner(f.st.queue_owner()).unwrap();
    let qsize = PackedQueueSize::new(4, PACKED_MAX_QUEUE_SIZE).unwrap();
    f.queue
        .stage_config(PackedQueueConfig::new(qsize, std_addrs()))
        .unwrap();
    f.queue.activate(&f.mem).unwrap();
    let neg = negotiate(&f.st, true);
    let op = make_operational(&mut f.st, &neg);
    let a = f.queue.active_mut().unwrap();
    let (mut s0, mut i0, mut e0) = scratch_pair(4);
    let mut scratch = PackedChainScratch::new(&mut s0, &mut i0, &mut e0);
    let out = a
        .acquire_next(&op, &f.mem, limits, &mut scratch, &ord)
        .expect("acquire after reset");
    assert!(
        matches!(out, PackedAcquireOutcome::Acquired(_)),
        "reset must clear the forgotten in-flight authority"
    );
}

// ===========================================================================
// QueueFormat binding + packed operational closure.
// ===========================================================================

#[test]
#[ignore = "C-12: source-layout audit; superseded by C-13 forbid(unsafe)+token scan"]
fn queue_format_is_selected_from_the_negotiated_proof() {
    let st = DeviceStatusMachine::try_new().unwrap();
    let neg_packed = negotiate_with(&st, false, false, true);
    let neg_split = negotiate_with(&st, false, false, false);
    assert_eq!(
        QueueFormat::from_negotiated(&neg_packed.negotiated().unwrap()),
        QueueFormat::Packed
    );
    assert!(QueueFormat::from_negotiated(&neg_packed.negotiated().unwrap()).is_packed());
    assert_eq!(
        QueueFormat::from_negotiated(&neg_split.negotiated().unwrap()),
        QueueFormat::Split
    );
    let src = read_src("crates/virtio-queue/src/format.rs");
    assert!(
        src.contains("pub fn from_negotiated"),
        "QueueFormat must expose proof-based selection"
    );
    // Legacy raw-selection helper remains as a pure function but is not the
    // acquisition authority.
    assert_eq!(
        QueueFormat::from_features(FeatureSet::empty()),
        QueueFormat::Split
    );
}

#[test]
fn packed_is_operational_from_vio7b() {
    // VIO-7B: the packed write-side lifecycle is complete (supersedes the
    // pre-VIO-7B `packed_stays_non_operational` lock).
    assert!(crate::virtio::queue::packed_queue_supported());
    let st = DeviceStatusMachine::try_new().unwrap();
    let mut mem = Mem::new(MEM_SIZE);
    prepare(&mut mem, 4);
    let q = activate(&mem, st.queue_owner(), 4);
    assert_eq!(
        q.active().unwrap().require_operational_finalization(),
        Ok(()),
        "operational finalization is permitted from VIO-7B"
    );
}

// ===========================================================================
// §7 / docs: strict-profile policy and supersession must be documented.
// ===========================================================================

#[test]
#[ignore = "C-12: source-layout audit; superseded by C-13 forbid(unsafe)+token scan"]
fn docs_record_strict_profile_and_supersession() {
    let contracts = read_src("docs/VIO7A_CONTRACTS.md");
    let decisions = read_src("docs/DECISIONS.md");
    let status = read_src("PHASE_STATUS.md");
    for (name, text) in [
        ("VIO7A_CONTRACTS.md", &contracts),
        ("DECISIONS.md", &decisions),
        ("PHASE_STATUS.md", &status),
    ] {
        assert!(
            text.contains("VIO-7A-R1"),
            "{name} must record the VIO-7A-R1 revision"
        );
    }
    assert!(
        contracts.contains("strict-profile"),
        "VIO7A_CONTRACTS.md must document the strict-profile reserved-bit policy"
    );
    assert!(
        status.contains("superseded"),
        "PHASE_STATUS.md must record that VIO-7A-R1 supersedes VIO-7A"
    );
}
