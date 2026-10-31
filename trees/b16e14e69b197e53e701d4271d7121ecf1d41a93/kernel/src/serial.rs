//! # UART 16550 Serial Port Driver
//!
//! Minimal driver for the 16550-compatible UART (COM1 at I/O port 0x3F8).
//! This is the primary early-boot diagnostic output channel.
//! QEMU maps this to the host terminal via `-serial stdio`.
//!
//! ## Safety
//! Port I/O operations are inherently unsafe as they directly interact
//! with hardware. All unsafe operations are encapsulated in safe abstractions.

use core::cell::UnsafeCell;
use core::fmt;
<<<<<<< HEAD
use core::sync::atomic::{AtomicUsize, Ordering};
use spin::Mutex;
=======
use crate::irqmutex::IrqMutex as Mutex;
>>>>>>> fc3b4b3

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

// ─── Kernel log ring (lane-01 `dmesg` surface) ──────────────────────────
//
// A bounded, byte-exact mirror of the COM1 stream: every byte queued to
// the UART is also appended here, so ring-3 can scroll back through what
// the kernel said (wedge investigations cannot be done blind). The ring
// is lockless SPSC-safe: producers are serialized by the `SERIAL` mutex
// (every write path funnels through `SerialPort::write_byte` under that
// lock, interrupts already masked by `serial_print`), the single
// consumer is `SYS_KLOG_READ` behind `KLOG.read_lock`. No allocation, no
// interrupt masking, no syscall — appending a byte is a Relaxed load, a
// store, and a Release store, negligible next to the ~86 µs/byte UART
// busy-wait it precedes. Overwrite-oldest semantics: when the write
// cursor laps the read cursor the unread tail is discarded and counted
// in `dropped`, so a reader can always tell evidence was lost.
//
// Hypothetical lock-free producer hazard (none exists today): two
// racing producers could claim the same slot — one byte is lost but the
// cursor stays consistent; never a safety violation.

/// Ring capacity in bytes — power of two so indexing is a mask.
pub const KLOG_SIZE: usize = 1 << 16; // 64 KiB
const KLOG_MASK: usize = KLOG_SIZE - 1;

/// Bounded kernel-log ring. See the module note above for the
/// concurrency contract.
pub struct KlogRing {
    buf: UnsafeCell<[u8; KLOG_SIZE]>,
    /// Total bytes ever offered (monotonic). Index = `write & KLOG_MASK`.
    write: AtomicUsize,
    /// Read cursor — bytes consumed by `SYS_KLOG_READ` (monotonic).
    read: AtomicUsize,
    /// Total bytes overwritten before they were ever read.
    dropped: AtomicUsize,
    /// Serializes concurrent `SYS_KLOG_READ` callers (syscall context
    /// only — the writer path never touches this lock).
    read_lock: Mutex<()>,
}

// The UnsafeCell contents are only mutated under the producer/consumer
// protocol documented above: single serialized producer, single locked
// consumer. Cross-thread sharing is therefore safe.
unsafe impl Sync for KlogRing {}

/// Global kernel-log ring.
pub static KLOG: KlogRing = KlogRing {
    buf: UnsafeCell::new([0u8; KLOG_SIZE]),
    write: AtomicUsize::new(0),
    read: AtomicUsize::new(0),
    dropped: AtomicUsize::new(0),
    read_lock: Mutex::new(()),
};

impl KlogRing {
    /// Append one byte. Called from `SerialPort::write_byte` while the
    /// caller holds the `SERIAL` lock (all current producers), so the
    /// load/store pair cannot interleave with another producer.
    #[inline(always)]
    fn push(&self, byte: u8) {
        let w = self.write.load(Ordering::Relaxed);
        unsafe {
            (*self.buf.get())[w & KLOG_MASK] = byte;
        }
        self.write.store(w.wrapping_add(1), Ordering::Release);
    }

    /// Clamp the read cursor when the writer has lapped it; returns the
    /// number of unread bytes just discarded. Caller holds `read_lock`.
    fn clamp_read(&self) -> usize {
        let w = self.write.load(Ordering::Acquire);
        let r = self.read.load(Ordering::Relaxed);
        let span = w.wrapping_sub(r);
        if span > KLOG_SIZE {
            let lost = span - KLOG_SIZE;
            let r = w.wrapping_sub(KLOG_SIZE);
            self.read.store(r, Ordering::Release);
            self.dropped.fetch_add(lost, Ordering::Relaxed);
            lost
        } else {
            0
        }
    }

    /// Copy up to `dst.len()` unread bytes out of the ring, advancing the
    /// read cursor past them. Returns the number of bytes copied.
    /// Serializes against other readers via `read_lock`.
    pub fn read(&self, dst: &mut [u8]) -> usize {
        let _guard = self.read_lock.lock();
        self.clamp_read();
        let w = self.write.load(Ordering::Acquire);
        let r = self.read.load(Ordering::Relaxed);
        let avail = w.wrapping_sub(r);
        let n = core::cmp::min(avail, dst.len());
        if n == 0 {
            return 0;
        }
        let start = r & KLOG_MASK;
        let first = core::cmp::min(n, KLOG_SIZE - start);
        unsafe {
            let base = (*self.buf.get()).as_ptr();
            core::ptr::copy_nonoverlapping(base.add(start), dst.as_mut_ptr(), first);
            if n > first {
                core::ptr::copy_nonoverlapping(base, dst.as_mut_ptr().add(first), n - first);
            }
        }
        self.read.store(r.wrapping_add(n), Ordering::Release);
        n
    }

    /// Advance the read cursor to the write head without copying
    /// (`SYS_KLOG_READ` CLEAR — `dmesg -c`). Returns the number of bytes
    /// discarded.
    pub fn drain(&self) -> usize {
        let _guard = self.read_lock.lock();
        self.clamp_read();
        let w = self.write.load(Ordering::Acquire);
        let r = self.read.load(Ordering::Relaxed);
        let discarded = w.wrapping_sub(r);
        self.read.store(w, Ordering::Release);
        discarded
    }

    /// Total bytes ever discarded unread (overrun accounting).
    pub fn dropped_total(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed) as u64
    }
}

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

    /// Wait until the transmitter holding register is empty, then send a byte.
    pub fn write_byte(&self, byte: u8) {
        // Mirror into the kernel log ring first: the byte counts as
        // "said" when queued, not when the UART finishes shifting it out.
        KLOG.push(byte);
        unsafe {
            // Busy-wait for transmitter to be ready
            while (inb(self.base + LINE_STATUS_REG) & LSR_THRE) == 0 {
                core::hint::spin_loop();
            }
            outb(self.base + DATA_REG, byte);
        }
        // Lane-04 stall watchdog (feature l04-stall-dump): COM1 traffic is
        // the wedge's liveness heartbeat — bump per byte so a silent span
        // triggers the thread-table dump. COM2 carries the guest-transport
        // and must not count (it is silent by design in this profile).
        #[cfg(feature = "l04-stall-dump")]
        if self.base == COM1_PORT {
            crate::l04_stall_dump::L04_UART_SEQ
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
