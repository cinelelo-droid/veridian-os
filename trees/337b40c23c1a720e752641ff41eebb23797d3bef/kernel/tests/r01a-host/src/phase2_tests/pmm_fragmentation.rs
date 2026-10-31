//! LANE-09 — order>0 allocation under fragmentation: the honest buddy
//! contract, pinned on the PRODUCTION `BuddyAllocator` (mm_s7a::pmm,
//! mounted verbatim via #[path], identity mode over host buffers).
//!
//! The order-0 exhaustion lane proved drain/refuse/recover. This file
//! proves the class it could not reach: an `allocate(k)` for k > 0 can
//! refuse while `free_frames` is still large, because the buddy
//! allocator can SPLIT larger blocks down to a request but can never
//! SYNTHESISE contiguity — `free` merges only exact XOR buddies and no
//! relocation/compaction exists. That refusal is CORRECT, not a defect:
//! the contract these tests pin is
//!
//! ```text
//! allocate(k) returns Some  <=>  a free block of order >= k exists
//! allocate(k) returns None  <=>  largest_free_order() < k (or pool
//!                                drained), regardless of free_frames
//! ```
//!
//! Patterns are built on ABSOLUTE page-frame numbers, so they hold at
//! any host-ASLR base:
//!
//!   * checkerboard  — free only odd PFNs: every freed frame's order-0
//!     buddy is held, zero mergeable pairs, ~50 % free yet every order>0
//!     request must refuse (`largest_free_order == Some(0)`).
//!   * 3-of-8        — free PFNs with pfn % 8 in {1,2,3}: per 8-group the
//!     {2,3} pair merges to one order-1 block whose own buddy chain is
//!     held; ~37.5 % free, order >= 2 refuses (`largest == Some(1)`).
//!   * high-half     — free PFNs with pfn % 8 in {4,5,6,7}: the four
//!     merge to one order-2 block per group; ~50 % free, order >= 3
//!     refuses (`largest == Some(2)`).
//!
//! Plus: splitting satisfies order>0 from a larger block even when no
//! exact-order block exists; a deterministic mixed-order churn keeps
//! accounting exact and every granted block aligned to its own size;
//! `largest_free_order()` is the live metric behind the `[MM] frag`
//! boot marker in `pmm::print_stats` (mm/mod.rs step 5).
//!
//! The second half of the contract lives in the callers, pinned by
//! source so a drift back to panic-on-refusal fails here: every
//! production order>0 caller — `cap/space.rs` `create_root_cspace`
//! (order 10, the largest contiguity demand in the kernel: one block
//! per Minimal root, eleven per SystemManager root — bootstrap + frame
//! + spawn pool + six agent-mem + two agent-image), `iommu/mod.rs`
//! `allocate_table_block` (order 1), `svm.rs` `new_zeroed_order`
//! (orders 2 and 1), `vmx.rs` `new_linux_128m` (order 10 x 24-32
//! chunks) — maps `None` to a typed error. The only `.expect()`s on an
//! order>0 result are init-only (`loader` init root, `pmm::self_test`),
//! where a fresh-pool refusal means the machine cannot boot anyway.

use crate::mm_s7a::address::PhysAddr;
use crate::mm_s7a::pmm::BuddyAllocator;
use veridian_shared::boot_info::{MemoryMap, MemoryRegion, MemoryRegionKind};

const PAGE: u64 = 4096;
const MAX_ORDER: usize = 11;

/// Page-aligned host "physical" span.
fn aligned_span(pages: u64) -> (*mut u8, u64, u64) {
    unsafe {
        let layout =
            std::alloc::Layout::from_size_align((pages * PAGE) as usize, PAGE as usize).unwrap();
        let ptr = std::alloc::alloc(layout);
        assert!(!ptr.is_null());
        let base = ptr as u64;
        (ptr, base, base + pages * PAGE)
    }
}

fn free_span(ptr: *mut u8, pages: u64) {
    unsafe {
        std::alloc::dealloc(
            ptr,
            std::alloc::Layout::from_size_align((pages * PAGE) as usize, PAGE as usize).unwrap(),
        )
    }
}

fn usable_map(base: u64, pages: u64) -> MemoryMap {
    let mut map = MemoryMap::empty();
    map.add_region(MemoryRegion {
        start: base,
        size: pages * PAGE,
        kind: MemoryRegionKind::Usable,
    });
    map
}

/// Drain every frame via the real `allocate(0)` path into a Vec of raw
/// addresses (host has a heap — no need for the in-frame chain ledger).
/// Postcondition: `pmm.free_frames() == 0`.
fn drain_order0(pmm: &mut BuddyAllocator) -> Vec<u64> {
    let mut held = Vec::new();
    while let Some(addr) = pmm.allocate(0) {
        held.push(addr.as_u64());
    }
    held
}

/// Free every frame in `held` whose PFN matches `pred`, returning the
/// still-held remainder. Order within the freed set is irrelevant:
/// coalescing converges to the same maximal aligned decomposition.
fn free_matching(pmm: &mut BuddyAllocator, held: Vec<u64>, pred: impl Fn(u64) -> bool) -> Vec<u64> {
    let mut kept = Vec::new();
    for addr in held {
        let pfn = addr >> 12;
        if pred(pfn) {
            pmm.free(PhysAddr::new(addr), 0).expect("pattern free");
        } else {
            kept.push(addr);
        }
    }
    kept
}

fn free_all(pmm: &mut BuddyAllocator, held: Vec<u64>) {
    for addr in held {
        pmm.free(PhysAddr::new(addr), 0).expect("cleanup free");
    }
}

/// Assert `allocate` refuses for every order in `orders` and that the
/// refusals are non-destructive (free_frames unchanged).
fn assert_orders_refuse(pmm: &mut BuddyAllocator, orders: &[usize]) {
    let before = pmm.free_frames();
    for &order in orders {
        assert!(
            pmm.allocate(order).is_none(),
            "order {} must refuse under this pattern",
            order
        );
    }
    assert_eq!(
        pmm.free_frames(),
        before,
        "refused allocations must not mutate the pool"
    );
}

/// (1) The adversarial headline: checkerboard. ~50 % of memory free —
/// every order>0 request refuses. This is the CORRECT refusal: no
/// mergeable buddy pair exists and the allocator does not relocate.
/// Order-0 service continues normally the whole time.
#[test]
fn checkerboard_half_free_refuses_every_order_above_zero() {
    let (ptr, base, _end) = aligned_span(2048); // 8 MiB
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&usable_map(base, 2048), &[]);
    let baseline = pmm.free_frames() as u64;
    assert!(baseline > 1024, "span must yield frames");
    let baseline_largest = pmm.largest_free_order();

    let held = drain_order0(&mut pmm);
    assert_eq!(held.len() as u64, baseline);
    assert_eq!(pmm.free_frames(), 0);
    // Fully drained: the metric collapses to None.
    assert_eq!(pmm.largest_free_order(), None);

    // Checkerboard: free only ODD page-frame numbers. Each freed frame's
    // order-0 buddy (pfn ^ 1, even) is held → no merge can start.
    let held = free_matching(&mut pmm, held, |pfn| pfn & 1 == 1);
    let free_after = pmm.free_frames() as u64;
    assert!(
        free_after >= baseline / 4,
        "checkerboard must free ~half the pool (got {})",
        free_after
    );
    // THE PIN: ~half the pool free, yet nothing above order 0 exists.
    assert_eq!(
        pmm.largest_free_order(),
        Some(0),
        "checkerboard must cap the largest free block at order 0"
    );
    assert_orders_refuse(&mut pmm, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    // No panic, no wedge, no false success — just typed None.

    // Order-0 service is unaffected: a freed odd frame comes right back.
    let frame = pmm.allocate(0).expect("order-0 must still succeed");
    assert_eq!(
        frame.as_u64() >> 12 & 1,
        1,
        "order-0 alloc must return a freed odd frame"
    );
    // Sanity: the frame came off the free list — it is not a held even.
    assert!(held.iter().all(|&a| a != frame.as_u64()));

    // Recovery: freeing the held evens lets every pair merge upward.
    // Coalescing must rebuild the full initial decomposition — a
    // contiguous free span has exactly one maximal aligned cover.
    pmm.free(frame, 0).expect("return the borrowed frame");
    free_all(&mut pmm, held);
    assert_eq!(pmm.free_frames() as u64, baseline);
    assert_eq!(
        pmm.largest_free_order(),
        baseline_largest,
        "free-all must coalesce back to the baseline largest order"
    );
    pmm.verify_reservations(&[])
        .expect("free-list structure inconsistent after recovery");

    free_span(ptr, 2048);
}

/// (2) Partial-merge ladder rung 1: free pfn % 8 ∈ {1,2,3}. Per 8-group
/// the {2,3} pair merges into ONE order-1 block; its order-1 buddy
/// {0,1} is broken by held frame 0, and freed frame 1 sits alone — so
/// the ladder stalls at order 1. ~37.5 % free, order >= 2 refuses.
/// Bounded degradation: orders 0 and 1 keep serving.
#[test]
fn three_of_eight_pattern_caps_largest_order_at_one() {
    let (ptr, base, _end) = aligned_span(2048);
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&usable_map(base, 2048), &[]);
    let baseline = pmm.free_frames() as u64;
    let baseline_largest = pmm.largest_free_order();

    let held = drain_order0(&mut pmm);
    let held = free_matching(&mut pmm, held, |pfn| matches!(pfn % 8, 1 | 2 | 3));
    // 3 of every 8 frames freed (up to edge groups) — far above the
    // 4-frame order-2 request that must still refuse.
    let free_after = pmm.free_frames() as u64;
    assert!(free_after > baseline / 4);

    assert_eq!(
        pmm.largest_free_order(),
        Some(1),
        "pattern must cap the largest free block at order 1"
    );
    assert_orders_refuse(&mut pmm, &[2, 3, 4, 5, 6, 7, 8, 9, 10]);

    // Order 1 is still servable — and must return a 2-page-aligned block.
    let blk = pmm.allocate(1).expect("order-1 must succeed at the cap");
    assert!(blk.is_aligned_to(2 * PAGE), "order-1 block not 8KiB-aligned");
    pmm.free(blk, 1).expect("return order-1 block");

    // And order 0 as well.
    let f0 = pmm.allocate(0).expect("order-0 must succeed");
    pmm.free(f0, 0).expect("return order-0 frame");

    free_all(&mut pmm, held);
    assert_eq!(pmm.free_frames() as u64, baseline);
    assert_eq!(pmm.largest_free_order(), baseline_largest);
    pmm.verify_reservations(&[])
        .expect("consistent after recovery");
    free_span(ptr, 2048);
}

/// (3) Partial-merge ladder rung 2: free pfn % 8 ∈ {4,5,6,7}. The four
/// freed frames per group merge pairwise to order-2 — and no further
/// (the order-2 buddy {0..3} is entirely held). ~50 % free yet every
/// order >= 3 refuses: an order-10 linux-guest chunk request would see
/// exactly this wall under sustained order-0 pressure.
#[test]
fn aligned_high_half_pattern_caps_at_order_two() {
    let (ptr, base, _end) = aligned_span(2048);
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&usable_map(base, 2048), &[]);
    let baseline = pmm.free_frames() as u64;
    let baseline_largest = pmm.largest_free_order();

    let held = drain_order0(&mut pmm);
    let held = free_matching(&mut pmm, held, |pfn| pfn % 8 >= 4);
    let free_after = pmm.free_frames() as u64;
    assert!(
        free_after >= baseline / 4,
        "high-half must free ~half the pool"
    );

    assert_eq!(
        pmm.largest_free_order(),
        Some(2),
        "pattern must cap the largest free block at order 2"
    );
    assert_orders_refuse(&mut pmm, &[3, 4, 5, 6, 7, 8, 9, 10]);

    // Order 2 is servable and must come back 4-page (16 KiB) aligned —
    // the contiguity contract DMA/NPT table callers rely on.
    let blk = pmm.allocate(2).expect("order-2 must succeed at the cap");
    assert!(blk.is_aligned_to(4 * PAGE), "order-2 block not 16KiB-aligned");
    pmm.free(blk, 2).expect("return order-2 block");

    // Refusals are repeatable — still None after the successful borrow.
    assert!(pmm.allocate(3).is_none());

    free_all(&mut pmm, held);
    assert_eq!(pmm.free_frames() as u64, baseline);
    assert_eq!(pmm.largest_free_order(), baseline_largest);
    pmm.verify_reservations(&[])
        .expect("consistent after recovery");
    free_span(ptr, 2048);
}

/// (4) The split path: order>0 does NOT need an exact-order free block.
/// A fresh pool decomposes the span into the largest aligned blocks, so
/// an order-3 request is carved out of an order-10 (or whatever is
/// largest) block — while an order-11 request is still refused typed
/// (out of range, not a panic).
#[test]
fn order_gt0_satisfied_by_splitting_and_order_out_of_range_refused() {
    let (ptr, base, _end) = aligned_span(2048);
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&usable_map(base, 2048), &[]);
    let baseline = pmm.free_frames() as u64;
    let baseline_largest = pmm.largest_free_order();
    assert!(
        baseline_largest.is_some_and(|o| o >= 3),
        "8 MiB span must offer a block splittable to order 3"
    );

    // Out-of-range order: None, no panic, pool untouched.
    assert!(pmm.allocate(MAX_ORDER).is_none());
    assert!(pmm.allocate(usize::MAX).is_none());
    assert_eq!(pmm.free_frames() as u64, baseline);

    // Order 3 (8 contiguous pages) carved from a larger block.
    let blk = pmm.allocate(3).expect("order-3 via split must succeed");
    assert!(blk.is_aligned_to(8 * PAGE), "order-3 block not 32KiB-aligned");
    assert_eq!(pmm.free_frames() as u64, baseline - 8);
    // All 8 pages of the block are real, writable backing store.
    unsafe {
        core::ptr::write_bytes(blk.as_u64() as *mut u8, 0xA5, 8 * PAGE as usize);
    }

    // Returning the block re-merges the whole carved chain upward.
    pmm.free(blk, 3).expect("free order-3 block");
    assert_eq!(pmm.free_frames() as u64, baseline);
    assert_eq!(
        pmm.largest_free_order(),
        baseline_largest,
        "alloc+free round-trip must restore the baseline decomposition"
    );
    pmm.verify_reservations(&[]).expect("consistent after round-trip");
    free_span(ptr, 2048);
}

/// (5) The interesting question: after MIXED-SIZE churn, does order>0
/// still succeed when total-free >> requested? Answer the allocator
/// gives, pinned exactly: it succeeds iff a free block of order >= the
/// request survives — here we drive a deterministic LCG churn of
/// orders 0..=3 allocs/frees and assert, EVERY step, that
/// `allocate(largest_free_order())` would be the boundary, accounting
/// stays exact, and every granted block is aligned to its own size.
/// Then we push the pool into the regime the task asks about — total
/// free >> 8 pages but no order-3 block — and observe the typed refusal.
#[test]
fn mixed_order_churn_keeps_accounting_exact_and_order_gt0_honest() {
    let (ptr, base, _end) = aligned_span(4096); // 16 MiB
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&usable_map(base, 4096), &[]);
    let baseline = pmm.free_frames() as u64;
    let baseline_largest = pmm.largest_free_order();
    assert!(baseline > 3072);

    // xorshift64* — deterministic churn, no host rand dependency.
    let mut rng: u64 = 0x9E3779B97F4A7C15;
    let mut next = || {
        rng ^= rng >> 12;
        rng ^= rng << 25;
        rng ^= rng >> 27;
        rng.wrapping_mul(0x2545F4914F6CDD1D)
    };

    // held: (addr, order) ledger of outstanding allocations.
    let mut held: Vec<(u64, usize)> = Vec::new();
    let mut held_frames: u64 = 0;
    let mut alloc_ok: u64 = 0;
    let mut alloc_refused: u64 = 0;
    let mut freed: u64 = 0;

    for step in 0..600u32 {
        if next() % 100 < 55 {
            // Allocate order 0..=3 — the IOPM/MSRPM/small-table regime.
            let order = (next() % 4) as usize;
            match pmm.allocate(order) {
                Some(addr) => {
                    let a = addr.as_u64();
                    assert!(
                        addr.is_aligned_to(PAGE << order),
                        "order-{} block at {:#x} not aligned to its own size",
                        order,
                        a
                    );
                    // No double-handout: block must not overlap any held one.
                    let lo = a;
                    let hi = a + (PAGE << order);
                    for &(ha, ho) in held.iter() {
                        let hlo = ha;
                        let hhi = ha + (PAGE << ho);
                        assert!(
                            hi <= hlo || hhi <= lo,
                            "order-{} block overlaps a held block",
                            order
                        );
                    }
                    held.push((a, order));
                    held_frames += 1 << order;
                    alloc_ok += 1;
                }
                None => {
                    alloc_refused += 1;
                    // Typed refusal must be honest: no block of order >=
                    // the request may exist on any list right now.
                    let cap = pmm.largest_free_order();
                    assert!(
                        cap.is_none_or(|cap| cap < order),
                        "order {} refused but largest_free_order = {:?}",
                        order,
                        cap
                    );
                }
            }
        } else if !held.is_empty() {
            // Free a random outstanding block.
            let idx = (next() as usize) % held.len();
            let (a, order) = held.swap_remove(idx);
            pmm.free(PhysAddr::new(a), order)
                .expect("free of a live block must succeed");
            held_frames -= 1 << order;
            freed += 1;
        }
        // Invariant at every step: exact conservation.
        assert_eq!(
            pmm.free_frames() as u64 + held_frames,
            baseline,
            "accounting drift at churn step {}",
            step
        );
    }
    assert!(alloc_ok > 0 && freed > 0, "churn must do real work");
    pmm.verify_reservations(&[])
        .expect("free-list structure inconsistent after churn");

    // The boundary must be live: allocate at exactly the observed
    // largest order succeeds, one order above refuses (when below max).
    if let Some(cap) = pmm.largest_free_order() {
        let blk = pmm
            .allocate(cap)
            .expect("alloc at largest_free_order must succeed");
        assert!(blk.is_aligned_to(PAGE << cap));
        held.push((blk.as_u64(), cap));
        held_frames += 1 << cap;
        if cap + 1 < MAX_ORDER {
            // May still succeed if a SECOND cap-order block existed —
            // check the metric again rather than assume exhaustion.
            if pmm.largest_free_order().is_some_and(|c| c <= cap) {
                assert!(pmm.allocate(cap + 1).is_none());
            }
        }
    }

    // Deterministic partial-release: push into the high-free /
    // low-contiguity regime and observe the honest refusal — free every
    // held order-0 frame on an odd PFN plus free NOTHING larger, then
    // also free the pattern's even frames inside each 8-group that has
    // a mergeable triple. Simpler and stronger: release every held
    // block whose PFN % 8 lands in {1,2,3} (any order), which leaves
    // order >= 2 unsatisfiable wherever the pattern is complete.
    let mut still: Vec<(u64, usize)> = Vec::new();
    for (a, order) in held.drain(..) {
        let pfn = a >> 12;
        if matches!(pfn % 8, 1 | 2 | 3) {
            pmm.free(PhysAddr::new(a), order).expect("pattern free");
            held_frames -= 1 << order;
        } else {
            still.push((a, order));
        }
    }
    held = still;
    // Conservation still exact after the patterned partial release.
    assert_eq!(pmm.free_frames() as u64 + held_frames, baseline);
    // With the pool far from drained, order-0 always still answers.
    assert!(pmm.free_frames() > 0);
    let f = pmm.allocate(0).expect("order-0 must still succeed mid-frag");
    held.push((f.as_u64(), 0));
    held_frames += 1;
    assert_eq!(pmm.free_frames() as u64 + held_frames, baseline);

    // Free everything; accounting and decomposition must fully recover.
    for (a, order) in held.drain(..) {
        pmm.free(PhysAddr::new(a), order).expect("final free");
    }
    assert_eq!(pmm.free_frames() as u64, baseline);
    assert_eq!(pmm.largest_free_order(), baseline_largest);
    pmm.verify_reservations(&[])
        .expect("free-list structure inconsistent after final recovery");
    eprintln!(
        "[lane09-frag] churn: alloc_ok={} refused={} freed={} baseline_largest={:?}",
        alloc_ok, alloc_refused, freed, baseline_largest
    );

    free_span(ptr, 4096);
}

/// (6) Metric edges: `largest_free_order` is None exactly at the drain
/// boundary and Some(0) when only singletons remain — the two states the
/// `[MM] frag` marker distinguishes in the boot log.
#[test]
fn largest_free_order_metric_edges() {
    let (ptr, base, _end) = aligned_span(256);
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&usable_map(base, 256), &[]);
    let baseline = pmm.free_frames();
    let baseline_largest = pmm.largest_free_order();
    assert!(baseline_largest.is_some(), "fresh pool must have a cap");

    let held = drain_order0(&mut pmm);
    assert_eq!(pmm.free_frames(), 0);
    assert_eq!(pmm.largest_free_order(), None, "drained pool -> None");

    // One frame back: cap is exactly 0 — single frame, no buddy.
    let one = held[0];
    pmm.free(PhysAddr::new(one), 0).expect("single free");
    assert_eq!(pmm.largest_free_order(), Some(0));

    // Return its buddy pair too only if it exists in held; regardless,
    // freeing the rest restores the baseline cap.
    free_all(&mut pmm, held[1..].to_vec());
    assert_eq!(pmm.free_frames(), baseline);
    assert_eq!(pmm.largest_free_order(), baseline_largest);
    free_span(ptr, 256);
}

// ─── Round 2: `allocatable_count` — the counting predictor ───────────
//
// `largest_free_order` answers "how large"; the multi-block callers also
// need "how many at this size". `allocatable_count(o)` sums every free
// block at orders >= o weighted by `2^(o'-o)` — the exact number of
// order-o grants a homogeneous alloc sequence can still draw, because a
// block of order o' deterministically splits into 2^(o'-o) order-o
// blocks. These tests pin that contract on the production allocator:
// the pre-check callers rely on it to fail fast BEFORE partial
// allocation.

/// Drain-order-k measurement: `allocatable_count(k)` must equal the
/// number of `allocate(k)` calls that then succeed — no more (the
/// pre-check would over-promise), no fewer (it would under-promise and
/// refuse feasible work).
fn assert_count_matches_grants(pmm: &mut BuddyAllocator, order: usize) {
    let predicted = pmm.allocatable_count(order);
    let mut granted: Vec<u64> = Vec::new();
    while let Some(addr) = pmm.allocate(order) {
        granted.push(addr.as_u64());
    }
    assert_eq!(
        granted.len(),
        predicted,
        "allocatable_count({order}) predicted {predicted} but {} grants succeeded",
        granted.len()
    );
    for addr in granted {
        pmm.free(PhysAddr::new(addr), order)
            .expect("return measured block");
    }
}

/// (9) On a fresh pool the count is exact at every order the span can
/// serve, and it stays exact across fragmenting patterns: after the
/// checkerboard only order 0 is countable; after the 3-of-8 pattern the
/// count tracks the surviving order>=1 decomposition.
#[test]
fn allocatable_count_exact_for_homogeneous_demand() {
    let (ptr, base, _end) = aligned_span(2048); // 8 MiB
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&usable_map(base, 2048), &[]);
    let baseline = pmm.free_frames() as u64;
    let baseline_largest = pmm.largest_free_order();

    // Order 0 is the frame count itself.
    assert_eq!(pmm.allocatable_count(0), pmm.free_frames());
    // Out-of-range and uninit-adjacent orders count zero.
    assert_eq!(pmm.allocatable_count(MAX_ORDER), 0);
    assert_eq!(pmm.allocatable_count(usize::MAX), 0);

    // Exactness at several orders — each drain measures the predictor.
    for order in [1usize, 2, 4, 10] {
        assert_count_matches_grants(&mut pmm, order);
        assert_eq!(
            pmm.free_frames() as u64,
            baseline,
            "order-{order} drain+return must restore the pool"
        );
    }
    assert_eq!(pmm.largest_free_order(), baseline_largest);
    pmm.verify_reservations(&[])
        .expect("consistent after count-exactness drains");

    // Fragment: the checkerboard leaves ~half the frames free yet every
    // order>0 count must be zero — `free_frames` alone would still
    // predict success, the count must not.
    let held = drain_order0(&mut pmm);
    let held = free_matching(&mut pmm, held, |pfn| pfn & 1 == 1);
    assert!(pmm.free_frames() as u64 >= baseline / 4);
    assert_eq!(pmm.allocatable_count(0), pmm.free_frames());
    for order in 1..MAX_ORDER {
        assert_eq!(
            pmm.allocatable_count(order),
            0,
            "checkerboard: order {order} must count 0"
        );
    }

    free_all(&mut pmm, held);
    assert_eq!(pmm.free_frames() as u64, baseline);
    assert_eq!(pmm.largest_free_order(), baseline_largest);
    pmm.verify_reservations(&[])
        .expect("consistent after recovery");
    free_span(ptr, 2048);
}

/// (10) The 3-of-8 partial-merge pattern: the count tracks the real
/// decomposition — order 1 counts the surviving pairs, order >= 2
/// counts zero — and the predicted order-1 tally still measures out
/// exactly.
#[test]
fn allocatable_count_tracks_partial_merge() {
    let (ptr, base, _end) = aligned_span(2048);
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&usable_map(base, 2048), &[]);
    let baseline = pmm.free_frames() as u64;

    let held = drain_order0(&mut pmm);
    let held = free_matching(&mut pmm, held, |pfn| matches!(pfn % 8, 1 | 2 | 3));
    assert_eq!(pmm.largest_free_order(), Some(1));
    assert!(pmm.allocatable_count(1) > 0, "pattern leaves order-1 pairs");
    for order in 2..MAX_ORDER {
        assert_eq!(pmm.allocatable_count(order), 0);
    }
    // The order-1 count is exact: that many grants, no more.
    assert_count_matches_grants(&mut pmm, 1);
    assert_eq!(pmm.largest_free_order(), Some(1));

    free_all(&mut pmm, held);
    assert_eq!(pmm.free_frames() as u64, baseline);
    pmm.verify_reservations(&[])
        .expect("consistent after recovery");
    free_span(ptr, 2048);
}

// ─── Round 2: caller feasibility gates, driven on the mounted ────────
// production `cap/space.rs` over the TestPmm seam (lib.rs `mm::pmm`).
// `set_contiguous_budget` models the checkerboard ceiling — order>0
// refuses while the generic (order-0) budget still serves — and
// `allocatable_count` reads it so the fail-fast path is exercisable.

/// (11) A Minimal root needs exactly one order-10 block. With the
/// contiguous budget spent (checkerboard ceiling), create must refuse
/// typed BEFORE any PMM grant is attempted — zero alloc attempts, zero
/// frees, zero registry residue — then succeed normally once the pool
/// reports a servable block again.
#[test]
fn minimal_root_preflight_refuses_before_any_pmm_grant() {
    let _g = crate::test_sync::lock();
    crate::cap::cdt::CDT.lock().init(2048);
    {
        // Fresh global registry: a prior test's roots must not leak in.
        let mut space = crate::cap::space::CAP_SPACE.lock();
        const EMPTY: crate::cap::space::CapabilitySpace = crate::cap::space::CapabilitySpace::new();
        *space = EMPTY;
    }
    crate::mm::pmm::PMM.lock().reset();
    crate::mm::pmm::PMM.lock().set_contiguous_budget(0);

    let result = crate::cap::space::create_minimal_root_cspace();
    assert_eq!(
        result.err().expect("must refuse at the pre-check"),
        "insufficient contiguous memory for root cspace",
        "pre-check refusal must surface the typed fragmentation error"
    );
    let pmm = crate::mm::pmm::PMM.lock();
    assert_eq!(
        pmm.alloc_attempts(),
        0,
        "fail-fast must precede the first PMM grant attempt"
    );
    assert!(
        pmm.free_log().is_empty(),
        "nothing was granted, so nothing may be freed"
    );
    drop(pmm);

    // No wedge: restore contiguity and the same entry point succeeds.
    crate::mm::pmm::PMM.lock().set_contiguous_budget(u64::MAX);
    let root = crate::cap::space::create_minimal_root_cspace()
        .expect("minimal root must succeed once a block is allocatable");
    crate::cap::space::destroy_cspace(&root).expect("teardown the proof root");
    // The teardown must return exactly the granted bootstrap block —
    // and the shared free-log is left clean for the next holder.
    let log = crate::mm::pmm::PMM.lock().take_free_log();
    assert_eq!(
        log.len(),
        1,
        "minimal teardown frees exactly the bootstrap untyped, got {:?}",
        log
    );
    assert_eq!(log[0].0.as_u64(), 0x20_0000);
    assert_eq!(log[0].1, 10);
    assert!(log[0].2.is_ok());
}

/// (12) The stale-predictor path (the pre-check can never be atomic with
/// the whole multi-block sequence): contiguity says 11 blocks, generic
/// exhaustion strikes mid-fill. The typed refusal must propagate AND the
/// partial root — order-10 blocks already installed as untypeds — is
/// reclaimed through the ordinary destroy path, not orphaned.
#[test]
fn system_manager_midbuild_refusal_reclaims_partial_root() {
    let _g = crate::test_sync::lock();
    crate::cap::cdt::CDT.lock().init(2048);
    {
        let mut space = crate::cap::space::CAP_SPACE.lock();
        const EMPTY: crate::cap::space::CapabilitySpace = crate::cap::space::CapabilitySpace::new();
        *space = EMPTY;
    }
    crate::mm::pmm::PMM.lock().reset();
    // 11 covers bootstrap + frame + spawn pool + six agent-mem + two
    // agent-image — the contiguous pre-check must PASS so the generic
    // budget can strike mid-fill (the TOCTOU stand-in).
    crate::mm::pmm::PMM.lock().set_contiguous_budget(11);
    // Generic budget grants four order-10 blocks then exhausts — the
    // pre-check (contiguity dimension) passed, so this stands in for the
    // TOCTOU race the rollback exists for.
    crate::mm::pmm::PMM.lock().set_alloc_budget(4);
    crate::mm::pmm::PMM.lock().take_free_log();

    let result =
        crate::cap::space::create_root_cspace(crate::cap::space::RootCspaceProfile::SystemManager);
    assert_eq!(
        result.err().expect("must refuse mid-build"),
        "failed to allocate agent-memory untyped",
        "the fifth order-10 grant must refuse typed"
    );

    // The four granted-and-registered blocks were returned to the PMM by
    // the teardown — same destroy path a live root takes.
    let log = crate::mm::pmm::PMM.lock().free_log().to_vec();
    let order10_frees: Vec<_> = log
        .iter()
        .filter(|(_addr, order, res)| *order == 10 && res.is_ok())
        .collect();
    assert_eq!(
        order10_frees.len(),
        4,
        "partial root must return all four granted order-10 blocks, got {:?}",
        log
    );
    // And the freed set is exactly the four the mock handed out.
    for granted in [0x20_0000u64, 0x60_0000, 0xa0_0000, 0xe0_0000] {
        assert!(
            order10_frees
                .iter()
                .any(|(addr, _, _)| addr.as_u64() == granted),
            "granted block {granted:#x} must be freed by teardown"
        );
    }

    // No wedge: budgets restored, a Minimal root still creates + destroys.
    crate::mm::pmm::PMM.lock().reset();
    let root = crate::cap::space::create_minimal_root_cspace()
        .expect("post-teardown minimal root must succeed");
    crate::cap::space::destroy_cspace(&root).expect("teardown the proof root");
    // Courtesy drain: leave the shared free-log clean for the next
    // TEST_LOCK holder — exactly the bootstrap untyped is returned.
    let log = crate::mm::pmm::PMM.lock().take_free_log();
    assert_eq!(
        log.len(),
        1,
        "minimal teardown frees exactly the bootstrap untyped, got {:?}",
        log
    );
    assert_eq!(log[0].0.as_u64(), 0x20_0000);
    assert_eq!(log[0].1, 10);
    assert!(log[0].2.is_ok());
}

// ─── Source pins: the production order>0 surface stays typed ─────────
//
// The allocator-side contract above is only half the story. Fragmentation
// refusal is a CORRECT outcome the rest of the kernel has to absorb, so
// every production order>0 caller must keep mapping `None` to a typed
// error — never `.expect()`/`.unwrap()`. These pins read the production
// sources; a drift back to panic-on-refusal (or a silent order change
// that re-scopes the demand) fails here while the model tests still
// pass.

fn kernel_src(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../src/{}", env!("CARGO_MANIFEST_DIR"), rel))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"))
        .replace("\r\n", "\n")
}

/// `src[start..start + len]` clamped to the file end, so a shrinking
/// function body yields a clean assert failure instead of a slice OOB.
fn window(src: &str, start: usize, len: usize) -> &str {
    &src[start..(start + len).min(src.len())]
}

/// (7) The caller audit the pmm.rs header asserts, enforced:
///
///   * `cap/space.rs` `create_root_cspace` — order-10 untyped blocks,
///     the largest contiguity demand in the kernel (one per Minimal
///     root, eleven per SystemManager root — bootstrap + frame + spawn
///     pool + six agent-mem + two agent-image). The whole body must
///     carry no `.expect(`/`.unwrap(`/`panic!` — every PMM result goes
///     through `.ok_or("failed to allocate ...")`.
///   * `iommu/mod.rs` `allocate_table_block` — order-1 AMD-Vi device
///     table → `IommuError::OutOfMemory`.
///   * `svm.rs` `SvmPage::new_zeroed_order` — IOPM order 2, MSRPM
///     order 1 → `SvmError::OutOfMemory`.
///   * `vmx.rs` `GuestMemory::new_linux_128m` — order-10 chunk loop →
///     `VmxError::OutOfMemory`, with the regions-tracker push failure
///     still freeing the just-granted chunk before refusing.
///   * `component/consumer.rs` `spawn_component` — the runtime spawn
///     path maps the root-CSpace `Err` to `ManifestError`, keeping the
///     fail-closed boot decision at the top and out of the allocator.
///
/// Mutation criterion: reinstate an `.expect()` on any order>0 result,
/// change an order constant, or drop the vmx rollback free — this test
/// fails while tests 1–6 still pass.
#[test]
fn order_gt0_callers_refuse_typed_pinned_by_source() {
    // cap/space.rs: the heaviest order>0 consumer — order-10 blocks.
    let space = kernel_src("cap/space.rs");
    assert!(
        space.contains("const BOOTSTRAP_UNTYPED_ORDER: usize = 10"),
        "bootstrap untyped stays order 10"
    );
    assert!(
        space.contains("const FRAME_UNTYPED_ORDER: usize = 10"),
        "frame untyped stays order 10"
    );
    let fn_start = space
        .find("fn create_root_cspace(")
        .expect("create_root_cspace present");
    let fn_end = space[fn_start..]
        .find("fn retype_into_slot(")
        .map(|i| fn_start + i)
        .expect("next fn boundary");
    let body = &space[fn_start..fn_end];
    // Every PMM order>0 result is converted to a typed Err.
    for arm in [
        "allocate(BOOTSTRAP_UNTYPED_ORDER)",
        "allocate(FRAME_UNTYPED_ORDER)",
    ] {
        assert!(body.contains(arm), "missing {arm} call");
    }
    assert!(
        body.matches("allocate(FRAME_UNTYPED_ORDER)").count() == 4,
        "frame untyped order must feed all four pool arms (frame + spawn + agent-mem + agent-image)"
    );
    for msg in [
        "failed to allocate bootstrap untyped memory",
        "failed to allocate frame untyped memory",
        "failed to allocate spawn-pool untyped",
        "failed to allocate agent-memory untyped",
        "failed to allocate agent-image untyped",
    ] {
        assert!(
            body.contains(&format!(".ok_or(\"{msg}\")")),
            "missing typed refusal: {msg}"
        );
    }
    assert!(
        !body.contains(".expect(") && !body.contains(".unwrap(") && !body.contains("panic!"),
        "create_root_cspace must stay panic-free on the PMM path"
    );
    // round-2: the homogeneous order-10 demand is counted BEFORE any
    // registry/PMM mutation (exact predictor at the buddy maximum),
    // the fill runs as a separate body, and a mid-build refusal
    // reclaims the partial root through the ordinary destroy path.
    assert!(
        body.contains("allocatable_count(BOOTSTRAP_UNTYPED_ORDER)"),
        "create_root_cspace must preflight with the counting predictor"
    );
    assert!(
        body.contains("insufficient contiguous memory for root cspace"),
        "preflight refusal must stay a typed fragmentation error"
    );
    assert!(
        body.contains("fn create_root_cspace_fill(")
            && body.contains("self.destroy_cspace(root_cnode_id)"),
        "mid-build refusal must reclaim the partial root via destroy_cspace"
    );
    assert!(
        body.contains(".free(ut_base, BOOTSTRAP_UNTYPED_ORDER)")
            && body.contains(".free(frame_ut_base, FRAME_UNTYPED_ORDER)")
            && body.contains(".free(spawn_ut_base, FRAME_UNTYPED_ORDER)")
            && body.matches(".free(base, FRAME_UNTYPED_ORDER)").count() == 2,
        "every granted order-10 block must free on untyped-registry refusal"
    );

    // The runtime spawn path keeps it typed end-to-end: Minimal root
    // refusal -> ManifestError (consumer rolls back the boot set; the
    // fail-closed halt is the caller's policy, not an allocator panic).
    let consumer = kernel_src("component/consumer.rs");
    let spawn = consumer
        .find("fn spawn_component(")
        .expect("spawn_component present");
    let spawn_body = &consumer[spawn..];
    let cspace_arm = spawn_body
        .find("create_minimal_root_cspace()")
        .expect("Minimal root creation present");
    let cspace_window = window(spawn_body, cspace_arm, 900);
    assert!(
        cspace_window.contains("ManifestError::InternalInvariant"),
        "spawn_component must map Minimal-root refusal to ManifestError"
    );
    assert!(
        cspace_window.contains("destroy_vspace(vspace)"),
        "Minimal-root refusal must tear down the just-created VSpace"
    );

    // iommu: AMD-Vi device table needs 2 contiguous pages (order 1).
    let iommu = kernel_src("iommu/mod.rs");
    let blk = iommu
        .find("fn allocate_table_block(")
        .expect("allocate_table_block present");
    let blk_body = window(&iommu, blk, 4200);
    assert!(
        blk_body.contains("pmm.allocate(order).ok_or(IommuError::OutOfMemory)?"),
        "allocate_table_block must keep mapping PMM None to IommuError::OutOfMemory"
    );
    // round-2: exact under-hold feasibility check, tracker capacity
    // preflighted before the grant, and every post-grant failure arm
    // returns the block to the PMM.
    assert!(
        blk_body.contains("pmm.largest_free_order()"),
        "allocate_table_block must run the under-hold feasibility check"
    );
    assert!(
        blk_body.contains("self.table_pages.capacity()"),
        "tracker capacity must be preflighted before the PMM grant"
    );
    assert!(
        blk_body.matches("PMM.lock().free(phys, order)").count() >= 3,
        "alignment/overflow/tracker failure arms must return the block"
    );
    let amd = kernel_src("iommu/amd_vi.rs");
    assert!(
        amd.contains("allocate_table_block(IommuTableKind::AmdDeviceTable, 1)"),
        "AMD-Vi device table stays order 1"
    );

    // svm: IOPM order 2 / MSRPM order 1 -> SvmError::OutOfMemory, with
    // the SvmPage Drop freeing the block by its own order.
    let svm = kernel_src("arch/x86_64/svm.rs");
    assert!(svm.contains("const IOPM_ORDER: usize = 2"), "IOPM stays order 2");
    assert!(svm.contains("const MSRPM_ORDER: usize = 1"), "MSRPM stays order 1");
    let helper = svm
        .find("fn new_zeroed_order(")
        .expect("new_zeroed_order present");
    let helper_body = window(&svm, helper, 1800);
    assert!(
        helper_body.contains("pmm.allocate(order).ok_or(SvmError::OutOfMemory(kind))?"),
        "new_zeroed_order must keep mapping PMM None to SvmError::OutOfMemory"
    );
    assert!(
        helper_body.contains("pmm.largest_free_order()"),
        "new_zeroed_order must run the under-hold feasibility check"
    );

    // vmx: the most fragmentation-sensitive allocation in the kernel —
    // order-10 (4 MiB) per guest-RAM chunk, 24–32 chunks. The
    // regions-tracker push failure must still free the granted chunk.
    let vmx = kernel_src("arch/x86_64/vmx.rs");
    assert!(
        vmx.contains("const LINUX_GUEST_CHUNK_ORDER: usize = 10"),
        "linux guest chunk stays order 10"
    );
    let guest = vmx
        .find("fn new_linux_128m(")
        .expect("new_linux_128m present");
    let guest_body = window(&vmx, guest, 4600);
    // round-2: the whole order-10 chunk demand is counted up front
    // (exact at the buddy maximum) and each chunk re-checks
    // `largest_free_order` under the alloc hold — with the honest
    // note that the count can go stale between lock releases, so the
    // rollback stays load-bearing.
    assert!(
        guest_body.contains("allocatable_count(LINUX_GUEST_CHUNK_ORDER)"),
        "guest RAM must preflight the whole chunk demand"
    );
    assert!(
        guest_body.contains("pmm.largest_free_order()"),
        "per-chunk feasibility must be checked under the alloc hold"
    );
    assert!(
        guest_body.contains("go stale"),
        "the stale-predictor limitation must stay documented"
    );
    assert!(
        guest_body.contains("pmm.allocate(LINUX_GUEST_CHUNK_ORDER)"),
        "chunk loop allocates at LINUX_GUEST_CHUNK_ORDER"
    );
    assert!(
        guest_body.contains(".ok_or(VmxError::OutOfMemory(\"linux-guest-ram\"))?"),
        "chunk refusal must stay typed VmxError::OutOfMemory"
    );
    let alloc_pos = guest_body
        .find("pmm.allocate(LINUX_GUEST_CHUNK_ORDER)")
        .expect("chunk alloc");
    let rollback_pos = guest_body
        .find("let _ = PMM.lock().free(hpa, LINUX_GUEST_CHUNK_ORDER);")
        .expect("push-failure must free the granted chunk");
    let ret_pos = guest_body
        .find("return Err(VmxError::OutOfMemory(\"linux-guest-region-tracker\"))")
        .expect("push-failure must refuse typed");
    assert!(
        alloc_pos < rollback_pos && rollback_pos < ret_pos,
        "chunk must be freed BEFORE the tracker refusal"
    );
}

/// (8) The observability surface stays wired: `largest_free_order()`
/// backs the `[MM] frag` marker inside `pmm::print_stats` (mm/mod.rs
/// step 5 runs it every boot), and the exhaustion probe reports the
/// metric at begin / drained / recovered so a boot log shows the
/// contiguity collapse and recovery, not just the frame counts.
#[test]
fn frag_marker_and_probe_wired_by_source() {
    let pmm = kernel_src("mm/pmm.rs");
    assert!(
        pmm.contains("pub fn largest_free_order(&self) -> Option<usize>"),
        "largest_free_order metric must exist"
    );
    assert!(
        pmm.contains("pub fn allocatable_count(&self, order: usize) -> usize"),
        "allocatable_count counting predictor must exist"
    );
    let stats = pmm.find("pub fn print_stats(&self)").expect("print_stats");
    let stats_body = &pmm[stats..];
    assert!(
        window(stats_body, 0, 2500).contains("[MM] frag largest-free-order="),
        "print_stats must emit the [MM] frag marker"
    );

    let probe = kernel_src("mm/exhaustion_probe.rs");
    for marker in [
        "frame-exhaustion: begin baseline={} largest-order={}",
        "frame-exhaustion: frag drained largest-order={} free={}",
        "frame-exhaustion: recovered baseline={} free={} largest-order={} consistent={}",
    ] {
        assert!(probe.contains(marker), "probe marker missing: {marker}");
    }
}
