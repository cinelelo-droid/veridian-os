//! SEC-01 / F-BH2-7: the producer must initialize BootInfo before borrowing it.
//! The real shared definition is used, rather than the PMM harness facade.
#[path = "../../../../shared/src/boot_info.rs"]
mod production;

use core::mem::{MaybeUninit, align_of, offset_of, size_of};
use production::{BootInfo, FramebufferInfo, MemoryRegion, MemoryRegionKind, PixelFormat};

fn assert_empty(info: &BootInfo) {
    assert_eq!(info.magic, 0);
    assert!(
        !info.is_valid(),
        "an unconfigured header must not pass the magic gate"
    );
    assert_eq!(info.memory_map.entry_count, 0);
    assert!(info.memory_map.regions().is_empty());
    for entry in &info.memory_map.entries {
        assert_eq!(entry.start, 0);
        assert_eq!(entry.size, 0);
        assert_eq!(entry.kind, MemoryRegionKind::Reserved);
    }
    assert!(info.framebuffer.is_none());
    assert!(info.rsdp_address.is_none());
    assert!(info.initrd_start.is_none());
    assert!(info.initrd_size.is_none());
    assert!(info.initramfs_start.is_none());
    assert!(info.initramfs_size.is_none());
    assert_eq!(info.kernel_phys_start, 0);
    assert_eq!(info.kernel_virt_start, 0);
    assert_eq!(info.kernel_size, 0);
    assert_eq!(info.kernel_stack_top, 0);
    assert_eq!(info.kernel_stack_size, 0);
    assert_eq!(info.reserved_count, 0);
    assert_eq!(info.reserved_ranges, [(0, 0); 24]);
}

#[test]
fn bootloader_initializes_storage_before_borrowing_boot_info_fields() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let source = std::fs::read_to_string(root.join("bootloader/src/main.rs")).unwrap();
    let compact: String = source.split_whitespace().collect();
    assert!(
        !compact.contains("&mut*(boot_info_physas*mutBootInfo)"),
        "F-BH2-7: a BootInfo reference is formed over uninitialized firmware pages"
    );
    let storage = compact.find("as*mutMaybeUninit<BootInfo>").unwrap();
    let initialized = compact.find("BootInfo::initialize_in(").unwrap();
    let first_field_use = compact.find("boot_info.add_reserved(").unwrap();
    assert!(storage < initialized && initialized < first_field_use);
}

#[test]
fn empty_handoff_has_no_resources_or_active_memory_entries() {
    const EMPTY: BootInfo = BootInfo::empty();
    assert_empty(&EMPTY);
}

#[test]
fn dirty_firmware_storage_is_initialized_in_place_without_touching_neighbors() {
    #[repr(C)]
    struct Guarded {
        before: u64,
        slot: MaybeUninit<BootInfo>,
        after: u64,
    }
    for poison in [0, 0x55, 0xaa, 0xff] {
        let mut guarded = Guarded {
            before: 0x1234_5678_90ab_cdef,
            slot: MaybeUninit::uninit(),
            after: 0xfedc_ba09_8765_4321,
        };
        let address = guarded.slot.as_mut_ptr();
        // SAFETY: the owned MaybeUninit may contain arbitrary bytes. No
        // BootInfo reference is formed until initialize_in returns one.
        unsafe { core::ptr::write_bytes(address.cast::<u8>(), poison, size_of::<BootInfo>()) };
        let info = BootInfo::initialize_in(&mut guarded.slot);
        assert_eq!(core::ptr::from_ref(info), address.cast_const());
        assert_empty(info);
        assert_eq!(guarded.before, 0x1234_5678_90ab_cdef);
        assert_eq!(guarded.after, 0xfedc_ba09_8765_4321);
    }
}

#[test]
fn initialization_discards_stale_resource_tags_and_reservations() {
    let mut slot = MaybeUninit::uninit();
    {
        let info = BootInfo::initialize_in(&mut slot);
        info.magic = BootInfo::MAGIC;
        info.kernel_phys_start = 0x20_0000;
        info.kernel_virt_start = 0xffff_ffff_8000_0000;
        info.kernel_size = 12345;
        info.kernel_stack_top = 0x8000;
        info.kernel_stack_size = 0x4000;
        info.framebuffer = Some(FramebufferInfo {
            address: 0x8000_0000,
            size: 4096,
            width: 32,
            height: 32,
            stride: 128,
            bytes_per_pixel: 4,
            pixel_format: PixelFormat::Rgb,
        });
        info.rsdp_address = Some(0xf0000);
        info.initrd_start = Some(0x1000);
        info.initrd_size = Some(123);
        info.initramfs_start = Some(0x2000);
        info.initramfs_size = Some(456);
        info.memory_map.add_region(MemoryRegion {
            start: 0x1000,
            size: 4096,
            kind: MemoryRegionKind::Usable,
        });
        assert!(info.add_reserved(0x1000, 0x2000));
        assert!(info.is_valid());
    }
    assert_empty(BootInfo::initialize_in(&mut slot));
}

#[test]
fn initialized_reservation_table_keeps_all_slots_and_refuses_overflow() {
    let mut slot = MaybeUninit::uninit();
    let info = BootInfo::initialize_in(&mut slot);
    for i in 0..24u64 {
        assert!(info.add_reserved(0x1000 + i * 4096, 0x2000 + i * 4096));
    }
    let saved = info.reserved_ranges;
    assert!(!info.add_reserved(0x20_0000, 0x20_1000));
    assert_eq!(info.reserved_count, 24);
    assert_eq!(info.reserved_ranges, saved);
}

#[test]
#[cfg(target_arch = "x86_64")]
fn boot_info_layout_matches_the_pre_fix_x86_64_handoff() {
    assert_eq!(size_of::<BootInfo>(), 6712);
    assert_eq!(align_of::<BootInfo>(), 8);
    let offsets = [
        offset_of!(BootInfo, magic),
        offset_of!(BootInfo, memory_map),
        offset_of!(BootInfo, framebuffer),
        offset_of!(BootInfo, kernel_phys_start),
        offset_of!(BootInfo, kernel_virt_start),
        offset_of!(BootInfo, kernel_size),
        offset_of!(BootInfo, rsdp_address),
        offset_of!(BootInfo, kernel_stack_top),
        offset_of!(BootInfo, kernel_stack_size),
        offset_of!(BootInfo, initrd_start),
        offset_of!(BootInfo, initrd_size),
        offset_of!(BootInfo, initramfs_start),
        offset_of!(BootInfo, initramfs_size),
        offset_of!(BootInfo, reserved_count),
        offset_of!(BootInfo, reserved_ranges),
    ];
    assert_eq!(
        offsets,
        [
            0, 8, 6160, 6200, 6208, 6216, 6224, 6240, 6248, 6256, 6272, 6288, 6304, 6320, 6328
        ]
    );
}
