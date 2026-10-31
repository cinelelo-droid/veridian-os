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

    // DBG(lane10-postmerge): every ~2s dump each CPU's last dispatched
    // frame + queue depth so a wedge shows who stopped scheduling.
    if cpu == 0 && tick % 1000 == 0 {
        for i in 0..4usize {
            let (ready, cur) = crate::sched::scheduler::CORE_QUEUES[i]
                .try_lock()
                .map(|q| (q.ready_count, q.current))
                .unwrap_or((usize::MAX, None));
            unsafe {
                let s = &raw const crate::sched::scheduler::LAST_DISPATCH[i];
                crate::serial_println!(
                    "[WDT] cpu={} seq={} cur={:?} ready={} last old={} new={} rsp={:#x} ret={:#x}",
                    i, (*s).seq, cur, ready, (*s).old_idx, (*s).new_idx, (*s).new_rsp, (*s).ret_slot
                );
            }
        }
        // DBG(lane10-postmerge): per-thread state sweep — a wedge names the
        // stuck pair (which TCB is Running/blocked/migrating and where).
        for i in 4usize..16 {
            let held = crate::sched::scheduler::THREADS[i].try_lock();
            match held {
                Some(g) => match g.as_ref() {
                    Some(e) => crate::serial_println!(
                        "[WDT-T] idx={} state={:?} cpu={} active={:?} migr={} sxp={:?} sframe={:#x} kstop={:#x} scx={:#x} tid={}",
                        i, e.tcb.state, e.tcb.assigned_cpu, e.tcb.active_on_cpu,
                        e.tcb.is_migrating, e.tcb.switch_out_pending,
                        e.tcb.syscall_frame, e.tcb.kernel_stack_top,
                        e.switch_ctx.rsp, e.tcb.tid
                    ),
                    None => {}
                },
                None => crate::serial_println!("[WDT-T] idx={} LOCK-HELD", i),
            }
        }
    }

    // Increment CPU ticks in telemetry page
    crate::syscall::record_cpu_tick();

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
