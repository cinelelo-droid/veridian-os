//! Readonly GOP metadata handoff. Rendering and mode selection stay in ring3.
use crate::mm::address::{DIRECT_MAP_OFFSET, PhysAddr, VirtAddr};
use crate::mm::vmm::{PageFlags, PageTableManager};
use veridian_shared::boot_info::{DISPLAY_BOOT_INFO_VADDR, DisplayBootInfo};

pub(super) fn publish(vspace: &mut PageTableManager) -> Result<(), &'static str> {
    let Some(frame) = crate::mm::pmm::PMM.lock().allocate(0) else {
        return Err("[DISPLAY] metadata allocation failed");
    };
    let Some(address) = frame.as_u64().checked_add(DIRECT_MAP_OFFSET) else {
        let _ = crate::mm::pmm::PMM.lock().free(frame, 0);
        return Err("[DISPLAY] metadata direct-map overflow");
    };
    let mut info = DisplayBootInfo::absent();
    // SAFETY: boot information is published once before the init loader.
    if let Some(fb) = unsafe { crate::BOOT_INFO }.and_then(|boot| boot.framebuffer) {
        info = DisplayBootInfo::from_framebuffer(fb);
    }
    // SAFETY: this is our newly allocated, exclusive direct-mapped page.
    unsafe {
        core::ptr::write_bytes(address as *mut u8, 0, 4096);
        core::ptr::write(address as *mut DisplayBootInfo, info);
    }
    if vspace
        .map_page(
            VirtAddr(DISPLAY_BOOT_INFO_VADDR),
            PhysAddr::new(frame.as_u64()),
            PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE,
        )
        .is_err()
    {
        let _ = crate::mm::pmm::PMM.lock().free(frame, 0);
        return Err("[DISPLAY] metadata map failed");
    }
    crate::serial_println!(
        "[DISPLAY] readonly firmware metadata present={}",
        info.present
    );
    Ok(())
}
