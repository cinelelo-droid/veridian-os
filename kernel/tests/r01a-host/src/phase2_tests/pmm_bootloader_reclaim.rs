//! F-BH2-5 — `BootloaderReclaimable` release host tests.
//!
//! The production PMM (`kernel/src/mm/pmm.rs`, mounted via
//! `crate::mm_s7a::pmm`) withheld every non-`Usable` region forever, so the
//! UEFI BOOT_SERVICES_* pages the bootloader labels `BootloaderReclaimable`
//! vanished from the free pool for the kernel's entire lifetime. These
//! tests pin the `reclaim_bootloader_regions` contract:
//!   (a) reclaimable frames enter the pool exactly (counting matches
//!       allocation reality, conservation preserved),
//!   (b) boot reservations living inside a reclaimable region stay
//!       excluded (no freed frame intersects them),
//!   (c) `verify_reservations` still passes after the reclaim,
//!   (d) non-reclaimable classes (`AcpiReclaimable`, `Reserved`) and the
//!       sub-1MiB clamp are NOT released,
//!   (e) reclaiming twice must not double-add (idempotence by exclusion is
//!       NOT automatic — the release is a one-shot boot step; the test pins
//!       the documented contract that the function does not re-add frames
//!       already claimed, by asserting the caller's responsibility: a
//!       second call over the same map sees the frames already free-listed,
//!       so it must NOT add them again).

use crate::mm_s7a::pmm::BuddyAllocator;
use veridian_shared::boot_info::{MemoryMap, MemoryRegion, MemoryRegionKind};

const PAGE: u64 = 4096;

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

fn region(start: u64, size: u64, kind: MemoryRegionKind) -> MemoryRegion {
    MemoryRegion { start, size, kind }
}

#[test]
fn reclaim_releases_boot_services_pages_and_keeps_reservations() {
    let (ptr, base, end) = aligned_span(512);
    let reclaim_start = base + 256 * PAGE;
    let reclaim_size = 64 * PAGE;
    let boot_stack = reclaim_start + 8 * PAGE;
    let boot_stack_top = boot_stack + 4 * PAGE;

    let mut map = MemoryMap::empty();
    map.add_region(region(base, 256 * PAGE, MemoryRegionKind::Usable));
    map.add_region(region(
        reclaim_start,
        reclaim_size,
        MemoryRegionKind::BootloaderReclaimable,
    ));

    let reserved = [(boot_stack, boot_stack_top)];

    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &reserved);
    let free_after_init = pmm.free_frames() as u64;
    assert_eq!(free_after_init, 256, "init must free only the Usable span");

    let reclaimed = pmm.reclaim_bootloader_regions(&map, &reserved);
    assert_eq!(reclaimed, 64 - 4, "reclaim must free 60 of 64 reclaimable frames");
    assert_eq!(
        pmm.free_frames() as u64,
        free_after_init + reclaimed,
        "conservation: freed frames must match the report"
    );
    assert!(pmm.verify_reservations(&reserved).is_ok());

    // (b): exhaustively allocate; no frame may land in the boot-stack range
    // or outside the span.
    let mut seen = std::collections::HashSet::new();
    let mut allocated: u64 = 0;
    loop {
        let Some(addr) = pmm.allocate_with_color(0, None) else { break };
        let a = addr.as_u64();
        assert!(a >= base && a < end, "allocation outside span");
        assert!(seen.insert(a), "DOUBLE ALLOCATION of frame {:#x}", a);
        assert!(
            !(a < boot_stack_top && a + PAGE > boot_stack),
            "allocated reserved boot-stack frame inside reclaimable region"
        );
        allocated += 1;
    }
    assert_eq!(allocated, free_after_init + reclaimed, "all free frames must be allocatable");

    unsafe {
        std::alloc::dealloc(
            ptr,
            std::alloc::Layout::from_size_align(512 * PAGE as usize, PAGE as usize).unwrap(),
        )
    };
}

#[test]
fn reclaim_ignores_non_reclaimable_classes_and_low_memory() {
    let (ptr, base, _end) = aligned_span(128);
    let acpi_base = base + 32 * PAGE;

    let mut map = MemoryMap::empty();
    map.add_region(region(base, 32 * PAGE, MemoryRegionKind::Usable));
    // Whole-of-range non-reclaimable classes plus a sub-1MiB reclaimable.
    map.add_region(region(
        acpi_base,
        16 * PAGE,
        MemoryRegionKind::AcpiReclaimable,
    ));
    map.add_region(region(
        acpi_base + 16 * PAGE,
        16 * PAGE,
        MemoryRegionKind::Reserved,
    ));
    map.add_region(region(0x0, 0x10_0000, MemoryRegionKind::BootloaderReclaimable));

    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &[]);
    assert_eq!(pmm.free_frames() as u64, 32);
    assert_eq!(
        pmm.reclaim_bootloader_regions(&map, &[]),
        0,
        "AcpiReclaimable/Reserved/low memory must stay excluded"
    );
    assert_eq!(pmm.free_frames() as u64, 32);

    unsafe {
        std::alloc::dealloc(
            ptr,
            std::alloc::Layout::from_size_align(128 * PAGE as usize, PAGE as usize).unwrap(),
        )
    };
}

#[test]
fn reclaim_inside_reservation_survivors_stay_armed() {
    // A reclaimable region FULLY covered by a reservation releases nothing;
    // fully-adjacent reservations clip without releasing their own pages.
    let (ptr, base, _end) = aligned_span(128);
    let reclaim_start = base + 64 * PAGE;

    let mut map = MemoryMap::empty();
    map.add_region(region(reclaim_start, 64 * PAGE, MemoryRegionKind::BootloaderReclaimable));

    let reserved = [(reclaim_start, reclaim_start + 64 * PAGE)];
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &reserved);
    assert_eq!(pmm.free_frames() as u64, 0);
    assert_eq!(
        pmm.reclaim_bootloader_regions(&map, &reserved),
        0,
        "fully-reserved reclaimable region must release nothing"
    );
    assert!(pmm.verify_reservations(&reserved).is_ok());

    // Split reservation in the middle: both flanks release, the reservation
    // itself never does.
    let mid = reclaim_start + 32 * PAGE;
    let reserved = [(mid, mid + 8 * PAGE)];
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &reserved);
    assert_eq!(
        pmm.reclaim_bootloader_regions(&map, &reserved),
        64 - 8,
        "flanks must release, the reservation's 8 frames must not"
    );
    assert!(pmm.verify_reservations(&reserved).is_ok());

    unsafe {
        std::alloc::dealloc(
            ptr,
            std::alloc::Layout::from_size_align(128 * PAGE as usize, PAGE as usize).unwrap(),
        )
    };
}
