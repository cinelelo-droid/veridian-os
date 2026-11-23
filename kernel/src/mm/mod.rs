//! # Memory Management Subsystem
//!
//! Provides physical and virtual memory management for the kernel.
//!
//! ## Components
//!
//! - [`address`] — Type-safe `PhysAddr` and `VirtAddr` wrappers
//! - [`frame`] — `PhysFrame` abstraction and `FrameAllocator` trait
//! - [`pmm`] — Physical Memory Manager (Buddy Allocator, orders 0–10)
//! - [`vmm`] — Virtual Memory Manager (4-level paging, W^X, Direct Physical Map)
//!
//! ## Initialization Order
//!
//! 1. VMM reads current CR3 (page tables from bootloader)
//! 2. PMM initializes from UEFI memory map (uses identity mapping for free list access)
//! 3. VMM sets up Direct Physical Map (maps all RAM at 0xFFFF_8000_0000_0000)
//! 4. Self-tests verify everything works

pub mod address;
mod boot_paging;
pub mod frame;
// pub mod heap;
pub mod pmm;
pub mod tlb;
pub mod tlb_protocol;
pub mod tlb_targets;
pub mod user_range;
pub mod usercopy;
pub mod vmm;

use veridian_shared::BootInfo;

/// Initialize the memory management subsystem.
///
/// Must be called after architecture init (GDT/IDT) but before any
/// code that needs dynamic memory allocation.
pub fn init(boot_info: &'static BootInfo) {
    crate::kprintln!("[KERN] Initializing memory management...");

    // Step 1: Initialize VMM with current page tables (set up by bootloader)
    {
        let mut vmm = vmm::VMM.lock();
        vmm.init_from_current();
        #[cfg(feature = "r02b-i1-logical-topology")]
        tlb::register_online_cpu(
            crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::BSP,
            vmm::active_pml4(),
        )
        .expect("BSP must fit the fixed TLB CPU topology");
        #[cfg(feature = "r02b-i1-logical-topology")]
        crate::serial_println!("[R02BI1] TLB logical targeting validated logical_id=0");
        #[cfg(not(feature = "r02b-i1-logical-topology"))]
        tlb::register_online_cpu(0, vmm::active_pml4())
            .expect("BSP must fit the fixed TLB CPU topology");
    }

    // Step 2: Calculate total physical memory from the memory map
    let total_physical = calculate_total_physical(boot_info);
    crate::serial_println!(
        "[MM] Total physical address space: {} MiB",
        total_physical / (1024 * 1024)
    );

    // Step 3: Initialize PMM (Buddy Allocator) from UEFI memory map
    // At this point, free list metadata is accessed via identity mapping
    // (first 4 GiB mapped by bootloader)
    {
        let mut pmm = pmm::PMM.lock();
        // S7a: reserve EVERY bootloader allocation — explicit BootInfo
        // reserved ranges (boot PTs, BootInfo frame, exit-map buffer, stack,
        // initrd, initramfs) plus the stack/initrd/initramfs fields. The PMM
        // additionally subtracts all non-Usable map labels (defense in depth)
        // and self-verifies its free lists against every reserved range.
        let stack_top = boot_info.kernel_stack_top;
        let stack_size = boot_info.kernel_stack_size;
        let mut reserved: [(u64, u64); 32] = [(0, 0); 32];
        let mut rc = 0usize;
        let window = veridian_shared::kernel_window::KernelWindow::for_image(boot_info.kernel_size)
            .expect("invalid kernel image size");
        let kernel_range = window
            .range_at(boot_info.kernel_phys_start)
            .expect("invalid kernel physical window");
        unsafe extern "C" {
            static __kernel_end: u8;
        }
        let linked_size = (core::ptr::addr_of!(__kernel_end) as u64)
            .checked_sub(boot_info.kernel_virt_start)
            .expect("invalid kernel virtual base");
        assert!(
            linked_size <= window.byte_len(),
            "kernel exceeds claimed boot window"
        );
        reserved[rc] = kernel_range;
        rc += 1;
        crate::serial_println!(
            "[PMM init] kernel window: {:#x}..{:#x}",
            kernel_range.0,
            kernel_range.1
        );
        let stack_base = stack_top.saturating_sub(stack_size);
        reserved[rc] = (stack_base, stack_top);
        rc += 1;
        if let (Some(s), Some(sz)) = (boot_info.initrd_start, boot_info.initrd_size) {
            reserved[rc] = (s, s + sz);
            rc += 1;
        }
        if let (Some(s), Some(sz)) = (boot_info.initramfs_start, boot_info.initramfs_size) {
            reserved[rc] = (s, s + sz);
            rc += 1;
        }
        for i in 0..boot_info.reserved_count as usize {
            // Fail-closed tripwire: BootInfo caps reserved_ranges at 24 and
            // this caller adds 4 fixed ranges, so the drop below is
            // unreachable today — but it must never silently drop if either
            // bound grows. (Indexing reserved_ranges[i] already panics
            // fail-closed if reserved_count exceeds the struct array.)
            assert!(
                rc < reserved.len(),
                "PMM caller reservation overflow (BootInfo reserved_ranges is capped at 24)"
            );
            reserved[rc] = boot_info.reserved_ranges[i];
            rc += 1;
        }
        pmm.init_with_reservations(&boot_info.memory_map, &reserved[..rc]);
        match pmm.verify_reservations(&reserved[..rc]) {
            Ok(()) => crate::serial_println!("[PMM] reservation self-test passed ({} ranges)", rc),
            Err(reason) => crate::serial_println!("[PMM] RESERVATION SELF-TEST FAILED: {}", reason),
        }
        match pmm.reclaim_bootloader_regions(&boot_info.memory_map, &reserved[..rc]) {
            Ok(reclaimed) => crate::serial_println!(
                "[PMM] bootloader reclaimable: {} frames released",
                reclaimed
            ),
            Err(reason) => panic!("[PMM] bootloader reclaim failed: {}", reason),
        }
        match pmm.verify_reservations(&reserved[..rc]) {
            Ok(()) => crate::serial_println!("[PMM] post-reclaim reservation self-test passed"),
            Err(reason) => panic!(
                "[PMM] POST-RECLAIM RESERVATION SELF-TEST FAILED: {}",
                reason
            ),
        }
        crate::kprintln!(
            "[KERN] PMM: {} frames available ({} MiB usable)",
            pmm.free_frames(),
            pmm.free_memory() / (1024 * 1024)
        );
    }

    // Step 4: Set up Direct Physical Map
    // This maps all physical memory at DIRECT_MAP_OFFSET using 2 MiB huge pages.
    // After this, PhysAddr::to_virt() works and the VMM can create new page tables.
    {
        let mut vmm = vmm::VMM.lock();
        vmm.setup_direct_map(total_physical);

        // Map the Local APIC and I/O APIC pages in the Direct Physical Map
        let mmio_flags = vmm::PageFlags::PRESENT
            | vmm::PageFlags::WRITABLE
            | vmm::PageFlags::NO_CACHE
            | vmm::PageFlags::WRITE_THROUGH
            | vmm::PageFlags::NO_EXECUTE;

        let lapic_phys = address::PhysAddr::new(0xFEE00000);
        let lapic_virt = address::VirtAddr::new(0xFEE00000 + address::DIRECT_MAP_OFFSET);
        vmm.map_page_no_flush(lapic_virt, lapic_phys, mmio_flags)
            .expect("[MM] LAPIC mapping: page table OOM during boot");

        let ioapic_phys = address::PhysAddr::new(0xFEC00000);
        let ioapic_virt = address::VirtAddr::new(0xFEC00000 + address::DIRECT_MAP_OFFSET);
        vmm.map_page_no_flush(ioapic_virt, ioapic_phys, mmio_flags)
            .expect("[MM] IOAPIC mapping: page table OOM during boot");

        // Map the Framebuffer in the Direct Physical Map with Write-Combining flags (using PAT MSR)
        if let Some(fb_info) = boot_info.framebuffer {
            let fb_flags = vmm::PageFlags::PRESENT
                | vmm::PageFlags::WRITABLE
                | vmm::PageFlags::PAT
                | vmm::PageFlags::NO_EXECUTE;
            let fb_start = fb_info.address;
            let fb_size = fb_info.size;
            let page_count = (fb_size + 4095) / 4096;
            for i in 0..page_count {
                let phys = address::PhysAddr::new(fb_start + i * 4096);
                let virt = address::VirtAddr::new(fb_start + i * 4096 + address::DIRECT_MAP_OFFSET);
                vmm.map_page(virt, phys, fb_flags)
                    .expect("[MM] framebuffer mapping: page table OOM during boot");
            }
        }

        // Step 4.5: Retire inappropriate bootloader aliases now that the
        // direct map is usable. The kernel image must not remain reachable
        // through its old identity mapping, and every remaining identity data
        // leaf is marked NX. Keep the low 1 GiB for the transition stack and
        // early boot data; main switches the stack to the direct map next.
        let kernel_window = veridian_shared::kernel_window::KernelWindow::for_image(
            boot_info.kernel_size,
        )
        .expect("invalid kernel image size");
        let (kernel_phys, kernel_end) = kernel_window
            .range_at(boot_info.kernel_phys_start)
            .expect("invalid kernel physical window");
        let identity_aliases = boot_paging::IdentityAliasRange::new(
            kernel_phys,
            kernel_end - kernel_phys,
        )
        .expect("invalid kernel identity alias range");
        let mut removed_identity_aliases = 0usize;

        unsafe {
            let pml4_phys = vmm::active_pml4();
            let pml4 =
                &mut *((pml4_phys.as_u64() + address::DIRECT_MAP_OFFSET) as *mut vmm::PageTable);

            // PML4[0] is the bootloader's 4 GiB identity PDPT.
            assert!(
                vmm::PageTable::pte_present(pml4.entries[0]),
                "[MM] boot identity PDPT missing"
            );
            let pdpt_phys = vmm::PageTable::pte_addr(pml4.entries[0]);
            let pdpt = &mut *((pdpt_phys.as_u64() + address::DIRECT_MAP_OFFSET)
                as *mut vmm::PageTable);

            // Fail closed if the bootloader did not install the expected
            // page-directory hierarchy for any part of the kernel window.
            for pdpt_index in identity_aliases.pdpt_indices() {
                let entry = pdpt.entries[pdpt_index];
                assert!(
                    vmm::PageTable::pte_present(entry)
                        && entry & vmm::PageFlags::HUGE_PAGE.bits() == 0,
                    "[MM] identity kernel alias PDPT[{pdpt_index}] is not a page directory"
                );
            }

            for pdpt_index in 0..4usize {
                let pdpt_entry = pdpt.entries[pdpt_index];
                if !vmm::PageTable::pte_present(pdpt_entry) {
                    continue;
                }
                assert!(
                    pdpt_entry & vmm::PageFlags::HUGE_PAGE.bits() == 0,
                    "[MM] unexpected identity PDPT huge page"
                );
                let pd_phys = vmm::PageTable::pte_addr(pdpt_entry);
                let pd = &mut *((pd_phys.as_u64() + address::DIRECT_MAP_OFFSET)
                    as *mut vmm::PageTable);
                removed_identity_aliases += identity_aliases
                    .clear_pd_aliases(&mut pd.entries, pdpt_index)
                    .expect("[MM] unexpected identity kernel alias entry");

                // Only PDPT[0] survives this cleanup. Preserve all non-kernel
                // transition data, but make it non-executable defense in depth.
                if pdpt_index == 0 {
                    for entry in &mut pd.entries {
                        *entry = boot_paging::nx_identity_leaf(*entry);
                    }
                }
            }

            // Preserve the existing cache-alias hardening above 1 GiB: the
            // direct map is now the sole route to that physical memory.
            pdpt.entries[1] = 0;
            pdpt.entries[2] = 0;
            pdpt.entries[3] = 0;
        }
        crate::serial_println!(
            "[MM] Removed {} kernel identity huge-page aliases; remaining identity data is NX",
            removed_identity_aliases
        );

        // Flush TLB by reloading CR3
        unsafe {
            let cr3: u64;
            core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
            core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nostack));
        }

        // Update framebuffer console to use the Direct Physical Map to prevent GP faults
        if let Some(ref mut console) = *crate::framebuffer::CONSOLE.lock() {
            console.enable_direct_map();
        }
    }

    // Step 4b: Notify PMM that the Direct Physical Map is now active.
    // From now on, free block metadata is accessed via DIRECT_MAP_OFFSET
    // instead of identity mapping.
    pmm::set_direct_map_ready();

    // Step 5: Print PMM statistics
    {
        let pmm = pmm::PMM.lock();
        pmm.print_stats();
    }

    // Step 7: Run self-tests
    pmm::self_test();
    vmm::self_test();

    crate::kprintln!("[KERN] Memory management initialized ✓");
}

/// Narrow HPET MMIO page flags used by R0.2B-I.3A-F.0.
///
/// `WRITABLE` is required by the current page-table mapper API only; the HPET
/// F.0 path never writes. Supervisor-only (no USER), NX, UC+WT.
#[cfg(any(feature = "r02b-i3af0-hpet", feature = "r02b-i3af0w-pm-timer"))]
pub fn hpet_mmio_flags() -> vmm::PageFlags {
    vmm::PageFlags::PRESENT
        | vmm::PageFlags::WRITABLE
        | vmm::PageFlags::NO_CACHE
        | vmm::PageFlags::WRITE_THROUGH
        | vmm::PageFlags::NO_EXECUTE
}

/// Map a validated HPET physical register window into the direct-map window.
///
/// - Does not expand the RAM direct map size
/// - Does not create an identity map
/// - Maps only the caller-specified page range
/// - Leaves TLB flush to the caller (must flush before first MMIO read)
#[cfg(any(feature = "r02b-i3af0-hpet", feature = "r02b-i3af0w-pm-timer"))]
pub fn map_hpet_mmio_pages(page_start_phys: u64, page_count: u32) -> Result<(), ()> {
    use address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr, VirtAddr};

    if page_count == 0 || page_count > 2 {
        return Err(());
    }
    if page_start_phys % PAGE_SIZE != 0 {
        return Err(());
    }
    let flags = hpet_mmio_flags();
    let mut vmm = vmm::VMM.lock();
    for i in 0..page_count {
        let phys_u = page_start_phys
            .checked_add(i as u64 * PAGE_SIZE)
            .ok_or(())?;
        let virt_u = phys_u.checked_add(DIRECT_MAP_OFFSET).ok_or(())?;
        // Reject non-representable addresses before forming pointers.
        let _ = usize::try_from(virt_u).map_err(|_| ())?;
        vmm.map_page_no_flush(VirtAddr::new(virt_u), PhysAddr::new(phys_u), flags)
            .map_err(|_| ())?;
    }
    Ok(())
}

/// Calculate the highest physical RAM address from the memory map.
/// Only counts usable and reclaimable memory regions (not MMIO).
/// This determines how much physical memory needs to be mapped
/// in the Direct Physical Map.
fn calculate_total_physical(boot_info: &BootInfo) -> u64 {
    use veridian_shared::boot_info::MemoryRegionKind;

    let mut max_addr: u64 = 0;
    for region in boot_info.memory_map.regions() {
        // Only consider actual RAM, not MMIO or reserved regions
        match region.kind {
            MemoryRegionKind::Usable
            | MemoryRegionKind::BootloaderReclaimable
            | MemoryRegionKind::AcpiReclaimable
            | MemoryRegionKind::KernelAndModules => {
                let end = region.start + region.size;
                if end > max_addr {
                    max_addr = end;
                }
            }
            _ => {}
        }
    }
    // Round up to nearest GiB for clean mapping, minimum 1 GiB
    let gib = ((max_addr + (1 << 30) - 1) >> 30).max(1);
    gib << 30
}
