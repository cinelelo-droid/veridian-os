//! Opt-in diagnostic against the actual UEFI allocator, before normal loading.
use core::ptr::NonNull;
use uefi::boot::{self, AllocateType, MemoryType};

pub(crate) fn rollback() {
    let allocation = boot::allocate_pages(
        AllocateType::MaxAddress(crate::IDENTITY_WINDOW_MAX),
        MemoryType::LOADER_DATA,
        3,
    )
    .expect("[BOOT-REGRESSIONS] scratch claim failed");
    let base = allocation.as_ptr() as u64;
    let address = |phys| NonNull::new(phys as *mut u8).unwrap();
    // Leave the middle page foreign to the candidate; make both neighbors free.
    unsafe {
        boot::free_pages(address(base), 1).expect("scratch release failed");
        boot::free_pages(address(base + 8192), 1).expect("scratch release failed");
    }
    // No logging or pool allocation between creating the hole and the checks.
    let result = crate::deposit::claim_candidate(
        base,
        3,
        |phys| {
            boot::allocate_pages(AllocateType::Address(phys), MemoryType::LOADER_DATA, 1).is_ok()
        },
        |phys| unsafe { boot::free_pages(address(phys), 1) },
    )
    .expect("[BOOT-REGRESSIONS] rollback failed");
    assert_eq!(
        result,
        crate::deposit::ClaimOutcome::Rejected { at: base + 4096 }
    );
    let first = boot::allocate_pages(AllocateType::Address(base), MemoryType::LOADER_DATA, 1)
        .expect("[BOOT-REGRESSIONS] claimed prefix leaked");
    assert!(
        boot::allocate_pages(
            AllocateType::Address(base + 4096),
            MemoryType::LOADER_DATA,
            1
        )
        .is_err(),
        "[BOOT-REGRESSIONS] foreign page was freed"
    );
    let last = boot::allocate_pages(
        AllocateType::Address(base + 8192),
        MemoryType::LOADER_DATA,
        1,
    )
    .expect("[BOOT-REGRESSIONS] untouched suffix was claimed");
    unsafe {
        boot::free_pages(first, 1).expect("scratch cleanup failed");
        boot::free_pages(address(base + 4096), 1).expect("foreign fixture cleanup failed");
        boot::free_pages(last, 1).expect("scratch cleanup failed");
    }
    log::info!("[BOOT-REGRESSIONS] rollback PASS (real UEFI allocation)");
}
