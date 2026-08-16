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
