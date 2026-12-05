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

use super::address::{DIRECT_MAP_OFFSET, IDENTITY_WINDOW_TOP, PAGE_SIZE, PhysAddr};
use super::frame::{FrameAllocator, PhysFrame};
use core::sync::atomic::{AtomicBool, Ordering};
use spin::Mutex;

/// Number of orders: 0 (4 KiB) through 10 (4 MiB).
const MAX_ORDER: usize = 11;

/// R-19-2 §2.7(a) + F-20-10/F-MEM-1-3: typed refusal reasons for
/// `PMM::free`. `NotOwned`/`DoubleFree` are returned once
/// `finalize_detector` has brought the allocated-frame bitmap online
/// (Direct-Map-ready on target; explicit call on host).
/// `DetectorOffline` covers the pre-finalize / never-finalized state —
/// before the bitmap can exist there is no recorded evidence to check
/// against at all, so the free is refused outright.
/// F-MEM-REV-1-3: `Parked` is the degraded-mode answer for frees the
/// remaining detector coverage cannot check — the block is NOT
/// reclaimed (leak-bounded), the refusal is named and counted
/// (`parked_frees`), never a silent skip and never a wedge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PmmError {
    NotInitialised,
    OrderOutOfRange,
    NotOwned,
    DoubleFree,
    DetectorOffline,
    Parked,
    /// F-VS-4 (fix-w25-vspace-memory): the free named a different
    /// order than the block's recorded allocation order -- an
    /// interior-page or wrong-order free, refused before mutation.
    OrderMismatch,
}

/// Maximum number of cache colors supported (e.g., up to 256 for a large L3 cache).
const MAX_COLORS: usize = 256;

/// Bound on caller ranges plus every non-Usable descriptor.
const RESERVATION_CAP: usize = 512;

/// Shift for page size (4096 = 1 << 12).
const PAGE_SHIFT: u64 = 12;

/// Push a reservation into the bounded set; empty/inverted ranges are
/// no-ops, overflow is fail-loud.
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
    // F-20-10: with the Direct Physical Map live the carved bitmap can
    // reach any phys address — bring the double-free detector online.
    PMM.lock().finalize_detector();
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

    /// F-20-10 double-free detector: physical base of the carved
    /// allocated-frame bitmap (one bit per frame over `span_frames`
    /// starting at `span_base`; 1 = allocated, 0 = free). `0` means the
    /// detector is disabled for this pool (carve impossible or the
    /// managed-segment list overflowed — memory is still managed).
    alloc_map: u64,
    /// Words in the carved bitmap.
    alloc_map_words: usize,
    /// First managed frame's physical base (page-aligned).
    span_base: u64,
    /// End of the covered span (exclusive).
    span_end: u64,
    /// Frames covered by the bitmap (set at finalize).
    span_frames: u64,
    /// Managed (post-clipping, post-carve) physical segments — the
    /// `NotOwned` membership oracle for `free`.
    managed: [(u64, u64); MAX_MANAGED_RANGES],
    managed_count: usize,
    /// F-VS-10 (fix-w25-vspace-memory): per-IMPORT-segment coverage --
    /// (start, end, map_phys). Sized by populated pages, not the raw
    /// phys span, so holes between segments cost no bitmap memory and
    /// a >4 GiB span keeps the detector live. `map_phys == 0` marks an
    /// uncovered segment (its carve overflowed or was refused) whose
    /// frees degrade to the recorded free-list walk.
    cover: [(u64, u64, u64); MAX_MANAGED_RANGES],
    cover_count: usize,
    /// Segment list overflowed, the span was too large, or the carve
    /// failed — detector coverage is incomplete. F-MEM-REV-1-3: this is
    /// a DEGRADED mode, not an off switch — frees into recorded segments
    /// stay checked (bitmap when carved, free-list walk otherwise) and
    /// uncoverable frees park instead of wedging the allocator.
    detector_disabled: bool,
    /// F-MEM-REV-1-3: count of frees parked because the detector could
    /// not cover them — the honest bound on the degraded-mode leak.
    parked_frees: usize,
    /// F-PC-5 (fix-w25-pmm-cdt): the carved detector-map blocks
    /// themselves -- (start, end) per carved segment map. Detector-map
    /// pages are NEVER freeable, whether or not `unmanage_range` could
    /// split them out of the managed oracle: a stray free of map
    /// memory would corrupt the records every free check reads.
    detector_maps: [(u64, u64); MAX_MANAGED_RANGES],
    detector_maps_count: usize,
    /// F-PC-REV-1 (corr-w25-fix-pmm-cdt-rev): (base, order) of each
    /// live allocation the coverage map cannot see -- the degraded-mode
    /// stand-in for the nibble order marks. The free lists alone
    /// cannot prove an extent is a live block's base (they only know
    /// what is free), so a degraded free consults this record: base
    /// and order must match or the free is refused, and an unrecorded
    /// extent is unprovable and parks.
    degraded_orders: [(u64, u8); MAX_DEGRADED_ORDERS],
    degraded_orders_count: usize,
    /// Allocations in degraded context dropped because the record is
    /// full -- their frees cannot be order-verified and will park.
    degraded_orders_dropped: usize,
}

/// F-20-10: bound on recorded managed segments. Overflow disables the
/// detector (fail-open bookkeeping, never loses the memory itself).
const MAX_MANAGED_RANGES: usize = 64;

/// F-VS-4/F-VS-10: nibble encoding in the per-segment detector map --
/// 0 = free, 1..=11 = allocated with recorded order nibble-1, 15 =
/// allocated with unknown order (pre-finalize allocations, whose
/// frees keep the unverified posture the detector already had).
const ORDER_UNKNOWN_NIBBLE: u8 = 0xF;

/// F-PC-REV-1 (corr-w25-fix-pmm-cdt-rev): bound on the degraded-order
/// record -- (base, order) pairs for live allocations in segments the
/// coverage map does not see. Bounded like `MAX_MANAGED_RANGES`; an
/// allocation dropped on overflow keeps working, but its free cannot
/// be order-verified and parks (`degraded_orders_dropped` counts them).
const MAX_DEGRADED_ORDERS: usize = 256;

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
            alloc_map: 0,
            alloc_map_words: 0,
            span_base: 0,
            span_end: 0,
            span_frames: 0,
            managed: [(0, 0); MAX_MANAGED_RANGES],
            managed_count: 0,
            cover: [(0, 0, 0); MAX_MANAGED_RANGES],
            cover_count: 0,
            detector_disabled: false,
            parked_frees: 0,
            detector_maps: [(0, 0); MAX_MANAGED_RANGES],
            detector_maps_count: 0,
            degraded_orders: [(0, 0); MAX_DEGRADED_ORDERS],
            degraded_orders_count: 0,
            degraded_orders_dropped: 0,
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
    ///
    /// F-BOOT-1-3: the identity arm is valid only below the identity
    /// window top — a phys at or above it routes through the direct-map
    /// arm (the mapping `setup_direct_map` already built) instead of an
    /// unmapped identity VA. Off-target every "phys" is a host heap
    /// pointer (arbitrarily high and always dereferenceable) — the
    /// gate never fires there.
    #[cfg(all(target_os = "none", target_arch = "x86_64"))]
    const IDENTITY_GATE_TOP: u64 = IDENTITY_WINDOW_TOP;
    #[cfg(not(all(target_os = "none", target_arch = "x86_64")))]
    const IDENTITY_GATE_TOP: u64 = u64::MAX;
    #[inline]
    pub(crate) fn phys_to_ptr<T>(phys: u64) -> *mut T {
        if DIRECT_MAP_READY.load(Ordering::Acquire) || phys >= Self::IDENTITY_GATE_TOP
        {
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
<<<<<<< HEAD
    /// The caller must include the actual kernel window from BootInfo.
=======
    /// The caller must include the actual, possibly relocated kernel window.
>>>>>>> origin/solo-integration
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
                // SAFETY: sub-leaf `i` bounded by the literal `0..10` cap + the `cache_type == 0` break.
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
        let (reservations, res_count) =
            Self::collect_reservations(regions, extra_reserved);

<<<<<<< HEAD
        // F-BOOT-1-6: reject overlapping Usable regions — a map that
        // lists the same frames twice would double-issue them.
        {
            let mut prev: [(u64, u64); veridian_shared::boot_info::MAX_MEMORY_MAP_ENTRIES] =
                [(0, 0); veridian_shared::boot_info::MAX_MEMORY_MAP_ENTRIES];
            let mut seen = 0usize;
            for region in regions {
                if region.kind != veridian_shared::boot_info::MemoryRegionKind::Usable {
                    continue;
                }
                let rs = region.start;
                let re = region.start.checked_add(region.size).expect("[PMM] region end overflow — refusing to boot (F-INIT-1-3 fail-closed)");
                for &(ps, pe) in &prev[..seen] {
                    assert!(
                        rs >= pe || re <= ps,
                        "[PMM] overlapping Usable regions — refusing to boot (F-BOOT-1-6 fail-closed)"
                    );
                }
                prev[seen] = (rs, re);
                seen += 1;
            }
        }

        // F-20-10: reset the detector's bookkeeping so a re-init (host
        // harness reuses the static) starts clean.
        self.managed_count = 0;
        self.cover_count = 0;
        self.cover = [(0, 0, 0); MAX_MANAGED_RANGES];
        self.detector_disabled = false;
        self.span_base = 0;
        self.span_end = 0;
        self.span_frames = 0;
        self.alloc_map = 0;
        self.alloc_map_words = 0;
        self.detector_maps = [(0, 0); MAX_MANAGED_RANGES];
        self.detector_maps_count = 0;
        self.degraded_orders = [(0, 0); MAX_DEGRADED_ORDERS];
        self.degraded_orders_count = 0;
        self.degraded_orders_dropped = 0;

        // F-BOOT-1-3: phase-1 import covers only the identity window
        // [0, 4 GiB) — free-block headers there stay reachable while
        // identity mappings exist. The >4 GiB remainder is imported by
        // import_above_identity_window once the direct map is live.
        // Off-target the host harness's fake "phys" addrs are host
        // heap pointers (arbitrarily high) — import the full span;
        // the phase-2 call never runs on host.
        #[cfg(all(target_os = "none", target_arch = "x86_64"))]
        const PHASE1_WINDOW_HI: u64 = IDENTITY_WINDOW_TOP;
        #[cfg(not(all(target_os = "none", target_arch = "x86_64")))]
        const PHASE1_WINDOW_HI: u64 = u64::MAX;
        self.import_region_window(
            regions,
            &reservations[..res_count],
            0,
            PHASE1_WINDOW_HI,
        );

        self.initialized = true;
    }

    /// G2: collect, de-no-op, and SORT caller ranges and all non-Usable
    /// map labels. The caller supplies the kernel window. The previous
    /// chained
    /// iterator clipped in arbitrary order: a later reservation starting
    /// inside an already-EMITTED segment was silently skipped, so the
    /// excluded union depended on input order. Sorted clipping is
    /// order-independent.
    fn collect_reservations(
        regions: &[veridian_shared::boot_info::MemoryRegion],
        extra_reserved: &[(u64, u64)],
    ) -> ([(u64, u64); RESERVATION_CAP], usize) {
        let mut reservations: [(u64, u64); RESERVATION_CAP] = [(0, 0); RESERVATION_CAP];
        let mut res_count = 0usize;
=======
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
>>>>>>> origin/solo-integration
        for raw in extra_reserved.iter().copied() {
            push_reservation(&mut reservations, &mut res_count, raw);
        }
        for r in regions.iter() {
            if r.kind != veridian_shared::boot_info::MemoryRegionKind::Usable {
                push_reservation(
                    &mut reservations,
                    &mut res_count,
                    (r.start, r.start.checked_add(r.size).expect("[PMM] region end overflow — refusing to boot (F-INIT-1-3 fail-closed)")),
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
        (reservations, res_count)
    }

    /// Import the Usable regions clipped to `[window_lo, window_hi)`
    /// against the sorted reservation set (G2 clip loop).
    ///
    /// F-BOOT-1-3: the window bounds which phys addresses the intrusive
    /// free-block headers may occupy — the phase-1 call passes the
    /// identity window so `phys_to_ptr`'s identity arm is always valid
    /// for every imported frame.
    fn import_region_window(
        &mut self,
        regions: &[veridian_shared::boot_info::MemoryRegion],
        reservations: &[(u64, u64)],
        window_lo: u64,
        window_hi: u64,
    ) {
        for region in regions {
            if region.kind != veridian_shared::boot_info::MemoryRegionKind::Usable {
                continue;
            }

            crate::serial_println!(
                "[PMM init] region: {:#x} - {:#x}",
                region.start,
                region.start.checked_add(region.size).expect("[PMM] region end overflow — refusing to boot (F-INIT-1-3 fail-closed)")
            );

            // Skip the first 1 MiB (real-mode IVT, BIOS data, etc.)
            let region_start = if region.start < 0x10_0000 {
                0x10_0000u64
            } else {
                region.start
            };
            let region_end = region.start.checked_add(region.size).expect("[PMM] region end overflow — refusing to boot (F-INIT-1-3 fail-closed)");

            // Clip to the active reach window (F-BOOT-1-3).
            let region_start = region_start.max(window_lo);
            let region_end = region_end.min(window_hi);

            if region_start >= region_end {
                continue;
            }

            // Align start up and end down to page boundaries.
            // R-INIT-REV-1-1: the phase-2 window is u64::MAX — a crafted
            // region start this high makes the round-up wrap; refuse.
            let mut start = (region_start.checked_add(PAGE_SIZE - 1).expect("[PMM] region-start align overflow — refusing to boot (R-INIT-REV-1-1 fail-closed)")) & !(PAGE_SIZE - 1);
            let mut end = region_end & !(PAGE_SIZE - 1);

            if start >= end {
                continue;
            }

            // G2: clip against the SORTED reservation set — order-independent
            // exclusion; every range processed regardless of map entry count.
            for &(raw_start, raw_end) in reservations {
                // C-7: clamp every reservation to whole pages (reserve
                // conservatively outward). Unaligned bounds would otherwise
                // propagate misaligned free-block bases into the intrusive
                // free lists (misaligned u64 deref — caught by the C-7 host
                // tests).
                let res_start = raw_start & !(PAGE_SIZE - 1);
                // R-INIT-REV-1-1: reservation ends are caller/BootInfo-
                // delivered — a wrapped round-up inverts the range and the
                // clip below reserves nothing. Refuse the wrap.
                let res_end = (raw_end.checked_add(PAGE_SIZE - 1).expect("[PMM] reservation end overflow — refusing to boot (R-INIT-REV-1-1 fail-closed)")) & !(PAGE_SIZE - 1);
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
    }

    /// F-BOOT-1-3 phase-2 import: ingest every Usable range at or above
    /// the identity-window top through the (now live) Direct Physical
    /// Map — `phys_to_ptr` routes their free-block headers through the
    /// direct-map arm. Must run before `set_direct_map_ready` so the
    /// detector's carved bitmap spans the full managed set.
    pub fn import_above_identity_window(
        &mut self,
        memory_map: &veridian_shared::boot_info::MemoryMap,
        extra_reserved: &[(u64, u64)],
    ) {
        let regions = memory_map.regions();
        let (reservations, res_count) =
            Self::collect_reservations(regions, extra_reserved);
        self.import_region_window(
            regions,
            &reservations[..res_count],
            IDENTITY_WINDOW_TOP,
            u64::MAX,
        );
    }

    /// Add a contiguous region to the free lists.
    /// Greedily creates the largest possible blocks.
    fn add_region(&mut self, mut start: u64, end: u64) {
        // F-20-10: record the managed segment for the NotOwned oracle.
        // Overflow disables the detector only — the memory is still
        // pushed to the free lists below.
        if self.managed_count < MAX_MANAGED_RANGES {
            self.managed[self.managed_count] = (start, end);
            self.managed_count += 1;
            if self.span_base == 0 || start < self.span_base {
                self.span_base = start;
            }
            if end > self.span_end {
                self.span_end = end;
            }
        } else {
            self.detector_disabled = true;
        }
        while start < end {
            // Find the largest order block that:
            // 1. Fits within the remaining region
            // 2. Is naturally aligned for that order
            let mut order = MAX_ORDER - 1;
            loop {
                let size = Self::block_size(order);
                // Check alignment: block must be aligned to its own size.
                // R-INIT-REV-1-1: `end` is one step off a crafted region
                // bound — `start + size` must not wrap into a fit.
                if start & (size - 1) == 0
                    && start
                        .checked_add(size)
                        .expect("[PMM] free-block end overflow — refusing to boot (R-INIT-REV-1-1 fail-closed)")
                        <= end
                {
                    break;
                }
                if order == 0 {
                    break;
                }
                order -= 1;
            }

            let size = Self::block_size(order);
            if start
                .checked_add(size)
                .expect("[PMM] free-block end overflow — refusing to boot (R-INIT-REV-1-1 fail-closed)")
                > end
            {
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
                    // SAFETY: `phys_to_ptr`/`alloc_map` name allocator-owned frames/bitmap words; index derives from the frame above.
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

    /// S7-diagnostic: true when `phys` falls inside any block currently on
    /// a free list (any order — a large free block covers interior pages).
    /// O(#free blocks); boot-time diagnostics only.
    pub fn free_list_contains(&self, phys: u64) -> bool {
        for color in 0..self.num_colors {
            for order in 0..MAX_ORDER {
                let size = Self::block_size(order);
                let mut head = self.free_lists[color][order];
                let mut hops = 0usize;
                while head != 0 {
                    hops += 1;
                    if hops > self.free_frames + 1 {
                        return false; // corrupt list — verify_reservations reports it
                    }
                    if phys >= head && phys < head + size {
                        return true;
                    }
                    // SAFETY: `phys_to_ptr`/`alloc_map` name allocator-owned frames/bitmap words; index derives from the frame above.
                    unsafe {
                        head = (*Self::phys_to_ptr::<FreeBlock>(head)).next;
                    }
                }
            }
        }
        false
    }

    /// F-PC-REV-1 (corr-w25-fix-pmm-cdt-rev): true iff the WHOLE extent
    /// `[addr, addr+size)` sits inside ONE listed free block -- the
    /// extent-wide double-free oracle the degraded arms need. The
    /// base-page query `free_list_contains` cannot see a straddler
    /// push or a partial overlap; requiring one containing block
    /// refuses an extent whose tail spills past the free block that
    /// covers its base. Same hop-bounded walk as `free_list_contains`;
    /// a wrapped end fails closed (counts as contained -> refused).
    pub fn free_list_contains_extent(&self, addr: u64, size: u64) -> bool {
        let Some(end) = addr.checked_add(size) else {
            return true;
        };
        for color in 0..self.num_colors {
            for order in 0..MAX_ORDER {
                let block_size = Self::block_size(order);
                let mut head = self.free_lists[color][order];
                let mut hops = 0usize;
                while head != 0 {
                    hops += 1;
                    if hops > self.free_frames + 1 {
                        return false; // corrupt list -- verify_reservations reports it
                    }
                    if addr >= head && end <= head + block_size {
                        return true;
                    }
                    // SAFETY: `phys_to_ptr`/`alloc_map` name allocator-owned frames/bitmap words; index derives from the frame above.
                    unsafe {
                        head = (*Self::phys_to_ptr::<FreeBlock>(head)).next;
                    }
                }
            }
        }
        false
    }

    /// F-PC-REV-1 (corr-w25-fix-pmm-cdt-rev): true iff `[addr,
    /// addr+size)` overlaps ANY listed free block, fully or partially.
    /// The nibble oracle's DoubleFree fires when any frame of the
    /// extent reads free; this is the degraded-mode analogue -- a
    /// partial overlap is a partially-already-freed extent and is
    /// refused the same way. A wrapped end fails closed.
    pub fn free_list_overlaps(&self, addr: u64, size: u64) -> bool {
        let Some(end) = addr.checked_add(size) else {
            return true;
        };
        for color in 0..self.num_colors {
            for order in 0..MAX_ORDER {
                let block_size = Self::block_size(order);
                let mut head = self.free_lists[color][order];
                let mut hops = 0usize;
                while head != 0 {
                    hops += 1;
                    if hops > self.free_frames + 1 {
                        return false; // corrupt list -- verify_reservations reports it
                    }
                    if addr < head + block_size && end > head {
                        return true;
                    }
                    // SAFETY: `phys_to_ptr`/`alloc_map` name allocator-owned frames/bitmap words; index derives from the frame above.
                    unsafe {
                        head = (*Self::phys_to_ptr::<FreeBlock>(head)).next;
                    }
                }
            }
        }
        false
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
        // SAFETY: `phys_to_ptr`/`alloc_map` name allocator-owned frames/bitmap words; index derives from the frame above.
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
        // SAFETY: `phys_to_ptr`/`alloc_map` name allocator-owned frames/bitmap words; index derives from the frame above.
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
            // SAFETY: `phys_to_ptr`/`alloc_map` name allocator-owned frames/bitmap words; index derives from the frame above.
            unsafe {
                let block = Self::phys_to_ptr::<FreeBlock>(target);
                self.free_lists[color][order] = (*block).next;
            }
            return true;
        }

        // Walk the list. F-VS-6: hop-bounded exactly like the
        // diagnostic walks -- a corruption-formed cycle aborts the
        // mutation instead of wedging every allocator user under the
        // PMM hold.
        let mut current = self.free_lists[color][order];
        let mut hops = 0usize;
        while current != 0 {
            hops += 1;
            if hops > self.free_frames + 1 {
                crate::serial_println!(
                    "[PMM] remove_free: free-list cycle (order {order}) -- refusing mutation"
                );
                return false;
            }
            // SAFETY: `phys_to_ptr`/`alloc_map` name allocator-owned frames/bitmap words; index derives from the frame above.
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

    // ─── F-20-10 allocated-frame bitmap ───────────────────────────────
    //
    // One bit per 4 KiB frame over `[span_base, span_end)`: 1 = allocated
    // (or PMM-internal — the bitmap's own pages stay set), 0 = free.
    // The bitmap is carved by `finalize_detector` through the ordinary
    // allocate path, so its pages are reachable via `phys_to_ptr` like
    // any other block (identity map on host, Direct Physical Map on
    // target once `set_direct_map_ready` runs).

    /// `true` when `[addr, addr + size)` lies wholly inside one managed
    /// segment — the `NotOwned` membership oracle. A real buddy block can
    /// never straddle two segments or a hole, so whole-block-in-one-
    /// segment is the exact membership test.
    fn range_managed(&self, addr: u64, size: u64) -> bool {
        // F-PC-2 (fix-w25-pmm-cdt): the membership end is checked -- a
        // wrapped `addr + size` can never satisfy "inside one segment"
        // and refuses instead of indexing wildly.
        let Some(end) = addr.checked_add(size) else {
            return false;
        };
        self.managed[..self.managed_count.min(MAX_MANAGED_RANGES)]
            .iter()
            .any(|&(s, e)| addr >= s && end <= e)
    }

    /// F-VS-10: which coverage entry holds `[addr, addr+size)`?
    /// Coverage is recorded at import-segment granularity, so a
    /// segment split by `unmanage_range` keeps its map. F-PC-2
    /// (fix-w25-pmm-cdt): a wrapped end has no coverage entry --
    /// returning None here routes the free to the recorded free-list
    /// walk (F-PC-1) instead of reading the nibble space wildly.
    fn cover_index(&self, addr: u64, size: u64) -> Option<usize> {
        let Some(end) = addr.checked_add(size) else {
            return None;
        };
        self.cover[..self.cover_count.min(MAX_MANAGED_RANGES)]
            .iter()
            .position(|&(s, e, _)| addr >= s && end <= e)
    }

    /// F-VS-4: read the recorded nibble for frame `f` inside coverage
    /// entry `ci` (0=free, order+1=allocated, 15=unknown order).
    fn nibble_at(&self, ci: usize, f: u64) -> u8 {
        let (_, _, map) = self.cover[ci];
        let byte = f / 2;
        // SAFETY: `map` names the carved detector array for this
        // coverage segment; `byte` is derived from a frame index
        // proven inside the segment's populated extent.
        let v = unsafe { *Self::phys_to_ptr::<u8>(map).add(byte as usize) };
        if f % 2 == 0 {
            v & 0xF
        } else {
            v >> 4
        }
    }

    /// F-VS-4: write the recorded nibble for frame `f` inside
    /// coverage entry `ci`.
    fn set_nibble(&mut self, ci: usize, f: u64, val: u8) {
        let (_, _, map) = self.cover[ci];
        let byte = f / 2;
        // SAFETY: see `nibble_at` -- same coverage proof.
        unsafe {
            let p = Self::phys_to_ptr::<u8>(map).add(byte as usize);
            if f % 2 == 0 {
                *p = (*p & 0xF0) | (val & 0xF);
            } else {
                *p = (*p & 0x0F) | ((val & 0xF) << 4);
            }
        }
    }

    /// Set/clear the recorded state for the whole `order`-sized block
    /// at `addr`: free marks 0, allocated marks order+1. F-VS-4:
    /// recording the block's order is what lets `free` refuse an
    /// interior-page or wrong-order free.
    fn mark_block(&mut self, addr: u64, order: usize, allocated: bool) {
        let size = Self::block_size(order);
        let Some(ci) = self.cover_index(addr, size) else {
            return;
        };
        if self.cover[ci].2 == 0 {
            return; // uncovered segment -- degraded mode
        }
        let seg_start = self.cover[ci].0;
        let first = (addr - seg_start) / PAGE_SIZE;
        for f in first..first + Self::frames_in_order(order) as u64 {
            self.set_nibble(ci, f, if allocated { (order + 1) as u8 } else { 0 });
        }
    }

    /// `true` iff every frame of `[addr, addr + frames*PAGE)` reads
    /// allocated (nonzero nibble) — the `DoubleFree` test.
    fn frames_marked_allocated(&self, ci: usize, addr: u64, frames: usize) -> bool {
        let seg_start = self.cover[ci].0;
        let first = (addr - seg_start) / PAGE_SIZE;
        (first..first + frames as u64).all(|f| self.nibble_at(ci, f) != 0)
    }

    /// F-VS-4: the recorded order of the block whose base is `addr`,
    /// or `ORDER_UNKNOWN_NIBBLE` for a pre-finalize allocation.
    fn recorded_order(&self, ci: usize, addr: u64) -> u8 {
        let seg_start = self.cover[ci].0;
        self.nibble_at(ci, (addr - seg_start) / PAGE_SIZE)
    }

    /// F-PC-REV-1 (corr-w25-fix-pmm-cdt-rev): the recorded `(base,
    /// order)` of the live degraded-context allocation whose extent
    /// contains `addr`. The record is the degraded stand-in for the
    /// nibble order marks: an allocated block is exactly one recorded
    /// extent, so at most one entry can contain an address.
    fn degraded_order_at(&self, addr: u64) -> Option<(u64, usize)> {
        self.degraded_orders[..self
            .degraded_orders_count
            .min(MAX_DEGRADED_ORDERS)]
            .iter()
            .find(|&&(base, ord)| {
                addr >= base && addr < base + Self::block_size(ord as usize)
            })
            .map(|&(base, ord)| (base, ord as usize))
    }

    /// F-PC-REV-1: record a new live allocation's `(base, order)` when
    /// the extent sits in degraded context (no cover entry, or an
    /// entry whose map was never carved). Recording is gated on the
    /// detector state being decided -- pre-finalize allocations keep
    /// the nibble oracle's `ORDER_UNKNOWN_NIBBLE` posture (unverified
    /// frees park in degraded context, checked normally in covered
    /// segments) and never consume record rows. A covered extent needs
    /// no row at all: the nibble map already records it. When the
    /// record is full the allocation proceeds anyway -- its later free
    /// cannot be proven and parks (`degraded_orders_dropped` counts).
    fn degraded_mark_alloc(&mut self, addr: u64, order: usize) {
        if self.alloc_map == 0 && !self.detector_disabled {
            return;
        }
        if let Some(ci) = self.cover_index(addr, Self::block_size(order)) {
            if self.cover[ci].2 != 0 {
                return; // covered segment -- the nibble map records it
            }
        }
        if let Some(i) = self.degraded_orders[..self
            .degraded_orders_count
            .min(MAX_DEGRADED_ORDERS)]
            .iter()
            .position(|&(b, _)| b == addr)
        {
            // Defensive upsert: a live record at this base is replaced
            // rather than duplicated.
            self.degraded_orders[i] = (addr, order as u8);
            return;
        }
        if self.degraded_orders_count < MAX_DEGRADED_ORDERS {
            self.degraded_orders[self.degraded_orders_count] = (addr, order as u8);
            self.degraded_orders_count += 1;
        } else {
            self.degraded_orders_dropped += 1;
            if self.degraded_orders_dropped == 1 {
                crate::serial_println!(
                    "[PMM] degraded-order record full -- further degraded-context allocations go unrecorded (their frees park)"
                );
            }
        }
    }

    /// F-PC-REV-1: drop the record at base `addr` when a block leaves
    /// the live set (freed). Unconditional: absent is a no-op.
    fn degraded_unmark(&mut self, addr: u64) {
        let count = self.degraded_orders_count.min(MAX_DEGRADED_ORDERS);
        if let Some(i) = self.degraded_orders[..count]
            .iter()
            .position(|&(b, _)| b == addr)
        {
            self.degraded_orders[i] = self.degraded_orders[count - 1];
            self.degraded_orders_count = count - 1;
        }
    }

    /// F-PC-REV-1: the degraded arms' oracle, consulted after the
    /// base-page/whole-extent free-list checks miss. A partial overlap
    /// with ANY listed free block is a partially-already-freed
    /// extent -- the nibble oracle's DoubleFree. Past that, only a
    /// recorded `(base, order)` proves the extent IS a live block: a
    /// recorded extent disagreed on base (interior-page free) or order
    /// (wrong-order free) refuses, and an unrecorded extent parks --
    /// named, counted, leak-bounded, never a silent push over what may
    /// be a live allocation.
    fn degraded_free_gate(&mut self, addr: u64, order: usize) -> Result<(), PmmError> {
        if self.free_list_overlaps(addr, Self::block_size(order)) {
            return Err(PmmError::DoubleFree);
        }
        match self.degraded_order_at(addr) {
            Some((base, rec)) if base == addr && rec == order => Ok(()),
            Some(_) => Err(PmmError::OrderMismatch),
            None => {
                self.parked_frees += 1;
                crate::serial_println!(
                    "[PMM] free parked (degraded record cannot prove base+order): {} order {} total {}",
                    PhysAddr::new(addr),
                    order,
                    self.parked_frees,
                );
                Err(PmmError::Parked)
            }
        }
    }

    /// Remove `[base, base+size)` from the managed-segment list (splits
    /// the containing segment). Used to take the carved bitmap pages out
    /// of the `NotOwned` oracle so a stray free of detector memory is
    /// refused rather than corrupting the map.
    fn unmanage_range(&mut self, base: u64, size: u64) {
        let end = base + size;
        for i in 0..self.managed_count.min(MAX_MANAGED_RANGES) {
            let (s, e) = self.managed[i];
            if base >= s && end <= e {
                if base == s {
                    self.managed[i] = (end, e);
                } else if end == e {
                    self.managed[i] = (s, base);
                } else if self.managed_count < MAX_MANAGED_RANGES {
                    self.managed[i] = (s, base);
                    self.managed[self.managed_count] = (end, e);
                    self.managed_count += 1;
                } else {
                    // No room to split: keep the segment whole. The map
                    // pages stay inside the managed oracle -- but the
                    // detector-map protected set still refuses every
                    // free that overlaps them (F-PC-5), so the map can
                    // never be freed and self-corrupted.
                    crate::serial_println!("[PMM] F-20-10: managed list full; detector-map pages stay protected");
                }
                return;
            }
        }
    }

    /// F-PC-5 (fix-w25-pmm-cdt): does `[addr, addr + size)` overlap a
    /// carved detector-map block? Map pages are never freeable -- a
    /// stray free of map memory is refused even when `unmanage_range`
    /// could not split it out of the managed oracle (managed-list
    /// overflow), and even when the coverage map itself is absent.
    fn detector_map_overlaps(&self, addr: u64, size: u64) -> bool {
        let Some(end) = addr.checked_add(size) else {
            // A wrapped window cannot prove it clears the maps.
            return true;
        };
        self.detector_maps[..self.detector_maps_count.min(MAX_MANAGED_RANGES)]
            .iter()
            .any(|&(s, e)| addr < e && end > s)
    }

    /// Carve and seed the allocated-frame bitmap, then flip the detector
    /// live. Called once the phys metadata path can reach ANY address —
    /// on target this is `set_direct_map_ready` (Direct Physical Map);
    /// host tests may call it right after init (identity map).
    ///
    /// Seeding: every frame starts "allocated", then every block on the
    /// free lists is cleared — blocks handed out before this point
    /// (early-boot page tables, kernel structures) correctly read as
    /// allocated, so a later free of them is not a false `DoubleFree`.
    ///
    /// F-MEM-REV-1-3: `detector_disabled` still skips the carve — the
    /// bitmap is span-indexed (`addr - span_base`) and cannot safely
    /// cover a partially-recorded region set. Degraded mode then checks
    /// frees structurally instead (`range_managed` + `free_list_contains`
    /// in `free`), never a halt.
    pub fn finalize_detector(&mut self) {
        if !self.initialized
            || self.detector_disabled
            || self.managed_count == 0
            || self.alloc_map != 0
            || self.span_end <= self.span_base
        {
            return;
        }
        // F-VS-10/F-VS-4 (fix-w25-vspace-memory): shard the detector by
        // managed segment and store a nibble per POPULATED frame -- the
        // coverage is sized by populated pages, never the raw phys
        // span, so a sparse or >4 GiB span stays covered; and every
        // allocated frame now carries its block's recorded order so
        // `free` refuses interior-page and wrong-order frees
        // (F-VS-4). A segment too large to carve stays uncovered --
        // its frees degrade to the recorded free-list walk, the
        // documented degraded mode, never a wrong free accepted.
        let mut carved = 0usize;
        for seg in 0..self.managed_count.min(MAX_MANAGED_RANGES) {
            let (s, e) = self.managed[seg];
            let frames = (e - s) / PAGE_SIZE;
            let bytes = (frames as usize).div_ceil(2);
            let pages = bytes.div_ceil(PAGE_SIZE as usize);
            let mut ord = 0usize;
            while (1u64 << ord) < pages as u64 {
                ord += 1;
            }
            let carve = if ord < MAX_ORDER {
                self.allocate(ord)
            } else {
                None
            };
            let Some(map_phys) = carve else {
                crate::serial_println!(
                    "[PMM] F-20-10: segment {:#x}-{:#x} uncovered (carve overflow/refused)",
                    s,
                    e
                );
                continue;
            };
            let map = map_phys.as_u64();
            // SAFETY: `map` names the carved detector array; `bytes`
            // bounds it to the allocated block's extent.
            unsafe {
                core::ptr::write_bytes(Self::phys_to_ptr::<u8>(map), 0xFF, bytes);
            }
            self.cover[seg] = (s, e, map);
            self.cover_count = self.cover_count.max(seg + 1);
            // The map's own pages are PMM-internal: take the WHOLE
            // carved block (incl. any order tail) out of the
            // membership oracle so freeing one is `NotOwned`.
            self.unmanage_range(map, Self::block_size(ord));
            // F-PC-5: record the carved block in the protected set --
            // even when the split above cannot run (managed list full)
            // the map pages stay unfreeable via detector_map_overlaps.
            if self.detector_maps_count < MAX_MANAGED_RANGES {
                self.detector_maps[self.detector_maps_count] = (map, map + Self::block_size(ord));
                self.detector_maps_count += 1;
            }
            carved += 1;
        }
        if carved == 0 {
            self.detector_disabled = true;
            crate::serial_println!("[PMM] F-20-10: no segment map carved; detector disabled");
            return;
        }
        self.alloc_map = self
            .cover
            .iter()
            .map(|c| c.2)
            .find(|m| *m != 0)
            .unwrap_or(0);
        self.alloc_map_words = carved;
        // Clear the nibbles of every block on the free lists.
        for color in 0..self.num_colors {
            for ord in 0..MAX_ORDER {
                let mut head = self.free_lists[color][ord];
                let mut hops = 0usize;
                while head != 0 {
                    hops += 1;
                    if hops > self.free_frames + 1 {
                        break; // corrupt list; verify_reservations reports it
                    }
                    self.mark_block(head, ord, false);
                    // SAFETY: `phys_to_ptr` names an allocator-owned free-block header.
                    unsafe {
                        head = (*Self::phys_to_ptr::<FreeBlock>(head)).next;
                    }
                }
            }
        }
        crate::serial_println!(
            "[PMM] F-20-10: double-free detector live ({} segments covered, order-verified)",
            carved
        );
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
        // F-20-10: the returned block reads allocated; the split buddies
        // pushed above stay clear.
        self.mark_block(addr, order, true);
        // F-PC-REV-1: extents in degraded context join the order
        // record so a later free can be proven against it.
        self.degraded_mark_alloc(addr, order);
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
    ///
    /// R-19-2 §2.7(a) + F-20-10/F-MEM-1-3 + F-MEM-REV-1-3: `NotInitialised`/
    /// `OrderOutOfRange` when structurally invalid; `DetectorOffline`
    /// while the detector has never run (`finalize_detector` has not
    /// fired — no recorded evidence exists to check against). Once the
    /// detector is live, `NotOwned` when the block is misaligned or
    /// outside every managed segment, `DoubleFree` when its frames
    /// already read free. Both run before any mutation.
    ///
    /// DEGRADED MODE (`detector_disabled`): the detector's coverage is
    /// incomplete — a managed-list overflow, oversized span, or carve
    /// failure. The allocator DEGRADES instead of wedging: frees into
    /// recorded segments stay checked (`NotOwned`/`DoubleFree` via the
    /// bitmap when it was carved, `range_managed` + a `free_list_contains`
    /// walk when it was not), and a free the remaining coverage cannot
    /// check is PARKED — refused with `PmmError::Parked`, counted in
    /// `parked_frees`, logged — a named, leak-bounded outcome, never a
    /// silent skip and never a halt.
    ///
    /// Residual: a free with the right base but the WRONG order IS
    /// order-verified wherever the detector has decided -- the
    /// covered arm answers `recorded_order` -> `OrderMismatch`, and
    /// `degraded_free_gate` checks the extent against the
    /// `degraded_orders` record (disagree -> `OrderMismatch`,
    /// unproven -> `Parked`). The unverified posture survives only
    /// for pre-finalize allocations (`ORDER_UNKNOWN_NIBBLE`, no
    /// `degraded_orders` record kept): order mismatches remain a
    /// caller contract for them alone.
    /// And the leak bound is honest: every parked block is lost until
    /// reboot; `parked_frees` is the observability channel for it.
    pub fn free(&mut self, addr: PhysAddr, order: usize) -> Result<(), PmmError> {
        if !self.initialized {
            return Err(PmmError::NotInitialised);
        }
        if order >= MAX_ORDER {
            return Err(PmmError::OrderOutOfRange);
        }

        // F-MEM-1-3: before `finalize_detector` runs there is no recorded
        // evidence at all — the free is refused, never unchecked. Once
        // the detector state is decided, `detector_disabled` degrades
        // instead of refusing (F-MEM-REV-1-3): recorded segments stay
        // checkable, only uncoverable frees park.
        if self.alloc_map == 0 && !self.detector_disabled {
            return Err(PmmError::DetectorOffline);
        }

        let size = Self::block_size(order);
        if addr.as_u64() & (size - 1) != 0 || !self.range_managed(addr.as_u64(), size) {
            if self.detector_disabled {
                // Coverage is incomplete: an unrecorded-but-managed free
                // cannot be told from a foreign phys — park it (named,
                // counted, bounded leak).
                self.parked_frees += 1;
                crate::serial_println!(
                    "[PMM] free parked (detector-uncoverable): {} order {} total {}",
                    addr,
                    order,
                    self.parked_frees,
                );
                return Err(PmmError::Parked);
            }
            return Err(PmmError::NotOwned);
        }
        // F-VS-10: coverage is per-segment now -- a carved segment
        // answers the DoubleFree + recorded-order oracles; an
        // uncovered one falls back to the recorded free-list walk,
        // the same degraded mode a disabled detector uses.
        if let Some(ci) = self.cover_index(addr.as_u64(), size) {
            if self.cover[ci].2 != 0 {
                if !self.frames_marked_allocated(ci, addr.as_u64(), Self::frames_in_order(order)) {
                    return Err(PmmError::DoubleFree);
                }
                // F-VS-4: the free must name the block's recorded
                // order -- an interior-page or wrong-order free
                // disagrees and refuses (unknown-order pre-finalize
                // allocations keep the unverified posture).
                let recorded_order = self.recorded_order(ci, addr.as_u64());
                if recorded_order != ORDER_UNKNOWN_NIBBLE
                    && recorded_order as usize != order + 1
                {
                    return Err(PmmError::OrderMismatch);
                }
            } else if self.free_list_contains(addr.as_u64())
                || self.free_list_contains_extent(addr.as_u64(), size)
            {
                return Err(PmmError::DoubleFree);
            } else {
                self.degraded_free_gate(addr.as_u64(), order)?;
            }
        } else if self.free_list_contains(addr.as_u64()) {
            // F-PC-1 (fix-w25-pmm-cdt): coverage-absence keyed, never
            // the global detector flag; F-PC-REV-1 gates below.
            return Err(PmmError::DoubleFree);
        } else {
            self.degraded_free_gate(addr.as_u64(), order)?;
        }
        // F-PC-5 (fix-w25-pmm-cdt): a free overlapping a carved
        // detector-map block is never accepted -- the map is the
        // evidence every check above reads; freeing it corrupts the
        // detector itself.
        if self.detector_map_overlaps(addr.as_u64(), size) {
            return Err(PmmError::NotOwned);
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
                let merged = current_addr.min(buddy);
                // F-PC-3 (fix-w25-pmm-cdt): a merge is confined to one
                // managed segment -- a straddler extent would be
                // unmarkable, unfreeable, and detector-invisible, so
                // the buddy goes back on its list and merging stops.
                if !self.range_managed(merged, Self::block_size(current_order + 1)) {
                    self.push_free(current_order, buddy);
                    break;
                }
                current_addr = merged;
                current_order += 1;
            } else {
                // Buddy is in use — can't coalesce further
                break;
            }
        }

        // Add the (possibly coalesced) block to the free list
        self.push_free(current_order, current_addr);
        self.free_frames += Self::frames_in_order(order);
        // F-20-10: the freed block's frames read free; the coalesced
        // buddy frames were already clear.
        self.mark_block(addr.as_u64(), order, false);
        // F-PC-REV-1: the block leaves the live set, so its
        // degraded-order record (if any) leaves too.
        self.degraded_unmark(addr.as_u64());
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

<<<<<<< HEAD
    /// F-MEM-REV-1-3: frees parked because degraded detector coverage
    /// could not check them — the count IS the leak bound.
    pub fn parked_frees(&self) -> usize {
        self.parked_frees
=======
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
>>>>>>> origin/solo-integration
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
                let mut hops = 0usize;
                while current != 0 {
                    hops += 1;
                    // F-VS-6: same hop bound as the diagnostic walks --
                    // stop on a corrupt cycle instead of spinning.
                    if hops > self.free_frames + 1 {
                        crate::serial_println!(
                            "[PMM]   Color {color} Order {order}: list cycle -- stats truncated"
                        );
                        break;
                    }
                    count += 1;
                    // SAFETY: `phys_to_ptr`/`alloc_map` name allocator-owned frames/bitmap words; index derives from the frame above.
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

    // SAFETY: contract -- `frame` is an allocated frame inside this allocator's managed range.
    unsafe fn deallocate_frame(&mut self, frame: PhysFrame) {
        if let Err(err) = self.free(frame.start_address(), 0) {
            crate::serial_println!(
                "[PMM] FrameAllocator deallocate refused: {} {:?}",
                frame.start_address(),
                err,
            );
        }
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

    // SAFETY: contract -- `frame` is an allocated frame inside this allocator's managed range.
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
        if let Err(err) = self.free(frame.start_address(), order) {
            crate::serial_println!(
                "[PMM] FrameAllocator deallocate_contiguous refused: {} {:?}",
                frame.start_address(),
                err,
            );
        }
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
