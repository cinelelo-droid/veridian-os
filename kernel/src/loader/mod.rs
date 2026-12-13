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

    // Lane 3 Wave-9 spawn admission (fail-closed, before ANY allocation):
    // pure-parse the ELF entry + executable PT_LOAD windows and validate
    // entry shape/coverage. Previously the entry was only checked
    // `< 2^63` after mapping. Arg-block evidence does not exist at this
    // door (initramfs address/size scalars in rdi/rsi); see the
    // sched::spawn module docs for the residual gap.
    let (admission_entry, exec_windows, exec_window_count) =
        crate::sched::spawn::elf_entry_and_exec_windows(elf_data)
            .expect("[LOADER] malformed ELF; spawn admission refused");
    if let Err(err) = crate::sched::spawn::validate_entry_mapped(
        admission_entry,
        &exec_windows[..exec_window_count],
    ) {
        panic!("[LOADER] spawn admission rejected: {}", err.reason());
    }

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
    assert_eq!(entry_point, admission_entry, "[LOADER] ELF entry changed between admission parse and load");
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

    // Wave47 (Lane 6): init threads get 256 KiB stacks, tops spaced
    // 1 MiB apart. The old 4-page (16 KiB) stacks overflowed in
    // boot_vfs_server (release TCG boot: sender page-faulted below
    // its 0x7000_0000_0000 top while constructing the VFS server).
    // The scratch page init maps at 0x7000_0000_0000 stays clear:
    // above the first stack, below the second stack bottom
    // (top + 1 MiB - 256 KiB).
    const INIT_STACK_PAGES: usize = 64;
    #[cfg(feature = "r01c2-smp-migration")]
    let stack_tops = [
        VirtAddr(0x7000_0000_0000),
        VirtAddr(0x7000_0010_0000),
        VirtAddr(0x7000_0020_0000),
    ];
    #[cfg(not(feature = "r01c2-smp-migration"))]
    let stack_tops = [VirtAddr(0x7000_0000_0000), VirtAddr(0x7000_0010_0000)];
    for &stack_top in &stack_tops {
        map_user_stack(&mut vspace, stack_top, INIT_STACK_PAGES, cache_color);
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

    // Lane 3 Wave-9: the SystemManager root is init's initial capability
    // set (single entry). Validate before any thread is created from it.
    if let Err(err) = crate::sched::spawn::validate_caps(core::slice::from_ref(&cspace_root)) {
        panic!("[LOADER] spawn admission rejected: {}", err.reason());
    }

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
