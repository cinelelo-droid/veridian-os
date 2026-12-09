//! S7a-4 — PMM reservation + double-allocation host synthetic test.
//!
//! Includes the PRODUCTION kernel PMM (kernel/src/mm/pmm.rs) by #[path] (with
//! its real address/frame modules) and reproduces the observed failure shape
//! from kernel/logs/phase2/s7/S7-BLOCKER.md: a Usable region that OVERLAPS a
//! live allocation (boot stack) plus explicit bootloader reserved ranges
//! (boot PT frame, BootInfo frame). Asserts, by construction:
//!   (a) no free frame ever intersects a reserved/non-Usable range,
//!   (b) exhaustive allocation hands out zero duplicate frames,
//!   (c) conservation: allocated + remaining == free_frames after init.
//! The identity mapping mode (direct-map not "ready" on host) makes the
//! intrusive free-list metadata operate directly on the host buffer.

use crate::mm_s7a::pmm::{BuddyAllocator, PMM};
use veridian_shared::boot_info::{MemoryMap, MemoryRegion, MemoryRegionKind};

const PAGE: u64 = 4096;

/// Page-aligned host "physical" span (2 MiB — one max-order block).
fn aligned_span(pages: u64) -> (*mut u8, u64, u64) {
    unsafe {
        let layout = std::alloc::Layout::from_size_align((pages * PAGE) as usize, PAGE as usize)
            .unwrap();
        let ptr = std::alloc::alloc(layout);
        assert!(!ptr.is_null());
        let base = ptr as u64;
        (ptr, base, base + pages * PAGE)
    }
}

fn region(start: u64, size: u64, kind: MemoryRegionKind) -> MemoryRegion {
    MemoryRegion { start, size, kind }
}

#[test]
fn pmm_reservations_and_no_double_allocation() {
    let (ptr, base, end) = aligned_span(512); // 2 MiB
    let total_span = (base, end);

    // Failure shape from the field: Usable region overlapping the live boot
    // stack; PLUS a second Usable region; PLUS a non-Usable enclave (the
    // memory-map label that must win by subtraction).
    let stack_base = base + 64 * PAGE; // "boot stack" inside the Usable span
    let stack_top = stack_base + 32 * PAGE;
    let pt_frame = base + 200 * PAGE; // "boot page table" frame
    let enclave_base = base + 300 * PAGE; // non-Usable labeled enclave
    let enclave_end = enclave_base + 16 * PAGE;

    let mut map = MemoryMap::empty();
    map.add_region(region(base, 512 * PAGE, MemoryRegionKind::Usable));
    map.add_region(region(
        enclave_base,
        16 * PAGE,
        MemoryRegionKind::Reserved,
    ));

    let reserved: [(u64, u64); 2] = [(stack_base, stack_top), (pt_frame, pt_frame + PAGE)];

    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &reserved);

    // (a) structural self-test: no free frame intersects any reserved range
    // (kernel runs this at boot too, via mm::init).
    pmm.verify_reservations(&reserved).expect("reservation self-test");

    // (b)+(c): exhaustive order-0 allocation — no duplicates, no reserved
    // hits, conservation.
    let mut seen = std::collections::HashSet::new();
    let mut allocated: u64 = 0;
    let free_after_init = pmm.free_frames() as u64;
    loop {
        let Some(addr) = pmm.allocate_with_color(0, None) else { break };
        let a = addr.as_u64();
        assert!(a >= base && a < end, "allocation outside span");
        assert!(seen.insert(a), "DOUBLE ALLOCATION of frame {:#x}", a);
        for (rs, re) in reserved.iter() {
            assert!(
                !(a < *re && a + PAGE > *rs),
                "allocated RESERVED frame {:#x} in [{:#x},{:#x})",
                a,
                rs,
                re
            );
        }
        assert!(
            !(a < enclave_end && a + PAGE > enclave_base),
            "allocated non-Usable enclave frame {:#x}",
            a
        );
        allocated += 1;
    }
    assert!(allocated > 0, "nothing allocated");
    assert_eq!(
        allocated + pmm.free_frames() as u64,
        free_after_init,
        "conservation violated"
    );
    // The reserved stack (32 frames), PT frame (1), and non-Usable enclave
    // (16 frames) must all be absent from the pool.
    assert_eq!(
        free_after_init,
        512 - 32 - 1 - 16,
        "reserved frames leaked into the pool"
    );

    // Global PMM static path smoke (identity mode; single-threaded harness).
    {
        let mut g = PMM.lock();
        g.init_with_reservations(&map, &reserved);
        assert!(g.verify_reservations(&reserved).is_ok());
    }

    unsafe { std::alloc::dealloc(ptr, std::alloc::Layout::from_size_align(512 * PAGE as usize, PAGE as usize).unwrap()) };
    let _ = total_span;
}

// ---- C-7: reserved-ranges fail-closed tests ----

#[test]
fn c7_fully_reserved_region_yields_no_frames() {
    let (ptr, base, end) = aligned_span(64);
    let _ = end;
    let mut map = MemoryMap::empty();
    map.add_region(region(base, 64 * PAGE, MemoryRegionKind::Usable));
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &[(base, base + 64 * PAGE)]);
    assert_eq!(pmm.free_frames(), 0, "fully reserved region must yield nothing");
    assert!(pmm.allocate_with_color(0, None).is_none());
    unsafe {
        std::alloc::dealloc(
            ptr,
            std::alloc::Layout::from_size_align(64 * PAGE as usize, PAGE as usize).unwrap(),
        )
    };
}

#[test]
fn c7_multiple_adjacent_and_overlapping_reservations_all_excluded() {
    let (ptr, base, _end) = aligned_span(256);
    let mut map = MemoryMap::empty();
    map.add_region(region(base, 256 * PAGE, MemoryRegionKind::Usable));
    // adjacent pair + overlapping pair + zero-width no-op + inverted no-op
    let reserved: [(u64, u64); 5] = [
        (base + 16 * PAGE, base + 32 * PAGE), // A
        (base + 32 * PAGE, base + 48 * PAGE), // adjacent to A
        (base + 100 * PAGE, base + 116 * PAGE), // B
        (base + 110 * PAGE, base + 126 * PAGE), // overlaps B
        (base + 200 * PAGE, base + 200 * PAGE), // zero-width: ignored
    ];
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &reserved);
    pmm.verify_reservations(&reserved).expect("self-test");
    let mut seen = std::collections::HashSet::new();
    let mut allocated: u64 = 0;
    let free0 = pmm.free_frames() as u64;
    while let Some(addr) = pmm.allocate_with_color(0, None) {
        let a = addr.as_u64();
        assert!(seen.insert(a), "duplicate frame");
        for (rs, re) in reserved.iter() {
            assert!(!(a < *re && a + PAGE > *rs), "reserved frame allocated");
        }
        allocated += 1;
    }
    // 48 pages (A+adjacent) + 26 pages (B union overlap) excluded
    assert_eq!(free0, 256 - 32 - 26, "union of reservations must be excluded");
    assert_eq!(allocated, free0, "conservation");
    unsafe {
        std::alloc::dealloc(
            ptr,
            std::alloc::Layout::from_size_align(256 * PAGE as usize, PAGE as usize).unwrap(),
        )
    };
}

#[test]
fn c7_unaligned_reservation_clamps_to_whole_pages() {
    let (ptr, base, _end) = aligned_span(64);
    let mut map = MemoryMap::empty();
    map.add_region(region(base, 64 * PAGE, MemoryRegionKind::Usable));
    // reservation misaligned by +100 into the first page and -100 from the end
    let res = (base + 100, base + 16 * PAGE - 100);
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &[res]);
    // whole touched pages must be excluded: pages 0..16
    assert_eq!(pmm.free_frames(), 64 - 16, "page-clamped exclusion");
    while let Some(addr) = pmm.allocate_with_color(0, None) {
        let a = addr.as_u64();
        assert!(a >= base + 16 * PAGE, "unaligned reservation leaked a frame");
    }
    unsafe {
        std::alloc::dealloc(
            ptr,
            std::alloc::Layout::from_size_align(64 * PAGE as usize, PAGE as usize).unwrap(),
        )
    };
}

#[test]
fn c7_many_nonusable_labels_beyond_any_fixed_cap_are_all_applied() {
    let (ptr, base, _end) = aligned_span(512);
    let mut map = MemoryMap::empty();
    map.add_region(region(base, 512 * PAGE, MemoryRegionKind::Usable));
    // 40 non-Usable labels — exceeds the previous fixed cap of 32
    for i in 0..40u64 {
        map.add_region(region(
            base + (i * 8 + 4) * PAGE,
            PAGE,
            MemoryRegionKind::Reserved,
        ));
    }
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &[]);
    assert_eq!(
        pmm.free_frames(),
        512 - 40,
        "every non-Usable label must be subtracted (no silent drop)"
    );
    unsafe {
        std::alloc::dealloc(
            ptr,
            std::alloc::Layout::from_size_align(512 * PAGE as usize, PAGE as usize).unwrap(),
        )
    };
}

#[test]
fn pmm_is_free_frame_prevents_a_second_teardown_free() {
    let (_ptr, base, end) = aligned_span(64);
    let mut map = MemoryMap::empty();
    map.add_region(region(base, end - base, MemoryRegionKind::Usable));
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &[]);

    let frame = pmm.allocate(0).expect("frame");
    assert!(!pmm.is_free_frame(frame), "allocated frame must not be free");
    pmm.free(frame, 0);
    assert!(pmm.is_free_frame(frame), "freed frame must be reported free");

    let before = pmm.free_frames();
    if !pmm.is_free_frame(frame) {
        pmm.free(frame, 0);
    }
    assert_eq!(
        pmm.free_frames(),
        before,
        "a duplicate teardown free must be skipped, not double-counted"
    );
}

// ---- F-BH2-5: BootloaderReclaimable reclaim pass ----

#[test]
fn f_bh2_5_reclaim_imports_bootloader_reclaimable_minus_reserved() {
    let (ptr, base, end) = aligned_span(1024); // 4 MiB
    let _ = end;

    // Lower half Usable; upper half BootloaderReclaimable (dead boot
    // services pages). Live bootloader allocations inside the reclaimable
    // half must stay reserved; so must a Reserved-labeled enclave carved
    // out of the reclaimable span (other firmware labels keep their
    // init-time meaning through the reclaim side door).
    let rec_base = base + 512 * PAGE;
    let live_pts = (rec_base + 64 * PAGE, rec_base + 96 * PAGE); // boot PTs + BootInfo
    let live_exitmap = (rec_base + 400 * PAGE, rec_base + 404 * PAGE); // exit-map buffer
    let enclave = (rec_base + 200 * PAGE, rec_base + 216 * PAGE); // Reserved label
    let reserved: [(u64, u64); 2] = [live_pts, live_exitmap];

    let mut map = MemoryMap::empty();
    map.add_region(region(base, 512 * PAGE, MemoryRegionKind::Usable));
    map.add_region(region(
        rec_base,
        512 * PAGE,
        MemoryRegionKind::BootloaderReclaimable,
    ));
    map.add_region(region(
        enclave.0,
        enclave.1 - enclave.0,
        MemoryRegionKind::Reserved,
    ));

    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &reserved);
    pmm.verify_reservations(&reserved)
        .expect("pre-reclaim self-test");
    // Reclaimable withheld before the pass: only the Usable half is free.
    assert_eq!(
        pmm.free_frames(),
        512,
        "reclaimable must be withheld pre-reclaim"
    );

    let reclaimed = pmm.reclaim_bootloader_regions(&map, &reserved);
    // 512 reclaimable pages minus 32 + 4 live pages minus the 16-page enclave.
    assert_eq!(reclaimed, 512 - 32 - 4 - 16, "reclaimed frame count");
    pmm.verify_reservations(&reserved)
        .expect("post-reclaim self-test");

    // Reclaim is one-shot: a second call imports nothing (no double-add).
    assert_eq!(pmm.reclaim_bootloader_regions(&map, &reserved), 0);
    assert_eq!(pmm.free_frames(), 512 + 460);
    pmm.verify_reservations(&reserved)
        .expect("self-test after no-op reclaim");

    // Exhaustive allocation: unique frames, none excluded, conservation.
    let free_after_reclaim = pmm.free_frames() as u64;
    let mut seen = std::collections::HashSet::new();
    let mut allocated: u64 = 0;
    while let Some(addr) = pmm.allocate_with_color(0, None) {
        let a = addr.as_u64();
        assert!(
            a >= base && a < base + 1024 * PAGE,
            "allocation outside span"
        );
        assert!(seen.insert(a), "DOUBLE ALLOCATION of frame {:#x}", a);
        for (rs, re) in reserved.iter().chain(std::iter::once(&enclave)) {
            assert!(
                !(a < *re && a + PAGE > *rs),
                "allocated excluded frame {:#x} in [{:#x},{:#x})",
                a,
                rs,
                re
            );
        }
        allocated += 1;
    }
    assert_eq!(allocated, free_after_reclaim, "conservation violated");
    assert_eq!(allocated, 512 + 460, "pool must hold Usable + reclaimed");

    unsafe {
        std::alloc::dealloc(
            ptr,
            std::alloc::Layout::from_size_align(1024 * PAGE as usize, PAGE as usize).unwrap(),
        )
    };
}

#[test]
fn relocated_kernel_tail_is_never_imported_as_free() {
    let pages = 64;
    let (ptr, base, end) = aligned_span(pages);
    let kernel_start = base + 8 * PAGE;
    let file_end = kernel_start + 2 * PAGE;
    let mapped_end = kernel_start + 24 * PAGE;
    let reserved = [(kernel_start, mapped_end)];
    let mut map = MemoryMap::empty();
    map.add_region(region(base, end - base, MemoryRegionKind::Usable));
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &reserved);
    assert_eq!(pmm.free_frames(), pages as usize - 24);
    pmm.verify_reservations(&reserved).unwrap();
    let mut allocated = 0;
    while let Some(frame) = pmm.allocate(0) {
        let phys = frame.as_u64();
        assert!(phys < kernel_start || phys >= mapped_end);
        assert!(!(file_end..mapped_end).contains(&phys));
        allocated += 1;
    }
    assert_eq!(allocated, pages as usize - 24);
    unsafe {
        std::alloc::dealloc(
            ptr,
            std::alloc::Layout::from_size_align(pages as usize * PAGE as usize, PAGE as usize)
                .unwrap(),
        );
    }
}
