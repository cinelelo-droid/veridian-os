//! LANE-09 — PMM frame-exhaustion boundary host tests.
//!
//! Companion to the live QEMU probe `lane09-frame-exhaustion-probe`
//! (kernel/src/mm/exhaustion_probe.rs; gate -Markers
//! lane09-frame-exhaust). These tests drive the PRODUCTION buddy
//! allocator (`mm_s7a::pmm`, mounted verbatim via #[path], identity
//! mode over host buffers) through the same exhaustion boundary the
//! live probe hits under QEMU:
//!
//!   (a) clean refusal  — `allocate` returns `None` at the boundary;
//!        a SECOND alloc while still drained must refuse again
//!        (bounded refusal, no wedge state).
//!   (b) bookkeeping    — `free_frames` accounting and the free-list
//!        structure stay consistent while fully drained
//!        (`verify_reservations` walks every list); a free followed by
//!        an alloc must succeed (no leaked accounting).
//!   (c) recovery       — bounded free + realloc returns to the
//!        boundary; free-all restores the baseline frame count and a
//!        second full drain reaches the same ceiling.
//!
//! The live probe drains ORDER-0 (the `FrameAllocator::allocate_frame`
//! path) — the `lifo_free_scaling_diagnostic` below measured the LIFO
//! free-all at ~0.2 ms for 8192 frames because reverse-of-allocation
//! frees coalesce cleanly, so a ~25k-frame drain is far inside the QEMU
//! timeout. `descending_order_drain_exhausts_and_recovers` additionally
//! covers the multi-order ladder (allocate orders 10..=0 to refusal) —
//! the shape a probe would fall back to if a future profile made the
//! order-0 free-all too slow under TCG.

use crate::mm_s7a::pmm::{BuddyAllocator, PmmError};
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

/// Drain every frame via the real `allocate(0)` path; returns the chain
/// head (each drained frame's first 8 bytes hold the previous frame's
/// address — the same ledger-in-the-frames trick the live probe uses)
/// and the drained count.
fn drain_order0_chain(pmm: &mut BuddyAllocator) -> (u64, u64) {
    let mut head = 0u64;
    let mut count = 0u64;
    loop {
        match pmm.allocate(0) {
            Some(addr) => {
                let a = addr.as_u64();
                unsafe {
                    *(a as *mut u64) = head;
                }
                head = a;
                count += 1;
            }
            None => break,
        }
    }
    (head, count)
}

/// Free a chain written by `drain_order0_chain`; returns frames freed.
fn free_order0_chain(pmm: &mut BuddyAllocator, mut head: u64) -> u64 {
    let mut freed = 0u64;
    while head != 0 {
        let next = unsafe { *(head as *const u64) };
        pmm.free(
            crate::mm_s7a::address::PhysAddr::new(head),
            0,
        )
        .expect("free of live drained frame must succeed");
        head = next;
        freed += 1;
    }
    freed
}

/// (a)+(b): order-0 drain must end in a clean `None`, leave the
/// allocator's own accounting at exactly zero free frames, keep the
/// free-list structure self-consistent (`verify_reservations` with an
/// empty reserved set = pure list/accounting check), and a still-drained
/// second alloc must refuse again — the bounded-refusal contract.
#[test]
fn order0_exhaustion_boundary_clean_and_repeated_refusal() {
    let (ptr, base, _end) = aligned_span(512); // 2 MiB
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&usable_map(base, 512), &[]);
    // Baseline is observed, not assumed: host ASLR can place the span
    // below the PMM's skip-first-1MiB clip and trim the yield.
    let baseline = pmm.free_frames() as u64;
    assert!(baseline > 256, "span must yield frames");

    let (head, drained) = drain_order0_chain(&mut pmm);
    assert_eq!(drained, baseline, "must drain every baseline frame");
    assert_eq!(pmm.free_frames(), 0, "residual frames after drain");
    // Structure stays self-consistent at the boundary.
    pmm.verify_reservations(&[])
        .expect("free-list structure inconsistent at exhaustion");
    // Bounded refusal: still-drained retry returns None again.
    assert!(
        pmm.allocate(0).is_none(),
        "second alloc while drained must refuse"
    );

    let freed = free_order0_chain(&mut pmm, head);
    assert_eq!(freed, drained);
    assert_eq!(pmm.free_frames() as u64, baseline, "free-all must restore");
    pmm.verify_reservations(&[])
        .expect("free-list structure inconsistent after recovery");

    free_span(ptr, 512);
}

/// (b): after a single frame is freed at the boundary, the very next
/// alloc MUST succeed — no leaked accounting, no wedge.
#[test]
fn alloc_after_free_at_boundary_succeeds() {
    let (ptr, base, _end) = aligned_span(256);
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&usable_map(base, 256), &[]);
    // Host ASLR may park the span below the PMM's skip-first-1MiB clip,
    // so the exact yield varies — compare against the observed baseline,
    // never a hardcoded page count.
    let baseline = pmm.free_frames() as u64;
    assert!(baseline > 0, "span must yield frames");

    let (head, drained) = drain_order0_chain(&mut pmm);
    assert_eq!(drained, baseline);
    assert_eq!(pmm.free_frames(), 0);

    // Free exactly one frame: the head of the chain.
    let next = unsafe { *(head as *const u64) };
    pmm.free(crate::mm_s7a::address::PhysAddr::new(head), 0)
        .expect("boundary free");
    assert_eq!(pmm.free_frames(), 1, "one free must register");

    // The freed frame is immediately re-allocatable.
    let re = pmm.allocate(0).expect("alloc after free must succeed");
    assert_eq!(re.as_u64(), head, "buddy allocator returns the freed frame");
    assert_eq!(pmm.free_frames(), 0);
    // Refusal boundary holds again.
    assert!(pmm.allocate(0).is_none());

    // Re-thread the reallocated frame as chain head and free the lot.
    unsafe {
        *(re.as_u64() as *mut u64) = next;
    }
    let freed = free_order0_chain(&mut pmm, re.as_u64());
    assert_eq!(freed, drained);
    assert_eq!(pmm.free_frames() as u64, baseline);
    free_span(ptr, 256);
}

/// (c): bounded free + realloc inside the exhaustion window, then
/// free-all and a SECOND full drain must reach the identical ceiling —
/// recovery is complete, not partial.
#[test]
fn bounded_subset_recovery_and_second_drain_same_ceiling() {
    const SUBSET: u64 = 8;
    let (ptr, base, _end) = aligned_span(1024); // 4 MiB
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&usable_map(base, 1024), &[]);
    let baseline = pmm.free_frames() as u64;

    let (mut head, drained) = drain_order0_chain(&mut pmm);
    assert_eq!(drained, baseline);
    assert!(drained > SUBSET);

    // Free a bounded subset off the chain head.
    for _ in 0..SUBSET {
        let next = unsafe { *(head as *const u64) };
        pmm.free(crate::mm_s7a::address::PhysAddr::new(head), 0)
            .expect("subset free");
        head = next;
    }
    assert_eq!(pmm.free_frames() as u64, SUBSET);

    // Re-alloc the subset: every one must succeed (recovery window).
    for _ in 0..SUBSET {
        let addr = pmm.allocate(0).expect("subset realloc must succeed");
        unsafe {
            *(addr.as_u64() as *mut u64) = head;
        }
        head = addr.as_u64();
    }
    assert_eq!(pmm.free_frames(), 0, "realloc must re-hit the boundary");
    assert!(pmm.allocate(0).is_none());

    // Free all, second drain reaches the same ceiling.
    assert_eq!(free_order0_chain(&mut pmm, head), drained);
    assert_eq!(pmm.free_frames() as u64, baseline);
    let (head2, drained2) = drain_order0_chain(&mut pmm);
    assert_eq!(drained2, drained, "second drain ceiling differs");
    assert_eq!(free_order0_chain(&mut pmm, head2), drained2);
    assert_eq!(pmm.free_frames() as u64, baseline);
    pmm.verify_reservations(&[])
        .expect("free-list structure inconsistent after second cycle");

    free_span(ptr, 1024);
}

/// Mirror of the live probe's drain ladder: allocate orders 10..=0, each
/// level until refusal. Because `allocate` never satisfies a request from
/// a smaller block, descending orders empty each order's own free list —
/// total exhaustion is still reached (free_frames == 0), the per-order
/// counts are observable, and the free side stays bounded.
///
/// Asserts per-order conservation, chain-walk integrity, refusal at
/// every level once drained, and full accounting recovery on free-all.
#[test]
fn descending_order_drain_exhausts_and_recovers() {
    let (ptr, base, _end) = aligned_span(4096); // 16 MiB
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&usable_map(base, 4096), &[]);
    let baseline = pmm.free_frames() as u64;
    assert!(baseline > 3072, "span must yield frames");

    // Drain ladder: head-of-chain node is [next: u64][order: u64].
    let mut head = 0u64;
    let mut counts = [0u64; MAX_ORDER];
    let mut total_frames = 0u64;
    for order in (0..MAX_ORDER).rev() {
        while let Some(addr) = pmm.allocate(order) {
            let a = addr.as_u64();
            unsafe {
                let node = a as *mut u64;
                *node = head;
                *node.add(1) = order as u64;
            }
            head = a;
            counts[order] += 1;
            total_frames += 1u64 << order;
        }
        // Refusal at this level must be clean and repeatable.
        assert!(
            pmm.allocate(order).is_none(),
            "repeated refusal at order {} must stay clean",
            order
        );
    }
    assert_eq!(total_frames, baseline, "ladder must drain every frame");
    assert_eq!(pmm.free_frames(), 0);
    // A 16 MiB page-aligned span at arbitrary base alignment holds at
    // least one naturally-aligned 4 MiB block (ASLR-dependent).
    assert!(counts[10] >= 1, "16 MiB should yield >= 1 order-10 block");
    pmm.verify_reservations(&[])
        .expect("free-list structure inconsistent at exhaustion");

    // Bounded subset: free the 4 newest chain nodes, re-alloc each at
    // its recorded order — net accounting must return to zero.
    const SUBSET: usize = 4;
    let mut subset = [(0u64, 0usize); SUBSET];
    for s in subset.iter_mut() {
        let node = head as *mut u64;
        unsafe {
            *s = (head, *node.add(1) as usize);
        }
        let next = unsafe { *node };
        head = next;
    }
    let mut subset_frames = 0u64;
    for (addr, order) in subset {
        subset_frames += 1u64 << order;
        pmm.free(crate::mm_s7a::address::PhysAddr::new(addr), order)
            .expect("subset free");
    }
    assert_eq!(pmm.free_frames() as u64, subset_frames);
    for (_, order) in subset {
        let addr = pmm.allocate(order).expect("subset realloc must succeed");
        unsafe {
            let node = addr.as_u64() as *mut u64;
            *node = head;
            *node.add(1) = order as u64;
        }
        head = addr.as_u64();
    }
    assert_eq!(pmm.free_frames(), 0, "subset realloc must re-hit boundary");

    // Free all at recorded orders; accounting must restore exactly.
    let mut freed_frames = 0u64;
    while head != 0 {
        let node = head as *mut u64;
        let (next, order) = unsafe { (*node, *node.add(1) as usize) };
        pmm.free(crate::mm_s7a::address::PhysAddr::new(head), order)
            .expect("ladder free");
        freed_frames += 1u64 << order;
        head = next;
    }
    assert_eq!(freed_frames, total_frames);
    assert_eq!(pmm.free_frames() as u64, baseline, "free-all must restore");
    pmm.verify_reservations(&[])
        .expect("free-list structure inconsistent after recovery");

    free_span(ptr, 4096);
}

/// Invalid frees must stay refused at/after the boundary — the typed
/// `PmmError` contract is part of the OOM-hygiene surface.
#[test]
fn invalid_free_refused_regardless_of_pressure() {
    let (ptr, base, _end) = aligned_span(64);
    let mut pmm = BuddyAllocator::new();
    // Uninitialised allocator: free refuses typed.
    assert_eq!(
        pmm.free(crate::mm_s7a::address::PhysAddr::new(base), 0),
        Err(PmmError::NotInitialised)
    );
    pmm.init_with_reservations(&usable_map(base, 64), &[]);
    // Order out of range: typed refusal, drained or not.
    assert_eq!(
        pmm.free(crate::mm_s7a::address::PhysAddr::new(base), MAX_ORDER),
        Err(PmmError::OrderOutOfRange)
    );
    let (head, drained) = drain_order0_chain(&mut pmm);
    assert!(drained > 0, "span must yield frames");
    assert_eq!(
        pmm.free(crate::mm_s7a::address::PhysAddr::new(base), MAX_ORDER),
        Err(PmmError::OrderOutOfRange),
        "typed refusal must hold at the exhaustion boundary"
    );
    assert_eq!(free_order0_chain(&mut pmm, head), drained);
    free_span(ptr, 64);
}

/// Scaling diagnostic for the free-all strategy choice. Drains order-0
/// and frees the whole chain LIFO at two span sizes; prints elapsed so
/// the O(n²)-vs-O(n) behaviour of `remove_free`'s buddy walk is
/// measurable (`cargo test ... -- --nocapture`). Assertions cover only
/// correctness — this is evidence for the live-probe drain-shape note
/// in kernel/src/mm/exhaustion_probe.rs, not a timing gate.
#[test]
fn lifo_free_scaling_diagnostic() {
    for pages in [2048u64, 8192] {
        let (ptr, base, _end) = aligned_span(pages);
        let mut pmm = BuddyAllocator::new();
        pmm.init_with_reservations(&usable_map(base, pages), &[]);
        let baseline = pmm.free_frames();

        let t0 = std::time::Instant::now();
        let (head, drained) = drain_order0_chain(&mut pmm);
        let drain_ms = t0.elapsed().as_secs_f64() * 1e3;
        let t1 = std::time::Instant::now();
        let freed = free_order0_chain(&mut pmm, head);
        let free_ms = t1.elapsed().as_secs_f64() * 1e3;

        eprintln!(
            "[lane09-bench] pages={} drained={} drain_ms={:.1} free_all_ms={:.1}",
            pages, drained, drain_ms, free_ms
        );
        assert_eq!(drained, baseline as u64);
        assert_eq!(freed, drained);
        assert_eq!(pmm.free_frames(), baseline);
        free_span(ptr, pages);
    }
}
