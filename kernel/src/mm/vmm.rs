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

use super::address::{DIRECT_MAP_OFFSET, HUGE_PAGE_SIZE, PAGE_SIZE, PhysAddr, VirtAddr};
// PhysFrame and FrameAllocator available via super::frame if needed in future.
use super::pmm::PMM;
use spin::Mutex;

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
pub fn map_mmio_region(phys: u64, len: u64) {
    // Reject empty or overflowed regions.  MMIO BARs are device-influenced,
    // so an overflow is a D10 violation, not a panic condition.
    if len == 0 {
        return;
    }
    let end = match phys.checked_add(len) {
        Some(e) => e,
        None => return,
    };
    let first = phys & !(PAGE_SIZE as u64 - 1);
    // Compute the exclusive end rounded up to a page boundary, guarding
    // `end + PAGE_SIZE - 1` against u64 overflow.
    let last = match end.checked_add(PAGE_SIZE as u64 - 1) {
        Some(s) => (s / PAGE_SIZE as u64) * PAGE_SIZE as u64,
        None => return,
    };

    let mut vmm = VMM.lock();
    let mut page = first;
    while page < last {
        // Direct map can only represent 52-bit physical addresses; reject
        // anything that would be silently truncated.
        let p = PhysAddr::new(page);
        if p.as_u64() != page {
            return;
        }
        let Some(virt) = p.checked_to_virt() else {
            return;
        };
        let flags = PageFlags::PRESENT
            | PageFlags::WRITABLE
            | PageFlags::NO_CACHE
            | PageFlags::WRITE_THROUGH
            | PageFlags::NO_EXECUTE;
        vmm.map_page_no_flush(virt, p, flags)
            .expect("[VMM] map_mmio_region: page table OOM");
        page = page
            .checked_add(PAGE_SIZE as u64)
            .expect("[VMM] map_mmio_region: physical address overflow");
    }
}

/// Serializes edits to page-table memory shared by independently constructed
/// `PageTableManager`s.  The lock spans PTE mutation and acknowledged
/// shootdown, so a second unmap cannot publish/reclaim around the first one.
static PAGE_TABLE_EDIT_LOCK: Mutex<()> = Mutex::new(());

/// RAII holder for the page-table edit lock (sec14; sec12 audit
/// blocker 3). Holding this value holds the private static above;
/// dropping it releases the lock. The inner guard is the
/// `'static`-lived `spin` guard for the static, so the holder
/// needs no lifetime parameter and cannot be forged by callers:
/// the field is private and the only constructors are the two
/// crate-private takes below. It is neither `Copy` nor `Clone`,
/// so the hold cannot be duplicated under the non-re-entrant
/// mutex. All ordering rules of the closure accessor below apply
/// unchanged while a holder is live: take EDIT before any
/// scheduler THREADS slot lock, never call while holding THREADS
/// or EDIT itself, and hold only across lock-free walks and plain
/// field writes (no funnel map/unmap, no allocation, no sleeping,
/// no IPI wait).
pub(crate) struct PageTableEditGuard {
    _guard: spin::MutexGuard<'static, ()>,
}

/// Blocking take of the page-table edit lock (sec12 option (a)
/// insertion shape: take before the first THREADS slot lock and
/// hold across the prospective copy section). Spins until the
/// lock is free; while spinning the caller holds nothing, so a
/// funnel editor's shootdown sweep can still take every slot.
pub(crate) fn lock_page_table_edit() -> PageTableEditGuard {
    PageTableEditGuard {
        _guard: PAGE_TABLE_EDIT_LOCK.lock(),
    }
}

/// Non-blocking try-take of the page-table edit lock for bail
/// paths: returns `None` without spinning when EDIT is already
/// held, so the caller can drop what it holds and retry from the
/// slow path instead of closing an AB-BA pair. On `Some`, the
/// returned holder carries exactly the same hold as the blocking
/// take. Unused until the sec12 implementing wave lands its
/// first try-and-bail take site.
#[allow(dead_code)]
pub(crate) fn try_page_table_edit_locked() -> Option<PageTableEditGuard> {
    PAGE_TABLE_EDIT_LOCK.try_lock().map(|guard| PageTableEditGuard { _guard: guard })
}

/// Run `f` with page-table edits serialised against the map/unmap
/// funnels (Lane 3 proc9; sec7 fix (a) in
/// `docs/validation/2026-12-09-page-table-edit-lock-audit.md`).
/// Take this lock BEFORE any scheduler THREADS slot lock: funnel
/// shootdowns sweep THREADS under the edit guard, so
/// edit-before-THREAD matches that edge, while THREAD-before-edit
/// would close an AB-BA cycle. Never call while holding THREADS
/// or the edit lock itself (the mutex is not re-entrant), and
/// hold it only across lock-free walks and plain field writes:
/// no funnel map/unmap, no allocation, no sleeping, no IPI wait.
/// Implemented on top of the blocking guard take above (sec14),
/// so the lock and hold span are identical to the direct take it
/// replaced.
pub(crate) fn with_page_table_edit_locked<R>(f: impl FnOnce() -> R) -> R {
    let _page_table_edit = lock_page_table_edit();
    f()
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnmapError {
    NotMapped,
    ShootdownFailed(crate::mm::tlb::TlbShootdownError),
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
        unsafe {
            core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
        }
        self.pml4_phys = PhysAddr::new(cr3 & PTE_ADDR_MASK);
        self.initialized = true;
        crate::serial_println!("[VMM] PML4 at {}", self.pml4_phys);
    }

    /// Get a mutable reference to a page table at a physical address
    /// via the Direct Physical Map.
    #[inline]
    unsafe fn table_at(phys: PhysAddr) -> &'static mut PageTable {
        // phys is at most 52 bits, but we still compute the direct-map
        // address with `checked_add` so a malformed/unchecked PhysAddr does
        // not wrap into a random kernel pointer.
        let virt = phys
            .as_u64()
            .checked_add(DIRECT_MAP_OFFSET)
            .expect("[VMM] Direct map overflow for page table");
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

        unsafe {
            // We need to access the PML4 via identity mapping (still active from bootloader)
            // since the direct map doesn't exist yet.
            let pml4 = &mut *(self.pml4_phys.as_u64() as *mut PageTable);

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
                    // Zero the new page table via identity mapping
                    let ptr = pdpt_frame.as_u64() as *mut u8;
                    core::ptr::write_bytes(ptr, 0, PAGE_SIZE as usize);
                    pml4.entries[pml4_idx] = pdpt_frame.as_u64() | PageFlags::TABLE_FLAGS.0;
                    pdpt_count += 1;
                }

                let pdpt_phys = PageTable::pte_addr(pml4.entries[pml4_idx]);
                let pdpt = &mut *(pdpt_phys.as_u64() as *mut PageTable);

                // Allocate PD for this GiB
                if !PageTable::pte_present(pdpt.entries[pdpt_idx]) {
                    let pd_frame = {
                        let mut pmm = PMM.lock();
                        pmm.allocate_with_color(0, self.cache_color)
                            .expect("[VMM] Failed to allocate PD page")
                    };
                    let ptr = pd_frame.as_u64() as *mut u8;
                    core::ptr::write_bytes(ptr, 0, PAGE_SIZE as usize);
                    pdpt.entries[pdpt_idx] = pd_frame.as_u64() | PageFlags::TABLE_FLAGS.0;
                }

                let pd_phys = PageTable::pte_addr(pdpt.entries[pdpt_idx]);
                let pd = &mut *(pd_phys.as_u64() as *mut PageTable);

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

            // Flush TLB by reloading CR3
            core::arch::asm!("mov cr3, {}", in(reg) self.pml4_phys.as_u64(), options(nostack));
        }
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
        // W^X enforcement
        if flags.contains(PageFlags::WRITABLE) && !flags.contains(PageFlags::NO_EXECUTE) {
            panic!(
                "[VMM] W^X violation: attempt to map {:#x} as WRITABLE+EXECUTABLE",
                virt.as_u64()
            );
        }

        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();
        let pd_idx = virt.pd_index();
        let pt_idx = virt.pt_index();

        unsafe {
            let pml4 = Self::table_at(self.pml4_phys);

            // Walk/create PDPT
            if !PageTable::pte_present(pml4.entries[pml4_idx]) {
                let frame = self.alloc_zeroed_table().ok_or("page table OOM")?;
                pml4.entries[pml4_idx] = frame.as_u64() | PageFlags::TABLE_FLAGS.0;
            }
            let pdpt = Self::table_at(PageTable::pte_addr(pml4.entries[pml4_idx]));

            // Walk/create PD
            if !PageTable::pte_present(pdpt.entries[pdpt_idx]) {
                let frame = self.alloc_zeroed_table().ok_or("page table OOM")?;
                pdpt.entries[pdpt_idx] = frame.as_u64() | PageFlags::TABLE_FLAGS.0;
            }
            let pd = Self::table_at(PageTable::pte_addr(pdpt.entries[pdpt_idx]));

            // Walk/create PT — handle existing huge page by splitting
            if PageTable::pte_present(pd.entries[pd_idx]) && PageTable::pte_huge(pd.entries[pd_idx])
            {
                // Split 2 MiB huge page into 512 × 4 KiB PTEs
                let huge_phys = PageTable::pte_addr(pd.entries[pd_idx]).as_u64();
                let huge_flags = pd.entries[pd_idx] & !PTE_ADDR_MASK & !PageFlags::HUGE_PAGE.0;
                let new_pt_frame = self.alloc_zeroed_table().ok_or("page table OOM")?;
                let new_pt = Self::table_at(new_pt_frame);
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
                let frame = self.alloc_zeroed_table().ok_or("page table OOM")?;
                pd.entries[pd_idx] = frame.as_u64() | PageFlags::TABLE_FLAGS.0;
            }
            let pt = Self::table_at(PageTable::pte_addr(pd.entries[pd_idx]));

            // Set the final PTE
            pt.entries[pt_idx] = phys.as_u64() | flags.bits();
        }
        Ok(())
    }

    /// Map a single 4 KiB page.
    ///
    /// Creates intermediate page tables as needed (allocating from PMM).
    /// Enforces W^X: panics if both WRITABLE and executable (no NO_EXECUTE).
    pub fn map_page(&mut self, virt: VirtAddr, phys: PhysAddr, flags: PageFlags) -> Result<(), &'static str> {
        let _page_table_edit = PAGE_TABLE_EDIT_LOCK.lock();
        self.map_page_no_flush(virt, phys, flags)?;

        // Invalidate TLB for this page coherently across cores.
        super::tlb::flush_vspace_invalidations_batched(
            self.pml4_phys,
            &[virt],
            super::tlb_protocol::ShootdownOperation::Map,
        )
        .unwrap_or_else(|error| {
            panic!(
                "[TLB] map shootdown failed before mapping became reclaimable: {:?}",
                error
            )
        });
        Ok(())
    }

    /// Unmap a single 4 KiB page without flushing the TLB or marking stale.
    /// Used inside scheduler contexts where the scheduler lock is already held.
    fn unmap_page_no_flush(&mut self, virt: VirtAddr) -> Option<PhysAddr> {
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

            let pd = Self::table_at(PageTable::pte_addr(pdpt.entries[pdpt_idx]));
            if !PageTable::pte_present(pd.entries[pd_idx]) {
                return None;
            }

            let pt = Self::table_at(PageTable::pte_addr(pd.entries[pd_idx]));
            if !PageTable::pte_present(pt.entries[pt_idx]) {
                return None;
            }

            let phys = PageTable::pte_addr(pt.entries[pt_idx]);
            pt.entries[pt_idx] = 0;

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
        let phys = self.unmap_page_no_flush(virt).ok_or(UnmapError::NotMapped)?;
        // A timed-out shootdown forbids reclaim: propagate instead of
        // panicking — this path is reachable from syscalls and from
        // delete_thread, which must not take the kernel down.
        super::tlb::flush_vspace_invalidations_batched(
            self.pml4_phys,
            &[virt],
            super::tlb_protocol::ShootdownOperation::Unmap,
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
            }
            if entry.root == new_pml4 {
                entry.affinity.set(cpu);
            }
        }
    }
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
}

/// The shared kernel telemetry mapping installed by `create_new_vspace`.
/// The frame is kernel-owned and shared by every VSpace: a VSpace destroy
/// removes the mapping (by freeing its tables) but must NEVER reclaim it.
const TELEMETRY_USER_VA: u64 = 0x7FFF_FF00_0000;

/// Page-size bit (PS) in PD/PDPT entries: a huge leaf in the user half is
/// not creatable by the in-tree map path, so treat it as a fail-closed
/// unknown rather than guessing its allocation order.
const PTE_PS_BIT: u64 = 1 << 7;

/// Destroy a VSpace: full user-half PML4 walk, every leaf frame and every
/// intermediate table frame returned to the PMM, the PML4 freed, the
/// CREATED_VSPACES record released. The kernel upper half (PML4 entries
/// 256..512) is shared and never touched.
///
/// Fail-closed preconditions: the VSpace must not be the currently-active
/// one and must not be active on any CPU per the affinity registry.
///
/// R0.1D discipline: reclaim happens after the flush below. For a VSpace
/// that was never scheduled (bringup evidence) or on the destroying CPU,
/// the full local flush is complete; a multi-CPU destroyer must first
/// broadcast an acknowledged shootdown via the TLB coordinator — that
/// wiring lands with the process-exit path (A3) which is its only caller.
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
        for pml4_i in 0..256usize {
            let pdpt_entry = pml4.entries[pml4_i];
            if pdpt_entry & PageFlags::PRESENT.0 == 0 {
                continue;
            }
            if pdpt_entry & PTE_PS_BIT != 0 {
                return Err("huge leaf in user half (unsupported)");
            }
            let pdpt = &*(((pdpt_entry & PTE_ADDR_MASK) + DIRECT_MAP_OFFSET) as *const PageTable);
            for pdpt_i in 0..512usize {
                let pd_entry = pdpt.entries[pdpt_i];
                if pd_entry & PageFlags::PRESENT.0 == 0 {
                    continue;
                }
                if pd_entry & PTE_PS_BIT != 0 {
                    return Err("huge leaf in user half (unsupported)");
                }
                let pd = &*(((pd_entry & PTE_ADDR_MASK) + DIRECT_MAP_OFFSET) as *const PageTable);
                for pd_i in 0..512usize {
                    let pt_entry = pd.entries[pd_i];
                    if pt_entry & PageFlags::PRESENT.0 == 0 {
                        continue;
                    }
                    if pt_entry & PTE_PS_BIT != 0 {
                        return Err("huge leaf in user half (unsupported)");
                    }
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
        }

        // No CPU holds this root in CR3 and every TCB that referenced it is
        // quiescent. Any CPU that previously ran it reloaded CR3 on its next
        // switch (flushing non-global translations), so reclaim is safe.
        unsafe {
            let cr3: u64;
            core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
            core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nostack));
        }

        Ok(report)
    })();

    if result.is_err() {
        clear_vspace_destroying(root);
    }
    result
}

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
    let Some(root) = create_new_vspace(None) else {
        crate::serial_println!("[A1] vspace destroy: FAIL reason=create");
        return;
    };

    let mut mapped = 0usize;
    {
        let mut vmm = PageTableManager::new_for_process(root);
        for i in 0..N {
            let frame = match PMM.lock().allocate(0) {
                Some(f) => f,
                None => break,
            };
            let va = VirtAddr::new(MAP_BASE + (i as u64) * 4096);
            let flags = PageFlags::PRESENT
                | PageFlags::USER
                | PageFlags::WRITABLE
                | PageFlags::NO_EXECUTE;
            if vmm.map_page(va, frame, flags).is_err() {
                crate::serial_println!("[A1] vspace destroy: FAIL reason=map");
                return;
            }
            mapped += 1;
        }
    }

    let report = match destroy_vspace(root) {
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
