//! F-BH2-1/F-BH2-2: exercise the real shared policy and production PMM.
#[path = "../../../../shared/src/kernel_memory.rs"]
mod production;

use production::*;

#[test]
fn claim_precedes_copy_and_actual_base_reaches_mapping_and_handoff() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let main = std::fs::read_to_string(root.join("bootloader/src/main.rs")).unwrap();
    let claim = main.find("kernel_memory::claim_kernel_memory(").unwrap();
    let reserve = main
        .find("PendingReservedSink::push(placement.allocation_start")
        .unwrap();
    let copy = main
        .find("core::ptr::copy_nonoverlapping(kernel_data.as_ptr()")
        .unwrap();
    assert!(claim < reserve && reserve < copy);
    assert!(main.contains("paging::setup_page_tables(kernel_phys)"));
    assert!(main.contains("boot_info.kernel_phys_start = kernel_phys"));
    let paging = std::fs::read_to_string(root.join("bootloader/src/paging.rs")).unwrap();
    assert!(paging.contains("KERNEL_WINDOW_SIZE / KERNEL_ALIGNMENT"));
    assert!(!paging.contains("kernel_size + stack_size"));
    let pmm = std::fs::read_to_string(root.join("kernel/src/mm/pmm.rs")).unwrap();
    assert!(!pmm.contains("let kernel_start_phys = 0x200000"));
    let mm = std::fs::read_to_string(root.join("kernel/src/mm/mod.rs")).unwrap();
    assert!(
        mm.find("kernel_memory::kernel_reservation(").unwrap()
            < mm.find("pmm.init_with_reservations(").unwrap()
    );
}

#[test]
fn linker_ceiling_matches_the_owned_mapping_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let script = std::fs::read_to_string(root.join("kernel/linker.ld")).unwrap();
    assert_eq!(KERNEL_WINDOW_SIZE, 64 * 1024 * 1024);
    assert!(script.contains("ASSERT(__kernel_size <= 64 * 1024 * 1024,"));
    assert!(KERNEL_WINDOW_SIZE / KERNEL_ALIGNMENT <= 512);
}

#[test]
fn preferred_claim_owns_the_full_window_in_one_call() {
    let mut requests = Vec::new();
    let plan = claim_kernel_memory(|request| {
        requests.push(request);
        Some(KERNEL_PREFERRED_BASE)
    })
    .unwrap();
    assert_eq!(
        requests,
        [ClaimRequest::Preferred {
            base: KERNEL_PREFERRED_BASE,
            pages: KERNEL_PAGES
        }]
    );
    assert_eq!(plan.allocation_start, KERNEL_PREFERRED_BASE);
    assert_eq!(plan.kernel_start, KERNEL_PREFERRED_BASE);
    assert_eq!(
        plan.allocation_end,
        KERNEL_PREFERRED_BASE + KERNEL_WINDOW_SIZE
    );
}

#[test]
fn contention_uses_one_bounded_bulk_fallback_and_keeps_alignment_padding() {
    let mut requests = Vec::new();
    let start = 0x80_1000;
    let plan = claim_kernel_memory(|request| {
        requests.push(request);
        if requests.len() == 1 {
            None
        } else {
            Some(start)
        }
    })
    .unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[1],
        ClaimRequest::Below {
            max_address: IDENTITY_LIMIT - 1,
            pages: FALLBACK_PAGES
        }
    );
    assert_eq!(plan.kernel_start, 0xa0_0000);
    assert_eq!(plan.allocation_start, start);
    assert_eq!(
        plan.allocation_end,
        start + FALLBACK_PAGES as u64 * PAGE_SIZE
    );
    assert!(plan.kernel_start + KERNEL_WINDOW_SIZE <= plan.allocation_end);
}

#[test]
fn every_page_alignment_offset_fits_the_fallback_allocation() {
    for offset in (0..KERNEL_ALIGNMENT).step_by(PAGE_SIZE as usize) {
        let plan = KernelPlacement::from_allocation(KERNEL_PREFERRED_BASE + offset, FALLBACK_PAGES)
            .unwrap();
        assert_eq!(plan.kernel_start % KERNEL_ALIGNMENT, 0);
        assert!(plan.kernel_start >= plan.allocation_start);
        assert!(plan.kernel_start + KERNEL_WINDOW_SIZE <= plan.allocation_end);
    }
}

#[test]
fn no_resources_returns_no_destination_after_only_two_atomic_attempts() {
    let mut calls = 0;
    assert_eq!(
        claim_kernel_memory(|_| {
            calls += 1;
            None
        }),
        Err(MemoryError::Unavailable)
    );
    assert_eq!(calls, 2);
}

#[test]
fn malformed_or_out_of_window_allocations_are_rejected() {
    for (start, pages) in [
        (0, KERNEL_PAGES),
        (KERNEL_PREFERRED_BASE + 1, FALLBACK_PAGES),
        (KERNEL_PREFERRED_BASE, KERNEL_PAGES - 1),
        (
            IDENTITY_LIMIT - KERNEL_WINDOW_SIZE + PAGE_SIZE,
            KERNEL_PAGES,
        ),
        (u64::MAX - PAGE_SIZE + 1, FALLBACK_PAGES),
        (KERNEL_PREFERRED_BASE, usize::MAX),
    ] {
        assert_eq!(
            KernelPlacement::from_allocation(start, pages),
            Err(MemoryError::InvalidAllocation)
        );
    }
    let at_top =
        KernelPlacement::from_allocation(IDENTITY_LIMIT - KERNEL_WINDOW_SIZE, KERNEL_PAGES)
            .unwrap();
    assert_eq!(at_top.allocation_end, IDENTITY_LIMIT);
}

#[test]
fn incorrect_preferred_address_never_becomes_a_copy_destination() {
    let mut calls = 0;
    assert_eq!(
        claim_kernel_memory(|_| {
            calls += 1;
            Some(0x80_0000)
        }),
        Err(MemoryError::InvalidAllocation)
    );
    assert_eq!(calls, 1);
}

#[test]
fn a_file_only_reservation_does_not_cover_bss_or_mapping_headroom() {
    let base = 0x160_0000;
    assert_eq!(
        kernel_reservation(
            base,
            6 * 1024 * 1024,
            40 * 1024 * 1024,
            &[(base, base + 6 * 1024 * 1024)]
        ),
        Err(MemoryError::MissingReservation)
    );
    assert_eq!(
        kernel_reservation(
            base,
            1,
            KERNEL_WINDOW_SIZE,
            &[(base, base + KERNEL_WINDOW_SIZE - PAGE_SIZE)]
        ),
        Err(MemoryError::MissingReservation)
    );
}

#[test]
fn empty_oversized_or_inconsistent_linked_images_are_refused() {
    let base = KERNEL_PREFERRED_BASE;
    let reservations = [(base, base + KERNEL_WINDOW_SIZE)];
    for (file, linked) in [
        (0, 1),
        (2, 1),
        (1, 0),
        (1, KERNEL_WINDOW_SIZE + 1),
        (u64::MAX, u64::MAX),
    ] {
        assert_eq!(
            kernel_reservation(base, file, linked, &reservations),
            Err(MemoryError::InvalidImage)
        );
    }
}

#[test]
fn relocated_handoff_reserves_the_real_window_including_its_last_page() {
    let plan = KernelPlacement::from_allocation(0x160_1000, FALLBACK_PAGES).unwrap();
    let ranges = [(plan.allocation_start, plan.allocation_end)];
    let range = kernel_reservation(plan.kernel_start, 4097, KERNEL_WINDOW_SIZE, &ranges).unwrap();
    assert_eq!(range, (0x180_0000, 0x180_0000 + KERNEL_WINDOW_SIZE));
    assert_eq!(
        kernel_reservation(
            plan.kernel_start,
            1,
            2,
            &[(
                KERNEL_PREFERRED_BASE,
                KERNEL_PREFERRED_BASE + KERNEL_WINDOW_SIZE
            )]
        ),
        Err(MemoryError::MissingReservation)
    );
}

#[test]
fn actual_pmm_never_imports_any_frame_of_the_relocated_window_or_its_tail() {
    use crate::boot_info::{MemoryMap, MemoryRegion, MemoryRegionKind};
    use crate::mm_s7a::pmm::BuddyAllocator;
    let bytes = KERNEL_WINDOW_SIZE as usize + 16 * PAGE_SIZE as usize;
    let layout = std::alloc::Layout::from_size_align(bytes, KERNEL_ALIGNMENT as usize).unwrap();
    let ptr = unsafe { std::alloc::alloc(layout) };
    assert!(!ptr.is_null());
    let base = ptr as u64;
    // PMM's intrusive lists would overwrite these bytes if it imported any
    // owned frame, including BSS beyond file length and the last mapped page.
    unsafe { core::ptr::write_bytes(ptr, 0xa5, KERNEL_WINDOW_SIZE as usize) };
    // Host addresses need not fit the firmware identity window; translate the
    // validated firmware reservation into the owned host allocation.
    let firmware = 0x160_0000;
    let claimed = kernel_reservation(
        firmware,
        4096,
        40 * 1024 * 1024,
        &[(firmware, firmware + KERNEL_WINDOW_SIZE)],
    )
    .unwrap();
    let owned = [(base, base + claimed.1 - claimed.0)];
    let mut map = MemoryMap::empty();
    map.add_region(MemoryRegion {
        start: base,
        size: bytes as u64,
        kind: MemoryRegionKind::Usable,
    });
    map.add_region(MemoryRegion {
        start: owned[0].1 + PAGE_SIZE,
        size: 2 * PAGE_SIZE,
        kind: MemoryRegionKind::Reserved,
    });
    let mut pmm = BuddyAllocator::new();
    pmm.init_with_reservations(&map, &owned);
    pmm.verify_reservations(&owned).unwrap();
    assert_eq!(pmm.free_frames(), 14);
    let mut seen = std::collections::HashSet::new();
    while let Some(address) = pmm.allocate_with_color(0, None) {
        let address = address.as_u64();
        assert!(address >= owned[0].1 && address < base + bytes as u64);
        assert!(seen.insert(address));
    }
    assert_eq!(seen.len(), 14);
    assert_eq!(pmm.free_frames(), 0);
    let preserved = unsafe { core::slice::from_raw_parts(ptr, KERNEL_WINDOW_SIZE as usize) };
    assert!(
        preserved.iter().all(|&byte| byte == 0xa5),
        "PMM wrote into owned kernel memory"
    );
    unsafe { std::alloc::dealloc(ptr, layout) };
}
