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
use veridian_shared::boot_info::{MemoryMap, MemoryRegionKind};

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
        // F-TLB-8: registration takes the raw APIC id and claims the first
        // dense index -- BSP is always slot 0 no matter its hardware id.
        tlb::register_online_cpu(tlb::current_apic_id() as usize, vmm::active_pml4())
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
    // (first 4 GiB mapped by bootloader). F-BOOT-1-3: this phase-1 import
    // ingests only the identity window [0, 4 GiB); the >4 GiB remainder
    // is imported below after the direct map is built.
    // S7a: reserve EVERY bootloader allocation — explicit BootInfo
    // reserved ranges (boot PTs, BootInfo frame, exit-map buffer, stack,
    // initrd, initramfs) plus the stack/initrd/initramfs fields. The PMM
    // additionally subtracts all non-Usable map labels (defense in depth)
    // and self-verifies its free lists against every reserved range.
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
    assert!(linked_size <= window.byte_len(), "kernel exceeds claimed boot window");
    reserved[rc] = kernel_range;
    rc += 1;
    crate::serial_println!("[PMM init] kernel window: {:#x}..{:#x}", kernel_range.0, kernel_range.1);
    {
        let mut pmm = pmm::PMM.lock();
        let stack_top = boot_info.kernel_stack_top;
        let stack_size = boot_info.kernel_stack_size;
<<<<<<< HEAD
        // S7: the live boot stack must never be importable as free frames.
        // Primary: the bootloader hands down its exact [top-size, top).
        // Fail-closed fallback (handoff absent/zero): probe %rsp — this
        // frame is on the boot stack right now — and reserve a generous
        // band around it (heavily biased below: stacks underflow downward).
        let (stack_base, stack_end) = if stack_top != 0 && stack_size != 0 {
            (stack_top - stack_size, stack_top)
        } else {
            let rsp: u64;
            // SAFETY: `mov {}, rsp` -- privileged op; operands/options declare the effects.
            unsafe {
                core::arch::asm!("mov {}, rsp", out(reg) rsp, options(nomem, nostack));
            }
            // F-MEM-1-6: three windows, not two — a kernel-VMA stack
            // pointer (≥ 0xFFFF_FFFF_8000_0000) translates by
            // `- KERNEL_VMA`; only the Direct Physical Map band between
            // the two constants uses `- DIRECT_MAP_OFFSET`. Checking
            // `>= DIRECT_MAP_OFFSET` alone stole the kernel-VMA window
            // into the direct-map subtraction and produced a garbage
            // physical address — the ~128 TiB band then reserved nothing
            // resembling the live stack.
            let rsp_phys = if rsp >= address::KERNEL_VMA {
                rsp - address::KERNEL_VMA
            } else if rsp >= address::DIRECT_MAP_OFFSET {
                rsp - address::DIRECT_MAP_OFFSET
            } else {
                rsp
            };
            crate::serial_println!(
                "[PMM] WARNING: boot-info stack handoff absent — probing %rsp ({:#x}) for the live-stack reservation",
                rsp_phys
            );
            (
                rsp_phys.saturating_sub(16 * 1024 * 1024) & !0xFFFu64,
                rsp_phys.saturating_add(4 * 1024 * 1024),
            )
        };
        reserved[rc] = (stack_base, stack_end);
=======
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
>>>>>>> origin/solo-integration
        rc += 1;
        if let (Some(s), Some(sz)) = (boot_info.initrd_start, boot_info.initrd_size) {
            // R-INIT-REV-1-1: same crafted-BootInfo class as the region-end
            // sites — a wrapped `s + sz` inverts the tuple and the range is
            // silently dropped by the clip loop (under-reservation).
            reserved[rc] = (s, s.checked_add(sz).expect("[MM] initrd end overflow — refusing to boot (R-INIT-REV-1-1 fail-closed)"));
            rc += 1;
        }
        if let (Some(s), Some(sz)) = (boot_info.initramfs_start, boot_info.initramfs_size) {
            reserved[rc] = (s, s.checked_add(sz).expect("[MM] initramfs end overflow — refusing to boot (R-INIT-REV-1-1 fail-closed)"));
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
        // F-BOOT-1-6: the self-test verdict is fail-closed — a violated
        // reservation means free frames alias live state; printing and
        // booting on would be fail-open.
        match pmm.verify_reservations(&reserved[..rc]) {
            Ok(()) => crate::serial_println!("[PMM] reservation self-test passed ({} ranges)", rc),
            Err(reason) => panic!(
                "[PMM] RESERVATION SELF-TEST FAILED: {} — refusing to boot (F-BOOT-1-6 fail-closed)",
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
        // F-VS-1: propagate the committed kernel-half installs.
        vmm::propagate_kernel_half();

        // Map the Framebuffer in the Direct Physical Map with Write-Combining flags (using PAT MSR)
        if let Some(fb_info) = boot_info.framebuffer {
            let fb_flags = vmm::PageFlags::PRESENT
                | vmm::PageFlags::WRITABLE
                | vmm::PageFlags::PAT
                | vmm::PageFlags::NO_EXECUTE;
            let fb_start = fb_info.address;
            let fb_size = fb_info.size;
            let page_count = fb_size.checked_add(4095).expect("[MM] framebuffer size overflow — refusing to boot (F-INIT-1-3 fail-closed)") / 4096;
            for i in 0..page_count {
                let phys = address::PhysAddr::new(fb_start + i * 4096);
                let virt = address::VirtAddr::new(fb_start + i * 4096 + address::DIRECT_MAP_OFFSET);
                vmm.map_page(virt, phys, fb_flags)
                    .expect("[MM] framebuffer mapping: page table OOM during boot");
            }
        }

        // Update framebuffer console to use the Direct Physical Map to prevent GP faults
        if let Some(ref mut console) = *crate::framebuffer::CONSOLE.lock() {
            console.enable_direct_map();
        }
    }

    // F-BOOT-1-3 phase-2 import: the direct map is live — ingest every
    // Usable range at or above the identity-window top through the
    // direct-map arm, then re-verify fail-closed. Runs BEFORE
    // set_direct_map_ready so the detector's carved bitmap spans the
    // full managed set, and while the identity window is still intact
    // (the <4 GiB arm still resolves).
    {
        let mut pmm = pmm::PMM.lock();
        pmm.import_above_identity_window(&boot_info.memory_map, &reserved[..rc]);
        match pmm.verify_reservations(&reserved[..rc]) {
            Ok(()) => crate::serial_println!(
                "[PMM] reservation self-test passed post->4GiB import ({} ranges)",
                rc
            ),
            Err(reason) => panic!(
                "[PMM] RESERVATION SELF-TEST FAILED post-import: {} (F-BOOT-1-6 fail-closed)",
                reason
            ),
        }
    }

    // Step 4b: Notify PMM that the Direct Physical Map is now active.
    // From now on, free block metadata is accessed via DIRECT_MAP_OFFSET
    // instead of identity mapping.
    pmm::set_direct_map_ready();

    // S7-diagnostic: every frame the active page-table tree references
    // must be PMM-owned — a hit means the allocator still holds a live
    // table frame and the next alloc_zeroed_table would zero it in place.
    {
        let vmm = vmm::VMM.lock();
        let (checked, hits) = vmm.audit_active_tables_vs_free_list();
        if hits == 0 {
            crate::serial_println!("[PMM] live-table audit clean ({} frames)", checked);
        } else {
            crate::serial_println!(
                "[PMM] LIVE TABLE ON FREE LIST: {} of {} frames free — PMM corruption hazard",
                hits,
                checked
            );
        }
    }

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

/// F-BOOT-1-1: retire the bootloader's lower-half identity window above
/// 1 GiB — called from `_start` only AFTER the last identity-pointer
/// deref (the rsp/rbp conversion and every `boot_info` read are done).
/// Same clearing semantics the old in-init step 4.5 carried: PDPT
/// entries 1..3 out of PML4[0], then a CR3 reload flush. Everything
/// post-teardown reaches phys memory through the Direct Physical Map or
/// the `BOOT_INFO` direct-map alias — never the identity window.
pub fn finalize_identity_teardown() {
    // SAFETY: `mov {}, cr3` -- privileged op; operands/options declare the effects.
    unsafe {
        let pml4_phys = vmm::active_pml4();
        let pml4 =
            &mut *((pml4_phys.as_u64() + address::DIRECT_MAP_OFFSET) as *mut vmm::PageTable);

        // PML4 index 0 contains the lower-half identity mapping (0 to 512 GiB)
        if vmm::PageTable::pte_present(pml4.entries[0]) {
            let pdpt_phys = vmm::PageTable::pte_addr(pml4.entries[0]);
            let pdpt =
                &mut *((pdpt_phys.as_u64() + address::DIRECT_MAP_OFFSET) as *mut vmm::PageTable);

            // Clear PDPT entries 1, 2, and 3 (covering 1 GiB to 4 GiB)
            pdpt.entries[1] = 0;
            pdpt.entries[2] = 0;
            pdpt.entries[3] = 0;
        }

        // Flush TLB by reloading CR3
        let cr3: u64;
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
        core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nostack));
    }

    crate::serial_println!("[MM] identity window above 1 GiB retired (finalize_identity_teardown)");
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
    // F-ACPI-1 (w25-fix-acpi-firmware): the firmware-declared window
    // must be device aperture per the boot memory_map before any
    // writable direct-map leaf installs -- a GAS/PM-TMR base over
    // RAM is a write-what-where under the kernel's own mapping.
    let Some(boot_info) = (unsafe { crate::BOOT_INFO }) else {
        return Err(());
    };
    let window_len = (page_count as u64).checked_mul(PAGE_SIZE).ok_or(())?;
    if !phys_window_is_device_mmio(&boot_info.memory_map, page_start_phys, window_len) {
        crate::serial_println!(
            "[MM] firmware MMIO window {:#x}+{:#x} is not device aperture; map refused",
            page_start_phys,
            window_len
        );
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
        // F-VS-1: propagate the committed kernel-half installs.
        vmm::propagate_kernel_half();
    }
    Ok(())
}

/// Calculate the highest physical RAM address from the memory map.
/// Only counts usable and reclaimable memory regions (not MMIO).
/// This determines how much physical memory needs to be mapped
/// in the Direct Physical Map.
///
/// R-INIT-REV-1-1 census (BootInfo-derived `+` in mm/mod.rs + pmm.rs):
/// every start+size / round-up on a bootloader-delivered field is a
/// checked_add refusal (this function, the initrd/initramfs pairs in
/// `mm::init`, the pmm align/clip/block-end sites); constant or
/// upstream-bounded arithmetic (`fb_start + i*4096` under the is_valid
/// fb arm, MMIO constants, allocator-internal buddy math) is left
/// plain — documented, never silently converted. The one
/// BootInfo-derived subtraction — `stack_top - stack_size` in
/// `mm::init` — is out of this `+` census's scope and stands as a
/// documented residual.

/// F-ACPI-1 (w25-fix-acpi-firmware): the shared device-window gate
/// every firmware-declared MMIO map path consults. A phys window is
/// device aperture iff
///   * it does not overlap a RAM-class `memory_map` region
///     (`Usable`, `BootloaderReclaimable`, `KernelAndModules`,
///     `AcpiReclaimable`, `AcpiNvs`, `Framebuffer`) -- RAM-class
///     overlap refuses unconditionally (firmware pointing a device
///     window at RAM is a write-what-where once the caller installs
///     its writable direct-map leaf), and
///   * it is covered by device-class evidence: one `Mmio` or
///     `Reserved` memory-map region contains the whole span, or the
///     whole span sits inside a well-known architectural device
///     hole. `Reserved` admission is the documented device-side
///     carve-out (F-ACFIX-REV-3, corr-w25-acfix-rev): real firmware
///     reports chipset apertures as EfiReservedMemoryType, so the
///     device class keeps it -- and it now belongs to this class
///     ONLY, since `phys_window_is_acpi_data` no longer admits it.
///     window (the `0xE000_0000..4GiB` q35-class hole carrying the
///     LAPIC/IOAPIC/HPET/IOMMU/ECAM apertures and the i440fx-class
///     `0xB000_0000..0xC000_0000` ECAM hole -- regions firmware maps
///     do not always list).
/// Unlisted whitespace outside those windows refuses.
const WELL_KNOWN_DEVICE_WINDOWS: [(u64, u64); 2] = [
    // i440fx ECAM hole (legacy PCI host bridge aperture).
    (0xB000_0000, 0xC000_0000),
    // q35-class device hole: ECAM at 0xE000_0000 plus the LAPIC
    // (0xFEE0_0000), IOAPIC (0xFEC0_0000), HPET (0xFED0_0000), and
    // VT-d/AMD-Vi register windows (0xFED9_xxxx) up to 4 GiB.
    (0xE000_0000, 0x1_0000_0000),
];

pub fn phys_window_is_device_mmio(map: &MemoryMap, phys: u64, len: u64) -> bool {
    if len == 0 {
        return false;
    }
    let Some(end) = phys.checked_add(len) else {
        return false;
    };
    // Pass 1: any RAM-class overlap refuses outright.
    for region in map.regions() {
        let Some(rend) = region.start.checked_add(region.size) else {
            continue;
        };
        if phys < rend && region.start < end {
            match region.kind {
                MemoryRegionKind::Usable
                | MemoryRegionKind::BootloaderReclaimable
                | MemoryRegionKind::KernelAndModules
                | MemoryRegionKind::AcpiReclaimable
                | MemoryRegionKind::AcpiNvs
                | MemoryRegionKind::Framebuffer => return false,
                MemoryRegionKind::Mmio | MemoryRegionKind::Reserved => {}
            }
        }
    }
    // Pass 2: one device-class region covers the whole window.
    let covered = map.regions().iter().any(|region| {
        let Some(rend) = region.start.checked_add(region.size) else {
            return false;
        };
        matches!(
            region.kind,
            MemoryRegionKind::Mmio | MemoryRegionKind::Reserved
        ) && phys >= region.start
            && end <= rend
    });
    covered
        || WELL_KNOWN_DEVICE_WINDOWS
            .iter()
            .any(|(lo, hi)| phys >= *lo && end <= *hi)
}

/// F-ACPI-2 (w25-fix-acpi-firmware): an SDT entry's phys must name
/// ACPI data -- the `memory_map` region covering the descriptor
/// window is `AcpiReclaimable`/`AcpiNvs`, never Usable RAM
/// (a hostile XSDT parks checksum-valid fake tables there) and never
/// a device aperture (an SDT phys in the MMIO hole reads real device
/// registers while header-hunting). Uncovered phys refuses -- a
/// table living in an unlisted hole is indistinguishable from a
/// pointer into nothing.
///
/// F-ACFIX-REV-3 (corr-w25-acfix-rev): `Reserved` no longer admits
/// this class. The bootloader maps every unenumerated UEFI type to
/// `Reserved` (bootloader/src/main.rs `_ =>`), which on real
/// firmware covers chipset apertures -- an SDT phys inside a
/// Reserved-covered device window passed the old gate and the
/// header-hunt read registers. With Reserved assigned solely to the
/// device-mmio class the two classifiers are disjoint: ACPI data
/// requires an AcpiReclaimable/AcpiNvs cover, a device window
/// requires Mmio/Reserved cover or a well-known hole.
pub fn phys_window_is_acpi_data(map: &MemoryMap, phys: u64, len: u64) -> bool {
    if len == 0 {
        return false;
    }
    let Some(end) = phys.checked_add(len) else {
        return false;
    };
    map.regions().iter().any(|region| {
        let Some(rend) = region.start.checked_add(region.size) else {
            return false;
        };
        matches!(
            region.kind,
            MemoryRegionKind::AcpiReclaimable | MemoryRegionKind::AcpiNvs
        ) && phys >= region.start
            && end <= rend
    })
}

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
                let end = region.start.checked_add(region.size).expect("[MM] region end overflow — refusing to boot (R-INIT-REV-1-1 fail-closed)");
                if end > max_addr {
                    max_addr = end;
                }
            }
            _ => {}
        }
    }
    // Round up to nearest GiB for clean mapping, minimum 1 GiB
    let gib = (max_addr.checked_add((1 << 30) - 1).expect("[MM] total-physical round-up overflow — refusing to boot (R-INIT-REV-1-1 fail-closed)") >> 30).max(1);
    gib << 30
}
