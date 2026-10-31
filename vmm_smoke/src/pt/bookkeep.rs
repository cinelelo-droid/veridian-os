//! INV-PT-1 bookkeeping (P32-R5).
//!
//! Two assertions the VMM must keep honest for a passthrough device:
//!
//! 1. **Attach equality** — `DMA_ATTACH_DEVICE` is legal only when the
//!    domain's `dma_map` set equals the VM's `gmem_map` set (identity
//!    IOVA = guest GPA — the device may reach exactly what the guest
//!    owns, no more). [`PtBook::attach`] gates the door call on the
//!    assertion; a mismatch is a typed refusal carrying the first
//!    divergent page, not a partial state.
//!
//! 2. **Unmap-order witness** — the R-LDD-5 sequence as P32-R5 binds
//!    it: `DMA_UNMAP` (all) → `GMEM_UNMAP` (IoMem leaves first, then
//!    RAM) → Frame free → anchor revoke. [`PtBook::note`] records
//!    teardown events and fails the first event that arrives out of
//!    phase — the "deliberately-broken order" pin is a live rejection,
//!    not a post-hoc audit.
//!
//! All sets are page numbers (`addr >> 12`), sorted, no duplicates —
//! equality is content equality.

#![forbid(unsafe_code)]

use super::PtDoor;

/// Page-set capacity — the smoke VM's RAM + BAR footprint fits far
/// inside 64 pages (256 MiB at 4 KiB).
pub const PAGE_SET_CAP: usize = 64;

/// A sorted set of page numbers — the bookkeeping currency.
#[derive(Clone, Copy, Debug)]
pub struct PageSet {
    pages: [u64; PAGE_SET_CAP],
    len: usize,
}

/// `Err` from set mutation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetError {
    /// Insert would exceed [`PAGE_SET_CAP`].
    Full,
    /// The page is already present.
    Duplicate { page: u64 },
    /// The page was never present.
    Absent { page: u64 },
}

impl PageSet {
    /// Empty set.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pages: [0; PAGE_SET_CAP],
            len: 0,
        }
    }

    /// Page count.
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Empty?
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Sorted slice of page numbers.
    #[must_use]
    pub fn pages(&self) -> &[u64] {
        &self.pages[..self.len]
    }

    /// `page` (a page number) present?
    #[must_use]
    pub fn contains(&self, page: u64) -> bool {
        self.pages().binary_search(&page).is_ok()
    }

    /// Insert a page number; keeps the set sorted.
    pub fn insert(&mut self, page: u64) -> Result<(), SetError> {
        match self.pages().binary_search(&page) {
            Ok(_) => Err(SetError::Duplicate { page }),
            Err(i) => {
                if self.len >= PAGE_SET_CAP {
                    return Err(SetError::Full);
                }
                self.pages.copy_within(i..self.len, i + 1);
                self.pages[i] = page;
                self.len += 1;
                Ok(())
            }
        }
    }

    /// Remove a page number.
    pub fn remove(&mut self, page: u64) -> Result<(), SetError> {
        match self.pages().binary_search(&page) {
            Ok(i) => {
                self.pages.copy_within(i + 1..self.len, i);
                self.len -= 1;
                Ok(())
            }
            Err(_) => Err(SetError::Absent { page }),
        }
    }

    /// First index where `self` and `other` diverge — an index into
    /// the shared prefix, or the shorter set's length when one is a
    /// strict prefix of the other. `None` only on equality.
    fn first_diff(&self, other: &PageSet) -> Option<usize> {
        let n = self.len.min(other.len);
        match (0..n).find(|&i| self.pages[i] != other.pages[i]) {
            Some(i) => Some(i),
            None if self.len != other.len => Some(n),
            None => None,
        }
    }

    /// Content equality.
    fn set_eq(&self, other: &PageSet) -> bool {
        self.len == other.len && self.first_diff(other).is_none()
    }
}

/// Teardown/unmap phases — the order the witness enforces. A later
/// phase may begin early when earlier legs are absent (skip-on-absent);
/// a phase once passed is never re-entered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    /// `SYS_DMA_UNMAP` events (all of them).
    DmaUnmap = 0,
    /// `SYS_GMEM_UNMAP` of installed IoMem leaves.
    GmemUnmapIoMem = 1,
    /// `SYS_GMEM_UNMAP` of guest-RAM leaves.
    GmemUnmapRam = 2,
    /// Frame frees.
    FrameFree = 3,
    /// Claim-anchor revoke.
    AnchorRevoke = 4,
}

/// Bookkeeping refusals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookError {
    /// A set operation failed.
    Set(SetError),
    /// The attach gate failed — the DMA set does not equal the GMEM
    /// set. Carries the first divergent index (or `None` on length
    /// mismatch alone) and both counts.
    Unequal {
        dma_pages: usize,
        gmem_pages: usize,
        first_diff: Option<usize>,
    },
    /// `attach` ran twice.
    AlreadyAttached,
    /// A teardown event arrived behind the phase floor.
    OutOfOrder {
        /// The phase the event claimed.
        phase: Phase,
        /// The furthest phase already recorded.
        floor: Phase,
        /// Event index in the order log.
        index: usize,
    },
    /// Order-log capacity exceeded.
    LogFull,
    /// The `DMA_ATTACH_DEVICE` door refused (post-gate).
    Door { code: u64 },
}

impl core::fmt::Display for BookError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Set(e) => write!(f, "page-set error: {e:?}"),
            Self::Unequal { .. } => write!(f, "INV-PT-1: dma_map set != gmem_map set"),
            Self::AlreadyAttached => write!(f, "device already attached"),
            Self::OutOfOrder { .. } => write!(f, "unmap-order violation"),
            Self::LogFull => write!(f, "order log full"),
            Self::Door { .. } => write!(f, "DMA_ATTACH_DEVICE refused"),
        }
    }
}

impl super::PtError for BookError {}

/// Order-log capacity — one slot per event the smoke VM can emit.
pub const ORDER_LOG_CAP: usize = 192;

/// The bookkeeping machine.
pub struct PtBook {
    /// Guest-RAM pages the VM has gmem-mapped (`gpa >> 12`).
    gmem_ram: PageSet,
    /// Installed IoMem mirror leaves (`gpa >> 12`).
    gmem_iomem: PageSet,
    /// DMA-mapped IOVA pages (`iova >> 12`).
    dma: PageSet,
    /// Whether `DMA_ATTACH_DEVICE` has committed.
    attached: bool,
    /// `(phase, addr)` teardown events in arrival order.
    order_log: [(u8, u64); ORDER_LOG_CAP],
    /// Valid log length.
    order_len: usize,
    /// Phase floor — events below it are violations.
    floor: i8,
}

impl Default for PtBook {
    fn default() -> Self {
        Self::new()
    }
}

impl PtBook {
    /// Empty bookkeeping.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            gmem_ram: PageSet::new(),
            gmem_iomem: PageSet::new(),
            dma: PageSet::new(),
            attached: false,
            order_log: [(0, 0); ORDER_LOG_CAP],
            order_len: 0,
            floor: -1,
        }
    }

    /// Record a guest-RAM page the VM mapped (`gpa` byte address).
    pub fn note_gmem_map(&mut self, gpa: u64) -> Result<(), BookError> {
        self.gmem_ram.insert(gpa >> 12).map_err(BookError::Set)
    }

    /// Record a guest-RAM unmap.
    pub fn note_gmem_unmap(&mut self, gpa: u64) -> Result<(), BookError> {
        self.gmem_ram.remove(gpa >> 12).map_err(BookError::Set)
    }

    /// Record an installed IoMem leaf (driven by the mirror).
    pub fn note_iomem_map(&mut self, gpa: u64) -> Result<(), BookError> {
        self.gmem_iomem.insert(gpa >> 12).map_err(BookError::Set)
    }

    /// Record an IoMem leaf's removal.
    pub fn note_iomem_unmap(&mut self, gpa: u64) -> Result<(), BookError> {
        self.gmem_iomem.remove(gpa >> 12).map_err(BookError::Set)
    }

    /// A `SYS_DMA_MAP` — issues the door and records the IOVA page.
    pub fn dma_map(
        &mut self,
        door: &mut impl PtDoor,
        domain: u64,
        iova: u64,
        frame: u64,
        len: u64,
        perms: u64,
    ) -> Result<(), BookError> {
        door.dma_map(domain, iova, frame, len, perms)
            .map_err(|code| BookError::Door { code })?;
        self.dma.insert(iova >> 12).map_err(BookError::Set)
    }

    /// A `SYS_DMA_UNMAP` — issues the door, drops the record, and
    /// witnesses the phase.
    pub fn dma_unmap(
        &mut self,
        door: &mut impl PtDoor,
        domain: u64,
        iova: u64,
        len: u64,
    ) -> Result<(), BookError> {
        self.note(Phase::DmaUnmap, iova)?;
        door.dma_unmap(domain, iova, len)
            .map_err(|code| BookError::Door { code })?;
        self.dma.remove(iova >> 12).map_err(BookError::Set)
    }

    /// INV-PT-1: the attach gate — `dma_map == gmem_map` (RAM pages
    /// only; IoMem leaves are the device's own pages, not DMA targets).
    /// On equality issues `DMA_ATTACH_DEVICE` and latches attached.
    pub fn attach(
        &mut self,
        door: &mut impl PtDoor,
        domain: u64,
        device: u64,
    ) -> Result<(), BookError> {
        if self.attached {
            return Err(BookError::AlreadyAttached);
        }
        if !self.dma.set_eq(&self.gmem_ram) {
            return Err(BookError::Unequal {
                dma_pages: self.dma.len(),
                gmem_pages: self.gmem_ram.len(),
                first_diff: self.dma.first_diff(&self.gmem_ram),
            });
        }
        door.dma_attach(domain, device)
            .map_err(|code| BookError::Door { code })?;
        self.attached = true;
        Ok(())
    }

    /// Attached?
    #[must_use]
    pub fn attached(&self) -> bool {
        self.attached
    }

    /// Detached-side state for teardown input.
    #[must_use]
    pub fn sets(&self) -> (&PageSet, &PageSet, &PageSet) {
        (&self.gmem_ram, &self.gmem_iomem, &self.dma)
    }

    /// Witness a teardown/unmap event. Live-checked: `phase` below the
    /// recorded floor is an `OutOfOrder` refusal — the first violation
    /// is the assertion the plan asks for.
    pub fn note(&mut self, phase: Phase, addr: u64) -> Result<(), BookError> {
        if (phase as i8) < self.floor {
            return Err(BookError::OutOfOrder {
                phase,
                floor: match self.floor {
                    0 => Phase::DmaUnmap,
                    1 => Phase::GmemUnmapIoMem,
                    2 => Phase::GmemUnmapRam,
                    3 => Phase::FrameFree,
                    _ => Phase::AnchorRevoke,
                },
                index: self.order_len,
            });
        }
        if self.order_len >= ORDER_LOG_CAP {
            return Err(BookError::LogFull);
        }
        self.order_log[self.order_len] = (phase as u8, addr);
        self.order_len += 1;
        self.floor = phase as i8;
        Ok(())
    }

    /// The recorded `(phase, addr)` event sequence.
    #[must_use]
    pub fn order_log(&self) -> &[(u8, u64)] {
        &self.order_log[..self.order_len]
    }
}
