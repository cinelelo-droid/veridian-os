<<<<<<< HEAD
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
) -> Result<(), &'static str> {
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
            .ok_or("[LOADER] user stack offset overflow")?;
        let page_vaddr = stack_top
            .checked_sub(offset)
            .ok_or("[LOADER] user stack vaddr underflow")?;
        let Some(frame) = crate::mm::pmm::PMM
            .lock()
            .allocate_with_color(0, cache_color)
        else {
            return Err("[LOADER] user stack frame allocation failed");
        };

        let Some(frame_ptr) = frame
            .as_u64()
            .checked_add(DIRECT_MAP_OFFSET)
            .map(|v| v as *mut u8)
        else {
            let _ = crate::mm::pmm::PMM.lock().free(frame, 0);
            return Err("[LOADER] user stack frame direct-map overflow");
        };
        // SAFETY: `frame_ptr` names the window/frame mapped or bounded above.
        unsafe {
            core::ptr::write_bytes(frame_ptr, 0, PAGE_SIZE as usize);
        }

        if vspace.map_page(page_vaddr, frame, stack_flags).is_err() {
            let _ = crate::mm::pmm::PMM.lock().free(frame, 0);
            return Err("[LOADER] user stack page map failed");
        }
    }
    Ok(())
}

#[cfg(feature = "r01c2-smp-migration")]
pub type InitThreadIndices = [usize; 3];
#[cfg(not(feature = "r01c2-smp-migration"))]
pub type InitThreadIndices = [usize; 2];

/// F-LS-4: transaction-complete unwind for a mid-spawn failure -- the
/// mirror of `unwind_spawn` in component/consumer.rs. Ordering follows
/// the SYS_PROCESS_EXIT contract the component teardown documents:
/// delete the already-created threads first (their TCBs still name a
/// live vspace record), then destroy the SystemManager CSpace root if
/// it was minted, then `destroy_vspace` frees the hand-built PML4 by
/// incarnation -- its user-half walk (entries 0..256) reclaims every
/// stack, ELF and inventory mapping table, the telemetry frame is
/// kernel-owned and skipped, and the shared kernel half is never
/// touched. Every teardown door is `let _ =`: the unwind never masks
/// the `Err` already in flight.

/// F-LD2-1 + F-LD2-3 (corr-w25-ld2-bootinfo): provenance gate for a
/// physical window a boot boundary is about to alias into a user
/// vspace or parse through the direct map as a boot-delivered
/// ramdisk. `(decl_start, decl_size)` is the BootInfo-declared
/// `(start, size)` pair for the archive the window claims to be;
/// `[win_start, win_start + win_len)` is the extent the caller will
/// actually touch. The gate requires, failing closed:
///
///   * the declared pair is non-empty and non-wrapping, and the
///     window sits inside the declared page span -- never outside
///     the BootInfo-declared archive region;
///   * the whole declared page span is covered by the bootloader's
///     explicit `reserved_ranges` inventory -- its own allocation
///     journal, so the frames are boot-chain-owned, not
///     PMM-managed and not kernel-resident;
///   * the declared span is disjoint from the declared kernel-image
///     span -- a window naming kernel-resident frames is refused
///     even under a forged journal entry;
///   * no frame of the declared page span still sits on a PMM free
///     list -- an under-reserved declared span would leave pool
///     frames inside the alias, and their later contents would
///     leak through it.
///
/// Returns the window's checked direct-map base on success; `None`
/// on any refusal (callers degrade to their absent-archive arm --
/// never a panic on BootInfo geometry).
pub fn declared_ramdisk_window_base(
    decl_start: u64,
    decl_size: u64,
    win_start: u64,
    win_len: u64,
) -> Option<u64> {
    if decl_size == 0 || win_len == 0 {
        return None;
    }
    let decl_len = decl_size.checked_add(PAGE_SIZE - 1)? / PAGE_SIZE * PAGE_SIZE;
    let decl_end = decl_start.checked_add(decl_len)?;
    let win_end = win_start.checked_add(win_len)?;
    if win_start < decl_start || win_end > decl_end {
        return None;
    }
    // BOOT_INFO is the boot-frozen handoff published once during mm
    // init -- read-only here, same access shape `map_hpet_mmio_pages`
    // and `boot_resource_hints` already carry.
    let boot = unsafe { crate::BOOT_INFO }?;
    // Union-coverage walk over the bootloader's explicit reservation
    // journal: every byte of the declared page span must sit inside
    // some `reserved_ranges` entry (adjacent entries chain).
    let n = (boot.reserved_count as usize).min(boot.reserved_ranges.len());
    let mut covered = decl_start;
    while covered < decl_end {
        let mut next = covered;
        for &(s, e) in &boot.reserved_ranges[..n] {
            if s <= covered && e > next {
                next = e;
            }
        }
        if next == covered {
            return None;
        }
        covered = next;
    }
    if let Some(kend) = boot.kernel_phys_start.checked_add(boot.kernel_size) {
        if decl_start < kend && boot.kernel_phys_start < decl_end {
            return None;
        }
    }
    if crate::mm::pmm::PMM
        .lock()
        .free_list_overlaps(decl_start, decl_len)
    {
        return None;
    }
    win_start.checked_add(DIRECT_MAP_OFFSET)
}

fn unwind_init_spawn(
    pml4_frame: crate::mm::address::PhysAddr,
    vspace_generation: u64,
    threads: &[usize],
    cspace_root: Option<crate::cap::capability::ObjectHandle>,
) {
    for &idx in threads {
        let _ = crate::sched::scheduler::delete_thread(idx, None);
    }
    if let Some(handle) = cspace_root {
        let _ = crate::cap::space::destroy_cspace_handle(handle);
    }
    let _ = crate::mm::vmm::destroy_vspace(pml4_frame, vspace_generation);
}

/// Spawn a new user process from an ELF binary in memory.
///
/// F-LS-4: transaction-complete error path. Every mid-spawn failure
/// unwinds the half-armed vspace/CSpace/threads via
/// `unwind_init_spawn` and reports `Err(&'static str)`; the sole
/// caller in `main.rs` holds the single documented commit point that
/// turns the honest error into the boot-time panic (F-LD-5
/// convention).
pub fn spawn_user_process(
    elf_data: &[u8],
    cache_color: Option<usize>,
    initramfs_info: Option<(u64, u64)>,
) -> Result<InitThreadIndices, &'static str> {
    serial_println!("[LOADER] Spawning new user process...");
    #[cfg(feature = "r01c1-diagnose")]
    serial_println!("[R01C1] loader entered");

    // Create a new PML4 for the VSpace
    let Some(pml4_frame) = crate::mm::pmm::PMM
        .lock()
        .allocate_with_color(0, cache_color)
    else {
        return Err("[LOADER] PML4 allocation failed");
    };

    // Zero the PML4
    let Some(direct_pml4) = pml4_frame
        .as_u64()
        .checked_add(crate::mm::address::DIRECT_MAP_OFFSET)
        .map(|v| v as *mut u8)
    else {
        let _ = crate::mm::pmm::PMM.lock().free(pml4_frame, 0);
        return Err("[LOADER] PML4 direct-map overflow");
    };
    // SAFETY: `direct_pml4` names the window/frame mapped or bounded above.
    unsafe {
        core::ptr::write_bytes(direct_pml4, 0, PAGE_SIZE as usize);
    }

    // Initialize VSpace by mapping the kernel half (upper 256 entries) from the kernel's PML4
    let current_pml4 = crate::mm::vmm::active_pml4();
    let Some(current_pml4_direct) = current_pml4
        .as_u64()
        .checked_add(crate::mm::address::DIRECT_MAP_OFFSET)
        .map(|v| v as *mut u8)
    else {
        let _ = crate::mm::pmm::PMM.lock().free(pml4_frame, 0);
        return Err("[LOADER] current PML4 direct-map overflow");
    };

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

    // ADR-0005: the directly-loaded system process (init) is the system
    // capability manager and receives the SystemManager bootstrap profile.
    // Any other direct load must use Minimal.
    // F-LS-4 ordering: the root mints before any user-half mapping so
    // the registered record below can carry it and every later failure
    // arm tears down by incarnation through unwind_init_spawn.
    let cspace_root = match crate::cap::space::create_root_cspace(
        crate::cap::space::RootCspaceProfile::SystemManager,
    ) {
        Ok(root) => root,
        Err(_) => {
            let _ = crate::mm::pmm::PMM.lock().free(pml4_frame, 0);
            return Err("[LOADER] process CSpace root creation failed");
        }
    };

    // F-MEM-1-1: the roottask VSpace is hand-built here (raw PMM + PML4
    // copy), so it predates the registry — register it like every other
    // live VSpace. Without this the stored-root doors' tri-state consult
    // sees its root as NeverRegistered and fail-closed refuses init's own
    // mapping-record doors (scratch-frame map/unmap during agent spawn).
    // F-MEM-REV-1-1/-4: the hand-built root predates generation minting —
    // passing 0 mints a fresh birth generation for the record; a
    // tombstone naming an equal-or-newer incarnation still refuses it.
    // F-LS-3: the return is checked like the component path — a refused
    // registration is not discarded into a silent NeverRegistered.
    // F-LS-4 ordering: the record lands before the first user-half map,
    // so every arm past this point unwinds by incarnation.
    let Some(vspace_generation) = crate::mm::vmm::register_vspace_record(
        pml4_frame,
        cspace_root.object_handle(),
        0,
    ) else {
        // No record exists, so destroy_vspace's incarnation gate
        // refuses it -- the user half is still empty; the CSpace and
        // the PML4 frame release directly.
        let _ = crate::cap::space::destroy_cspace_handle(cspace_root.object_handle());
        let _ = crate::mm::pmm::PMM.lock().free(pml4_frame, 0);
        return Err("[LOADER] vspace record registration refused");
    };

    // Load the ELF binary into the new VSpace
    #[cfg(feature = "r01c1-diagnose")]
    serial_println!("[R01C1] elf load begin");
    let entry_point =
        // initramfs_size flows through so the ELF can refuse any
        // PT_LOAD colliding with the window this same function maps
        // after the load (F-LO-1-3).
        match elf::load_elf(
            elf_data,
            pml4_frame,
            cache_color,
            initramfs_info.map(|(_, size)| size).unwrap_or(0),
        ) {
        Some(entry) => entry,
        None => {
            // Whatever the ELF load mapped lives in the hand-built
            // user-half tables; destroy_vspace reclaims them.
            unwind_init_spawn(
                pml4_frame,
                vspace_generation,
                &[],
                Some(cspace_root.object_handle()),
            );
            return Err("[LOADER] ELF load failed");
        }
    };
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
    if vspace
        .map_page(
            VirtAddr(telemetry_user_va),
            crate::mm::address::PhysAddr::new(telemetry_phys),
            pte_flags,
        )
        .is_err()
    {
        unwind_init_spawn(
            pml4_frame,
            vspace_generation,
            &[],
            Some(cspace_root.object_handle()),
        );
        return Err("[LOADER] telemetry page map failed");
    }
    serial_println!(
        "[LOADER] Telemetry page mapped at virtual {:#x}",
        telemetry_user_va
    );

    // R0.8 §3.2 (Phase 24.5a): publish the claimable platform inventory
    // to the SystemManager — a read-only page at INVENTORY_MAP_VADDR,
    // serialized from the boot-frozen authored tree. No query syscall.
    if let Err(err) = inventory::publish(&mut vspace) {
        unwind_init_spawn(
            pml4_frame,
            vspace_generation,
            &[],
            Some(cspace_root.object_handle()),
        );
        return Err(err);
    }

    let stack_tops = USER_STACK_TOPS.map(VirtAddr);
    for &stack_top in &stack_tops {
        if let Err(err) = map_user_stack(
            &mut vspace,
            stack_top,
            USER_STACK_PAGES as usize,
            cache_color,
        ) {
            unwind_init_spawn(
                pml4_frame,
                vspace_generation,
                &[],
                Some(cspace_root.object_handle()),
            );
            return Err(err);
        }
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
            if !(phys_end <= (1u64 << 52) && va_end <= window_top) {
                return None;
            }
            // F-LD2-1 (corr-w25-ld2-bootinfo): provenance -- the window
            // must name the BootInfo-declared initramfs archive itself:
            // inside the declared page span, inside the bootloader's
            // explicit reserved_ranges inventory, disjoint from the
            // declared kernel image, and disjoint from every frame the
            // PMM free pool can still issue. A BootInfo-declared phys
            // range overlapping PMM-managed or kernel-resident memory
            // is refused the same absent-initramfs shape as a malformed
            // one rather than installed PRESENT|USER|NO_EXECUTE into
            // the SystemManager vspace.
            let (decl_start, decl_size) = (unsafe { crate::BOOT_INFO })
                .and_then(|b| b.initramfs_start.zip(b.initramfs_size))?;
            declared_ramdisk_window_base(decl_start, decl_size, phys_start, len).map(|_| len)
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
                        // F-VSM-REV-2 (corr-w25-fix-vspace-memory-rev):
                        // no silent `let _ =` -- name the frame + error,
                        // re-drive the acknowledged shootdown once; a
                        // persistent wedge stays mapped-and-loud.
                        let rv = INITRAMFS_USER_VA + i * PAGE_SIZE;
                        match vspace.unmap_page(VirtAddr(rv)) {
                            Ok(_) => {}
                            Err(crate::mm::vmm::UnmapError::ShootdownFailed(phys, e)) => {
                                let retry = PageTableManager::retry_vspace_shootdown(
                                    pml4_frame,
                                    VirtAddr(rv),
                                );
                                serial_println!(
                                    "[LOADER] initramfs rollback: frame {:#x} at {:#x} shootdown failed ({:?}); retry {}",
                                    phys.as_u64(),
                                    rv,
                                    e,
                                    if retry.is_ok() {
                                        "acked"
                                    } else {
                                        "failed -- stays mapped, never freed"
                                    }
                                );
                            }
                            Err(err) => {
                                serial_println!(
                                    "[LOADER] initramfs rollback: unmap at {:#x} failed ({:?})",
                                    rv,
                                    err
                                );
                            }
                        }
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
        let Some(thread_idx) = crate::sched::scheduler::create_user_thread(
            thread_name,
            128,
            entry_point,
            stack_top.0 - 8, // ABI expects RSP % 16 == 8 on function entry (simulating a pushed return address)
            pml4_frame,
            initramfs_user_va, // RDI
            initramfs_size,    // RSI
            thread_role,
            cspace_root.clone(),
        ) else {
            unwind_init_spawn(
                pml4_frame,
                vspace_generation,
                &thread_indices[..i],
                Some(cspace_root.object_handle()),
            );
            return Err("[LOADER] init thread creation failed");
        };
        thread_indices[i] = thread_idx;
    }

    serial_println!("[LOADER] Process spawned and scheduled");
    Ok(thread_indices)
}
=======
//! # User Process Loader
//!
//! Handles loading user binaries into memory and configuring their TCBs.

pub mod elf;

use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, VirtAddr};
use crate::mm::vmm::{PageFlags, PageTableManager};
use crate::serial_println;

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
        elf::load_elf(elf_data, pml4_frame, cache_color).expect("Failed to load ELF binary");
    #[cfg(feature = "r01c1-diagnose")]
    serial_println!("[R01C1] elf load passed");

    let mut vspace = PageTableManager::new_for_process(pml4_frame);

    // Map telemetry page read-only for user-space at 0x7FFF_FF00_0000
    let telemetry_phys = unsafe { crate::syscall::TELEMETRY_PHYS_FRAME };
    let telemetry_user_va = 0x7FFF_FF00_0000u64;
    let pte_flags = PageFlags::PRESENT | PageFlags::USER;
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

    if !crate::mm::vmm::register_vspace_root(pml4_frame) {
        panic!("[LOADER] VSpace registry full; refusing an untracked process root");
    }

    #[cfg(feature = "r01c2-smp-migration")]
    let stack_tops = [
        VirtAddr(0x7000_0000_0000),
        VirtAddr(0x7000_0001_0000),
        VirtAddr(0x7000_0002_0000),
    ];
    #[cfg(not(feature = "r01c2-smp-migration"))]
    let stack_tops = [VirtAddr(0x7000_0000_0000), VirtAddr(0x7000_0001_0000)];
    for &stack_top in &stack_tops {
        map_user_stack(&mut vspace, stack_top, 4, cache_color);
        serial_println!("[LOADER] User stack allocated at {:#x}", stack_top.0);
    }

    // Map the initramfs if present
    let mut initramfs_user_va = 0;
    let mut initramfs_size = 0;
    if let Some((phys_start, size)) = initramfs_info {
        initramfs_user_va = 0x6000_0000_0000;
        initramfs_size = size;
        let pages = (size as usize + PAGE_SIZE as usize - 1) / PAGE_SIZE as usize;
        let mut current_phys = phys_start;
        let mut current_va = initramfs_user_va;

        // Map as Read-Only for user
        let tar_flags = PageFlags::PRESENT | PageFlags::USER;

        for _ in 0..pages {
            vspace
                .map_page(
                    VirtAddr(current_va),
                    crate::mm::address::PhysAddr::new(current_phys),
                    tar_flags,
                )
                .expect("Failed to map initramfs page");
            current_phys = current_phys
                .checked_add(PAGE_SIZE)
                .expect("[LOADER] initramfs physical address overflow");
            current_va = current_va
                .checked_add(PAGE_SIZE)
                .expect("[LOADER] initramfs virtual address overflow");
        }
        serial_println!(
            "[LOADER] Initramfs mapped at virtual {:#x} ({} bytes)",
            initramfs_user_va,
            size
        );
    }

    serial_println!("[LOADER] User entry point: {:#x}", entry_point);

    // ADR-0005: the directly-loaded system process (init) is the system
    // capability manager and receives the SystemManager bootstrap profile.
    // Any other direct load must use Minimal.
    let cspace_root =
        crate::cap::space::create_root_cspace(crate::cap::space::RootCspaceProfile::SystemManager)
            .expect("Failed to create process CSpace root");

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
        .expect("[LOADER] failed to create init thread while VSpace is alive");
        thread_indices[i] = thread_idx;
    }

    serial_println!("[LOADER] Process spawned and scheduled");
    thread_indices
}
>>>>>>> origin/solo-integration
