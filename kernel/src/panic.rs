//! # Panic Handler
//!
//! `no_std` kernel panic handler. Outputs panic information to serial
//! (and framebuffer if available) then halts the CPU.
//!
//! Rust requires a `#[panic_handler]` in `no_std` environments.
//! This is the only panic handler in the entire kernel.

use core::panic::PanicInfo;

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    // Disable interrupts immediately to prevent further damage
    // SAFETY: `cli` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!("cli", options(nomem, nostack));
    }

    crate::serial_println!();
    crate::serial_println!("╔══════════════════════════════════════════════════╗");
    crate::serial_println!("║            KERNEL PANIC                          ║");
    crate::serial_println!("╠══════════════════════════════════════════════════╣");

    if let Some(location) = info.location() {
        crate::serial_println!(
            "║ Location: {}:{:>3}:{:>3}",
            location.file(),
            location.line(),
            location.column()
        );
    }

    if let Some(message) = info.message().as_str() {
        crate::serial_println!("║ Message:  {}", message);
    } else {
        crate::serial_println!("║ Message:  {}", info.message());
    }

    crate::serial_println!("╚══════════════════════════════════════════════════╝");
    crate::serial_println!();
    crate::serial_println!("[FATAL] System halted. Reset required.");

    // n-U-2 (R0_14 U-4): while COM1 is claim-owned the banner above went
    // to the held ring — dump its tail on the wire so a panic under
    // claim stays legible. No-op when the UART was never claimed this
    // boot, so an unclaimed panic's output is byte-identical.
    crate::serial::dump_held_ring();

    // Halt loop — CPU idles until physical reset
    loop {
        // SAFETY: `hlt` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack));
        }
    }
}
