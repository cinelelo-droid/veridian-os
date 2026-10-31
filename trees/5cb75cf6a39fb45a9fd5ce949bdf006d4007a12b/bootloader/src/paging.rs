//! # Page Table Setup for Bootloader
//!
//! Creates initial page tables: identity map (first 4 GiB) + Higher Half
//! mapping at 0xFFFFFFFF80000000 for the kernel. Uses 2 MiB huge pages.

use uefi::boot::{self, AllocateType, MemoryType};

const PRESENT: u64 = 1 << 0;
const WRITABLE: u64 = 1 << 1;
const HUGE_PAGE: u64 = 1 << 7;

const KERNEL_VIRT_BASE: u64 = 0xFFFF_FFFF_8000_0000;

/// S7a: boot page-table frames, stashed for the kernel reservation list.
/// Single-threaded UEFI pre-exit context only; drained exactly once by main.
pub static mut PT_FRAMES: [u64; 24] = [0; 24];
pub static mut PT_FRAME_COUNT: usize = 0;

fn alloc_page_table() -> u64 {
    let addr = boot::allocate_pages(AllocateType::AnyPages, MemoryType::LOADER_DATA, 1)
        .expect("[BOOT] Failed to allocate page table page");
    let phys = addr.as_ptr() as u64;
    unsafe {
        let frames = &raw mut PT_FRAMES;
        let count = &raw mut PT_FRAME_COUNT;
        if *count < (*frames).len() {
            (*frames)[*count] = phys;
            *count += 1;
        }
    }
    unsafe {
        core::ptr::write_bytes(phys as *mut u8, 0, 4096);
    }
    phys
}

unsafe fn table_at(phys: u64) -> &'static mut [u64; 512] {
    unsafe { &mut *(phys as *mut [u64; 512]) }
}

/// Set up initial page tables. Returns PML4 physical address.
///
/// Maps:
/// - Identity map: first 4 GiB (phys == virt) for bootloader transition
/// - Higher Half: KERNEL_VIRT_BASE → kernel_phys for kernel code/data
pub fn setup_page_tables(
    kernel_phys: u64,
    kernel_size: u64,
    _stack_phys: u64,
    stack_size: u64,
) -> u64 {
    let pml4_phys = alloc_page_table();
    let pml4 = unsafe { table_at(pml4_phys) };

    // Identity map first 4 GiB using 2 MiB huge pages
    let pdpt_identity = alloc_page_table();
    pml4[0] = pdpt_identity | PRESENT | WRITABLE;

    for pdpt_idx in 0..4u64 {
        let pd = alloc_page_table();
        let pdpt = unsafe { table_at(pdpt_identity) };
        pdpt[pdpt_idx as usize] = pd | PRESENT | WRITABLE;

        let pd_table = unsafe { table_at(pd) };
        for pd_idx in 0..512u64 {
            let phys_addr = (pdpt_idx * 512 + pd_idx) * (2 * 1024 * 1024);
            pd_table[pd_idx as usize] = phys_addr | PRESENT | WRITABLE | HUGE_PAGE;
        }
    }

    // Higher Half mapping for the kernel at KERNEL_VIRT_BASE → kernel_phys
    let pdpt_higher = alloc_page_table();
    pml4[511] = pdpt_higher | PRESENT | WRITABLE;

    let pdpt_higher_table = unsafe { table_at(pdpt_higher) };
    let pdpt_idx = ((KERNEL_VIRT_BASE >> 30) & 0x1FF) as usize;

    let pd_kernel = alloc_page_table();
    pdpt_higher_table[pdpt_idx] = pd_kernel | PRESENT | WRITABLE;

    // Align kernel_phys down to 2 MiB boundary for huge pages
    let kernel_phys_base = kernel_phys & !(2 * 1024 * 1024 - 1);

    let pd_kernel_table = unsafe { table_at(pd_kernel) };
    // Map enough 2 MiB pages to cover the kernel + extra space.
    //
    // kernel.bin is a FLAT binary (llvm-objcopy -O binary): the file —
    // and therefore `kernel_size` — carries .text/.rodata/.data only;
    // ALL of .bss lives in this trailing slack. LANE-06 grew .bss by
    // ~1.1 MiB (KERNEL_STACKS 256×256 KiB + 4 KiB guard bands per slot,
    // plus per-core IST/RSP0 bands), taking measured debug .bss to
    // ~65.3 MiB — the previous 64 MiB slack left < 0.5 MiB of margin and
    // an out-of-window bss tail would fault the _start zero-fill before
    // serial comes up. 96 MiB restores ~30 MiB of headroom; extra huge
    // entries cost nothing (one PD, capped at 512 = 1 GiB).
    let total_size = kernel_size + stack_size + 96 * 1024 * 1024;
    let num_huge_pages = (total_size + (2 * 1024 * 1024 - 1)) / (2 * 1024 * 1024);

    for i in 0..num_huge_pages.min(512) {
        let phys_addr = kernel_phys_base + i * 2 * 1024 * 1024;
        pd_kernel_table[i as usize] = phys_addr | PRESENT | WRITABLE | HUGE_PAGE;
    }

    // Also map stack area in higher half if it's outside the kernel region
    // (UEFI allocates stack at an arbitrary physical address)
    // Since identity map covers first 4 GiB, the stack is accessible via
    // its physical address. We don't need a separate higher half mapping
    // for the stack — the kernel will use the identity-mapped address.

    // Map additional 1 GiB at the next PDPT entry for kernel heap/data growth
    if pdpt_idx + 1 < 512 {
        let pd_extra = alloc_page_table();
        pdpt_higher_table[pdpt_idx + 1] = pd_extra | PRESENT | WRITABLE;
        let pd_extra_table = unsafe { table_at(pd_extra) };
        for i in 0..512u64 {
            let phys_addr = i * 2 * 1024 * 1024;
            pd_extra_table[i as usize] = phys_addr | PRESENT | WRITABLE | HUGE_PAGE;
        }
    }

    pml4_phys
}
