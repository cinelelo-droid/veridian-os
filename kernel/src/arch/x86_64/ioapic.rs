//! # I/O APIC (Input/Output Advanced Programmable Interrupt Controller) Driver
//!
//! Replaces the legacy 8259 PIC for routing hardware interrupts (e.g. keyboard, serial).
//! MMIO base address is typically 0xFEC00000.

use crate::mm::address::DIRECT_MAP_OFFSET;

const IOAPIC_BASE: u64 = 0xFEC00000;

/// MMIO offsets for register selection and window access.
const IOREGSEL: u64 = 0x00;
const IOWIN: u64 = 0x10;

/// I/O APIC Register Addresses.
const IOAPICVER: u8 = 0x01;
const IOREDTBL_BASE: u8 = 0x10;

/// Highest IRQ index whose redirection-entry register offset still fits the
/// 8-bit IOREGSEL index (`0x10 + 2*irq` must not wrap a `u8`).
const MAX_PROGRAMMABLE_IRQ: u8 = 0x7F;

/// Highest valid redirection-table index reported by the device
/// (IOAPICVER bits 23:16). Returns 0 when the register reads back all
/// ones — i.e. there is no usable I/O APIC at the legacy MMIO window.
fn max_redirection_index() -> u8 {
    let ver = unsafe { read_register(IOAPICVER) };
    if ver == u32::MAX {
        return 0;
    }
    ((ver >> 16) & 0xFF) as u8
}

/// True when `irq` has a real redirection entry on this device AND the
/// entry's register offset cannot overflow the 8-bit register index.
///
/// Syscall entry points feed cap-controlled values (up to 255) into
/// `configure_irq`/`mask`/`unmask`; without this bound the `2 * irq`
/// register arithmetic wraps a `u8` (debug panic / wrong RTE in release)
/// or selects past the end of the device's redirection table.
pub fn irq_in_range(irq: u8) -> bool {
    irq <= max_redirection_index() && irq <= MAX_PROGRAMMABLE_IRQ
}

/// Read a 32-bit register from the I/O APIC.
pub unsafe fn read_register(reg: u8) -> u32 {
    let ioapic = (IOAPIC_BASE + DIRECT_MAP_OFFSET) as *mut u32;
    unsafe {
        // Write register index to IOREGSEL
        ioapic.add(IOREGSEL as usize / 4).write_volatile(reg as u32);
        // Read register value from IOWIN
        ioapic.add(IOWIN as usize / 4).read_volatile()
    }
}

/// Write a 32-bit register to the I/O APIC.
pub unsafe fn write_register(reg: u8, val: u32) {
    let ioapic = (IOAPIC_BASE + DIRECT_MAP_OFFSET) as *mut u32;
    unsafe {
        // Write register index to IOREGSEL
        ioapic.add(IOREGSEL as usize / 4).write_volatile(reg as u32);
        // Write register value to IOWIN
        ioapic.add(IOWIN as usize / 4).write_volatile(val);
    }
}

/// Configure an Interrupt Redirection Table Entry (RTE).
///
/// Each RTE is 64-bits and spans two 32-bit registers starting at 0x10 + 2*irq.
pub fn configure_irq(irq: u8, vector: u8, dest_apic_id: u8, masked: bool) {
    if !irq_in_range(irq) {
        crate::serial_println!("[IOAPIC] configure_irq: IRQ {} out of range", irq);
        return;
    }
    let low_reg = IOREDTBL_BASE + 2 * irq;
    let high_reg = IOREDTBL_BASE + 2 * irq + 1;

    // Delivery Mode: 000 (Fixed)
    // Destination Mode: 0 (Physical)
    // Pin Polarity: 0 (Active High)
    // Trigger Mode: 0 (Edge Triggered)
    let mut low = vector as u32;
    if masked {
        low |= 1 << 16; // Bit 16: Mask
    }

    let high = (dest_apic_id as u32) << 24; // Bits 56-63: Destination APIC ID

    unsafe {
        write_register(low_reg, low);
        write_register(high_reg, high);
    }
}

/// Mask a specific IRQ line.
pub fn mask(irq: u8) {
    if !irq_in_range(irq) {
        return;
    }
    let low_reg = IOREDTBL_BASE + 2 * irq;
    unsafe {
        let val = read_register(low_reg);
        write_register(low_reg, val | (1 << 16));
    }
}

/// Unmask a specific IRQ line.
pub fn unmask(irq: u8) {
    if !irq_in_range(irq) {
        return;
    }
    let low_reg = IOREDTBL_BASE + 2 * irq;
    unsafe {
        let val = read_register(low_reg);
        write_register(low_reg, val & !(1 << 16));
    }
}
