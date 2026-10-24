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
pub mod copyout_fence;
pub mod frame;
// pub mod heap;
pub mod pmm;
// LANE-09 r4: pure #PF reason decode shared by the park path's
// user-facing [FAULT] print and the r01a-host unit tests (mounted by
// #[path] — no kernel deps inside).
pub mod pf_decode;
// LANE-06: unmapped guard bands under every fixed-size kernel stack
// (KERNEL_STACKS slots, per-core TSS IST/RSP0 stacks, BSP boot stack).
pub mod stack_guard;
pub mod tlb;
pub mod tlb_protocol;
pub mod tlb_targets;
pub mod user_range;
pub mod usercopy;
pub mod vmm;

// LANE-09 live frame-exhaustion boundary probe — drains the PMM through
// the real order-0 alloc path to a clean refusal, checks drained-state
// bookkeeping, recovers a bounded subset, frees all, and prints an
// ordered marker chain for the lane09-frame-exhaust QEMU gate.
// Feature `lane09-frame-exhaustion-probe`, default OFF.
#[cfg(feature = "lane09-frame-exhaustion-probe")]
pub mod exhaustion_probe;

// LANE-09 vspace-teardown PMM-conservation probe — repeated
// create→map→destroy cycles through the real vmm paths asserting the
// PMM free-frame counter returns to baseline exactly (leaf + table +
// PML4 reclaim, kernel-shared and cap-owned leaf skips). Feature
// `lane09-vspace-cycle-probe`, default OFF.
#[cfg(feature = "lane09-vspace-cycle-probe")]
pub mod vspace_cycle_probe;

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

    // LANE-06: physical page reserved below the BSP boot stack when
    // eligible — consumed by the guard installer at Step 4.75.
    let mut bsp_stack_guard_phys: Option<u64> = None;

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
            // this caller adds 3 fixed ranges, so the drop below is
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

        // LANE-06 boot-stack guard: the physical page directly below the
        // BSP boot stack becomes its unmapped guard (Step 4.75). Reserve
        // it in the PMM so the allocator can never hand it out and a
        // later map cannot re-create it under the idle continuation.
        // Eligibility is conservative — ordinary RAM only, never an
        // overlapping loader allocation or a reclaimable firmware region
        // the kernel still reads (ACPI tables, initrd payloads).
        {
            use veridian_shared::boot_info::MemoryRegionKind;
            let candidate = stack_base.saturating_sub(address::PAGE_SIZE);
            let in_ram_region = boot_info.memory_map.regions().iter().any(|r| {
                candidate >= r.start
                    && candidate
                        .checked_add(address::PAGE_SIZE)
                        .map(|end| end <= r.start + r.size)
                        .unwrap_or(false)
                    && matches!(
                        r.kind,
                        MemoryRegionKind::Usable | MemoryRegionKind::BootloaderReclaimable
                    )
            });
            let overlaps_reserved = reserved[..rc]
                .iter()
                .any(|&(s, e)| candidate < e && candidate + address::PAGE_SIZE > s);
            if in_ram_region && !overlaps_reserved && stack_base % address::PAGE_SIZE == 0 {
                assert!(
                    rc < reserved.len(),
                    "PMM caller reservation overflow (boot-stack guard page)"
                );
                reserved[rc] = (candidate, stack_base);
                rc += 1;
                bsp_stack_guard_phys = Some(candidate);
            } else {
                crate::serial_println!(
                    "[STACK-GUARD] boot-stack guard page {:#x} ineligible (ram={}, overlap={})",
                    candidate,
                    in_ram_region,
                    overlaps_reserved
                );
            }
        }
        pmm.init_with_reservations(&boot_info.memory_map, &reserved[..rc]);
        match pmm.verify_reservations(&reserved[..rc]) {
            Ok(()) => crate::serial_println!("[PMM] reservation self-test passed ({} ranges)", rc),
            Err(reason) => crate::serial_println!("[PMM] RESERVATION SELF-TEST FAILED: {}", reason),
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

        // Step 4.5: Clean up the bootloader's lower-half identity mapping for pages above 1 GiB
        // to prevent cache alias conflicts (WB vs CD/WT) on MMIO registers (LAPIC/IOAPIC).
        unsafe {
            let pml4_phys = vmm::active_pml4();
            let pml4 =
                &mut *((pml4_phys.as_u64() + address::DIRECT_MAP_OFFSET) as *mut vmm::PageTable);

            // PML4 index 0 contains the lower-half identity mapping (0 to 512 GiB)
            if vmm::PageTable::pte_present(pml4.entries[0]) {
                let pdpt_phys = vmm::PageTable::pte_addr(pml4.entries[0]);
                let pdpt = &mut *((pdpt_phys.as_u64() + address::DIRECT_MAP_OFFSET)
                    as *mut vmm::PageTable);

                // Clear PDPT entries 1, 2, and 3 (covering 1 GiB to 4 GiB)
                pdpt.entries[1] = 0;
                pdpt.entries[2] = 0;
                pdpt.entries[3] = 0;
            }
        }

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

    // Step 4.75 (LANE-06): carve an unmapped guard page under every
    // fixed-size kernel stack — KERNEL_STACKS slots, per-core TSS IST +
    // RSP0 stacks, and the page below the BSP boot stack. Placement is
    // deliberate: BEFORE this point PMM free-list walks still use the
    // identity map whose upper PDPT entries Step 4.5 tore down, so a
    // page-table-alloc for the huge-page splits could fault; AFTER it
    // the PMM is fully direct-map backed. Still BSP-only with IRQs
    // disarmed, so cleared PTEs need nothing more than a CR3 reload.
    stack_guard::install(bsp_stack_guard_phys);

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
