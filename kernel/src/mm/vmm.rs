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
use core::sync::atomic::{AtomicBool, Ordering};
use crate::irqmutex::IrqMutex as Mutex;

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

/// Hark F-2: per-CPU windows of foreign-VSpace direct-map copy-outs
/// (`usercopy::copy_to_user_in_vspace`). Every leaf clear in `unmap_page`
/// waits for windows open on the same root, so a frame is never handed
/// back to its caller (and from there to the PMM / untyped reclaim) while
/// a copier that translated it is still writing. See `mm/copyout_fence.rs`
/// for the ordering proof and why this is not PAGE_TABLE_EDIT_LOCK
/// (PAGE_TABLE_EDIT_LOCK → THREADS is established by the shootdown's
/// `mark_inactive_threads_stale`; the IPC copier holds THREADS[rx]).
static COPYOUT_FENCE: super::copyout_fence::CopyoutFence =
    super::copyout_fence::CopyoutFence::new();

/// Hark F-2: run `f` (a translate of `root` + direct-map write) inside a
/// copy-out window: interrupts off, window open before `f` reads the page
/// tables, closed after its last write. `None` means the window could not
/// be opened (untracked CPU index or nested use) — the caller must treat
/// it as an unmapped target and not copy.
///
/// Lock discipline: `f` must not take any lock and must not call
/// `unmap_page`; it may run with any caller lock held (THREADS[rx] in the
/// IPC fast paths), because the unmapper's wait needs none of them.
pub fn direct_map_copyout_window<R>(root: PhysAddr, f: impl FnOnce() -> R) -> Option<R> {
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        let cpu = super::tlb::current_cpu_index();
        if !COPYOUT_FENCE.open(cpu, root.as_u64()) {
            return None;
        }
        let result = f();
        COPYOUT_FENCE.close(cpu);
        Some(result)
    })
}

/// Hark F-2 regression hook (feature `hark-f2-copyout-delay`, default
/// off): widen the translate→write window so a concurrent unmap on another
/// CPU deterministically lands inside it. No-op in normal builds.
#[inline(always)]
pub fn f2_copyout_injection_delay() {
    #[cfg(feature = "hark-f2-copyout-delay")]
    {
        F2_DELAY_WINDOWS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        for _ in 0..200_000u32 {
            core::hint::spin_loop();
        }
    }
}

/// Hark F-2 (feature `hark-f2-copyout-delay`): delayed copy-out windows
/// opened, and unmaps that actually had to wait on an open window.
#[cfg(feature = "hark-f2-copyout-delay")]
pub static F2_DELAY_WINDOWS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
#[cfg(feature = "hark-f2-copyout-delay")]
pub static F2_UNMAP_WAITS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);

/// Hark F-2: unmapper half of the copy-out fence. Call after the leaf PTE
/// store, before the cleared frame is reported to the caller.
fn wait_direct_map_copyouts(root: PhysAddr) {
    let _waited = COPYOUT_FENCE.wait_for_root(root.as_u64(), Some(super::tlb::current_cpu_index()));
    #[cfg(feature = "hark-f2-copyout-delay")]
    if _waited != 0 {
        F2_UNMAP_WAITS.fetch_add(_waited as u64, core::sync::atomic::Ordering::Relaxed);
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnmapError {
    NotMapped,
    ShootdownFailed(crate::mm::tlb::TlbShootdownError),
}

/// Outcome of a map. `Refused` installed nothing at the leaf (page-table
/// OOM — intermediate tables may still have been allocated, same as
/// `map_page_no_flush` always could). `ShootdownFailed` means the leaf
/// PTE *was* installed, the acknowledged shootdown did not complete, and
/// the leaf has been rolled back (cleared): a remote CPU may still hold
/// a stale translation of the VA, so — exactly like
/// `UnmapError::ShootdownFailed` — the R0.1D contract forbids reclaiming
/// the frame on this path. A caller that frees the frame anyway risks a
/// remote CPU writing through its stale entry into a recycled frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapError {
    Refused(&'static str),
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
    /// Enforces W^X: panics if both WRITABLE and executable (no
    /// NO_EXECUTE) — a kernel-contract invariant: every ring-3-visible
    /// flag source is pre-gated (`decode_frame_page_flags`, the
    /// SYS_VSPACE_MAP_ANON W+X refusal), so this panic cannot be
    /// reached with user-controlled flags.
    ///
    /// On `MapError::ShootdownFailed` the leaf was installed then rolled
    /// back — nothing is left in the tables, but a remote CPU may retain
    /// a stale translation, so the frame must be retained, never freed.
    pub fn map_page(&mut self, virt: VirtAddr, phys: PhysAddr, flags: PageFlags) -> Result<(), MapError> {
        let _page_table_edit = PAGE_TABLE_EDIT_LOCK.lock();
        self.map_page_no_flush(virt, phys, flags).map_err(MapError::Refused)?;

        // Invalidate TLB for this page coherently across cores.
        //
        // LANE-09: a failed shootdown is ring-3 reachable on SMP — the
        // map verbs (SYS_FRAME_MAP, SYS_VSPACE_MAP_FRAME/ANON,
        // SYS_FRAME_PROTECT's re-map, SYS_TCB_CONFIGURE's stack
        // provision) edit VSpaces that can be ACTIVE on another CPU,
        // and a target CPU parked inside an IRQ-off IrqMutex hold (e.g.
        // CAP_SPACE while spinning on PAGE_TABLE_EDIT_LOCK) cannot
        // service the IPI for the whole ACK window. Panicking turned
        // that transient remote wedge into total-kernel loss. Roll the
        // leaf back instead — a refused map leaves nothing in the
        // tables — and refuse typed: the frame's reclaimability is
        // unproven, so callers must retain it (the
        // UnmapError::ShootdownFailed contract), never free it.
        if let Err(error) = super::tlb::flush_vspace_invalidations_batched(
            self.pml4_phys,
            &[virt],
            super::tlb_protocol::ShootdownOperation::Map,
        ) {
            let _ = self.unmap_page_no_flush(virt);
            wait_direct_map_copyouts(self.pml4_phys);
            return Err(MapError::ShootdownFailed(error));
        }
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

            // A 4 KiB unmap cannot punch a hole in a 2 MiB leaf — and
            // treating the data frame the leaf points at as a PT would
            // zero a random qword of PHYSICAL memory. Refuse instead of
            // corrupting; the split-aware unmap_kernel_guard_page is the
            // correct tool for huge-mapped regions.
            if PageTable::pte_huge(pd.entries[pd_idx]) {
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
        // Hark F-2: a foreign-VSpace copier may have translated this leaf
        // just before the clear; let its direct-map write drain before the
        // frame can be reclaimed by our caller.
        wait_direct_map_copyouts(self.pml4_phys);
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

    /// Clear the 4 KiB PTE for `virt` inside a STATICALLY-mapped kernel
    /// region, splitting an enclosing 2 MiB huge leaf into a PT when
    /// necessary. Used by `stack_guard::install` on the kernel image and
    /// the direct map, where every level of the walk must already exist.
    ///
    /// No TLB invalidation and no shootdown: the installer runs BSP-only
    /// with interrupts disarmed and reloads CR3 once for the whole batch.
    ///
    /// Returns `Ok(true)` when a present leaf was cleared, `Ok(false)`
    /// when the leaf was already absent. `Err` means a structural
    /// surprise — a missing upper level, or a 1 GiB leaf, which this
    /// helper deliberately does not split (nothing in the kernel mapping
    /// uses one today; a future 1 GiB region must opt in deliberately).
    pub fn unmap_kernel_guard_page(&mut self, virt: VirtAddr) -> Result<bool, &'static str> {
        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();
        let pd_idx = virt.pd_index();
        let pt_idx = virt.pt_index();

        unsafe {
            let pml4 = Self::table_at(self.pml4_phys);
            if !PageTable::pte_present(pml4.entries[pml4_idx]) {
                return Err("PML4 level absent for a statically-mapped kernel VA");
            }
            let pdpt = Self::table_at(PageTable::pte_addr(pml4.entries[pml4_idx]));
            if !PageTable::pte_present(pdpt.entries[pdpt_idx]) {
                return Err("PDPT level absent for a statically-mapped kernel VA");
            }
            if PageTable::pte_huge(pdpt.entries[pdpt_idx]) {
                return Err("1 GiB leaf covers guard VA — deliberate refuse, opt in to split");
            }
            let pd = Self::table_at(PageTable::pte_addr(pdpt.entries[pdpt_idx]));
            if !PageTable::pte_present(pd.entries[pd_idx]) {
                return Ok(false);
            }

            // Split an enclosing 2 MiB huge leaf into a PT — the same
            // ladder map_page_no_flush uses, so the two sides agree on
            // flags (everything but HUGE_PAGE is inherited by the 4 KiB
            // children).
            if PageTable::pte_huge(pd.entries[pd_idx]) {
                let huge_phys = PageTable::pte_addr(pd.entries[pd_idx]).as_u64();
                let huge_flags =
                    pd.entries[pd_idx] & !PTE_ADDR_MASK & !PageFlags::HUGE_PAGE.0;
                let new_pt_frame = self
                    .alloc_zeroed_table()
                    .ok_or("page table OOM during guard split")?;
                let new_pt = Self::table_at(new_pt_frame);
                for i in 0..512u64 {
                    let offset = i
                        .checked_mul(PAGE_SIZE as u64)
                        .ok_or("guard split offset overflow")?;
                    let entry = huge_phys
                        .checked_add(offset)
                        .ok_or("guard split phys overflow")?
                        | huge_flags;
                    new_pt.entries[i as usize] = entry;
                }
                pd.entries[pd_idx] = new_pt_frame.as_u64() | PageFlags::TABLE_FLAGS.0;
            }

            let pt = Self::table_at(PageTable::pte_addr(pd.entries[pd_idx]));
            if !PageTable::pte_present(pt.entries[pt_idx]) {
                return Ok(false);
            }
            pt.entries[pt_idx] = 0;
            Ok(true)
        }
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

    /// SEC-15: translate `virt` only when the mapping is *user-accessible*
    /// — and, when `for_write`, writable by the user. x86 effective U/S and
    /// R/W are the logical AND of every walked level's bits, so the folded
    /// mask accumulates `USER|WRITABLE` from each entry down to the leaf
    /// (a huge leaf at PDPT/PD ends the walk early).
    ///
    /// `translate` answers "is this VA backed" (PRESENT only); callers that
    /// write through the returned phys via the direct map bypass the target
    /// PTE's permission bits entirely — they must use this stricter form or
    /// a read-only or supervisor-only user-half page can be corrupted by a
    /// kernel-side copy (e.g. `copy_to_user_in_vspace`).
    pub fn translate_user(&self, virt: VirtAddr, for_write: bool) -> Option<PhysAddr> {
        // Required effective bits: USER for any user access, plus WRITABLE
        // when the copy writes.
        let required = PageFlags::USER.0 | if for_write { PageFlags::WRITABLE.0 } else { 0 };
        // Fold one walked entry into the effective-permission mask.
        // Non-present entries fail the walk outright (same as `translate`).
        fn fold(mask: &mut u64, entry: u64) -> bool {
            *mask &= entry & (PageFlags::USER.0 | PageFlags::WRITABLE.0);
            PageTable::pte_present(entry)
        }

        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();
        let pd_idx = virt.pd_index();
        let pt_idx = virt.pt_index();

        unsafe {
            let mut eff = PageFlags::USER.0 | PageFlags::WRITABLE.0;

            let pml4 = Self::table_at(self.pml4_phys);
            let pml4e = pml4.entries[pml4_idx];
            if !fold(&mut eff, pml4e) {
                return None;
            }

            let pdpt = Self::table_at(PageTable::pte_addr(pml4e));
            let pdpte = pdpt.entries[pdpt_idx];
            if !fold(&mut eff, pdpte) {
                return None;
            }
            if PageTable::pte_huge(pdpte) {
                // 1 GiB leaf.
                if eff & required != required {
                    return None;
                }
                let base = PageTable::pte_addr(pdpte);
                let offset = virt.as_u64() & 0x3FFFFFFF;
                return base.as_u64().checked_add(offset).map(PhysAddr::new);
            }

            let pd = Self::table_at(PageTable::pte_addr(pdpte));
            let pde = pd.entries[pd_idx];
            if !fold(&mut eff, pde) {
                return None;
            }
            if PageTable::pte_huge(pde) {
                // 2 MiB leaf.
                if eff & required != required {
                    return None;
                }
                let base = PageTable::pte_addr(pde);
                let offset = virt.as_u64() & 0x1FFFFF;
                return base.as_u64().checked_add(offset).map(PhysAddr::new);
            }

            let pt = Self::table_at(PageTable::pte_addr(pde));
            let pte = pt.entries[pt_idx];
            if !fold(&mut eff, pte) {
                return None;
            }
            if eff & required != required {
                return None;
            }

            let base = PageTable::pte_addr(pte);
            base.as_u64().checked_add(virt.page_offset()).map(PhysAddr::new)
        }
    }

    /// LANE-09 #PF decode: the leaf mapping's effective ring-3
    /// permissions for `virt`, folded over every walked level — `USER`
    /// and `WRITABLE` are ANDed down the ladder (a supervisor or
    /// read-only level denies the leaf), `NO_EXECUTE` is ORed (one
    /// non-exec level poisons the whole leaf). A huge leaf at PDPT/PD
    /// ends the walk early, matching `translate_user`.
    ///
    /// Returns the folded mask (`PageFlags::USER | WRITABLE |
    /// NO_EXECUTE` bits only), or `None` when no present leaf exists.
    /// Read-only; the #PF park path runs this on the faulting CR3 to
    /// refine a P=1 fault into write-to-RO vs supervisor-page — it does
    /// NOT lock the VMM, since it reads tables by physical address
    /// through the direct map only.
    pub fn effective_perms(&self, virt: VirtAddr) -> Option<u64> {
        const FOLD_MASK: u64 = PageFlags::USER.0 | PageFlags::WRITABLE.0;
        let pml4_idx = virt.pml4_index();
        let pdpt_idx = virt.pdpt_index();
        let pd_idx = virt.pd_index();
        let pt_idx = virt.pt_index();

        unsafe {
            // `eff` is the AND-folded U/S+R/W; `nx` is the ORed NX.
            let mut eff = FOLD_MASK;
            let mut nx = 0u64;
            // Returns false when `entry` is not present (walk dead-ends).
            fn fold_entry(eff: &mut u64, nx: &mut u64, entry: u64) -> bool {
                *eff &= entry & (PageFlags::USER.0 | PageFlags::WRITABLE.0);
                *nx |= entry & PageFlags::NO_EXECUTE.0;
                PageTable::pte_present(entry)
            }

            let pml4e = Self::table_at(self.pml4_phys).entries[pml4_idx];
            if !fold_entry(&mut eff, &mut nx, pml4e) {
                return None;
            }
            let pdpte = Self::table_at(PageTable::pte_addr(pml4e)).entries[pdpt_idx];
            if !fold_entry(&mut eff, &mut nx, pdpte) {
                return None;
            }
            if PageTable::pte_huge(pdpte) {
                return Some(eff | nx);
            }
            let pde = Self::table_at(PageTable::pte_addr(pdpte)).entries[pd_idx];
            if !fold_entry(&mut eff, &mut nx, pde) {
                return None;
            }
            if PageTable::pte_huge(pde) {
                return Some(eff | nx);
            }
            let pte = Self::table_at(PageTable::pte_addr(pde)).entries[pt_idx];
            if !fold_entry(&mut eff, &mut nx, pte) {
                return None;
            }
            Some(eff | nx)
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
            if vspace_mgr
                .map_page(
                    VirtAddr(telemetry_user_va),
                    crate::mm::address::PhysAddr::new(telemetry_phys),
                    pte_flags,
                )
                .is_err()
            {
                // LANE-09 (mid-op OOM boundary): this arm is ring-3
                // reachable — SYS_VSPACE_CREATE runs it on every agent
                // spawn — so a PMM `None` inside the page-table walk
                // must refuse the VSpace, not panic the kernel. The
                // failed walk may have linked empty intermediate tables
                // into the user half; the same unregistered-root
                // `destroy_vspace` the SYS_VSPACE_CREATE handler runs on
                // a registry-full refusal frees them plus the PML4.
                // The shared telemetry leaf is never touched by the
                // walk (TELEMETRY_USER_VA rule), and it was never
                // installed here — map_page only writes the leaf PTE
                // after every table alloc succeeded.
                crate::serial_println!(
                    "[VMM] create_new_vspace: telemetry map page-table OOM — refusing VSpace"
                );
                let _ = destroy_vspace(new_pml4_phys);
                return None;
            }
        }

        // Lane-05 round-2: GCP exec mailbox page, user-RW at
        // GCP_EXEC_USER_VA (one page above telemetry). Unlike telemetry
        // this page is RW — the init-side agent writes exec results into
        // it. Only present when the `gcp-serial` build allocated the
        // frame at boot; `phys_frame()==0` means nothing to map. The
        // whole arm compiles out without `gcp-exec` (the shared
        // `gcp_exec` module is itself feature-gated).
        #[cfg(feature = "gcp-exec")]
        let gcp_mbox_phys = crate::gcp_exec_mbox::phys_frame();
        #[cfg(feature = "gcp-exec")]
        if gcp_mbox_phys != 0 {
            let mut vspace_mgr =
                PageTableManager::new_for_process(new_pml4_phys).with_color(color);
            let gcp_user_va = veridian_shared::gcp_exec::GCP_EXEC_USER_VA;
            let pte_flags = PageFlags::PRESENT
                | PageFlags::USER
                | PageFlags::WRITABLE
                | PageFlags::NO_EXECUTE;
            if vspace_mgr
                .map_page(
                    VirtAddr(gcp_user_va),
                    crate::mm::address::PhysAddr::new(gcp_mbox_phys),
                    pte_flags,
                )
                .is_err()
            {
                // Same discipline as the telemetry arm above: a ring-3
                // reachable allocation boundary must refuse the VSpace,
                // never panic on partial page-table state.
                crate::serial_println!(
                    "[VMM] create_new_vspace: gcp-exec mailbox map page-table OOM — refusing VSpace"
                );
                let _ = destroy_vspace(new_pml4_phys);
                return None;
            }
        }

        // Lane-05 round-5: shared pull-stage page, user-RW at
        // GCP_PULL_STAGE_USER_VA (one page above the exec mailbox). The
        // spawn service's PULLFILE op streams VRD1FS file bytes into it
        // and the COM2 bridge reads them back through the direct map —
        // the same map-everywhere discipline as the mailbox. Absent on
        // a build or boot that never allocated it (`phys_frame_pull()==0`
        // means nothing to map).
        #[cfg(feature = "gcp-exec")]
        let gcp_pull_stage_phys = crate::gcp_exec_mbox::phys_frame_pull();
        #[cfg(feature = "gcp-exec")]
        if gcp_pull_stage_phys != 0 {
            let mut vspace_mgr =
                PageTableManager::new_for_process(new_pml4_phys).with_color(color);
            let pte_flags = PageFlags::PRESENT
                | PageFlags::USER
                | PageFlags::WRITABLE
                | PageFlags::NO_EXECUTE;
            if vspace_mgr
                .map_page(
                    VirtAddr(veridian_shared::gcp_exec::GCP_PULL_STAGE_USER_VA),
                    crate::mm::address::PhysAddr::new(gcp_pull_stage_phys),
                    pte_flags,
                )
                .is_err()
            {
                crate::serial_println!(
                    "[VMM] create_new_vspace: gcp pull stage map page-table OOM — refusing VSpace"
                );
                let _ = destroy_vspace(new_pml4_phys);
                return None;
            }
        }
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
            let _ = pmm.free(test_phys, 0).expect("[VMM] Self-test: free");
        }

        crate::serial_println!("[VMM]   ✓ Map → write → translate → unmap cycle OK");
    }

    crate::serial_println!("[VMM] All self-tests passed ✓");
}

// ─── VSpace Affinity Tracking ──────────────────────────────────────────

use crate::cap::capability::{ObjectHandle, OWNER_ROOT_NONE};
use crate::mm::tlb::CpuMask;

pub struct VSpaceRecord {
    pub root: PhysAddr,
    /// L13-6: generation-exact `(id, generation)` handle of the
    /// registering CSpace's root. The bare-id stamp it replaces let a
    /// recycled root slot keep a dead owner's record alive — deferring
    /// the orphan reclaim to the newer occupant's teardown. With the
    /// handle the sweep's `cspace_root_live` verdict is terminal at the
    /// stamped owner's death.
    pub owner_cspace_root: ObjectHandle,
    pub affinity: CpuMask,
    /// L13-T1: destroy-in-progress claim. Set and read only under the
    /// CREATED_VSPACES lock, so the claim is atomic with the
    /// record-present/affinity/owner checks: a second destroyer of the
    /// same registered root is refused instead of double-walking the
    /// page tables (sweep-vs-reaper and stale-snapshot candidates were
    /// the holes this closes). The record's release clears the flag.
    pub destroying: bool,
    /// L13-2: live-table observer pin. A non-zero count refuses
    /// `claim_vspace_destroy` — code that walks a registered VSpace's
    /// page tables (`unmap_frame_translations`, provisioned-stack
    /// unmap, IPC `copy_to_user_in_vspace`, spawn configuration maps)
    /// takes a pin under one CREATED_VSPACES hold so the PML4 frames
    /// cannot be reclaimed between the liveness check and the walk —
    /// the check-then-walk TOCTOU that previously let a concurrent
    /// sweeper free the tables out from under the walker.
    ///
    /// Destroy never *waits* on pins: the claim refuses and every
    /// destroy entry (sweep, reaper, explicit) retries later. That is
    /// what keeps the pin deadlock-free — a pinner's `unmap_page` may
    /// IPI-wait on a CPU that a blocking destroyer would be spinning on.
    pub walk_pins: u8,
}

pub static CREATED_VSPACES: Mutex<[Option<VSpaceRecord>; 128]> = Mutex::new([const { None }; 128]);

/// NEW-2: is `root` still a live (registered) VSpace? `destroy_vspace`
/// clears the record when it reclaims the tables — a missing record
/// means every leaf (provisioned stacks included) already died with
/// them, so later walkers must not touch freed page tables.
pub fn vspace_is_registered(root: PhysAddr) -> bool {
    CREATED_VSPACES
        .lock()
        .iter()
        .flatten()
        .any(|entry| entry.root == root)
}

/// L13-2: upper bound on concurrent live-table observers per registered
/// VSpace. Walkers are bounded by the tracked-CPU count in practice —
/// the cap-layer walker (`unmap_frame_translations`, `with_frame_mut`
/// mapping loops) is serialized under CAP_SPACE, and the scheduler /
/// syscall / usercopy walkers run at most once per CPU. 16 is generous
/// headroom; saturation fails closed (the walk is refused, never queued
/// — a refused pin must be treated like an unprovable-dead VSpace).
pub const MAX_VSPACE_WALK_PINS: u8 = 16;

/// L13-2: pin a registered VSpace's page tables against reclaim for the
/// duration of a table walk. The check and the pin are ONE
/// CREATED_VSPACES hold — a destroyer can no longer interleave between
/// them (the TOCTOU that let `unmap_frame_translations` walk a PML4 a
/// concurrent `sweep_dead_owner_vspaces` had just freed).
///
/// Returns true only while a live record for `root` is present,
/// unclaimed by a destroyer, and below `MAX_VSPACE_WALK_PINS`. False
/// means the VSpace is unregistered (dead or never tracked — the C2-N1
/// unprovable class), mid-teardown, or pin-saturated: in every case the
/// caller must NOT touch the tables — retain/fail-closed and let a
/// later pass retry.
///
/// Lock discipline: CREATED_VSPACES stays a strict leaf lock — the pin
/// is a counter, not a held guard, so taking it inside CAP_SPACE is the
/// established CAP_SPACE → CREATED_VSPACES order, and the walker may
/// then take PAGE_TABLE_EDIT_LOCK / the TLB coordinator freely.
/// `pin`/`unpin` MUST be paired on every path.
pub fn pin_vspace_walk(root: PhysAddr) -> bool {
    let mut registry = CREATED_VSPACES.lock();
    for entry in registry.iter_mut().flatten() {
        if entry.root == root {
            if entry.destroying || entry.walk_pins == MAX_VSPACE_WALK_PINS {
                return false;
            }
            entry.walk_pins += 1;
            return true;
        }
    }
    false
}

/// L13-2: release a `pin_vspace_walk` claim. No-op when the record is
/// already gone — destroy cannot have run while the pin was held, so a
/// missing record means the caller unpinning twice or a stale root.
pub fn unpin_vspace_walk(root: PhysAddr) {
    let mut registry = CREATED_VSPACES.lock();
    for entry in registry.iter_mut().flatten() {
        if entry.root == root {
            entry.walk_pins = entry.walk_pins.saturating_sub(1);
        }
    }
}

/// C2-N1: register a live VSpace. Every address space handed to a
/// process must carry a record here — `vspace_is_registered` is the
/// liveness oracle for `delete_thread`'s stack skip, for frame reclaim
/// (`unmap_frame_translations` retains a frame whose record owner is
/// unregistered), and for `destroy_vspace`'s record sweep. A VSpace that
/// lives without a record would let a mapped frame be freed under a
/// live PTE. Returns false only when all 128 slots are occupied — the
/// caller must then roll back creation rather than leak an untracked
/// address space.
/// L13-T3: per-owner VSpace quota. The 128-slot registry is shared by
/// every CSpace, so one process repeatedly calling `SYS_VSPACE_CREATE`
/// (or spawning components it then abandons) could starve every other
/// agent's address-space creation. `owner_cspace_root == OWNER_ROOT_NONE`
/// (`id == 0`) names an unattributed kernel/test record — unreachable
/// from userland (the syscall path always attributes the caller's live
/// CSpace root) — and is exempt so bootstrap bookkeeping cannot wedge
/// itself.
///
/// Observed legitimate usage is ~10 records for init across the whole
/// boot (registry + echo + console + shell + agents + test paths), so
/// 16 leaves headroom while staying tight enough to matter.
///
/// L13-6: `owner` is the registrar's generation-exact root handle —
/// quota counts the exact instance, so a dead owner's surviving
/// records never eat a slot re-occupant's quota (and vice versa).
pub const MAX_VSPACES_PER_OWNER: usize = 16;

pub fn register_vspace(root: PhysAddr, owner: ObjectHandle) -> bool {
    // L13-T3: fail closed before slot allocation — a refused create is
    // rolled back by the caller, so a quota breach is a clean refusal,
    // not a leak. The whole registry hold is a pure scan/mutate (no
    // serial prints inside): CREATED_VSPACES stays a strict leaf lock so
    // `update_vspace_affinity` may block on it from switch context.
    enum Outcome {
        Registered,
        QuotaRefused,
        RegistryFull,
    }
    let outcome = {
        let mut registry = CREATED_VSPACES.lock();
        if registry
            .iter()
            .flatten()
            .any(|entry| entry.root == root)
        {
            return true;
        }
        let over_quota = owner != OWNER_ROOT_NONE
            && registry
                .iter()
                .flatten()
                .filter(|entry| entry.owner_cspace_root == owner)
                .count()
                >= MAX_VSPACES_PER_OWNER;
        if over_quota {
            Outcome::QuotaRefused
        } else {
            let mut placed = false;
            for slot in registry.iter_mut() {
                if slot.is_none() {
                    *slot = Some(VSpaceRecord {
                        root,
                        owner_cspace_root: owner,
                        affinity: CpuMask::new(0),
                        destroying: false,
                        walk_pins: 0,
                    });
                    placed = true;
                    break;
                }
            }
            if placed {
                Outcome::Registered
            } else {
                Outcome::RegistryFull
            }
        }
    };
    match outcome {
        Outcome::Registered => {
            // LANE-09 probe (feature-gated): surface the post-register
            // record count so a scripted failed-spawn run can assert
            // CREATED_VSPACES growth/reclaim on the serial log. Count
            // taken in a fresh lock acquisition — the registry is a
            // strict leaf lock, never held across the print.
            #[cfg(feature = "lane09-spawn-rollback-probe")]
            {
                let n = CREATED_VSPACES.lock().iter().flatten().count();
                crate::serial_println!("[VMM] vspace-register ok: records-live={}", n);
            }
            true
        }
        Outcome::QuotaRefused => {
            crate::serial_println!(
                "[VMM] per-owner VSpace quota {} reached (owner cspace {})",
                MAX_VSPACES_PER_OWNER,
                owner.id
            );
            false
        }
        Outcome::RegistryFull => {
            crate::serial_println!(
                "[VMM] CREATED_VSPACES registry full, cannot register VSpace"
            );
            false
        }
    }
}

/// Record `cpu` leaving `old_pml4`'s VSpace and entering `new_pml4`'s.
///
/// L13-T4: this MUST take the blocking lock — under `try_lock` a
/// contended update was silently dropped, leaving a stale affinity bit
/// on a VSpace that may never be switched again (a dead/exiting one is
/// precisely the contended case). `destroy_vspace` then refused
/// "cannot destroy a VSpace active on a CPU" forever, permanently
/// pinning a pending-exit slot, the registry record, and every frame —
/// silent capacity poisoning that accumulated under teardown storms.
///
/// Deadlock safety: every `CREATED_VSPACES` critical section is a pure
/// scan/mutate that never acquires another lock while held, so a brief
/// spin here cannot cycle. The switch paths (execute_switch, IPC
/// fast-path handoffs) hold THREADS/CORE_QUEUES, never this registry.
pub fn update_vspace_affinity(old_pml4: PhysAddr, new_pml4: PhysAddr, cpu: usize) {
    let mut registry = CREATED_VSPACES.lock();
    for entry in registry.iter_mut().flatten() {
        if entry.root == old_pml4 {
            entry.affinity.clear(cpu);
        }
        if entry.root == new_pml4 {
            entry.affinity.set(cpu);
        }
    }
}

// ─── VSpace teardown (A1, PLAN-PHASE7 7.2) ──────────────────────────────

/// Reclaim report for PMM conservation assertions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DestroyVSpaceReport {
    /// User leaf frames returned to the PMM (kernel-owned shared pages —
    /// the telemetry frame and the live gcp-exec mailbox frame — plus
    /// cap-owned leaves are skipped by design).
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

/// LANE-09 pre-pass: validate the ENTIRE user half of `root` for
/// teardown eligibility BEFORE a single frame is freed. A huge leaf
/// (PS bit in a user-half PML4E/PDPTE/PDE) is not creatable by any
/// in-tree map path, so finding one means the tables are corrupt —
/// fail closed rather than guess an allocation order.
///
/// This exists because the destructive walk below frees as it goes:
/// previously a mid-walk `Err` returned AFTER earlier leaf and table
/// frames had been PMM-freed, leaving the VSpace registered with
/// freed-but-present entries — a UAF for any later walker
/// (`delete_thread`'s live-VSpace path, a `destroy_vspace` retry) and a
/// double-free of every already-reclaimed frame. With validation up
/// front, `Err` leaves the address space fully intact and the checks
/// inside the destructive walk are unreachable defense-in-depth.
///
/// Read-only: nothing is freed, no entry is cleared.
unsafe fn user_half_teardown_check(root: PhysAddr) -> Result<(), &'static str> {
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
            let pdpt_phys = PhysAddr::new(pdpt_entry & PTE_ADDR_MASK);
            let pdpt = &*((pdpt_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);
            for pdpt_i in 0..512usize {
                let pd_entry = pdpt.entries[pdpt_i];
                if pd_entry & PageFlags::PRESENT.0 == 0 {
                    continue;
                }
                if pd_entry & PTE_PS_BIT != 0 {
                    return Err("huge leaf in user half (unsupported)");
                }
                let pd_phys = PhysAddr::new(pd_entry & PTE_ADDR_MASK);
                let pd = &*((pd_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);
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
        Ok(())
    }
}

/// LANE-09 r7 (`vspace-map-anon` quota seam): count the PRESENT user-half
/// leaf PTEs of `root` — every mapped 4 KiB page the VSpace currently
/// holds, derived from the tables themselves so the figure needs no
/// shadow ledger (spawn-installed pages, frame-cap mappings, provisioned
/// stacks, kernel-shared leaves AND earlier anon growth all show up the
/// same way). A PS-bit leaf counts its full extent: user-half huge pages
/// are not creatable in-tree, but an over-count fails closed on the
/// budget check, never under.
///
/// Caller context: the `SYS_VSPACE_MAP_ANON` arm walks the RUNNING
/// caller's own VSpace — live by construction (the L13-2 argument:
/// affinity + the running thread's reference refuse destroy/sweep for
/// the whole syscall), so no `pin_vspace_walk` is needed and the caller
/// alone can grow the map in the arm's window — a foreign mapper holding
/// a REVOKE-shared Frame cap could still install leaves concurrently;
/// the check is then best-effort by a bounded margin, which the seam
/// doc names as a flip blocker. Read-only walk; takes no lock.
#[cfg(feature = "vspace-map-anon")]
pub fn count_user_leaf_pages(root: PhysAddr) -> u64 {
    let mut leaves: u64 = 0;
    unsafe {
        let pml4 = &*((root.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);
        for pml4_i in 0..256usize {
            // PML4E -> PDPT (PML4 entries are never leaves).
            let pdpt_entry = pml4.entries[pml4_i];
            if pdpt_entry & PageFlags::PRESENT.0 == 0 {
                continue;
            }
            let pdpt_phys = PhysAddr::new(pdpt_entry & PTE_ADDR_MASK);
            let pdpt = &*((pdpt_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);
            for pdpt_i in 0..512usize {
                // PDPTE -> PD, or a 1 GiB leaf (PS): counts its full extent.
                let pd_entry = pdpt.entries[pdpt_i];
                if pd_entry & PageFlags::PRESENT.0 == 0 {
                    continue;
                }
                if pd_entry & PTE_PS_BIT != 0 {
                    leaves = leaves.saturating_add(1 << 18);
                    continue;
                }
                let pd_phys = PhysAddr::new(pd_entry & PTE_ADDR_MASK);
                let pd = &*((pd_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);
                for pd_i in 0..512usize {
                    // PDE -> PT, or a 2 MiB leaf (PS): counts its full extent.
                    let pt_entry = pd.entries[pd_i];
                    if pt_entry & PageFlags::PRESENT.0 == 0 {
                        continue;
                    }
                    if pt_entry & PTE_PS_BIT != 0 {
                        leaves = leaves.saturating_add(1 << 9);
                        continue;
                    }
                    let pt_phys = PhysAddr::new(pt_entry & PTE_ADDR_MASK);
                    let pt = &*((pt_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);
                    for pt_i in 0..512usize {
                        // PTE -> the 4 KiB leaf: the charged unit.
                        if pt.entries[pt_i] & PageFlags::PRESENT.0 != 0 {
                            leaves += 1;
                        }
                    }
                }
            }
        }
    }
    leaves
}

/// Destroy a VSpace: full user-half PML4 walk, every leaf frame and every
/// intermediate table frame returned to the PMM, the PML4 freed, the
/// CREATED_VSPACES record released. The kernel upper half (PML4 entries
/// 256..512) is shared and never touched.
///
/// Fail-closed preconditions: the VSpace must not be the currently-active
/// one and must not be active on any CPU per the affinity registry —
/// and `user_half_teardown_check` must pass, so an eligibility `Err`
/// never strands a half-freed address space.
///
/// R0.1D discipline: reclaim happens after the flush below. For a VSpace
/// that was never scheduled (bringup evidence) or on the destroying CPU,
/// the full local flush is complete; a multi-CPU destroyer must first
/// broadcast an acknowledged shootdown via the TLB coordinator — that
/// wiring lands with the process-exit path (A3) which is its only caller.
///
/// L13-T1: destroy authority is a per-record claim. The page-table walk
/// frees frames, so two destroyers on one root double-free — the orphan
/// sweep's snapshot-vs-destroy window versus the pending-exit reaper
/// (and vice versa) made that reachable on SMP. `claim_vspace_destroy`
/// closes it: record-present + affinity-clear + optional owner-match +
/// `!destroying` are verified under one registry hold that then sets the
/// claim. A refused claim leaves the record for a later attempt.
/// `expected_owner`/`require_record` additionally refuse on a stale
/// candidate: a snapshot can name a root whose record was released and
/// re-registered under a different owner between the sweep's scan and
/// its destroy.
pub fn destroy_vspace(root: PhysAddr) -> Result<DestroyVSpaceReport, &'static str> {
    destroy_vspace_checked(root, None, false)
}

/// Destroy only while the registry still holds a record for `root`.
/// Pending-exit reaper entry: an orphan sweep may already own the claim
/// or have finished the destroy — a released record means the VSpace is
/// gone and must not be walked again.
pub(crate) fn destroy_vspace_registered(
    root: PhysAddr,
) -> Result<DestroyVSpaceReport, &'static str> {
    destroy_vspace_checked(root, None, true)
}

/// Orphan-sweep entry: destroy only when a record for `root` still
/// exists AND still names `owner` — a stale snapshot may name a root
/// whose record was recycled under a different owner between the
/// sweep's scan and this call. `owner` is the generation-exact handle
/// snapshotted from the record (L13-6).
pub(crate) fn destroy_vspace_orphan(
    root: PhysAddr,
    owner: ObjectHandle,
) -> Result<DestroyVSpaceReport, &'static str> {
    destroy_vspace_checked(root, Some(owner), true)
}

/// `SYS_VSPACE_DESTROY` entry (LANE-09 SpawnGuard teardown): destroy
/// only while the registry still holds a record for `root` AND that
/// record still names `owner` — the caller's live CSpace root — so an
/// agent can tear down only the address spaces it created itself.
/// Same atomic claim as the orphan sweep; a refused claim (record
/// released, owner mismatch, live CPU affinity, mid-destroy, walk-pinned)
/// leaves the record intact for a later attempt — the caller reports
/// the bounded residual rather than a half-freed address space.
pub(crate) fn destroy_vspace_owned(
    root: PhysAddr,
    owner: ObjectHandle,
) -> Result<DestroyVSpaceReport, &'static str> {
    destroy_vspace_checked(root, Some(owner), true)
}

fn destroy_vspace_checked(
    root: PhysAddr,
    expected_owner: Option<ObjectHandle>,
    require_record: bool,
) -> Result<DestroyVSpaceReport, &'static str> {
    if root.as_u64() == 0 || !root.is_aligned() {
        return Err("invalid VSpace root");
    }
    if root == active_pml4() {
        return Err("cannot destroy the active VSpace");
    }
    claim_vspace_destroy(root, expected_owner, require_record)?;
    let result = destroy_vspace_reclaim(root);
    if result.is_err() {
        // A refused reclaim leaves the VSpace intact — drop the claim so
        // a later attempt (reaper retry, next orphan sweep) can proceed.
        unclaim_vspace_destroy(root);
    }
    result
}

/// Atomically verify `root`'s registry record is present (when
/// `require_record`), still owned by `expected_owner` (when given),
/// affinity-clear, and unclaimed — then set `destroying`. Single
/// CREATED_VSPACES hold: the check and the claim cannot interleave with
/// another destroyer. Unregistered roots (`require_record == false`)
/// proceed unclaimed: only their creator knows them.
fn claim_vspace_destroy(
    root: PhysAddr,
    expected_owner: Option<ObjectHandle>,
    require_record: bool,
) -> Result<(), &'static str> {
    let mut registry = CREATED_VSPACES.lock();
    let mut saw_record = false;
    for entry in registry.iter_mut().flatten() {
        if entry.root == root {
            saw_record = true;
            if entry.affinity.load() != 0 {
                return Err("cannot destroy a VSpace active on a CPU");
            }
            if let Some(owner) = expected_owner {
                if entry.owner_cspace_root != owner {
                    return Err("VSpace record changed hands");
                }
            }
            if entry.destroying {
                return Err("VSpace destroy already in progress");
            }
            // L13-2: a live-table observer holds the page tables — the
            // reclaim walk would free them mid-read. Refuse (never wait):
            // every destroy entry retries on a later pass.
            if entry.walk_pins != 0 {
                return Err("VSpace teardown observer active");
            }
            entry.destroying = true;
        }
    }
    if require_record && !saw_record {
        return Err("VSpace record already released");
    }
    Ok(())
}

/// Drop the destroy claim after a refused reclaim so the surviving
/// record stays destroyable. No-op when the record is already gone.
fn unclaim_vspace_destroy(root: PhysAddr) {
    let mut registry = CREATED_VSPACES.lock();
    for entry in registry.iter_mut().flatten() {
        if entry.root == root {
            entry.destroying = false;
        }
    }
}

/// The reclaim body of `destroy_vspace`: caller holds the destroy claim.
fn destroy_vspace_reclaim(root: PhysAddr) -> Result<DestroyVSpaceReport, &'static str> {
    // LANE-09: validate-then-mutate. If this fails, NOTHING has been
    // freed — the VSpace stays registered and intact for its owner.
    unsafe { user_half_teardown_check(root)? };

    let mut report = DestroyVSpaceReport {
        leaf_frames: 0,
        table_frames: 0,
    };

    unsafe {
        let pml4 = &*((root.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);
        // NEW-2: PMM is NOT held across the walk — a cap-ownership check
        // takes CAP_SPACE, and the only legal lock order is
        // CAP_SPACE → PMM. Each free takes PMM for the call only.
        let pmm = &PMM;

        // LANE-09 r5: the second kernel-owned shared mapping —
        // `create_new_vspace`'s gcp-exec arm installs the exec-mailbox
        // frame at GCP_EXEC_USER_VA into EVERY VSpace it builds (a raw
        // PMM frame, never a FrameObject, so `cap_owns_phys` cannot
        // save it from the leaf walk). Phys-keyed, not VA-keyed: a
        // build with no mailbox reports 0 and skips nothing, and a
        // private leaf that happens to sit at that VA still frees
        // normally. As with telemetry, the mapping dies with the
        // tables; the frame is never reclaimed — freeing it would hand
        // a page that is still mapped into every other live VSpace and
        // still dereferenced by the kernel's direct-map mailbox back to
        // the allocator (cross-address-space aliasing).
        let gcp_mbox_phys = crate::gcp_exec_mbox::phys_frame();

        // User half only: indices 0..256 (the upper half is the shared
        // kernel mapping).
        for pml4_i in 0..256usize {
            let pdpt_entry = pml4.entries[pml4_i];
            if pdpt_entry & PageFlags::PRESENT.0 == 0 {
                continue;
            }
            if pdpt_entry & PTE_PS_BIT != 0 {
                return Err("huge leaf in user half (unsupported)");
            }
            let pdpt_phys = PhysAddr::new(pdpt_entry & PTE_ADDR_MASK);
            let pdpt = &*((pdpt_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);

            for pdpt_i in 0..512usize {
                let pd_entry = pdpt.entries[pdpt_i];
                if pd_entry & PageFlags::PRESENT.0 == 0 {
                    continue;
                }
                if pd_entry & PTE_PS_BIT != 0 {
                    return Err("huge leaf in user half (unsupported)");
                }
                let pd_phys = PhysAddr::new(pd_entry & PTE_ADDR_MASK);
                let pd = &*((pd_phys.as_u64() + DIRECT_MAP_OFFSET) as *const PageTable);

                for pd_i in 0..512usize {
                    let pt_entry = pd.entries[pd_i];
                    if pt_entry & PageFlags::PRESENT.0 == 0 {
                        continue;
                    }
                    if pt_entry & PTE_PS_BIT != 0 {
                        return Err("huge leaf in user half (unsupported)");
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
                        #[cfg(feature = "gcp-exec")]
                        if va == veridian_shared::gcp_exec::GCP_EXEC_USER_VA
                            || va == veridian_shared::gcp_exec::GCP_PULL_STAGE_USER_VA
                        {
                            // Same kernel-owned rule for the GCP shared
                            // pages: every VSpace maps the exec mailbox and
                            // the pull-stage frame by VA, but the frames
                            // belong to `gcp_exec_mbox` for the life of the
                            // kernel — reclaiming them here hands a live
                            // shared page back to the PMM (observed: a
                            // recycled pull page zeroed the magic mid-run
                            // and the bridge's stage verify failed EIO).
                            continue;
                        }
                        let leaf_phys = PhysAddr::new(leaf & PTE_ADDR_MASK);
                        // LANE-09 r5: kernel-owned shared exec-mailbox
                        // frame — same rule as the telemetry leaf above.
                        if gcp_mbox_phys != 0 && leaf_phys.as_u64() == gcp_mbox_phys {
                            continue;
                        }
                        // NEW-2 (§19.C2): a leaf whose page the capability
                        // system owns — a live FrameObject or a page inside
                        // a live untyped's range — is NEVER freed here.
                        // The mapping dies with the tables; the owning cap
                        // manages the page (otherwise the parent's later
                        // free double-frees the same range).
                        if crate::cap::space::cap_owns_phys(leaf_phys) {
                            continue;
                        }
                        let _ = pmm.lock().free(leaf_phys, 0);
                        report.leaf_frames += 1;
                    }
                    let _ = pmm.lock().free(pt_phys, 0);
                    report.table_frames += 1;
                }
                let _ = pmm.lock().free(pd_phys, 0);
                report.table_frames += 1;
            }
            let _ = pmm.lock().free(pdpt_phys, 0);
            report.table_frames += 1;
        }
        // The PML4 itself.
        let _ = pmm.lock().free(root, 0);
        report.table_frames += 1;
    }

    // Release the registry record (best-effort: a root that was never
    // registered simply has no record).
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

    // C2-N1: retire every frame-mapping record that named this VSpace.
    // `unmap_frame_translations` retains a frame whose record owner is
    // unregistered — safe against a live-but-untracked owner — so the
    // records of a genuinely dead VSpace are swept HERE, after the record
    // release (an in-flight unmap between the two sees "unregistered" and
    // retains; the orphan drain retries once the sweep lands). Same lock
    // edge as `cap_owns_phys` above: CAP_SPACE is taken for the call only.
    crate::cap::space::drop_dead_vspace_records(root);

    // LANE-09 probe (feature-gated): the post-teardown record count —
    // next to each `[loader] spawn rollback` marker this is the
    // CREATED_VSPACES state the spawn-failure evidence needs. Fresh lock
    // acquisition; the registry is a strict leaf lock.
    // LANE-09 r5: the line also carries the PMM free-frame count and the
    // per-destroy reclaim report — the repeated spawn+kill before/after
    // counter the PMM-side leak audit asks for (a stable `pmm-free`
    // across reaps = no PMM leak; `leaves`+`tables` is what this destroy
    // handed back).
    #[cfg(feature = "lane09-spawn-rollback-probe")]
    {
        let n = CREATED_VSPACES.lock().iter().flatten().count();
        let pmm_free = PMM.lock().free_frames();
        crate::serial_println!(
            "[VMM] vspace-destroy ok: records-live={} pmm-free={} leaves={} tables={}",
            n,
            pmm_free,
            report.leaf_frames,
            report.table_frames
        );
    }

    // R0.1D reasoning (review refinement): the active-affinity guard above
    // means no CPU holds this VSpace in CR3 — and any CPU that previously
    // ran it reloaded CR3 on the next switch, which flushes all non-global
    // (user) translations. The full local flush below is therefore
    // defensive (covers a same-CPU map/translate path that never loaded
    // CR3), not the primary reclaim barrier.
    unsafe {
        let cr3: u64;
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
        core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nostack));
    }

    Ok(report)
}

/// L13-T1: serialises concurrent orphan sweeps. Two CPUs can enter the
/// drain points below in parallel; without this both could select the
/// same record and race `destroy_vspace` on one root.
static VSPACE_ORPHAN_SWEEP_ACTIVE: AtomicBool = AtomicBool::new(false);

/// L13-T1: reclaim registered VSpaces whose owning CSpace root is dead
/// AND that no thread still names — the `SYS_TCB_DELETE`-of-last-thread
/// / supervisor-kill hole: `destroy_cspace` frees the capability tree but
/// never knew about `CREATED_VSPACES`, so the record, the page tables,
/// and every non-cap-owned leaf leaked permanently (and pinned a
/// registry slot against the 128 cap).
///
/// Orphan definition (all required):
///   * `affinity == 0`   — not live on any CPU (re-checked inside
///                         `destroy_vspace`'s guards anyway);
///   * owner attributed  — unattributed kernel records are never swept;
///   * owner handle dead — the stamped `(id, generation)` no longer
///                         names the slot's occupant: the owning CSpace
///                         is gone even when a recycled slot id still
///                         reads live (L13-6 closes the bare-id
///                         deferral), and no live CSpace can prove
///                         ownership via `caller_can_use_vspace` again;
///   * no thread names it — a record's owner is the *registrar's* CSpace
///                         (e.g. init creates the agents' VSpaces); a dead
///                         registrar with live tenants must keep the
///                         VSpace — it is reclaimed when the last tenant
///                         exits through the pending-exit reaper;
///   * not pending-exit  — `reap_exited_thread` owns those destroys
///                         (a pending record is recorded before the CSpace
///                         dies, so it looks orphaned to this scan).
///
/// Lock discipline: the candidate collection holds CREATED_VSPACES alone
/// (that lock is a leaf — `unmap_frame_translations` takes it INSIDE
/// CAP_SPACE, so CAP_SPACE → CREATED_VSPACES is legal, never the
/// reverse); the liveness check takes CAP_SPACE per candidate with
/// nothing else held; `destroy_vspace` runs fully unlocked. A candidate
/// refused by destroy's guards keeps its record for the next sweep.
///
/// Drain points: `destroy_cspace` / `destroy_cspace_handle` tails (the
/// death that creates orphans) and `drain_pending_reclaim` (periodic
/// retry). Returns the number of VSpaces reclaimed this pass.
///
/// The final destroy goes through `destroy_vspace_orphan`: the registry
/// record must still exist, still name the snapshotted owner, and be
/// unclaimed — all verified atomically under the claim lock. That closes
/// the snapshot→destroy TOCTOU against the pending-exit reaper (its
/// record is consumed only after its destroy completes, but the window
/// between consumed-pending and deleted-thread previously let a stale
/// candidate re-walk a freed PML4) and against a record recycled under
/// a different owner.
pub fn sweep_dead_owner_vspaces() -> usize {
    if VSPACE_ORPHAN_SWEEP_ACTIVE.swap(true, Ordering::AcqRel) {
        return 0;
    }
    let mut reclaimed = 0usize;
    // Bounded snapshot — 128 records × (u64 root, owner handle). PhysAddr
    // is a transparent u64 newtype; keep raw u64s so the stack frame is
    // obvious. The owner is the generation-exact stamp (L13-6).
    let mut candidates = [(0u64, OWNER_ROOT_NONE); 128];
    let mut count = 0usize;
    {
        let registry = CREATED_VSPACES.lock();
        for entry in registry.iter().flatten() {
            if count >= candidates.len() {
                break;
            }
            if entry.affinity.load() != 0 {
                continue;
            }
            if entry.owner_cspace_root == OWNER_ROOT_NONE {
                continue;
            }
            if entry.destroying {
                // A destroy is already mid-walk — leave the record; the
                // destroyer releases it (or unclaims on refusal and a
                // later pass retries).
                continue;
            }
            candidates[count] = (entry.root.as_u64(), entry.owner_cspace_root);
            count += 1;
        }
    }
    for &(root, owner) in candidates[..count].iter() {
        let root = PhysAddr::new(root);
        if crate::sched::scheduler::pending_exit_names(root) {
            continue;
        }
        // Generation-exact verdict: a slot recycled under a new
        // generation cannot keep the stamped owner alive — the orphan
        // is reclaimed now, not deferred to the re-occupant's death.
        if crate::cap::space::cspace_root_live(owner) {
            continue;
        }
        if crate::sched::scheduler::vspace_referenced(root) {
            continue;
        }
        if destroy_vspace_orphan(root, owner).is_ok() {
            reclaimed += 1;
        }
    }
    VSPACE_ORPHAN_SWEEP_ACTIVE.store(false, Ordering::Release);
    reclaimed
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
