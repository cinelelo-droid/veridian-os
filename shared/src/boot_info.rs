//! # Boot Information Structure
//!
//! Defines the `BootInfo` structure that the UEFI bootloader constructs
//! and passes to the kernel entry point. This is the sole communication
//! channel between bootloader and kernel — after `ExitBootServices()`,
//! no UEFI services are available.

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
    /// Number of bytes per scan line (may include padding).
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
    /// A fully initialized Rust value for producer setup, without live resources.
    ///
    /// The zero magic deliberately fails `is_valid`: the producer must populate
    /// the handoff and publish `MAGIC` before passing it to the kernel. This is
    /// typed initialization, not a promise that all object bytes (padding or
    /// inactive Option payloads) are initialized or suitable for serialization.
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

    /// Initialize firmware-provided storage before exposing a typed reference.
    /// As with `MaybeUninit::write`, any previous contents are not dropped.
    pub fn initialize_in(storage: &mut core::mem::MaybeUninit<Self>) -> &mut Self {
        storage.write(Self::empty())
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

    /// Validate the boot info magic number.
    pub fn is_valid(&self) -> bool {
        self.magic == Self::MAGIC
    }
}
