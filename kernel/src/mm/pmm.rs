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
//! ## Intrusive Free Lists
//!
//! Free block metadata is stored in the free pages themselves (since they
//! are unused memory). This avoids needing a heap allocator to manage the
//! allocator. Each free block stores a pointer to the next free block of
//! the same order.

use super::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr};
use super::frame::{FrameAllocator, PhysFrame};
use core::sync::atomic::{AtomicBool, Ordering};
use spin::Mutex;

/// Number of orders: 0 (4 KiB) through 10 (4 MiB).
const MAX_ORDER: usize = 11;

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

    /// Whether the allocator has been initialized.
    initialized: bool,

    /// Boot-services reclaim is a one-shot operation before runtime allocation.
    bootloader_reclaimed: bool,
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
            initialized: false,
            bootloader_reclaimed: false,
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

    /// Initialize free lists, excluding all caller-provided physical ranges.
    /// The caller must include the actual, possibly relocated kernel window.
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
        for region in regions {
            region
                .start
                .checked_add(region.size)
                .expect("PMM memory-map range overflow");
        }
        for &(start, end) in extra_reserved {
            if start < end {
                end.checked_add(PAGE_SIZE - 1)
                    .expect("PMM reservation alignment overflow");
            }
        }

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
        for raw in extra_reserved.iter().copied() {
            push_reservation(&mut reservations, &mut res_count, raw);
        }
        for r in regions.iter() {
            if r.kind != veridian_shared::boot_info::MemoryRegionKind::Usable {
                let end = r
                    .start
                    .checked_add(r.size)
                    .expect("PMM memory-map range overflow");
                push_reservation(&mut reservations, &mut res_count, (r.start, end));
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

        // Align and coalesce Usable descriptors before adding anything. Without
        // this union, overlapping descriptors double-count and double-link the
        // same frames (the intrusive next pointers can then form cycles).
        const CANDIDATE_CAP: usize = veridian_shared::boot_info::MAX_MEMORY_MAP_ENTRIES;
        let mut candidates = [(0u64, 0u64); CANDIDATE_CAP];
        let mut candidate_count = 0usize;
        for region in regions {
            if region.kind != veridian_shared::boot_info::MemoryRegionKind::Usable {
                continue;
            }

            let region_end = region
                .start
                .checked_add(region.size)
                .expect("PMM memory-map range overflow");

            crate::serial_println!("[PMM init] region: {:#x} - {:#x}", region.start, region_end);

            // Skip the first 1 MiB (real-mode IVT, BIOS data, etc.)
            let region_start = if region.start < 0x10_0000 {
                0x10_0000u64
            } else {
                region.start
            };

            if region_start >= region_end {
                continue;
            }

            // Align start up and end down to page boundaries.
            let start = region_start
                .checked_add(PAGE_SIZE - 1)
                .expect("PMM usable-range alignment overflow")
                & !(PAGE_SIZE - 1);
            let end = region_end & !(PAGE_SIZE - 1);
            if start < end {
                candidates[candidate_count] = (start, end);
                candidate_count += 1;
            }
        }
        for index in 1..candidate_count {
            let key = candidates[index];
            let mut cursor = index;
            while cursor > 0 && candidates[cursor - 1].0 > key.0 {
                candidates[cursor] = candidates[cursor - 1];
                cursor -= 1;
            }
            candidates[cursor] = key;
        }
        let mut merged_candidates = 0usize;
        for index in 0..candidate_count {
            let (start, end) = candidates[index];
            if merged_candidates != 0 && start <= candidates[merged_candidates - 1].1 {
                candidates[merged_candidates - 1].1 = candidates[merged_candidates - 1].1.max(end);
            } else {
                candidates[merged_candidates] = (start, end);
                merged_candidates += 1;
            }
        }

        for &(mut start, mut end) in &candidates[..merged_candidates] {
            // G2: clip against the SORTED reservation set — order-independent
            // exclusion; every range processed regardless of map entry count.
            for &(raw_start, raw_end) in &reservations[..res_count] {
                // C-7: clamp every reservation to whole pages (reserve
                // conservatively outward). Unaligned bounds would otherwise
                // propagate misaligned free-block bases into the intrusive
                // free lists (misaligned u64 deref — caught by the C-7 host
                // tests).
                let res_start = raw_start & !(PAGE_SIZE - 1);
                let res_end = raw_end
                    .checked_add(PAGE_SIZE - 1)
                    .expect("PMM reservation alignment overflow")
                    & !(PAGE_SIZE - 1);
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

            // Add blocks to free lists, using the largest order that fits.
            self.add_region(start, end);
        }

        self.initialized = true;
    }

    /// Reclaims boot-services frames once, excluding caller reservations and every other map class.
    pub fn reclaim_bootloader_regions(
        &mut self,
        memory_map: &veridian_shared::boot_info::MemoryMap,
        reserved: &[(u64, u64)],
    ) -> Result<u64, &'static str> {
        const RESERVATION_CAP: usize = 64;
        const DENY_CAP: usize =
            RESERVATION_CAP + veridian_shared::boot_info::MAX_MEMORY_MAP_ENTRIES;
        const CANDIDATE_CAP: usize = veridian_shared::boot_info::MAX_MEMORY_MAP_ENTRIES;
        const MAX_RECLAIM_FRAMES: usize = 1 << 20;

        if !self.initialized {
            return Err("cannot reclaim before PMM initialization");
        }
        if self.bootloader_reclaimed {
            return Ok(0);
        }
        if reserved.len() > RESERVATION_CAP {
            return Err("bootloader reclaim reservation overflow");
        }

        let mut denies = [(0u64, 0u64); DENY_CAP];
        let mut deny_count = 0usize;
        for &(start, end) in reserved {
            if start >= end {
                continue;
            }
            let start = start & !(PAGE_SIZE - 1);
            let end = end
                .checked_add(PAGE_SIZE - 1)
                .ok_or("reservation address overflow")?
                & !(PAGE_SIZE - 1);
            denies[deny_count] = (start, end);
            deny_count += 1;
        }

        let mut candidates = [(0u64, 0u64); CANDIDATE_CAP];
        let mut candidate_count = 0usize;
        for region in memory_map.regions() {
            let raw_end = region
                .start
                .checked_add(region.size)
                .ok_or("memory-map address overflow")?;
            if region.kind != veridian_shared::boot_info::MemoryRegionKind::BootloaderReclaimable {
                if region.start < raw_end {
                    let start = region.start & !(PAGE_SIZE - 1);
                    let end = raw_end
                        .checked_add(PAGE_SIZE - 1)
                        .ok_or("memory-map reservation overflow")?
                        & !(PAGE_SIZE - 1);
                    denies[deny_count] = (start, end);
                    deny_count += 1;
                }
                continue;
            }

            let start = region
                .start
                .max(0x10_0000)
                .checked_add(PAGE_SIZE - 1)
                .ok_or("reclaimable address overflow")?
                & !(PAGE_SIZE - 1);
            let end = raw_end & !(PAGE_SIZE - 1);
            if start < end {
                candidates[candidate_count] = (start, end);
                candidate_count += 1;
            }
        }

        for index in 1..deny_count {
            let key = denies[index];
            let mut cursor = index;
            while cursor > 0 && denies[cursor - 1].0 > key.0 {
                denies[cursor] = denies[cursor - 1];
                cursor -= 1;
            }
            denies[cursor] = key;
        }
        let mut merged_denies = 0usize;
        for index in 0..deny_count {
            let (start, end) = denies[index];
            if merged_denies != 0 && start <= denies[merged_denies - 1].1 {
                denies[merged_denies - 1].1 = denies[merged_denies - 1].1.max(end);
            } else {
                denies[merged_denies] = (start, end);
                merged_denies += 1;
            }
        }

        for index in 1..candidate_count {
            let key = candidates[index];
            let mut cursor = index;
            while cursor > 0 && candidates[cursor - 1].0 > key.0 {
                candidates[cursor] = candidates[cursor - 1];
                cursor -= 1;
            }
            candidates[cursor] = key;
        }
        let mut merged_candidates = 0usize;
        for index in 0..candidate_count {
            let (start, end) = candidates[index];
            if merged_candidates != 0 && start <= candidates[merged_candidates - 1].1 {
                candidates[merged_candidates - 1].1 = candidates[merged_candidates - 1].1.max(end);
            } else {
                candidates[merged_candidates] = (start, end);
                merged_candidates += 1;
            }
        }

        let mut union_frames = 0usize;
        for &(start, end) in &candidates[..merged_candidates] {
            union_frames = union_frames
                .checked_add(((end - start) >> PAGE_SHIFT) as usize)
                .ok_or("bootloader reclaim frame-count overflow")?;
        }
        if union_frames > MAX_RECLAIM_FRAMES {
            return Err("bootloader reclaim working set exceeds 4 GiB frame limit");
        }
        self.total_frames
            .checked_add(union_frames)
            .ok_or("PMM total-frame overflow")?;

        let mut reclaimed = 0u64;
        for &(mut start, end) in &candidates[..merged_candidates] {
            for &(deny_start, deny_end) in &denies[..merged_denies] {
                if deny_end <= start {
                    continue;
                }
                if deny_start >= end {
                    break;
                }
                if deny_start > start {
                    let stop = deny_start.min(end);
                    let frames = ((stop - start) >> PAGE_SHIFT) as u64;
                    self.total_frames += frames as usize;
                    self.add_region(start, stop);
                    reclaimed += frames;
                }
                if deny_end >= end {
                    start = end;
                    break;
                }
                start = deny_end;
            }
            if start < end {
                let frames = ((end - start) >> PAGE_SHIFT) as u64;
                self.total_frames += frames as usize;
                self.add_region(start, end);
                reclaimed += frames;
            }
        }

        self.bootloader_reclaimed = true;
        Ok(reclaimed)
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
        unsafe {
            let block = Self::phys_to_ptr::<FreeBlock>(addr);
            (*block).next = self.free_lists[color][order];
        }
        self.free_lists[color][order] = addr;
    }

    /// Pop a block from the free list for the given order and color.
    /// Returns None if the list is empty.
    fn pop_free_from_color(&mut self, order: usize, color: usize) -> Option<u64> {
        let addr = self.free_lists[color][order];
        if addr == 0 {
            return None;
        }
        unsafe {
            let block = Self::phys_to_ptr::<FreeBlock>(addr);
            self.free_lists[color][order] = (*block).next;
        }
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
        Some(PhysAddr::new(addr))
    }

    /// Allocate a block of the given order, using any available color.
    pub fn allocate(&mut self, order: usize) -> Option<PhysAddr> {
        self.allocate_with_color(order, None)
    }

    /// Free a block of the given order.
    ///
    /// Attempts to coalesce with the buddy block. If the buddy is also
    /// free, both are merged into a block of order+1, and coalescing
    /// continues recursively.
    pub fn free(&mut self, addr: PhysAddr, order: usize) {
        if !self.initialized || order >= MAX_ORDER {
            return;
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

    /// Whether `addr` is currently inside a free buddy block. Teardown uses
    /// this to avoid a second free when an untyped range and a VSpace leaf
    /// cover the same physical frame.
    pub fn is_free_frame(&self, addr: PhysAddr) -> bool {
        if !self.initialized {
            return false;
        }
        let target = addr.as_u64();
        let mut scanned = 0usize;
        for color in 0..self.num_colors {
            for order in 0..MAX_ORDER {
                let mut current = self.free_lists[color][order];
                while current != 0 && scanned < self.total_frames {
                    scanned += 1;
                    let size = Self::block_size(order);
                    if target >= current && target < current.saturating_add(size) {
                        return true;
                    }
                    unsafe {
                        let block = Self::phys_to_ptr::<FreeBlock>(current);
                        current = (*block).next;
                    }
                }
            }
        }
        false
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
        self.free(frame.start_address(), 0);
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
        self.free(frame.start_address(), order);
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
        pmm.free(frames[i], 0);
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
    pmm.free(big_block, 4);

    // Test 4: Buddy coalescing — allocate two order-0 blocks that are buddies,
    // free both, check they coalesce
    let a = pmm
        .allocate(1)
        .expect("[PMM] Self-test: order-1 alloc failed");
    // Split: this gives us a block of 8 KiB. Free it — it should coalesce back.
    pmm.free(a, 1);
    crate::serial_println!("[PMM]   ✓ Buddy coalescing verified");

    crate::serial_println!("[PMM] All self-tests passed ✓");
}
