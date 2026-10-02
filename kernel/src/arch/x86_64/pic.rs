//! # 8259 PIC (Programmable Interrupt Controller)
//!
//! Remaps the legacy 8259 PIC IRQs to avoid collision with CPU exceptions.
//! IRQ 0-7 → vectors 32-39 (master PIC)
//! IRQ 8-15 → vectors 40-47 (slave PIC)

const PIC1_DATA: u16 = 0x21;
const PIC2_DATA: u16 = 0xA1;

/// Base vector for hardware IRQs after remapping.
pub const IRQ_BASE: u8 = 32;

/// Write a byte to an I/O port.
#[inline]
// SAFETY: contract -- `port`/`val` name an implemented I/O port; ring-0 op on declared operands.
unsafe fn outb(port: u16, val: u8) {
    // SAFETY: `out dx, al` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack));
    }
}

/// Disable the 8259 PIC (when switching to APIC).
pub fn disable() {
    // SAFETY: callee contract -- `port` names an implemented I/O port.
    unsafe {
        outb(PIC1_DATA, 0xFF);
        outb(PIC2_DATA, 0xFF);
    }
}
