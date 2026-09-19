//! # I/O APIC Driver
//!
//! Configures hardware IRQ routing to processors.
//! Controls which IRQ goes to which processor with which vector.

use core::ptr::{read_volatile, write_volatile};

use crate::mm::address::DIRECT_MAP_OFFSET;

/// I/O APIC Register Addresses (Memory Mapped I/O).
/// `IOREGSEL` is the register select index (u8);
/// `IOWIN` is the data window for the selected register.
const IOREGSEL: usize = 0x00;
const IOWIN: usize = 0x10;

/// I/O APIC Register IDs.
const IOAPICID: u8 = 0x00;
const IOAPICVER: u8 = 0x01;
const IOAPICARB: u8 = 0x02;
const IOREDTBL_BASE: u8 = 0x10; // Interrupt Redirection Table starts at 0x10

/// Largest IRQ line this register-select model can program (24.8b/F-1).
/// An RTE occupies the register pair `IOREDTBL_BASE + 2*irq` — both
/// indices must stay inside the u8 IOREGSEL space, so the last
/// programmable line satisfies `0x10 + 2*irq + 1 == 0xFF`, i.e. `irq <=
/// 119`. The IDT-vector bound (`IRQ_BASE + irq <= 0xFF`, i.e. `irq <=
/// 223`) is looser — the RTE index is the real limit. Lines >= this
/// bound fail closed instead of truncating to u8 and silently
/// aliasing some other line's RTE.
pub const MAX_IRQ_LINE: u16 = (0x100 - IOREDTBL_BASE as u16) / 2;

/// Write to an I/O APIC register.
///
/// Selects the register using IOREGSEL, then writes 32-bit data to IOWIN.
/// # Safety
/// Must be called with a valid base address. Only one CPU should program
/// the I/O APIC at a time (caller must ensure mutual exclusion).
pub unsafe fn write_register(base: *mut u8, reg: u8, data: u32) {
    write_volatile(base.add(IOREGSEL) as *mut u32, reg as u32);
    write_volatile(base.add(IOWIN) as *mut u32, data);
}

/// Read from an I/O APIC register.
/// # Safety
/// Must be called with a valid base address.
pub unsafe fn read_register(base: *mut u8, reg: u8) -> u32 {
    write_volatile(base.add(IOREGSEL) as *mut u32, reg as u32);
    read_volatile(base.add(IOWIN) as *mut u32)
}

/// I/O APIC MMIO base — the *physical* address (ACPI MADT reports
/// 0xFEC0_0000 on every PC-compatible machine this kernel runs on).
pub const IOAPIC_PHYS: u64 = 0xFEC0_0000;

/// The MMIO dereference path, translated through the physmap: the
/// bootloader's 1-4 GiB identity entries are deliberately dropped in
/// `mm::init` step 4.5 (cache-alias hygiene on MMIO), so dereferencing
/// `IOAPIC_PHYS` raw is a guaranteed #PF — the mapped address is
/// `IOAPIC_PHYS + DIRECT_MAP_OFFSET` (the same accessor shape the
/// LAPIC/VT-d/HPET MMIO paths already use).
fn ioapic_virt_base() -> *mut u8 {
    (IOAPIC_PHYS + DIRECT_MAP_OFFSET) as *mut u8
}

/// Configure an IRQ routing in the I/O APIC.
///
/// Arguments:
/// - `irq`: IRQ number (0-119; see [`MAX_IRQ_LINE`])
/// - `vector`: Interrupt vector on the CPU (IDT entry)
/// - `dest_apic_id`: Target processor's APIC ID
/// - `masked`: Whether to mask (disable) the IRQ initially
///
/// Fails closed (typed error, no register write) when `irq` exceeds the
/// RTE index bound — the register-select index is a u8 and line numbers
/// ≥ 120 would overflow `IOREDTBL_BASE + 2*irq` and write to a random
/// RTE.
pub fn configure_irq(irq: u16, vector: u8, dest_apic_id: u8, masked: bool) -> Result<(), &'static str> {
    if irq >= MAX_IRQ_LINE {
        return Err("ioapic: IRQ line exceeds the RTE index bound");
    }
    let irq = u8::try_from(irq).map_err(|_| "ioapic: IRQ line out of range")?;
    let ioapic = ioapic_virt_base();

    // Calculate the Redirection Table Entry (RTE) index.
    // Each RTE is 64 bits (two 32-bit registers).
    // Post-check `irq < 120` makes `IOREDTBL_BASE + 2*irq + 1` ≤ 0xFF —
    // the u8 register index cannot overflow.
    let low_reg = IOREDTBL_BASE + 2 * irq;
    let high_reg = IOREDTBL_BASE + 2 * irq + 1;

    // Construct the RTE values.
    // Low 32 bits: Vector | Delivery Mode | Dest Mode | Polarity | Trigger | Mask
    // High 32 bits: Destination APIC ID (bits 56-63)
    let mask_bit = if masked { 1 << 16 } else { 0 };
    let low_value = vector as u32 | mask_bit; // Edge-triggered, Active-High, Fixed
    let high_value = (dest_apic_id as u32) << 24;

    unsafe {
        write_register(ioapic, high_reg, high_value);
        write_register(ioapic, low_reg, low_value);
    }
    Ok(())
}

/// Mask an IRQ (disable it).
pub fn mask(irq: u16) -> Result<(), &'static str> {
    if irq >= MAX_IRQ_LINE {
        return Err("ioapic: IRQ line exceeds the RTE index bound");
    }
    let irq = u8::try_from(irq).map_err(|_| "ioapic: IRQ line out of range")?;
    let ioapic = ioapic_virt_base();
    let low_reg = IOREDTBL_BASE + 2 * irq;
    unsafe {
        let current = read_register(ioapic, low_reg);
        write_register(ioapic, low_reg, current | (1 << 16));
    }
    Ok(())
}

/// Unmask an IRQ (enable it).
pub fn unmask(irq: u16) -> Result<(), &'static str> {
    if irq >= MAX_IRQ_LINE {
        return Err("ioapic: IRQ line exceeds the RTE index bound");
    }
    let irq = u8::try_from(irq).map_err(|_| "ioapic: IRQ line out of range")?;
    let ioapic = ioapic_virt_base();
    let low_reg = IOREDTBL_BASE + 2 * irq;
    unsafe {
        let current = read_register(ioapic, low_reg);
        write_register(ioapic, low_reg, current & !(1 << 16));
    }
    Ok(())
}
