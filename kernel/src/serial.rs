//! # UART 16550 Serial Port Driver
//!
//! Minimal driver for the 16550-compatible UART (COM1 at I/O port 0x3F8).
//! This is the primary early-boot diagnostic output channel.
//! QEMU maps this to the host terminal via `-serial stdio`.
//!
//! ## Safety
//! Port I/O operations are inherently unsafe as they directly interact
//! with hardware. All unsafe operations are encapsulated in safe abstractions.

use core::fmt;
use spin::Mutex;

/// Base I/O port for COM1.
const COM1_PORT: u16 = 0x3F8;

// UART register offsets from base port
const DATA_REG: u16 = 0; // Data register (read/write)
const INT_ENABLE_REG: u16 = 1; // Interrupt Enable Register
const FIFO_CTRL_REG: u16 = 2; // FIFO Control Register
const LINE_CTRL_REG: u16 = 3; // Line Control Register
const MODEM_CTRL_REG: u16 = 4; // Modem Control Register
const LINE_STATUS_REG: u16 = 5; // Line Status Register

/// Bit 5 of Line Status Register: Transmitter Holding Register Empty
const LSR_THRE: u8 = 1 << 5;

/// Global serial writer protected by a spinlock.
pub static SERIAL: Mutex<SerialPort> = Mutex::new(SerialPort::new(COM1_PORT));

/// A 16550-compatible UART serial port.
pub struct SerialPort {
    base: u16,
}

impl SerialPort {
    /// Create a new serial port instance (does not initialize hardware).
    pub const fn new(base: u16) -> Self {
        Self { base }
    }

    /// Initialize the UART hardware.
    ///
    /// Configures: 115200 baud, 8N1 (8 data bits, no parity, 1 stop bit),
    /// FIFO enabled with 14-byte threshold.
    pub fn init(&self) {
        unsafe {
            // Disable all interrupts
            outb(self.base + INT_ENABLE_REG, 0x00);

            // Enable DLAB (Divisor Latch Access Bit) to set baud rate
            outb(self.base + LINE_CTRL_REG, 0x80);

            // Set divisor to 1 (115200 baud) — low byte
            outb(self.base + DATA_REG, 0x01);
            // High byte of divisor
            outb(self.base + INT_ENABLE_REG, 0x00);

            // Disable DLAB, set 8 bits, no parity, 1 stop bit (8N1)
            outb(self.base + LINE_CTRL_REG, 0x03);

            // Enable FIFO, clear buffers, 14-byte threshold
            outb(self.base + FIFO_CTRL_REG, 0xC7);

            // Enable IRQs, set RTS/DSR
            outb(self.base + MODEM_CTRL_REG, 0x0B);

            // Set to loopback mode for self-test
            outb(self.base + MODEM_CTRL_REG, 0x1E);

            // Send test byte
            outb(self.base + DATA_REG, 0xAE);

            // Verify loopback received correctly
            if inb(self.base + DATA_REG) != 0xAE {
                // Serial port failed self-test — continue anyway for QEMU
                // (some emulators don't implement loopback perfectly)
            }

            // Exit loopback mode, enable normal operation with IRQs
            outb(self.base + MODEM_CTRL_REG, 0x0F);
        }
    }

    /// Wait until the transmitter holding register is empty, then send a byte.
    pub fn write_byte(&self, byte: u8) {
        unsafe {
            // Busy-wait for transmitter to be ready
            while (inb(self.base + LINE_STATUS_REG) & LSR_THRE) == 0 {
                core::hint::spin_loop();
            }
            outb(self.base + DATA_REG, byte);
        }
    }

    /// Write a string to the serial port.
    pub fn write_string(&self, s: &str) {
        for byte in s.bytes() {
            // Convert \n to \r\n for terminal compatibility
            if byte == b'\n' {
                self.write_byte(b'\r');
            }
            self.write_byte(byte);
        }
    }
}

impl fmt::Write for SerialPort {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.write_string(s);
        Ok(())
    }
}

/// Lock-free emergency write to COM1 — bypasses the `SERIAL` mutex so it
/// can report from inside exception handlers even when a preempted
/// `serial_print!` still holds the lock (the normal path would deadlock
/// and leave the machine hung with no diagnostics). Safe to call from
/// `forbid(unsafe_code)` modules; bytes interleave with in-flight prints.
pub fn emergency_write_str(s: &str) {
    SerialPort::new(COM1_PORT).write_string(s);
}

/// Emergency-write a u64 as 16 hex digits (no fmt machinery, no lock).
pub fn emergency_write_hex(v: u64) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut buf = [0u8; 16];
    for i in 0..16 {
        buf[i] = HEX[((v >> ((15 - i) * 4)) & 0xF) as usize];
    }
    if let Ok(s) = core::str::from_utf8(&buf) {
        emergency_write_str(s);
    }
}

// ─── x86 Port I/O Primitives ───────────────────────────────────────────

/// Write a byte to an I/O port.
///
/// # Safety
/// The caller must ensure the port address is valid and the write
/// will not cause undefined hardware behavior.
#[inline(always)]
unsafe fn outb(port: u16, value: u8) {
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
}

/// Read a byte from an I/O port.
///
/// # Safety
/// The caller must ensure the port address is valid.
#[inline(always)]
unsafe fn inb(port: u16) -> u8 {
    let value: u8;
    unsafe {
        core::arch::asm!(
            "in al, dx",
            in("dx") port,
            out("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
    value
}

// ─── Macros for convenient serial output ────────────────────────────────

/// Print to the serial port (COM1).
#[macro_export]
macro_rules! serial_print {
    ($($arg:tt)*) => {{
        use core::fmt::Write;
        let rflags: u64;
        unsafe {
            core::arch::asm!("pushfq", "pop {}", out(reg) rflags, options(nomem, preserves_flags));
        }
        let was_enabled = (rflags & (1 << 9)) != 0;
        if was_enabled {
            unsafe {
                core::arch::asm!("cli", options(nomem, nostack, preserves_flags));
            }
        }
        let _ = write!($crate::serial::SERIAL.lock(), $($arg)*);
        if was_enabled {
            unsafe {
                core::arch::asm!("sti", options(nomem, nostack, preserves_flags));
            }
        }
    }};
}

/// Print to the serial port with a newline.
#[macro_export]
macro_rules! serial_println {
    () => ($crate::serial_print!("\n"));
    ($($arg:tt)*) => ($crate::serial_print!("{}\n", format_args!($($arg)*)));
}
