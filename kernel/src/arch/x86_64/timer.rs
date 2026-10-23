//! # PIT Timer (Programmable Interval Timer)
//!
//! Channel 0 of the 8253/8254 PIT for scheduler ticks.
//! Fires IRQ 0 (vector 32) at approximately 100 Hz (10ms intervals).

use super::pic;
use core::sync::atomic::{AtomicU64, Ordering};

/// PIT I/O ports.
const PIT_CHANNEL_0: u16 = 0x40;
const PIT_COMMAND: u16 = 0x43;

/// PIT oscillator frequency: ~1.193182 MHz.
const PIT_FREQUENCY: u32 = 1_193_182;

/// Target timer frequency in Hz.
const TIMER_HZ: u32 = 100;

/// PIT divisor to achieve TIMER_HZ.
const DIVISOR: u16 = (PIT_FREQUENCY / TIMER_HZ) as u16;

/// Global tick counter — incremented on every timer interrupt.
pub static TICKS: AtomicU64 = AtomicU64::new(0);

/// Write a byte to an I/O port.
#[inline]
unsafe fn outb(port: u16, val: u8) {
    unsafe {
        core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack));
    }
}

/// Initialize the PIT Channel 0 in rate generator mode.
pub fn init() {
    unsafe {
        // Command: Channel 0, lo/hi byte, rate generator mode (mode 2)
        outb(PIT_COMMAND, 0x34);

        // Send divisor (lo byte, then hi byte)
        outb(PIT_CHANNEL_0, (DIVISOR & 0xFF) as u8);
        outb(PIT_CHANNEL_0, ((DIVISOR >> 8) & 0xFF) as u8);
    }

    crate::serial_println!(
        "[TIMER] PIT initialized at ~{} Hz (divisor={}, IRQ 0 → vector {})",
        TIMER_HZ,
        DIVISOR,
        pic::IRQ_BASE
    );
}

/// Timer interrupt handler — called from interrupt_dispatch for vector 32.
///
/// Increments tick counter and signals the scheduler for preemption.
pub fn timer_tick() {
    let cpu = crate::mm::tlb::current_cpu_index();
    // crate::serial_println!("T{}", cpu);
    let tick = if cpu == 0 {
        let t = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
        if t <= 3 {
            crate::serial_println!("[TIMER DEBUG] cpu={} tick={}", cpu, t);
        }
        t
    } else {
        TICKS.load(Ordering::Relaxed)
    };

    if cpu == 0 && tick % 10 == 0 {
        // crate::serial_println!("[TIMER 0] tick={}", tick);
    }

    if cpu != 0 && tick % 100 == 0 {
        if let Some(q) = crate::sched::scheduler::CORE_QUEUES[cpu].try_lock() {
            // crate::serial_println!("[TIMER] Core {} tick={}, ready_count={}, current={:?}", cpu, tick, q.ready_count, q.current);
            let _ = q;
        } else {
            // crate::serial_println!("[TIMER] Core {} tick={}, lock contention", cpu, tick);
        }
    }

    // Increment CPU ticks in telemetry page (all cores) plus the
    // BSP-only uptime counter used by the shell's `uptime` command.
    crate::syscall::record_cpu_tick();
    if cpu == 0 {
        crate::syscall::record_uptime_tick();
    }

    // Acknowledge the interrupt on the Local APIC.
    unsafe {
        let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
        lapic.add(0xB0 / 4).write_volatile(0);
    }

    // Programmatically trigger IRQ 1 for testing purposes on CPU 0
    if cpu == 0 && tick % 50 == 0 {
        crate::syscall::trigger_hardware_interrupt(1);
    }

    // Signal the scheduler to check for preemption
    crate::sched::scheduler::timer_tick(tick);

    // Lane-05 GCP-over-COM2 bridge (feature gcp-serial, default off): the
    // BSP idle-loop pump is also wired in kmain, but that context can sit
    // descheduled across busy stretches — the ~100 Hz tick guarantees the
    // wire cadence. The bridge is IrqMutex-guarded (irqsave) and the UART
    // drain is bounded per call, so running it at the tail of the tick is
    // safe; channel deadlines advance on its own pump-tick clock.
    #[cfg(feature = "gcp-serial")]
    if cpu == 0 {
        crate::gcp_serial::pump();
    }

    // Stall watchdog (unconditional): the BSP tick feeds the COM1 byte
    // heartbeat into stallwatch::WatchState — bookkeeping is a handful
    // of Relaxed atomics; only the [WATCHDOG] dump is arm-gated
    // (feature `l04-stall-dump` pre-arms; SYS_STALLWATCH toggles).
    if cpu == 0 {
        crate::l04_stall_dump::on_tick();
    }

    // Lane-06 IRQ-stack probe (feature lane06-irq-stack-probe): periodic
    // '[IRQ] stack hi-water=' + '[IRQ] bound=' marker cadence. The
    // per-tick sample at the top of the handler chain lives in
    // scheduler::timer_tick — this call is the reporting tail only.
    #[cfg(feature = "lane06-irq-stack-probe")]
    crate::irq_probe::tick_report(tick);

    // DIAG (lane04 persist, post-session input dead): every ~2s print
    // COM1 LSR + telemetry console flag + cpu on the raw wire.
    // `<l:XXf:YcZ>` answers "is the host UART holding undrained bytes"
    // (LSR.DR), "does the kernel still think a guest session owns COM1"
    // (f), and "did IRQ0 stay on CPU0" (c) — the all-cpu print catches
    // an IRQ that moved off BSP, and a stop in the marks themselves is
    // the proof that PIT ticking died with the session.
    #[cfg(feature = "hypervisor-linux-smoke")]
    if tick % 200 == 0 {
        let lsr = crate::serial::SERIAL.lock().lsr();
        let f = crate::syscall::guest_console_active() as u8;
        let mut s = crate::serial::SERIAL.lock();
        for b in *b"<l:" {
            s.write_byte_raw(b);
        }
        for shift in [4u32, 0] {
            let d = ((lsr >> shift) & 0xf) as u8;
            s.write_byte_raw(if d < 10 { b'0' + d } else { b'a' + d - 10 });
        }
        s.write_byte_raw(b'f');
        s.write_byte_raw(b':');
        s.write_byte_raw(b'0' + f);
        s.write_byte_raw(b'c');
        s.write_byte_raw(b'0' + (cpu as u8));
        s.write_byte_raw(b'>');
    }
}

/// Get the current tick count.
#[inline]
pub fn ticks() -> u64 {
    TICKS.load(Ordering::Relaxed)
}

/// Approximate time in milliseconds since boot.
#[allow(dead_code)]
#[inline]
pub fn uptime_ms() -> u64 {
    ticks() * 1000 / TIMER_HZ as u64
}
