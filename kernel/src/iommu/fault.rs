//! Conservative IOMMU fault/event logging helpers.

pub fn log_intel_fault_status(unit: usize, fsts: u32, frcd_low: u64, frcd_high: u64) {
    if fsts == 0 {
        crate::serial_println!("[IOMMU][VT-d] unit={} fault status clear", unit);
        return;
    }

    let source_id = (frcd_high & 0xffff) as u16;
    let reason = ((frcd_high >> 32) & 0xff) as u8;
    crate::serial_println!(
        "[IOMMU][VT-d] unit={} fault status={:#010x} source_id={:#06x} reason={:#04x} frcd_low={:#018x} frcd_high={:#018x}",
        unit,
        fsts,
        source_id,
        reason,
        frcd_low,
        frcd_high
    );
}

pub fn log_amd_event_status(unit: usize, status: u64) {
    if status == 0 {
        crate::serial_println!("[IOMMU][AMD-Vi] unit={} event status clear", unit);
    } else {
        crate::serial_println!(
            "[IOMMU][AMD-Vi] unit={} event status raw={:#018x}",
            unit,
            status
        );
    }
}
