//! Descriptor-chain parsing and validation (VIO-3 / VIO-3R0 / VIO-3R1).
//!
//! Full validation before any committed chain is exposed. Caller-provided
//! scratch only; no heap; no `unsafe`. Overlap detection is O(n log n).

#![allow(clippy::too_many_arguments)]
#![allow(clippy::manual_div_ceil)]
#![allow(clippy::manual_unwrap_or)]
#![allow(clippy::manual_unwrap_or_default)]
#![allow(dead_code)]

use crate::virtio::core::{
    GuestAddress, GuestMemory, GuestMemoryRange, MemoryAccess, MemoryError, NegotiatedFeatures,
    VIRTIO_F_INDIRECT_DESC,
};

use crate::virtio::queue::desc::{DESC_SIZE, RawDescriptor};
use crate::virtio::queue::error::{QueueArea, QueueConfigError};
use crate::virtio::queue::layout::SplitQueueLayout;
use crate::virtio::queue::state::ActiveSplitQueue;

/// Spec total buffer length ceiling (VirtIO: chains must not exceed 2^32 bytes).
pub const SPEC_MAX_TOTAL_BYTES: u64 = 1u64 << 32;

/// Maximum indirect table entries (full u16 index domain size).
pub const MAX_INDIRECT_ENTRIES: u32 = 65_536;

/// Where a descriptor lives for diagnostics.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum DescriptorTableKind {
    /// Main queue descriptor table.
    Direct,
    /// Indirect table referenced by an outer descriptor.
    Indirect,
}

/// Which scratch area is undersized.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ScratchArea {
    /// Descriptor output slots.
    Descriptors,
    /// Overlap interval slots.
    Intervals,
    /// Event/sort scratch (needs 2 * n).
    SortScratch,
    /// Direct visited bitmap.
    DirectVisited,
    /// Indirect visited bitmap.
    IndirectVisited,
}

/// Chain validation errors (VIO-3R0).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChainError {
    /// Head index >= queue size.
    HeadOutOfBounds {
        /// Index.
        index: u16,
        /// Queue size.
        queue_size: u16,
    },
    /// `next` index out of bounds.
    NextOutOfBounds {
        /// Table.
        table: DescriptorTableKind,
        /// Index.
        index: u16,
        /// Table entry count.
        table_size: u32,
    },
    /// Offset arithmetic overflow.
    OffsetOverflow {
        /// Table.
        table: DescriptorTableKind,
        /// Index.
        index: u16,
    },
    /// Descriptor entry escapes table range.
    EntryOutOfTable {
        /// Table.
        table: DescriptorTableKind,
        /// Index.
        index: u16,
    },
    /// Guest memory domain does not match the active queue domain (VIO-4R4).
    MemoryDomainMismatch {
        /// Domain bound at activation.
        expected: u64,
        /// Domain of the provided handle.
        actual: u64,
    },
    /// Guest memory read failed for a descriptor entry.
    DescriptorRead {
        /// Table.
        table: DescriptorTableKind,
        /// Index.
        index: u16,
        /// Source.
        source: MemoryError,
    },
    /// Payload range validation failed.
    PayloadMemory {
        /// Table.
        table: DescriptorTableKind,
        /// Index.
        index: u16,
        /// Source.
        source: MemoryError,
    },
    /// Address + length overflow for a payload.
    PayloadOverflow {
        /// Table.
        table: DescriptorTableKind,
        /// Index.
        index: u16,
    },
    /// Unknown / reserved flags.
    InvalidFlags {
        /// Table.
        table: DescriptorTableKind,
        /// Index.
        index: u16,
        /// Raw flags.
        flags: u16,
    },
    /// `INDIRECT | NEXT` combination.
    IndirectWithNext {
        /// Outer index.
        index: u16,
    },
    /// Nested / recursive indirect.
    NestedIndirect {
        /// Index inside indirect table.
        index: u16,
    },
    /// Direct chain cycle.
    DirectCycle {
        /// Index.
        index: u16,
    },
    /// Indirect chain cycle.
    IndirectCycle {
        /// Index.
        index: u16,
    },
    /// Work limit exceeded.
    WorkLimit {
        /// Limit.
        limit: u32,
    },
    /// Byte limit exceeded.
    ByteLimit {
        /// Limit.
        limit: u64,
    },
    /// Indirect feature not negotiated.
    IndirectNotNegotiated,
    /// Indirect length is zero.
    IndirectLengthZero {
        /// Outer index.
        index: u16,
    },
    /// Indirect length not multiple of 16.
    IndirectLengthNotMultiple {
        /// Outer index.
        index: u16,
        /// Length.
        length: u32,
    },
    /// Indirect table base misaligned.
    IndirectAddressMisaligned {
        /// Outer index.
        index: u16,
    },
    /// Indirect range overflows.
    IndirectRangeOverflow {
        /// Outer index.
        index: u16,
    },
    /// Indirect entry count exceeds policy.
    IndirectEntryCountTooLarge {
        /// Outer index.
        index: u16,
        /// Count.
        count: u32,
    },
    /// Indirect table memory rejected.
    IndirectTableMemoryRejected {
        /// Outer index.
        index: u16,
        /// Source.
        source: MemoryError,
    },
    /// Writable before later readable.
    WriteBeforeRead {
        /// Index.
        index: u16,
    },
    /// Payload-to-payload overlap involving a write.
    DangerousOverlap {
        /// First.
        a: u16,
        /// Second.
        b: u16,
    },
    /// Payload overlaps queue metadata.
    PayloadOverlapsQueueMetadata {
        /// Descriptor index.
        descriptor_index: u16,
        /// Area.
        area: QueueArea,
    },
    /// Payload overlaps the active indirect table.
    PayloadOverlapsIndirectTable {
        /// Descriptor index.
        descriptor_index: u16,
    },
    /// Scratch capacity insufficient.
    ScratchTooSmall {
        /// Area.
        area: ScratchArea,
        /// Need.
        need: usize,
        /// Have.
        have: usize,
    },
    /// Invalid limits.
    InvalidLimits,
    /// Internal invariant.
    InternalInvariant,
    /// Queue config class.
    Queue(QueueConfigError),
}

/// Work limits for one chain walk.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChainLimits {
    max_descriptors: u32,
    max_total_bytes: u64,
}

impl ChainLimits {
    /// Validated limits.
    pub fn new(
        queue_size: u16,
        max_descriptors: u32,
        max_total_bytes: u64,
    ) -> core::result::Result<Self, ChainError> {
        if max_descriptors == 0 || max_total_bytes == 0 {
            return Err(ChainError::InvalidLimits);
        }
        if max_descriptors > u32::from(queue_size) {
            return Err(ChainError::InvalidLimits);
        }
        if max_total_bytes > SPEC_MAX_TOTAL_BYTES {
            return Err(ChainError::InvalidLimits);
        }
        Ok(Self {
            max_descriptors,
            max_total_bytes,
        })
    }

    /// Full queue defaults.
    pub fn for_queue(queue_size: u16) -> core::result::Result<Self, ChainError> {
        Self::new(queue_size, u32::from(queue_size), SPEC_MAX_TOTAL_BYTES)
    }

    /// Max descriptors.
    #[inline]
    #[must_use]
    pub const fn max_descriptors(self) -> u32 {
        self.max_descriptors
    }

    /// Max total bytes.
    #[inline]
    #[must_use]
    pub const fn max_total_bytes(self) -> u64 {
        self.max_total_bytes
    }
}

/// Buffer direction from the device perspective.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum BufferDirection {
    /// Device-readable.
    DeviceReadable,
    /// Device-writable.
    DeviceWritable,
}

/// Fully validated descriptor (diagnostic / metadata value).
///
/// There is **no public constructor**. Isolation of a copied
/// [`ValidatedDescriptor`] is **not** queue-processing authority; only a live
/// [`crate::virtio::queue::ring::AcquiredChain`] or [`ValidatedDescriptorChain`] conveys
/// authority to process a chain.
///
/// ```compile_fail
/// use virtio_queue::ValidatedDescriptor;
/// let _ = ValidatedDescriptor {
///     address: crate::virtio::core::GuestAddress::new(0),
///     length: 0,
///     direction: virtio_queue::BufferDirection::DeviceReadable,
///     table: virtio_queue::DescriptorTableKind::Direct,
///     index: 0,
/// };
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ValidatedDescriptor {
    address: GuestAddress,
    length: u32,
    direction: BufferDirection,
    table: DescriptorTableKind,
    index: u16,
}

impl ValidatedDescriptor {
    /// Address.
    #[inline]
    #[must_use]
    pub const fn address(self) -> GuestAddress {
        self.address
    }
    /// Length.
    #[inline]
    #[must_use]
    pub const fn length(self) -> u32 {
        self.length
    }
    /// Direction.
    #[inline]
    #[must_use]
    pub const fn direction(self) -> BufferDirection {
        self.direction
    }
    /// Table.
    #[inline]
    #[must_use]
    pub const fn table(self) -> DescriptorTableKind {
        self.table
    }
    /// Index.
    #[inline]
    #[must_use]
    pub const fn index(self) -> u16 {
        self.index
    }
}

/// Empty or occupied descriptor slot.
#[derive(Clone, Copy, Debug, Default)]
pub struct DescriptorSlot {
    value: Option<ValidatedDescriptor>,
}

impl DescriptorSlot {
    /// Empty slot for caller scratch initialization.
    #[must_use]
    pub const fn empty() -> Self {
        Self { value: None }
    }

    /// Whether this slot holds no descriptor.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.value.is_none()
    }

    /// Borrow the value if present (empty after failed parse / lease end).
    ///
    /// Staging slots are not an operational capability. Process buffers through
    /// [`crate::virtio::queue::ring::AcquiredChain`] or a successful [`ValidatedDescriptorChain`].
    #[inline]
    #[must_use]
    pub(crate) const fn value_ref(&self) -> Option<&ValidatedDescriptor> {
        self.value.as_ref()
    }
}

/// Overlap interval / event slot (opaque; use `Default` to zero-fill).
#[derive(Clone, Copy, Debug, Default)]
pub struct IntervalSlot {
    start: u64,
    end: u64,
    out_index: u16,
    writable: bool,
}

/// Caller-provided transactional scratch.
#[derive(Debug)]
pub struct ChainScratch<'a> {
    slots: &'a mut [DescriptorSlot],
    visited_words: &'a mut [u64],
    intervals: &'a mut [IntervalSlot],
    event_buf: &'a mut [IntervalSlot],
    staging_len: usize,
    committed_len: usize,
    interval_len: usize,
    comparison_count: u64,
}

impl<'a> ChainScratch<'a> {
    /// Construct scratch views.
    ///
    /// `event_buf` must have capacity at least `2 * max_descriptors`.
    pub fn new(
        slots: &'a mut [DescriptorSlot],
        visited_words: &'a mut [u64],
        intervals: &'a mut [IntervalSlot],
        event_buf: &'a mut [IntervalSlot],
    ) -> Self {
        Self {
            slots,
            visited_words,
            intervals,
            event_buf,
            staging_len: 0,
            committed_len: 0,
            interval_len: 0,
            comparison_count: 0,
        }
    }

    /// Committed length (always 0 after error).
    #[inline]
    #[must_use]
    pub const fn committed_len(&self) -> usize {
        self.committed_len
    }

    /// Number of ordering comparisons performed by the overlap event sort.
    ///
    /// Semantic: incremented once per key comparison (and once per event visit
    /// in the sweep). Used to demonstrate O(n log n) behaviour in tests. Not a
    /// security-critical value; saturates at `u64::MAX`.
    #[inline]
    #[must_use]
    pub const fn comparison_count(&self) -> u64 {
        self.comparison_count
    }

    fn abort(&mut self) {
        // Clear only slots that were staged; do not depend on max(staging, slots.len()).
        let n = self.staging_len.min(self.slots.len());
        for i in 0..n {
            self.slots[i] = DescriptorSlot::empty();
        }
        let in_n = self.interval_len.min(self.intervals.len());
        for i in 0..in_n {
            self.intervals[i] = IntervalSlot::default();
        }
        let ev_n = self
            .interval_len
            .saturating_mul(2)
            .min(self.event_buf.len());
        for i in 0..ev_n {
            self.event_buf[i] = IntervalSlot::default();
        }
        clear_visited(self.visited_words);
        self.staging_len = 0;
        self.committed_len = 0;
        self.interval_len = 0;
        // comparison_count is retained for diagnostics on the failed attempt.
    }

    /// Fully clear scratch before a new independent parse attempt.
    pub fn reset_for_parse(&mut self) {
        for slot in self.slots.iter_mut() {
            *slot = DescriptorSlot::empty();
        }
        for iv in self.intervals.iter_mut() {
            *iv = IntervalSlot::default();
        }
        for e in self.event_buf.iter_mut() {
            *e = IntervalSlot::default();
        }
        clear_visited(self.visited_words);
        self.staging_len = 0;
        self.committed_len = 0;
        self.interval_len = 0;
        self.comparison_count = 0;
    }

    /// Descriptor slots (crate runtime only).
    pub(crate) fn slots(&self) -> &[DescriptorSlot] {
        self.slots
    }

    /// Mutable descriptor slots (crate runtime only).
    pub(crate) fn slots_mut(&mut self) -> &mut [DescriptorSlot] {
        self.slots
    }

    /// Full committed-chain closeout (VIO-3R3): slots + all markers.
    ///
    /// Used by lease abort / complete / drop so `committed_len() == 0` and a
    /// subsequent parse sees an empty scratch without manual reset.
    pub(crate) fn clear_committed_authority(&mut self) {
        let n = self
            .committed_len
            .max(self.staging_len)
            .min(self.slots.len());
        for i in 0..n {
            self.slots[i] = DescriptorSlot::empty();
        }
        // Also clear any remaining occupied slots up to staging.
        for slot in self.slots.iter_mut() {
            *slot = DescriptorSlot::empty();
        }
        let in_n = self.interval_len.min(self.intervals.len());
        for i in 0..in_n {
            self.intervals[i] = IntervalSlot::default();
        }
        let ev_n = self
            .interval_len
            .saturating_mul(2)
            .min(self.event_buf.len());
        for i in 0..ev_n {
            self.event_buf[i] = IntervalSlot::default();
        }
        clear_visited(self.visited_words);
        self.staging_len = 0;
        self.committed_len = 0;
        self.interval_len = 0;
    }
}

/// Validated descriptor sequence without queue authority (VIO-3R2).
///
/// Created only by the parser. Holds a borrow of committed scratch slots.
/// Not `Copy`/`Clone`. No public constructor. Does not by itself authorize
/// used publication - that requires a live [`crate::virtio::queue::ring::AcquiredChain`].
///
/// ```compile_fail
/// use virtio_queue::ValidatedChainData;
/// let _ = ValidatedChainData {
///     slots: &[],
///     len: 0,
///     readable_count: 0,
///     writable_count: 0,
///     readable_bytes: 0,
///     writable_bytes: 0,
///     total_bytes: 0,
/// };
/// ```
#[derive(Debug)]
pub struct ValidatedChainData<'scratch> {
    slots: &'scratch [DescriptorSlot],
    len: usize,
    readable_count: usize,
    writable_count: usize,
    readable_bytes: u64,
    writable_bytes: u64,
    total_bytes: u64,
}

impl<'scratch> ValidatedChainData<'scratch> {
    pub(crate) fn from_commit(slots: &'scratch [DescriptorSlot], commit: ChainCommit) -> Self {
        Self::from_parts(
            slots,
            commit.len,
            commit.readable_count,
            commit.writable_count,
            commit.readable_bytes,
            commit.writable_bytes,
            commit.total_bytes,
        )
    }

    pub(crate) fn from_parts(
        slots: &'scratch [DescriptorSlot],
        len: usize,
        readable_count: usize,
        writable_count: usize,
        readable_bytes: u64,
        writable_bytes: u64,
        total_bytes: u64,
    ) -> Self {
        Self {
            slots,
            len,
            readable_count,
            writable_count,
            readable_bytes,
            writable_bytes,
            total_bytes,
        }
    }

    /// Descriptor at `index` in original chain order.
    #[inline]
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&'scratch ValidatedDescriptor> {
        if index >= self.len {
            return None;
        }
        self.slots[index].value_ref()
    }

    /// Ordered iterator over validated descriptors.
    #[inline]
    #[must_use]
    pub fn iter(&self) -> ValidatedDescriptorIter<'scratch> {
        ValidatedDescriptorIter::from_slots(&self.slots[..self.len])
    }

    /// Len.
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }
    /// Empty?
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
    /// Readable count.
    #[inline]
    #[must_use]
    pub const fn readable_count(&self) -> usize {
        self.readable_count
    }
    /// Writable count.
    #[inline]
    #[must_use]
    pub const fn writable_count(&self) -> usize {
        self.writable_count
    }
    /// Readable bytes.
    #[inline]
    #[must_use]
    pub const fn readable_bytes(&self) -> u64 {
        self.readable_bytes
    }
    /// Writable bytes.
    #[inline]
    #[must_use]
    pub const fn writable_bytes(&self) -> u64 {
        self.writable_bytes
    }
    /// Total payload bytes (validated; never silently zeroed on overflow).
    #[inline]
    #[must_use]
    pub const fn total_bytes(&self) -> u64 {
        self.total_bytes
    }
}

/// Iterator over validated descriptors in original order.
#[derive(Debug)]
pub struct ValidatedDescriptorIter<'a> {
    slots: &'a [DescriptorSlot],
    len: usize,
    index: usize,
}

impl<'a> ValidatedDescriptorIter<'a> {
    pub(crate) fn from_slots(slots: &'a [DescriptorSlot]) -> Self {
        Self {
            slots,
            len: slots.len(),
            index: 0,
        }
    }
}

impl<'a> Iterator for ValidatedDescriptorIter<'a> {
    type Item = &'a ValidatedDescriptor;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.len {
            return None;
        }
        let d = self.slots[self.index].value_ref()?;
        self.index += 1;
        Some(d)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.len.saturating_sub(self.index);
        (n, Some(n))
    }
}

impl ExactSizeIterator for ValidatedDescriptorIter<'_> {}

/// Fully validated chain with queue borrow (standalone parse authority).
///
/// Only constructible by [`ActiveSplitQueue::parse_descriptor_chain`]. Descriptor
/// storage lives in private scratch slots; there is no public partially-written array.
///
/// ```compile_fail
/// use virtio_queue::ValidatedDescriptorChain;
/// // Fields are private; struct expression is rejected.
/// let _ = ValidatedDescriptorChain { _queue: &panic!(), data: panic!() };
/// ```
#[derive(Debug)]
pub struct ValidatedDescriptorChain<'queue, 'scratch> {
    _queue: &'queue ActiveSplitQueue,
    data: ValidatedChainData<'scratch>,
}

impl<'queue, 'scratch> ValidatedDescriptorChain<'queue, 'scratch> {
    /// Borrow the validated chain data (no publication authority).
    #[inline]
    #[must_use]
    pub fn data(&self) -> &ValidatedChainData<'scratch> {
        &self.data
    }

    /// Descriptor at `index` in original chain order.
    #[inline]
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&'scratch ValidatedDescriptor> {
        self.data.get(index)
    }

    /// Ordered iterator.
    #[inline]
    #[must_use]
    pub fn iter(&self) -> ValidatedDescriptorIter<'scratch> {
        self.data.iter()
    }

    /// Len.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.data.len()
    }
    /// Empty?
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
    /// Readable count.
    #[inline]
    #[must_use]
    pub fn readable_count(&self) -> usize {
        self.data.readable_count()
    }
    /// Writable count.
    #[inline]
    #[must_use]
    pub fn writable_count(&self) -> usize {
        self.data.writable_count()
    }
    /// Readable bytes.
    #[inline]
    #[must_use]
    pub fn readable_bytes(&self) -> u64 {
        self.data.readable_bytes()
    }
    /// Writable bytes.
    #[inline]
    #[must_use]
    pub fn writable_bytes(&self) -> u64 {
        self.data.writable_bytes()
    }
    /// Total payload bytes (validated; never silently zeroed on overflow).
    #[inline]
    #[must_use]
    pub fn total_bytes(&self) -> u64 {
        self.data.total_bytes()
    }
}

/// Words needed for visited bitmap of `n` entries.
#[inline]
#[must_use]
pub const fn visited_words_for(n: u32) -> usize {
    (n as usize + 63) / 64
}

fn clear_visited(words: &mut [u64]) {
    for w in words.iter_mut() {
        *w = 0;
    }
}

fn visited_test_set(words: &mut [u64], index: u32) -> bool {
    let i = index as usize;
    let word = i / 64;
    let bit = i % 64;
    if word >= words.len() {
        return true;
    }
    let mask = 1u64 << bit;
    let was = words[word] & mask != 0;
    words[word] |= mask;
    was
}

fn heapsort_events(a: &mut [IntervalSlot], comps: &mut u64) {
    let n = a.len();
    if n < 2 {
        return;
    }
    for i in (0..n / 2).rev() {
        sift_down(a, i, n, comps);
    }
    for end in (1..n).rev() {
        a.swap(0, end);
        sift_down(a, 0, end, comps);
    }
}

fn event_key(x: &IntervalSlot) -> (u64, u64, u16) {
    // start, close(0)/open(1) stored in end field, out_index
    (x.start, x.end, x.out_index)
}

fn event_less(x: &IntervalSlot, y: &IntervalSlot, comps: &mut u64) -> bool {
    *comps = match comps.checked_add(1) {
        Some(v) => v,
        None => u64::MAX,
    };
    event_key(x) < event_key(y)
}

fn sift_down(a: &mut [IntervalSlot], mut root: usize, end: usize, comps: &mut u64) {
    loop {
        let left = 2 * root + 1;
        if left >= end {
            break;
        }
        let mut swap = root;
        if event_less(&a[swap], &a[left], comps) {
            swap = left;
        }
        let right = left + 1;
        if right < end && event_less(&a[swap], &a[right], comps) {
            swap = right;
        }
        if swap == root {
            break;
        }
        a.swap(root, swap);
        root = swap;
    }
}

/// Find another interval that covers `point` (half-open) distinct from `exclude`.
fn find_covering_other(
    intervals: &[IntervalSlot],
    point: u64,
    exclude: u16,
    want_w: bool,
    want_r: bool,
) -> Option<u16> {
    for iv in intervals {
        if iv.out_index == exclude {
            continue;
        }
        if point >= iv.start && point < iv.end {
            if want_w && iv.writable {
                return Some(iv.out_index);
            }
            if want_r && !iv.writable {
                return Some(iv.out_index);
            }
        }
    }
    None
}

fn overlap_pair(
    a: u16,
    b: u16,
    intervals: &[IntervalSlot],
    point: u64,
    want_w: bool,
    want_r: bool,
) -> (u16, u16) {
    if a != b {
        return (a, b);
    }
    if let Some(o) = find_covering_other(intervals, point, b, want_w, want_r) {
        return (o, b);
    }
    for iv in intervals {
        if iv.out_index != b {
            return (iv.out_index, b);
        }
    }
    (a, b)
}

fn detect_write_overlaps(
    intervals: &[IntervalSlot],
    event_buf: &mut [IntervalSlot],
    comps: &mut u64,
) -> core::result::Result<(), ChainError> {
    let n = intervals.len();
    if n == 0 {
        return Ok(());
    }
    let need = n.checked_mul(2).ok_or(ChainError::InternalInvariant)?;
    if event_buf.len() < need {
        return Err(ChainError::ScratchTooSmall {
            area: ScratchArea::SortScratch,
            need,
            have: event_buf.len(),
        });
    }
    for i in 0..n {
        let iv = intervals[i];
        event_buf[2 * i] = IntervalSlot {
            start: iv.start,
            end: 1, // open
            out_index: iv.out_index,
            writable: iv.writable,
        };
        event_buf[2 * i + 1] = IntervalSlot {
            start: iv.end,
            end: 0, // close
            out_index: iv.out_index,
            writable: iv.writable,
        };
    }
    heapsort_events(&mut event_buf[..need], comps);

    let mut active_r: u32 = 0;
    let mut active_w: u32 = 0;
    let mut rep_r: Option<u16> = None;
    let mut rep_w: Option<u16> = None;
    for e in event_buf.iter().take(need) {
        *comps = match comps.checked_add(1) {
            Some(v) => v,
            None => u64::MAX,
        };
        if e.end == 0 {
            // close
            if e.writable {
                active_w = active_w.saturating_sub(1);
                if active_w == 0 {
                    rep_w = None;
                } else if rep_w == Some(e.out_index) {
                    rep_w = None;
                    for iv in intervals {
                        if iv.writable
                            && iv.out_index != e.out_index
                            && iv.start < e.start
                            && iv.end > e.start
                        {
                            rep_w = Some(iv.out_index);
                            break;
                        }
                    }
                }
            } else {
                active_r = active_r.saturating_sub(1);
                if active_r == 0 {
                    rep_r = None;
                } else if rep_r == Some(e.out_index) {
                    rep_r = None;
                    for iv in intervals {
                        if !iv.writable
                            && iv.out_index != e.out_index
                            && iv.start < e.start
                            && iv.end > e.start
                        {
                            rep_r = Some(iv.out_index);
                            break;
                        }
                    }
                }
            }
        } else if e.writable {
            if active_r > 0 || active_w > 0 {
                let other = if active_w > 0 {
                    rep_w.unwrap_or(e.out_index)
                } else {
                    rep_r.unwrap_or(e.out_index)
                };
                let (a, b) = overlap_pair(
                    other,
                    e.out_index,
                    intervals,
                    e.start,
                    active_w > 0,
                    active_r > 0,
                );
                return Err(ChainError::DangerousOverlap { a, b });
            }
            active_w = match active_w.checked_add(1) {
                Some(v) => v,
                None => return Err(ChainError::InternalInvariant),
            };
            rep_w = Some(e.out_index);
        } else {
            if active_w > 0 {
                let other = rep_w.unwrap_or(e.out_index);
                let (a, b) = overlap_pair(other, e.out_index, intervals, e.start, true, false);
                return Err(ChainError::DangerousOverlap { a, b });
            }
            active_r = match active_r.checked_add(1) {
                Some(v) => v,
                None => return Err(ChainError::InternalInvariant),
            };
            rep_r = Some(e.out_index);
        }
    }
    Ok(())
}

fn ranges_overlap(a: GuestMemoryRange, b: GuestMemoryRange) -> bool {
    matches!(a.overlaps(b), Ok(true))
}

fn check_metadata(
    addr: GuestAddress,
    length: u32,
    index: u16,
    layout: &SplitQueueLayout,
) -> core::result::Result<(), ChainError> {
    if length == 0 {
        return Ok(());
    }
    let range = GuestMemoryRange::new(addr, u64::from(length)).map_err(|_| {
        ChainError::PayloadOverflow {
            table: DescriptorTableKind::Direct,
            index,
        }
    })?;
    if ranges_overlap(range, layout.desc()) {
        return Err(ChainError::PayloadOverlapsQueueMetadata {
            descriptor_index: index,
            area: QueueArea::Descriptor,
        });
    }
    if ranges_overlap(range, layout.avail()) {
        return Err(ChainError::PayloadOverlapsQueueMetadata {
            descriptor_index: index,
            area: QueueArea::Available,
        });
    }
    if ranges_overlap(range, layout.used()) {
        return Err(ChainError::PayloadOverlapsQueueMetadata {
            descriptor_index: index,
            area: QueueArea::Used,
        });
    }
    Ok(())
}

fn check_indirect_payload(
    addr: GuestAddress,
    length: u32,
    index: u16,
    table_base: GuestAddress,
    table_len: u64,
) -> core::result::Result<(), ChainError> {
    if length == 0 {
        return Ok(());
    }
    let payload = GuestMemoryRange::new(addr, u64::from(length)).map_err(|_| {
        ChainError::PayloadOverflow {
            table: DescriptorTableKind::Indirect,
            index,
        }
    })?;
    let table = GuestMemoryRange::new(table_base, table_len)
        .map_err(|_| ChainError::IndirectRangeOverflow { index })?;
    if ranges_overlap(payload, table) {
        return Err(ChainError::PayloadOverlapsIndirectTable {
            descriptor_index: index,
        });
    }
    Ok(())
}

fn desc_entry_addr(
    table_base: GuestAddress,
    index: u32,
    table_entries: u32,
    table: DescriptorTableKind,
) -> core::result::Result<GuestAddress, ChainError> {
    if index >= table_entries {
        return Err(ChainError::NextOutOfBounds {
            table,
            index: (index.min(u32::from(u16::MAX))) as u16,
            table_size: table_entries,
        });
    }
    let off = (index as u64)
        .checked_mul(DESC_SIZE)
        .ok_or(ChainError::OffsetOverflow {
            table,
            index: index as u16,
        })?;
    table_base
        .checked_add(off)
        .map_err(|_| ChainError::OffsetOverflow {
            table,
            index: index as u16,
        })
}

fn read_desc<M: GuestMemory>(
    memory: &M,
    table_base: GuestAddress,
    index: u32,
    table_entries: u32,
    table: DescriptorTableKind,
) -> core::result::Result<RawDescriptor, ChainError> {
    let addr = desc_entry_addr(table_base, index, table_entries, table)?;
    let end_off =
        ((index as u64) + 1)
            .checked_mul(DESC_SIZE)
            .ok_or(ChainError::OffsetOverflow {
                table,
                index: index as u16,
            })?;
    let table_bytes =
        (table_entries as u64)
            .checked_mul(DESC_SIZE)
            .ok_or(ChainError::OffsetOverflow {
                table,
                index: index as u16,
            })?;
    if end_off > table_bytes {
        return Err(ChainError::EntryOutOfTable {
            table,
            index: index as u16,
        });
    }
    let mut buf = [0u8; 16];
    memory
        .read_bytes(addr, &mut buf)
        .map_err(|source| ChainError::DescriptorRead {
            table,
            index: index as u16,
            source,
        })?;
    RawDescriptor::decode(&buf).map_err(|_| ChainError::InvalidFlags {
        table,
        index: index as u16,
        flags: u16::from_le_bytes([buf[12], buf[13]]),
    })
}

struct ParseState {
    layout: SplitQueueLayout,
    work: u32,
    max_work: u32,
    total_bytes: u64,
    max_bytes: u64,
    seen_write: bool,
    readable_count: usize,
    writable_count: usize,
    readable_bytes: u64,
    writable_bytes: u64,
    staging: usize,
    interval_len: usize,
    indirect: Option<(GuestAddress, u64)>,
}

impl ParseState {
    fn push_payload<M: GuestMemory>(
        &mut self,
        memory: &M,
        table: DescriptorTableKind,
        index: u16,
        addr: GuestAddress,
        length: u32,
        writable: bool,
        scratch: &mut ChainScratch<'_>,
    ) -> core::result::Result<(), ChainError> {
        self.work = self.work.checked_add(1).ok_or(ChainError::WorkLimit {
            limit: self.max_work,
        })?;
        if self.work > self.max_work {
            return Err(ChainError::WorkLimit {
                limit: self.max_work,
            });
        }
        if writable {
            self.seen_write = true;
        } else if self.seen_write {
            return Err(ChainError::WriteBeforeRead { index });
        }

        let len_u64 = u64::from(length);
        self.total_bytes = self
            .total_bytes
            .checked_add(len_u64)
            .ok_or(ChainError::ByteLimit {
                limit: self.max_bytes,
            })?;
        if self.total_bytes > self.max_bytes {
            return Err(ChainError::ByteLimit {
                limit: self.max_bytes,
            });
        }

        if length > 0 {
            check_metadata(addr, length, index, &self.layout)?;
            if let Some((tb, tl)) = self.indirect {
                check_indirect_payload(addr, length, index, tb, tl)?;
            }
            let range = GuestMemoryRange::new(addr, len_u64)
                .map_err(|_| ChainError::PayloadOverflow { table, index })?;
            let access = if writable {
                MemoryAccess::Write
            } else {
                MemoryAccess::Read
            };
            memory
                .validate_range(range.start(), range.length(), access)
                .map_err(|source| ChainError::PayloadMemory {
                    table,
                    index,
                    source,
                })?;

            let start = addr.raw();
            let end = start
                .checked_add(len_u64)
                .ok_or(ChainError::PayloadOverflow { table, index })?;
            if self.interval_len >= scratch.intervals.len() {
                return Err(ChainError::ScratchTooSmall {
                    area: ScratchArea::Intervals,
                    need: self.interval_len + 1,
                    have: scratch.intervals.len(),
                });
            }
            scratch.intervals[self.interval_len] = IntervalSlot {
                start,
                end,
                out_index: self.staging as u16,
                writable,
            };
            self.interval_len += 1;
        }

        if self.staging >= scratch.slots.len() {
            return Err(ChainError::ScratchTooSmall {
                area: ScratchArea::Descriptors,
                need: self.staging + 1,
                have: scratch.slots.len(),
            });
        }
        let direction = if writable {
            BufferDirection::DeviceWritable
        } else {
            BufferDirection::DeviceReadable
        };
        let vd = ValidatedDescriptor {
            address: addr,
            length,
            direction,
            table,
            index,
        };
        scratch.slots[self.staging] = DescriptorSlot { value: Some(vd) };
        self.staging += 1;
        scratch.staging_len = self.staging;
        if writable {
            self.writable_count = self
                .writable_count
                .checked_add(1)
                .ok_or(ChainError::InternalInvariant)?;
            self.writable_bytes =
                self.writable_bytes
                    .checked_add(len_u64)
                    .ok_or(ChainError::ByteLimit {
                        limit: self.max_bytes,
                    })?;
        } else {
            self.readable_count = self
                .readable_count
                .checked_add(1)
                .ok_or(ChainError::InternalInvariant)?;
            self.readable_bytes =
                self.readable_bytes
                    .checked_add(len_u64)
                    .ok_or(ChainError::ByteLimit {
                        limit: self.max_bytes,
                    })?;
        }
        Ok(())
    }
}

/// Counts captured at successful parse commit (no borrows).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChainCommit {
    pub(crate) len: usize,
    pub(crate) readable_count: usize,
    pub(crate) writable_count: usize,
    pub(crate) readable_bytes: u64,
    pub(crate) writable_bytes: u64,
    pub(crate) total_bytes: u64,
}

impl ActiveSplitQueue {
    /// Parse and fully validate a descriptor chain.
    ///
    /// All temporary storage is in `scratch`. On `Err`, committed length is zero
    /// and every staged slot is cleared - no partial descriptor array is exposed.
    pub fn parse_descriptor_chain<'q, 's, M: GuestMemory>(
        &'q self,
        head_index: u16,
        features: NegotiatedFeatures<'_>,
        memory: &M,
        limits: ChainLimits,
        scratch: &'s mut ChainScratch<'_>,
    ) -> core::result::Result<ValidatedDescriptorChain<'q, 's>, ChainError> {
        match self.parse_into_scratch(head_index, features, memory, limits, scratch) {
            Ok(commit) => Ok(ValidatedDescriptorChain {
                _queue: self,
                data: ValidatedChainData::from_commit(&scratch.slots[..commit.len], commit),
            }),
            Err(e) => Err(e),
        }
    }

    /// Parse into scratch for runtime acquisition (VIO-3R2 / VIO-4R1).
    ///
    /// On success, committed slots `0..commit.len` hold validated descriptors and
    /// `scratch.committed_len` is set. On error, scratch is aborted (empty).
    pub(crate) fn parse_into_scratch<M: GuestMemory>(
        &self,
        head_index: u16,
        features: NegotiatedFeatures<'_>,
        memory: &M,
        limits: ChainLimits,
        scratch: &mut ChainScratch<'_>,
    ) -> core::result::Result<ChainCommit, ChainError> {
        let actual = memory.domain_id();
        let expected = self.memory_domain();
        if actual != expected {
            return Err(ChainError::MemoryDomainMismatch {
                expected: expected.get(),
                actual: actual.get(),
            });
        }
        scratch.staging_len = 0;
        scratch.committed_len = 0;
        scratch.interval_len = 0;
        scratch.comparison_count = 0;
        for slot in scratch.slots.iter_mut() {
            *slot = DescriptorSlot::empty();
        }
        clear_visited(scratch.visited_words);

        match self.parse_inner(head_index, features, memory, limits, scratch) {
            Ok(commit) => Ok(commit),
            Err(e) => {
                scratch.abort();
                Err(e)
            }
        }
    }

    fn parse_inner<M: GuestMemory>(
        &self,
        head_index: u16,
        features: NegotiatedFeatures<'_>,
        memory: &M,
        limits: ChainLimits,
        scratch: &mut ChainScratch<'_>,
    ) -> core::result::Result<ChainCommit, ChainError> {
        let qsz = self.size().get();
        let qsz_u32 = u32::from(qsz);
        let need = limits.max_descriptors as usize;

        if scratch.slots.len() < need {
            return Err(ChainError::ScratchTooSmall {
                area: ScratchArea::Descriptors,
                need,
                have: scratch.slots.len(),
            });
        }
        if scratch.intervals.len() < need {
            return Err(ChainError::ScratchTooSmall {
                area: ScratchArea::Intervals,
                need,
                have: scratch.intervals.len(),
            });
        }
        if scratch.event_buf.len() < need.saturating_mul(2) {
            return Err(ChainError::ScratchTooSmall {
                area: ScratchArea::SortScratch,
                need: need.saturating_mul(2),
                have: scratch.event_buf.len(),
            });
        }
        if scratch.visited_words.len() < visited_words_for(qsz_u32) {
            return Err(ChainError::ScratchTooSmall {
                area: ScratchArea::DirectVisited,
                need: visited_words_for(qsz_u32),
                have: scratch.visited_words.len(),
            });
        }
        if head_index >= qsz {
            return Err(ChainError::HeadOutOfBounds {
                index: head_index,
                queue_size: qsz,
            });
        }

        let layout = self.layout();
        let mut st = ParseState {
            layout,
            work: 0,
            max_work: limits.max_descriptors,
            total_bytes: 0,
            max_bytes: limits.max_total_bytes,
            seen_write: false,
            readable_count: 0,
            writable_count: 0,
            readable_bytes: 0,
            writable_bytes: 0,
            staging: 0,
            interval_len: 0,
            indirect: None,
        };

        let desc_base = st.layout.desc().start();
        let mut idx = u32::from(head_index);
        loop {
            if visited_test_set(scratch.visited_words, idx) {
                return Err(ChainError::DirectCycle { index: idx as u16 });
            }
            let raw = read_desc(memory, desc_base, idx, qsz_u32, DescriptorTableKind::Direct)?;

            if raw.flags().is_indirect() {
                if raw.flags().has_next() {
                    return Err(ChainError::IndirectWithNext { index: idx as u16 });
                }
                features
                    .require(VIRTIO_F_INDIRECT_DESC)
                    .map_err(|_| ChainError::IndirectNotNegotiated)?;
                // Outer counts as work.
                st.work = st
                    .work
                    .checked_add(1)
                    .ok_or(ChainError::WorkLimit { limit: st.max_work })?;
                if st.work > st.max_work {
                    return Err(ChainError::WorkLimit { limit: st.max_work });
                }
                walk_indirect(
                    memory,
                    idx as u16,
                    raw.address(),
                    raw.length(),
                    features,
                    &mut st,
                    scratch,
                )?;
                break;
            }

            st.push_payload(
                memory,
                DescriptorTableKind::Direct,
                idx as u16,
                raw.address(),
                raw.length(),
                raw.flags().is_write(),
                scratch,
            )?;

            if raw.flags().has_next() {
                let next = u32::from(raw.next());
                if next >= qsz_u32 {
                    return Err(ChainError::NextOutOfBounds {
                        table: DescriptorTableKind::Direct,
                        index: raw.next(),
                        table_size: qsz_u32,
                    });
                }
                idx = next;
            } else {
                break;
            }
        }

        detect_write_overlaps(
            &scratch.intervals[..st.interval_len],
            scratch.event_buf,
            &mut scratch.comparison_count,
        )?;

        scratch.staging_len = st.staging;
        scratch.interval_len = st.interval_len;
        scratch.committed_len = st.staging;
        for i in st.staging..scratch.slots.len() {
            scratch.slots[i] = DescriptorSlot::empty();
        }

        Ok(ChainCommit {
            len: st.staging,
            readable_count: st.readable_count,
            writable_count: st.writable_count,
            readable_bytes: st.readable_bytes,
            writable_bytes: st.writable_bytes,
            total_bytes: st.total_bytes,
        })
    }
}

fn walk_indirect<M: GuestMemory>(
    memory: &M,
    outer_index: u16,
    table_addr: GuestAddress,
    table_len: u32,
    _features: NegotiatedFeatures<'_>,
    st: &mut ParseState,
    scratch: &mut ChainScratch<'_>,
) -> core::result::Result<(), ChainError> {
    if table_len == 0 {
        return Err(ChainError::IndirectLengthZero { index: outer_index });
    }
    if table_len % (DESC_SIZE as u32) != 0 {
        return Err(ChainError::IndirectLengthNotMultiple {
            index: outer_index,
            length: table_len,
        });
    }
    if table_addr.require_aligned_to(DESC_SIZE).is_err() {
        return Err(ChainError::IndirectAddressMisaligned { index: outer_index });
    }
    let entries_u64 = u64::from(table_len) / DESC_SIZE;
    if entries_u64 > u64::from(MAX_INDIRECT_ENTRIES) {
        return Err(ChainError::IndirectEntryCountTooLarge {
            index: outer_index,
            count: entries_u64.min(u64::from(u32::MAX)) as u32,
        });
    }
    let entries = entries_u64 as u32;
    // Range overflow
    table_addr
        .checked_add(u64::from(table_len))
        .map_err(|_| ChainError::IndirectRangeOverflow { index: outer_index })?;

    memory
        .validate_range(table_addr, u64::from(table_len), MemoryAccess::Read)
        .map_err(|source| ChainError::IndirectTableMemoryRejected {
            index: outer_index,
            source,
        })?;

    // The table range must not overlap queue metadata either — the same
    // check the packed walker runs on its table (F-VIRT-1-4).
    check_metadata(table_addr, table_len, outer_index, &st.layout)?;

    if visited_words_for(entries) > scratch.visited_words.len() {
        return Err(ChainError::ScratchTooSmall {
            area: ScratchArea::IndirectVisited,
            need: visited_words_for(entries),
            have: scratch.visited_words.len(),
        });
    }

    st.indirect = Some((table_addr, u64::from(table_len)));
    clear_visited(scratch.visited_words);

    let mut idx: u32 = 0;
    loop {
        if visited_test_set(scratch.visited_words, idx) {
            return Err(ChainError::IndirectCycle { index: idx as u16 });
        }
        let raw = read_desc(
            memory,
            table_addr,
            idx,
            entries,
            DescriptorTableKind::Indirect,
        )?;
        if raw.flags().is_indirect() {
            return Err(ChainError::NestedIndirect { index: idx as u16 });
        }
        st.push_payload(
            memory,
            DescriptorTableKind::Indirect,
            idx as u16,
            raw.address(),
            raw.length(),
            raw.flags().is_write(),
            scratch,
        )?;
        if raw.flags().has_next() {
            let next = u32::from(raw.next());
            if next >= entries {
                return Err(ChainError::NextOutOfBounds {
                    table: DescriptorTableKind::Indirect,
                    index: raw.next(),
                    table_size: entries,
                });
            }
            idx = next;
        } else {
            break;
        }
    }
    Ok(())
}
