//! F-BH2-5 — `BootloaderReclaimable` release host tests.
//!
//! These tests mount the production PMM (`kernel/src/mm/pmm.rs`) through
//! `crate::mm_s7a::pmm` and pin release accounting, map/reservation exclusion,
//! alignment, overlap/idempotence, low-memory exclusion, and fail-closed input.

use crate::mm_s7a::pmm::BuddyAllocator;
use std::collections::{BTreeSet, HashSet};
use veridian_shared::boot_info::{
    MAX_MEMORY_MAP_ENTRIES, MemoryMap, MemoryRegion, MemoryRegionKind,
};

const PAGE: u64 = 4096;
const LOW_MEMORY_END: u64 = 0x10_0000;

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
    let allocated = pmm.allocate(0).unwrap().as_u64();
    assert_eq!(allocated % PAGE, 0);
    assert!(
        (start..start + 16 * PAGE).contains(&allocated)
            || (start + 32 * PAGE..start + 96 * PAGE).contains(&allocated),
        "allocated frame {allocated:#x} escaped the reclaimed intervals"
    );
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

// ─── Deterministic reference-model campaign ─────────────────────────────

const MODEL_HOST_PAGES: u64 = 512;
const GENERATED_MODEL_CASES: usize = 512;
const MAX_CALLER_RESERVATIONS: usize = 64;

fn align_down(address: u64, alignment: u64) -> u64 {
    address & !(alignment - 1)
}

fn align_up(address: u64, alignment: u64) -> u64 {
    address.checked_add(alignment - 1).unwrap() & !(alignment - 1)
}

fn frames_in_span(start: u64, end: u64) -> BTreeSet<u64> {
    (start..end).step_by(PAGE as usize).collect()
}

/// Independent, deliberately simple oracle: enumerate whole frames and use
/// set union rather than reproducing the production interval/clipping code.
fn reference_frames(
    map: &MemoryMap,
    reserved: &[(u64, u64)],
    candidate_kind: MemoryRegionKind,
) -> BTreeSet<u64> {
    let mut denied = BTreeSet::new();
    for descriptor in map.regions() {
        if descriptor.kind == candidate_kind
            || descriptor.start >= descriptor.start + descriptor.size
        {
            continue;
        }
        let raw_end = descriptor.start + descriptor.size;
        denied.extend(frames_in_span(
            align_down(descriptor.start, PAGE),
            align_up(raw_end, PAGE),
        ));
    }
    for &(start, end) in reserved {
        if start < end {
            denied.extend(frames_in_span(align_down(start, PAGE), align_up(end, PAGE)));
        }
    }

    let mut expected = BTreeSet::new();
    for descriptor in map.regions() {
        if descriptor.kind != candidate_kind {
            continue;
        }
        let raw_end = descriptor.start + descriptor.size;
        let start = align_up(descriptor.start.max(LOW_MEMORY_END), PAGE);
        let end = align_down(raw_end, PAGE);
        if start < end {
            expected.extend(frames_in_span(start, end));
        }
    }
    expected.difference(&denied).copied().collect()
}

fn reference_caller_denies(reserved: &[(u64, u64)]) -> BTreeSet<u64> {
    let mut denied = BTreeSet::new();
    for &(start, end) in reserved {
        if start < end {
            denied.extend(frames_in_span(align_down(start, PAGE), align_up(end, PAGE)));
        }
    }
    denied
}

#[derive(Clone, Copy)]
struct DeterministicRng(u64);

impl DeterministicRng {
    fn from_seed(seed: u64) -> Self {
        Self(if seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            seed
        })
    }

    fn next(&mut self) -> u64 {
        let mut value = self.0;
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        self.0 = value;
        value
    }

    fn below(&mut self, bound: u64) -> u64 {
        assert!(bound != 0);
        self.next() % bound
    }

    fn shuffle<T>(&mut self, values: &mut [T]) {
        for index in (1..values.len()).rev() {
            let other = self.below(index as u64 + 1) as usize;
            values.swap(index, other);
        }
    }
}

fn random_unaligned_descriptor(
    rng: &mut DeterministicRng,
    base: u64,
    host_pages: u64,
    kind: MemoryRegionKind,
) -> MemoryRegion {
    let page_count = 1 + rng.below(32);
    let start_page = rng.below(host_pages - page_count);
    let start_jitter = 1 + rng.below(PAGE - 1);
    let end_jitter = 1 + rng.below(PAGE - 1);
    region(
        base + start_page * PAGE + start_jitter,
        page_count * PAGE + end_jitter - start_jitter,
        kind,
    )
}

fn overlapping_pair(
    rng: &mut DeterministicRng,
    base: u64,
    host_pages: u64,
    kind: MemoryRegionKind,
) -> [MemoryRegion; 2] {
    let span_pages = 4 + rng.below(28);
    let start_page = rng.below(host_pages - span_pages - 1);
    let start_jitter = 1 + rng.below(PAGE - 1);
    let end_jitter = 1 + rng.below(PAGE - 1);
    let first = region(
        base + start_page * PAGE + start_jitter,
        span_pages * PAGE + end_jitter - start_jitter,
        kind,
    );

    let start_jitter = 1 + rng.below(PAGE - 1);
    let end_jitter = 1 + rng.below(PAGE - 1);
    let second = region(
        base + (start_page + 1) * PAGE + start_jitter,
        (span_pages - 1) * PAGE + end_jitter - start_jitter,
        kind,
    );
    [first, second]
}

fn generated_model_case(base: u64, seed: u64) -> (MemoryMap, Vec<(u64, u64)>) {
    let mut rng = DeterministicRng::from_seed(seed);
    let mut descriptors = Vec::new();
    for kind in [
        MemoryRegionKind::Usable,
        MemoryRegionKind::BootloaderReclaimable,
        MemoryRegionKind::Reserved,
        MemoryRegionKind::AcpiReclaimable,
    ] {
        // Every generated case has an unaligned overlapping pair for each
        // class, plus additional independently placed descriptors. The final
        // Fisher-Yates shuffle makes every map unsorted.
        descriptors.extend(overlapping_pair(&mut rng, base, MODEL_HOST_PAGES, kind));
        let extra = 2 + rng.below(5);
        for _ in 0..extra {
            descriptors.push(random_unaligned_descriptor(
                &mut rng,
                base,
                MODEL_HOST_PAGES,
                kind,
            ));
        }
    }
    rng.shuffle(&mut descriptors);
    let mut map = MemoryMap::empty();
    for descriptor in descriptors {
        map.add_region(descriptor);
    }

    let reservation_count = rng.below(17);
    let mut reserved = Vec::new();
    for index in 0..reservation_count {
        if index % 7 == 0 {
            let point = base + rng.below(MODEL_HOST_PAGES) * PAGE + rng.below(PAGE);
            reserved.push((point, point));
        } else if index % 11 == 0 {
            let start = base + rng.below(MODEL_HOST_PAGES - 1) * PAGE + rng.below(PAGE);
            reserved.push((start + PAGE, start));
        } else if index % 5 == 0 && reserved.last().is_some_and(|&(s, e)| s < e) {
            let (_, previous_end) = *reserved.last().unwrap();
            let length = 1 + rng.below(16) * PAGE;
            if previous_end + length <= base + MODEL_HOST_PAGES * PAGE {
                reserved.push((previous_end, previous_end + length));
            }
        } else {
            let descriptor = random_unaligned_descriptor(
                &mut rng,
                base,
                MODEL_HOST_PAGES,
                MemoryRegionKind::Reserved,
            );
            reserved.push((descriptor.start, descriptor.start + descriptor.size));
        }
    }
    (map, reserved)
}

fn check_model_case(
    base: u64,
    host_end: u64,
    label: &str,
    seed: u64,
    map: &MemoryMap,
    reserved: &[(u64, u64)],
) {
    let context = format!("{label} (seed {seed:#x})");
    for descriptor in map.regions() {
        let end = descriptor.start.checked_add(descriptor.size).unwrap();
        assert!(
            descriptor.start >= base && end <= host_end,
            "{context}: descriptor outside backed host span"
        );
    }
    for (index, &(start, end)) in reserved.iter().enumerate() {
        assert!(
            start >= base && start <= host_end && end >= base && end <= host_end,
            "{context}: reservation {index} {start:#x}..{end:#x} outside host {base:#x}..{host_end:#x}"
        );
    }
    let expected_initial = reference_frames(map, reserved, MemoryRegionKind::Usable);
    let expected_reclaim = reference_frames(map, reserved, MemoryRegionKind::BootloaderReclaimable);
    assert!(
        expected_initial.is_disjoint(&expected_reclaim),
        "{context}: reference phases overlap"
    );
    let expected_total = expected_initial.len() + expected_reclaim.len();
    let mut expected_managed = expected_initial.clone();
    expected_managed.extend(expected_reclaim.iter().copied());
    let caller_denies = reference_caller_denies(reserved);

    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(map, reserved);
    assert_eq!(
        pmm.total_frames(),
        expected_initial.len(),
        "{context}: initial total-frame accounting"
    );
    assert_eq!(
        pmm.free_frames(),
        expected_initial.len(),
        "{context}: initial free-frame accounting"
    );

    let reported = pmm
        .reclaim_bootloader_regions(map, reserved)
        .unwrap_or_else(|error| panic!("{context}: reclaim failed: {error}"));
    assert_eq!(
        reported as usize,
        expected_reclaim.len(),
        "{context}: reported reclaim count"
    );
    assert_eq!(
        pmm.total_frames(),
        expected_total,
        "{context}: post-reclaim total-frame accounting"
    );
    assert_eq!(
        pmm.free_frames(),
        expected_total,
        "{context}: post-reclaim free-frame accounting"
    );
    assert_eq!(
        pmm.total_memory(),
        expected_total as u64 * PAGE,
        "{context}"
    );
    assert_eq!(pmm.free_memory(), expected_total as u64 * PAGE, "{context}");

    assert_eq!(
        pmm.reclaim_bootloader_regions(map, reserved).unwrap(),
        0,
        "{context}: second reclaim was not a no-op"
    );
    assert_eq!(
        pmm.total_frames(),
        expected_total,
        "{context}: second-call total"
    );
    assert_eq!(
        pmm.free_frames(),
        expected_total,
        "{context}: second-call free"
    );
    pmm.verify_reservations(reserved)
        .unwrap_or_else(|error| panic!("{context}: reservation verification: {error}"));

    let mut allocated = BTreeSet::new();
    for index in 0..expected_total {
        let address = pmm
            .allocate(0)
            .unwrap_or_else(|| {
                panic!("{context}: allocation stopped after {index}/{expected_total} frames")
            })
            .as_u64();
        assert!(
            address.is_multiple_of(PAGE),
            "{context}: unaligned allocation"
        );
        assert!(
            address >= base && address < host_end,
            "{context}: outside host span"
        );
        assert!(
            allocated.insert(address),
            "{context}: duplicate allocation {address:#x}"
        );
        assert!(
            expected_managed.contains(&address),
            "{context}: unexpected allocation {address:#x}"
        );
        assert!(
            !caller_denies.contains(&address),
            "{context}: allocated caller-reserved frame {address:#x}"
        );
    }
    assert!(pmm.allocate(0).is_none(), "{context}: extra allocation");
    assert_eq!(
        allocated, expected_managed,
        "{context}: exact allocated set"
    );
    assert_eq!(pmm.free_frames(), 0, "{context}: free count after drain");
    assert_eq!(
        pmm.total_frames(),
        expected_total,
        "{context}: total after drain"
    );
}

#[test]
#[should_panic(expected = "PMM memory-map range overflow")]
fn init_rejects_wrapping_memory_map_descriptor() {
    let mut map = MemoryMap::empty();
    map.add_region(region(u64::MAX - PAGE + 1, PAGE, MemoryRegionKind::Usable));
    BuddyAllocator::new().init_with_reservations(&map, &[]);
}

#[test]
#[should_panic(expected = "PMM reservation alignment overflow")]
fn init_rejects_wrapping_caller_reservation() {
    let map = MemoryMap::empty();
    BuddyAllocator::new().init_with_reservations(&map, &[(1, u64::MAX)]);
}

#[test]
fn reclaim_matches_reference_model_for_512_generated_and_4_edge_cases() {
    let (ptr, base, host_end) = aligned_span(MODEL_HOST_PAGES);
    assert!(base >= LOW_MEMORY_END, "host span must be above low memory");

    for index in 0..GENERATED_MODEL_CASES {
        let seed = 0x4d4f_4445_4c5f_504d_u64 ^ (index as u64).wrapping_mul(0x9e37_79b9);
        let (map, reserved) = generated_model_case(base, seed);
        check_model_case(
            base,
            host_end,
            &format!("generated#{index}"),
            seed,
            &map,
            &reserved,
        );
    }

    let empty = MemoryMap::empty();
    check_model_case(base, host_end, "empty-map", 1, &empty, &[]);

    let mut full = MemoryMap::empty();
    let midpoint = base + (MODEL_HOST_PAGES / 2) * PAGE;
    // Full coverage split into unsorted adjacent candidates.
    full.add_region(region(
        midpoint,
        (MODEL_HOST_PAGES / 2) * PAGE,
        MemoryRegionKind::BootloaderReclaimable,
    ));
    full.add_region(region(
        base,
        (MODEL_HOST_PAGES / 2) * PAGE,
        MemoryRegionKind::BootloaderReclaimable,
    ));
    check_model_case(base, host_end, "full-coverage", 2, &full, &[]);

    let mut fully_denied = MemoryMap::empty();
    fully_denied.add_region(region(
        base,
        MODEL_HOST_PAGES * PAGE,
        MemoryRegionKind::BootloaderReclaimable,
    ));
    fully_denied.add_region(region(
        base,
        MODEL_HOST_PAGES * PAGE,
        MemoryRegionKind::Reserved,
    ));
    check_model_case(base, host_end, "fully-denied", 3, &fully_denied, &[]);

    let mut dense = MemoryMap::empty();
    let mut pages: Vec<u64> = (0..MAX_MEMORY_MAP_ENTRIES as u64).collect();
    DeterministicRng::from_seed(4).shuffle(&mut pages);
    for page in pages {
        dense.add_region(region(
            base + page * PAGE,
            PAGE,
            MemoryRegionKind::BootloaderReclaimable,
        ));
    }
    let reserved: Vec<_> = (0..MAX_CALLER_RESERVATIONS)
        .map(|index| {
            let page = (index as u64 * 37) % MAX_MEMORY_MAP_ENTRIES as u64;
            (base + page * PAGE + 1, base + (page + 1) * PAGE - 1)
        })
        .collect();
    assert_eq!(dense.regions().len(), MAX_MEMORY_MAP_ENTRIES);
    assert_eq!(reserved.len(), MAX_CALLER_RESERVATIONS);
    check_model_case(base, host_end, "maximum-density", 4, &dense, &reserved);

    dealloc(ptr, MODEL_HOST_PAGES);
}

#[test]
fn init_coalesces_overlapping_unaligned_usable_descriptors() {
    let (ptr, base, host_end) = aligned_span(128);
    let start = base + 16 * PAGE;
    let mut map = MemoryMap::empty();
    // Unsorted inward-aligned union [97,127), [49,112), [33,80):
    // [33,127), exactly 94 distinct frames.
    map.add_region(region(
        start + 80 * PAGE + 13,
        32 * PAGE - 26,
        MemoryRegionKind::Usable,
    ));
    map.add_region(region(
        start + 32 * PAGE + 7,
        64 * PAGE - 14,
        MemoryRegionKind::Usable,
    ));
    map.add_region(region(
        start + 16 * PAGE + 11,
        48 * PAGE - 20,
        MemoryRegionKind::Usable,
    ));

    let expected = reference_frames(&map, &[], MemoryRegionKind::Usable);
    assert_eq!(expected.len(), 94);
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &[]);
    assert_eq!(pmm.total_frames(), 94, "overlapping Usable double-counted");
    assert_eq!(pmm.free_frames(), 94, "overlapping Usable double-linked");

    let mut allocated = BTreeSet::new();
    while let Some(frame) = pmm.allocate(0) {
        assert!(frame.as_u64() >= start && frame.as_u64() < host_end);
        assert!(allocated.insert(frame.as_u64()), "duplicate {frame:#x}");
    }
    assert_eq!(allocated, expected);
    dealloc(ptr, 128);
}
