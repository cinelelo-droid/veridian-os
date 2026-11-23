//! # Page Table Setup for Bootloader
//!
//! Creates initial page tables: a non-executable identity data map (first
//! 4 GiB) plus the Higher Half mapping at 0xFFFFFFFF80000000 for the kernel.
//! Uses 2 MiB huge pages. The kernel image still has mixed code/data W+X
//! permissions until section-level remapping is implemented.

use crate::handoff::{HANDOFF_TRAMPOLINE_CODE, identity_4k_entry, identity_4k_location};
use uefi::boot::{self, AllocateType, MemoryType};
use veridian_shared::kernel_window::KernelWindow;

const PRESENT: u64 = 1 << 0;
const WRITABLE: u64 = 1 << 1;
const HUGE_PAGE: u64 = 1 << 7;
const NO_EXECUTE: u64 = 1 << 63;

const IA32_EFER: u32 = 0xC000_0080;
const EFER_NXE: u32 = 1 << 11;
const CPUID_NX_BIT: u32 = 1 << 20;

const KERNEL_VIRT_BASE: u64 = 0xFFFF_FFFF_8000_0000;

/// S7a: boot page-table frames, stashed for the kernel reservation list.
/// Single-threaded UEFI pre-exit context only; drained exactly once by main.
pub static mut PT_FRAMES: [u64; 24] = [0; 24];
pub static mut PT_FRAME_COUNT: usize = 0;
static mut HANDOFF_TRAMPOLINE_PHYS: u64 = 0;

pub fn handoff_trampoline() -> u64 {
    unsafe { HANDOFF_TRAMPOLINE_PHYS }
}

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

/// Enable EFER.NXE before publishing any NX page-table entries.
///
/// NX is mandatory for this hardened handoff. A CPU without NX is rejected
/// rather than silently falling back to executable identity data aliases.
pub fn enable_nx() {
    unsafe {
        let max_extended_leaf = core::arch::x86_64::__cpuid_count(0x8000_0000, 0).eax;
        assert!(
            max_extended_leaf >= 0x8000_0001,
            "[BOOT] CPUID extended leaf 0x80000001 unavailable; NX cannot be verified"
        );

        let extended_features = core::arch::x86_64::__cpuid_count(0x8000_0001, 0).edx;
        assert!(
            extended_features & CPUID_NX_BIT != 0,
            "[BOOT] CPU lacks NX; refusing an executable identity-map handoff"
        );

        let (mut efer_low, efer_high): (u32, u32);
        core::arch::asm!(
            "rdmsr",
            in("ecx") IA32_EFER,
            out("eax") efer_low,
            out("edx") efer_high,
            options(nostack),
        );
        efer_low |= EFER_NXE;
        core::arch::asm!(
            "wrmsr",
            in("ecx") IA32_EFER,
            in("eax") efer_low,
            in("edx") efer_high,
            options(nostack),
        );

        let (verified_low, _): (u32, u32);
        core::arch::asm!(
            "rdmsr",
            in("ecx") IA32_EFER,
            out("eax") verified_low,
            out("edx") _,
            options(nostack),
        );
        assert!(
            verified_low & EFER_NXE != 0,
            "[BOOT] EFER.NXE readback failed"
        );
    }
    log::info!("[BOOT] EFER.NXE enabled");
}

/// Set up initial page tables. Returns PML4 physical address.
///
/// Maps:
/// - Identity map: first 4 GiB (phys == virt), supervisor RW/NX, for boot data
/// - Higher Half: KERNEL_VIRT_BASE → kernel_phys for the mixed kernel image
///
/// The former second Higher Half PDPT entry aliased physical 0..1 GiB as RWX.
/// It had no in-tree consumer and is deliberately not recreated; the kernel's
/// direct physical map supersedes it.
pub fn setup_page_tables(kernel_phys: u64, window: KernelWindow) -> u64 {
    assert!(
        window.range_at(kernel_phys).is_some(),
        "invalid kernel window"
    );
    let pml4_phys = alloc_page_table();
    let pml4 = unsafe { table_at(pml4_phys) };

    let trampoline_phys = alloc_page_table();
    unsafe {
        core::ptr::copy_nonoverlapping(
            HANDOFF_TRAMPOLINE_CODE.as_ptr(),
            trampoline_phys as *mut u8,
            HANDOFF_TRAMPOLINE_CODE.len(),
        );
        HANDOFF_TRAMPOLINE_PHYS = trampoline_phys;
    }
    let (trampoline_pdpt, trampoline_pd, _) =
        identity_4k_location(trampoline_phys).expect("handoff trampoline outside identity map");

    // Identity map first 4 GiB using 2 MiB huge pages
    let pdpt_identity = alloc_page_table();
    pml4[0] = pdpt_identity | PRESENT | WRITABLE;

    for pdpt_idx in 0..4u64 {
        let pd = alloc_page_table();
        let pdpt = unsafe { table_at(pdpt_identity) };
        pdpt[pdpt_idx as usize] = pd | PRESENT | WRITABLE;

        let pd_table = unsafe { table_at(pd) };
        for pd_idx in 0..512u64 {
            if pdpt_idx == trampoline_pdpt as u64 && pd_idx == trampoline_pd as u64 {
                let pt = alloc_page_table();
                pd_table[pd_idx as usize] = pt | PRESENT | WRITABLE;
                let pt_table = unsafe { table_at(pt) };
                let region_phys = (pdpt_idx * 512 + pd_idx) * (2 * 1024 * 1024);
                for pt_idx in 0..512usize {
                    let phys = region_phys + pt_idx as u64 * 4096;
                    pt_table[pt_idx] = identity_4k_entry(phys, trampoline_phys);
                }
            } else {
                let phys_addr = (pdpt_idx * 512 + pd_idx) * (2 * 1024 * 1024);
                pd_table[pd_idx as usize] =
                    phys_addr | PRESENT | WRITABLE | HUGE_PAGE | NO_EXECUTE;
            }
        }
    }

    // Higher Half mapping for the kernel at KERNEL_VIRT_BASE → kernel_phys
    let pdpt_higher = alloc_page_table();
    pml4[511] = pdpt_higher | PRESENT | WRITABLE;

    let pdpt_higher_table = unsafe { table_at(pdpt_higher) };
    let pdpt_idx = ((KERNEL_VIRT_BASE >> 30) & 0x1FF) as usize;

    let pd_kernel = alloc_page_table();
    pdpt_higher_table[pdpt_idx] = pd_kernel | PRESENT | WRITABLE;

    let pd_kernel_table = unsafe { table_at(pd_kernel) };
    for i in 0..window.huge_page_count() {
        let phys_addr = kernel_phys + i as u64 * 2 * 1024 * 1024;
        pd_kernel_table[i] = phys_addr | PRESENT | WRITABLE | HUGE_PAGE;
    }

    // Also map stack area in higher half if it's outside the kernel region
    // (UEFI allocates stack at an arbitrary physical address)
    // Since identity map covers first 4 GiB, the stack is accessible via
    // its physical address. We don't need a separate higher half mapping
    // for the stack — the kernel will use the identity-mapped address.

    pml4_phys
}
