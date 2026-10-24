//! VirtIO split-queue fuzz target driving the REAL kernel queue code
//! (`kernel/src/virtio/queue/{chain,ring,state}.rs`, mounted by the
//! `phase4-fuzz` lib through `#[path]`).
//!
//! Untrusted input modelled: every byte of guest memory the queue reads —
//! the descriptor table, indirect tables, the avail ring (`idx` + head
//! entries) — plus the negotiated feature set, queue size, chain limits and
//! memory permissions. The kernel code under test is
//! `ActiveSplitQueue::parse_descriptor_chain`, `acquire_next`,
//! `AcquiredChain::{complete, abort, for_each_*}` and the buffer proxies.
//!
//! Input layout (see `docs/hark-host-test-baseline.md`, round 3):
//!   data[0..16]  control block
//!     c[0]       queue size = 1 << ((c[0] + 3) % 9)   (zero -> 8)
//!     c[1]       flags: bit0 do NOT negotiate INDIRECT_DESC, bit1 negotiate
//!                EVENT_IDX, bit2 payload area read-only, bit3 payload area
//!                write-only, bit4 used ring read-only, bit5 payload area
//!                unmapped
//!     c[2]       max descriptors (0 -> queue size; clamped to queue size)
//!     c[3..5]    max total bytes, LE u16 (0 -> spec maximum)
//!     c[5..7]    avail.idx published by the driver, LE u16
//!     c[7..15]   avail.ring[0..8] head entries (u8 each)
//!     c[15]      per-iteration op bits: 1 = complete, 0 = abort
//!   data[16..]   guest memory image copied to GPA 0 (descriptor table at 0)
//!
//! The old model-only corpus (raw 16-byte descriptors) was converted by
//! prepending a zero control block, so each old input is now a descriptor
//! table parsed by the real code with queue size 8 + INDIRECT negotiated.
#![no_main]

use core::cell::RefCell;

use libfuzzer_sys::fuzz_target;
use phase4_fuzz::virtio::core::*;
use phase4_fuzz::virtio::queue::*;

const MEM: usize = 0x3000;
const DESC_GPA: u64 = 0x0000;
const AVAIL_GPA: u64 = 0x1000;
const USED_GPA: u64 = 0x1400;
const PAYLOAD_GPA: u64 = 0x2000;
const CTRL: usize = 16;

/// Minimal flat guest memory with one permission per region. Mirrors the
/// semantics of r01a-host's `ByteMemoryCell` (validate = bounds + region
/// permission; reads/writes re-validate) without the call logs.
struct FlatMemory {
    domain: MemoryDomainId,
    data: RefCell<Vec<u8>>,
    /// (start, len, perms); first containing region wins.
    regions: Vec<(u64, u64, RegionPermissions)>,
}

impl FlatMemory {
    fn lookup(&self, address: u64, length: u64, access: MemoryAccess) -> core::result::Result<(), MemoryError> {
        // Zero-length ranges touch no byte: accepted at any address, the
        // same rule as r01a-host's ByteMemory (`ByteRegion::contains`) and
        // the r01a test `chain_zero_len_descriptor_parses`.
        if length == 0 {
            return Ok(());
        }
        let end = address.checked_add(length).ok_or(MemoryError::OutOfRange)?;
        if end > MEM as u64 {
            return Err(MemoryError::OutOfRange);
        }
        for &(s, l, p) in &self.regions {
            if address >= s && end <= s + l {
                return if p.allows(access) {
                    Ok(())
                } else {
                    Err(MemoryError::PermissionDenied)
                };
            }
        }
        Err(MemoryError::OutOfRange)
    }
    fn get_u16(&self, gpa: u64) -> u16 {
        let d = self.data.borrow();
        u16::from_le_bytes([d[gpa as usize], d[gpa as usize + 1]])
    }
    fn get_u32(&self, gpa: u64) -> u32 {
        let d = self.data.borrow();
        let g = gpa as usize;
        u32::from_le_bytes([d[g], d[g + 1], d[g + 2], d[g + 3]])
    }
}

impl GuestMemory for FlatMemory {
    fn domain_id(&self) -> MemoryDomainId {
        self.domain
    }
    fn validate_range(
        &self,
        address: GuestAddress,
        length: u64,
        access: MemoryAccess,
    ) -> core::result::Result<(), MemoryError> {
        self.lookup(address.raw(), length, access)
    }
    fn read_bytes(&self, address: GuestAddress, output: &mut [u8]) -> core::result::Result<(), MemoryError> {
        self.lookup(address.raw(), output.len() as u64, MemoryAccess::Read)?;
        let s = address.raw() as usize;
        output.copy_from_slice(&self.data.borrow()[s..s + output.len()]);
        Ok(())
    }
    fn write_bytes(&mut self, address: GuestAddress, input: &[u8]) -> core::result::Result<(), MemoryError> {
        self.lookup(address.raw(), input.len() as u64, MemoryAccess::Write)?;
        let s = address.raw() as usize;
        self.data.borrow_mut()[s..s + input.len()].copy_from_slice(input);
        Ok(())
    }
}

impl QueueControlMemory for FlatMemory {
    fn load_le16_control(&self, address: GuestAddress) -> core::result::Result<u16, MemoryError> {
        let mut b = [0u8; 2];
        self.read_bytes(address, &mut b)?;
        Ok(u16::from_le_bytes(b))
    }
    fn store_le16_control(&mut self, address: GuestAddress, value: u16) -> core::result::Result<(), MemoryError> {
        self.write_bytes(address, &value.to_le_bytes())
    }
}

fn negotiate(st: &DeviceStatusMachine, indirect: bool, event_idx: bool) -> FeatureNegotiation {
    let mut offered = FeatureSet::empty().with_bit(VIRTIO_F_VERSION_1).unwrap();
    if indirect {
        offered = offered.with_bit(VIRTIO_F_INDIRECT_DESC).unwrap();
    }
    if event_idx {
        offered = offered.with_bit(VIRTIO_F_EVENT_IDX).unwrap();
    }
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

fn go_live(neg: &FeatureNegotiation, st: &mut DeviceStatusMachine) {
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE), None).unwrap();
    st.driver_write(DeviceStatus::from_raw(ACKNOWLEDGE | DRIVER), None).unwrap();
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

/// Oracle shared by the parse-only and the acquire path: everything the
/// kernel calls "validated" must actually be inside the limits and inside
/// guest memory the device may touch with that direction.
fn check_validated<'a>(
    descs: impl Iterator<Item = &'a ValidatedDescriptor>,
    len: usize,
    readable_count: usize,
    writable_count: usize,
    readable_bytes: u64,
    writable_bytes: u64,
    total_bytes: u64,
    limits: ChainLimits,
    q: u16,
    mem: &FlatMemory,
) {
    assert!(len >= 1, "validated chain is empty");
    assert!(len as u64 <= u64::from(limits.max_descriptors()), "chain exceeds max_descriptors");
    assert_eq!(readable_count + writable_count, len, "direction counts");
    assert_eq!(readable_bytes.checked_add(writable_bytes), Some(total_bytes), "byte split");
    assert!(total_bytes <= limits.max_total_bytes(), "chain exceeds max_total_bytes");
    let (mut seen_w, mut n, mut rb, mut wb) = (false, 0usize, 0u64, 0u64);
    for d in descs {
        n += 1;
        let access = match d.direction() {
            BufferDirection::DeviceReadable => {
                assert!(!seen_w, "readable descriptor after a writable one");
                rb += u64::from(d.length());
                MemoryAccess::Read
            }
            BufferDirection::DeviceWritable => {
                seen_w = true;
                wb += u64::from(d.length());
                MemoryAccess::Write
            }
        };
        if d.table() == DescriptorTableKind::Direct {
            assert!(d.index() < q, "direct descriptor index outside the queue");
        }
        assert!(
            mem.validate_range(d.address(), u64::from(d.length()), access).is_ok(),
            "validated descriptor escapes guest memory/permissions: {:?}",
            d
        );
    }
    assert_eq!(n, len, "iterator length");
    assert_eq!((rb, wb), (readable_bytes, writable_bytes), "per-descriptor byte sums");
}

struct Sp {
    slots: Vec<DescriptorSlot>,
    visited: Vec<u64>,
    intervals: Vec<IntervalSlot>,
    events: Vec<IntervalSlot>,
}

impl Sp {
    fn new(n: usize, q: u16) -> Self {
        Self {
            slots: vec![DescriptorSlot::empty(); n],
            visited: vec![0u64; visited_words_for(u32::from(q))],
            intervals: vec![IntervalSlot::default(); n],
            events: vec![IntervalSlot::default(); n * 2],
        }
    }
    fn scratch(&mut self) -> ChainScratch<'_> {
        ChainScratch::new(&mut self.slots, &mut self.visited, &mut self.intervals, &mut self.events)
    }
}

fuzz_target!(|data: &[u8]| {
    let mut c = [0u8; CTRL];
    let n = data.len().min(CTRL);
    c[..n].copy_from_slice(&data[..n]);
    let image = data.get(CTRL..).unwrap_or(&[]);

    let q: u16 = 1 << ((u32::from(c[0]) + 3) % 9);
    let flags = c[1];
    let indirect = flags & 1 == 0;
    let event_idx = flags & 2 != 0;
    let max_desc = if c[2] == 0 { u32::from(q) } else { u32::from(c[2]).min(u32::from(q)) };
    let mb = u16::from_le_bytes([c[3], c[4]]);
    let max_bytes = if mb == 0 { SPEC_MAX_TOTAL_BYTES } else { u64::from(mb) };
    let avail_idx = u16::from_le_bytes([c[5], c[6]]);
    let ops = c[15];

    // ── guest memory: image + driver-published avail ring ───────────────
    let mut bytes = vec![0u8; MEM];
    let m = image.len().min(MEM);
    bytes[..m].copy_from_slice(&image[..m]);
    let a = AVAIL_GPA as usize;
    bytes[a + 2..a + 4].copy_from_slice(&avail_idx.to_le_bytes());
    for i in 0..8usize {
        let slot = a + 4 + 2 * (i % usize::from(q));
        bytes[slot..slot + 2].copy_from_slice(&u16::from(c[7 + i]).to_le_bytes());
    }
    let rw = RegionPermissions::read_write();
    let payload_perm = if flags & 4 != 0 {
        RegionPermissions::read_only()
    } else if flags & 8 != 0 {
        RegionPermissions::write_only()
    } else {
        rw
    };
    let used_perm = if flags & 16 != 0 { RegionPermissions::read_only() } else { rw };
    let mut regions = vec![
        (DESC_GPA, AVAIL_GPA, rw),
        (AVAIL_GPA, USED_GPA - AVAIL_GPA, rw),
        (USED_GPA, PAYLOAD_GPA - USED_GPA, used_perm),
    ];
    if flags & 32 == 0 {
        regions.push((PAYLOAD_GPA, MEM as u64 - PAYLOAD_GPA, payload_perm));
    }
    let mut mem = FlatMemory {
        domain: MemoryDomainId::allocate().unwrap(),
        data: RefCell::new(bytes),
        regions,
    };

    // ── device + queue bring-up (fixed, valid) ──────────────────────────
    let mut st = DeviceStatusMachine::try_new().unwrap();
    let neg = negotiate(&st, indirect, event_idx);
    go_live(&neg, &mut st);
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
    // Activation validates the ring ranges against memory; with the used
    // ring read-only it must refuse, which is itself the expected outcome.
    if queue.activate(&mem).is_err() {
        assert!(flags & 16 != 0, "activation refused a fully mapped queue");
        return;
    }
    let limits = ChainLimits::new(q, max_desc, max_bytes).unwrap();
    let mut sp = Sp::new(q as usize, q);

    // ── 1. parse-only: every head of the descriptor table ───────────────
    {
        let active = queue.active().unwrap();
        let features = neg.negotiated().unwrap();
        for head in 0..q.min(16) {
            let mut scratch = sp.scratch();
            if let Ok(chain) =
                active.parse_descriptor_chain(head, features, &mem, limits, &mut scratch)
            {
                check_validated(
                    chain.iter(),
                    chain.len(),
                    chain.readable_count(),
                    chain.writable_count(),
                    chain.readable_bytes(),
                    chain.writable_bytes(),
                    chain.total_bytes(),
                    limits,
                    q,
                    &mem,
                );
            }
        }
        // Out-of-range head is always refused.
        let mut scratch = sp.scratch();
        assert!(matches!(
            active.parse_descriptor_chain(q, features, &mem, limits, &mut scratch),
            Err(ChainError::HeadOutOfBounds { .. })
        ));
    }

    // ── 2. runtime: acquire / complete / abort over the avail ring ──────
    let op = st.operational(neg.negotiated().unwrap()).unwrap();
    let order = NopQueueMemoryOrdering;
    enum Step {
        Empty,
        Failed(RingError),
        Aborted,
        Completed { head: u16, used_len: u32 },
        CompleteFailed,
    }
    for iter in 0..8u32 {
        let (before_avail, before_used) = {
            let a = queue.active().unwrap();
            (a.next_avail_idx(), a.next_used_idx())
        };
        let step = {
            let active = queue.active_mut().unwrap();
            let mut scratch = sp.scratch();
            match active.acquire_next(&op, &mem, limits, &mut scratch, &order) {
                Ok(PollResult::Empty) => Step::Empty,
                Err(e) => Step::Failed(e),
                Ok(PollResult::Acquired(mut lease)) => {
                    assert!(lease.head() < q);
                    assert_eq!(lease.writable_capacity(), lease.writable_bytes());
                    // Lease view and buffer proxies: lengths add up;
                    // reads stay inside the descriptor.
                    let (mut rsum, mut wsum) = (0u64, 0u64);
                    lease.for_each_readable(|b| {
                        rsum += u64::from(b.length());
                        let mut buf = [0u8; 8];
                        let k = (b.length() as usize).min(8);
                        assert!(b.read(&mem, 0, &mut buf[..k]).is_ok(), "read inside a readable descriptor");
                        assert!(b.read(&mem, b.length(), &mut [0u8; 1]).is_err(), "read past descriptor end");
                    });
                    lease.for_each_writable(|b| wsum += u64::from(b.length()));
                    assert_eq!((rsum, wsum), (lease.readable_bytes(), lease.writable_bytes()));
                    assert_eq!(lease.len(), lease.readable_count() + lease.writable_count());

                    if ops & (1 << iter) == 0 {
                        lease.abort();
                        Step::Aborted
                    } else {
                        let cap = lease.writable_capacity();
                        let head = lease.head();
                        if cap < u64::from(u32::MAX) {
                            let over = u32::try_from(cap + 1).unwrap();
                            assert!(
                                matches!(
                                    lease.complete(&mut mem, &order, over),
                                    Err(RingError::UsedLenExceedsWritable { .. })
                                ),
                                "complete accepted used_len > writable capacity"
                            );
                            assert!(lease.is_acquired(), "rejected complete dropped the lease");
                        }
                        let used_len = u32::try_from(cap.min(u64::from(u32::MAX))).unwrap();
                        match lease.complete(&mut mem, &order, used_len) {
                            Ok(_) => Step::Completed { head, used_len },
                            Err(_) => {
                                assert!(lease.is_acquired() || flags & 16 != 0);
                                Step::CompleteFailed
                            }
                        }
                    }
                }
            }
        };
        let active = queue.active().unwrap();
        match step {
            Step::Empty => {
                assert_eq!(avail_idx, before_avail, "Empty with pending entries");
                break;
            }
            Step::Failed(e) => {
                if avail_idx.wrapping_sub(before_avail) > q {
                    assert!(matches!(e, RingError::AvailOverrun { .. }), "{e:?}");
                }
                assert_eq!(active.next_avail_idx(), before_avail, "failed acquire advanced");
                assert!(!active.has_in_flight(), "failed acquire left a lease in flight");
                break;
            }
            Step::Aborted => {
                assert_eq!(active.next_avail_idx(), before_avail, "abort advanced avail");
                assert!(!active.has_in_flight());
                break; // an aborted head would be re-acquired forever
            }
            Step::CompleteFailed => {
                assert_eq!(active.next_used_idx(), before_used, "failed complete advanced used");
                assert!(!active.has_in_flight(), "dropped lease left in flight");
                break;
            }
            Step::Completed { head, used_len } => {
                assert_eq!(active.next_used_idx(), before_used.wrapping_add(1));
                assert_eq!(active.next_avail_idx(), before_avail.wrapping_add(1));
                assert!(!active.has_in_flight());
                let slot = USED_GPA + 4 + 8 * u64::from(before_used % q);
                assert_eq!(mem.get_u32(slot), u32::from(head), "used.id");
                assert_eq!(mem.get_u32(slot + 4), used_len, "used.len");
                assert_eq!(mem.get_u16(USED_GPA + 2), before_used.wrapping_add(1), "used.idx");
            }
        }
    }
});
