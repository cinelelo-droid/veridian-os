//! Split-virtqueue engine over [`GuestMem`] (P31-R4 — split only;
//! `VIRTIO_F_RING_PACKED` is never offered, `VIRTIO_F_INDIRECT_DESC` and
//! `VIRTIO_F_EVENT_IDX` are).
//!
//! Wire layout (virtio spec §2.7):
//!
//! - descriptor table — `qsize` × 16 B `{addr, len, flags, next}` at
//!   `desc`, 16 B-aligned;
//! - available ring — `flags(2) idx(2) ring(qsize×2) used_event(2)` at
//!   `avail`, 2 B-aligned;
//! - used ring — `flags(2) idx(2) ring(qsize×8) avail_event(2)` at
//!   `used`, 4 B-aligned.
//!
//! Every byte of driver-writable state is validated before use: bounds
//! against guest RAM, chain length ≤ queue size, no cycles, `NEXT`/`next`
//! consistency, indirect tables one level deep. Violations surface as a
//! named [`VirtqError`]; the caller drives the device to `NEEDS_RESET`
//! (status bit 6). Nothing here panics or silently drops.

#![forbid(unsafe_code)]

// `super::` path — this module is mounted under `vmm_smoke::virtio`
// and under `crate::vmm_virtio` in the host pin suite.
use super::guestmem::{GuestMem, MemError};

/// Descriptor table entry size in bytes.
pub const DESC_ENTRY_BYTES: u64 = 16;
/// Descriptor-table alignment (spec §2.7.5).
pub const DESC_ALIGN: u64 = 16;
/// Available-ring alignment.
pub const AVAIL_ALIGN: u64 = 2;
/// Used-ring alignment.
pub const USED_ALIGN: u64 = 4;
/// Indirect-table alignment (spec §2.7.5.3 — the table is a descriptor array).
pub const INDIRECT_ALIGN: u64 = 16;

/// Largest queue size the spec allows (2^15).
pub const MAX_QSIZE: u16 = 32768;

/// `next` is meaningful — the chain continues.
pub const VIRTQ_DESC_F_NEXT: u16 = 1;
/// Device-writable buffer (otherwise device-readable).
pub const VIRTQ_DESC_F_WRITE: u16 = 2;
/// Buffer contains an indirect descriptor table.
pub const VIRTQ_DESC_F_INDIRECT: u16 = 4;
/// Every flag bit this engine knows.
pub const VIRTQ_DESC_F_KNOWN: u16 = VIRTQ_DESC_F_NEXT | VIRTQ_DESC_F_WRITE | VIRTQ_DESC_F_INDIRECT;

/// `avail.flags` bit 0 — driver asks the device not to interrupt.
pub const VIRTQ_AVAIL_F_NO_INTERRUPT: u16 = 1;
/// `used.flags` bit 0 — device asks the driver not to kick.
pub const VIRTQ_USED_F_NO_NOTIFY: u16 = 1;

/// Spec upper bound on one chain's total payload (2^32 bytes).
pub const SPEC_MAX_TOTAL_BYTES: u64 = 1 << 32;
/// Upper bound on indirect-table entries this engine walks.
///
/// The spec bounds the table only by its `len` field (u32); the engine
/// caps the walk at the u16 index domain so the visited bitmap stays a
/// fixed 1024 words.
pub const MAX_INDIRECT_ENTRIES: u32 = 65536;
/// Visited-bitmap storage — `MAX_INDIRECT_ENTRIES / 64` words; also covers
/// every legal direct table (`MAX_QSIZE / 64 = 512` words).
pub const VISITED_WORDS: usize = (MAX_INDIRECT_ENTRIES / 64) as usize;

/// Which queue area a failure is attributed to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QueueArea {
    /// Descriptor table.
    Desc,
    /// Available ring (driver → device).
    Avail,
    /// Used ring (device → driver).
    Used,
    /// An indirect descriptor table.
    Indirect,
}

/// Which descriptor table a walk was inside.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TableKind {
    /// The queue's own descriptor table.
    Direct,
    /// An indirect table reached through an `INDIRECT` descriptor.
    Indirect,
}

/// Named split-virtqueue errors — each variant is one spec violation or
/// memory failure. The engine never panics and never drops silently.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VirtqError {
    /// Queue size is 0, not a power of two, or > [`MAX_QSIZE`].
    SizeInvalid { size: u16 },
    /// An area base address missed its required alignment.
    Misaligned {
        /// Which ring area.
        area: QueueArea,
        /// The misaligned GPA.
        gpa: u64,
        /// Required alignment in bytes.
        align: u64,
    },
    /// `base + bytes` overflowed `u64` while computing an area's range.
    AreaOverflow { area: QueueArea },
    /// Two queue areas overlap in guest memory.
    AreaOverlap { a: QueueArea, b: QueueArea },
    /// An area's computed range is not fully inside guest RAM.
    AreaOutOfRange { area: QueueArea },
    /// A guest-memory access under the queue failed.
    Mem {
        /// The area being accessed.
        area: QueueArea,
        /// The underlying bounds error.
        source: MemError,
    },
    /// Queue engine used before `queue_enable` produced a valid layout.
    NotReady,
    /// Available-ring head index ≥ queue size.
    HeadIndex { index: u16, size: u16 },
    /// `NEXT` flag set but `next` ≥ the active table's entry count.
    NextIndex {
        /// Table the bad index was read from.
        table: TableKind,
        /// Descriptor index holding the bad `next`.
        index: u16,
        /// The bad next value.
        next: u16,
    },
    /// Descriptor carried bits outside [`VIRTQ_DESC_F_KNOWN`].
    DescFlags {
        /// Table the descriptor came from.
        table: TableKind,
        /// Descriptor index.
        index: u16,
        /// Raw flags value.
        flags: u16,
    },
    /// `addr + len` overflowed, or the buffer range left guest RAM.
    BufferOutOfRange {
        /// Table the descriptor came from.
        table: TableKind,
        /// Descriptor index.
        index: u16,
    },
    /// Direct chain did not terminate within `qsize` descriptors.
    ChainTooLong { size: u16 },
    /// The chain re-entered an already-visited descriptor.
    ChainCycle { table: TableKind, index: u16 },
    /// `INDIRECT` on a device that did not offer it / was not negotiated.
    IndirectNotNegotiated { index: u16 },
    /// Outer descriptor set `INDIRECT | NEXT` (spec forbids the pair).
    IndirectNextSet { index: u16 },
    /// Indirect `len` is zero.
    IndirectLenZero { index: u16 },
    /// Indirect `len` is not a multiple of 16.
    IndirectLenNotMultiple { index: u16, len: u32 },
    /// Indirect `addr` is not 16-byte aligned.
    IndirectAddrMisaligned { index: u16, addr: u64 },
    /// Indirect `addr + len` left guest RAM or overflowed.
    IndirectTableOutOfRange { index: u16 },
    /// Indirect entry count exceeds [`MAX_INDIRECT_ENTRIES`].
    IndirectTooLong { index: u16, entries: u32 },
    /// `INDIRECT` inside an indirect table — nesting is refused.
    NestedIndirect { index: u16 },
    /// `avail.idx` advanced by more than the queue size in one poll.
    AvailIdxJump { prev: u16, cur: u16, size: u16 },
    /// Available-ring slot held an index ≥ queue size.
    AvailRingIndex { slot: u16, index: u16, size: u16 },
    /// Caller's descriptor scratch is smaller than the validated chain.
    ScratchTooSmall { need: usize, have: usize },
    /// Chain's total payload exceeded [`SPEC_MAX_TOTAL_BYTES`].
    TotalBytesOverflow,
}

impl core::fmt::Display for VirtqError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        // Variant names only — guest addresses/values are redacted.
        use VirtqError::*;
        let s = match self {
            SizeInvalid { .. } => "queue size invalid",
            Misaligned { .. } => "queue area misaligned",
            AreaOverflow { .. } => "queue area overflow",
            AreaOverlap { .. } => "queue areas overlap",
            AreaOutOfRange { .. } => "queue area outside guest RAM",
            Mem { .. } => "queue memory access failed",
            NotReady => "queue not enabled",
            HeadIndex { .. } => "chain head index out of bounds",
            NextIndex { .. } => "descriptor next index out of bounds",
            DescFlags { .. } => "descriptor flags unknown",
            BufferOutOfRange { .. } => "descriptor buffer out of guest RAM",
            ChainTooLong { .. } => "descriptor chain exceeds queue size",
            ChainCycle { .. } => "descriptor chain cycle",
            IndirectNotNegotiated { .. } => "indirect descriptor not negotiated",
            IndirectNextSet { .. } => "INDIRECT descriptor also has NEXT",
            IndirectLenZero { .. } => "indirect length zero",
            IndirectLenNotMultiple { .. } => "indirect length not a multiple of 16",
            IndirectAddrMisaligned { .. } => "indirect table misaligned",
            IndirectTableOutOfRange { .. } => "indirect table outside guest RAM",
            IndirectTooLong { .. } => "indirect table too long",
            NestedIndirect { .. } => "nested indirect descriptor",
            AvailIdxJump { .. } => "avail idx jump exceeds queue size",
            AvailRingIndex { .. } => "avail ring entry out of bounds",
            ScratchTooSmall { .. } => "chain scratch too small",
            TotalBytesOverflow => "chain total payload overflow",
        };
        f.write_str(s)
    }
}

/// One decoded descriptor-table entry (16 LE bytes off the wire).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RawDesc {
    /// Buffer start GPA.
    pub addr: u64,
    /// Buffer length in bytes.
    pub len: u32,
    /// Raw flags (`NEXT`/`WRITE`/`INDIRECT`).
    pub flags: u16,
    /// Next index (meaningful only when `NEXT` is set).
    pub next: u16,
}

/// A descriptor that survived the full validation set — address range is
/// in-RAM, flags are known, direction resolved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ValidatedDesc {
    /// Buffer start GPA (in-RAM).
    pub addr: u64,
    /// Buffer length in bytes.
    pub len: u32,
    /// Device-writable?
    pub writable: bool,
    /// Index in its table.
    pub index: u16,
    /// Direct or indirect table it was validated under.
    pub table: TableKind,
}

/// Computed half-open GPA ranges for one split queue — validated for
/// alignment, internal overlap, and containment inside guest RAM.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QueueLayout {
    size: u16,
    desc_base: u64,
    avail_base: u64,
    used_base: u64,
    desc_len: u64,
    avail_len: u64,
    used_len: u64,
}

/// Byte length of the descriptor table for `qsize`.
#[inline]
#[must_use]
pub const fn desc_table_bytes(qsize: u16) -> u64 {
    qsize as u64 * DESC_ENTRY_BYTES
}

/// Byte length of the available ring for `qsize` (includes `used_event`).
#[inline]
#[must_use]
pub const fn avail_ring_bytes(qsize: u16) -> u64 {
    6 + 2 * qsize as u64
}

/// Byte length of the used ring for `qsize` (includes `avail_event`).
#[inline]
#[must_use]
pub const fn used_ring_bytes(qsize: u16) -> u64 {
    6 + 8 * qsize as u64
}

/// Queue size must be a nonzero power of two ≤ [`MAX_QSIZE`].
#[must_use]
pub const fn size_valid(size: u16) -> bool {
    size != 0 && size.is_power_of_two() && size <= MAX_QSIZE
}

impl QueueLayout {
    /// Compute the layout with checked arithmetic: alignment of each base,
    /// pairwise non-overlap of the three areas, and full containment inside
    /// `ram_len` bytes of guest RAM.
    pub fn compute(
        size: u16,
        desc: u64,
        avail: u64,
        used: u64,
        ram_len: u64,
    ) -> Result<Self, VirtqError> {
        if !size_valid(size) {
            return Err(VirtqError::SizeInvalid { size });
        }
        if desc % DESC_ALIGN != 0 {
            return Err(VirtqError::Misaligned {
                area: QueueArea::Desc,
                gpa: desc,
                align: DESC_ALIGN,
            });
        }
        if avail % AVAIL_ALIGN != 0 {
            return Err(VirtqError::Misaligned {
                area: QueueArea::Avail,
                gpa: avail,
                align: AVAIL_ALIGN,
            });
        }
        if used % USED_ALIGN != 0 {
            return Err(VirtqError::Misaligned {
                area: QueueArea::Used,
                gpa: used,
                align: USED_ALIGN,
            });
        }
        let desc_len = desc_table_bytes(size);
        let avail_len = avail_ring_bytes(size);
        let used_len = used_ring_bytes(size);

        let range = |base: u64, len: u64, area: QueueArea| -> Result<(u64, u64), VirtqError> {
            let end = base
                .checked_add(len)
                .ok_or(VirtqError::AreaOverflow { area })?;
            if end > ram_len {
                return Err(VirtqError::AreaOutOfRange { area });
            }
            Ok((base, end))
        };
        let (d0, d1) = range(desc, desc_len, QueueArea::Desc)?;
        let (a0, a1) = range(avail, avail_len, QueueArea::Avail)?;
        let (u0, u1) = range(used, used_len, QueueArea::Used)?;

        let overlaps = |x0: u64, x1: u64, y0: u64, y1: u64| x0 < y1 && y0 < x1;
        if overlaps(d0, d1, a0, a1) {
            return Err(VirtqError::AreaOverlap {
                a: QueueArea::Desc,
                b: QueueArea::Avail,
            });
        }
        if overlaps(d0, d1, u0, u1) {
            return Err(VirtqError::AreaOverlap {
                a: QueueArea::Desc,
                b: QueueArea::Used,
            });
        }
        if overlaps(a0, a1, u0, u1) {
            return Err(VirtqError::AreaOverlap {
                a: QueueArea::Avail,
                b: QueueArea::Used,
            });
        }

        Ok(Self {
            size,
            desc_base: desc,
            avail_base: avail,
            used_base: used,
            desc_len,
            avail_len,
            used_len,
        })
    }

    /// Queue size (descriptors / ring entries).
    #[inline]
    #[must_use]
    pub const fn size(&self) -> u16 {
        self.size
    }

    /// Descriptor-table base GPA.
    #[inline]
    #[must_use]
    pub const fn desc(&self) -> u64 {
        self.desc_base
    }

    /// Available-ring base GPA.
    #[inline]
    #[must_use]
    pub const fn avail(&self) -> u64 {
        self.avail_base
    }

    /// Used-ring base GPA.
    #[inline]
    #[must_use]
    pub const fn used(&self) -> u64 {
        self.used_base
    }

    /// `(base, end)` of the used ring — the event-idx `avail_event` field
    /// sits at `end - 2`.
    #[inline]
    #[must_use]
    pub const fn avail_event_gpa(&self) -> u64 {
        self.used_base + self.used_len - 2
    }

    /// GPA of the `used_event` field at the available ring's tail.
    #[inline]
    #[must_use]
    pub const fn used_event_gpa(&self) -> u64 {
        self.avail_base + self.avail_len - 2
    }
}

/// Feature bits the engine needs to know about (subset of the negotiated
/// mask, extracted at enable time — the engine never re-reads the
/// negotiation state).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct QueueFeatures {
    /// `VIRTIO_F_INDIRECT_DESC` negotiated.
    pub indirect: bool,
    /// `VIRTIO_F_EVENT_IDX` negotiated.
    pub event_idx: bool,
}

/// A chain popped from the available ring — head plus the validated
/// descriptor count in the caller's scratch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AvailChain {
    /// Head descriptor index (echoed into the used ring on completion).
    pub head: u16,
    /// Number of validated descriptors written into the scratch.
    pub len: usize,
    /// Total payload bytes across the chain.
    pub total_bytes: u64,
}

/// A live split virtqueue — layout plus the device's ring cursors.
///
/// `last_avail` is the device cursor over the available ring; `used_idx`
/// is the count of entries the device has published (the value written to
/// `used.idx`). Both wrap as u16 per spec.
#[derive(Debug)]
pub struct SplitQueue {
    layout: QueueLayout,
    features: QueueFeatures,
    last_avail: u16,
    used_published: u16,
    /// Count of used entries published when the last interrupt decision
    /// was evaluated — the `old` end of `vring_need_event`.
    used_at_last_irq_eval: u16,
}

impl SplitQueue {
    /// Activate a queue at an already-validated layout.
    #[must_use]
    pub const fn new(layout: QueueLayout, features: QueueFeatures) -> Self {
        Self {
            layout,
            features,
            last_avail: 0,
            used_published: 0,
            used_at_last_irq_eval: 0,
        }
    }

    /// The layout this queue was activated with.
    #[inline]
    #[must_use]
    pub const fn layout(&self) -> QueueLayout {
        self.layout
    }

    /// Queue size.
    #[inline]
    #[must_use]
    pub const fn size(&self) -> u16 {
        self.layout.size()
    }

    /// Negotiated feature subset.
    #[inline]
    #[must_use]
    pub const fn features(&self) -> QueueFeatures {
        self.features
    }

    /// Device cursor into the available ring.
    #[inline]
    #[must_use]
    pub const fn last_avail(&self) -> u16 {
        self.last_avail
    }

    /// Number of used entries published so far (mirrors `used.idx`).
    #[inline]
    #[must_use]
    pub const fn used_published(&self) -> u16 {
        self.used_published
    }

    /// The `old` end of `vring_need_event` -- used-count snapshot the
    /// last evaluated interrupt decision recorded, including suppression
    /// (W21 cf9-reset diag).
    #[inline]
    #[must_use]
    pub const fn used_at_last_irq_eval(&self) -> u16 {
        self.used_at_last_irq_eval
    }

    // ── raw accessors — every one bounds-checked against guest RAM ──

    /// Read descriptor `index` from the direct table. `index < size` is
    /// the caller's contract — enforced here (`NextIndex`/`HeadIndex` are
    /// raised by the walk, this accessor just bounds the memory).
    pub fn desc_entry(&self, mem: &GuestMem, index: u16) -> Result<RawDesc, VirtqError> {
        if index >= self.layout.size() {
            return Err(VirtqError::NextIndex {
                table: TableKind::Direct,
                index,
                next: index,
            });
        }
        let gpa = self.layout.desc_base + u64::from(index) * DESC_ENTRY_BYTES;
        let mut raw = [0u8; DESC_ENTRY_BYTES as usize];
        mem.copy_out(gpa, &mut raw)
            .map_err(|source| VirtqError::Mem {
                area: QueueArea::Desc,
                source,
            })?;
        Ok(RawDesc {
            addr: u64::from_le_bytes(raw[0..8].try_into().unwrap_or([0; 8])),
            len: u32::from_le_bytes(raw[8..12].try_into().unwrap_or([0; 4])),
            flags: u16::from_le_bytes([raw[12], raw[13]]),
            next: u16::from_le_bytes([raw[14], raw[15]]),
        })
    }

    /// `avail.flags`.
    pub fn avail_flags(&self, mem: &GuestMem) -> Result<u16, VirtqError> {
        mem.read_obj_unaligned::<u16>(self.layout.avail_base)
            .map_err(|source| VirtqError::Mem {
                area: QueueArea::Avail,
                source,
            })
    }

    /// `avail.idx` — the driver's publish cursor.
    pub fn avail_idx(&self, mem: &GuestMem) -> Result<u16, VirtqError> {
        mem.read_obj_unaligned::<u16>(self.layout.avail_base + 2)
            .map_err(|source| VirtqError::Mem {
                area: QueueArea::Avail,
                source,
            })
    }

    /// `avail.ring[slot]` — a head index the driver published.
    pub fn avail_ring(&self, mem: &GuestMem, slot: u16) -> Result<u16, VirtqError> {
        let gpa = self.layout.avail_base + 4 + u64::from(slot % self.size()) * 2;
        mem.read_obj_unaligned::<u16>(gpa)
            .map_err(|source| VirtqError::Mem {
                area: QueueArea::Avail,
                source,
            })
    }

    /// `used.flags`.
    pub fn used_flags(&self, mem: &GuestMem) -> Result<u16, VirtqError> {
        mem.read_obj_unaligned::<u16>(self.layout.used_base)
            .map_err(|source| VirtqError::Mem {
                area: QueueArea::Used,
                source,
            })
    }

    /// `used.idx` — the device publish cursor as the guest sees it.
    pub fn used_idx(&self, mem: &GuestMem) -> Result<u16, VirtqError> {
        mem.read_obj_unaligned::<u16>(self.layout.used_base + 2)
            .map_err(|source| VirtqError::Mem {
                area: QueueArea::Used,
                source,
            })
    }

    /// `used.ring[slot]` — `{id, len}` for a published entry.
    pub fn used_ring(&self, mem: &GuestMem, slot: u16) -> Result<(u32, u32), VirtqError> {
        let gpa = self.layout.used_base + 4 + u64::from(slot % self.size()) * 8;
        let id = mem
            .read_obj_unaligned::<u32>(gpa)
            .map_err(|source| VirtqError::Mem {
                area: QueueArea::Used,
                source,
            })?;
        let len = mem
            .read_obj_unaligned::<u32>(gpa + 4)
            .map_err(|source| VirtqError::Mem {
                area: QueueArea::Used,
                source,
            })?;
        Ok((id, len))
    }

    /// `used_event` — the driver's interrupt-suppression index (tail of
    /// the available ring; meaningful when `event_idx` was negotiated).
    pub fn used_event(&self, mem: &GuestMem) -> Result<u16, VirtqError> {
        mem.read_obj_unaligned::<u16>(self.layout.used_event_gpa())
            .map_err(|source| VirtqError::Mem {
                area: QueueArea::Avail,
                source,
            })
    }

    /// `avail_event` — the device's kick-suppression index (tail of the
    /// used ring); written by the device, read by the driver.
    pub fn set_avail_event(&self, mem: &mut GuestMem, value: u16) -> Result<(), VirtqError> {
        mem.write_obj_unaligned::<u16>(self.layout.avail_event_gpa(), value)
            .map_err(|source| VirtqError::Mem {
                area: QueueArea::Used,
                source,
            })
    }

    /// `used.flags` write — device side sets/clears `USED_F_NO_NOTIFY`.
    pub fn set_used_flags(&self, mem: &mut GuestMem, flags: u16) -> Result<(), VirtqError> {
        mem.write_obj_unaligned::<u16>(self.layout.used_base, flags)
            .map_err(|source| VirtqError::Mem {
                area: QueueArea::Used,
                source,
            })
    }

    /// New heads posted since the device cursor (`wrapping` distance;
    /// values > `qsize` are the hostile jump — see [`VirtqError::AvailIdxJump`]).
    pub fn pending_avail(&self, mem: &GuestMem) -> Result<u16, VirtqError> {
        let cur = self.avail_idx(mem)?;
        Ok(cur.wrapping_sub(self.last_avail))
    }

    // ── chain walking — the P31-R4 validation set ────────────────────

    fn mark_visited(
        visited: &mut [u64; VISITED_WORDS],
        table: TableKind,
        index: u16,
    ) -> Result<(), VirtqError> {
        let word = (index as usize) / 64;
        let bit = (index as usize) % 64;
        // `index` is in-range by the caller's bound; the word always exists.
        if let Some(w) = visited.get_mut(word) {
            if *w & (1u64 << bit) != 0 {
                return Err(VirtqError::ChainCycle { table, index });
            }
            *w |= 1u64 << bit;
            Ok(())
        } else {
            // Table-size bound guarantees we never reach here; fail closed.
            Err(VirtqError::NextIndex {
                table,
                index,
                next: index,
            })
        }
    }

    fn check_buffer(
        &self,
        mem: &GuestMem,
        table: TableKind,
        index: u16,
        addr: u64,
        len: u32,
    ) -> Result<(), VirtqError> {
        let in_ram = addr
            .checked_add(u64::from(len))
            .is_some_and(|end| end <= mem.len());
        if !in_ram {
            return Err(VirtqError::BufferOutOfRange { table, index });
        }
        Ok(())
    }

    fn push_desc(
        out: &mut [Option<ValidatedDesc>],
        slot: usize,
        d: &RawDesc,
        table: TableKind,
        index: u16,
    ) -> Result<(), VirtqError> {
        match out.get_mut(slot) {
            Some(cell) => {
                *cell = Some(ValidatedDesc {
                    addr: d.addr,
                    len: d.len,
                    writable: d.flags & VIRTQ_DESC_F_WRITE != 0,
                    index,
                    table,
                });
                Ok(())
            }
            None => Err(VirtqError::ScratchTooSmall {
                need: slot + 1,
                have: out.len(),
            }),
        }
    }

    /// Walk an indirect descriptor table: entries chain via `next`
    /// bounded by the table's entry count, `INDIRECT` inside is refused
    /// (nested), and the walk shares the caller's chain budget
    /// (`chain_bound` = `qsize + 1`, cumulative over `count`; the extra
    /// scratch entry records the indirect table's metadata shell).
    #[allow(clippy::too_many_arguments)]
    fn walk_indirect_table(
        &self,
        mem: &GuestMem,
        table_base: u64,
        table_entries: u32,
        chain_bound: usize,
        visited: &mut [u64; VISITED_WORDS],
        out: &mut [Option<ValidatedDesc>],
        count: &mut usize,
        total_bytes: &mut u64,
    ) -> Result<(), VirtqError> {
        for w in visited.iter_mut() {
            *w = 0;
        }
        let mut index: u16 = 0;
        loop {
            if *count >= chain_bound {
                return Err(VirtqError::ChainTooLong { size: self.size() });
            }
            if u32::from(index) >= table_entries {
                return Err(VirtqError::NextIndex {
                    table: TableKind::Indirect,
                    index,
                    next: index,
                });
            }
            Self::mark_visited(visited, TableKind::Indirect, index)?;
            let gpa = table_base + u64::from(index) * DESC_ENTRY_BYTES;
            let mut raw = [0u8; DESC_ENTRY_BYTES as usize];
            mem.copy_out(gpa, &mut raw)
                .map_err(|source| VirtqError::Mem {
                    area: QueueArea::Indirect,
                    source,
                })?;
            let d = RawDesc {
                addr: u64::from_le_bytes(raw[0..8].try_into().unwrap_or([0; 8])),
                len: u32::from_le_bytes(raw[8..12].try_into().unwrap_or([0; 4])),
                flags: u16::from_le_bytes([raw[12], raw[13]]),
                next: u16::from_le_bytes([raw[14], raw[15]]),
            };
            if d.flags & !VIRTQ_DESC_F_KNOWN != 0 {
                return Err(VirtqError::DescFlags {
                    table: TableKind::Indirect,
                    index,
                    flags: d.flags,
                });
            }
            if d.flags & VIRTQ_DESC_F_INDIRECT != 0 {
                return Err(VirtqError::NestedIndirect { index });
            }
            self.check_buffer(mem, TableKind::Indirect, index, d.addr, d.len)?;
            *total_bytes = total_bytes
                .checked_add(u64::from(d.len))
                .ok_or(VirtqError::TotalBytesOverflow)?;
            // Spec bound on one chain's total payload — enforced after
            // the accumulate, same comparison point and error class as
            // the kernel mirrors (chain.rs ByteLimit / packed chain.rs).
            if *total_bytes > SPEC_MAX_TOTAL_BYTES {
                return Err(VirtqError::TotalBytesOverflow);
            }
            Self::push_desc(out, *count, &d, TableKind::Indirect, index)?;
            *count += 1;
            if d.flags & VIRTQ_DESC_F_NEXT != 0 {
                index = d.next;
                continue;
            }
            return Ok(());
        }
    }

    /// Validate the chain starting at `head`, writing validated
    /// descriptors (chain order) into `out`.
    ///
    /// Full validation completes before the result is committed: the
    /// scratch prefix may be staged on `Err`, so the `Ok` count is the
    /// only authority — callers treat `Err` as "no chain". Order of
    /// checks is fixed so equal inputs give equal errors.
    ///
    /// Returns `(count, total_payload_bytes)`.
    pub fn walk_chain(
        &self,
        mem: &GuestMem,
        head: u16,
        out: &mut [Option<ValidatedDesc>],
    ) -> Result<(usize, u64), VirtqError> {
        let qsize = self.size();
        if head >= qsize {
            return Err(VirtqError::HeadIndex {
                index: head,
                size: qsize,
            });
        }
        let mut visited = [0u64; VISITED_WORDS];
        let mut count = 0usize;
        let mut total_bytes = 0u64;
        let mut index = head;

        // Direct-table walk. Each iteration handles one descriptor; an
        // INDIRECT descriptor switches to the indirect leg and ends the
        // outer walk.
        loop {
            if count >= usize::from(qsize) {
                return Err(VirtqError::ChainTooLong { size: qsize });
            }
            // `index < qsize` always holds here (head checked; next bound
            // checked before assignment).
            Self::mark_visited(&mut visited, TableKind::Direct, index)?;
            let d = self.desc_entry(mem, index)?;
            if d.flags & !VIRTQ_DESC_F_KNOWN != 0 {
                return Err(VirtqError::DescFlags {
                    table: TableKind::Direct,
                    index,
                    flags: d.flags,
                });
            }
            if d.flags & VIRTQ_DESC_F_INDIRECT != 0 {
                if !self.features.indirect {
                    return Err(VirtqError::IndirectNotNegotiated { index });
                }
                if d.flags & VIRTQ_DESC_F_NEXT != 0 {
                    return Err(VirtqError::IndirectNextSet { index });
                }
                self.walk_indirect(
                    mem,
                    index,
                    &d,
                    &mut visited,
                    out,
                    &mut count,
                    &mut total_bytes,
                )?;
                return Ok((count, total_bytes));
            }
            self.check_buffer(mem, TableKind::Direct, index, d.addr, d.len)?;
            total_bytes = total_bytes
                .checked_add(u64::from(d.len))
                .ok_or(VirtqError::TotalBytesOverflow)?;
            // Spec bound on one chain's total payload — same post-
            // accumulate comparison the kernel chain.rs enforces; the
            // bound keeps the u32 `used.len` writeback honest.
            if total_bytes > SPEC_MAX_TOTAL_BYTES {
                return Err(VirtqError::TotalBytesOverflow);
            }
            Self::push_desc(out, count, &d, TableKind::Direct, index)?;
            count += 1;
            if d.flags & VIRTQ_DESC_F_NEXT == 0 {
                return Ok((count, total_bytes));
            }
            if d.next >= qsize {
                return Err(VirtqError::NextIndex {
                    table: TableKind::Direct,
                    index,
                    next: d.next,
                });
            }
            index = d.next;
        }
    }

    /// Indirect leg of a chain: validate the outer descriptor's table
    /// bounds (len multiple of 16, addr aligned, in-RAM, entry cap), then
    /// walk the table — nested indirect refused, `next` bound by entry
    /// count, whole-chain payload budget `qsize`, excluding the shell.
    #[allow(clippy::too_many_arguments)]
    fn walk_indirect(
        &self,
        mem: &GuestMem,
        outer_index: u16,
        outer: &RawDesc,
        visited: &mut [u64; VISITED_WORDS],
        out: &mut [Option<ValidatedDesc>],
        count: &mut usize,
        total_bytes: &mut u64,
    ) -> Result<(), VirtqError> {
        if outer.len == 0 {
            return Err(VirtqError::IndirectLenZero { index: outer_index });
        }
        if u64::from(outer.len) % DESC_ENTRY_BYTES != 0 {
            return Err(VirtqError::IndirectLenNotMultiple {
                index: outer_index,
                len: outer.len,
            });
        }
        if outer.addr % INDIRECT_ALIGN != 0 {
            return Err(VirtqError::IndirectAddrMisaligned {
                index: outer_index,
                addr: outer.addr,
            });
        }
        let in_ram = outer
            .addr
            .checked_add(u64::from(outer.len))
            .is_some_and(|end| end <= mem.len());
        if !in_ram {
            return Err(VirtqError::IndirectTableOutOfRange { index: outer_index });
        }
        let entries = outer.len / DESC_ENTRY_BYTES as u32;
        if entries > MAX_INDIRECT_ENTRIES {
            return Err(VirtqError::IndirectTooLong {
                index: outer_index,
                entries,
            });
        }
        // Retain the shell for the device adapters' data filtering, but
        // do not charge it against the qsize payload-descriptor budget.
        Self::push_desc(out, *count, outer, TableKind::Direct, outer_index)?;
        *count += 1;

        self.walk_indirect_table(
            mem,
            outer.addr,
            entries,
            usize::from(self.size()) + 1,
            visited,
            out,
            count,
            total_bytes,
        )
    }

    // ── avail/used runtime ───────────────────────────────────────────

    /// Pop one chain off the available ring.
    ///
    /// Returns `Ok(None)` when no new head was posted since the last pop.
    /// On `Err` the cursor is NOT advanced — the device goes to
    /// `NEEDS_RESET` and this queue never runs again.
    pub fn pop_avail(
        &mut self,
        mem: &GuestMem,
        out: &mut [Option<ValidatedDesc>],
    ) -> Result<Option<AvailChain>, VirtqError> {
        let cur = self.avail_idx(mem)?;
        let adv = cur.wrapping_sub(self.last_avail);
        if adv == 0 {
            return Ok(None);
        }
        if adv > self.size() {
            return Err(VirtqError::AvailIdxJump {
                prev: self.last_avail,
                cur,
                size: self.size(),
            });
        }
        let head = self.avail_ring(mem, self.last_avail)?;
        // `avail.ring` entries are u16 the driver chose — bound to qsize.
        if head >= self.size() {
            return Err(VirtqError::AvailRingIndex {
                slot: self.last_avail,
                index: head,
                size: self.size(),
            });
        }
        let (len, total_bytes) = self.walk_chain(mem, head, out)?;
        self.last_avail = self.last_avail.wrapping_add(1);
        Ok(Some(AvailChain {
            head,
            len,
            total_bytes,
        }))
    }

    /// Publish a completed chain on the used ring: entry
    /// `{id: head, len: written}` then `used.idx` advance. Returns the
    /// new publish index.
    pub fn complete(
        &mut self,
        mem: &mut GuestMem,
        chain: &AvailChain,
        written: u32,
    ) -> Result<u16, VirtqError> {
        let slot = self.used_published % self.size();
        let gpa = self.layout.used_base + 4 + u64::from(slot) * 8;
        mem.write_obj_unaligned::<u32>(gpa, u32::from(chain.head))
            .map_err(|source| VirtqError::Mem {
                area: QueueArea::Used,
                source,
            })?;
        mem.write_obj_unaligned::<u32>(gpa + 4, written)
            .map_err(|source| VirtqError::Mem {
                area: QueueArea::Used,
                source,
            })?;
        self.used_published = self.used_published.wrapping_add(1);
        // Entry first, then the index — the VMM is single-threaded here
        // (device models run in-process); the guest-visible order is the
        // two stores above then this idx store.
        mem.write_obj_unaligned::<u16>(self.layout.used_base + 2, self.used_published)
            .map_err(|source| VirtqError::Mem {
                area: QueueArea::Used,
                source,
            })?;
        Ok(self.used_published)
    }

    /// `EVENT_IDX`/`NO_INTERRUPT` suppression: whether completing work
    /// should raise an interrupt now.
    ///
    /// With `event_idx` negotiated the driver's `used_event` gates the
    /// interrupt: fire iff its slot falls inside `[old, new)` (spec
    /// `vring_need_event` wrap-aware form). Without it, `avail.flags`'s
    /// `NO_INTERRUPT` bit is the suppression.
    pub fn needs_irq(&self, mem: &GuestMem) -> Result<bool, VirtqError> {
        if self.used_published == self.used_at_last_irq_eval {
            return Ok(false);
        }
        if self.features.event_idx {
            let event = self.used_event(mem)?;
            let new = self.used_published;
            let old = self.used_at_last_irq_eval;
            Ok(vring_need_event(event, new, old))
        } else {
            let flags = self.avail_flags(mem)?;
            Ok(flags & VIRTQ_AVAIL_F_NO_INTERRUPT == 0)
        }
    }

    /// Record the IRQ-decision baseline (`used_event` comparisons measure
    /// crossing against this point).
    pub fn note_irq_eval(&mut self) {
        self.used_at_last_irq_eval = self.used_published;
    }
}

/// Wrap-aware event-index comparison (virtio spec §2.7.10 `vring_need_event`):
/// true iff `event_idx` lies in `[old, new)` in u16 ring order.
#[must_use]
pub const fn vring_need_event(event_idx: u16, new_idx: u16, old_idx: u16) -> bool {
    (new_idx.wrapping_sub(event_idx).wrapping_sub(1)) < new_idx.wrapping_sub(old_idx)
}

/// Encode a descriptor into its 16 LE wire bytes (host-pin builders).
#[must_use]
pub fn encode_desc(addr: u64, len: u32, flags: u16, next: u16) -> [u8; 16] {
    let mut out = [0u8; 16];
    out[0..8].copy_from_slice(&addr.to_le_bytes());
    out[8..12].copy_from_slice(&len.to_le_bytes());
    out[12..14].copy_from_slice(&flags.to_le_bytes());
    out[14..16].copy_from_slice(&next.to_le_bytes());
    out
}
