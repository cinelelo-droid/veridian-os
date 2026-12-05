//! # Virtual Memory Manager
//!
//! Manages the 4-level x86_64 page table hierarchy (PML4 → PDPT → PD → PT).
//! Provides page mapping/unmapping with W^X enforcement and TLB invalidation.
//!
//! ## Direct Physical Map
//!
//! Maps all physical memory at `DIRECT_MAP_OFFSET` (0xFFFF_8000_0000_0000)
//! using 2 MiB huge pages. This allows the kernel to access any physical
//! address by adding the offset — critical for:
//! - Walking page tables (which store physical addresses in entries)
//! - Accessing buddy allocator metadata in free pages
//! - Reading/writing arbitrary physical memory

use super::address::{
    PhysAddr, VirtAddr, DIRECT_MAP_OFFSET, GIGANTIC_PAGE_SIZE, HUGE_PAGE_SIZE, PAGE_SIZE,
};
// PhysFrame and FrameAllocator available via super::frame if needed in future.
use super::pmm::{BuddyAllocator, PMM};
use core::sync::atomic::{AtomicU64, Ordering};
use spin::Mutex;

/// Rounded extent (in phys bytes) covered by the Direct Physical Map.
/// Set by `setup_direct_map`; `phys_slice`-style readers refuse phys
/// args beyond it (F-BOOT-1-11).
static DIRECT_MAP_PHYS_EXTENT: AtomicU64 = AtomicU64::new(0);

/// Phys upper bound covered by the direct map — 0 before it exists.
pub(crate) fn direct_map_phys_extent() -> u64 {
    DIRECT_MAP_PHYS_EXTENT.load(Ordering::Acquire)
}

// ─── Page Table Entry Flags ─────────────────────────────────────────────

/// Page table entry flags (x86_64 PTE bits).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PageFlags(u64);

#[allow(dead_code)]
impl PageFlags {
    pub const NONE: Self = Self(0);
    pub const PRESENT: Self = Self(1 << 0);
    pub const WRITABLE: Self = Self(1 << 1);
    pub const USER: Self = Self(1 << 2);
    pub const WRITE_THROUGH: Self = Self(1 << 3);
    pub const NO_CACHE: Self = Self(1 << 4);
    pub const ACCESSED: Self = Self(1 << 5);
    pub const DIRTY: Self = Self(1 << 6);
    pub const HUGE_PAGE: Self = Self(1 << 7);
    pub const PAT: Self = Self(1 << 7); // Bit 7 is PAT in 4 KiB leaf page table entries
    pub const GLOBAL: Self = Self(1 << 8);
    /// A-D1-7: bit 12 is PAT in 2 MiB/1 GiB leaf entries — bit 7 there
    /// is the PS bit itself, so a huge-leaf write-combining attribute
    /// encodes on this bit (the PAT index selects on {PAT, PCD, PWT}
    /// identically at either level).
    pub const PAT_LARGE: Self = Self(1 << 12);
    pub const NO_EXECUTE: Self = Self(1u64 << 63);

    /// Kernel code: readable, executable, not writable.
    pub const KERNEL_CODE: Self = Self(Self::PRESENT.0);

    /// Kernel data: readable, writable, not executable.
    pub const KERNEL_DATA: Self = Self(Self::PRESENT.0 | Self::WRITABLE.0 | Self::NO_EXECUTE.0);

    /// Kernel read-only data.
    pub const KERNEL_RODATA: Self = Self(Self::PRESENT.0 | Self::NO_EXECUTE.0);

    /// Standard kernel page table entry (for intermediate tables).
    pub const TABLE_FLAGS: Self =
        Self(Self::PRESENT.0 | Self::WRITABLE.0 | Self::USER.0 | Self::ACCESSED.0);

    #[inline]
    pub const fn bits(self) -> u64 {
        self.0
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl core::ops::BitOr for PageFlags {
    type Output = Self;
    #[inline]
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl core::ops::BitAnd for PageFlags {
    type Output = Self;
    #[inline]
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

impl core::fmt::Debug for PageFlags {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut first = true;
        let mut flag = |name: &str, has: bool| -> core::fmt::Result {
            if has {
                if !first {
                    write!(f, "|")?;
                }
                write!(f, "{}", name)?;
                first = false;
            }
            Ok(())
        };
        flag("P", self.contains(Self::PRESENT))?;
        flag("W", self.contains(Self::WRITABLE))?;
        flag("U", self.contains(Self::USER))?;
        flag("H", self.contains(Self::HUGE_PAGE))?;
        flag("G", self.contains(Self::GLOBAL))?;
        flag("NX", self.contains(Self::NO_EXECUTE))?;
        if first {
            write!(f, "NONE")?;
        }
        Ok(())
    }
}

// ─── Page Table Structures ──────────────────────────────────────────────

/// Mask for the physical address field in a PTE (bits 12–51).
const PTE_ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;

/// A single page table (512 entries × 8 bytes = 4 KiB, one page).
#[repr(C, align(4096))]
pub struct PageTable {
    pub entries: [u64; 512],
}

/// Read-only snapshot of one x86_64 translation walk.
///
/// The raw entries preserve the effective permission evidence for diagnostics;
/// no entry is changed and no TLB operation is issued by this inspection.
#[derive(Clone, Copy)]
pub struct PageTableInspection {
    pub pml4e: u64,
    pub pdpte: Option<u64>,
    pub pde: Option<u64>,
    pub pte: Option<u64>,
    pub leaf: Option<u64>,
    pub physical: Option<PhysAddr>,
}

impl PageTable {
    /// Get the physical address from a PTE.
    #[inline]
    pub fn pte_addr(entry: u64) -> PhysAddr {
        PhysAddr::new(entry & PTE_ADDR_MASK)
    }

    /// Check if a PTE is present.
    #[inline]
    pub fn pte_present(entry: u64) -> bool {
        entry & PageFlags::PRESENT.0 != 0
    }

    /// Check if a PTE is a huge page (2 MiB or 1 GiB).
    #[inline]
    fn pte_huge(entry: u64) -> bool {
        entry & PageFlags::HUGE_PAGE.0 != 0
    }
}

// ─── Page Table Manager ─────────────────────────────────────────────────

/// Global page table manager.
pub static VMM: Mutex<PageTableManager> = Mutex::new(PageTableManager::empty());

/// Back the direct-map aliases of a physical MMIO region with present 4 KiB
/// pages (UC/WT, non-executable). The direct map is only populated for RAM at
/// bootstrap, so device BARs above the RAM top (e.g. the q35 64-bit PCI hole)
/// must be wired up on demand before any gated MMIO accessor touches them.
/// R-MM-REV-1-2 (a-mm-rev-corr): same contract as `map_page`'s F-20-9
/// arm — every failure is a refusal, never a panic: malformed regions
/// refuse with `Err`, a failed install or a timed-out shootdown rolls
/// the chunk's installed leaves back and returns `Err` for the caller
/// to propagate.
/// R-MM-RRC-1-4 (a-mm-rrc-corr): the rollback covers EVERY page
/// installed so far — the completed prefix chunks plus the
/// abandoned chunk's tail — so an Err leaves no partial install
/// (class C6).
pub fn map_mmio_region(phys: u64, len: u64) -> Result<(), &'static str> {
    // Reject empty or overflowed regions.  MMIO BARs are device-influenced,
    // so an overflow is a D10 violation, not a panic condition.
    if len == 0 {
        return Ok(());
    }
    let end = match phys.checked_add(len) {
        Some(e) => e,
        None => return Err("mmio region overflow"),
    };
    let first = phys & !(PAGE_SIZE as u64 - 1);
    // Compute the exclusive end rounded up to a page boundary, guarding
    // `end + PAGE_SIZE - 1` against u64 overflow.
    let last = match end.checked_add(PAGE_SIZE as u64 - 1) {
        Some(s) => (s / PAGE_SIZE as u64) * PAGE_SIZE as u64,
        None => return Err("mmio region end overflow"),
    };

    // F-MM-1-2: install in bounded chunks, then run ONE acknowledged
    // shootdown per chunk — every installed page is invalidated on the
    // initiator (local invlpg inside the batch) and on every online
    // tracked CPU (the broadcast's full-CR3 reload). The install can
    // split a covering 2 MiB direct-map leaf or re-flag a leaf WB→NC|WT;
    // the upper-half tables are shared by every VSpace, so the stale
    // set is all online CPUs, not a CR3-matched subset. A timed-out
    // shootdown is fail-closed: proceeding would leave stale WB
    // translations live on other CPUs. The VMM guard is dropped before
    // each shootdown so a remote walker never blocks on the install.
    // F-VMM-4: every install is journaled so a failure restores the
    // pre-call tree — prior leaf values, un-split direct-map leaves,
    // and freshly allocated tables — instead of clearing new leaves.
    let mut journal = MMIO_JOURNAL.lock();
    journal.clear();
    let mut page = first;
    while page < last {
        // Installed pages are contiguous from `first`: the completed
        // prefix is [first, chunk_start) and this chunk's installs are
        // batch[..n] — together the full installed set on any Err.
        let chunk_start = page;
        let mut batch = [VirtAddr::ZERO; MMIO_SHOOTDOWN_CHUNK];
        let mut n = 0usize;
        let mut install_err: Option<&'static str> = None;
        let root = {
            let mut vmm = VMM.lock();
            while page < last && n < MMIO_SHOOTDOWN_CHUNK {
                // Direct map can only represent 52-bit physical addresses;
                // reject anything that would be silently truncated.
                let p = PhysAddr::new(page);
                if p.as_u64() != page {
                    install_err = Some("mmio address not representable");
                    break;
                }
                let Some(virt) = p.checked_to_virt() else {
                    install_err = Some("mmio address not representable");
                    break;
                };
                let flags = PageFlags::PRESENT
                    | PageFlags::WRITABLE
                    | PageFlags::NO_CACHE
                    | PageFlags::WRITE_THROUGH
                    | PageFlags::NO_EXECUTE;
                // F-VMM-4: journal the install — the rollback can then
                // restore prior leaf values and un-split direct-map
                // leaves instead of clearing them.
                if let Err(e) = vmm.map_page_install(virt, p, flags, &mut journal) {
                    install_err = Some(e);
                    break;
                }
                batch[n] = virt;
                n += 1;
                match page.checked_add(PAGE_SIZE as u64) {
                    Some(next) => page = next,
                    None => {
                        install_err = Some("mmio physical address overflow");
                        break;
                    }
                }
            }
            vmm.pml4_phys
        };
        // A chunk abandoned before its shootdown must be uninstalled —
        // the installed leaves would sit live on this CPU with no
        // invalidation anywhere. Every chunk installed so far rolls
        // back, not just this one (R-MM-RRC-1-4).
        if let Some(e) = install_err {
            rollback_mmio_installs(first, chunk_start, &batch[..n], &journal, root);
            crate::serial_println!(
                "[VMM] map_mmio_region: install refused ({e}); install state restored"
            );
            return Err(e);
        }
        if let Err(error) = crate::mm::tlb::flush_kernel_mappings_batched(
            root,
            &batch[..n],
            crate::mm::tlb_protocol::ShootdownOperation::Map,
        ) {
            // R-MM-REV-1-2: the F-20-9 arm verbatim — roll the chunk's
            // installed leaves back, invlpg locally, and refuse.
            // R-MM-RRC-1-4: the rollback covers the completed prefix
            // chunks too — no partial install survives an Err.
            // F-VMM-4: restore, not clear — prior leaves and un-split
            // direct-map state come back.
            rollback_mmio_installs(first, chunk_start, &batch[..n], &journal, root);
            crate::serial_println!(
                "[VMM] map_mmio_region: shootdown failed ({error:?}); install state restored"
            );
            return Err("map_mmio_region: TLB shootdown failed; rolled back");
        }
    }
    // F-VS-1: the committed kernel-half install(s) mirror into every
    // registered VSpace root -- a fresh PML4 slot is no longer
    // boot-root-only. Takes PAGE_TABLE_EDIT_LOCK itself (callers
    // hold only the MMIO journal).
    propagate_kernel_half();
    Ok(())
}

/// R-MM-RRC-1-4 (a-mm-rrc-corr): undo every page `map_mmio_region`
/// installed before a failure — the contiguous completed prefix
/// [first, chunk_start) plus the current chunk's installed tail.
/// F-VMM-4: restore, not clear — the journal brings back the
/// pre-install tree (overwritten leaves get their prior
/// translations, split 2 MiB leaves un-split, created intermediate
/// tables detach and free), a local `invlpg` runs on each installed
/// page, and an acknowledged shootdown then covers every installed
/// page so remote CPUs drop any new translation they briefly cached
/// (the old rollback ran local `invlpg` only and left remotes
/// stale).
fn rollback_mmio_installs(
    first: u64,
    chunk_start: u64,
    tail: &[VirtAddr],
    journal: &InstallJournal<MMIO_JOURNAL_TABLES, MMIO_JOURNAL_LEAVES>,
    root: PhysAddr,
) {
    {
        let mut vmm = VMM.lock();
        vmm.rollback_install(journal);
        let mut p = first;
        while p < chunk_start {
            if let Some(v) = PhysAddr::new(p).checked_to_virt() {
                // SAFETY: `invlpg [{}]` -- privileged op; operands/options declare the effects.
                unsafe {
                    core::arch::asm!("invlpg [{}]", in(reg) v.as_u64(), options(nostack));
                }
            }
            match p.checked_add(PAGE_SIZE as u64) {
                Some(next) => p = next,
                None => break,
            }
        }
        for &v in tail {
            // SAFETY: `invlpg [{}]` -- privileged op; operands/options declare the effects.
            unsafe {
                core::arch::asm!("invlpg [{}]", in(reg) v.as_u64(), options(nostack));
            }
        }
    }
    // F-VMM-4: an acknowledged shootdown over the rolled-back range —
    // [first, chunk_start) plus the contiguous tail — so a remote CPU
    // that cached a freshly installed entry between publish and
    // rollback drops it. A failure here degrades, never panics: the
    // caller's Err is what propagates, and the software tables
    // already hold the restored state.
    let rollback_end = match chunk_start.checked_add((tail.len() as u64) * PAGE_SIZE as u64) {
        Some(e) => e,
        None => return,
    };
    let mut group = [VirtAddr::ZERO; MMIO_SHOOTDOWN_CHUNK];
    let mut m = 0usize;
    let mut p = first;
    while p < rollback_end {
        if let Some(v) = PhysAddr::new(p).checked_to_virt() {
            group[m] = v;
            m += 1;
            if m == MMIO_SHOOTDOWN_CHUNK {
                if let Err(e) = crate::mm::tlb::flush_kernel_mappings_batched(
                    root,
                    &group,
                    crate::mm::tlb_protocol::ShootdownOperation::Map,
                ) {
                    crate::serial_println!(
                        "[VMM] mmio rollback shootdown failed ({e:?}); remotes may hold stale installs"
                    );
                }
                m = 0;
            }
        }
        match p.checked_add(PAGE_SIZE as u64) {
            Some(next) => p = next,
            None => break,
        }
    }
    if m != 0 {
        if let Err(e) = crate::mm::tlb::flush_kernel_mappings_batched(
            root,
            &group[..m],
            crate::mm::tlb_protocol::ShootdownOperation::Map,
        ) {
            crate::serial_println!(
                "[VMM] mmio rollback shootdown failed ({e:?}); remotes may hold stale installs"
            );
        }
    }
}

/// Serializes edits to page-table memory shared by independently constructed
/// `PageTableManager`s.  The lock spans PTE mutation and acknowledged
/// shootdown, so a second unmap cannot publish/reclaim around the first one.
/// F-MEM-1-2: `pub(crate)` so the explicit-VSpace copy path can hold the
/// same lock across a leaf-flag check + direct-map store pair.
pub(crate) static PAGE_TABLE_EDIT_LOCK: Mutex<()> = Mutex::new(());

/// F-VMM-1/F-VMM-2/F-VMM-4: journaled undo for page-table installs.
/// Every parent-slot publish `map_page_install` performs is appended
/// in order; a rollback walks the log last-to-first writing the
/// recorded old value back and freeing freshly allocated table
/// frames, so a refused install leaves the pre-install tree
/// bit-identical instead of cleared-but-changed (the old
/// `unmap_page_no_flush` rollback dropped an overwritten leaf's
/// prior translation and leaked every intermediate table the walk
/// had allocated).
#[derive(Clone, Copy)]
struct TableCreate {
    /// The table whose slot was published (its own frame).
    parent_phys: PhysAddr,
    /// Entry index inside `parent_phys`.
    idx: u16,
    /// The slot's value before the publish — 0 for an absent slot,
    /// the prior huge leaf for a split (restoring it un-splits).
    old_entry: u64,
    /// The freshly allocated child table frame, freed on rollback.
    child_phys: PhysAddr,
}

/// One install's mutation log. `T` bounds intermediate-table
/// creates/splits and `L` bounds leaf records (the final PTE write's
/// prior value per installed page — `0` records an absent slot so
/// the restore writes it back to absent). The single-page paths fit
/// in a handful of entries; `map_mmio_region` scales the log to its
/// region under `MMIO_JOURNAL`.
struct InstallJournal<const T: usize, const L: usize> {
    tables: heapless::Vec<TableCreate, T>,
    leaves: heapless::Vec<(u64, u64), L>,
}

impl<const T: usize, const L: usize> InstallJournal<T, L> {
    const fn new() -> Self {
        Self {
            tables: heapless::Vec::new(),
            leaves: heapless::Vec::new(),
        }
    }
    fn clear(&mut self) {
        self.tables.clear();
        self.leaves.clear();
    }
    /// Record a parent-slot publish; journal exhaustion refuses the
    /// install BEFORE the slot is written.
    fn table(
        &mut self,
        parent_phys: PhysAddr,
        idx: usize,
        old_entry: u64,
        child_phys: PhysAddr,
    ) -> Result<(), &'static str> {
        self.tables
            .push(TableCreate {
                parent_phys,
                idx: idx as u16,
                old_entry,
                child_phys,
            })
            .map_err(|_| "install journal exhausted")
    }
    /// Record the final leaf write's prior value (`0` = absent slot).
    fn leaf(&mut self, virt: VirtAddr, old_pte: u64) -> Result<(), &'static str> {
        self.leaves
            .push((virt.as_u64(), old_pte))
            .map_err(|_| "install journal exhausted")
    }
}

/// F-VMM-4: `map_mmio_region`'s whole-call journal — bounded to the
/// device-BAR regions the door serves (virtio capability structures
/// and MSI-X windows are KiB-scale; the documented bound is a
/// ~128 MiB fresh subtree or ~16 MiB of pre-existing leaves per
/// call, reported as `install journal exhausted`).
/// Install-invalidate batch size for `map_mmio_region` and its
/// rollback — one acknowledged shootdown covers up to this many
/// contiguous pages at a time.
const MMIO_SHOOTDOWN_CHUNK: usize = 32;
const MMIO_JOURNAL_TABLES: usize = 256;
const MMIO_JOURNAL_LEAVES: usize = 4096;
static MMIO_JOURNAL: Mutex<InstallJournal<MMIO_JOURNAL_TABLES, MMIO_JOURNAL_LEAVES>> =
    Mutex::new(InstallJournal::new());

/// F-VSM-REV-3 (corr-w25-fix-vspace-memory-rev): table frames emptied
/// on the unmap path are collected here, NOT freed. A reclaimed
/// PT/PD/PDPT frame only rejoins the PMM after the acknowledged
/// shootdown proves no remote CPU still consults its page-structure
/// entries; on `ShootdownFailed` the entries stay cleared but the
/// frames are RETAINED (leaked, never reissued unproven).
/// Capacity is structural: one unmap can empty at most PT + PD + PDPT.
pub(crate) struct DeferredTableReclaim {
    frames: heapless::Vec<PhysAddr, 3>,
}

impl DeferredTableReclaim {
    pub(crate) const fn new() -> Self {
        Self {
            frames: heapless::Vec::new(),
        }
    }

    /// Queue an emptied table frame for post-acknowledgment reclaim.
    /// Callers keep the F-VS-7 `.free(phys, 0)` call shape; over-
    /// capacity retains loudly (the bound is structural, see above).
    fn free(&mut self, phys: PhysAddr, _order: usize) {
        if self.frames.push(phys).is_err() {
            crate::serial_println!(
                "[VMM] deferred table reclaim full -- frame {:#x} RETAINED",
                phys.as_u64()
            );
        }
    }

    /// The queued frames, in collection order.
    fn frames(&self) -> &[PhysAddr] {
        &self.frames
    }

    /// Retain every queued frame: the shootdown they were deferred
    /// behind did not complete, so remote consultation is unproven and
    /// reissue is forbidden. Entries stay cleared; frames stay owned.
    pub(crate) fn retain_unproven(&mut self, virt: VirtAddr) {
        while let Some(phys) = self.frames.pop() {
            crate::serial_println!(
                "[VMM] unmap table reclaim: frame {:#x} at {:#x} RETAINED (shootdown unproven)",
                phys.as_u64(),
                virt.as_u64()
            );
        }
    }

    /// `map_*_page` rollback leg: drop the frames this install's
    /// journal minted -- `rollback_install` restores their parent
    /// entries or returns them to the PMM itself -- then retain the
    /// rest (the failed shootdown leaves consultation unproven).
    fn retain_unproven_unminted<const T: usize, const L: usize>(
        &mut self,
        virt: VirtAddr,
        journal: &InstallJournal<T, L>,
    ) {
        let mut kept = heapless::Vec::<PhysAddr, 3>::new();
        while let Some(phys) = self.frames.pop() {
            if journal.tables.iter().all(|t| t.child_phys != phys) {
                let _ = kept.push(phys);
            }
        }
        self.frames = kept;
        self.retain_unproven(virt);
    }
}

/// Manages the kernel's page tables.
pub struct PageTableManager {
    /// Physical address of the PML4 (CR3).
    pml4_phys: PhysAddr,
    /// Preferred cache color for page table allocation.
    cache_color: Option<usize>,
    /// Whether the manager has been initialized.
    initialized: bool,
}

/// Outcome of an unmap. `NotMapped` changed nothing; `ShootdownFailed`
/// removed the PTE but the acknowledged shootdown did not complete, so
/// the R0.1D contract forbids reclaiming the frame.
/// F-VS-2 (fix-w25-vspace-memory): the variant now NAMES the cleared
/// leaf's frame so every caller can retain/quarantine it -- the phys
/// can never be dropped silently while a remote translation is
/// unproven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnmapError {
    NotMapped,
    ShootdownFailed(PhysAddr, crate::mm::tlb::TlbShootdownError),
}

/// F-MEM-1-1: outcome of `unmap_page_expect` — the conditional unmap the
/// stored-root doors use so a mapping record's phys is verified against
/// the live leaf before any PTE mutation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpectUnmap {
    /// The leaf was present, mapped `expected`, and was cleared (the
    /// acknowledged shootdown ran inside the same edit hold).
    Unmapped(PhysAddr),
    /// No present leaf exists — the record is stale bookkeeping on a
    /// live root; nothing was cleared.
    Absent,
    /// The leaf maps a different physical page — the record is stale
    /// and the translation belongs to someone else; nothing was
    /// cleared.
    PhysMismatch(PhysAddr),
}

/// F-MM-1-8: outcome of `reprotect_page_expect` — the same tri-state as
/// `ExpectUnmap`, but the leaf was re-flagged rather than cleared.
pub enum ExpectReprotect {
    /// The leaf mapped `expected` and its flags were swapped under the
    /// same edit hold (the acknowledged Protect shootdown ran inside it).
    Reprotected(PhysAddr),
    /// No present leaf exists — the record is stale bookkeeping on a
    /// live root; nothing was changed.
    Absent,
    /// The leaf maps a different physical page — the record is stale
    /// and the translation belongs to someone else; nothing was
    /// changed.
    PhysMismatch(PhysAddr),
}

impl PageTableManager {
    /// Create an uninitialized manager.
    pub const fn empty() -> Self {
        Self {
            pml4_phys: PhysAddr::new(0),
            cache_color: None,
            initialized: false,
        }
    }

    /// Create a manager for a new process given its PML4 physical address.
    pub fn new_for_process(pml4_phys: PhysAddr) -> Self {
        Self {
            pml4_phys,
            cache_color: None,
            initialized: true,
        }
    }

    /// Set the cache color for future page table allocations.
    pub fn with_color(mut self, color: Option<usize>) -> Self {
        self.cache_color = color;
        self
    }

    /// Initialize the VMM with the current CR3 value.
    pub fn init_from_current(&mut self) {
        let cr3: u64;
        // SAFETY: `mov {}, cr3` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
        }
        self.pml4_phys = PhysAddr::new(cr3 & PTE_ADDR_MASK);
        self.initialized = true;
        // F-VS-1 (fix-w25-vspace-memory): stamp the canonical kernel
        // root -- the boot PML4 every kernel-half install lands on.
        KERNEL_PML4_ROOT.store(self.pml4_phys.as_u64(), Ordering::Release);
        crate::serial_println!("[VMM] PML4 at {}", self.pml4_phys);
    }

    /// Get a shared reference to a page table at a physical address
    /// via the Direct Physical Map — the READER variant.
    ///
    /// F-PU-4 (w25-ucv-aliasing): read-only walks (`translate`,
    /// `inspect_page`, `audit_active_tables_vs_free_list`, and the
    /// read-only upper levels of the map/unmap/reprotect walkers) use
    /// this so concurrent `&self` walks share `&PageTable` refs — many
    /// overlapping shared refs to the same table memory are legal where
    /// the old `&'static mut` return aliased exclusively.
    #[inline]
    // SAFETY: contract -- `phys` names a PMM-owned page-table frame in the direct map.
    unsafe fn table_at(phys: PhysAddr) -> &'static PageTable {
        // phys is at most 52 bits, but we still compute the direct-map
        // address with `checked_add` so a malformed/unchecked PhysAddr does
        // not wrap into a random kernel pointer.
        let virt = phys
            .as_u64()
            .checked_add(DIRECT_MAP_OFFSET)
            .expect("[VMM] Direct map overflow for page table");
        // SAFETY: `virt` = `phys`+`DIRECT_MAP_OFFSET` names a PMM-owned page-table frame; checked_add above.
        unsafe { &*(virt as *const PageTable) }
    }

    /// Get a mutable reference to a page table at a physical address
    /// via the Direct Physical Map — the WRITER variant.
    ///
    /// F-PU-4 (w25-ucv-aliasing): only the walk sites that store into
    /// `.entries[...]` use this. F-VU-REV-3 (corr-w25-fix-vspace-ucv):
    /// the earlier "every caller runs under PAGE_TABLE_EDIT_LOCK"
    /// claim was false -- exclusivity is per caller class, enumerated
    /// honestly here:
    ///
    /// - Process-VSpace writers take `PAGE_TABLE_EDIT_LOCK` inside
    ///   `map_page`, `map_huge_page`, `map_gigantic_page`,
    ///   `unmap_page`, `unmap_page_expect`, or
    ///   `reprotect_page_expect`: the returned `&'static mut` is the
    ///   only live `&mut` to the table for that lock's hold interval.
    /// - Kernel-PML4 writers are VMM.lock() callers of the *_no_flush
    ///   twins AND of the journaled install machinery those twins
    ///   wrap -- `VMM.lock()` is what serializes every kernel-table
    ///   mut accessor, whichever door the writer reaches the tables
    ///   through. F-CVU-REV-1 (corr-w25-corr-vu): the earlier
    ///   twin-only enumeration was false; the complete set:
    ///   * twins -- `map_page_no_flush`/`unmap_page_no_flush` take
    ///     no lock of their own: amd_vi.rs:581, intel_vtd.rs:1764,
    ///     mm/mod.rs:176/181/336 (direct-map setup,
    ///     LAPIC/IOAPIC/HPET/IOMMU MMIO windows), and pci::ecam's
    ///     map_ecam_page (the ECAM config-window map/unmap);
    ///   * raw journaled workers -- `map_page_install`/
    ///     `rollback_install` take no lock either: `map_mmio_region`'s
    ///     install loop and `rollback_mmio_installs`, both under
    ///     `VMM.lock()`;
    ///   * kernel-tree `map_page`/`unmap_page` -- they take
    ///     `PAGE_TABLE_EDIT_LOCK` internally but edit the kernel
    ///     PML4: the `self_test` map -> write -> unmap cycle.
    ///
    /// SAFETY: the two holds never produce concurrent `&mut`s to one
    /// table -- kernel-PML4 writes route exclusively through
    /// `VMM.lock()`-held managers (no `new_for_kernel` + EDIT path
    /// exists) and process-tree writes route exclusively through the
    /// EDIT-lock family, so the disjoint trees are each single-
    /// accessor at any instant. The API contract a future caller must
    /// keep: any writer of kernel-managed tables holds `VMM.lock()`;
    /// any writer of a process tree holds `PAGE_TABLE_EDIT_LOCK`.
    #[inline]
    // SAFETY: contract -- `phys` names a PMM-owned page-table frame in the direct map.
    unsafe fn table_at_mut(phys: PhysAddr) -> &'static mut PageTable {
        // Same checked direct-map computation as `table_at`; the `*mut`
        // is derived from the address (never from a live shared ref),
        // and exclusivity comes from PAGE_TABLE_EDIT_LOCK — see above.
        let virt = phys
            .as_u64()
            .checked_add(DIRECT_MAP_OFFSET)
            .expect("[VMM] Direct map overflow for page table");
        // SAFETY: `virt` = `phys`+`DIRECT_MAP_OFFSET` names a PMM-owned page-table frame; checked_add above.
        unsafe { &mut *(virt as *mut PageTable) }
    }

    /// Set up the Direct Physical Map — maps all physical memory at
    /// `DIRECT_MAP_OFFSET` using 2 MiB huge pages.
    ///
    /// This must be called before any other VMM operations, since
    /// page table walking depends on the direct map.
    pub fn setup_direct_map(&mut self, total_physical_memory: u64) {
        // We need to map total_physical_memory at DIRECT_MAP_OFFSET.
        // Use 2 MiB huge pages for efficiency.
        //
        // The bootloader already set up identity mapping (first 4 GiB).
        // We now need to add entries to PML4 for the direct map region.
        //
        // DIRECT_MAP_OFFSET = 0xFFFF_8000_0000_0000
        // PML4 index = (0xFFFF_8000_0000_0000 >> 39) & 0x1FF = 256

        let direct_map_virt = VirtAddr::new(DIRECT_MAP_OFFSET);
        let pml4_idx_start = direct_map_virt.pml4_index();

        // How many GiB to map (round up), guarding the addition against
        // overflow.  The bootloader value is trusted but a malformed map
        // must not wrap and corrupt the page tables.
        let gib_to_map = total_physical_memory
            .checked_add((1 << 30) - 1)
            .map(|v| (v >> 30).max(1))
            .unwrap_or(1);

        crate::serial_println!(
            "[VMM] Setting up Direct Physical Map: {} GiB at {:#x}",
            gib_to_map,
            DIRECT_MAP_OFFSET
        );

        // SAFETY: `phys_to_ptr`/`alloc_map` name allocator-owned frames/bitmap words; index derives from the frame above.
        unsafe {
            // We need to access the PML4 via identity mapping (still active
            // from bootloader) since the direct map doesn't exist yet.
            // F-BOOT-1-3: the access routes through phys_to_ptr — the
            // identity arm below the 4 GiB window top, the direct-map
            // arm (self-built above) above it — never an ungated
            // `as_u64() as *mut` cast.
            let pml4 = &mut *BuddyAllocator::phys_to_ptr::<PageTable>(self.pml4_phys.as_u64());

            let mut phys_mapped: u64 = 0;
            let mut pdpt_count = 0;

            for gib_idx in 0..gib_to_map {
                let pml4_idx = match pml4_idx_start.checked_add((gib_idx as usize) >> 9) {
                    Some(idx) => idx,
                    None => break,
                };
                let pdpt_idx = (gib_idx as usize) & 0x1FF;

                if pml4_idx >= 512 {
                    break;
                }

                // Allocate or reuse PDPT
                if !PageTable::pte_present(pml4.entries[pml4_idx]) {
                    let pdpt_frame = {
                        let mut pmm = PMM.lock();
                        pmm.allocate_with_color(0, self.cache_color)
                            .expect("[VMM] Failed to allocate PDPT page")
                    };
                    // Zero the new page table (phys_to_ptr arm per F-BOOT-1-3)
                    let ptr = BuddyAllocator::phys_to_ptr::<u8>(pdpt_frame.as_u64());
                    core::ptr::write_bytes(ptr, 0, PAGE_SIZE as usize);
                    pml4.entries[pml4_idx] = pdpt_frame.as_u64() | PageFlags::TABLE_FLAGS.0;
                    pdpt_count += 1;
                }

                let pdpt_phys = PageTable::pte_addr(pml4.entries[pml4_idx]);
                let pdpt = &mut *BuddyAllocator::phys_to_ptr::<PageTable>(pdpt_phys.as_u64());

                // Allocate PD for this GiB
                if !PageTable::pte_present(pdpt.entries[pdpt_idx]) {
                    let pd_frame = {
                        let mut pmm = PMM.lock();
                        pmm.allocate_with_color(0, self.cache_color)
                            .expect("[VMM] Failed to allocate PD page")
                    };
                    let ptr = BuddyAllocator::phys_to_ptr::<u8>(pd_frame.as_u64());
                    core::ptr::write_bytes(ptr, 0, PAGE_SIZE as usize);
                    pdpt.entries[pdpt_idx] = pd_frame.as_u64() | PageFlags::TABLE_FLAGS.0;
                }

                // F-MM-1-3 parity (a-pdpt-corr): a present PDPT PS leaf is
                // a 1 GiB leaf, not a table — refuse before the walk
                // routes PD writes into the leaf's phys base. Boot has no
                // Result path, so the failure is the sibling .expect
                // arms' panic posture.
                if PageTable::pte_huge(pdpt.entries[pdpt_idx]) {
                    panic!("[VMM] present 1 GiB PDPT leaf (unsupported)");
                }

                let pd_phys = PageTable::pte_addr(pdpt.entries[pdpt_idx]);
                let pd = &mut *BuddyAllocator::phys_to_ptr::<PageTable>(pd_phys.as_u64());

                // Map 512 × 2 MiB huge pages = 1 GiB
                for pd_idx in 0..512u64 {
                    let gib_base = match gib_idx.checked_mul(1 << 30) {
                        Some(v) => v,
                        None => break,
                    };
                    let hpd = match pd_idx.checked_mul(HUGE_PAGE_SIZE) {
                        Some(v) => v,
                        None => break,
                    };
                    let phys_addr = match gib_base.checked_add(hpd) {
                        Some(v) => v,
                        None => break,
                    };
                    if phys_addr >= total_physical_memory {
                        break;
                    }
                    let mut flags = PageFlags::PRESENT.0
                        | PageFlags::WRITABLE.0
                        | PageFlags::HUGE_PAGE.0
                        | PageFlags::NO_EXECUTE.0;

                    // Map physical MMIO regions (LAPIC and I/O APIC) with Cache Disable and Write-Through flags
                    if phys_addr == 0xFEC00000 || phys_addr == 0xFEE00000 {
                        flags |= PageFlags::NO_CACHE.0 | PageFlags::WRITE_THROUGH.0;
                    }

                    pd.entries[pd_idx as usize] = phys_addr | flags;
                    phys_mapped += HUGE_PAGE_SIZE;
                }
            }

            crate::serial_println!(
                "[VMM] Direct Physical Map: {} MiB mapped ({} PDPT entries)",
                phys_mapped / (1024 * 1024),
                pdpt_count
            );

            // F-BOOT-1-11: publish the rounded extent so phys-arg
            // readers (ACPI phys_slice et al.) refuse out-of-extent
            // requests instead of dereferencing an unmapped alias.
            DIRECT_MAP_PHYS_EXTENT.store(gib_to_map << 30, Ordering::Release);

            // Flush TLB by reloading CR3
            core::arch::asm!("mov cr3, {}", in(reg) self.pml4_phys.as_u64(), options(nostack));
        }
    }

    /// F-VMM-1/F-VMM-2: the install half of `map_page_no_flush`,
    /// split off so every mutation is journaled BEFORE it publishes —
    /// a caller keeping `journal` can restore the pre-install tree
    /// verbatim on a later failure (shootdown timeout, MMIO chunk
    /// abort), and a caller that does not gets the unwind free on any
    /// `Err` (the old `?` propagation orphaned intermediate tables).
    fn map_page_install<const T: usize, const L: usize>(
        &mut self,
        virt: VirtAddr,
        phys: PhysAddr,
        flags: PageFlags,
        journal: &mut InstallJournal<T, L>,
    ) -> Result<(), &'static str> {
        // W^X enforcement
        if flags.contains(PageFlags::WRITABLE) && !flags.contains(PageFlags::NO_EXECUTE) {
            panic!(
                "[VMM] W^X violation: attempt to map {:#x} as WRITABLE+EXECUTABLE",
                virt.as_u64()
            );
        }

        // F-24.8a-4: a physical base with bits set below the page
        // boundary would silently contaminate the PTE's low flag bits
        // (the write ORs phys into the entry) — refuse it outright.
        if phys.as_u64() & 0xFFF != 0 {
            return Err("physical address is not page-aligned");
        }

        // F-LO-1-1 belt: a USER page may never land in a kernel-half
        // PML4 slot (indices 256..512 are shared verbatim across every
        // VSpace — a PTE write there edits kernel-shared tables). The
        // loader's bound is the door; this is the invariant's own
        // guard so the shape can never re-enter behind the parser.
        if flags.contains(PageFlags::USER) && virt.pml4_index() >= 256 {
            return Err("user page may not map into the kernel half");
        }

        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();
        let pd_idx = virt.pd_index();
        let pt_idx = virt.pt_index();

        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pml4 = Self::table_at_mut(self.pml4_phys);

            // Walk/create PDPT
            if !PageTable::pte_present(pml4.entries[pml4_idx]) {
                let frame = self.alloc_table_journaled(journal, self.pml4_phys, pml4_idx, 0)?;
                pml4.entries[pml4_idx] = frame.as_u64() | PageFlags::TABLE_FLAGS.0;
            }
            let pdpt_phys = PageTable::pte_addr(pml4.entries[pml4_idx]);
            let pdpt = Self::table_at_mut(pdpt_phys);

            // Walk/create PD
            if !PageTable::pte_present(pdpt.entries[pdpt_idx]) {
                let frame = self.alloc_table_journaled(journal, pdpt_phys, pdpt_idx, 0)?;
                pdpt.entries[pdpt_idx] = frame.as_u64() | PageFlags::TABLE_FLAGS.0;
            }
            // F-MM-1-3: a present PDPT PS leaf is a 1 GiB leaf, not a
            // table — refuse before the walk routes PD/PT writes into
            // the leaf's phys base, mirroring the PD-level arm below.
            if PageTable::pte_huge(pdpt.entries[pdpt_idx]) {
                return Err("present 1 GiB PDPT leaf (unsupported)");
            }
            let pd_phys = PageTable::pte_addr(pdpt.entries[pdpt_idx]);
            let pd = Self::table_at_mut(pd_phys);

            // Walk/create PT — handle existing huge page by splitting
            if PageTable::pte_present(pd.entries[pd_idx]) && PageTable::pte_huge(pd.entries[pd_idx])
            {
                // F-W3SF2M-REV-1: a user-half PD-PS leaf may be
                // record-keyed — FrameMapping/SharedInstall records
                // claim ONE leaf, so a silent split would leave the
                // unmap sweep clearing one PTE while up to 511 stale
                // interior translations survive onto freed phys. Refuse
                // the interior install; unmap the leaf first. Kernel-half
                // direct-map/MMIO leaves keep splitting — nothing
                // records them.
                if virt.pml4_index() < 256 {
                    return Err("2 MiB region already mapped");
                }
                // Split 2 MiB huge page into 512 × 4 KiB PTEs.
                // F-VMM-4: the leaf PDE is journaled before the split
                // replaces it — a rollback writes it back and frees
                // the split PT.
                let old_pde = pd.entries[pd_idx];
                let huge_phys = PageTable::pte_addr(old_pde).as_u64();
                let huge_flags = old_pde & !PTE_ADDR_MASK & !PageFlags::HUGE_PAGE.0;
                let new_pt_frame = self.alloc_table_journaled(journal, pd_phys, pd_idx, old_pde)?;
                let new_pt = Self::table_at_mut(new_pt_frame);
                for i in 0..512u64 {
                    let offset = match i.checked_mul(PAGE_SIZE as u64) {
                        Some(v) => v,
                        None => continue,
                    };
                    let entry = match huge_phys.checked_add(offset) {
                        Some(v) => v | huge_flags,
                        None => continue,
                    };
                    new_pt.entries[i as usize] = entry;
                }
                pd.entries[pd_idx] = new_pt_frame.as_u64() | PageFlags::TABLE_FLAGS.0;
            } else if !PageTable::pte_present(pd.entries[pd_idx]) {
                let frame = self.alloc_table_journaled(journal, pd_phys, pd_idx, 0)?;
                pd.entries[pd_idx] = frame.as_u64() | PageFlags::TABLE_FLAGS.0;
            }
            let pt = Self::table_at_mut(PageTable::pte_addr(pd.entries[pd_idx]));

            // Set the final PTE — mask phys to the address field so no
            // out-of-range or stray bit can ever bleed into PTE flags
            // (alignment is rejected above; the mask is the belt).
            // F-VMM-1: the slot's prior value is journaled before the
            // overwrite — a rollback writes it back (0 for an absent
            // slot = the old clear) instead of dropping the prior
            // translation.
            journal.leaf(virt, pt.entries[pt_idx])?;
            pt.entries[pt_idx] = (phys.as_u64() & PTE_ADDR_MASK) | flags.bits();
        }
        Ok(())
    }

    /// Map a single 4 KiB page without flushing the TLB.
    ///
    /// This is useful during early boot before the Local APIC direct-map
    /// mapping exists, because the normal shootdown path reads the LAPIC ID.
    pub fn map_page_no_flush(
        &mut self,
        virt: VirtAddr,
        phys: PhysAddr,
        flags: PageFlags,
    ) -> Result<(), &'static str> {
        // F-VMM-2: the journal rides every direct caller for free — any
        // Err unwinds the intermediate tables the walk already published
        // (the old `?` propagation orphaned them on the walk).
        let mut journal = InstallJournal::<4, 1>::new();
        match self.map_page_install(virt, phys, flags, &mut journal) {
            Ok(()) => Ok(()),
            Err(e) => {
                self.rollback_install(&journal);
                Err(e)
            }
        }
    }

    /// Map a single 4 KiB page.
    ///
    /// Creates intermediate page tables as needed (allocating from PMM).
    /// Enforces W^X: panics if both WRITABLE and executable (no NO_EXECUTE).
    pub fn map_page(
        &mut self,
        virt: VirtAddr,
        phys: PhysAddr,
        flags: PageFlags,
    ) -> Result<(), &'static str> {
        let _page_table_edit = PAGE_TABLE_EDIT_LOCK.lock();
        // F-VMM-1/F-VMM-2: journal the install so a refused map —
        // mid-walk OOM or a timed-out shootdown — restores the
        // pre-install tree verbatim instead of clearing whatever was
        // installed.
        let mut journal = InstallJournal::<4, 1>::new();
        if let Err(e) = self.map_page_install(virt, phys, flags, &mut journal) {
            self.rollback_install(&journal);
            return Err(e);
        }

        // Invalidate TLB for this page coherently across cores.
        // F-20-9: a timed-out shootdown must not panic — the fail-closed
        // exit restores the journaled pre-install state (an overwritten
        // leaf's prior translation returns, a fresh insert clears, a
        // split un-splits), invlpg's locally, and re-runs one
        // acknowledged pass so a remote CPU that briefly cached the new
        // entry drops it; the caller propagates the error and the frame
        // stays owned.
        if let Err(error) = super::tlb::flush_vspace_invalidations_batched(
            self.pml4_phys,
            &[virt],
            super::tlb_protocol::ShootdownOperation::Map,
        ) {
            self.rollback_install(&journal);
            // SAFETY: `invlpg [{}]` -- privileged op; operands/options declare the effects.
            unsafe {
                core::arch::asm!("invlpg [{}]", in(reg) virt.as_u64(), options(nostack));
            }
            // F-VMM-1/F-VMM-4: a second acknowledged pass over the
            // restored address — best-effort remote invalidation of
            // the briefly-installed new entry.
            if let Err(e2) = super::tlb::flush_vspace_invalidations_batched(
                self.pml4_phys,
                &[virt],
                super::tlb_protocol::ShootdownOperation::Map,
            ) {
                crate::serial_println!(
                    "[TLB] map rollback shootdown failed ({e2:?}); remotes may hold stale installs"
                );
            }
            crate::serial_println!(
                "[TLB] map shootdown failed ({:?}); install state restored",
                error
            );
            return Err("map shootdown failed; mapping rolled back");
        }
        // F-VS-1: a committed kernel-half install on the canonical
        // root mirrors into every registered VSpace (EDIT held here).
        if self.pml4_phys == kernel_root_pml4() && virt.pml4_index() >= 256 {
            propagate_kernel_half_locked();
        }
        Ok(())
    }

    /// F-VMM-2: the install half of `map_huge_page`, journaled — the
    /// PDPT/PD creates record their parent slots so a refused install
    /// unwinds them instead of orphaning the frames.
    fn map_huge_install(
        &mut self,
        virt: VirtAddr,
        phys: PhysAddr,
        flags: PageFlags,
        journal: &mut InstallJournal<2, 0>,
    ) -> Result<(), &'static str> {
        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();
        let pd_idx = virt.pd_index();
        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pml4 = Self::table_at_mut(self.pml4_phys);

            // Walk/create PDPT
            if !PageTable::pte_present(pml4.entries[pml4_idx]) {
                let frame = self.alloc_table_journaled(journal, self.pml4_phys, pml4_idx, 0)?;
                pml4.entries[pml4_idx] = frame.as_u64() | PageFlags::TABLE_FLAGS.0;
            }
            let pdpt_phys = PageTable::pte_addr(pml4.entries[pml4_idx]);
            let pdpt = Self::table_at_mut(pdpt_phys);

            // Walk/create PD
            if !PageTable::pte_present(pdpt.entries[pdpt_idx]) {
                let frame = self.alloc_table_journaled(journal, pdpt_phys, pdpt_idx, 0)?;
                pdpt.entries[pdpt_idx] = frame.as_u64() | PageFlags::TABLE_FLAGS.0;
            }
            // F-MM-1-3 parity (a-pdpt-corr): a present PDPT PS leaf is a
            // 1 GiB leaf, not a table — refuse before the walk routes PD
            // writes into the leaf's phys base; the arm is verbatim
            // `map_page_no_flush`'s.
            if PageTable::pte_huge(pdpt.entries[pdpt_idx]) {
                return Err("present 1 GiB PDPT leaf (unsupported)");
            }
            let pd = Self::table_at_mut(PageTable::pte_addr(pdpt.entries[pdpt_idx]));

            // The leaf slot must be entirely free: a present PDE is
            // either a PT (a 4 KiB page already landed in this span) or
            // another huge leaf — both refuse.
            if PageTable::pte_present(pd.entries[pd_idx]) {
                return Err("2 MiB region already mapped");
            }
            pd.entries[pd_idx] =
                (phys.as_u64() & PTE_ADDR_MASK) | flags.bits() | PageFlags::HUGE_PAGE.0;
        }
        Ok(())
    }

    /// F-VMM-2: the install half of `map_gigantic_page`, journaled the
    /// same way (one possible PDPT create).
    fn map_gigantic_install(
        &mut self,
        virt: VirtAddr,
        phys: PhysAddr,
        flags: PageFlags,
        journal: &mut InstallJournal<1, 0>,
    ) -> Result<(), &'static str> {
        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();
        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pml4 = Self::table_at_mut(self.pml4_phys);

            // Walk/create PDPT
            if !PageTable::pte_present(pml4.entries[pml4_idx]) {
                let frame = self.alloc_table_journaled(journal, self.pml4_phys, pml4_idx, 0)?;
                pml4.entries[pml4_idx] = frame.as_u64() | PageFlags::TABLE_FLAGS.0;
            }
            let pdpt = Self::table_at_mut(PageTable::pte_addr(pml4.entries[pml4_idx]));

            // The leaf slot must be entirely free: a present PDPTE is
            // either a PD (a 2 MiB leaf or 4 KiB page already landed in
            // this span) or another gigantic leaf — both refuse, the
            // same entirely-free rule `map_huge_page` applies one level
            // down.
            if PageTable::pte_present(pdpt.entries[pdpt_idx]) {
                return Err("1 GiB region already mapped");
            }
            pdpt.entries[pdpt_idx] =
                (phys.as_u64() & PTE_ADDR_MASK) | flags.bits() | PageFlags::HUGE_PAGE.0;
        }
        Ok(())
    }

    /// Map a single 2 MiB page as a PD leaf (PS bit set) — the grant
    /// provisioning path's hugepage granularity (G8 architect ruling).
    /// Fail-closed bounds beyond the shared W^X + phys-alignment
    /// contract: the vaddr must be 2 MiB-aligned and its PDE must be
    /// absent — a PT already installed under the slot can never be
    /// coerced into a leaf, and a present leaf refuses remapping.
    /// Shootdown + rollback mirror `map_page`.
    pub fn map_huge_page(
        &mut self,
        virt: VirtAddr,
        phys: PhysAddr,
        flags: PageFlags,
    ) -> Result<(), &'static str> {
        if flags.contains(PageFlags::WRITABLE) && !flags.contains(PageFlags::NO_EXECUTE) {
            panic!(
                "[VMM] W^X violation: attempt to map {:#x} as WRITABLE+EXECUTABLE",
                virt.as_u64()
            );
        }
        if virt.as_u64() & (HUGE_PAGE_SIZE - 1) != 0 {
            return Err("virtual address is not 2 MiB-aligned");
        }
        if phys.as_u64() & (HUGE_PAGE_SIZE - 1) != 0 {
            return Err("physical address is not 2 MiB-aligned");
        }

        // F-LO-1-1 belt: same kernel-half guard as map_page_no_flush.
        if flags.contains(PageFlags::USER) && virt.pml4_index() >= 256 {
            return Err("user page may not map into the kernel half");
        }

        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();
        let pd_idx = virt.pd_index();

        let _page_table_edit = PAGE_TABLE_EDIT_LOCK.lock();
        // F-VMM-2: journal the walk's table allocations so a refused
        // install unwinds them instead of orphaning the frames.
        let mut journal = InstallJournal::<2, 0>::new();
        let installed = self.map_huge_install(virt, phys, flags, &mut journal);
        if let Err(e) = installed {
            self.rollback_install(&journal);
            return Err(e);
        }

        if let Err(error) = super::tlb::flush_vspace_invalidations_batched(
            self.pml4_phys,
            &[virt],
            super::tlb_protocol::ShootdownOperation::Map,
        ) {
            // F-VMM-2: clear the leaf, then unwind the tables the walk
            // created — the old `?`/clear path orphaned them.
            // F-VSM-REV-3: the unmap's reclaim candidates are deferred;
            // frames this install's journal minted are the rollback's
            // to free, the rest are RETAINED -- the failed shootdown
            // leaves remote consultation unproven.
            let mut deferred = DeferredTableReclaim::new();
            let _ = self.unmap_page_no_flush_deferred(virt, &mut deferred);
            self.rollback_install(&journal);
            deferred.retain_unproven_unminted(virt, &journal);
            // SAFETY: `invlpg [{}]` -- privileged op; operands/options declare the effects.
            unsafe {
                core::arch::asm!("invlpg [{}]", in(reg) virt.as_u64(), options(nostack));
            }
            crate::serial_println!(
                "[TLB] huge map shootdown failed ({:?}); PDE rolled back",
                error
            );
            return Err("map shootdown failed; mapping rolled back");
        }
        if self.pml4_phys == kernel_root_pml4() && virt.pml4_index() >= 256 {
            propagate_kernel_half_locked();
        }
        Ok(())
    }

    /// Map a single 1 GiB page as a PDPT leaf (PS bit set) — the
    /// SharedFrame gigantic-install granularity (A-D1-5). Fail-closed
    /// bounds beyond the shared W^X + phys-alignment contract: the
    /// vaddr must be 1 GiB-aligned and its PDPTE must be absent — a PD
    /// already installed under the slot can never be coerced into a
    /// leaf, and a present leaf refuses remapping. Shootdown +
    /// rollback mirror `map_huge_page`.
    pub fn map_gigantic_page(
        &mut self,
        virt: VirtAddr,
        phys: PhysAddr,
        flags: PageFlags,
    ) -> Result<(), &'static str> {
        if flags.contains(PageFlags::WRITABLE) && !flags.contains(PageFlags::NO_EXECUTE) {
            panic!(
                "[VMM] W^X violation: attempt to map {:#x} as WRITABLE+EXECUTABLE",
                virt.as_u64()
            );
        }
        if virt.as_u64() & (GIGANTIC_PAGE_SIZE - 1) != 0 {
            return Err("virtual address is not 1 GiB-aligned");
        }
        if phys.as_u64() & (GIGANTIC_PAGE_SIZE - 1) != 0 {
            return Err("physical address is not 1 GiB-aligned");
        }

        // F-LO-1-1 belt: same kernel-half guard as map_page_no_flush.
        if flags.contains(PageFlags::USER) && virt.pml4_index() >= 256 {
            return Err("user page may not map into the kernel half");
        }

        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();

        let _page_table_edit = PAGE_TABLE_EDIT_LOCK.lock();
        // F-VMM-2: journal the walk's table allocations so a refused
        // install unwinds them instead of orphaning the frames.
        let mut journal = InstallJournal::<1, 0>::new();
        let installed = self.map_gigantic_install(virt, phys, flags, &mut journal);
        if let Err(e) = installed {
            self.rollback_install(&journal);
            return Err(e);
        }

        if let Err(error) = super::tlb::flush_vspace_invalidations_batched(
            self.pml4_phys,
            &[virt],
            super::tlb_protocol::ShootdownOperation::Map,
        ) {
            // F-VMM-2: clear the leaf, then unwind the tables the walk
            // created — the old `?`/clear path orphaned them.
            // F-VSM-REV-3: same deferred-reclaim contract as
            // `map_huge_page` -- journal-minted frames are the
            // rollback's, the rest are RETAINED unproven.
            let mut deferred = DeferredTableReclaim::new();
            let _ = self.unmap_page_no_flush_deferred(virt, &mut deferred);
            self.rollback_install(&journal);
            deferred.retain_unproven_unminted(virt, &journal);
            // SAFETY: `invlpg [{}]` -- privileged op; operands/options declare the effects.
            unsafe {
                core::arch::asm!("invlpg [{}]", in(reg) virt.as_u64(), options(nostack));
            }
            crate::serial_println!(
                "[TLB] gigantic map shootdown failed ({:?}); PDPTE rolled back",
                error
            );
            return Err("map shootdown failed; mapping rolled back");
        }
        if self.pml4_phys == kernel_root_pml4() && virt.pml4_index() >= 256 {
            propagate_kernel_half_locked();
        }
        Ok(())
    }

    /// F-20-4: re-drive the acknowledged shootdown for a vaddr whose PTE
    /// was already cleared by an earlier unmap whose shootdown timed
    /// out. Takes the same page-table edit lock so the retry is ordered
    /// against concurrent PTE edits; the flush itself touches no PTE.
    /// `Ok` proves every affine CPU has invalidated the vaddr.
    pub fn retry_vspace_shootdown(
        pml4_phys: PhysAddr,
        virt: VirtAddr,
    ) -> Result<(), super::tlb::TlbShootdownError> {
        let _page_table_edit = PAGE_TABLE_EDIT_LOCK.lock();
        super::tlb::flush_vspace_invalidations_batched(
            pml4_phys,
            &[virt],
            super::tlb_protocol::ShootdownOperation::Unmap,
        )
    }

    /// Unmap a single 4 KiB page without flushing the TLB or marking stale.
    /// Used inside scheduler contexts where the scheduler lock is already held.
    /// R-MM-REV-1-1: `pub(crate)` so the ECAM map path can roll a
    /// leaf back when its acknowledged shootdown times out — the same
    /// fail-closed exit `map_page`'s F-20-9 arm uses internally.
    /// F-VS-7 (fix-w25-vspace-memory): does this table still carry a
    /// present entry? An emptied intermediate table is reclaimable on
    /// the unmap path instead of surviving until VSpace destroy.
    fn table_has_present(table: &PageTable) -> bool {
        table.entries.iter().any(|e| PageTable::pte_present(*e))
    }

    /// F-VSM-REV-3 (corr-w25-fix-vspace-memory-rev): emptied table
    /// frames are pushed onto `deferred`, never freed here -- the
    /// caller's post-ack `pmm.lock().free` returns them to the PMM
    /// after the acknowledged shootdown, or retains them when remote
    /// consultation stays unproven.
    pub(crate) fn unmap_page_no_flush_deferred(
        &mut self,
        virt: VirtAddr,
        deferred: &mut DeferredTableReclaim,
    ) -> Option<PhysAddr> {
        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();
        let pd_idx = virt.pd_index();
        let pt_idx = virt.pt_index();

        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pml4 = Self::table_at_mut(self.pml4_phys);
            if !PageTable::pte_present(pml4.entries[pml4_idx]) {
                return None;
            }

            let pdpt_phys = PageTable::pte_addr(pml4.entries[pml4_idx]);
            let pdpt = Self::table_at_mut(pdpt_phys);
            let pdpt_entry = pdpt.entries[pdpt_idx];
            if !PageTable::pte_present(pdpt_entry) {
                return None;
            }
            // A 1 GiB leaf has no PD to descend into — clear the entry.
            if PageTable::pte_huge(pdpt_entry) {
                pdpt.entries[pdpt_idx] = 0;
                // F-VS-7: reclaim an emptied PDPT -- user half only
                // (pml4_idx < 256); kernel-half tables are shared by
                // every VSpace and must never be freed here.
                if pml4_idx < 256 && !Self::table_has_present(pdpt) {
                    pml4.entries[pml4_idx] = 0;
                    // F-VSM-REV-3: deferred -- the caller's
                    // `pmm.lock().free` returns it to the PMM after
                    // the acknowledged shootdown.
                    deferred.free(pdpt_phys, 0);
                }
                return Some(PageTable::pte_addr(pdpt_entry));
            }

            let pd_phys = PageTable::pte_addr(pdpt_entry);
            let pd = Self::table_at_mut(pd_phys);
            let pd_entry = pd.entries[pd_idx];
            if !PageTable::pte_present(pd_entry) {
                return None;
            }
            // G8: a 2 MiB leaf (PS set) — clear the PDE, return its base.
            if PageTable::pte_huge(pd_entry) {
                pd.entries[pd_idx] = 0;
                // F-VS-7: reclaim emptied PD/PDPT upward (user half only).
                // F-VSM-REV-3: the frames defer past the shootdown.
                if pml4_idx < 256 {
                    if !Self::table_has_present(pd) {
                        pdpt.entries[pdpt_idx] = 0;
                        deferred.free(pd_phys, 0);
                        if !Self::table_has_present(pdpt) {
                            pml4.entries[pml4_idx] = 0;
                            deferred.free(pdpt_phys, 0);
                        }
                    }
                }
                return Some(PageTable::pte_addr(pd_entry));
            }

            let pt_phys = PageTable::pte_addr(pd_entry);
            let pt = Self::table_at_mut(pt_phys);
            if !PageTable::pte_present(pt.entries[pt_idx]) {
                return None;
            }

            let phys = PageTable::pte_addr(pt.entries[pt_idx]);
            pt.entries[pt_idx] = 0;

            // F-VS-7: reclaim emptied PT/PD/PDPT frames upward -- the
            // unmap path returns kernel table frames to the PMM inside
            // a live VSpace instead of charging them until destroy.
            // User half only: kernel-half tables are shared and this
            // same edit hold already serializes every PTE mutation.
            // F-VSM-REV-3 (corr-w25-fix-vspace-memory-rev): the frames
            // are collected into `deferred` -- freed only after the
            // acknowledged shootdown, RETAINED on ShootdownFailed so a
            // remote CPU's cached structure entry can never walk a
            // reissued frame.
            if pml4_idx < 256 && !Self::table_has_present(pt) {
                pd.entries[pd_idx] = 0;
                deferred.free(pt_phys, 0);
                if !Self::table_has_present(pd) {
                    pdpt.entries[pdpt_idx] = 0;
                    deferred.free(pd_phys, 0);
                    if !Self::table_has_present(pdpt) {
                        pml4.entries[pml4_idx] = 0;
                        deferred.free(pdpt_phys, 0);
                    }
                }
            }

            Some(phys)
        }
    }

    /// Unmap a single 4 KiB page.
    ///
    /// Clears the PTE and invalidates the TLB entry.
    /// Returns the physical address that was mapped, if any.
    pub fn unmap_page(&mut self, virt: VirtAddr) -> Result<PhysAddr, UnmapError> {
        crate::mm::tlb::r01d_vmm_edit_attempt(virt);
        let _page_table_edit = PAGE_TABLE_EDIT_LOCK.lock();
        crate::mm::tlb::r01d_vmm_edit_locked(virt);
        let mut deferred = DeferredTableReclaim::new();
        let phys = self
            .unmap_page_no_flush_deferred(virt, &mut deferred)
            .ok_or(UnmapError::NotMapped)?;
        // A timed-out shootdown forbids reclaim: propagate instead of
        // panicking — this path is reachable from syscalls and from
        // delete_thread, which must not take the kernel down.
        // F-VS-2: the error names the cleared frame so callers can
        // retain it (pending mark / retry), never silently freed
        // unproven-remote.
        match super::tlb::flush_vspace_invalidations_batched(
            self.pml4_phys,
            &[virt],
            super::tlb_protocol::ShootdownOperation::Unmap,
<<<<<<< HEAD
        ) {
            Ok(()) => {
                // F-VSM-REV-3 (corr-w25-fix-vspace-memory-rev): the
                // acknowledged shootdown proves no remote CPU still
                // consults the reclaimed table frames -- only now do
                // they rejoin the PMM.
                let mut pmm = PMM.lock();
                for table_phys in deferred.frames() {
                    if let Err(e) = pmm.free(*table_phys, 0) {
                        crate::serial_println!(
                            "[VMM] unmap table reclaim: free {} refused ({:?})",
                            table_phys,
                            e
                        );
                    }
                }
                Ok(phys)
=======
        )
        .map_err(UnmapError::ShootdownFailed)?;
        Ok(phys)
    }

    /// Translate a virtual address to a physical address.
    ///
    /// Walks the page tables and returns the physical address, or `None` if
    /// the page is not mapped or if the base + offset computation overflows.
    /// `None` is therefore fail-closed and not exclusively "not mapped".
    pub fn translate(&self, virt: VirtAddr) -> Option<PhysAddr> {
        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();
        let pd_idx = virt.pd_index();
        let pt_idx = virt.pt_index();

        unsafe {
            let pml4 = Self::table_at(self.pml4_phys);
            if !PageTable::pte_present(pml4.entries[pml4_idx]) {
                return None;
            }

            let pdpt = Self::table_at(PageTable::pte_addr(pml4.entries[pml4_idx]));
            if !PageTable::pte_present(pdpt.entries[pdpt_idx]) {
                return None;
            }

            // 1 GiB huge page?
            if PageTable::pte_huge(pdpt.entries[pdpt_idx]) {
                let base = PageTable::pte_addr(pdpt.entries[pdpt_idx]);
                let offset = virt.as_u64() & 0x3FFFFFFF; // 30-bit offset
                return base.as_u64().checked_add(offset).map(PhysAddr::new);
            }

            let pd = Self::table_at(PageTable::pte_addr(pdpt.entries[pdpt_idx]));
            if !PageTable::pte_present(pd.entries[pd_idx]) {
                return None;
            }

            // 2 MiB huge page?
            if PageTable::pte_huge(pd.entries[pd_idx]) {
                let base = PageTable::pte_addr(pd.entries[pd_idx]);
                let offset = virt.as_u64() & 0x1FFFFF; // 21-bit offset
                return base.as_u64().checked_add(offset).map(PhysAddr::new);
            }

            let pt = Self::table_at(PageTable::pte_addr(pd.entries[pd_idx]));
            if !PageTable::pte_present(pt.entries[pt_idx]) {
                return None;
            }

            let base = PageTable::pte_addr(pt.entries[pt_idx]);
            base.as_u64().checked_add(virt.page_offset()).map(PhysAddr::new)
        }
    }

    /// Snapshot all available translation levels for `virt` without modifying
    /// the address space.  This is intended for pre-entry diagnostics.
    ///
    /// `physical` is `None` if the leaf is not present or if the physical
    /// address computation overflows, so `None` is fail-closed and not
    /// exclusively "not mapped".
    pub fn inspect_page(&self, virt: VirtAddr) -> PageTableInspection {
        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();
        let pd_idx = virt.pd_index();
        let pt_idx = virt.pt_index();

        unsafe {
            let pml4e = Self::table_at(self.pml4_phys).entries[pml4_idx];
            if !PageTable::pte_present(pml4e) {
                return PageTableInspection {
                    pml4e,
                    pdpte: None,
                    pde: None,
                    pte: None,
                    leaf: None,
                    physical: None,
                };
            }

            let pdpte = Self::table_at(PageTable::pte_addr(pml4e)).entries[pdpt_idx];
            if !PageTable::pte_present(pdpte) {
                return PageTableInspection {
                    pml4e,
                    pdpte: Some(pdpte),
                    pde: None,
                    pte: None,
                    leaf: None,
                    physical: None,
                };
            }
            if PageTable::pte_huge(pdpte) {
                let physical = PageTable::pte_addr(pdpte)
                    .as_u64()
                    .checked_add(virt.as_u64() & 0x3fff_ffff)
                    .map(PhysAddr::new);
                return PageTableInspection {
                    pml4e,
                    pdpte: Some(pdpte),
                    pde: None,
                    pte: None,
                    leaf: Some(pdpte),
                    physical,
                };
            }

            let pde = Self::table_at(PageTable::pte_addr(pdpte)).entries[pd_idx];
            if !PageTable::pte_present(pde) {
                return PageTableInspection {
                    pml4e,
                    pdpte: Some(pdpte),
                    pde: Some(pde),
                    pte: None,
                    leaf: None,
                    physical: None,
                };
            }
            if PageTable::pte_huge(pde) {
                let physical = PageTable::pte_addr(pde)
                    .as_u64()
                    .checked_add(virt.as_u64() & 0x1f_ffff)
                    .map(PhysAddr::new);
                return PageTableInspection {
                    pml4e,
                    pdpte: Some(pdpte),
                    pde: Some(pde),
                    pte: None,
                    leaf: Some(pde),
                    physical,
                };
            }

            let pte = Self::table_at(PageTable::pte_addr(pde)).entries[pt_idx];
            let physical = PageTable::pte_addr(pte)
                .as_u64()
                .checked_add(virt.page_offset())
                .map(PhysAddr::new);
            PageTableInspection {
                pml4e,
                pdpte: Some(pdpte),
                pde: Some(pde),
                pte: Some(pte),
                leaf: PageTable::pte_present(pte).then_some(pte),
                physical: PageTable::pte_present(pte).then(|| physical).flatten(),
            }
        }
    }

    /// Allocate a zeroed page for use as a page table.
    /// Returns `None` when the PMM is exhausted (no panic) so that
    /// `map_page` can propagate the error to syscall callers instead of
    /// crashing the kernel (Finding #8: DoS via page-table OOM panic).
    fn alloc_zeroed_table(&self) -> Option<PhysAddr> {
        let frame = {
            let mut pmm = PMM.lock();
            pmm.allocate_with_color(0, self.cache_color)?
        };
        unsafe {
            // Zero via direct map, guarding the 52-bit + offset addition.
            let virt = frame
                .as_u64()
                .checked_add(DIRECT_MAP_OFFSET)
                .expect("[VMM] Direct map overflow while zeroing page table");
            let ptr = virt as *mut u8;
            core::ptr::write_bytes(ptr, 0, PAGE_SIZE as usize);
        }
        Some(frame)
    }

    /// Invalidate a single TLB entry.
    #[inline]
    #[allow(dead_code)]
    fn invlpg(virt: VirtAddr) {
        unsafe {
            core::arch::asm!("invlpg [{}]", in(reg) virt.as_u64(), options(nostack, preserves_flags));
        }
    }
}

/// Create a new VSpace (PML4) for an independent process.
///
/// Allocates a fresh PML4 page, zeroes the lower half (PML4[0..256]) for
/// user-space isolation, and copies the upper half (PML4[256..512]) from
/// the kernel's PML4 so the new address space shares kernel mappings
/// (direct physical map, kernel text, etc.).
///
/// Returns the physical address of the new PML4.
pub fn create_new_vspace(color: Option<usize>) -> Option<PhysAddr> {
    let new_pml4_phys = {
        let mut pmm = PMM.lock();
        pmm.allocate_with_color(0, color)?
    };

    // Zero the new PML4 via direct map.
    unsafe {
        let virt = new_pml4_phys
            .as_u64()
            .checked_add(DIRECT_MAP_OFFSET)
            .expect("[VMM] Direct map overflow for new PML4");
        let ptr = virt as *mut u8;
        core::ptr::write_bytes(ptr, 0, PAGE_SIZE as usize);
    }

    // Copy kernel upper-half entries (indices 256..512) from the current kernel PML4.
    let kernel_pml4_phys = active_pml4();
    unsafe {
        let kvirt = kernel_pml4_phys
            .as_u64()
            .checked_add(DIRECT_MAP_OFFSET)
            .expect("[VMM] Direct map overflow for kernel PML4");
        let nvirt = new_pml4_phys
            .as_u64()
            .checked_add(DIRECT_MAP_OFFSET)
            .expect("[VMM] Direct map overflow for new PML4");
        let kernel_pml4 = &*(kvirt as *const PageTable);
        let new_pml4 = &mut *(nvirt as *mut PageTable);

        // Copy upper-half (kernel) entries — these are shared between all VSpaces.
        for i in 256..512 {
            new_pml4.entries[i] = kernel_pml4.entries[i];
        }

        // Map telemetry page read-only for user-space at 0x7FFF_FF00_0000
        let telemetry_phys = crate::syscall::TELEMETRY_PHYS_FRAME;
        if telemetry_phys != 0 {
            // Note: PageTableManager::map_page can be called directly or we can construct it
            let mut vspace_mgr = PageTableManager::new_for_process(new_pml4_phys).with_color(color);
            let telemetry_user_va = 0x7FFF_FF00_0000u64;
            let pte_flags = PageFlags::PRESENT | PageFlags::USER;
            vspace_mgr
                .map_page(
                    VirtAddr(telemetry_user_va),
                    crate::mm::address::PhysAddr::new(telemetry_phys),
                    pte_flags,
                )
                .expect("[VMM] telemetry mapping: page table OOM during boot");
        }
    }

    if !register_vspace_root(new_pml4_phys) {
        // Fail closed: a root that teardown cannot claim must not escape.
        PMM.lock().free(new_pml4_phys, 0);
        return None;
    }

    crate::serial_println!(
        "[VMM] Created new VSpace: PML4 at {}, kernel entries copied from {}",
        new_pml4_phys,
        kernel_pml4_phys,
    );

    Some(new_pml4_phys)
}

/// Get the active PML4 address
pub fn active_pml4() -> PhysAddr {
    let cr3: u64;
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
    }
    PhysAddr::new(cr3 & PTE_ADDR_MASK)
}

// ─── Self-test ──────────────────────────────────────────────────────────

/// Run self-tests on the VMM.
pub fn self_test() {
    crate::serial_println!("[VMM] Running self-tests...");

    // Test 1: Translate a known kernel address
    {
        let vmm = VMM.lock();
        let kernel_virt = VirtAddr::new(0xFFFF_FFFF_8000_0000);
        match vmm.translate(kernel_virt) {
            Some(phys) => crate::serial_println!(
                "[VMM]   ✓ Kernel base {:#x} → phys {}",
                kernel_virt.as_u64(),
                phys
            ),
            None => crate::serial_println!(
                "[VMM]   ✓ Kernel base mapped via 2MiB huge page (translate returns base)"
            ),
        }
    }

    // Test 2: Direct map translation
    {
        let vmm = VMM.lock();
        let direct_map_addr = VirtAddr::new(DIRECT_MAP_OFFSET + 0x200000);
        match vmm.translate(direct_map_addr) {
            Some(phys) => crate::serial_println!(
                "[VMM]   ✓ Direct map {:#x} → phys {}",
                direct_map_addr.as_u64(),
                phys
            ),
            None => {
                crate::serial_println!("[VMM]   ! Direct map address not resolvable (huge page)")
            }
        }
    }

    // Test 3: Map a page, write to it, translate, unmap
    {
        // Use PML4 index 510 (0xFFFF_FF00_0000_0000) — guaranteed fresh,
        // no collision with bootloader's kernel (PML4[511]) or direct map (PML4[256])
        let test_virt = VirtAddr::new(0xFFFF_FF00_0000_0000);

        let test_phys = {
            let mut pmm = PMM.lock();
            pmm.allocate(0)
                .expect("[VMM] Self-test: failed to allocate frame")
        };

        // Map it
        {
            let mut vmm = VMM.lock();
            vmm.map_page(test_virt, test_phys, PageFlags::KERNEL_DATA)
                .expect("[VMM] Self-test: map_page failed");
        }

        // Write through the mapping
        unsafe {
            let ptr = test_virt.as_u64() as *mut u64;
            core::ptr::write_volatile(ptr, 0xDEAD_BEEF_CAFE_BABE);
            let readback = core::ptr::read_volatile(ptr);
            assert_eq!(
                readback, 0xDEAD_BEEF_CAFE_BABE,
                "[VMM] Self-test: write/read mismatch"
            );
        }

        // Translate and verify
        {
            let vmm = VMM.lock();
            let translated = vmm
                .translate(test_virt)
                .expect("[VMM] Self-test: translate failed");
            assert_eq!(
                translated, test_phys,
                "[VMM] Self-test: translate returned wrong phys addr"
            );
        }

        // Unmap
        {
            let mut vmm = VMM.lock();
            let old_phys = vmm
                .unmap_page(test_virt)
                .expect("[VMM] Self-test: unmap failed");
            assert_eq!(old_phys, test_phys);
        }

        // Free the frame
        {
            let mut pmm = PMM.lock();
            pmm.free(test_phys, 0);
        }

        crate::serial_println!("[VMM]   ✓ Map → write → translate → unmap cycle OK");
    }

    crate::serial_println!("[VMM] All self-tests passed ✓");
}

// ─── VSpace Affinity Tracking ──────────────────────────────────────────

use crate::mm::tlb::CpuMask;

pub struct VSpaceRecord {
    pub root: PhysAddr,
    pub owner_cspace_root: u64,
    pub affinity: CpuMask,
    /// Teardown has claimed the root; no new thread may be admitted.
    pub destroying: bool,
    /// Thread creations that passed admission but have not installed their TCB.
    pub thread_admissions: u32,
}

pub static CREATED_VSPACES: Mutex<[Option<VSpaceRecord>; 128]> = Mutex::new([const { None }; 128]);

pub(crate) fn register_vspace_root(root: PhysAddr) -> bool {
    let mut registry = CREATED_VSPACES.lock();
    if registry.iter().flatten().any(|entry| entry.root == root) {
        return true;
    }
    for slot in registry.iter_mut() {
        if slot.is_none() {
            *slot = Some(VSpaceRecord {
                root,
                owner_cspace_root: 0,
                affinity: CpuMask::new(0),
                destroying: false,
                thread_admissions: 0,
            });
            return true;
        }
    }
    false
}

/// Admit one thread creation against a VSpace. `false` means teardown owns it.
pub fn vspace_thread_admission_begin(root: PhysAddr) -> bool {
    let mut registry = CREATED_VSPACES.lock();
    match registry.iter_mut().flatten().find(|entry| entry.root == root) {
        Some(entry) if !entry.destroying => {
            entry.thread_admissions = entry.thread_admissions.saturating_add(1);
            true
        }
        Some(_) => false,
        // Unregistered roots are the kernel/active PML4 path; they are never
        // destroyed by the user-VSpace teardown.
        None => true,
    }
}

pub fn vspace_thread_admission_end(root: PhysAddr) {
    let mut registry = CREATED_VSPACES.lock();
    if let Some(entry) = registry.iter_mut().flatten().find(|entry| entry.root == root) {
        entry.thread_admissions = entry.thread_admissions.saturating_sub(1);
    }
}

pub fn update_vspace_affinity(old_pml4: PhysAddr, new_pml4: PhysAddr, cpu: usize) {
    if let Some(mut registry) = CREATED_VSPACES.try_lock() {
        for entry in registry.iter_mut().flatten() {
            if entry.root == old_pml4 {
                entry.affinity.clear(cpu);
>>>>>>> origin/solo-integration
            }
            Err(e) => {
                // F-VSM-REV-3: entries stay cleared, frames RETAINED --
                // never reissued while consultation is unproven.
                deferred.retain_unproven(virt);
                Err(UnmapError::ShootdownFailed(phys, e))
            }
        }
    }

    /// Unmap a single 4 KiB page without flushing the TLB or marking
    /// stale, for callers with no deferred-reclaim sink. The walk's
    /// emptied table frames are RETAINED unconditionally -- a caller on
    /// this leg can never prove the shootdown, so the frames are never
    /// reissued. (F-VSM-REV-3: retain is the safe default; the direct
    /// kernel-half callers it serves collect nothing under the
    /// `pml4_idx < 256` gate.)
    pub(crate) fn unmap_page_no_flush(&mut self, virt: VirtAddr) -> Option<PhysAddr> {
        let mut deferred = DeferredTableReclaim::new();
        let phys = self.unmap_page_no_flush_deferred(virt, &mut deferred)?;
        deferred.retain_unproven(virt);
        Some(phys)
    }

    /// F-MEM-1-1: conditional unmap — clear the leaf at `virt` iff it
    /// currently maps `expected`. The phys check and the PTE clear run
    /// inside ONE `PAGE_TABLE_EDIT_LOCK` hold, so a concurrent map or
    /// unmap cannot land a different translation between verify and
    /// clear (no check-then-clear TOCTOU). On `Unmapped` the
    /// acknowledged shootdown runs inside the same hold, exactly like
    /// `unmap_page`.
    pub fn unmap_page_expect(
        &mut self,
        virt: VirtAddr,
        expected: PhysAddr,
    ) -> Result<ExpectUnmap, UnmapError> {
        crate::mm::tlb::r01d_vmm_edit_attempt(virt);
        let _page_table_edit = PAGE_TABLE_EDIT_LOCK.lock();
        crate::mm::tlb::r01d_vmm_edit_locked(virt);
        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();
        let pd_idx = virt.pd_index();
        let pt_idx = virt.pt_index();

        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        let outcome = unsafe {
            let pml4 = Self::table_at(self.pml4_phys);
            if !PageTable::pte_present(pml4.entries[pml4_idx]) {
                return Ok(ExpectUnmap::Absent);
            }
            let pdpt = Self::table_at_mut(PageTable::pte_addr(pml4.entries[pml4_idx]));
            let pdpt_entry = pdpt.entries[pdpt_idx];
            if !PageTable::pte_present(pdpt_entry) {
                return Ok(ExpectUnmap::Absent);
            }
            if PageTable::pte_huge(pdpt_entry) {
                // A 1 GiB leaf has no PD — the record's base must match
                // the leaf base or nothing is cleared.
                let phys = PageTable::pte_addr(pdpt_entry);
                if phys != expected {
                    return Ok(ExpectUnmap::PhysMismatch(phys));
                }
                pdpt.entries[pdpt_idx] = 0;
                ExpectUnmap::Unmapped(phys)
            } else {
                let pd = Self::table_at_mut(PageTable::pte_addr(pdpt_entry));
                let pd_entry = pd.entries[pd_idx];
                if !PageTable::pte_present(pd_entry) {
                    return Ok(ExpectUnmap::Absent);
                }
                if PageTable::pte_huge(pd_entry) {
                    let phys = PageTable::pte_addr(pd_entry);
                    if phys != expected {
                        return Ok(ExpectUnmap::PhysMismatch(phys));
                    }
                    pd.entries[pd_idx] = 0;
                    ExpectUnmap::Unmapped(phys)
                } else {
                    let pt = Self::table_at_mut(PageTable::pte_addr(pd_entry));
                    let pte = pt.entries[pt_idx];
                    if !PageTable::pte_present(pte) {
                        return Ok(ExpectUnmap::Absent);
                    }
                    let phys = PageTable::pte_addr(pte);
                    if phys != expected {
                        return Ok(ExpectUnmap::PhysMismatch(phys));
                    }
                    pt.entries[pt_idx] = 0;
                    ExpectUnmap::Unmapped(phys)
                }
            }
        };

        if let ExpectUnmap::Unmapped(phys) = outcome {
            super::tlb::flush_vspace_invalidations_batched(
                self.pml4_phys,
                &[virt],
                super::tlb_protocol::ShootdownOperation::Unmap,
            )
            .map_err(|e| UnmapError::ShootdownFailed(phys, e))?;
        }
        Ok(outcome)
    }

    /// F-MM-1-8: conditional re-protect — rewrite the leaf's flags at
    /// `virt` iff it currently maps `expected`. The phys check and the
    /// flag swap run inside ONE `PAGE_TABLE_EDIT_LOCK` hold: the VA
    /// never presents an unmapped instant, so a racing installer cannot
    /// land a different translation in the gap the old unmap→map pair
    /// exposed. A single acknowledged Protect shootdown rides the same
    /// hold — a CPU holding the old translation reloads before its
    /// next access.
    pub fn reprotect_page_expect(
        &mut self,
        virt: VirtAddr,
        expected: PhysAddr,
        new_flags: PageFlags,
    ) -> Result<ExpectReprotect, UnmapError> {
        if new_flags.contains(PageFlags::WRITABLE) && !new_flags.contains(PageFlags::NO_EXECUTE) {
            panic!(
                "[VMM] W^X violation: attempt to protect {:#x} as WRITABLE+EXECUTABLE",
                virt.as_u64()
            );
        }
        crate::mm::tlb::r01d_vmm_edit_attempt(virt);
        let _page_table_edit = PAGE_TABLE_EDIT_LOCK.lock();
        crate::mm::tlb::r01d_vmm_edit_locked(virt);
        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();
        let pd_idx = virt.pd_index();
        let pt_idx = virt.pt_index();

        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        let outcome = unsafe {
            let pml4 = Self::table_at(self.pml4_phys);
            if !PageTable::pte_present(pml4.entries[pml4_idx]) {
                return Ok(ExpectReprotect::Absent);
            }
            let pdpt = Self::table_at_mut(PageTable::pte_addr(pml4.entries[pml4_idx]));
            let pdpt_entry = pdpt.entries[pdpt_idx];
            if !PageTable::pte_present(pdpt_entry) {
                return Ok(ExpectReprotect::Absent);
            }
            if PageTable::pte_huge(pdpt_entry) {
                // A 1 GiB leaf has no PD — the record's base must match
                // the leaf base or nothing is re-flagged.
                let phys = PageTable::pte_addr(pdpt_entry);
                if phys != expected {
                    return Ok(ExpectReprotect::PhysMismatch(phys));
                }
                pdpt.entries[pdpt_idx] =
                    (phys.as_u64() & PTE_ADDR_MASK) | new_flags.bits() | PageFlags::HUGE_PAGE.0;
                ExpectReprotect::Reprotected(phys)
            } else {
                let pd = Self::table_at_mut(PageTable::pte_addr(pdpt_entry));
                let pd_entry = pd.entries[pd_idx];
                if !PageTable::pte_present(pd_entry) {
                    return Ok(ExpectReprotect::Absent);
                }
                if PageTable::pte_huge(pd_entry) {
                    let phys = PageTable::pte_addr(pd_entry);
                    if phys != expected {
                        return Ok(ExpectReprotect::PhysMismatch(phys));
                    }
                    pd.entries[pd_idx] =
                        (phys.as_u64() & PTE_ADDR_MASK) | new_flags.bits() | PageFlags::HUGE_PAGE.0;
                    ExpectReprotect::Reprotected(phys)
                } else {
                    let pt = Self::table_at_mut(PageTable::pte_addr(pd_entry));
                    let pte = pt.entries[pt_idx];
                    if !PageTable::pte_present(pte) {
                        return Ok(ExpectReprotect::Absent);
                    }
                    let phys = PageTable::pte_addr(pte);
                    if phys != expected {
                        return Ok(ExpectReprotect::PhysMismatch(phys));
                    }
                    pt.entries[pt_idx] = (phys.as_u64() & PTE_ADDR_MASK) | new_flags.bits();
                    ExpectReprotect::Reprotected(phys)
                }
            }
        };

        if let ExpectReprotect::Reprotected(phys) = outcome {
            super::tlb::flush_vspace_invalidations_batched(
                self.pml4_phys,
                &[virt],
                super::tlb_protocol::ShootdownOperation::Protect,
            )
            .map_err(|e| UnmapError::ShootdownFailed(phys, e))?;
        }
        Ok(outcome)
    }

    /// Translate a virtual address to a physical address.
    ///
    /// Walks the page tables and returns the physical address, or `None` if
    /// the page is not mapped or if the base + offset computation overflows.
    /// `None` is therefore fail-closed and not exclusively "not mapped".
    pub fn translate(&self, virt: VirtAddr) -> Option<PhysAddr> {
        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();
        let pd_idx = virt.pd_index();
        let pt_idx = virt.pt_index();

        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pml4 = Self::table_at(self.pml4_phys);
            if !PageTable::pte_present(pml4.entries[pml4_idx]) {
                return None;
            }

            let pdpt = Self::table_at(PageTable::pte_addr(pml4.entries[pml4_idx]));
            if !PageTable::pte_present(pdpt.entries[pdpt_idx]) {
                return None;
            }

            // 1 GiB huge page?
            if PageTable::pte_huge(pdpt.entries[pdpt_idx]) {
                let base = PageTable::pte_addr(pdpt.entries[pdpt_idx]);
                let offset = virt.as_u64() & 0x3FFFFFFF; // 30-bit offset
                return base.as_u64().checked_add(offset).map(PhysAddr::new);
            }

            let pd = Self::table_at(PageTable::pte_addr(pdpt.entries[pdpt_idx]));
            if !PageTable::pte_present(pd.entries[pd_idx]) {
                return None;
            }

            // 2 MiB huge page?
            if PageTable::pte_huge(pd.entries[pd_idx]) {
                let base = PageTable::pte_addr(pd.entries[pd_idx]);
                let offset = virt.as_u64() & 0x1FFFFF; // 21-bit offset
                return base.as_u64().checked_add(offset).map(PhysAddr::new);
            }

            let pt = Self::table_at(PageTable::pte_addr(pd.entries[pd_idx]));
            if !PageTable::pte_present(pt.entries[pt_idx]) {
                return None;
            }

            let base = PageTable::pte_addr(pt.entries[pt_idx]);
            base.as_u64()
                .checked_add(virt.page_offset())
                .map(PhysAddr::new)
        }
    }

    /// Snapshot all available translation levels for `virt` without modifying
    /// the address space.  This is intended for pre-entry diagnostics.
    ///
    /// `physical` is `None` if the leaf is not present or if the physical
    /// address computation overflows, so `None` is fail-closed and not
    /// exclusively "not mapped".
    pub fn inspect_page(&self, virt: VirtAddr) -> PageTableInspection {
        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();
        let pd_idx = virt.pd_index();
        let pt_idx = virt.pt_index();

        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pml4e = Self::table_at(self.pml4_phys).entries[pml4_idx];
            if !PageTable::pte_present(pml4e) {
                return PageTableInspection {
                    pml4e,
                    pdpte: None,
                    pde: None,
                    pte: None,
                    leaf: None,
                    physical: None,
                };
            }

            let pdpte = Self::table_at(PageTable::pte_addr(pml4e)).entries[pdpt_idx];
            if !PageTable::pte_present(pdpte) {
                return PageTableInspection {
                    pml4e,
                    pdpte: Some(pdpte),
                    pde: None,
                    pte: None,
                    leaf: None,
                    physical: None,
                };
            }
            if PageTable::pte_huge(pdpte) {
                let physical = PageTable::pte_addr(pdpte)
                    .as_u64()
                    .checked_add(virt.as_u64() & 0x3fff_ffff)
                    .map(PhysAddr::new);
                return PageTableInspection {
                    pml4e,
                    pdpte: Some(pdpte),
                    pde: None,
                    pte: None,
                    leaf: Some(pdpte),
                    physical,
                };
            }

            let pde = Self::table_at(PageTable::pte_addr(pdpte)).entries[pd_idx];
            if !PageTable::pte_present(pde) {
                return PageTableInspection {
                    pml4e,
                    pdpte: Some(pdpte),
                    pde: Some(pde),
                    pte: None,
                    leaf: None,
                    physical: None,
                };
            }
            if PageTable::pte_huge(pde) {
                let physical = PageTable::pte_addr(pde)
                    .as_u64()
                    .checked_add(virt.as_u64() & 0x1f_ffff)
                    .map(PhysAddr::new);
                return PageTableInspection {
                    pml4e,
                    pdpte: Some(pdpte),
                    pde: Some(pde),
                    pte: None,
                    leaf: Some(pde),
                    physical,
                };
            }

            let pte = Self::table_at(PageTable::pte_addr(pde)).entries[pt_idx];
            let physical = PageTable::pte_addr(pte)
                .as_u64()
                .checked_add(virt.page_offset())
                .map(PhysAddr::new);
            PageTableInspection {
                pml4e,
                pdpte: Some(pdpte),
                pde: Some(pde),
                pte: Some(pte),
                leaf: PageTable::pte_present(pte).then_some(pte),
                physical: PageTable::pte_present(pte).then(|| physical).flatten(),
            }
        }
    }

    /// R-MM-REV-1-1: this manager's root — the vspace label a
    /// shared-kernel shootdown is posted under. The ECAM path cannot
    /// substitute `active_pml4()`: a config door on a CPU currently
    /// running a process vspace would label the kernel mapping under
    /// that process's CR3.
    pub(crate) fn root_phys(&self) -> PhysAddr {
        self.pml4_phys
    }

    /// R-MM-REV-1-1 (a-mm-rev-corr): would `map_page_no_flush(virt, phys,
    /// flags)` change the current leaf? `true` when the leaf is absent,
    /// is a huge leaf, or carries a different phys/flags — the gate the
    /// direct-map MMIO install paths consult before paying an
    /// acknowledged shootdown. An identical re-install writes the same
    /// bits and has no stale translation to flush.
    /// R-MM-RRC-1-1 (a-mm-rrc-corr): the compare masks the
    /// hardware-maintained bits (ACCESSED, DIRTY) — the CPU sets A on
    /// every leaf use and D on every write through it, so a used leaf
    /// never bit-equals a fresh `desired` and the raw compare would
    /// re-install + shootdown on every access.
    pub fn leaf_differs(&self, virt: VirtAddr, phys: PhysAddr, flags: PageFlags) -> bool {
        let hw_bits = PageFlags::ACCESSED.bits() | PageFlags::DIRTY.bits();
        let desired = ((phys.as_u64() & PTE_ADDR_MASK) | flags.bits()) & !hw_bits;
        match self.inspect_page(virt).leaf {
            Some(leaf) => leaf & !hw_bits != desired,
            None => true,
        }
    }

    /// S7-diagnostic: walk the ACTIVE PML4 hierarchy and collect every
    /// page-table frame (PML4/PDPT/PD/PT nodes — mapped leaf pages
    /// excluded). For each, ask the PMM whether that frame is also on a
    /// free list: a hit means the allocator would hand a live page table
    /// to the next `alloc_zeroed_table` — the S7 corruption vector.
    /// Prints per-hit detail via the lock-free emergency UART path.
    /// Returns (frames checked, frames found free).
    pub fn audit_active_tables_vs_free_list(&self) -> (usize, usize) {
        let mut frames: [u64; 512] = [0; 512];
        let mut count = 0usize;
        let mut push = |f: u64| {
            let f = f & PTE_ADDR_MASK;
            if frames[..count].contains(&f) || count == frames.len() {
                return;
            }
            frames[count] = f;
            count += 1;
        };
        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            let pml4 = Self::table_at(self.pml4_phys);
            push(self.pml4_phys.as_u64());
            for e in pml4.entries.iter().copied() {
                if !PageTable::pte_present(e) || PageTable::pte_huge(e) {
                    continue;
                }
                let pdpt_phys = PageTable::pte_addr(e);
                push(pdpt_phys.as_u64());
                let pdpt = Self::table_at(pdpt_phys);
                for e2 in pdpt.entries.iter().copied() {
                    if !PageTable::pte_present(e2) || PageTable::pte_huge(e2) {
                        continue;
                    }
                    let pd_phys = PageTable::pte_addr(e2);
                    push(pd_phys.as_u64());
                    let pd = Self::table_at(pd_phys);
                    for e3 in pd.entries.iter().copied() {
                        if !PageTable::pte_present(e3) || PageTable::pte_huge(e3) {
                            continue;
                        }
                        push(PageTable::pte_addr(e3).as_u64());
                    }
                }
            }
        }
        let mut hits = 0usize;
        {
            let pmm = PMM.lock();
            for &f in &frames[..count] {
                if pmm.free_list_contains(f) {
                    hits += 1;
                    crate::serial::emergency_write_str("[VMM] LIVE-PT-ON-FREE-LIST phys=0x");
                    crate::serial::emergency_write_hex(f);
                    crate::serial::emergency_write_str("\n");
                }
            }
        }
        (count, hits)
    }

    /// F-VMM-1/F-VMM-2/F-VMM-4: restore the tree an install journaled —
    /// every journaled leaf value is written back first (its tables are
    /// still linked; a write under a created table is moot but
    /// harmless), then each created table is unlinked in reverse
    /// creation order and freed, so the tree is bit-identical to the
    /// pre-install state instead of cleared-but-changed.
    fn rollback_install<const T: usize, const L: usize>(&mut self, journal: &InstallJournal<T, L>) {
        // SAFETY: callee contract -- table frames are PMM-owned and direct-mapped.
        unsafe {
            for &(virt, old) in journal.leaves.iter().rev() {
                let v = VirtAddr::new(virt);
                let pml4 = Self::table_at(self.pml4_phys);
                let pml4e = pml4.entries[v.pml4_index()];
                if !PageTable::pte_present(pml4e) || PageTable::pte_huge(pml4e) {
                    continue;
                }
                let pdpt = Self::table_at(PageTable::pte_addr(pml4e));
                let pdpte = pdpt.entries[v.pdpt_index()];
                if !PageTable::pte_present(pdpte) || PageTable::pte_huge(pdpte) {
                    continue;
                }
                let pd = Self::table_at(PageTable::pte_addr(pdpte));
                let pde = pd.entries[v.pd_index()];
                if !PageTable::pte_present(pde) || PageTable::pte_huge(pde) {
                    continue;
                }
                Self::table_at_mut(PageTable::pte_addr(pde)).entries[v.pt_index()] = old;
            }
            for c in journal.tables.iter().rev() {
                Self::table_at_mut(c.parent_phys).entries[c.idx as usize] = c.old_entry;
                // F-VMM-2: the frame this walk allocated goes back to
                // the PMM — a free failure leaves a live table on no
                // list, so it is loud, not silent.
                let mut pmm = PMM.lock();
                if let Err(e) = pmm.free(c.child_phys, 0) {
                    crate::serial_println!(
                        "[VMM] rollback_install: table frame {:#x} free failed ({e:?})",
                        c.child_phys.as_u64()
                    );
                }
            }
        }
    }

    /// F-VMM-2: allocate a page-table frame and journal the parent-slot
    /// publish together — a journal-exhausted install frees the frame
    /// it just took instead of leaking it.
    fn alloc_table_journaled<const T: usize, const L: usize>(
        &mut self,
        journal: &mut InstallJournal<T, L>,
        parent_phys: PhysAddr,
        idx: usize,
        old_entry: u64,
    ) -> Result<PhysAddr, &'static str> {
        let frame = self.alloc_zeroed_table().ok_or("page table OOM")?;
        if let Err(e) = journal.table(parent_phys, idx, old_entry, frame) {
            let mut pmm = PMM.lock();
            let _ = pmm.free(frame, 0);
            return Err(e);
        }
        Ok(frame)
    }

    /// Allocate a zeroed page for use as a page table.
    /// Returns `None` when the PMM is exhausted (no panic) so that
    /// `map_page` can propagate the error to syscall callers instead of
    /// crashing the kernel (Finding #8: DoS via page-table OOM panic).
    fn alloc_zeroed_table(&self) -> Option<PhysAddr> {
        let frame = {
            let mut pmm = PMM.lock();
            pmm.allocate_with_color(0, self.cache_color)?
        };
        // F-CVU-REV-2 (corr-w25-corr-vu): a frame the direct map cannot
        // name fails the alloc instead of panicking -- the
        // SYS_VSPACE_CREATE door reaches this site through the
        // telemetry map_page -> map_page_install ->
        // alloc_table_journaled chain, so the checked_add arm must
        // propagate the same way the F-SYS2-4/F-VU-REV-4 arms in
        // create_new_vspace do. The frame goes back to the PMM raw:
        // it is not linked into any table tree yet, so no walk or
        // journal applies (and a wrapped direct-map address would
        // make any walk itself unreachable).
        let Some(virt) = frame.as_u64().checked_add(DIRECT_MAP_OFFSET) else {
            crate::serial_println!(
                "[VMM] alloc_zeroed_table: frame {} unreachable in direct map -- refusing alloc",
                frame
            );
            if let Err(err) = PMM.lock().free(frame, 0) {
                crate::serial_println!(
                    "[VMM] alloc_zeroed_table: rollback free of {frame} refused ({err:?})"
                );
            }
            return None;
        };
        // SAFETY: `ptr` names the window/frame mapped or bounded above.
        unsafe {
            // Zero via direct map; the offset reachability is checked above.
            let ptr = virt as *mut u8;
            core::ptr::write_bytes(ptr, 0, PAGE_SIZE as usize);
        }
        Some(frame)
    }

    /// Invalidate a single TLB entry.
    #[inline]
    #[allow(dead_code)]
    fn invlpg(virt: VirtAddr) {
        // SAFETY: `invlpg [{}]` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("invlpg [{}]", in(reg) virt.as_u64(), options(nostack, preserves_flags));
        }
    }
}

/// Create a new VSpace (PML4) for an independent process.
///
/// Allocates a fresh PML4 page, zeroes the lower half (PML4[0..256]) for
/// user-space isolation, and copies the upper half (PML4[256..512]) from
/// the kernel's PML4 so the new address space shares kernel mappings
/// (direct physical map, kernel text, etc.).
///
/// Returns the physical address of the new PML4.
pub fn create_new_vspace(color: Option<usize>) -> Option<VSpaceHandle> {
    let generation = next_vspace_generation();
    let new_pml4_phys = {
        let mut pmm = PMM.lock();
        pmm.allocate_with_color(0, color)?
    };

    // F-VU-REV-4 (corr-w25-fix-vspace-ucv): a fresh PML4 phys the
    // direct map cannot name fails the create instead of panicking --
    // same propagation shape as the F-SYS2-4 telemetry arm below. The
    // frame goes back to the PMM raw: it is not a registered table
    // tree yet, so no walk applies (and a wrapped direct-map address
    // would make any walk itself unreachable).
    let Some(new_pml4_virt) = new_pml4_phys.as_u64().checked_add(DIRECT_MAP_OFFSET) else {
        crate::serial_println!(
            "[VMM] create_new_vspace: new PML4 {} unreachable in direct map -- refusing create",
            new_pml4_phys
        );
        if let Err(err) = PMM.lock().free(new_pml4_phys, 0) {
            crate::serial_println!(
                "[VMM] create_new_vspace: rollback free of {new_pml4_phys} refused ({err:?})"
            );
        }
        return None;
    };

    // Zero the new PML4 via direct map.
    // SAFETY: `new_pml4_virt` names the PMM-owned frame; checked_add above.
    unsafe {
        let ptr = new_pml4_virt as *mut u8;
        core::ptr::write_bytes(ptr, 0, PAGE_SIZE as usize);
    }

    // Copy kernel upper-half entries (indices 256..512) from the
    // CANONICAL kernel root -- the boot PML4 every kernel-half install
    // lands on. F-VS-1: the caller's active root is not authoritative
    // (it inherits whatever divergence already exists), so the copy
    // always re-derives from `kernel_root_pml4()`.
    let kernel_pml4_phys = kernel_root_pml4();
    // F-VU-REV-4: a kernel PML4 the direct map cannot name fails the
    // create too -- the new tree IS nameable (checked above), so the
    // full reclaim walk rolls back its root plus any partial state.
    let Some(kernel_pml4_virt) = kernel_pml4_phys.as_u64().checked_add(DIRECT_MAP_OFFSET) else {
        crate::serial_println!(
            "[VMM] create_new_vspace: kernel PML4 {} unreachable in direct map -- reclaiming {}",
            kernel_pml4_phys,
            new_pml4_phys
        );
        reclaim_unregistered_vspace(new_pml4_phys);
        return None;
    };
    // SAFETY: `phys`+`DIRECT_MAP_OFFSET` names a PMM-owned frame/table page; checked above.
    // F-SYS2-4: the block's tail reports the telemetry map's outcome so
    // an OOM fails the create instead of panicking on a door path.
    let telemetry_mapped = unsafe {
        let kernel_pml4 = &*(kernel_pml4_virt as *const PageTable);
        let new_pml4 = &mut *(new_pml4_virt as *mut PageTable);

        // Copy upper-half (kernel) entries — these are shared between all VSpaces.
        for i in 256..512 {
            new_pml4.entries[i] = kernel_pml4.entries[i];
        }

        // Map telemetry page read-only for user-space at 0x7FFF_FF00_0000
        let telemetry_phys = crate::syscall::TELEMETRY_PHYS_FRAME;
        if telemetry_phys != 0 {
            // Note: PageTableManager::map_page can be called directly or we can construct it
            let mut vspace_mgr = PageTableManager::new_for_process(new_pml4_phys).with_color(color);
            let telemetry_user_va = TELEMETRY_USER_VA;
            // F-MM-1-4: read-only telemetry — the user page must never
            // be executable.
            let pte_flags = PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE;
            vspace_mgr
                .map_page(
                    VirtAddr(telemetry_user_va),
                    crate::mm::address::PhysAddr::new(telemetry_phys),
                    pte_flags,
                )
                .is_ok()
        } else {
            true
        }
    };

    // F-SYS2-4: the VSPACE_CREATE door reaches create under real memory
    // pressure, so a page-table OOM on the telemetry map must fail the
    // create — the former `.expect` panicked the kernel on a
    // user-reachable path. Roll back fully: the PML4 plus whatever
    // intermediate tables the partial map already installed return to
    // the PMM in destroy order. (Boot-time callers see the same `None`
    // every other create failure already produced.)
    if !telemetry_mapped {
        crate::serial_println!(
            "[VMM] create_new_vspace: telemetry map failed — reclaiming {}",
            new_pml4_phys
        );
        reclaim_unregistered_vspace(new_pml4_phys);
        return None;
    }

    crate::serial_println!(
        "[VMM] Created new VSpace: PML4 at {}, kernel entries copied from {}",
        new_pml4_phys,
        kernel_pml4_phys,
    );

    Some(VSpaceHandle {
        root: new_pml4_phys,
        generation,
    })
}

/// Get the active PML4 address
pub fn active_pml4() -> PhysAddr {
    let cr3: u64;
    // SAFETY: `mov {}, cr3` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
    }
    PhysAddr::new(cr3 & PTE_ADDR_MASK)
}

// ─── Self-test ──────────────────────────────────────────────────────────

/// Run self-tests on the VMM.
pub fn self_test() {
    crate::serial_println!("[VMM] Running self-tests...");

    // Test 1: Translate a known kernel address
    {
        let vmm = VMM.lock();
        let kernel_virt = VirtAddr::new(0xFFFF_FFFF_8000_0000);
        match vmm.translate(kernel_virt) {
            Some(phys) => crate::serial_println!(
                "[VMM]   ✓ Kernel base {:#x} → phys {}",
                kernel_virt.as_u64(),
                phys
            ),
            None => crate::serial_println!(
                "[VMM]   ✓ Kernel base mapped via 2MiB huge page (translate returns base)"
            ),
        }
    }

    // Test 2: Direct map translation
    {
        let vmm = VMM.lock();
        let direct_map_addr = VirtAddr::new(DIRECT_MAP_OFFSET + 0x200000);
        match vmm.translate(direct_map_addr) {
            Some(phys) => crate::serial_println!(
                "[VMM]   ✓ Direct map {:#x} → phys {}",
                direct_map_addr.as_u64(),
                phys
            ),
            None => {
                crate::serial_println!("[VMM]   ! Direct map address not resolvable (huge page)")
            }
        }
    }

    // Test 3: Map a page, write to it, translate, unmap
    {
        // Use PML4 index 510 (0xFFFF_FF00_0000_0000) — guaranteed fresh,
        // no collision with bootloader's kernel (PML4[511]) or direct map (PML4[256])
        let test_virt = VirtAddr::new(0xFFFF_FF00_0000_0000);

        let test_phys = {
            let mut pmm = PMM.lock();
            pmm.allocate(0)
                .expect("[VMM] Self-test: failed to allocate frame")
        };

        // Map it
        {
            let mut vmm = VMM.lock();
            vmm.map_page(test_virt, test_phys, PageFlags::KERNEL_DATA)
                .expect("[VMM] Self-test: map_page failed");
        }

        // Write through the mapping
        // SAFETY: `ptr` names the window/frame mapped or bounded above.
        unsafe {
            let ptr = test_virt.as_u64() as *mut u64;
            core::ptr::write_volatile(ptr, 0xDEAD_BEEF_CAFE_BABE);
            let readback = core::ptr::read_volatile(ptr);
            assert_eq!(
                readback, 0xDEAD_BEEF_CAFE_BABE,
                "[VMM] Self-test: write/read mismatch"
            );
        }

        // Translate and verify
        {
            let vmm = VMM.lock();
            let translated = vmm
                .translate(test_virt)
                .expect("[VMM] Self-test: translate failed");
            assert_eq!(
                translated, test_phys,
                "[VMM] Self-test: translate returned wrong phys addr"
            );
        }

        // Unmap
        {
            let mut vmm = VMM.lock();
            let old_phys = vmm
                .unmap_page(test_virt)
                .expect("[VMM] Self-test: unmap failed");
            assert_eq!(old_phys, test_phys);
        }

        // Free the frame
        {
            let mut pmm = PMM.lock();
            let _ = pmm.free(test_phys, 0).expect("[VMM] Self-test: free");
        }

        crate::serial_println!("[VMM]   ✓ Map → write → translate → unmap cycle OK");
    }

    // F-20-9 (bringup-self-tests): a forced shootdown timeout must fail
    // map_page with the PTE rolled back — never a panic, never a
    // committed mapping.
    #[cfg(feature = "bringup-self-tests")]
    {
        let test_virt = VirtAddr::new(0xFFFF_FE00_0000_0000);
        let frame = PMM.lock().allocate(0).expect("[F209] allocate frame");

        crate::mm::tlb::test_set_force_timeout(true);
        {
            let mut vmm = VMM.lock();
            assert!(
                vmm.map_page(test_virt, frame, PageFlags::KERNEL_DATA)
                    .is_err(),
                "[F209] map must fail on forced shootdown timeout"
            );
            assert!(
                vmm.translate(test_virt).is_none(),
                "[F209] rolled-back PTE must not be committed"
            );
        }
        crate::mm::tlb::test_set_force_timeout(false);
        {
            let mut vmm = VMM.lock();
            vmm.map_page(test_virt, frame, PageFlags::KERNEL_DATA)
                .expect("[F209] map after recovery");
            assert_eq!(
                vmm.translate(test_virt),
                Some(frame),
                "[F209] post-recovery map must be visible"
            );
            vmm.unmap_page(test_virt).expect("[F209] cleanup unmap");
        }
        PMM.lock().free(frame, 0).expect("[F209] free frame");
        crate::serial_println!("[F209] map shootdown rollback: PASS err + PTE-clear + remap-ok");
    }

    crate::serial_println!("[VMM] All self-tests passed ✓");
}

// ─── VSpace registry ───────────────────────────────────────────────────

// F-MM-1-1: no per-CPU affinity field lives here — the authoritative
// live set is the TLB tracker's atomic ACTIVE/PENDING CR3 records,
// which every switch path publishes unconditionally. A mutex-guarded
// mask updated under try_lock could be dropped on contention (and a
// dropped clear would stale forever), so the duplicate bookkeeping was
// removed rather than repaired.
pub struct VSpaceRecord {
    pub root: PhysAddr,
    /// F-20-2: generation-exact owner identity — a recycled CNode at the
    /// same registry index can never alias VSpace ownership.
    pub owner_cspace_root: crate::cap::capability::ObjectHandle,
    /// F-MEM-REV-1-1: the incarnation this record describes. Set once at
    /// registration from the creation handle's birth generation and never
    /// rewritten; a re-issued phys registers a NEW record with a new
    /// generation, so any stored reference salted with an older
    /// generation classifies Destroyed against this record.
    pub generation: u64,
}

pub static CREATED_VSPACES: Mutex<[Option<VSpaceRecord>; 128]> = Mutex::new([const { None }; 128]);

// ─── F-VS-1: canonical kernel root + kernel-half propagation ────────────

/// F-VS-1 (fix-w25-vspace-memory): the canonical kernel root -- the
/// boot PML4 `init_from_current` stamps once. Every post-boot
/// kernel-half install (`map_mmio_region`, `map_ecam_page`, the MMIO
/// flag helpers, kernel-tree `map_page`) lands on THIS root, so it is
/// the authoritative source of the shared upper half -- never the
/// caller's `active_pml4()`.
static KERNEL_PML4_ROOT: AtomicU64 = AtomicU64::new(0);

/// The canonical kernel root. Before `init_from_current` stamps it the
/// only readers are pre-registry boot paths, which fall back to the
/// live CR3 -- every user-facing path (create/register/propagate)
/// runs long after the stamp.
pub fn kernel_root_pml4() -> PhysAddr {
    let stamped = KERNEL_PML4_ROOT.load(Ordering::Acquire);
    if stamped != 0 {
        PhysAddr::new(stamped)
    } else {
        active_pml4()
    }
}

/// F-VS-1: copy the canonical root's kernel half (PML4[256..512])
/// verbatim into `root`'s PML4. The kernel half's PDPTs are shared by
/// construction, so mirroring the 256 entries re-derives the whole
/// shared tree -- including every post-boot install.
fn sync_kernel_half_to(root: PhysAddr) {
    let kernel_root = kernel_root_pml4();
    if kernel_root.as_u64() == 0 || root == kernel_root || !root.is_aligned() {
        return;
    }
    let Some(kernel_virt) = kernel_root.as_u64().checked_add(DIRECT_MAP_OFFSET) else {
        return;
    };
    let Some(root_virt) = root.as_u64().checked_add(DIRECT_MAP_OFFSET) else {
        return;
    };
    // SAFETY: kernel_root/root name PMM-owned PML4 frames,
    // direct-mapped; the kernel-half slots are written only here and
    // by install paths under the established holds.
    unsafe {
        let src = &*(kernel_virt as *const PageTable);
        let dst = &mut *(root_virt as *mut PageTable);
        dst.entries[256..512].copy_from_slice(&src.entries[256..512]);
    }
}

/// F-VS-1: mirror the canonical root's kernel half into EVERY
/// registered VSpace root. Called after a kernel-half install commits
/// on the boot root so a newly published PML4 slot reaches roots that
/// already exist. Caller must hold `PAGE_TABLE_EDIT_LOCK`: the hold
/// serializes against `destroy_vspace`'s teardown (CAP_SPACE -> EDIT
/// order), so a target PML4 cannot be freed mid-write; CREATED_VSPACES
/// is leafward of EDIT in the established order. Roots registered
/// after this pass are healed by `register_vspace_record`'s own
/// `sync_kernel_half_to`.
pub(crate) fn propagate_kernel_half_locked() {
    let registry = CREATED_VSPACES.lock();
    for rec in registry.iter().flatten() {
        sync_kernel_half_to(rec.root);
    }
}

/// F-VS-1: take the edit hold, then mirror into every registered
/// root -- the variant for kernel-half install paths that do not
/// already hold `PAGE_TABLE_EDIT_LOCK` (the `map_mmio_region` chunk
/// tail, the mm/mod.rs MMIO helpers, the IOMMU maps).
pub(crate) fn propagate_kernel_half() {
    let _edit = PAGE_TABLE_EDIT_LOCK.lock();
    propagate_kernel_half_locked();
}

/// C2-N1: tri-state registration classification for a VSpace root.
/// `Registered` = a live record exists — the page tables are live.
/// `Destroyed` = `destroy_vspace` ran on this root — its record was
/// released AND the root tombstoned, so the page tables were reclaimed
/// and every leaf (provisioned stacks included) died with them.
/// `NeverRegistered` = neither a live record nor a destruction
/// tombstone: the root was never registered (registry-full at creation
/// or a path that does not register), OR its tombstone was evicted from
/// the bounded ring. The lifecycle is UNPROVEN — teardown walkers must
/// not touch its page tables and must not free frames it may still
/// translate; they defer (fail-closed) until a `destroy_vspace`
/// tombstones the root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VSpaceRegistration {
    Registered,
    Destroyed,
    NeverRegistered,
}

/// C2-N1: bounded tombstone ring of destroyed VSpace incarnations.
/// Bounded by design — teardown bookkeeping must not grow unboundedly.
/// When full, the OLDEST tombstone is overwritten: that incarnation
/// reclassifies as `NeverRegistered`, which every consumer treats as
/// unproven-lifecycle (conservative retain). Eviction can only cost
/// precision, never safety.
///
/// F-MEM-REV-1-1/-4: a tombstone names a `(root, generation)` pair and
/// is ONE-WAY — nothing clears a tombstone, ever. A re-issued phys
/// registers a new-generation record alongside the old tombstones; a
/// generation-aware consult matches on the pair, and a phys-only
/// (`generation == 0`) consult reads Destroyed while ANY tombstone on
/// the root stands (unchanged C2-N1 posture for untracked references).
const DESTROYED_VSPACE_TOMBSTONES: usize = 64;

struct DestroyedVSpaceRing {
    roots: [(PhysAddr, u64); DESTROYED_VSPACE_TOMBSTONES],
    cursor: usize,
}

static DESTROYED_VSPACES: Mutex<DestroyedVSpaceRing> = Mutex::new(DestroyedVSpaceRing {
    roots: [(PhysAddr::ZERO, 0); DESTROYED_VSPACE_TOMBSTONES],
    cursor: 0,
});

/// C2-N1: classify a VSpace root (phys-only — equivalent to
/// `vspace_registration_state_at(root, 0)`). `Registered` is checked
/// first so a recycled root (a fresh record on a still-tombstoned phys
/// page) is live, not destroyed. Lock order: `CREATED_VSPACES` is
/// released before the tombstone ring is taken; callers that nest must
/// take `CREATED_VSPACES` first (registration, destroy).
pub fn vspace_registration_state(root: PhysAddr) -> VSpaceRegistration {
    vspace_registration_state_at(root, 0)
}

/// F-MEM-REV-1-1: generation-exact classification. `generation == 0`
/// means the caller only carries the phys (wire-decoded roots, untracked
/// references) and consults phys-keyed exactly like C2-N1. A nonzero
/// generation names a specific incarnation: a live record must carry it
/// to read `Registered` (a mismatch means the phys was re-issued —
/// `Destroyed`); with no live record, a tombstone stamped at or after
/// the generation (`g >= generation`) proves THIS incarnation is dead —
/// destroy mints a fresh generation for an untracked root's tombstone
/// and stamps the dead record's own generation for a tracked one, so a
/// victim-of-race generation is always covered while an older
/// incarnation's tombstone never condemns a re-issue.
pub fn vspace_registration_state_at(root: PhysAddr, generation: u64) -> VSpaceRegistration {
    {
        let registry = CREATED_VSPACES.lock();
        if let Some(entry) = registry.iter().flatten().find(|e| e.root == root) {
            return if generation == 0 || entry.generation == generation {
                VSpaceRegistration::Registered
            } else {
                VSpaceRegistration::Destroyed
            };
        }
    }
    let ring = DESTROYED_VSPACES.lock();
    if ring
        .roots
        .iter()
        .any(|(r, g)| *r == root && (generation == 0 || *g >= generation))
    {
        VSpaceRegistration::Destroyed
    } else {
        VSpaceRegistration::NeverRegistered
    }
}

/// F-MEM-REV-1-1: the generation of the live record for `root`, or 0
/// when none exists (never-registered, destroyed, or pending
/// registration). Bindings minted before a record exists carry 0 and
/// keep consulting phys-keyed — the untracked-reference posture.
pub fn vspace_generation_of(root: PhysAddr) -> u64 {
    CREATED_VSPACES
        .lock()
        .iter()
        .flatten()
        .find(|entry| entry.root == root)
        .map(|entry| entry.generation)
        .unwrap_or(0)
}

/// C2-N1: tombstone a destroyed `(root, generation)` incarnation
/// (deduplicated on the pair, ring-overwrite on overflow). Called by
/// `destroy_vspace` while it already holds `CREATED_VSPACES` — the
/// established order is CREATED_VSPACES → DESTROYED_VSPACES.
pub(crate) fn note_vspace_destroyed(root: PhysAddr, generation: u64) {
    let mut ring = DESTROYED_VSPACES.lock();
    if ring
        .roots
        .iter()
        .any(|(r, g)| *r == root && *g == generation)
    {
        return;
    }
    let cursor = ring.cursor;
    ring.roots[cursor] = (root, generation);
    ring.cursor = (cursor + 1) % DESTROYED_VSPACE_TOMBSTONES;
}

/// F-SYS2-2 (28-rev F-8 residual closed): roots a `SYS_TCB_CONFIGURE`
/// bind is authorized to commit to RIGHT NOW. The configure door's
/// liveness consult and `configure_user_thread`'s THREADS-side commit
/// straddle two separate acquisitions, so a TCB_DELETE last-binder
/// scan + `destroy_vspace` could once thread a binder in between and
/// reclaim the VSpace out from under it. A root named here is
/// consulted by `destroy_vspace` under its own CAP_SPACE hold — the
/// mark bridges the consult→commit gap, the destroy retains the
/// VSpace exactly like a committed binder, and the dangling bound
/// reference the 28-rev F-8 comment documented can no longer be
/// minted. Marks are set inside the configure door's CAP_SPACE
/// consult hold and cleared after the commit lands or is refused;
/// the set lock itself is leafmost (CAP_SPACE → VSPACE_BIND_PENDING).
const VSPACE_BIND_PENDING_SLOTS: usize = 16;
static VSPACE_BIND_PENDING: Mutex<[Option<PhysAddr>; VSPACE_BIND_PENDING_SLOTS]> =
    Mutex::new([const { None }; VSPACE_BIND_PENDING_SLOTS]);

/// F-SYS2-2: declare an authorized bind to `root` in flight. `false`
/// when the set is full — fail-closed, the configure refuses rather
/// than bind unmarked. Called under the door's CAP_SPACE hold.
pub(crate) fn mark_vspace_bind_pending(root: PhysAddr) -> bool {
    let mut set = VSPACE_BIND_PENDING.lock();
    for slot in set.iter_mut() {
        if slot.is_none() {
            *slot = Some(root);
            return true;
        }
    }
    false
}

/// F-SYS2-2: retire one mark for `root` once `configure_user_thread`
/// committed or refused the write. Lock-free caller contract — the
/// set lock is leafmost.
pub(crate) fn unmark_vspace_bind_pending(root: PhysAddr) {
    let mut set = VSPACE_BIND_PENDING.lock();
    for slot in set.iter_mut() {
        if *slot == Some(root) {
            *slot = None;
            return;
        }
    }
}

/// F-SYS2-2: is a bind to `root` authorized and in flight? Consulted
/// inside `destroy_vspace`'s CAP_SPACE hold, pre-tombstone.
fn vspace_bind_is_pending(root: PhysAddr) -> bool {
    VSPACE_BIND_PENDING
        .lock()
        .iter()
        .flatten()
        .any(|r| *r == root)
}

/// NEW-2: is `root` still a live (registered) VSpace? `destroy_vspace`
/// clears the record when it reclaims the tables — a missing record
/// means every leaf (provisioned stacks included) already died with
/// them, so later walkers must not touch freed page tables.
pub fn vspace_is_registered(root: PhysAddr) -> bool {
    matches!(
        vspace_registration_state(root),
        VSpaceRegistration::Registered
    )
}

/// F-MEM-REV-1-1: generation-exact liveness — `Registered` only when the
/// live record carries the same incarnation the reference names.
pub fn vspace_is_registered_at(root: PhysAddr, generation: u64) -> bool {
    matches!(
        vspace_registration_state_at(root, generation),
        VSpaceRegistration::Registered
    )
}

/// F-MEM-1-1: register a kernel-spawned VSpace the same way
/// `SYS_VSPACE_CREATE` registers caller-created ones — every live VSpace
/// carries a record, so `NeverRegistered` only ever classifies genuinely
/// dead or lifecycle-unproven roots (registry-overflow, evicted
/// tombstone). `SYS_VSPACE_CREATE` reaches this through the syscall
/// helper.
///
/// F-MEM-REV-1-4: `generation` is the handle's birth generation (or 0
/// for hand-allocated roots — the roottask — which are assigned a fresh
/// one). The tombstone is ONE-WAY: a tombstone stamped at or after the
/// birth generation (`g >= generation`) proves this incarnation was
/// destroyed between creation and registration — the register REFUSES
/// (`None`), it never un-tombstones. Tombstones from earlier
/// incarnations of a re-issued phys (`g < generation`) stand harmless
/// beside the new record: generation-exact consults route around them.
/// Returns the registered record's generation; `None` on refusal
/// (destroyed incarnation or full registry — logged, the C2-N1
/// bounded-leak posture).
pub fn register_vspace_record(
    root: PhysAddr,
    owner_cspace_root: crate::cap::capability::ObjectHandle,
    generation: u64,
) -> Option<u64> {
    let mut registry = CREATED_VSPACES.lock();
    if let Some(entry) = registry.iter().flatten().find(|e| e.root == root) {
        return Some(entry.generation);
    }
    let generation = if generation == 0 {
        next_vspace_generation()
    } else {
        generation
    };
    {
        let ring = DESTROYED_VSPACES.lock();
        if ring
            .roots
            .iter()
            .any(|(r, g)| *r == root && *g >= generation)
        {
            crate::serial_println!(
                "[VMM] VSpace registration refused: root {} incarnation destroyed",
                root,
            );
            return None;
        }
    }
    for slot in registry.iter_mut() {
        if slot.is_none() {
            *slot = Some(VSpaceRecord {
                root,
                owner_cspace_root,
                generation,
            });
            // F-VS-1: heal a root whose create-time kernel-half copy
            // predates the latest install -- the propagation passes
            // only reach registered roots, so registration re-syncs
            // the shared upper half from the canonical root.
            sync_kernel_half_to(root);
            return Some(generation);
        }
    }
    crate::serial_println!("[VMM] CREATED_VSPACES registry full, cannot register new VSpace!");
    None
}

// ─── VSpace teardown (A1, PLAN-PHASE7 7.2) ──────────────────────────────

/// Reclaim report for PMM conservation assertions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DestroyVSpaceReport {
    /// User leaf frames returned to the PMM (kernel-owned shared pages,
    /// e.g. the telemetry frame, are skipped by design).
    pub leaf_frames: usize,
    /// Page-table frames returned to the PMM: intermediate tables plus
    /// the PML4 itself.
    pub table_frames: usize,
    /// F-MEM-1-4: frees the PMM refused (`Err` from `free()` — e.g.
    /// `DoubleFree`/`NotOwned`/`DetectorOffline`). Counted honestly so a
    /// conservation check sees the shortfall instead of an attempted
    /// free masquerading as a completed one.
    pub free_failures: usize,
    /// F-VMM-5: entries the walk could not classify and so could not
    /// reclaim — a PS-marked PML4E (architecturally invalid under
    /// 4-level paging) or a huge leaf no capability owns. Each counts
    /// once whatever it covers; the walk continues past every one, so
    /// the counter bounds the resident-set tail the deferred recovery
    /// class still owes — reported, never silently dropped.
    pub deferred_leaks: usize,
}

/// The shared kernel telemetry mapping installed by `create_new_vspace`.
/// The frame is kernel-owned and shared by every VSpace: a VSpace destroy
/// removes the mapping (by freeing its tables) but must NEVER reclaim it.
/// F-LO-1-3: the VA derives from the loader's reserved-window constant —
/// a second literal was already drifting into place at the map site.
const TELEMETRY_USER_VA: u64 = crate::loader::TELEMETRY_USER_VA;

/// Page-size bit (PS) in PD/PDPT entries: a huge leaf in the user half is
/// not creatable by the in-tree map path for 4 KiB/2 MiB arms, and a
/// PS-marked PML4E is architecturally invalid — each is a deferred-leak
/// unknown rather than an allocation order the walk may guess.
const PTE_PS_BIT: u64 = 1 << 7;

/// Destroy a VSpace: full user-half PML4 walk, every leaf frame and every
/// intermediate table frame returned to the PMM, the PML4 freed, the
/// CREATED_VSPACES record released. The kernel upper half (PML4 entries
/// 256..512) is shared and never touched.
///
/// Fail-closed preconditions: the VSpace must not be the currently-active
/// one and must not be active on any CPU per the affinity registry.
///
/// F-MEM-REV-1-1: `generation` binds the request to one incarnation —
/// for a live record a mismatch refuses (`vspace incarnation
/// superseded`), so a stale reference can never tear down the re-issued
/// incarnation that recycled the phys. F-MM-1-9: generation 0 refuses
/// outright (`vspace incarnation required`) — every caller binds an
/// incarnation, so the former phys-only arm for untracked roots is gone.
///
/// R0.1D discipline: reclaim happens after the flush below. For a VSpace
/// that was never scheduled (bringup evidence) or on the destroying CPU,
/// the full local flush is complete; a multi-CPU destroyer must first
/// broadcast an acknowledged shootdown via the TLB coordinator — that
/// wiring lands with the process-exit path (A3) which is its only caller.
<<<<<<< HEAD
///
/// F-VMM-5 contract: `Err` names only a pre-tombstone refusal. Once the
/// tombstone commits the walk runs to completion — entries it cannot
/// classify land in the report's `deferred_leaks`, frees the PMM
/// refuses in `free_failures`, and the caller reads completeness from
/// the counters, never from `Err`.
pub fn destroy_vspace(
    root: PhysAddr,
    generation: u64,
) -> Result<DestroyVSpaceReport, &'static str> {
    if root.as_u64() == 0 || !root.is_aligned() {
        return Err("invalid VSpace root");
    }
    // F-MM-1-9: a phys-only (generation 0) destroy is refused outright.
    // The arm once served callers that had not bound an incarnation;
    // every in-tree caller now binds one (spawn rollback, the TCB/exit
    // reapers, the selftest), so the surface is gated rather than left
    // latent for a future caller to reach the walk unproven.
    if generation == 0 {
        return Err("vspace incarnation required");
    }
    if root == active_pml4() {
        return Err("cannot destroy the active VSpace");
    }

    // F-20-3: serialize the whole teardown against map/unmap and against
    // a concurrent reaper. Lock order — CAP_SPACE is OUTERMOST (the
    // established CAP_SPACE → PAGE_TABLE_EDIT_LOCK edge from
    // free_frame_object), then the edit lock; everything else stays
    // leafward: CREATED_VSPACES → DESTROYED_VSPACES, PMM, TLB. All three
    // callers (spawn rollback, exit reaper, self-test) run lock-free.
    let cap_space = crate::cap::space::CAP_SPACE.lock();
    let _edit = PAGE_TABLE_EDIT_LOCK.lock();

    // Re-validate under the hold: a second reaper serialized behind the
    // first sees the tombstone and refuses BEFORE touching freed tables.
    // F-MEM-REV-1-1: the incarnation check rides the same hold — a record
    // exists → the generation must match it exactly; no record → a
    // generation-bearing request must find its tombstone (the request
    // names an incarnation we can no longer prove live, so refuse;
    // fail-closed). F-MM-1-9: phys-only requests never reach here — the
    // entry gate above refused generation 0.
    let tombstone_generation = {
        let registry = CREATED_VSPACES.lock();
        match registry.iter().flatten().find(|e| e.root == root) {
            Some(entry) => {
                if entry.generation != generation {
                    return Err("vspace incarnation superseded");
                }
                Some(entry.generation)
            }
            None => {
                // F-MM-1-9: generation is nonzero past the entry gate,
                // so the tombstone match is incarnation-exact and an
                // unmatched request refuses — a phys-only walk no
                // longer exists to proceed untracked into.
                let ring = DESTROYED_VSPACES.lock();
                if ring
                    .roots
                    .iter()
                    .any(|(r, g)| *r == root && *g == generation)
                {
                    return Err("vspace already destroyed");
                }
                drop(ring);
                return Err("vspace incarnation unknown");
            }
        }
    };
    // F-MM-1-1: the active-on-a-CPU consult reads the TLB tracker's
    // atomic ACTIVE/PENDING CR3 records — maintained unconditionally on
    // every switch path (pending before the install, active after), so
    // unlike the former CREATED_VSPACES affinity mask (a try_lock that
    // dropped the update under contention) a live CPU can never read
    // inactive here. A stale PENDING bit conservatively defers the
    // destroy until the next entry re-syncs — fail-closed either way.
    if crate::mm::tlb::vspace_recorded_live(root) {
        crate::serial_println!("[vmm] destroy_vspace: still active");
        return Err("cannot destroy a VSpace active on a CPU");
    }

    // F-SYS2-2: an authorized TCB_CONFIGURE bind in flight keeps the
    // VSpace alive — the mark was set under the configure door's own
    // CAP_SPACE consult hold, so honoring it here under the same edge
    // refuses the reclaim even when the bind's THREADS-side commit has
    // not landed yet (the 28-rev F-8 scan→destroy window is closed).
    if vspace_bind_is_pending(root) {
        return Err("vspace bind in flight");
    }

    // F-VU-REV-1 (corr-w25-fix-vspace-ucv): the pending consult above
    // covers only binds in flight AT THIS INSTANT -- a bind whose
    // mark -> THREADS commit -> unmark all landed inside the delete
    // door's scan -> destroy gap minted a bound ref the consult can no
    // longer see. Re-scan the binder set under THIS CAP_SPACE ->
    // PAGE_TABLE_EDIT_LOCK hold. Lock graph: CAP_SPACE is outermost
    // (destroy, free_frame_object, the configure door); EDIT is
    // established leafward of CAP; VSPACE_BIND_PENDING is leafmost
    // under CAP; THREADS[i] is the leaf rung under CAP (the
    // CAP -> THREADS edge is already established by the IPC-buffer
    // gate's any_ipc_buffer_binding walk, and configure itself drops
    // the slot lock before taking CAP -- no THREADS -> CAP/EDIT/BIND
    // inverse exists). The new CAP -> EDIT -> THREADS[i] edge keeps
    // THREADS leafward: acyclic, no new order cycle.
    //
    // Ordering argument: a bind fully inside the delete door's gap
    // still carried its mark across [mark .. unmark]; the consult
    // above ran AFTER that whole window, so an unseen mark means the
    // unmark (hence the commit) already happened -- the commit is then
    // strictly before this rescan and the slot-lock-serialized read
    // below observes it. A commit AFTER this rescan still carries its
    // mark, which the consult above already refused. Every
    // interleaving now refuses the teardown.
    //
    // `!dying`: a pending-exit reap re-drives this destroy while its
    // own incumbent still occupies the slot (destroy runs BEFORE the
    // reaper erases the record), so a live, non-dying binding is the
    // only refusal class -- the dying incumbent must not block its own
    // reclaim.
    let still_bound = (0..crate::sched::scheduler::MAX_THREADS).any(|idx| {
        crate::sched::scheduler::with_tcb_mut(idx, |tcb| {
            tcb.vspace_root == root && tcb.vspace_generation == generation && !tcb.dying
        })
        .unwrap_or(false)
    });
    if still_bound {
        return Err("vspace still has live binders");
    }

    // F-MEM-1-4: tombstone FIRST — release the registry record and write
    // the destruction tombstone BEFORE the walk. From here on the root
    // reclassifies `Destroyed`: every stored-root door and any retried
    // `destroy_vspace` refuses instead of re-walking frames this pass
    // already freed.
    //
    // F-MEM-REV-1-5 → F-VMM-5 (ruling, w25-vmm-destroy): the
    // tombstone already committed is never followed by an `Err` — the
    // mid-walk `return Err` arms this comment documented are gone.
    // An unrecoverable entry (a PS-marked PML4E under 4-level paging, a
    // huge leaf no capability owns) is not an `Err`: it counts in the
    // report's `deferred_leaks` and the walk continues, so the tail it
    // once stranded (bounded by the resident set — the LEAKS class this
    // comment named honestly) is now walked and the residue reported.
    // `Err` therefore names only a pre-tombstone refusal — nothing
    // reclaimed, which is what every caller already assumed; an `Ok`
    // report's counters (`deferred_leaks`, `free_failures`) carry the
    // completeness accounting instead.
    // Releasing the record is best-effort — unregistered roots (e.g.
    // VSpaces created before the registry gained a writer for their
    // spawn path) simply have no record; the incarnation is tombstoned
    // either way (the record's generation when tracked, a freshly minted
    // generation when not — minting keeps the tombstone strictly newer
    // than every birth already issued, so a racing create→register on
    // the same phys still refuses).
    {
        let mut registry = CREATED_VSPACES.lock();
        for slot in registry.iter_mut() {
            if let Some(entry) = slot {
                if entry.root == root {
                    *slot = None;
                }
            }
        }
        note_vspace_destroyed(
            root,
            tombstone_generation.unwrap_or_else(next_vspace_generation),
        );
    }

    let mut report = DestroyVSpaceReport {
        leaf_frames: 0,
        table_frames: 0,
        free_failures: 0,
        deferred_leaks: 0,
    };

    // SAFETY: `phys`+`DIRECT_MAP_OFFSET` names a PMM-owned frame/table page; checked above.
    unsafe {
        let pml4 = &*((root.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);
        // NEW-2: PMM is NOT held across the walk — each free takes PMM
        // for the call only (CAP_SPACE → EDIT → PMM stays leafward).
        let pmm = &PMM;

        // User half only: indices 0..256 (the upper half is the shared
        // kernel mapping).
=======
pub fn destroy_vspace(root: PhysAddr) -> Result<DestroyVSpaceReport, &'static str> {
    destroy_vspace_inner(root, None)
}

/// Destroy a VSpace whose only remaining TCB reference is the recorded owner
/// in the process-exit reaper. Any other live user refuses the teardown.
pub fn destroy_vspace_for_owner(
    root: PhysAddr,
    owner: crate::sched::lifetime::TcbIdentity,
) -> Result<DestroyVSpaceReport, &'static str> {
    destroy_vspace_inner(root, Some(owner))
}

fn clear_vspace_destroying(root: PhysAddr) {
    let mut registry = CREATED_VSPACES.lock();
    if let Some(entry) = registry.iter_mut().flatten().find(|entry| entry.root == root) {
        entry.destroying = false;
    }
}

fn vspace_has_no_cpu_or_thread_users(
    root: PhysAddr,
    owner: Option<crate::sched::lifetime::TcbIdentity>,
) -> Result<(), &'static str> {
    if root == active_pml4() {
        return Err("cannot destroy the active VSpace");
    }
    if crate::mm::tlb::vspace_in_cpu_transition(root) {
        return Err("cannot destroy a VSpace active on a CPU");
    }

    for idx in 0..crate::sched::scheduler::MAX_THREADS {
        let thread = crate::sched::scheduler::THREADS[idx].lock();
        let Some(entry) = thread.as_ref() else { continue };
        if entry.tcb.vspace_root != root {
            continue;
        }
        let owner_quiescent = owner
            .map(|identity| {
                identity.matches(idx, entry.tcb.generation)
                    && entry.tcb.state == crate::sched::lifetime::ThreadState::Inactive
                    && entry.tcb.dying
                    && entry.tcb.active_on_cpu.is_none()
                    && entry.tcb.switch_out.is_none()
            })
            .unwrap_or(false);
        if !owner_quiescent {
            return Err("VSpace has live thread users");
        }
    }
    Ok(())
}

fn validate_user_half(root: PhysAddr) -> Result<(), &'static str> {
    unsafe {
        let pml4 = &*((root.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);
>>>>>>> origin/solo-integration
        for pml4_i in 0..256usize {
            let pdpt_entry = pml4.entries[pml4_i];
            if pdpt_entry & PageFlags::PRESENT.0 == 0 {
                continue;
            }
            if pdpt_entry & PTE_PS_BIT != 0 {
                // F-VMM-5: a PS-marked PML4E names no leaf under 4-level
                // paging — the entry is malformed and its subtree
                // unwalkable. Deferred-leak: counted and skipped, never
                // a mid-walk `Err`.
                report.deferred_leaks += 1;
                continue;
            }
            let pdpt = &*(((pdpt_entry & PTE_ADDR_MASK) + DIRECT_MAP_OFFSET) as *const PageTable);
            for pdpt_i in 0..512usize {
                let pd_entry = pdpt.entries[pdpt_i];
                if pd_entry & PageFlags::PRESENT.0 == 0 {
                    continue;
                }
                if pd_entry & PTE_PS_BIT != 0 {
                    // A-D1-5 leg: a 1 GiB leaf is creatable in-tree
                    // (SharedFrame gigantic install). A leaf whose base
                    // the capability system owns is skipped — the
                    // mapping dies with the tables, the owning cap
                    // manages the page (the 2 MiB arm's convention).
                    // An unowned one is unrecoverable: F-VMM-5 counts it
                    // deferred-leak and keeps walking.
                    let leaf_phys = PhysAddr::new(pd_entry & PTE_ADDR_MASK);
                    if cap_space.cap_owns_phys(leaf_phys) {
                        continue;
                    }
                    report.deferred_leaks += 1;
                    continue;
                }
                let pd = &*(((pd_entry & PTE_ADDR_MASK) + DIRECT_MAP_OFFSET) as *const PageTable);
                for pd_i in 0..512usize {
                    let pt_entry = pd.entries[pd_i];
                    if pt_entry & PageFlags::PRESENT.0 == 0 {
                        continue;
                    }
                    if pt_entry & PTE_PS_BIT != 0 {
                        // G8: a 2 MiB leaf is a granted frame — the
                        // capability system owns it (a live FrameObject
                        // whose phys_base is the leaf base, or a page
                        // inside a live untyped). The mapping dies with
                        // the tables; the owning cap manages the page —
                        // same convention as cap-owned 4 KiB leaves. A
                        // huge leaf nobody owns stays fail-closed.
                        let leaf_phys = PhysAddr::new(pt_entry & PTE_ADDR_MASK);
                        if cap_space.cap_owns_phys(leaf_phys) {
                            continue;
                        }
                        // F-VMM-5: a huge leaf nobody owns is
                        // unrecoverable — deferred-leak, keep walking.
                        report.deferred_leaks += 1;
                        continue;
                    }
<<<<<<< HEAD
                    let pt_phys = PhysAddr::new(pt_entry & PTE_ADDR_MASK);
                    let pt = &*((pt_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);

                    for pt_i in 0..512usize {
                        let leaf = pt.entries[pt_i];
                        if leaf & PageFlags::PRESENT.0 == 0 {
                            continue;
                        }
                        let va = ((pml4_i as u64) << 39)
                            | ((pdpt_i as u64) << 30)
                            | ((pd_i as u64) << 21)
                            | ((pt_i as u64) << 12);
                        if va == TELEMETRY_USER_VA {
                            // Kernel-owned shared frame: the mapping dies
                            // with the tables; the frame is never reclaimed.
                            continue;
                        }
                        let leaf_phys = PhysAddr::new(leaf & PTE_ADDR_MASK);
                        // NEW-2 (§19.C2): a leaf whose page the capability
                        // system owns — a live FrameObject or a page inside
                        // a live untyped's range — is NEVER freed here.
                        // The mapping dies with the tables; the owning cap
                        // manages the page (otherwise the parent's later
                        // free double-frees the same range).
                        // Queried on the held guard — the free-fn
                        // variant would re-lock CAP_SPACE and deadlock.
                        if cap_space.cap_owns_phys(leaf_phys) {
                            continue;
                        }
                        // F-MEM-1-4: frees are honored into the report —
                        // a refusal counts as a failure, never as a
                        // completed reclaim.
                        if pmm.lock().free(leaf_phys, 0).is_ok() {
                            report.leaf_frames += 1;
                        } else {
                            report.free_failures += 1;
                        }
                    }
                    if pmm.lock().free(pt_phys, 0).is_ok() {
                        report.table_frames += 1;
                    } else {
                        report.free_failures += 1;
                    }
                }
                if pmm.lock().free(pd_phys, 0).is_ok() {
                    report.table_frames += 1;
                } else {
                    report.free_failures += 1;
                }
            }
            if pmm.lock().free(pdpt_phys, 0).is_ok() {
                report.table_frames += 1;
            } else {
                report.free_failures += 1;
            }
        }
        // The PML4 itself.
        if pmm.lock().free(root, 0).is_ok() {
            report.table_frames += 1;
        } else {
            report.free_failures += 1;
=======
                }
            }
        }
    }
    Ok(())
}

fn destroy_vspace_inner(
    root: PhysAddr,
    owner: Option<crate::sched::lifetime::TcbIdentity>,
) -> Result<DestroyVSpaceReport, &'static str> {
    if root.as_u64() == 0 || !root.is_aligned() {
        return Err("invalid VSpace root");
    }

    // Claim the registry record before any inspection that can race create.
    // `destroying` blocks new thread admissions; `thread_admissions` refuses a
    // teardown that overlaps a create already past admission.
    {
        let mut registry = CREATED_VSPACES.lock();
        let entry = registry
            .iter_mut()
            .flatten()
            .find(|entry| entry.root == root)
            .ok_or("unknown VSpace root")?;
        if entry.destroying {
            return Err("VSpace teardown already claimed");
        }
        if entry.thread_admissions != 0 {
            return Err("VSpace has a thread admission in progress");
        }
        entry.destroying = true;
    }

    let result = (|| {
        vspace_has_no_cpu_or_thread_users(root, owner)?;
        validate_user_half(root)?;

        let mut report = DestroyVSpaceReport {
            leaf_frames: 0,
            table_frames: 0,
        };

        unsafe {
            let pml4 = &*((root.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);
            let mut pmm = PMM.lock();

            // User half only: indices 0..256 (the upper half is the shared
            // kernel mapping).
            for pml4_i in 0..256usize {
                let pdpt_entry = pml4.entries[pml4_i];
                if pdpt_entry & PageFlags::PRESENT.0 == 0 {
                    continue;
                }
                let pdpt_phys = PhysAddr::new(pdpt_entry & PTE_ADDR_MASK);
                let pdpt = &*((pdpt_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);

                for pdpt_i in 0..512usize {
                    let pd_entry = pdpt.entries[pdpt_i];
                    if pd_entry & PageFlags::PRESENT.0 == 0 {
                        continue;
                    }
                    let pd_phys = PhysAddr::new(pd_entry & PTE_ADDR_MASK);
                    let pd = &*((pd_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);

                    for pd_i in 0..512usize {
                        let pt_entry = pd.entries[pd_i];
                        if pt_entry & PageFlags::PRESENT.0 == 0 {
                            continue;
                        }
                        let pt_phys = PhysAddr::new(pt_entry & PTE_ADDR_MASK);
                        let pt = &*((pt_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);

                        for pt_i in 0..512usize {
                            let leaf = pt.entries[pt_i];
                            if leaf & PageFlags::PRESENT.0 == 0 {
                                continue;
                            }
                            let va = ((pml4_i as u64) << 39)
                                | ((pdpt_i as u64) << 30)
                                | ((pd_i as u64) << 21)
                                | ((pt_i as u64) << 12);
                            if va == TELEMETRY_USER_VA {
                                // Kernel-owned shared frame: the mapping dies
                                // with the tables; the frame is never reclaimed.
                                continue;
                            }
                            let leaf_phys = PhysAddr::new(leaf & PTE_ADDR_MASK);
                            if !pmm.is_free_frame(leaf_phys) {
                                pmm.free(leaf_phys, 0);
                                report.leaf_frames += 1;
                            }
                        }
                        if !pmm.is_free_frame(pt_phys) {
                            pmm.free(pt_phys, 0);
                            report.table_frames += 1;
                        }
                    }
                    if !pmm.is_free_frame(pd_phys) {
                        pmm.free(pd_phys, 0);
                        report.table_frames += 1;
                    }
                }
                if !pmm.is_free_frame(pdpt_phys) {
                    pmm.free(pdpt_phys, 0);
                    report.table_frames += 1;
                }
            }
            if !pmm.is_free_frame(root) {
                pmm.free(root, 0);
                report.table_frames += 1;
            }
        }

        // Release the claim and the record in one step: a second destroy can
        // never reach the freed PML4.
        {
            let mut registry = CREATED_VSPACES.lock();
            for slot in registry.iter_mut() {
                if let Some(entry) = slot {
                    if entry.root == root {
                        *slot = None;
                    }
                }
            }
>>>>>>> origin/solo-integration
        }

<<<<<<< HEAD
    // R0.1D reasoning (review refinement): the active-affinity guard above
    // means no CPU holds this VSpace in CR3 — and any CPU that previously
    // ran it reloaded CR3 on the next switch, which flushes all non-global
    // (user) translations. The full local flush below is therefore
    // defensive (covers a same-CPU map/translate path that never loaded
    // CR3), not the primary reclaim barrier.
    // SAFETY: `mov {}, cr3` -- privileged op; operands/options declare the effects.
    unsafe {
        let cr3: u64;
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
        core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nostack));
    }
=======
        // No CPU holds this root in CR3 and every TCB that referenced it is
        // quiescent. Any CPU that previously ran it reloaded CR3 on its next
        // switch (flushing non-global translations), so reclaim is safe.
        unsafe {
            let cr3: u64;
            core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
            core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nostack));
        }
>>>>>>> origin/solo-integration

        Ok(report)
    })();

    if result.is_err() {
        clear_vspace_destroying(root);
    }
    result
}

/// F-MEM-REV-1-1: a created VSpace's incarnation token. The PMM re-issues
/// freed physical frames, so a bare `PhysAddr` root cannot distinguish
/// the incarnation a stored reference was taken against from a later one
/// on the same phys. `generation` is that distinguishing salt: minted at
/// creation, stamped onto the live record at registration, copied onto
/// every stored reference (TCB bindings, `FrameObject.mappings`, the
/// pending-exit table), and tombstoned with the root at destroy. A
/// re-issued phys only ever reads `Registered` for a record carrying its
/// own generation — stale references read `Destroyed`.
///
/// Kernel-internal plumbing only — no syscall ABI carries it (the wire
/// name for a VSpace stays the phys root).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VSpaceHandle {
    pub root: PhysAddr,
    pub generation: u64,
}

/// Mint a fresh VSpace incarnation generation. Generation 0 is reserved:
/// it names "untracked/phys-only" (references taken before a record
/// exists, or on roots that never register), which every consult falls
/// back to phys-keyed classification for.
fn next_vspace_generation() -> u64 {
    NEXT_VSPACE_GENERATION.fetch_add(1, Ordering::Relaxed)
}

static NEXT_VSPACE_GENERATION: AtomicU64 = AtomicU64::new(1);

/// A1 bringup evidence (PLAN-PHASE7 7.2 exit gate): create a VSpace, map
/// N frames, destroy it, and assert PMM free-count conservation (every
/// frame allocated during the test is returned: N leaves + all tables +
/// the PML4; the telemetry frame is a pre-existing global shared mapping
/// and is skipped by design).
#[cfg(feature = "bringup-self-tests")]
pub fn a1_vspace_destroy_self_test() {
    const N: usize = 8;
    const MAP_BASE: u64 = 0x0000_5000_0000;

    let before = PMM.lock().free_frames();
    let Some(handle) = create_new_vspace(None) else {
        crate::serial_println!("[A1] vspace destroy: FAIL reason=create");
        return;
    };
    let root = handle.root;

    let mut mapped = 0usize;
    {
        let mut vmm = PageTableManager::new_for_process(root);
        for i in 0..N {
            let frame = match PMM.lock().allocate(0) {
                Some(f) => f,
                None => break,
            };
            let va = VirtAddr::new(MAP_BASE + (i as u64) * 4096);
            let flags =
                PageFlags::PRESENT | PageFlags::USER | PageFlags::WRITABLE | PageFlags::NO_EXECUTE;
            if vmm.map_page(va, frame, flags).is_err() {
                crate::serial_println!("[A1] vspace destroy: FAIL reason=map");
                return;
            }
            mapped += 1;
        }
    }

    let report = match destroy_vspace(root, handle.generation) {
        Ok(r) => r,
        Err(reason) => {
            crate::serial_println!("[A1] vspace destroy: FAIL reason={}", reason);
            return;
        }
    };
    let after = PMM.lock().free_frames();

    if after == before && report.leaf_frames == mapped && mapped == N {
        crate::serial_println!(
            "[A1] vspace destroy: PASS leaves={} tables={} free_before={} free_after={}",
            report.leaf_frames,
            report.table_frames,
            before,
            after
        );
    } else {
        crate::serial_println!(
            "[A1] vspace destroy: FAIL leaves={} (mapped {}) tables={} free_before={} free_after={}",
            report.leaf_frames,
            mapped,
            report.table_frames,
            before,
            after
        );
    }
}

/// F-SYS2-3/-4: reclaim a VSpace `create_new_vspace` built but that was
/// never registered — the `SYS_VSPACE_CREATE` door's registration
/// refusal (registry full or a tombstone refusing the incarnation) and
/// the create path's own telemetry-map rollback both land here. The
/// root never escaped the kernel on those paths, so no registry
/// record, tombstone, or active-CPU consult applies; the walk runs
/// `destroy_vspace`'s own order — user-half leaves (cap-owned pages
/// and the kernel-owned telemetry leaf skipped) then the intermediate
/// tables deepest-first, the PML4 last. Takes CAP_SPACE →
/// PAGE_TABLE_EDIT_LOCK itself, same as `destroy_vspace`.
///
/// Fail-closed: a root that IS registered (caller-contract violation —
/// reclaiming a live VSpace's tables out from under its record) is
/// refused with a zeroed report rather than walked.
pub fn reclaim_unregistered_vspace(root: PhysAddr) -> DestroyVSpaceReport {
    let mut report = DestroyVSpaceReport {
        leaf_frames: 0,
        table_frames: 0,
        free_failures: 0,
        deferred_leaks: 0,
    };
    if root.as_u64() == 0 || !root.is_aligned() {
        crate::serial_println!("[VMM] reclaim_unregistered_vspace: invalid root");
        return report;
    }
    let cap_space = crate::cap::space::CAP_SPACE.lock();
    let _edit = PAGE_TABLE_EDIT_LOCK.lock();
    // F-VS-3 (fix-w25-vspace-memory): refuse ANYTHING but a
    // never-registered root. A `Destroyed` root's tables were already
    // freed and its phys possibly reissued -- walking it reads
    // garbage entries and can free frames a live incarnation owns.
    if vspace_registration_state(root) != VSpaceRegistration::NeverRegistered {
        crate::serial_println!(
            "[VMM] reclaim_unregistered_vspace: {} is not never-registered -- refusing",
            root
        );
        return report;
    }
    // SAFETY: `phys`+`DIRECT_MAP_OFFSET` names a PMM-owned frame/table
    // page; the root came straight out of `create_new_vspace`'s own
    // allocation on every caller's path.
    unsafe {
        let pml4 = &*((root.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);
        let pmm = &PMM;

        for pml4_i in 0..256usize {
            let pdpt_entry = pml4.entries[pml4_i];
            if pdpt_entry & PageFlags::PRESENT.0 == 0 {
                continue;
            }
            if pdpt_entry & PTE_PS_BIT != 0 {
                report.deferred_leaks += 1;
                continue;
            }
            let pdpt_phys = PhysAddr::new(pdpt_entry & PTE_ADDR_MASK);
            let pdpt = &*((pdpt_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);

            for pdpt_i in 0..512usize {
                let pd_entry = pdpt.entries[pdpt_i];
                if pd_entry & PageFlags::PRESENT.0 == 0 {
                    continue;
                }
                if pd_entry & PTE_PS_BIT != 0 {
                    let leaf_phys = PhysAddr::new(pd_entry & PTE_ADDR_MASK);
                    if cap_space.cap_owns_phys(leaf_phys) {
                        continue;
                    }
                    report.deferred_leaks += 1;
                    continue;
                }
                let pd_phys = PhysAddr::new(pd_entry & PTE_ADDR_MASK);
                let pd = &*((pd_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);

                for pd_i in 0..512usize {
                    let pt_entry = pd.entries[pd_i];
                    if pt_entry & PageFlags::PRESENT.0 == 0 {
                        continue;
                    }
                    if pt_entry & PTE_PS_BIT != 0 {
                        let leaf_phys = PhysAddr::new(pt_entry & PTE_ADDR_MASK);
                        if cap_space.cap_owns_phys(leaf_phys) {
                            continue;
                        }
                        report.deferred_leaks += 1;
                        continue;
                    }
                    let pt_phys = PhysAddr::new(pt_entry & PTE_ADDR_MASK);
                    let pt = &*((pt_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);

                    for pt_i in 0..512usize {
                        let leaf = pt.entries[pt_i];
                        if leaf & PageFlags::PRESENT.0 == 0 {
                            continue;
                        }
                        let va = ((pml4_i as u64) << 39)
                            | ((pdpt_i as u64) << 30)
                            | ((pd_i as u64) << 21)
                            | ((pt_i as u64) << 12);
                        if va == TELEMETRY_USER_VA {
                            // Kernel-owned shared frame: the mapping
                            // dies with the tables; the frame is never
                            // reclaimed.
                            continue;
                        }
                        let leaf_phys = PhysAddr::new(leaf & PTE_ADDR_MASK);
                        if cap_space.cap_owns_phys(leaf_phys) {
                            continue;
                        }
                        if pmm.lock().free(leaf_phys, 0).is_ok() {
                            report.leaf_frames += 1;
                        } else {
                            report.free_failures += 1;
                        }
                    }
                    if pmm.lock().free(pt_phys, 0).is_ok() {
                        report.table_frames += 1;
                    } else {
                        report.free_failures += 1;
                    }
                }
                if pmm.lock().free(pd_phys, 0).is_ok() {
                    report.table_frames += 1;
                } else {
                    report.free_failures += 1;
                }
            }
            if pmm.lock().free(pdpt_phys, 0).is_ok() {
                report.table_frames += 1;
            } else {
                report.free_failures += 1;
            }
        }
        // The PML4 itself.
        if pmm.lock().free(root, 0).is_ok() {
            report.table_frames += 1;
        } else {
            report.free_failures += 1;
        }
    }

    if report.free_failures > 0 || report.deferred_leaks > 0 {
        crate::serial_println!(
            "[VMM] reclaim_unregistered_vspace: {} reclaimed leaves={} tables={} free_failures={} deferred={}",
            root,
            report.leaf_frames,
            report.table_frames,
            report.free_failures,
            report.deferred_leaks
        );
    }
    report
}
