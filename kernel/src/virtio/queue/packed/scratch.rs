//! Bounded transactional scratch for packed chain acquisition (VIO-7A).
//!
//! Mirrors the split [`crate::virtio::queue::chain::ChainScratch`] contract: the caller supplies
//! fixed-capacity slot/interval/event buffers, parsing stages into them, and every
//! cleanup path (abort on failure, lease drop, explicit reset) drives
//! `committed_len` back to `0` so no partial authority survives.
//!
//! Packed chains do **not** need a visited bitmap: direct chains advance physically
//! (cycle == exceeding the queue size) and packed indirect tables have no `NEXT`
//! (every entry is owned). Scratch therefore holds descriptor slots plus the
//! interval/event buffers used for writable-overlap detection.

use crate::virtio::core::GuestAddress;

/// Where a packed descriptor lives, for diagnostics.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum PackedDescriptorTableKind {
    /// Main packed descriptor ring.
    Direct,
    /// Indirect table referenced by an outer descriptor.
    Indirect,
}

/// Buffer direction from the device perspective (packed).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum PackedBufferDirection {
    /// Device-readable buffer.
    DeviceReadable,
    /// Device-writable buffer.
    DeviceWritable,
}

/// A fully validated packed descriptor (diagnostic / metadata value).
///
/// There is **no public constructor**. A copied [`PackedValidatedDescriptor`] is
/// not queue-processing authority; only a live [`super::chain::PackedChainLease`]
/// conveys authority to act on a chain. The stored GPA is crate-private
/// (VIO-7A-R1): no public [`GuestAddress`] escapes through this type.
///
/// VIO-7A-R2: [`Debug`] redacts the raw GPA; only length/direction/table/index are shown.
///
/// ```compile_fail
/// use virtio_queue::packed::PackedValidatedDescriptor;
/// // No public constructor exists.
/// let _ = PackedValidatedDescriptor::default();
/// ```
///
/// ```compile_fail
/// use virtio_queue::packed::PackedValidatedDescriptor;
/// // Copying the descriptor does not confer GPA authority: address() is crate-private.
/// fn leak(d: &PackedValidatedDescriptor) -> crate::virtio::core::GuestAddress {
///     let copied = *d;
///     copied.address()
/// }
/// ```
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct PackedValidatedDescriptor {
    address: GuestAddress,
    length: u32,
    direction: PackedBufferDirection,
    table: PackedDescriptorTableKind,
    /// Ring index (direct) or table entry index (indirect).
    index: u16,
    /// Descriptor id (significant only on the last direct descriptor).
    id: u16,
}

impl core::fmt::Debug for PackedValidatedDescriptor {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PackedValidatedDescriptor")
            .field("length", &self.length)
            .field("direction", &self.direction)
            .field("table", &self.table)
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}

impl PackedValidatedDescriptor {
    /// Crate-internal constructor (only the parser builds these).
    #[inline]
    #[must_use]
    pub(crate) const fn new(
        address: GuestAddress,
        length: u32,
        direction: PackedBufferDirection,
        table: PackedDescriptorTableKind,
        index: u16,
        id: u16,
    ) -> Self {
        Self {
            address,
            length,
            direction,
            table,
            index,
            id,
        }
    }

    /// Buffer GPA. **Crate-private** (VIO-7A-R1): used only by the direction-safe
    /// proxies to perform the actual I/O; no raw GPA escapes to backends.
    #[inline]
    #[must_use]
    pub(crate) const fn address(self) -> GuestAddress {
        self.address
    }

    /// Buffer length in bytes.
    #[inline]
    #[must_use]
    pub const fn length(self) -> u32 {
        self.length
    }

    /// Direction.
    #[inline]
    #[must_use]
    pub const fn direction(self) -> PackedBufferDirection {
        self.direction
    }

    /// Table kind.
    #[inline]
    #[must_use]
    pub const fn table(self) -> PackedDescriptorTableKind {
        self.table
    }

    /// Ring/table index.
    #[inline]
    #[must_use]
    pub const fn index(self) -> u16 {
        self.index
    }

    /// Descriptor id.
    #[inline]
    #[must_use]
    pub const fn id(self) -> u16 {
        self.id
    }
}

/// Empty or occupied packed descriptor slot.
#[derive(Clone, Copy, Default)]
pub struct PackedDescriptorSlot {
    value: Option<PackedValidatedDescriptor>,
}

impl core::fmt::Debug for PackedDescriptorSlot {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if self.value.is_some() {
            f.debug_tuple("PackedDescriptorSlot")
                .field(&"<occupied>")
                .finish()
        } else {
            f.debug_tuple("PackedDescriptorSlot")
                .field(&"<empty>")
                .finish()
        }
    }
}

impl PackedDescriptorSlot {
    /// An empty slot.
    #[must_use]
    pub const fn empty() -> Self {
        Self { value: None }
    }

    /// Whether the slot is empty.
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.value.is_none()
    }

    /// Borrow the value if present (crate-internal; staging slots are not a capability).
    #[inline]
    #[must_use]
    pub(crate) const fn value_ref(&self) -> Option<&PackedValidatedDescriptor> {
        self.value.as_ref()
    }

    /// Store a value (crate-internal).
    #[inline]
    pub(crate) fn set(&mut self, value: PackedValidatedDescriptor) {
        self.value = Some(value);
    }
}

/// Overlap interval / event slot (opaque; use `Default` to zero-fill).
#[derive(Clone, Copy, Default)]
pub struct PackedIntervalSlot {
    pub(crate) start: u64,
    pub(crate) end: u64,
    pub(crate) out_index: u16,
    pub(crate) writable: bool,
}

impl core::fmt::Debug for PackedIntervalSlot {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PackedIntervalSlot")
            .field("out_index", &self.out_index)
            .field("writable", &self.writable)
            .finish_non_exhaustive()
    }
}

/// Which packed scratch area is undersized.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum PackedScratchArea {
    /// Descriptor output slots.
    Descriptors,
    /// Overlap interval slots.
    Intervals,
    /// Overlap-sort event scratch (needs `2 * n`).
    SortScratch,
}

/// Caller-provided transactional scratch for packed chain acquisition.
///
/// Not `Clone`, not `Copy`.
#[derive(Debug)]
pub struct PackedChainScratch<'a> {
    slots: &'a mut [PackedDescriptorSlot],
    intervals: &'a mut [PackedIntervalSlot],
    event_buf: &'a mut [PackedIntervalSlot],
    committed_len: usize,
    comparison_count: u64,
}

impl<'a> PackedChainScratch<'a> {
    /// Construct scratch views.
    ///
    /// `event_buf` must have capacity at least `2 * max_descriptors` for the
    /// overlap sort.
    pub fn new(
        slots: &'a mut [PackedDescriptorSlot],
        intervals: &'a mut [PackedIntervalSlot],
        event_buf: &'a mut [PackedIntervalSlot],
    ) -> Self {
        Self {
            slots,
            intervals,
            event_buf,
            committed_len: 0,
            comparison_count: 0,
        }
    }

    /// Committed length (always `0` after an error or lease cleanup).
    #[inline]
    #[must_use]
    pub const fn committed_len(&self) -> usize {
        self.committed_len
    }

    /// Number of ordering comparisons performed by the overlap sort (diagnostic).
    #[inline]
    #[must_use]
    pub const fn comparison_count(&self) -> u64 {
        self.comparison_count
    }

    /// Fully clear scratch before a new independent parse attempt.
    pub fn reset_for_parse(&mut self) {
        for slot in self.slots.iter_mut() {
            *slot = PackedDescriptorSlot::empty();
        }
        for iv in self.intervals.iter_mut() {
            *iv = PackedIntervalSlot::default();
        }
        for ev in self.event_buf.iter_mut() {
            *ev = PackedIntervalSlot::default();
        }
        self.committed_len = 0;
        self.comparison_count = 0;
    }

    // ---- crate-internal ----

    #[inline]
    pub(crate) fn slots(&self) -> &[PackedDescriptorSlot] {
        self.slots
    }

    #[inline]
    pub(crate) fn slots_mut(&mut self) -> &mut [PackedDescriptorSlot] {
        self.slots
    }

    #[inline]
    pub(crate) fn intervals(&self) -> &[PackedIntervalSlot] {
        self.intervals
    }

    #[inline]
    pub(crate) fn event_buf(&self) -> &[PackedIntervalSlot] {
        self.event_buf
    }

    #[inline]
    pub(crate) fn intervals_mut(&mut self) -> &mut [PackedIntervalSlot] {
        self.intervals
    }

    #[inline]
    pub(crate) fn event_buf_mut(&mut self) -> &mut [PackedIntervalSlot] {
        self.event_buf
    }

    #[inline]
    pub(crate) fn set_committed_len(&mut self, n: usize) {
        self.committed_len = n;
    }

    #[inline]
    pub(crate) fn bump_comparisons(&mut self, by: u64) {
        self.comparison_count = self.comparison_count.saturating_add(by);
    }

    /// Abort a failed parse: clear staged data, drive `committed_len` to `0`.
    pub(crate) fn abort(&mut self) {
        self.clear_committed_authority();
    }

    /// Integral cleanup: clear every slot/interval/event and drive `committed_len`
    /// back to `0` so no partial authority survives a drop or a failed parse.
    pub(crate) fn clear_committed_authority(&mut self) {
        for slot in self.slots.iter_mut() {
            *slot = PackedDescriptorSlot::empty();
        }
        for iv in self.intervals.iter_mut() {
            *iv = PackedIntervalSlot::default();
        }
        for ev in self.event_buf.iter_mut() {
            *ev = PackedIntervalSlot::default();
        }
        self.committed_len = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_drives_committed_len_to_zero() {
        let mut slots = [PackedDescriptorSlot::empty(); 4];
        let mut intervals = [PackedIntervalSlot::default(); 4];
        let mut events = [PackedIntervalSlot::default(); 8];
        let mut s = PackedChainScratch::new(&mut slots, &mut intervals, &mut events);
        s.set_committed_len(3);
        assert_eq!(s.committed_len(), 3);
        s.abort();
        assert_eq!(s.committed_len(), 0);
        assert!(s.slots().iter().all(|x| x.is_empty()));
    }

    #[test]
    fn reset_clears_everything() {
        let mut slots = [PackedDescriptorSlot::empty(); 2];
        let mut intervals = [PackedIntervalSlot::default(); 2];
        let mut events = [PackedIntervalSlot::default(); 4];
        let mut s = PackedChainScratch::new(&mut slots, &mut intervals, &mut events);
        s.set_committed_len(1);
        s.bump_comparisons(5);
        s.reset_for_parse();
        assert_eq!(s.committed_len(), 0);
        assert_eq!(s.comparison_count(), 0);
    }
}
