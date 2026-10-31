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
use crate::irqmutex::IrqMutex as Mutex;

/// Base I/O port for COM1.
const COM1_PORT: u16 = 0x3F8;
/// Base I/O port for COM2 — the lane04 guest-I/O transport: QEMU wires the
/// machine's second 16550 to the second `-serial` backend (unix socket in
/// the WSL2-KVM profile), and the SVM Linux model bridges the *guest's*
/// emulated COM2 onto this physical port.
const COM2_PORT: u16 = 0x2F8;

// UART register offsets from base port
const DATA_REG: u16 = 0; // Data register (read/write)
const INT_ENABLE_REG: u16 = 1; // Interrupt Enable Register
const FIFO_CTRL_REG: u16 = 2; // FIFO Control Register
const LINE_CTRL_REG: u16 = 3; // Line Control Register
const MODEM_CTRL_REG: u16 = 4; // Modem Control Register
const LINE_STATUS_REG: u16 = 5; // Line Status Register
const SCRATCH_REG: u16 = 7; // Scratch Register (16550A+, presence probe)

/// Bit 0 of Line Status Register: Data Ready (receiver holding non-empty)
const LSR_DR: u8 = 1 << 0;
/// Bit 5 of Line Status Register: Transmitter Holding Register Empty
const LSR_THRE: u8 = 1 << 5;

/// Global serial writer protected by a spinlock.
pub static SERIAL: Mutex<SerialPort> = Mutex::new(SerialPort::new(COM1_PORT));
/// COM2 transport port. Polled (never IRQ-driven) and owned exclusively by
/// the hypervisor Linux-guest model — the diagnostic `SERIAL` stream stays
/// on COM1 and this port carries raw guest ttyS1 bytes both directions.
/// Locking mirrors `SERIAL`; the SVM exit loop is single-threaded so
/// contention is theoretical, but the port must not alias with COM1 writes.
pub static SERIAL2: Mutex<SerialPort> = Mutex::new(SerialPort::new(COM2_PORT));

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

    /// Presence probe for a 16550A-class UART: the scratch register is
    /// read/write on real silicon and on QEMU's isa-serial. An absent port
    /// floats the bus (reads 0xFF, writes dropped), so a two-pattern
    /// write/read-back is a reliable detector. Does not disturb the
    /// diagnostic console — used only for the optional COM2 transport.
    pub fn probe(&self) -> bool {
        unsafe {
            outb(self.base + SCRATCH_REG, 0xA5);
            if inb(self.base + SCRATCH_REG) != 0xA5 {
                return false;
            }
            outb(self.base + SCRATCH_REG, 0x5A);
            if inb(self.base + SCRATCH_REG) != 0x5A {
                return false;
            }
            outb(self.base + SCRATCH_REG, 0x00);
            true
        }
    }

    /// Minimal polled-transport init for a secondary UART: 115200 8N1,
    /// FIFO on+cleared, all IRQs masked (the caller polls LSR), modem
    /// control dropped to DTR|RTS only — no loopback, no OUT2 IRQ gate.
    /// Deliberately *not* the `init()` self-test sequence: a transport
    /// port must not loop TX into RX.
    pub fn init_transport(&self) {
        unsafe {
            outb(self.base + INT_ENABLE_REG, 0x00); // polled only
            outb(self.base + LINE_CTRL_REG, 0x80); // DLAB
            outb(self.base + DATA_REG, 0x01); // divisor low = 115200
            outb(self.base + INT_ENABLE_REG, 0x00); // divisor high
            outb(self.base + LINE_CTRL_REG, 0x03); // 8N1, DLAB clear
            outb(self.base + FIFO_CTRL_REG, 0x07); // FIFO on, clear RX+TX
            outb(self.base + MODEM_CTRL_REG, 0x03); // DTR|RTS, no loopback
        }
    }

    /// Non-blocking receive: one byte when the receiver holding register
    /// is non-empty (LSR.DR), `None` otherwise. The caller drains once per
    /// poll tick. Callers MUST gate polling on a successful `probe()`:
    /// on an absent port LSR floats to 0xFF (DR set) and this would
    /// return a phantom 0xFF byte on every call.
    pub fn try_read(&self) -> Option<u8> {
        unsafe {
            if (inb(self.base + LINE_STATUS_REG) & LSR_DR) != 0 {
                Some(inb(self.base + DATA_REG))
            } else {
                None
            }
        }
    }

    /// Raw line-status snapshot — bounded diagnostics for polled
    /// transports (the gcp-serial bridge heartbeat prints this so a silent
    /// wire run can tell "pump dead" from "no bytes delivered").
    pub fn lsr(&self) -> u8 {
        unsafe { inb(self.base + LINE_STATUS_REG) }
    }

    /// Wait until the transmitter holding register is empty, then send a byte.
    ///
    /// Lane-04 guest-console wire gate: while `SYS_GUEST_RUN` owns the
    /// COM1 wire (`syscall::guest_console_active`), host-side COM1
    /// bytes reach the klog mirror only — never the UART — so kernel
    /// logs and init's `SYS_PRINT` stream cannot shred the guest's
    /// byte-exact console stream (measured: `[registry] ...` IPC logs
    /// interleaved mid-command on 2026-10-21). The bridge mirror calls
    /// `write_byte_raw` to stay on the wire; fatal paths clear the flag
    /// first. SERIAL2 (COM2) is never gated — the scripted transport
    /// keeps working in parallel.
    pub fn write_byte(&self, byte: u8) {
<<<<<<< HEAD
        // Stall watchdog mute window (SYS_STALLWATCH OP_MUTE /
        // 'stallwatch mute'): operator-scheduled COM1 silence used to
        // induce a real stall for evidence runs. The byte drops BEFORE
        // the klog mirror - a muted byte was never "said", matching the
        // mid-print wedge signature exactly.
        if self.base == COM1_PORT && crate::stallwatch::com1_muted() {
            crate::stallwatch::note_mute_drop();
            return;
        }
        // Lane-01 klog mirror: the byte counts as "said" when queued,
        // not when the UART finishes shifting it out. COM1 only -
        // SERIAL2 carries the guest transport (user I/O, not kernel
        // diagnostics).
=======
        if self.base == COM1_PORT && crate::syscall::guest_console_active() {
            crate::klog::KLOG.push(byte);
            return;
        }
        self.write_byte_raw(byte);
    }

    /// Ungated UART write — klog mirror + wire, unconditionally. The
    /// lane-04 COM1<->COM2 bridge sends guest traffic through here so
    /// the operator's wire stays byte-exact while host diagnostics
    /// stand down.
    pub fn write_byte_raw(&self, byte: u8) {
        // Lane-01 klog mirror: the byte counts as "said" when queued, not
        // when the UART finishes shifting it out. COM1 only — SERIAL2
        // carries the guest transport (user I/O, not kernel diagnostics).
>>>>>>> 5a1505bda (feat(lane04): interactive guest console proven live — COM1 wire gate + launch-stack underflow fix)
        if self.base == COM1_PORT {
            crate::klog::KLOG.push(byte);
        }
        unsafe {
            // Busy-wait for transmitter to be ready
            while (inb(self.base + LINE_STATUS_REG) & LSR_THRE) == 0 {
                core::hint::spin_loop();
            }
            outb(self.base + DATA_REG, byte);
        }
        // Stall watchdog (unconditional): COM1 traffic is the wedge's
        // liveness heartbeat — bump per emitted byte so a silent span is
        // measurable whether or not the dump is armed. COM2 carries the
        // guest transport and must not count (silent by design).
        if self.base == COM1_PORT {
            crate::stallwatch::UART_BYTE_SEQ
                .fetch_add(1, core::sync::atomic::Ordering::Relaxed);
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
