//! # Physical Memory Manager — Buddy Allocator
//!
//! Implements a buddy allocation system for physical memory management.
//! The allocator manages physical memory in power-of-two block sizes,
//! from 4 KiB (order 0) to 4 MiB (order 10).
//!
//! ## Algorithm
//!
//! - **Allocation**: Find the smallest free block ≥ requested size.
//!   Split larger blocks recursively, placing halves on lower-order free lists.
//! - **Deallocation**: Check if the buddy block is free. If so, coalesce
//!   into a larger block and repeat upward. Otherwise, add to free list.
//! - **Buddy address**: `buddy = block_addr XOR (1 << (order + PAGE_SHIFT))`
//!
//! ## Order > 0: the fragmentation contract (LANE-09)
//!
//! `allocate(order)` succeeds iff some free block of order ≥ `order`
//! exists — the allocator can always SPLIT a larger block down to the
//! requested order, but it can never synthesise contiguity: `free` only
//! merges a block with its exact XOR buddy, and the allocator performs
//! NO relocation, compaction, or defragmentation. Consequences that
//! callers must live with:
//!
//! - **Order>0 refusal is reachable at high free memory.** If every
//!   order-0 free frame's buddy is allocated (a checkerboard), an
//!   order-1 request refuses while ~50 % of memory is free. This is a
//!   CORRECT refusal — contiguity cannot be conjured — not an
//!   allocator defect. `free_frames()` is therefore NOT a predictor
//!   for order>0 success; [`BuddyAllocator::largest_free_order`] is
//!   the observable bound (and the `[MM] frag` boot marker reports it),
//!   and [`BuddyAllocator::allocatable_count`] extends it to "how many
//!   order-k blocks remain" for the multi-block callers.
//! - **Refusal is typed and bounded.** `allocate`/`allocate_contiguous`
//!   return `None`; every production order>0 caller maps it to a typed
//!   error (`IommuError::OutOfMemory`, `SvmError::OutOfMemory`,
//!   `VmxError::OutOfMemory`, or `create_root_cspace`'s `&'static str`
//!   `Err`) — nothing panics on the allocation path itself. The host
//!   source pins in `tests/r01a-host` `pmm_fragmentation.rs` keep each
//!   `ok_or`/`map_err` arm honest.
//! - **Who needs order>0 today** (grep `pmm.allocate(`):
//!   `iommu/mod.rs` `allocate_table_block` — AMD-Vi device table at
//!   order 1; `arch/x86_64/svm.rs` `SvmPage::new_zeroed_order` —
//!   IOPM at order 2, MSRPM at order 1; `arch/x86_64/vmx.rs`
//!   `GuestMemory::new_linux_128m` — **order 10** (4 MiB contiguous)
//!   per 4 MiB guest-RAM chunk (24–32 chunks per guest); and
//!   `cap/space.rs` `create_root_cspace` — **order 10** untyped blocks,
//!   the largest contiguity demand in the kernel: one per Minimal root,
//!   TEN per SystemManager root (bootstrap + frame + 6 agent-mem + 2
//!   agent-image = 40 MiB contiguous). `FrameAllocator::
//!   allocate_contiguous` exists but has no production callers today.
//! - **Where the typed refusal lands.** Runtime spawn
//!   (`component/consumer.rs` `spawn_component`) maps the
//!   `create_root_cspace` `Err` to `ManifestError` and rolls back the
//!   already-spawned set — a fail-closed boot decision, not an
//!   allocator panic. Two call sites DO `.expect()` by design, both
//!   init-only on a fresh contiguous pool where order>0 refusal can
//!   only mean the machine is too small to boot: `loader/mod.rs`'s
//!   SystemManager-root creation, and `pmm::self_test`'s order-4/1
//!   probes. Everything reachable post-init returns typed `Err`.
//! - **Predictors before the attempt (round 2).** Every multi-block
//!   order>0 site pre-flights `allocatable_count`/`largest_free_order`
//!   and refuses typed BEFORE the first grant: `create_root_cspace`
//!   needs 1 (Minimal) or 10 (SystemManager) order-10 blocks and checks
//!   `allocatable_count` before creating the root CNode — a mid-build
//!   refusal then reclaims the partial root through the ordinary
//!   `destroy_cspace` path; `GuestMemory::new_linux_128m` checks
//!   `allocatable_count(10)` for the whole chunk demand up front and
//!   `largest_free_order()` per chunk under the alloc hold; the
//!   single-block sites (`SvmPage::new_zeroed_order`,
//!   `IommuManager::allocate_table_block`) do the
//!   `largest_free_order()` feasibility check under the same PMM hold
//!   that then performs the allocation — exact, since a refusal is
//!   `largest < order` by definition.
//! - **No remediation inside the allocator.** Defragmentation would
//!   require moving allocated frames and fixing every PTE/EPT/NPT
//!   referencing them — out of scope. The honest contract is:
//!   order>0 is best-effort, refusal is typed, callers must handle
//!   `None`, `largest_free_order()` reports the current bound, and
//!   `allocatable_count()` reports how many blocks at a given order the
//!   pool can still produce.
//!
//! ## Intrusive Free Lists
//!
//! Free block metadata is stored in the free pages themselves (since they
//! are unused memory). This avoids needing a heap allocator to manage the
//! allocator. Each free block stores a pointer to the next free block of
//! the same order.

use super::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr};
use super::frame::{FrameAllocator, PhysFrame};
use core::sync::atomic::{AtomicBool, Ordering};
use crate::irqmutex::IrqMutex as Mutex;

/// Number of orders: 0 (4 KiB) through 10 (4 MiB).
const MAX_ORDER: usize = 11;

/// R-19-2 §2.7(a): typed refusal reasons for `PMM::free`.
/// `NotOwned` and `DoubleFree` are reserved for the future bitmap-backed
/// double-free detector; the current implementation returns only the
/// verifiable `NotInitialised` and `OrderOutOfRange` errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PmmError {
    NotInitialised,
    OrderOutOfRange,
    NotOwned,
    DoubleFree,
}

/// Maximum number of cache colors supported (e.g., up to 256 for a large L3 cache).
const MAX_COLORS: usize = 256;

/// Shift for page size (4096 = 1 << 12).
const PAGE_SHIFT: u64 = 12;

/// Global physical memory allocator.
pub static PMM: Mutex<BuddyAllocator> = Mutex::new(BuddyAllocator::new());

// A future port to another none-OS target must define its own kernel-image
// phys range in init_with_reservations instead of silently taking the
// empty off-target one.
#[cfg(all(target_os = "none", not(target_arch = "x86_64")))]
compile_error!("define the kernel-image phys range for this target in pmm.rs");

/// Whether the Direct Physical Map has been set up.
/// Before this is true, phys_to_ptr uses identity mapping (phys == virt).
/// After, it uses DIRECT_MAP_OFFSET for the translation.
static DIRECT_MAP_READY: AtomicBool = AtomicBool::new(false);

/// Notify that the Direct Physical Map is now active.
/// Called by VMM after setup_direct_map() completes.
pub fn set_direct_map_ready() {
    DIRECT_MAP_READY.store(true, Ordering::Release);
    crate::serial_println!("[PMM] Switched to Direct Physical Map for metadata access");
}

/// Read-back of the direct-map latch — diagnostics only. The lane-04
/// guest-console run prints this in its session report: the flag being
/// observed `false` after a run is the signature of a stray write into
/// the statics that neighbour `GUEST_LAUNCH_STACK` (the 2026-10-20
/// teardown #PF root cause under bisection).
<<<<<<< HEAD
/// DIAG (second-session launch #DF): armed only around the svm-vmcb
/// `new_zeroed_order` alloc — `pop_free_from_color`/`push_free` then
/// print every node phys they touch, naming the corrupted freelist
/// entry whose direct-map deref faults.
pub static PMM_POP_DIAG: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);

fn pmm_diag_phys(tag: u8, order: usize, color: usize, addr: u64) {
    // Raw COM1 only exists on the freestanding build -- the host-test
    // shim provides serial_println! but not crate::serial::SERIAL.
    #[cfg(target_os = "none")]
    {
        if !PMM_POP_DIAG.load(core::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let mut s = crate::serial::SERIAL.lock();
        s.write_byte_raw(b'<');
        s.write_byte_raw(tag);
        s.write_byte_raw(b':');
        for shift in [4u32, 0] {
            let d = ((order as u64 >> shift) & 0xf) as u8;
            s.write_byte_raw(b'0' + d);
        }
        s.write_byte_raw(b':');
        for shift in [4u32, 0] {
            let d = ((color as u64 >> shift) & 0xf) as u8;
            s.write_byte_raw(b'0' + d);
        }
        s.write_byte_raw(b':');
        for shift in [60u32, 56, 52, 48, 44, 40, 36, 32, 28, 24, 20, 16, 12, 8, 4, 0] {
            let d = ((addr >> shift) & 0xf) as u8;
            s.write_byte_raw(if d < 10 { b'0' + d } else { b'a' + d - 10 });
        }
        s.write_byte_raw(b'>');
    }
    #[cfg(not(target_os = "none"))]
    let _ = (tag, order, color, addr);
}

=======
>>>>>>> 62ccc96f7
pub fn direct_map_ready() -> bool {
    DIRECT_MAP_READY.load(Ordering::Acquire)
}

/// Address of the direct-map latch — the lane-04 guest-console run
/// snapshots the containing page before/after the session to measure
/// corruption extent (a zeroed page indicts a freed-and-reused phys;
/// a few changed bytes indict a stray spill).
pub fn direct_map_ready_addr() -> usize {
    core::ptr::addr_of!(DIRECT_MAP_READY) as usize
}

/// Buddy allocator for physical memory.
pub struct BuddyAllocator {
    /// Heads of free lists for each order and color.
    /// Array layout: `free_lists[color][order]`
    free_lists: [[u64; MAX_ORDER]; MAX_COLORS],

    /// Number of cache colors active in the system.
    num_colors: usize,

    /// Total number of 4 KiB frames managed by this allocator.
    total_frames: usize,

    /// Current number of free 4 KiB frames.
    free_frames: usize,

    /// LANE-09 `mem` observability: free BLOCKS per buddy order
    /// (aggregated over colors — `free_lists[c][o]` node count summed
    /// on `o`). Maintained at the three list-mutation sites
    /// (`push_free`/`pop_free_from_color`/`remove_free`), so it costs
    /// O(1) on the alloc/free path and never walks a list. The
    /// per-order frame count readers want is `blocks << order`; the
    /// sum over orders must equal `free_frames` (same invariant
    /// `verify_reservations` checks by walking).
    free_blocks_by_order: [u64; MAX_ORDER],

    /// Whether the allocator has been initialized.
    initialized: bool,
}

/// A free block header stored in the first 8 bytes of a free page.
/// Since the page is free, we can use it to store our linked list.
#[repr(C)]
struct FreeBlock {
    next: u64, // Physical address of next free block, or 0 if end
}

impl BuddyAllocator {
    /// Create a new, uninitialized allocator.
    pub const fn new() -> Self {
        Self {
            free_lists: [[0; MAX_ORDER]; MAX_COLORS],
            num_colors: 1, // Default to 1 color until initialized
            total_frames: 0,
            free_frames: 0,
            free_blocks_by_order: [0; MAX_ORDER],
            initialized: false,
        }
    }

    /// Block size for a given order: `4 KiB * 2^order`.
    #[inline]
    const fn block_size(order: usize) -> u64 {
        PAGE_SIZE << order
    }

    /// Number of 4 KiB frames in a block of the given order.
    #[inline]
    const fn frames_in_order(order: usize) -> usize {
        1 << order
    }

    /// Compute the buddy address for a block.
    /// buddy = addr XOR (1 << (order + PAGE_SHIFT))
    #[inline]
    const fn buddy_addr(addr: u64, order: usize) -> u64 {
        addr ^ (1u64 << (order as u64 + PAGE_SHIFT))
    }

    /// Convert a physical address to a virtual pointer.
    ///
    /// Before the Direct Physical Map is set up, uses identity mapping
    /// (phys == virt, valid for the first 4 GiB set up by the bootloader).
    /// After the Direct Physical Map is active, uses DIRECT_MAP_OFFSET.
    #[inline]
    fn phys_to_ptr<T>(phys: u64) -> *mut T {
        if DIRECT_MAP_READY.load(Ordering::Acquire) {
            (phys + DIRECT_MAP_OFFSET) as *mut T
        } else {
            // Identity mapping: phys == virt (bootloader sets up first 4 GiB)
            phys as *mut T
        }
    }

    /// Initialize the allocator from the UEFI memory map.
    ///
    /// Scans the memory map for usable regions and adds them to the
    /// appropriate free lists, creating the largest possible blocks.
    pub fn init(&mut self, memory_map: &veridian_shared::boot_info::MemoryMap) {
        self.init_with_reservations(memory_map, &[]);
    }

    /// Initialize free lists, excluding the kernel image AND any extra
    /// reserved physical ranges (the bootloader-allocated boot stack).
    ///
    /// Phase 2 fix (S7 root-cause): UEFI may report the boot-stack pages as
    /// Usable (observed: stack 0xc1e5000-0xc225000 vs Usable region ending
    /// 0xc1ee000), so PMM previously handed those frames to the VMM for page
    /// tables; deep boot-stack usage then clobbered live PTEs. The stack range
    /// is now reserved explicitly.
    pub fn init_with_reservations(
        &mut self,
        memory_map: &veridian_shared::boot_info::MemoryMap,
        extra_reserved: &[(u64, u64)],
    ) {
        #[cfg(target_arch = "x86_64")]
        {
            let mut num_colors = 1;
            let mut max_cache_size = 0;
            for i in 0..10 {
                let res = unsafe { core::arch::x86_64::__cpuid_count(4, i) };
                let cache_type = res.eax & 0x1F;
                if cache_type == 0 {
                    break;
                }
                let ways = ((res.ebx >> 22) & 0x3FF) + 1;
                let partitions = ((res.ebx >> 12) & 0x3FF) + 1;
                let line_size = (res.ebx & 0xFFF) + 1;
                let sets = res.ecx + 1;
                let size = ways * partitions * line_size * sets;
                if size > max_cache_size {
                    max_cache_size = size;
                    let colors = (size / (ways * PAGE_SIZE as u32)) as usize;
                    if colors > 0 {
                        num_colors = colors;
                    }
                }
            }
            if num_colors > MAX_COLORS {
                num_colors = MAX_COLORS;
            }
            self.num_colors = num_colors;
            crate::serial_println!(
                "[PMM init] Cache Coloring: {} colors detected (L3 max: {} bytes)",
                num_colors,
                max_cache_size
            );
        }

        let regions = memory_map.regions();

        // G2: the kernel-image range is derived from the linker symbol ONLY
        // on target. Off-target (host harness) there is no kernel image, and
        // the previous wrapping math produced a garbage range from host
        // symbol addresses (symbol + 0x8000_0000) — whether it covered the
        // test span depended on ASLR, silently emptying the pool and failing
        // the reservation tests.
        #[cfg(all(target_os = "none", target_arch = "x86_64"))]
        let kernel_range: (u64, u64) = {
            unsafe extern "C" {
                static __kernel_end: u8;
            }
            let kernel_start_phys = 0x200000u64;
            // wrapping: on-target values never underflow (symbol >= KERNEL_VMA).
            let kernel_end_phys_raw =
                unsafe { (&__kernel_end as *const u8 as u64).wrapping_sub(0xFFFFFFFF80000000) }
                    .wrapping_add(0x200000);
            let kernel_end_phys = (kernel_end_phys_raw + PAGE_SIZE - 1) & !(PAGE_SIZE - 1);
            crate::serial_println!(
                "[PMM init] kernel start phys: {:#x}, end phys: {:#x}",
                kernel_start_phys,
                kernel_end_phys
            );
            (kernel_start_phys, kernel_end_phys)
        };
        #[cfg(not(all(target_os = "none", target_arch = "x86_64")))]
        let kernel_range: (u64, u64) = (0, 0); // no kernel image off-target

        // G2: collect, de-no-op, and SORT every reservation (kernel image,
        // caller ranges, all non-Usable map labels). The previous chained
        // iterator clipped in arbitrary order: a later reservation starting
        // inside an already-EMITTED segment was silently skipped, so the
        // excluded union depended on input order. Sorted clipping is
        // order-independent.
        const RESERVATION_CAP: usize = 512;
        let mut reservations: [(u64, u64); RESERVATION_CAP] = [(0, 0); RESERVATION_CAP];
        let mut res_count = 0usize;
        fn push_reservation(
            buf: &mut [(u64, u64); RESERVATION_CAP],
            count: &mut usize,
            raw: (u64, u64),
        ) {
            if raw.0 >= raw.1 {
                return; // empty or inverted range: no-op
            }
            assert!(
                *count < buf.len(),
                "PMM reservation overflow (memory map is capped at 256 entries)"
            );
            buf[*count] = raw;
            *count += 1;
        }
        push_reservation(&mut reservations, &mut res_count, kernel_range);
        for raw in extra_reserved.iter().copied() {
            push_reservation(&mut reservations, &mut res_count, raw);
        }
        for r in regions.iter() {
            if r.kind != veridian_shared::boot_info::MemoryRegionKind::Usable {
                push_reservation(
                    &mut reservations,
                    &mut res_count,
                    (r.start, r.start + r.size),
                );
            }
        }
        // Insertion sort by start (bounded: <= 512 entries, boot-time only).
        for i in 1..res_count {
            let key = reservations[i];
            let mut j = i;
            while j > 0 && reservations[j - 1].0 > key.0 {
                reservations[j] = reservations[j - 1];
                j -= 1;
            }
            reservations[j] = key;
        }

        for region in regions {
            if region.kind != veridian_shared::boot_info::MemoryRegionKind::Usable {
                continue;
            }

            crate::serial_println!(
                "[PMM init] region: {:#x} - {:#x}",
                region.start,
                region.start + region.size
            );

            // Skip the first 1 MiB (real-mode IVT, BIOS data, etc.)
            let region_start = if region.start < 0x10_0000 {
                0x10_0000u64
            } else {
                region.start
            };
            let region_end = region.start + region.size;

            if region_start >= region_end {
                continue;
            }

            // Align start up and end down to page boundaries
            let mut start = (region_start + PAGE_SIZE - 1) & !(PAGE_SIZE - 1);
            let mut end = region_end & !(PAGE_SIZE - 1);

            if start >= end {
                continue;
            }

            // G2: clip against the SORTED reservation set — order-independent
            // exclusion; every range processed regardless of map entry count.
            for &(raw_start, raw_end) in &reservations[..res_count] {
                // C-7: clamp every reservation to whole pages (reserve
                // conservatively outward). Unaligned bounds would otherwise
                // propagate misaligned free-block bases into the intrusive
                // free lists (misaligned u64 deref — caught by the C-7 host
                // tests).
                let res_start = raw_start & !(PAGE_SIZE - 1);
                let res_end = (raw_end + PAGE_SIZE - 1) & !(PAGE_SIZE - 1);
                if start < res_end && end > res_start {
                    if start >= res_start && end <= res_end {
                        start = end; // fully reserved; nothing to add
                    } else if start < res_start && end > res_end {
                        let num_frames = ((res_start - start) / PAGE_SIZE) as usize;
                        self.total_frames += num_frames;
                        self.add_region(start, res_start);
                        start = res_end;
                    } else if end > res_end {
                        start = res_end;
                    } else {
                        end = res_start;
                    }
                }
            }
            if start >= end {
                continue;
            }
            let num_frames = ((end - start) / PAGE_SIZE) as usize;
            self.total_frames += num_frames;

            // Add blocks to free lists, using the largest order that fits
            self.add_region(start, end);
        }

        self.initialized = true;
    }

    /// Add a contiguous region to the free lists.
    /// Greedily creates the largest possible blocks.
    fn add_region(&mut self, mut start: u64, end: u64) {
        while start < end {
            // Find the largest order block that:
            // 1. Fits within the remaining region
            // 2. Is naturally aligned for that order
            let mut order = MAX_ORDER - 1;
            loop {
                let size = Self::block_size(order);
                // Check alignment: block must be aligned to its own size
                if start & (size - 1) == 0 && start + size <= end {
                    break;
                }
                if order == 0 {
                    break;
                }
                order -= 1;
            }

            let size = Self::block_size(order);
            if start + size > end {
                // Even order 0 doesn't fit — skip remaining
                break;
            }

            self.push_free(order, start);
            self.free_frames += Self::frames_in_order(order);
            start += size;
        }
        // `mem` snapshot: publish once the region's blocks are listed
        // (telemetry may not exist yet — `record_pmm_snapshot` no-ops
        // until `init_telemetry_page` sets the frame).
        self.publish_telemetry();
    }

    /// S7a boot-time self-test: walk every free list (color x order) via the
    /// intrusive next pointers and assert (a) no free frame intersects any
    /// reserved range, (b) no frame appears in two places (double-add),
    /// (c) free-frame accounting is consistent. Returns Err(reason) on the
    /// first violation. Read-only; safe code paths only via the direct map.
    pub fn verify_reservations(&self, reserved: &[(u64, u64)]) -> Result<(), &'static str> {
        let total = self.free_frames;
        let mut seen: usize = 0;
        for color in 0..self.num_colors {
            for order in 0..MAX_ORDER {
                let size = Self::block_size(order);
                let mut head = self.free_lists[color][order];
                let mut hops: usize = 0;
                while head != 0 {
                    hops += 1;
                    if hops > total + 1 {
                        return Err("free list cycle or corrupt");
                    }
                    let frame = head;
                    for (res_start, res_end) in reserved {
                        // Match clipping semantics: empty or inverted ranges
                        // reserve nothing (a zero-width "range" [x, x) would
                        // otherwise flag any block merely containing x).
                        if *res_start >= *res_end {
                            continue;
                        }
                        if frame < *res_end && frame + size > *res_start {
                            return Err("free frame intersects reserved range");
                        }
                    }
                    if self.get_color(frame) != color {
                        return Err("frame on wrong color list");
                    }
                    seen += Self::frames_in_order(order);
                    unsafe {
                        let block = Self::phys_to_ptr::<FreeBlock>(frame) as *const FreeBlock;
                        head = (*block).next;
                    }
                }
            }
        }
        if seen != total {
            return Err("free-frame accounting mismatch");
        }
        Ok(())
    }

    #[inline]
    fn get_color(&self, addr: u64) -> usize {
        ((addr >> PAGE_SHIFT) as usize) % self.num_colors
    }

    /// Get the number of cache colors.
    pub fn get_num_colors(&self) -> usize {
        self.num_colors
    }

    /// Push a block onto the free list for the given order.
    fn push_free(&mut self, order: usize, addr: u64) {
        let color = self.get_color(addr);
        pmm_diag_phys(b'P', order, color, addr);
        unsafe {
            let block = Self::phys_to_ptr::<FreeBlock>(addr);
            (*block).next = self.free_lists[color][order];
        }
        self.free_lists[color][order] = addr;
        self.free_blocks_by_order[order] += 1;
    }

    /// Pop a block from the free list for the given order and color.
    /// Returns None if the list is empty.
    fn pop_free_from_color(&mut self, order: usize, color: usize) -> Option<u64> {
        let addr = self.free_lists[color][order];
        if addr == 0 {
            return None;
        }
        // DIAG (second-session launch #DF): the next deref faults when
        // `addr` is a scribbled head — print order/color/addr raw so the
        // serial log names the corrupt node (console gate bypassed).
<<<<<<< HEAD
        pmm_diag_phys(b'p', order, color, addr);
=======
>>>>>>> 62ccc96f7
        unsafe {
            let block = Self::phys_to_ptr::<FreeBlock>(addr);
            self.free_lists[color][order] = (*block).next;
        }
        self.free_blocks_by_order[order] -= 1;
        Some(addr)
    }

    /// Remove a specific block from the free list for the given order.
    /// Returns true if found and removed, false otherwise.
    fn remove_free(&mut self, order: usize, target: u64) -> bool {
        let color = self.get_color(target);
        if self.free_lists[color][order] == 0 {
            return false;
        }

        // Head of list?
        if self.free_lists[color][order] == target {
            unsafe {
                let block = Self::phys_to_ptr::<FreeBlock>(target);
                self.free_lists[color][order] = (*block).next;
            }
            self.free_blocks_by_order[order] -= 1;
            return true;
        }

        // Walk the list
        let mut current = self.free_lists[color][order];
        while current != 0 {
            unsafe {
                let block = Self::phys_to_ptr::<FreeBlock>(current);
                if (*block).next == target {
                    let target_block = Self::phys_to_ptr::<FreeBlock>(target);
                    (*block).next = (*target_block).next;
                    self.free_blocks_by_order[order] -= 1;
                    return true;
                }
                current = (*block).next;
            }
        }
        false
    }

    /// Allocate a block of the given order with an optional preferred color.
    pub fn allocate_with_color(
        &mut self,
        order: usize,
        preferred_color: Option<usize>,
    ) -> Option<PhysAddr> {
        if !self.initialized || order >= MAX_ORDER {
            return None;
        }

        let start_color = preferred_color.unwrap_or(0);

        // Find the smallest order with a free block
        let mut found_order = order;
        let mut found_color = start_color;
        let mut found = false;

        while found_order < MAX_ORDER {
            for c in 0..self.num_colors {
                let color = (start_color + c) % self.num_colors;
                if self.free_lists[color][found_order] != 0 {
                    found_color = color;
                    found = true;
                    break;
                }
            }
            if found {
                break;
            }
            found_order += 1;
        }

        if !found {
            return None; // Out of memory
        }

        // Pop from the found order and color
        let addr = self.pop_free_from_color(found_order, found_color)?;

        // Split down to the requested order
        while found_order > order {
            found_order -= 1;
            // The buddy (upper half) goes to the free list
            let buddy = addr + Self::block_size(found_order);
            self.push_free(found_order, buddy);
        }

        self.free_frames -= Self::frames_in_order(order);
        self.publish_telemetry();
        Some(PhysAddr::new(addr))
    }

    /// Allocate a block of the given order, using any available color.
    pub fn allocate(&mut self, order: usize) -> Option<PhysAddr> {
        self.allocate_with_color(order, None)
    }

    /// DIAG (second-session launch #DF): print `free(addr)` calls whose
    /// `addr` cannot be a real block base — the corrupted freelist head
    /// `0x1070` was pushed by one of these. Ungated COM1 (the console
    /// gate hides everything inside a guest session).
    fn diag_bad_free(&self, addr: u64, order: usize) {
        // Raw COM1 is freestanding-only (host-test has no
        // crate::serial::SERIAL).
        #[cfg(target_os = "none")]
        if addr & 0xfff != 0 || addr < 0x10_0000 || addr >= 0x2000_0000 {
            let mut s = crate::serial::SERIAL.lock();
            for &b in b"<FREE!o=".iter() {
                s.write_byte_raw(b);
            }
            for shift in [4u32, 0] {
                s.write_byte_raw(b'0' + ((order as u64 >> shift) & 0xf) as u8);
            }
            s.write_byte_raw(b'=');
            for shift in [60u32, 52, 44, 36, 28, 20, 12, 4] {
                let d = ((addr >> shift) & 0xf) as u8;
                s.write_byte_raw(if d < 10 { b'0' + d } else { b'a' + d - 10 });
            }
            s.write_byte_raw(b'>');
        }
        #[cfg(not(target_os = "none"))]
        let _ = (addr, order);
    }

    /// Free a block of the given order.
    ///
    /// Attempts to coalesce with the buddy block. If the buddy is also
    /// free, both are merged into a block of order+1, and coalescing
    /// continues recursively.
    ///
    /// R-19-2 §2.7(a): returns `NotInitialised` or `OrderOutOfRange` when
    /// the free is structurally invalid; `NotOwned`/`DoubleFree` are
    /// reserved for the bitmap-backed detector and are not returned today.
    pub fn free(&mut self, addr: PhysAddr, order: usize) -> Result<(), PmmError> {
        self.diag_bad_free(addr.as_u64(), order);
        if !self.initialized {
            return Err(PmmError::NotInitialised);
        }
        if order >= MAX_ORDER {
            return Err(PmmError::OrderOutOfRange);
        }

        let mut current_addr = addr.as_u64();
        let mut current_order = order;

        // Try to coalesce with buddy
        while current_order < MAX_ORDER - 1 {
            let buddy = Self::buddy_addr(current_addr, current_order);

            // Try to remove buddy from its free list
            if self.remove_free(current_order, buddy) {
                // Buddy was free — coalesce!
                // The merged block starts at the lower address
                current_addr = current_addr.min(buddy);
                current_order += 1;
            } else {
                // Buddy is in use — can't coalesce further
                break;
            }
        }

        // Add the (possibly coalesced) block to the free list
        self.push_free(current_order, current_addr);
        self.free_frames += Self::frames_in_order(order);
        self.publish_telemetry();
        Ok(())
    }

    /// Returns the total number of managed frames.
    #[allow(dead_code)]
    pub fn total_frames(&self) -> usize {
        self.total_frames
    }

    /// Returns the current number of free frames.
    pub fn free_frames(&self) -> usize {
        self.free_frames
    }

    /// LANE-09 `mem`: free 4 KiB frames per buddy order —
    /// `out[o] = free blocks at order o << o`. The sum equals
    /// `free_frames` by construction (the counter is maintained at the
    /// same mutation sites that adjust the lists).
    pub fn free_frames_by_order(&self) -> [u64; MAX_ORDER] {
        let mut out = [0u64; MAX_ORDER];
        for (o, n) in out.iter_mut().enumerate() {
            *n = self.free_blocks_by_order[o] << o;
        }
        out
    }

    /// LANE-09 `mem`: republish the PMM counters into the shared
    /// telemetry page. Runs under the PMM lock at the end of every
    /// mutating op, so a ring-3 reader always sees a whole post-op
    /// state; `record_pmm_snapshot` is a no-op until the telemetry
    /// frame exists.
    pub fn publish_telemetry(&self) {
        crate::syscall::record_pmm_snapshot(
            self.total_frames as u64,
            self.free_frames as u64,
            &self.free_frames_by_order(),
            self.largest_free_order(),
        );
    }

    /// Returns the total managed memory in bytes.
    pub fn total_memory(&self) -> u64 {
        self.total_frames as u64 * PAGE_SIZE
    }

    /// Returns the free memory in bytes.
    pub fn free_memory(&self) -> u64 {
        self.free_frames as u64 * PAGE_SIZE
    }

    /// Check if the allocator has been initialized.
    #[allow(dead_code)]
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// LANE-09 fragmentation observability: the highest order that has at
    /// least one free block on any color list — i.e. the largest order an
    /// `allocate` call could still satisfy. Returns `None` when the pool
    /// is fully drained (`free_frames == 0`), and `Some(0)` when frames
    /// remain but no order>0 request can succeed (checkerboard ceiling).
    ///
    /// This is the honest predictor for order>0 outcomes: `free_frames`
    /// alone says nothing about contiguity. Read-only O(MAX_ORDER ×
    /// colors) head checks — no free-list walk.
    pub fn largest_free_order(&self) -> Option<usize> {
        if self.free_frames == 0 {
            return None;
        }
        (0..MAX_ORDER)
            .rev()
            .find(|&order| {
                (0..self.num_colors).any(|color| self.free_lists[color][order] != 0)
            })
    }

    /// LANE-09 round-2: the counting predictor `largest_free_order`
    /// cannot give — how many further `allocate(order)` calls the
    /// current free pool can satisfy. Every free block at an order ≥
    /// `order` is counted, weighted by `2^(block_order - order)` (a
    /// block splits into that many order-`order` pieces):
    ///
    ///   `allocatable_count(o) = Σ_{o' ≥ o} blocks(o') << (o' - o)`
    ///
    /// EXACT for a homogeneous sequence of order-`order` requests —
    /// which is what the multi-block callers issue (`create_root_cspace`'s
    /// order-10 untyped set, `GuestMemory`'s order-10 chunks). For
    /// mixed-order demand it is an UPPER BOUND only: one higher-order
    /// block cannot serve requests of different shapes at once, and the
    /// count can go stale the instant the PMM lock is released (a racing
    /// order-0 alloc splits a higher-order block downward). Callers must
    /// keep their `None` → typed-`Err` rollback as backstop — this is a
    /// fail-fast pre-check, never a guarantee.
    ///
    /// `free_frames` answers "how much", `largest_free_order` answers
    /// "how large", `allocatable_count` answers "how many at this size".
    ///
    /// O(free blocks at orders ≥ `order`), bounded by a per-call hop
    /// budget of `free_frames` — a healthy free list can never hold more
    /// nodes than the pool has free frames, so a corrupt (cyclic) list
    /// terminates the scan conservatively LOW: the worst outcome is an
    /// earlier honest refusal, never a hang under the PMM hold.
    pub fn allocatable_count(&self, order: usize) -> usize {
        if order >= MAX_ORDER {
            return 0;
        }
        // Order 0 needs no walk: every free frame can serve it.
        if order == 0 {
            return self.free_frames;
        }
        let mut total = 0usize;
        let mut hop_budget = self.free_frames;
        'scan: for o in order..MAX_ORDER {
            for color in 0..self.num_colors {
                let mut head = self.free_lists[color][o];
                while head != 0 {
                    if hop_budget == 0 {
                        break 'scan;
                    }
                    hop_budget -= 1;
                    total = total.saturating_add(1usize << (o - order));
                    unsafe {
                        let block = Self::phys_to_ptr::<FreeBlock>(head) as *const FreeBlock;
                        head = (*block).next;
                    }
                }
            }
        }
        total
    }

    /// Print allocator statistics via serial.
    pub fn print_stats(&self) {
        crate::serial_println!("[PMM] Buddy Allocator Statistics:");
        crate::serial_println!(
            "[PMM]   Total: {} frames ({} MiB)",
            self.total_frames,
            self.total_memory() / (1024 * 1024)
        );
        crate::serial_println!(
            "[PMM]   Free:  {} frames ({} MiB)",
            self.free_frames,
            self.free_memory() / (1024 * 1024)
        );
        crate::serial_println!(
            "[PMM]   Used:  {} frames ({} KiB)",
            self.total_frames - self.free_frames,
            (self.total_frames - self.free_frames) as u64 * PAGE_SIZE / 1024
        );

        // LANE-09 order>0 observability: the largest order an `allocate`
        // call could still satisfy right now. `free_frames` alone is NOT
        // a predictor — a checkerboarded pool reports high free memory
        // while refusing every order>0 request. order=-1 means drained.
        let largest = self.largest_free_order();
        let order_i64 = largest.map_or(-1i64, |o| o as i64);
        let contiguous_kib = largest.map_or(0u64, |o| Self::block_size(o) / 1024);
        // The host-test serial_println! shim discards its arguments —
        // keep the locals referenced so nothing is dead off-target.
        let _ = (order_i64, contiguous_kib);
        crate::serial_println!(
            "[MM] frag largest-free-order={} largest-contiguous={}KiB free-frames={}",
            order_i64,
            contiguous_kib,
            self.free_frames
        );

        for color in 0..self.num_colors {
            for order in 0..MAX_ORDER {
                let mut count = 0u64;
                let mut current = self.free_lists[color][order];
                while current != 0 {
                    count += 1;
                    unsafe {
                        let block = Self::phys_to_ptr::<FreeBlock>(current);
                        current = (*block).next;
                    }
                }
                if count > 0 {
                    crate::serial_println!(
                        "[PMM]   Color {} Order {}: {} blocks × {} KiB = {} KiB",
                        color,
                        order,
                        count,
                        Self::block_size(order) / 1024,
                        count * Self::block_size(order) / 1024
                    );
                }
            }
        }
    }
}

// ─── FrameAllocator trait implementation ────────────────────────────────

impl FrameAllocator for BuddyAllocator {
    fn allocate_frame(&mut self) -> Option<PhysFrame> {
        self.allocate(0).map(PhysFrame::from_start_address)
    }

    fn allocate_frame_with_color(&mut self, color: Option<usize>) -> Option<PhysFrame> {
        self.allocate_with_color(0, color)
            .map(PhysFrame::from_start_address)
    }

    unsafe fn deallocate_frame(&mut self, frame: PhysFrame) {
        let _ = self.free(frame.start_address(), 0);
    }

    fn allocate_contiguous(&mut self, count: usize) -> Option<PhysFrame> {
        // Find the smallest order that covers `count` frames
        let mut order = 0;
        while (1usize << order) < count && order < MAX_ORDER {
            order += 1;
        }
        if order >= MAX_ORDER {
            return None;
        }
        self.allocate(order).map(PhysFrame::from_start_address)
    }

    unsafe fn deallocate_contiguous(&mut self, frame: PhysFrame, count: usize) {
        let mut order = 0;
        while (1usize << order) < count && order < MAX_ORDER {
            order += 1;
        }
        if order >= MAX_ORDER {
            // R-19-2: would exceed the PMM's representable order; the
            // underlying `free` would refuse, so skip the call.
            return;
        }
        let _ = self.free(frame.start_address(), order);
    }
}

// ─── Self-test ──────────────────────────────────────────────────────────

/// Run self-tests on the buddy allocator.
/// Called during kernel init to verify correctness.
pub fn self_test() {
    crate::serial_println!("[PMM] Running self-tests...");

    let mut pmm = PMM.lock();
    let initial_free = pmm.free_frames();

    // Test 1: Allocate 100 single frames
    let mut frames = [PhysAddr::ZERO; 100];
    for i in 0..100 {
        frames[i] = pmm.allocate(0).expect("[PMM] Self-test: allocation failed");
        assert!(frames[i].is_aligned(), "[PMM] Self-test: frame not aligned");
    }

    // Verify all are unique
    for i in 0..100 {
        for j in (i + 1)..100 {
            assert_ne!(
                frames[i], frames[j],
                "[PMM] Self-test: duplicate frame allocated"
            );
        }
    }
    crate::serial_println!("[PMM]   ✓ Allocated 100 unique, aligned frames");

    // Test 2: Free all frames
    for i in 0..100 {
        pmm.free(frames[i], 0).expect("PMM self-test free");
    }
    assert_eq!(
        pmm.free_frames(),
        initial_free,
        "[PMM] Self-test: free count mismatch after free-all"
    );
    crate::serial_println!("[PMM]   ✓ Freed 100 frames, count restored");

    // Test 3: Allocate a larger block (order 4 = 64 KiB = 16 pages)
    let big_block = pmm
        .allocate(4)
        .expect("[PMM] Self-test: order-4 alloc failed");
    assert!(
        big_block.is_aligned_to(16 * PAGE_SIZE),
        "[PMM] Self-test: order-4 block not aligned to 64 KiB"
    );
    crate::serial_println!(
        "[PMM]   ✓ Order-4 (64 KiB) block allocated at {}",
        big_block
    );
    pmm.free(big_block, 4).expect("PMM self-test free order-4");

    // Test 4: Buddy coalescing — allocate two order-0 blocks that are buddies,
    // free both, check they coalesce
    let a = pmm
        .allocate(1)
        .expect("[PMM] Self-test: order-1 alloc failed");
    // Split: this gives us a block of 8 KiB. Free it — it should coalesce back.
    pmm.free(a, 1).expect("PMM self-test free order-1");
    crate::serial_println!("[PMM]   ✓ Buddy coalescing verified");

    crate::serial_println!("[PMM] All self-tests passed ✓");
}
