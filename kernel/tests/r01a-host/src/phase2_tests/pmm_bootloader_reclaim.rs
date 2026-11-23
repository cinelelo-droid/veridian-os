//! F-BH2-5 — `BootloaderReclaimable` release host tests.
//!
//! These tests mount the production PMM (`kernel/src/mm/pmm.rs`) through
//! `crate::mm_s7a::pmm` and pin release accounting, map/reservation exclusion,
//! alignment, overlap/idempotence, low-memory exclusion, and fail-closed input.

use crate::mm_s7a::pmm::BuddyAllocator;
use std::collections::HashSet;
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

fn dealloc(ptr: *mut u8, pages: u64) {
    unsafe {
        std::alloc::dealloc(
            ptr,
            std::alloc::Layout::from_size_align((pages * PAGE) as usize, PAGE as usize).unwrap(),
        )
    }
}

fn region(start: u64, size: u64, kind: MemoryRegionKind) -> MemoryRegion {
    MemoryRegion { start, size, kind }
}

#[test]
fn reclaim_releases_boot_services_pages_and_keeps_reservations() {
    let (ptr, base, end) = aligned_span(512);
    let reclaim_start = base + 256 * PAGE;
    let boot_stack = reclaim_start + 8 * PAGE;
    let boot_stack_top = boot_stack + 4 * PAGE;

    let mut map = MemoryMap::empty();
    map.add_region(region(base, 256 * PAGE, MemoryRegionKind::Usable));
    map.add_region(region(
        reclaim_start,
        64 * PAGE,
        MemoryRegionKind::BootloaderReclaimable,
    ));

    let reserved = [(boot_stack, boot_stack_top)];
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &reserved);
    let free_after_init = pmm.free_frames() as u64;
    assert_eq!(free_after_init, 256);

    let reclaimed = pmm.reclaim_bootloader_regions(&map, &reserved).unwrap();
    assert_eq!(reclaimed, 60);
    assert_eq!(pmm.free_frames() as u64, free_after_init + reclaimed);
    assert_eq!(pmm.total_frames(), (free_after_init + reclaimed) as usize);
    pmm.verify_reservations(&reserved).unwrap();

    let mut seen = HashSet::new();
    let mut allocated = 0u64;
    while let Some(addr) = pmm.allocate_with_color(0, None) {
        let a = addr.as_u64();
        assert!(a >= base && a < end);
        assert!(a.is_multiple_of(PAGE));
        assert!(seen.insert(a), "double allocation of {a:#x}");
        assert!(!(a < boot_stack_top && a + PAGE > boot_stack));
        allocated += 1;
    }
    assert_eq!(allocated, free_after_init + reclaimed);

    // A repeat over the same map must not double-link or double-count frames.
    assert_eq!(pmm.reclaim_bootloader_regions(&map, &reserved).unwrap(), 0);
    assert_eq!(pmm.free_frames(), 0);
    assert_eq!(pmm.total_frames(), allocated as usize);
    dealloc(ptr, 512);
}

#[test]
fn reclaim_ignores_non_reclaimable_classes_and_low_memory() {
    let (ptr, base, _end) = aligned_span(128);
    let acpi_base = base + 32 * PAGE;
    let mut map = MemoryMap::empty();
    map.add_region(region(base, 32 * PAGE, MemoryRegionKind::Usable));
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
    map.add_region(region(
        0,
        0x10_0000,
        MemoryRegionKind::BootloaderReclaimable,
    ));

    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &[]);
    assert_eq!(pmm.free_frames(), 32);
    assert_eq!(pmm.reclaim_bootloader_regions(&map, &[]).unwrap(), 0);
    assert_eq!(pmm.free_frames(), 32);
    dealloc(ptr, 128);
}

#[test]
fn reclaim_clips_full_partial_adjacent_and_unaligned_reservations() {
    let (ptr, base, _end) = aligned_span(256);
    let start = base + 64 * PAGE;
    let mut map = MemoryMap::empty();
    map.add_region(region(
        start,
        128 * PAGE,
        MemoryRegionKind::BootloaderReclaimable,
    ));

    // Fully covered releases nothing.
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &[(start, start + 128 * PAGE)]);
    assert_eq!(
        pmm.reclaim_bootloader_regions(&map, &[(start, start + 128 * PAGE)])
            .unwrap(),
        0
    );

    // Unsorted, overlapping, adjacent, and unaligned reservations deny their
    // outward-rounded pages: [16,48) plus [96,116) leave 76 frames.
    let reserved = [
        (start + 96 * PAGE, start + 112 * PAGE),
        (start + 32 * PAGE + 100, start + 48 * PAGE - 100),
        (start + 100 * PAGE, start + 116 * PAGE),
        (start + 16 * PAGE, start + 32 * PAGE),
        (start + 200 * PAGE, start + 200 * PAGE),
        (start + 300 * PAGE, start + 200 * PAGE),
    ];
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &reserved);
    let reclaimed = pmm.reclaim_bootloader_regions(&map, &reserved).unwrap();
    assert_eq!(reclaimed, 76);
    assert_eq!(pmm.free_frames() as u64, reclaimed);
    pmm.verify_reservations(&reserved).unwrap();
    let mut seen = HashSet::new();
    while let Some(frame) = pmm.allocate(0) {
        let address = frame.as_u64();
        assert!(address.is_multiple_of(PAGE));
        assert!(seen.insert(address), "duplicate frame {address:#x}");
        assert!(!(start + 16 * PAGE..start + 48 * PAGE).contains(&address));
        assert!(!(start + 96 * PAGE..start + 116 * PAGE).contains(&address));
    }
    assert_eq!(seen.len(), 76);
    dealloc(ptr, 256);
}

#[test]
fn reclaim_coalesces_overlapping_descriptors_and_map_exclusions() {
    let (ptr, base, _end) = aligned_span(256);
    let start = base + 64 * PAGE;
    let mut map = MemoryMap::empty();
    // Deliberately unsorted and overlapping candidates plus a deny island.
    map.add_region(region(
        start + 64 * PAGE,
        64 * PAGE,
        MemoryRegionKind::BootloaderReclaimable,
    ));
    map.add_region(region(
        start,
        96 * PAGE,
        MemoryRegionKind::BootloaderReclaimable,
    ));
    map.add_region(region(
        start + 40 * PAGE,
        16 * PAGE,
        MemoryRegionKind::Reserved,
    ));

    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &[]);
    assert_eq!(pmm.reclaim_bootloader_regions(&map, &[]).unwrap(), 112);
    assert_eq!(pmm.free_frames(), 112);
    assert_eq!(pmm.total_frames(), 112);
    assert_eq!(pmm.reclaim_bootloader_regions(&map, &[]).unwrap(), 0);
    pmm.verify_reservations(&[]).unwrap();

    let mut seen = HashSet::new();
    while let Some(frame) = pmm.allocate(0) {
        let address = frame.as_u64();
        assert!(seen.insert(address), "duplicate frame {address:#x}");
        assert!(!(start + 40 * PAGE..start + 56 * PAGE).contains(&address));
    }
    assert_eq!(seen.len(), 112);
    dealloc(ptr, 256);
}

#[test]
fn reclaim_aligns_bounds_outward_for_denies_and_inward_for_candidates() {
    let (ptr, base, _end) = aligned_span(192);
    let start = base + 64 * PAGE;
    let mut map = MemoryMap::empty();
    map.add_region(region(
        start + 100,
        96 * PAGE - 200,
        MemoryRegionKind::BootloaderReclaimable,
    ));
    let reserved = [(start + 16 * PAGE + 100, start + 32 * PAGE - 100)];
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &reserved);
    assert_eq!(pmm.reclaim_bootloader_regions(&map, &reserved).unwrap(), 78);
    assert_eq!(pmm.free_frames(), 78);
    assert_eq!(pmm.total_frames(), 78);
    assert_eq!(pmm.allocate(0).unwrap().as_u64(), start + 32 * PAGE);
    assert_eq!(pmm.free_frames(), 77);
    dealloc(ptr, 192);
}

#[test]
fn reclaim_refuses_invalid_input_without_partial_mutation() {
    let map = MemoryMap::empty();
    let mut pmm = BuddyAllocator::new();
    assert!(pmm.reclaim_bootloader_regions(&map, &[]).is_err());
    assert_eq!(pmm.free_frames(), 0);

    let (ptr, base, _end) = aligned_span(64);
    let start = base + 32 * PAGE;
    let mut map = MemoryMap::empty();
    map.add_region(region(base, 32 * PAGE, MemoryRegionKind::Usable));
    map.add_region(region(
        start,
        32 * PAGE,
        MemoryRegionKind::BootloaderReclaimable,
    ));
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &[]);
    let before = pmm.free_frames();

    // Wrapping candidate and wrapping deny both fail before releasing anything.
    let mut bad_map = MemoryMap::empty();
    bad_map.add_region(region(
        u64::MAX - PAGE + 1,
        PAGE,
        MemoryRegionKind::BootloaderReclaimable,
    ));
    assert!(pmm.reclaim_bootloader_regions(&bad_map, &[]).is_err());
    assert!(
        pmm.reclaim_bootloader_regions(&map, &[(start, u64::MAX)])
            .is_err()
    );
    assert_eq!(pmm.free_frames(), before);
    assert_eq!(pmm.total_frames(), before);

    // More than 4 GiB of candidate union is refused without mutation.
    let mut oversized = MemoryMap::empty();
    oversized.add_region(region(
        0x10_0000,
        (1 << 20) * PAGE + PAGE,
        MemoryRegionKind::BootloaderReclaimable,
    ));
    assert!(pmm.reclaim_bootloader_regions(&oversized, &[]).is_err());
    assert_eq!(pmm.free_frames(), before);
    dealloc(ptr, 64);
}
