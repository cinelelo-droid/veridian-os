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
    unsafe {
        core::arch::asm!("cli", options(nomem, nostack));
    }

    // Lane-04: release the COM1 wire so panic output cannot be gated
    // off mid-session.
    crate::syscall::set_guest_console_active(false);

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

    // Halt loop — CPU idles until physical reset
    loop {
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack));
        }
    }
}
