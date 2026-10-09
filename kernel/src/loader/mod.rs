//! # User Process Loader
//!
//! Handles loading user binaries into memory and configuring their TCBs.

pub mod elf;
pub mod inventory;
/// Pure inventory serialization core — `#[path]`-mounted by the
/// r01a-host harness, so it stays a private module here.
#[cfg(feature = "r02b-i1-logical-topology")]
mod inventory_fill;

use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, VirtAddr};
use crate::mm::vmm::{PageFlags, PageTableManager};
use crate::serial_println;

/// F-LO-1-3: the user-VA windows this loader owns — named here once so
/// the ELF reserved-window check derives from the same constants the
/// map legs below use (a second literal per window could drift).
///
/// Telemetry page VA mapped read-only into every new VSpace.
pub(crate) const TELEMETRY_USER_VA: u64 = 0x7FFF_FF00_0000;
/// Initramfs window base mapped into the roottask's VSpace.
pub(crate) const INITRAMFS_USER_VA: u64 = 0x6000_0000_0000;
/// Roottask thread stack tops — each reserves a `USER_STACK_PAGES`-deep
/// band below the top. Third top exists only under the SMP-migration
/// feature, matching the InitThreadIndices layout.
#[cfg(feature = "r01c2-smp-migration")]
pub(crate) const USER_STACK_TOPS: [u64; 3] =
    [0x7000_0000_0000, 0x7000_0001_0000, 0x7000_0002_0000];
#[cfg(not(feature = "r01c2-smp-migration"))]
pub(crate) const USER_STACK_TOPS: [u64; 2] = [0x7000_0000_0000, 0x7000_0001_0000];
/// Pages per roottask thread stack band.
pub(crate) const USER_STACK_PAGES: u64 = 4;

fn map_user_stack(
    vspace: &mut PageTableManager,
    stack_top: VirtAddr,
    stack_pages: usize,
    cache_color: Option<usize>,
) {
    let stack_flags = PageFlags::PRESENT
        | PageFlags::USER
        | PageFlags::WRITABLE
        | PageFlags::ACCESSED
        | PageFlags::NO_EXECUTE;

    for page_idx in 0..stack_pages {
        // Stack grows downward: if top is X, first mapped page is X - PAGE_SIZE.
        let offset = (page_idx as u64)
            .checked_add(1)
            .and_then(|v| v.checked_mul(PAGE_SIZE as u64))
            .expect("[LOADER] user stack offset overflow");
        let page_vaddr = stack_top
            .checked_sub(offset)
            .expect("[LOADER] user stack vaddr underflow");
        let frame = crate::mm::pmm::PMM
            .lock()
            .allocate_with_color(0, cache_color)
            .expect("Failed to allocate user stack frame");

        let frame_ptr = frame
            .as_u64()
            .checked_add(DIRECT_MAP_OFFSET)
            .expect("[LOADER] user stack frame direct-map overflow")
            as *mut u8;
        // SAFETY: `frame_ptr` names the window/frame mapped or bounded above.
        unsafe {
            core::ptr::write_bytes(frame_ptr, 0, PAGE_SIZE as usize);
        }

        vspace
            .map_page(page_vaddr, frame, stack_flags)
            .expect("Failed to map user stack page");
    }
}

#[cfg(feature = "r01c2-smp-migration")]
pub type InitThreadIndices = [usize; 3];
#[cfg(not(feature = "r01c2-smp-migration"))]
pub type InitThreadIndices = [usize; 2];

/// Spawn a new user process from an ELF binary in memory.
pub fn spawn_user_process(
    elf_data: &[u8],
    cache_color: Option<usize>,
    initramfs_info: Option<(u64, u64)>,
) -> InitThreadIndices {
    serial_println!("[LOADER] Spawning new user process...");
    #[cfg(feature = "r01c1-diagnose")]
    serial_println!("[R01C1] loader entered");

    // Create a new PML4 for the VSpace
    let pml4_frame = crate::mm::pmm::PMM
        .lock()
        .allocate_with_color(0, cache_color)
        .expect("Failed to allocate PML4 for new process");

    // Zero the PML4
    let direct_pml4 = pml4_frame
        .as_u64()
        .checked_add(crate::mm::address::DIRECT_MAP_OFFSET)
        .expect("[LOADER] PML4 direct-map overflow")
        as *mut u8;
    // SAFETY: `direct_pml4` names the window/frame mapped or bounded above.
    unsafe {
        core::ptr::write_bytes(direct_pml4, 0, PAGE_SIZE as usize);
    }

    // Initialize VSpace by mapping the kernel half (upper 256 entries) from the kernel's PML4
    let current_pml4 = crate::mm::vmm::active_pml4();
    let current_pml4_direct = current_pml4
        .as_u64()
        .checked_add(crate::mm::address::DIRECT_MAP_OFFSET)
        .expect("[LOADER] current PML4 direct-map overflow")
        as *mut u8;

    // Copy the top half of the PML4 (entries 256-511)
    #[cfg(feature = "r01c1-diagnose")]
    serial_println!("[R01C1] pml4 copy begin");
    // SAFETY: `src` names the window/frame mapped or bounded above.
    unsafe {
        let src = current_pml4_direct.add(256 * 8) as *const u64;
        let dst = direct_pml4.add(256 * 8) as *mut u64;
        core::ptr::copy_nonoverlapping(src, dst, 256);
    }
    #[cfg(feature = "r01c1-diagnose")]
    serial_println!("[R01C1] pml4 copy passed");

    // Load the ELF binary into the new VSpace
    #[cfg(feature = "r01c1-diagnose")]
    serial_println!("[R01C1] elf load begin");
    let entry_point =
        // initramfs_size flows through so the ELF can refuse any
        // PT_LOAD colliding with the window this same function maps
        // after the load (F-LO-1-3).
        elf::load_elf(
            elf_data,
            pml4_frame,
            cache_color,
            initramfs_info.map(|(_, size)| size).unwrap_or(0),
        )
        .expect("Failed to load ELF binary");
    #[cfg(feature = "r01c1-diagnose")]
    serial_println!("[R01C1] elf load passed");

    let mut vspace = PageTableManager::new_for_process(pml4_frame);

    // Map telemetry page read-only for user-space at TELEMETRY_USER_VA.
    // a-wave5-corr / n-WAVE5-4: F-MM-1-4 parity — the read-only
    // telemetry page must never be executable in ANY vspace; init's
    // own loader map carried PRESENT|USER while create_new_vspace's
    // arm (vmm.rs) already armed NO_EXECUTE.
    // SAFETY: the static is written once during init before concurrent readers run.
    let telemetry_phys = unsafe { crate::syscall::TELEMETRY_PHYS_FRAME };
    let telemetry_user_va = TELEMETRY_USER_VA;
    let pte_flags =
        PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE;
    vspace
        .map_page(
            VirtAddr(telemetry_user_va),
            crate::mm::address::PhysAddr::new(telemetry_phys),
            pte_flags,
        )
        .expect("Failed to map telemetry page");
    serial_println!(
        "[LOADER] Telemetry page mapped at virtual {:#x}",
        telemetry_user_va
    );

    // R0.8 §3.2 (Phase 24.5a): publish the claimable platform inventory
    // to the SystemManager — a read-only page at INVENTORY_MAP_VADDR,
    // serialized from the boot-frozen authored tree. No query syscall.
    inventory::publish(&mut vspace);

    let stack_tops = USER_STACK_TOPS.map(VirtAddr);
    for &stack_top in &stack_tops {
        map_user_stack(&mut vspace, stack_top, USER_STACK_PAGES as usize, cache_color);
        serial_println!("[LOADER] User stack allocated at {:#x}", stack_top.0);
    }

    // Map the initramfs if present
    let mut initramfs_user_va = 0;
    let mut initramfs_size = 0;
    if let Some((phys_start, size)) = initramfs_info {
        // F-LD-1: `initramfs_size` is BootInfo-declared — a
        // device-supplied length must never wrap the page-count
        // arithmetic nor shape an unbounded panic-on-error map loop.
        // The window is validated once, up front: checked arithmetic
        // for the page-rounded extent, a page-aligned phys base, a
        // non-wrapping phys range inside the architected width (else
        // `PhysAddr::new` truncates into an alias), and a VA end at or
        // below the first loader-reserved band above the window (the
        // user stacks) so the map can never clobber a sibling window.
        // A refused window exports 0/0 — the absent-initramfs shape —
        // rather than panicking on a cross-boundary value, and a map
        // that fails half-way rolls its pages back to the same shape.
        let window_top = USER_STACK_TOPS[0] - USER_STACK_PAGES * PAGE_SIZE;
        let honest_len = (|| {
            if size == 0 || phys_start % PAGE_SIZE != 0 {
                return None;
            }
            let len = size.checked_add(PAGE_SIZE - 1)? / PAGE_SIZE * PAGE_SIZE;
            let phys_end = phys_start.checked_add(len)?;
            let va_end = INITRAMFS_USER_VA.checked_add(len)?;
            if phys_end <= (1u64 << 52) && va_end <= window_top {
                Some(len)
            } else {
                None
            }
        })();
        match honest_len {
            Some(map_len) => {
                // Map as Read-Only for user.
                // F-LD-2: read-only user data is NX under the tree's
                // own n-WAVE5-4 convention — the telemetry arm above
                // carries the same shape; an initramfs tar page is
                // data, never code.
                let tar_flags =
                    PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE;
                let pages = map_len / PAGE_SIZE;
                let mut mapped = 0u64;
                while mapped < pages {
                    if vspace
                        .map_page(
                            VirtAddr(INITRAMFS_USER_VA + mapped * PAGE_SIZE),
                            crate::mm::address::PhysAddr::new(
                                phys_start + mapped * PAGE_SIZE,
                            ),
                            tar_flags,
                        )
                        .is_err()
                    {
                        break;
                    }
                    mapped += 1;
                }
                if mapped == pages {
                    initramfs_user_va = INITRAMFS_USER_VA;
                    initramfs_size = size;
                    serial_println!(
                        "[LOADER] Initramfs mapped at virtual {:#x} ({} bytes)",
                        initramfs_user_va,
                        size
                    );
                } else {
                    // A half-mapped archive exported to init is worse
                    // than a refused one — roll the partial window
                    // back to the absent shape.
                    for i in 0..mapped {
                        let _ = vspace
                            .unmap_page(VirtAddr(INITRAMFS_USER_VA + i * PAGE_SIZE));
                    }
                    serial_println!(
                        "[LOADER] Initramfs map failed at page {} of {} -- window refused",
                        mapped,
                        pages
                    );
                }
            }
            None => {
                serial_println!(
                    "[LOADER] Refusing initramfs window: phys {:#x} size {:#x} out of bounds",
                    phys_start,
                    size
                );
            }
        }
    }

    serial_println!("[LOADER] User entry point: {:#x}", entry_point);

    // ADR-0005: the directly-loaded system process (init) is the system
    // capability manager and receives the SystemManager bootstrap profile.
    // Any other direct load must use Minimal.
    let cspace_root =
        crate::cap::space::create_root_cspace(crate::cap::space::RootCspaceProfile::SystemManager)
            .expect("Failed to create process CSpace root");

    // F-MEM-1-1: the roottask VSpace is hand-built here (raw PMM + PML4
    // copy), so it predates the registry — register it like every other
    // live VSpace. Without this the stored-root doors' tri-state consult
    // sees its root as NeverRegistered and fail-closed refuses init's own
    // mapping-record doors (scratch-frame map/unmap during agent spawn).
    // F-MEM-REV-1-1/-4: the hand-built root predates generation minting —
    // passing 0 mints a fresh birth generation for the record; a
    // tombstone naming an equal-or-newer incarnation still refuses it.
    crate::mm::vmm::register_vspace_record(pml4_frame, cspace_root.object_handle(), 0);

    // Add threads to scheduler.
    #[cfg(feature = "r01c2-smp-migration")]
    let mut thread_indices: InitThreadIndices = [0usize; 3];
    #[cfg(not(feature = "r01c2-smp-migration"))]
    let mut thread_indices: InitThreadIndices = [0usize; 2];
    for (i, &stack_top) in stack_tops.iter().enumerate() {
        let (thread_name, thread_role) = if i == 0 {
            #[cfg(feature = "r01b-runtime-ipc")]
            {
                ("init-r01b3", 3u64)
            }
            #[cfg(not(feature = "r01b-runtime-ipc"))]
            {
                ("init-tx", 1u64)
            }
        } else if i == 1 {
            ("init-rx", 0u64)
        } else {
            ("init-r01c2-worker", 2u64)
        };
        let thread_idx = crate::sched::scheduler::create_user_thread(
            thread_name,
            128,
            entry_point,
            stack_top.0 - 8, // ABI expects RSP % 16 == 8 on function entry (simulating a pushed return address)
            pml4_frame,
            initramfs_user_va, // RDI
            initramfs_size,    // RSI
            thread_role,
            cspace_root.clone(),
        )
        .expect("[LOADER] init thread slot exhausted at boot (MAX_THREADS=256)");
        thread_indices[i] = thread_idx;
    }

    serial_println!("[LOADER] Process spawned and scheduled");
    thread_indices
}
