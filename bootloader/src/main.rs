//! # VeridianOS UEFI Bootloader
//!
//! Custom UEFI bootloader using uefi-rs 0.33+ freestanding API.

#![no_std]
#![no_main]

extern crate alloc;

use alloc::vec::Vec;
use uefi::boot::{self, AllocateType, MemoryType, SearchType};
use uefi::mem::memory_map::MemoryMap as MemoryMapTrait;
use uefi::prelude::*;
use uefi::proto::console::gop::GraphicsOutput;
use uefi::proto::media::file::{File, FileAttribute, FileInfo, FileMode};
use uefi::proto::media::fs::SimpleFileSystem;
use uefi::table::cfg;
use uefi::{CStr16, Identify};
use veridian_shared::boot_file::{
    BootFileKind, BufferError, ExactReadError, checked_file_len, read_exact,
};
use veridian_shared::boot_info::*;
use veridian_shared::kernel_window::KernelWindow;

mod paging;

/// Path to the kernel binary on the EFI System Partition.
const KERNEL_PATH: &CStr16 = uefi::cstr16!("\\EFI\\veridian\\kernel.bin");

/// Path to the initrd binary on the EFI System Partition.
const INITRD_PATH: &CStr16 = uefi::cstr16!("\\EFI\\veridian\\init.elf");

/// Path to the initramfs tar archive on the EFI System Partition.
const INITRAMFS_PATH: &CStr16 = uefi::cstr16!("\\EFI\\veridian\\initramfs.tar");

/// Where to load the kernel in physical memory (2 MiB, page-aligned).
const KERNEL_PHYS_LOAD: u64 = 0x200000;

/// Virtual address for the Higher Half kernel mapping.
const KERNEL_VIRT_BASE: u64 = 0xFFFF_FFFF_8000_0000;

// 4 MiB: the Phase-2 platform install path (platform::wiring
// install_from_madt) materializes the ~263 KiB device inventory through
// several by-value temporaries in one release frame (~1.6 MiB observed);
// 1 MiB silently overflowed into PMM-owned memory below the stack and
// wedged the boot (S7-BLOCKER recurrence after the 25.6/25.7 inventory
// growth). Confirmed live on this lane: ~1.06 MiB measured under TCG,
// underflow landing on the loader page tables UEFI places directly below
// the base (live PTs at 0xd742000-0xd748000 under a 0xd749000 base) —
// zeroed live PTEs → instruction-fetch #PF storm → triple fault.
const KERNEL_STACK_SIZE: u64 = 4 * 1024 * 1024;
/// Dead-band below the stack base, allocated contiguously in the same
/// LOADER_DATA block so residual underflow can only reach mapped,
/// never-PMM-imported loader pages — never live frames UEFI may place
/// adjacent.
const KERNEL_STACK_GUARD_SIZE: u64 = 2 * 1024 * 1024;

/// F-BOOT-1-2: the handoff identity window is 4 GiB — every allocation
/// the kernel reaches through it (stack, BootInfo, boot page tables,
/// initrd, initramfs, the handoff stub) is bounded below the window top.
pub(crate) const IDENTITY_WINDOW_MAX: u64 = 0xFFFF_FFFF;

/// Position-free machine-code stub executed from a bounded page for the
/// mov-cr3→rsp→rdi→jmp handoff: the loader's own image may sit above
/// 4 GiB, so the switch must not execute inline from it (F-BOOT-1-2).
/// UEFI x86_64 is the Win64 ABI — args arrive rcx/rdx/r8/r9:
///   rcx = pml4 phys, rdx = stack top, r8 = boot_info phys, r9 = entry
const HANDOFF_STUB: [u8; 13] = [
    0x48, 0x0f, 0x22, 0xd9, // mov cr3, rcx
    0x48, 0x89, 0xd4, // mov rsp, rdx
    0x4c, 0x89, 0xc7, // mov rdi, r8
    0x41, 0xff, 0xe1, // jmp r9
];

/// S7a: physical ranges the bootloader allocates and must reserve for the
/// kernel (bounded stash; drained into BootInfo.reserved_ranges before exit).
/// Single-threaded UEFI pre-exit context only.
static mut PENDING_RESERVED: [(u64, u64); 24] = [(0, 0); 24];
struct PendingReservedSink;
impl PendingReservedSink {
    fn push(start: u64, end: u64) {
        unsafe {
            let base = &raw mut PENDING_RESERVED;
            for i in 0..(*base).len() {
                let slot = &raw mut (*base)[i];
                if (*slot).1 <= (*slot).0 {
                    *slot = (start, end);
                    return;
                }
            }
            // F-INIT-1-2: the 25th+ reservation used to drop silently
            // while the drains were fail-closed — refuse to boot
            // rather than truncate the reservation list (C-7 posture).
            panic!(
                "[BOOT] pending-reserved stash capacity exceeded — refusing to boot (F-INIT-1-2 fail-closed)"
            );
        }
    }
}

#[entry]
fn main() -> Status {
    uefi::helpers::init().unwrap();

    log::info!("[BOOT] VeridianOS Bootloader v0.1.0");

    // ── Step 1: Load kernel binary ─────────────────────────────────────
    log::info!("[BOOT] Loading kernel...");
    let kernel_data = load_kernel_file();
    let kernel_size = kernel_data.len() as u64;
    log::info!("[BOOT] Kernel loaded: {} bytes", kernel_size);

    let kernel_window = KernelWindow::for_image(kernel_size)
        .expect("[BOOT] Kernel image exceeds the supported mapping window");
    let kernel_phys = claim_kernel_window(kernel_window)
        .expect("[BOOT] No contiguous firmware-owned kernel window available");
    let (_, kernel_end) = kernel_window.range_at(kernel_phys).unwrap();
    PendingReservedSink::push(kernel_phys, kernel_end);
    log::info!("[BOOT] Kernel window claimed: {kernel_phys:#x}..{kernel_end:#x}");

    // The window covers the flat file, BSS, and huge-page alignment tail.
    unsafe {
        let dest = kernel_phys as *mut u8;
        core::ptr::copy_nonoverlapping(kernel_data.as_ptr(), dest, kernel_data.len());
    }
    log::info!("[BOOT] Kernel placed at phys {:#x}", kernel_phys);

    // ── Step 2: Acquire GOP framebuffer ────────────────────────────────
    let framebuffer_info = get_framebuffer_info();
    match &framebuffer_info {
        Some(fb) => log::info!(
            "[BOOT] Framebuffer: {}x{} @ {:#x}",
            fb.width,
            fb.height,
            fb.address
        ),
        None => log::warn!("[BOOT] No GOP framebuffer available"),
    }

    // 🚀 Step 2.5: Load Initrd 🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀
    log::info!("[BOOT] Loading initrd...");
    let initrd_data = match load_file(INITRD_PATH, BootFileKind::Initrd) {
        Ok(data) => Some(data),
        Err(LoadFileError::NotFound) => {
            log::warn!("[BOOT] No initrd found!");
            None
        }
        Err(error) => {
            log::warn!("[BOOT] Initrd rejected: {:?}", error);
            None
        }
    };
    let (initrd_phys, initrd_size) = if let Some(data) = &initrd_data {
        let size = data.len() as u64;
        let pages = (size as usize + 4095) / 4096;
        let phys = boot::allocate_pages(
            AllocateType::MaxAddress(IDENTITY_WINDOW_MAX),
            MemoryType::LOADER_DATA,
            pages,
        )
        .expect("[BOOT] Failed to allocate initrd")
        .as_ptr() as u64;
        unsafe {
            core::ptr::copy_nonoverlapping(data.as_ptr(), phys as *mut u8, data.len());
        }
        log::info!("[BOOT] Initrd loaded: {} bytes at phys {:#x}", size, phys);
        PendingReservedSink::push(phys, phys + pages as u64 * 4096);
        (Some(phys), Some(size))
    } else {
        (None, None)
    };

    // 🚀 Step 2.6: Load Initramfs 🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀🚀
    log::info!("[BOOT] Loading initramfs...");
    let initramfs_data = match load_file(INITRAMFS_PATH, BootFileKind::Initramfs) {
        Ok(data) => Some(data),
        Err(LoadFileError::NotFound) => {
            log::warn!("[BOOT] No initramfs found!");
            None
        }
        Err(error) => {
            log::warn!("[BOOT] Initramfs rejected: {:?}", error);
            None
        }
    };
    let (initramfs_phys, initramfs_size) = if let Some(data) = &initramfs_data {
        let size = data.len() as u64;
        let pages = (size as usize + 4095) / 4096;
        let phys = boot::allocate_pages(
            AllocateType::MaxAddress(IDENTITY_WINDOW_MAX),
            MemoryType::LOADER_DATA,
            pages,
        )
        .expect("[BOOT] Failed to allocate initramfs")
        .as_ptr() as u64;
        unsafe {
            core::ptr::copy_nonoverlapping(data.as_ptr(), phys as *mut u8, data.len());
        }
        log::info!(
            "[BOOT] Initramfs loaded: {} bytes at phys {:#x}",
            size,
            phys
        );
        PendingReservedSink::push(phys, phys + pages as u64 * 4096);
        (Some(phys), Some(size))
    } else {
        (None, None)
    };

    // ── Step 3: Find ACPI RSDP ─────────────────────────────────────────
    let rsdp_address = find_rsdp();
    if let Some(addr) = rsdp_address {
        log::info!("[BOOT] ACPI RSDP found at {:#x}", addr);
    }

    // ── Step 4: Allocate kernel stack ──────────────────────────────────
    // [guard][stack] as ONE contiguous block: adjacency is guaranteed, so
    // any residual underflow lands on dead loader pages instead of live
    // page-table frames. The whole block is LOADER_DATA → the kernel PMM
    // never imports it, and it is recorded in reserved_ranges regardless.
    let stack_pages = ((KERNEL_STACK_GUARD_SIZE + KERNEL_STACK_SIZE) as usize + 4095) / 4096;
    let stack_block_phys = boot::allocate_pages(
        AllocateType::MaxAddress(IDENTITY_WINDOW_MAX),
        MemoryType::LOADER_DATA,
        stack_pages,
    )
    .expect("[BOOT] Failed to allocate kernel stack")
    .as_ptr() as u64;
    let stack_phys = stack_block_phys + KERNEL_STACK_GUARD_SIZE;
    let stack_top = stack_phys + KERNEL_STACK_SIZE;
    log::info!(
        "[BOOT] Kernel stack: {:#x}-{:#x} (underflow guard {:#x}-{:#x})",
        stack_phys,
        stack_top,
        stack_block_phys,
        stack_phys
    );
    PendingReservedSink::push(stack_block_phys, stack_top);

    // ── Step 5: Set up page tables ─────────────────────────────────────
    log::info!("[BOOT] Setting up page tables...");
    let pml4_phys = paging::setup_page_tables(kernel_phys, kernel_window);
    log::info!("[BOOT] PML4 at {:#x}", pml4_phys);

    // ── Step 6: Allocate and prepare BootInfo ──────────────────────────
    let boot_info_pages = (core::mem::size_of::<BootInfo>() + 4095) / 4096;
    let boot_info_phys = boot::allocate_pages(
        AllocateType::MaxAddress(IDENTITY_WINDOW_MAX),
        MemoryType::LOADER_DATA,
        boot_info_pages,
    )
    .expect("[BOOT] Failed to allocate BootInfo")
    .as_ptr() as u64;

    // F-BOOT-1-2: the mov-cr3→rsp→rdi→jmp handoff must execute from
    // inside the identity window — the loader's own image may sit above
    // 4 GiB, so the switch runs from a claimed bounded page instead of
    // inline loader code. BOOT_SERVICES_CODE: firmware memory
    // protection NX-marks data allocations — the first stub fetch on a
    // DATA page would page-fault before the switch ever runs.
    let stub_phys = boot::allocate_pages(
        AllocateType::MaxAddress(0xF_FFFF),
        MemoryType::BOOT_SERVICES_CODE,
        1,
    )
    .expect("[BOOT] Failed to allocate handoff stub page")
    .as_ptr() as u64;
    PendingReservedSink::push(stub_phys, stub_phys + 4096);
    unsafe {
        core::ptr::copy_nonoverlapping(
            HANDOFF_STUB.as_ptr(),
            stub_phys as *mut u8,
            HANDOFF_STUB.len(),
        );
    }
    // Initialize every enum/Option before creating a typed reference to firmware-owned pages.
    unsafe {
        core::ptr::write(
            boot_info_phys as *mut BootInfo,
            BootInfo {
                magic: 0,
                memory_map: MemoryMap::empty(),
                framebuffer: None,
                kernel_phys_start: 0,
                kernel_virt_start: 0,
                kernel_size: 0,
                rsdp_address: None,
                kernel_stack_top: 0,
                kernel_stack_size: 0,
                initrd_start: None,
                initrd_size: None,
                initramfs_start: None,
                initramfs_size: None,
                reserved_count: 0,
                reserved_ranges: [(0, 0); 24],
            },
        );
    }
    let boot_info = unsafe { &mut *(boot_info_phys as *mut BootInfo) };
    // S7a: seed the explicit reservation list with the BootInfo frame itself
    // and everything recorded so far (initrd, initramfs, stack, boot PTs).
    let boot_info_end = boot_info_phys + boot_info_pages as u64 * 4096;
    PendingReservedSink::push(boot_info_phys, boot_info_end);
    unsafe {
        for i in 0..crate::paging::PT_FRAME_COUNT {
            let f = crate::paging::PT_FRAMES[i];
            PendingReservedSink::push(f, f + 4096);
        }
    }
    boot_info.reserved_count = 0;
    unsafe {
        let base = &raw const PENDING_RESERVED;
        for i in 0..(*base).len() {
            let slot = &raw const (*base)[i];
            if (*slot).1 > (*slot).0 {
                assert!(
                    boot_info.add_reserved((*slot).0, (*slot).1),
                    "[BOOT] reserved_ranges capacity exceeded — refusing to boot (C-7 fail-closed)"
                );
            }
        }
    }
    log::info!(
        "[BOOT] Reserved ranges recorded: {}",
        boot_info.reserved_count
    );
    boot_info.memory_map = MemoryMap::empty();
    boot_info.framebuffer = framebuffer_info;
    boot_info.kernel_phys_start = kernel_phys;
    boot_info.kernel_virt_start = KERNEL_VIRT_BASE;
    boot_info.kernel_size = kernel_size;
    boot_info.rsdp_address = rsdp_address;
    boot_info.kernel_stack_top = stack_top;
    boot_info.kernel_stack_size = KERNEL_STACK_SIZE;
    boot_info.initrd_start = initrd_phys;
    boot_info.initrd_size = initrd_size;
    boot_info.initramfs_start = initramfs_phys;
    boot_info.initramfs_size = initramfs_size;

    log::info!("[BOOT] Exiting boot services...");

    // ── Step 7: Exit Boot Services ─────────────────────────────────────
    let memory_map = unsafe { boot::exit_boot_services(MemoryType::LOADER_DATA) };
    // S7a: the exit map lives in a UEFI pool buffer that persists post-exit.
    {
        let buf = MemoryMapTrait::buffer(&memory_map);
        let first = buf.as_ptr() as u64;
        let len = buf.len() as u64;
        let start = first.saturating_sub(4096) & !0xFFFu64;
        let end = (first + len + 4096 + 0xFFF) & !0xFFFu64;
        assert!(
            boot_info.add_reserved(start, end),
            "[BOOT] reserved_ranges capacity exceeded for exit-map buffer (C-7 fail-closed)"
        );
    }

    // Convert UEFI memory map to our format — fail-closed at the
    // 256-descriptor cap (F-BOOT-1-5): a truncated map hands the PMM a
    // lie, so overflow refuses to boot instead of silently dropping
    // tail descriptors — the same discipline as the reserved_ranges
    // drain above.
    for desc in memory_map.entries() {
        let kind = match desc.ty {
            MemoryType::CONVENTIONAL => MemoryRegionKind::Usable,
            MemoryType::BOOT_SERVICES_CODE | MemoryType::BOOT_SERVICES_DATA => {
                MemoryRegionKind::BootloaderReclaimable
            }
            MemoryType::ACPI_RECLAIM => MemoryRegionKind::AcpiReclaimable,
            MemoryType::ACPI_NON_VOLATILE => MemoryRegionKind::AcpiNvs,
            MemoryType::MMIO | MemoryType::MMIO_PORT_SPACE => MemoryRegionKind::Mmio,
            _ => MemoryRegionKind::Reserved,
        };

        assert!(
            (boot_info.memory_map.entry_count as usize) < MAX_MEMORY_MAP_ENTRIES,
            "[BOOT] memory map descriptor overflow (>256) — refusing to boot (F-BOOT-1-5 fail-closed)"
        );
        boot_info.memory_map.add_region(MemoryRegion {
            start: desc.phys_start,
            size: desc.page_count * 4096,
            kind,
        });
    }

    boot_info.magic = BootInfo::MAGIC;

    // ── Step 8: Switch page tables and jump to kernel ──────────────────
    // The switch runs from the bounded stub page: every operand
    // (pml4, stack top, boot_info, entry) and the instruction stream
    // itself sit inside the 4 GiB identity window regardless of where
    // UEFI placed the loader image.
    unsafe {
        // Win64 ABI regs for the stub: rcx=pml4, rdx=stack, r8=boot_info,
        // r9=entry — the call target is register-direct, nothing spills.
        core::arch::asm!(
            "call {stub}",
            stub = in(reg) stub_phys,
            in("rcx") pml4_phys,
            in("rdx") stack_top,
            in("r8") boot_info_phys,
            in("r9") KERNEL_VIRT_BASE,
            options(noreturn),
        );
    }
}

fn claim_kernel_window(window: KernelWindow) -> Option<u64> {
    let claim = |base| {
        boot::allocate_pages(
            AllocateType::Address(base),
            MemoryType::LOADER_DATA,
            window.page_count(),
        )
        .is_ok()
    };
    if claim(KERNEL_PHYS_LOAD) {
        return Some(KERNEL_PHYS_LOAD);
    }

    let map = boot::memory_map(MemoryType::LOADER_DATA).ok()?;
    for desc in map.entries() {
        if desc.ty != MemoryType::CONVENTIONAL {
            continue;
        }
        let size = desc.page_count.checked_mul(4096)?;
        let Some(base) = window.candidate_in(desc.phys_start, size) else {
            continue;
        };
        if base != KERNEL_PHYS_LOAD && claim(base) {
            return Some(base);
        }
    }
    None
}

/// Load the kernel binary from the EFI filesystem.
fn load_kernel_file() -> Vec<u8> {
    load_file(KERNEL_PATH, BootFileKind::Kernel)
        .unwrap_or_else(|error| panic!("[BOOT] Kernel file rejected: {:?}", error))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoadFileError {
    FilesystemUnavailable,
    NotFound,
    OpenFailed(Status),
    NotRegularFile,
    MetadataUnavailable,
    InvalidSize(BufferError),
    AllocationFailed,
    Read(ExactReadError),
}

// The first firmware filesystem handle need not name the boot ESP.
fn load_file(path: &CStr16, kind: BootFileKind) -> Result<Vec<u8>, LoadFileError> {
    let handles = boot::locate_handle_buffer(SearchType::ByProtocol(&SimpleFileSystem::GUID))
        .map_err(|_| LoadFileError::FilesystemUnavailable)?;
    let mut candidate_error = None;

    for handle in handles.iter() {
        let Ok(mut sfs) = boot::open_protocol_exclusive::<SimpleFileSystem>(*handle) else {
            candidate_error = Some(LoadFileError::FilesystemUnavailable);
            continue;
        };
        let Ok(mut root) = sfs.open_volume() else {
            candidate_error = Some(LoadFileError::FilesystemUnavailable);
            continue;
        };
        let file_handle = match root.open(path, FileMode::Read, FileAttribute::empty()) {
            Ok(file) => file,
            Err(error) => {
                if error.status() != Status::NOT_FOUND {
                    candidate_error = Some(LoadFileError::OpenFailed(error.status()));
                }
                continue;
            }
        };
        let Some(mut file) = file_handle.into_regular_file() else {
            candidate_error = Some(LoadFileError::NotRegularFile);
            continue;
        };
        let mut info_buf = [0u8; 256];
        let Ok(info) = file.get_info::<FileInfo>(&mut info_buf) else {
            candidate_error = Some(LoadFileError::MetadataUnavailable);
            continue;
        };
        let file_size = match checked_file_len(info.file_size(), kind.max_bytes()) {
            Ok(size) => size,
            Err(error) => {
                candidate_error = Some(LoadFileError::InvalidSize(error));
                continue;
            }
        };

        let mut data = Vec::new();
        if data.try_reserve_exact(file_size).is_err() {
            candidate_error = Some(LoadFileError::AllocationFailed);
            continue;
        }
        data.resize(file_size, 0);
        if let Err(error) = read_exact(&mut data, |buffer| file.read(buffer).ok()) {
            log::warn!("[BOOT] {:?} read rejected: {:?}", kind, error);
            candidate_error = Some(LoadFileError::Read(error));
            continue;
        }
        return Ok(data);
    }
    Err(candidate_error.unwrap_or(LoadFileError::NotFound))
}

/// Get framebuffer information from GOP.
fn get_framebuffer_info() -> Option<FramebufferInfo> {
    let gop_handle = boot::locate_handle_buffer(SearchType::ByProtocol(&GraphicsOutput::GUID))
        .ok()?
        .first()
        .copied()?;

    let mut gop = boot::open_protocol_exclusive::<GraphicsOutput>(gop_handle).ok()?;

    let mode_info = gop.current_mode_info();
    let (width, height) = mode_info.resolution();
    let stride = mode_info.stride();

    // F-BOOT-1-7: decode the pixel contract instead of collapsing —
    // GOP modes are 32 bpp by spec for every linear format; BltOnly
    // has no linear framebuffer at all and un-decodable Bitmask
    // layouts are refused, never silently reinterpreted.
    let pixel_format = match mode_info.pixel_format() {
        uefi::proto::console::gop::PixelFormat::Bgr => PixelFormat::Bgr,
        uefi::proto::console::gop::PixelFormat::Rgb => PixelFormat::Rgb,
        uefi::proto::console::gop::PixelFormat::Bitmask => match mode_info.pixel_bitmask() {
            Some(m) if m.red == 0x00FF_0000 && m.green == 0x0000_FF00 && m.blue == 0x0000_00FF => {
                PixelFormat::Bgr
            }
            Some(m) if m.red == 0x0000_00FF && m.green == 0x0000_FF00 && m.blue == 0x00FF_0000 => {
                PixelFormat::Rgb
            }
            _ => {
                log::warn!("[BOOT] GOP Bitmask layout not Bgr/Rgb — refusing framebuffer");
                return None;
            }
        },
        uefi::proto::console::gop::PixelFormat::BltOnly => {
            log::warn!("[BOOT] GOP BltOnly mode has no linear framebuffer — refusing");
            return None;
        }
    };

    let fb_base = gop.frame_buffer().as_mut_ptr() as u64;
    let fb_size = gop.frame_buffer().size() as u64;

    // Contract bound: stride is pixels/line and must cover the width;
    // the whole raster at 32 bpp must fit the declared aperture size.
    // F-BOOT-REV-1-1 (boot-r1-corr): the bound is exact — a checked
    // product refuses a wrap instead of passing a truncated window,
    // and >u32 geometry refuses below instead of narrowing at the
    // handoff stores.
    let stride_px = stride as u64;
    let raster_bytes = stride_px
        .checked_mul(height as u64)
        .and_then(|px| px.checked_mul(4));
    if fb_base == 0
        || width == 0
        || height == 0
        || stride_px < width as u64
        || raster_bytes.map_or(true, |bytes| bytes > fb_size)
    {
        log::warn!("[BOOT] GOP framebuffer contract violated (stride*height*4 > size) — refusing");
        return None;
    }
    if width > u32::MAX as usize || height > u32::MAX as usize || stride > u32::MAX as usize {
        log::warn!("[BOOT] GOP framebuffer geometry exceeds the u32 handoff contract — refusing");
        return None;
    }

    Some(FramebufferInfo {
        address: fb_base,
        size: fb_size,
        width: width as u32,
        height: height as u32,
        stride: stride as u32,
        bytes_per_pixel: 4,
        pixel_format,
    })
}

/// Find the ACPI RSDP address from UEFI configuration tables.
fn find_rsdp() -> Option<u64> {
    // Use uefi::system::with_config_table to find RSDP
    // In uefi 0.33, we can iterate config tables via raw pointer
    let st_ptr = uefi::table::system_table_raw()?;
    let st = unsafe { st_ptr.as_ref() };
    let count = st.number_of_configuration_table_entries;
    let table_ptr = st.configuration_table;
    if table_ptr.is_null() || count == 0 {
        return None;
    }
    let entries = unsafe { core::slice::from_raw_parts(table_ptr, count) };
    for entry in entries {
        let guid = uefi::Guid::from(entry.vendor_guid);
        if guid == cfg::ACPI2_GUID || guid == cfg::ACPI_GUID {
            return Some(entry.vendor_table as u64);
        }
    }
    None
}
