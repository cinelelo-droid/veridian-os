//! # Boot Information Structure
//!
//! Defines the `BootInfo` structure that the UEFI bootloader constructs
//! and passes to the kernel entry point. This is the sole communication
//! channel between bootloader and kernel — after `ExitBootServices()`,
//! no UEFI services are available.
//! Freeze status: frozen verbatim — R0.12 (Phase 40.2, `docs/ring0/ABI-FREEZE-1.0.md` §7).

/// Maximum number of memory map entries we support.
pub const MAX_MEMORY_MAP_ENTRIES: usize = 256;

/// Describes a contiguous region of physical memory.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct MemoryRegion {
    /// Physical start address of this region (page-aligned).
    pub start: u64,
    /// Size of this region in bytes.
    pub size: u64,
    /// Type/purpose of this memory region.
    pub kind: MemoryRegionKind,
}

/// Classification of physical memory regions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum MemoryRegionKind {
    /// Usable RAM — available for the kernel's PMM.
    Usable = 0,
    /// Reserved by firmware or hardware — do not touch.
    Reserved = 1,
    /// ACPI reclaimable — can be freed after ACPI tables are parsed.
    AcpiReclaimable = 2,
    /// ACPI NVS — must be preserved across sleep states.
    AcpiNvs = 3,
    /// Memory-mapped I/O region.
    Mmio = 4,
    /// Bootloader code/data — can be reclaimed after kernel init.
    BootloaderReclaimable = 5,
    /// Kernel code and data — already loaded here.
    KernelAndModules = 6,
    /// Framebuffer memory — mapped for display.
    Framebuffer = 7,
}

/// Physical memory map passed from bootloader to kernel.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct MemoryMap {
    /// Number of valid entries in the `entries` array.
    pub entry_count: u32,
    _padding: u32,
    /// Array of memory region descriptors.
    pub entries: [MemoryRegion; MAX_MEMORY_MAP_ENTRIES],
}

impl MemoryMap {
    /// Create an empty memory map.
    pub const fn empty() -> Self {
        Self {
            entry_count: 0,
            _padding: 0,
            entries: [MemoryRegion {
                start: 0,
                size: 0,
                kind: MemoryRegionKind::Reserved,
            }; MAX_MEMORY_MAP_ENTRIES],
        }
    }

    /// Returns a slice of valid memory regions.
    ///
    /// Defensive: clamps `entry_count` to `MAX_MEMORY_MAP_ENTRIES` to prevent
    /// OOB panic if the field is corrupted or set directly by a buggy
    /// bootloader (bypassing `add_region`'s assert).
    pub fn regions(&self) -> &[MemoryRegion] {
        let count = core::cmp::min(self.entry_count as usize, MAX_MEMORY_MAP_ENTRIES);
        &self.entries[..count]
    }

    /// Add a memory region entry. Panics if the map is full.
    pub fn add_region(&mut self, region: MemoryRegion) {
        let idx = self.entry_count as usize;
        assert!(idx < MAX_MEMORY_MAP_ENTRIES, "Memory map overflow");
        self.entries[idx] = region;
        self.entry_count += 1;
    }
}

/// Information about the GOP framebuffer for display output.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct FramebufferInfo {
    /// Physical address of the framebuffer base.
    pub address: u64,
    /// Total size of the framebuffer in bytes.
    pub size: u64,
    /// Horizontal resolution in pixels.
    pub width: u32,
    /// Vertical resolution in pixels.
    pub height: u32,
    /// Number of pixel elements per scan line (may include padding).
    /// The consumer does `*mut u32` arithmetic: `y * stride + x` is a
    /// pixel offset, not a byte offset.
    pub stride: u32,
    /// Bytes per pixel (typically 4 for 32-bit color).
    pub bytes_per_pixel: u32,
    /// Pixel format specification.
    pub pixel_format: PixelFormat,
}

/// Framebuffer pixel format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum PixelFormat {
    /// 32-bit: Blue[0:7], Green[8:15], Red[16:23], Reserved[24:31]
    Bgr = 0,
    /// 32-bit: Red[0:7], Green[8:15], Blue[16:23], Reserved[24:31]
    Rgb = 1,
}

/// Master boot information structure passed from bootloader to kernel.
///
/// This structure is allocated by the bootloader in a memory region
/// marked as `BootloaderReclaimable` and its physical address is passed
/// to the kernel entry point.
///
/// F-SHARED-1-5 disposition (a-shared-corr): the `#[repr(C)]` claim on
/// this struct fixes the OUTER field order and alignment only. The
/// `Option<FramebufferInfo>` and `Option<u64>` fields are repr(Rust)
/// sub-layouts — their tag/payload packing is toolchain-determined
/// (niche optimization), consistent for the in-tree bootloader+kernel
/// pair built by one toolchain, but NOT a foreign-writer-safe ABI: a
/// non-Rust bootloader must not assume Rust's `Option` layout. A real
/// version/length handshake stays deferred per F-BOOT-1-10 below.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct BootInfo {
    /// Magic number for validation: `0x5645_5249_4449_414E` ("VERIDIAN")
    pub magic: u64,
    /// Physical memory map.
    pub memory_map: MemoryMap,
    /// GOP framebuffer information (if available).
    pub framebuffer: Option<FramebufferInfo>,
    /// Physical address where the kernel image was loaded.
    pub kernel_phys_start: u64,
    /// Virtual address the kernel is mapped to (Higher Half).
    pub kernel_virt_start: u64,
    /// Size of the kernel image in bytes.
    pub kernel_size: u64,
    /// Physical address of the ACPI RSDP (for APIC and hardware discovery).
    pub rsdp_address: Option<u64>,
    /// Physical address of the top of the initial kernel stack.
    pub kernel_stack_top: u64,
    /// Size of the initial kernel stack in bytes.
    pub kernel_stack_size: u64,
    /// Physical address of the initial ramdisk (init process).
    pub initrd_start: Option<u64>,
    /// Size of the initial ramdisk in bytes.
    pub initrd_size: Option<u64>,
    /// Physical address of the additional tar archive (initramfs).
    pub initramfs_start: Option<u64>,
    /// Size of the additional tar archive in bytes.
    pub initramfs_size: Option<u64>,
    /// Explicit physical ranges the kernel must NEVER allocate from
    /// (S7a fix: bootloader allocations — boot page tables, BootInfo frame,
    /// exit-boot memory-map buffer, stack, initrd, initramfs — recorded at
    /// allocation time; count of valid entries in `reserved_ranges`).
    pub reserved_count: u32,
    /// Explicit reserved physical ranges `[start, end)` — bounded, no heap.
    pub reserved_ranges: [(u64, u64); 24],
}

impl BootInfo {
    /// Create fully initialized storage, not yet marked ready for handoff.
    pub const fn empty() -> Self {
        Self {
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
        }
    }

    /// Record an explicit reserved physical range (bootloader allocations).
    /// Returns false when the bounded array is full (C-7: callers must treat
    /// a false return as a boot-stopping fault — dropping a live range is
    /// NOT fail-closed).
    pub fn add_reserved(&mut self, start: u64, end: u64) -> bool {
        if (self.reserved_count as usize) < self.reserved_ranges.len() && end > start {
            self.reserved_ranges[self.reserved_count as usize] = (start, end);
            self.reserved_count += 1;
            true
        } else {
            false
        }
    }
}

impl BootInfo {
    /// The magic number identifying a valid BootInfo: "VERIDIAN" in ASCII hex.
    pub const MAGIC: u64 = 0x5645_5249_4449_414E;

    /// Validate the handoff: the magic plus every bound/field
    /// consistency check the frozen layout can express — a single
    /// magic compare alone cannot reject a structurally inconsistent
    /// handoff. (F-BOOT-1-10: a real version/length handshake is a
    /// repr(C) layout change, deferred to the next ABI amendment
    /// cycle; this strengthens within the existing fields only.)
    pub fn is_valid(&self) -> bool {
        self.magic == Self::MAGIC
            && self.memory_map.entry_count <= MAX_MEMORY_MAP_ENTRIES as u32
            && (self.reserved_count as usize) <= self.reserved_ranges.len()
            && self.kernel_size != 0
            && self.kernel_stack_size != 0
            && self.kernel_stack_top != 0
            && self.initrd_start.is_some() == self.initrd_size.is_some()
            && self.initramfs_start.is_some() == self.initramfs_size.is_some()
            && match &self.framebuffer {
                Some(fb) => {
                    // F-INIT-1-3: fb.size joins the contract — nonzero,
                    // `address + size` cannot wrap, and the span must
                    // end inside the direct-map reach (phys < 2^47) so
                    // the kernel's `(fb.size + 4095) / 4096` page loop
                    // and translate cannot wrap. The raster bound the
                    // bootloader checked at fill time is re-asserted
                    // here at the trust edge.
                    fb.address != 0
                        && fb.size != 0
                        && fb.width != 0
                        && fb.height != 0
                        && fb.stride >= fb.width
                        && fb.bytes_per_pixel == 4
                        && fb.address
                            .checked_add(fb.size)
                            .is_some_and(|end| end <= (1u64 << 47))
                        && (fb.stride as u64)
                            .checked_mul(fb.height as u64)
                            .and_then(|px| px.checked_mul(u64::from(fb.bytes_per_pixel)))
                            .is_some_and(|need| need <= fb.size)
                }
                None => true,
            }
            // corr-w25-shared (F-SHR-2): the covered entries are
            // checked too — a magic-valid handoff may not publish
            // wrapping, empty, or inverted spans to the PMM. Every
            // covered MemoryRegion carries a nonzero size and a
            // non-wrapping `start + size`; every covered reserved
            // pair is strictly increasing (`end > start`, the
            // writer-side rule re-asserted on the read path). Both
            // slices ride the count bounds proven above.
            && self.memory_map.entries[..self.memory_map.entry_count as usize]
                .iter()
                .all(|r| r.size != 0 && r.start.checked_add(r.size).is_some())
            && self.reserved_ranges[..self.reserved_count as usize]
                .iter()
                .all(|&(start, end)| end > start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::MaybeUninit;

    fn assert_empty(info: &BootInfo) {
        assert_eq!(info.magic, 0);
        assert!(!info.is_valid());
        assert_eq!(info.memory_map.entry_count, 0);
        assert_eq!(info.memory_map._padding, 0);
        assert!(info.memory_map.regions().is_empty());
        for region in &info.memory_map.entries {
            assert_eq!(region.start, 0);
            assert_eq!(region.size, 0);
            assert_eq!(region.kind, MemoryRegionKind::Reserved);
        }
        assert!(info.framebuffer.is_none());
        assert_eq!(info.kernel_phys_start, 0);
        assert_eq!(info.kernel_virt_start, 0);
        assert_eq!(info.kernel_size, 0);
        assert!(info.rsdp_address.is_none());
        assert_eq!(info.kernel_stack_top, 0);
        assert_eq!(info.kernel_stack_size, 0);
        assert!(info.initrd_start.is_none());
        assert!(info.initrd_size.is_none());
        assert!(info.initramfs_start.is_none());
        assert!(info.initramfs_size.is_none());
        assert_eq!(info.reserved_count, 0);
        assert_eq!(info.reserved_ranges, [(0, 0); 24]);
    }

    #[test]
    fn initialize_uninitialized_storage() {
        let mut storage = MaybeUninit::<BootInfo>::uninit();
        let info = storage.write(BootInfo::empty());
        assert_empty(info);
    }

    #[test]
    fn initialize_dirty_firmware_storage() {
        let mut storage = MaybeUninit::<BootInfo>::uninit();
        // Arbitrary firmware bytes must never become typed enum/Option values.
        unsafe {
            storage
                .as_mut_ptr()
                .cast::<u8>()
                .write_bytes(0xFF, core::mem::size_of::<BootInfo>());
        }
        let storage_ptr = &raw mut storage;
        let info = unsafe { &mut *storage_ptr }.write(BootInfo::empty());
        assert_empty(info);
    }

    #[test]
    fn initialized_reservations_remain_fail_closed() {
        let mut storage = MaybeUninit::<BootInfo>::uninit();
        let info = storage.write(BootInfo::empty());
        assert!(!info.add_reserved(0x2000, 0x1000));
        assert!(!info.add_reserved(0x1000, 0x1000));
        assert_eq!(info.reserved_count, 0);
        for index in 0..info.reserved_ranges.len() {
            let start = (index as u64 + 1) * 4096;
            assert!(info.add_reserved(start, start + 4096));
            assert_eq!(info.reserved_ranges[index], (start, start + 4096));
        }
        let ranges = info.reserved_ranges;
        assert!(!info.add_reserved(0x100000, 0x101000));
        assert_eq!(info.reserved_count as usize, ranges.len());
        assert_eq!(info.reserved_ranges, ranges);
    }
}
