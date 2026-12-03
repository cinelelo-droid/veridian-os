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
// SAFETY: contract -- `port`/`val` name an implemented I/O port; ring-0 op on declared operands.
unsafe fn outb(port: u16, val: u8) {
    // SAFETY: `out dx, al` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack));
    }
}

/// Initialize the PIT Channel 0 in rate generator mode.
pub fn init() {
    // SAFETY: callee contract -- `port` names an implemented I/O port.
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
    // LANE 6 (`sched-clock-probe`): raw IRQ heartbeat, independent of every
    // scheduler guard below. If these stop while the guest is still running,
    // timer delivery ceased; if they continue while `[SCLK] tick=` lines stop,
    // the tick reaches the arch handler and is dropped by the scheduler.
    #[cfg(feature = "sched-clock-probe")]
    {
        let raw = TICKS.load(Ordering::Relaxed).wrapping_add(1);
        if raw % 100 == 0 {
            crate::serial_println!("[SCLK] raw tick={}", raw);
        }
    }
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

    // class3-corr (F-C3D-1): the every-100-tick CORE_QUEUES non-blocking
    // acquire arm was vestigial — both legs were commented prints feeding
    // `let _`, so it only added a pointless per-tick lock on cores != 0.

    // Increment CPU ticks in telemetry page
    crate::syscall::record_cpu_tick();

    // F-IRQ-3: liveness pulse — a CPU evicted from TLB shootdowns for
    // missing an ack deadline re-onboards here (its own full flush is
    // the only sound one). A truly wedged CPU never ticks, so its
    // quarantine still binds.
    crate::mm::tlb::maybe_reonboard_tlb_cpu();

    // Acknowledge the interrupt on the Local APIC.
    // SAFETY: `lapic` names the LAPIC MMIO window (0xFEE0_0000 + direct map); 0xB0 is the EOI register.
    unsafe {
        let lapic = (0xFEE00000u64 + crate::mm::address::DIRECT_MAP_OFFSET) as *mut u32;
        lapic.add(0xB0 / 4).write_volatile(0);
    }

    // F-ARCH-1-7 (a-arch-corr): the per-50-tick synthetic IRQ1 injection
    // was deleted here — a test hook that delivered a phantom keyboard
    // interrupt on CPU0 in production runs.

    // Signal the scheduler to check for preemption
    crate::sched::scheduler::timer_tick(tick);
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
