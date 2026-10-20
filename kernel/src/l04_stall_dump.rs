//! Lane-04 residual-wedge watchdog (feature `l04-stall-dump`).
//!
//! The post-256KiB failure signature is serial output stopping mid-print
//! with no exception, no panic and no `[L04-DIAG]`.  This module answers
//! "which thread stopped" directly: a timer-tick watchdog counts ticks
//! since the last byte hit COM1 (`L04_UART_SEQ`, bumped inside
//! `SerialPort::write_byte`); once the stream has been silent for
//! `QUIET_THRESHOLD` ticks the whole TCB table + core-queue state is
//! dumped straight to the UART.
//!
//! The dump path is deliberately self-contained:
//!   * raw `outb` bytes — never the `SERIAL` mutex, so a print-lock
//!     wedge cannot silence it;
//!   * `try_lock` on `THREADS` / `CORE_QUEUES` — a lock held by a dead
//!     thread reports as `held` instead of deadlocking the tick;
//!   * bounded THRE spins — a dead UART cannot hang the tick either.
//!
//! Serial-line discipline: the gate's reject list matches 'unhandled
//! ... fault' and '[FATAL]' — this dump never emits those substrings.

use crate::sched::scheduler::{CORE_QUEUES, MAX_THREADS, STACK_SIZE, THREADS};
use crate::sched::tcb::ThreadState;
use core::sync::atomic::{AtomicU64, Ordering};

/// COM1 byte heartbeat — bumped by `SerialPort::write_byte` for the COM1
/// port only (feature-gated call site in serial.rs).  Any output
/// (kernel diagnostics or user SYS_PRINT) resets the quiet counter.
pub static L04_UART_SEQ: AtomicU64 = AtomicU64::new(0);

/// Interrupt-landing heartbeat — bumped at the top of
/// `interrupt_dispatch` (feature-gated call site in idt.rs).  A dump
/// that keeps re-firing with a frozen value names an IRQ-context wedge.
pub static L04_IRQ_SEQ: AtomicU64 = AtomicU64::new(0);

static LAST_SEQ: AtomicU64 = AtomicU64::new(0);
static QUIET_TICKS: AtomicU64 = AtomicU64::new(0);
static DUMPS: AtomicU64 = AtomicU64::new(0);
static LAST_DUMP_TICK: AtomicU64 = AtomicU64::new(0);
static TICK_COUNT: AtomicU64 = AtomicU64::new(0);

/// ~15 s of COM1 silence at the ~100 Hz BSP tick.
const QUIET_THRESHOLD: u64 = 1500;
/// Repeat snapshots while the silence persists (~5 s apart).
const REDUMP_EVERY: u64 = 500;
/// Bound on total dumps so a stuck session cannot flood the log.
const MAX_DUMPS: u64 = 10;

const COM1: u16 = 0x3F8;
const COM1_LSR: u16 = 0x3FD;

#[inline(always)]
unsafe fn inb(port: u16) -> u8 {
    let v: u8;
    unsafe {
        core::arch::asm!("in al, dx", out("al") v, in("dx") port, options(nomem, nostack));
    }
    v
}

#[inline(always)]
unsafe fn outb(port: u16, v: u8) {
    unsafe {
        core::arch::asm!("out dx, al", in("dx") port, in("al") v, options(nomem, nostack));
    }
}

/// One raw byte to COM1 with a bounded THRE spin — bypasses `SERIAL`
/// entirely so a held print lock cannot silence the dump.
fn putb(b: u8) {
    let mut spins = 0u32;
    unsafe {
        while (inb(COM1_LSR) & 0x20) == 0 && spins < 500_000 {
            core::hint::spin_loop();
            spins += 1;
        }
        if spins < 500_000 {
            outb(COM1, b);
        }
    }
}

fn puts(s: &[u8]) {
    for &b in s {
        if b == b'\n' {
            putb(b'\r');
        }
        putb(b);
    }
}

fn put_hex(v: u64) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    puts(b"0x");
    let mut i = 16u32;
    while i > 0 {
        i -= 1;
        putb(HEX[((v >> (i * 4)) & 0xF) as usize]);
    }
}

fn put_dec(mut v: u64) {
    let mut buf = [0u8; 20];
    let mut i = 20usize;
    if v == 0 {
        putb(b'0');
        return;
    }
    while v > 0 {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    puts(&buf[i..]);
}

fn put_opt(v: Option<usize>) {
    match v {
        Some(x) => put_dec(x as u64),
        None => putb(b'-'),
    }
}

fn put_opt_u8(v: Option<u8>) {
    match v {
        Some(x) => put_dec(x as u64),
        None => putb(b'-'),
    }
}

fn put_name(name: &[u8; 32], len: usize) {
    let n = len.min(12).min(32);
    let mut i = 0usize;
    while i < n {
        let c = name[i];
        putb(if (0x20..=0x7e).contains(&c) { c } else { b'.' });
        i += 1;
    }
}

/// Called from `timer_tick` every BSP tick (feature-gated call site).
/// Cheap when the machine is healthy: two atomic ops per tick.
pub fn on_tick() {
    let tick = TICK_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
    let seq = L04_UART_SEQ.load(Ordering::Relaxed);
    let last = LAST_SEQ.load(Ordering::Relaxed);
    if seq != last {
        LAST_SEQ.store(seq, Ordering::Relaxed);
        QUIET_TICKS.store(0, Ordering::Relaxed);
        return;
    }
    // No UART traffic yet — nothing to diagnose (boot silence).
    if seq == 0 {
        return;
    }
    let quiet = QUIET_TICKS.fetch_add(1, Ordering::Relaxed) + 1;
    if quiet < QUIET_THRESHOLD {
        return;
    }
    let dumps = DUMPS.load(Ordering::Relaxed);
    if dumps >= MAX_DUMPS {
        return;
    }
    let since_last = tick.wrapping_sub(LAST_DUMP_TICK.load(Ordering::Relaxed));
    if dumps != 0 && since_last < REDUMP_EVERY {
        return;
    }
    LAST_DUMP_TICK.store(tick, Ordering::Relaxed);
    DUMPS.store(dumps + 1, Ordering::Relaxed);
    dump(tick, seq, quiet);
}

fn dump(tick: u64, seq: u64, quiet: u64) {
    puts(b"\n[L04-SD] tick=");
    put_dec(tick);
    puts(b" useq=");
    put_dec(seq);
    puts(b" quiet=");
    put_dec(quiet);
    puts(b" irq=");
    put_dec(L04_IRQ_SEQ.load(Ordering::Relaxed));
    puts(b" ser1=");
    putb(if crate::serial::SERIAL.is_locked() { b'H' } else { b'.' });
    puts(b" ser2=");
    putb(if crate::serial::SERIAL2.is_locked() { b'H' } else { b'.' });
    putb(b'\n');

    for cpu in 0..crate::sched::placement::CORE_QUEUE_COUNT {
        puts(b"[L04-SD] q");
        put_dec(cpu as u64);
        putb(b'=');
        {
            // Guard dies at block end — never held across the per-thread
            // scan below (a queue guard outliving the loop would skew the
            // very evidence the dump exists to capture).
            match CORE_QUEUES[cpu].try_lock() {
                Some(q) => {
                    puts(b"cur=");
                    put_opt(q.current);
                    puts(b" idle=");
                    put_opt(q.idle_idx);
                    puts(b" ready=");
                    put_dec(q.ready_count as u64);
                    puts(b" lt=");
                    put_hex(q.local_ticks);
                    puts(b" prog=");
                    put_hex(q.last_programmed_delay);
                }
                None => {
                    puts(b"HELD");
                }
            }
        }
        putb(b'\n');
    }

    for idx in 0..MAX_THREADS {
        match THREADS[idx].try_lock() {
            Some(guard) => {
                let Some(entry) = guard.as_ref() else {
                    continue;
                };
                let t = &entry.tcb;
                puts(b"[L04-SD] i=");
                put_dec(idx as u64);
                puts(b" tid=");
                put_hex(t.tid);
                puts(b" gen=");
                put_hex(t.generation);
                puts(b" st=");
                put_dec(t.state as u64);
                puts(b" dy=");
                putb(if t.dying { b'1' } else { b'0' });
                puts(b" pb=");
                put_opt(t.prev_blocked);
                puts(b" nb=");
                put_opt(t.next_blocked);
                puts(b" pr=");
                put_opt(t.prev_ready);
                puts(b" nr=");
                put_opt(t.next_ready);
                puts(b" nbits=");
                put_hex(t.notification_bits);
                puts(b" sf=");
                put_hex(t.syscall_frame);
                puts(b" ktop=");
                put_hex(t.kernel_stack_top);
                puts(b" srsp=");
                put_hex(entry.switch_ctx.rsp);
                puts(b" pipc=");
                putb(if t.pending_ipc.is_some() { b'1' } else { b'0' });
                puts(b" rt=");
                put_opt(t.reply_thread);
                puts(b" rs=");
                put_opt(t.reply_server);
                puts(b" swp=");
                put_opt_u8(t.switch_out_pending);
                puts(b" on=");
                put_opt_u8(t.active_on_cpu);
                puts(b" mig=");
                putb(if t.is_migrating { b'1' } else { b'0' });
                puts(b" dl=");
                put_hex(t.ipc_deadline);
                puts(b" \"");
                put_name(&t.name, t.name_len);
                puts(b"\"\n");
                // Saved-frame decode: a parked syscall waiter keeps its
                // frame near the top of its kernel stack — decode
                // rax/rsi/rip when the pointer lands in its own slot so a
                // wiped frame (the recv-stale signature) is self-describing.
                let ktop = t.kernel_stack_top;
                let kbase = ktop.saturating_sub(STACK_SIZE as u64);
                if t.syscall_frame >= kbase
                    && t.syscall_frame + 0x80 <= ktop
                    && t.syscall_frame != 0
                {
                    let f = unsafe {
                        &*(t.syscall_frame as *const crate::syscall::abi::SyscallFrame)
                    };
                    puts(b"[L04-SD]   fr rax=");
                    put_hex(f.rax);
                    puts(b" rsi=");
                    put_hex(f.rsi);
                    puts(b" rdi=");
                    put_hex(f.rdi);
                    puts(b" rip=");
                    put_hex(f.user_rip);
                    puts(b" ursp=");
                    put_hex(f.user_rsp);
                    putb(b'\n');
                }
            }
            None => {
                puts(b"[L04-SD] i=");
                put_dec(idx as u64);
                puts(b" HELD\n");
            }
        }
    }
    puts(b"[L04-SD] done\n");
}
