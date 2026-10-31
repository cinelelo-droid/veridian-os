//! Lane-04 residual-wedge watchdog — production stall diagnostic.
//!
//! The post-256KiB failure signature is serial output stopping mid-print
//! with no exception, no panic and no `[L04-DIAG]`. This module answers
//! "which thread stopped" directly: every BSP PIT tick feeds the COM1
//! byte heartbeat (`stallwatch::UART_BYTE_SEQ`, bumped inside
//! `SerialPort::write_byte`) into `stallwatch::WatchState`; once the
//! stream has been silent for `QUIET_THRESHOLD_TICKS` AND the watchdog
//! is armed, the whole TCB table + core-queue state is dumped straight
//! to the UART as `[WATCHDOG]` lines.
//!
//! ## Arm surface (default OFF — production gate-disciplined)
//!
//!   * kernel feature `l04-stall-dump` (e.g. `ci-boot-smoke.ps1
//!     -KernelFeatures l04-stall-dump` or the `stallwatch` profile row):
//!     the build is born armed (`stallwatch::WATCHDOG_ARMED` initial
//!     value) — the CI path for stall forensics;
//!   * `SYS_STALLWATCH` (RDI=op): `stallwatch on|off|dump|mute <d> <t>`
//!     from the ring-3 shell — the runtime path, since `BootInfo`
//!     carries no kernel-cmdline channel;
//!   * the COM1 heartbeat, quiet-span bookkeeping and BSP tick counter
//!     run unconditionally either way: the seq always exists, only the
//!     dump is gated.
//!
//! ## Wedge-safety contract (audit — IRQ-context dump must never block)
//!
//! The dump can fire inside the PIT IRQ handler on the interrupted
//! stack (ADR-0011 route) while the system is by definition wedged:
//!
//!   * raw `outb` bytes — never the `SERIAL` mutex, so a print-lock
//!     wedge cannot silence it (`is_locked()` is only sampled);
//!   * `try_lock` on `CORE_QUEUES` / `THREADS` — a lock held by a dead
//!     thread reports `[WATCHDOG] table busy` instead of deadlocking
//!     the tick. No blocking acquire exists anywhere in this file
//!     (host-pinned: the suite greps for a literal dot-lock paren);
//!   * bounded THRE spins — a dead UART cannot hang the tick either;
//!   * bounded output — `MAX_DUMP_LINES` lines max per dump, then a
//!     truncation footer naming skipped slots;
//!   * a single-emission CAS so an IRQ dump and an operator
//!     `SYS_STALLWATCH OP_DUMP` cannot interleave mid-line;
//!   * dump bytes bypass `write_byte`, so they do NOT bump the seq —
//!     `quiet=` keeps measuring *application/kernel-print* silence.
//!
//! Serial-line discipline: the gate's reject list matches 'unhandled
//! ... fault' and '[FATAL]' — this dump never emits those substrings.
//! `[WATCHDOG]` records are tagged-line shaped, so the scripted-shell
//! normalizer strips them as noise rather than tearing shell replies.

use crate::sched::scheduler::{CORE_QUEUES, MAX_THREADS, STACK_SIZE, THREADS};
use crate::stallwatch::{self, LineFmt, TickOutcome};
use core::sync::atomic::{AtomicBool, Ordering};

/// Re-exported op used by the `SYS_STALLWATCH` dispatch arm.
pub use crate::stallwatch::schedule_mute;

const COM1: u16 = 0x3F8;
const COM1_LSR: u16 = 0x3FD;

/// One-dump-at-a-time latch: an operator-forced dump (syscall ctx) and
/// an IRQ-context auto-dump must never interleave mid-line.
static DUMP_ACTIVE: AtomicBool = AtomicBool::new(false);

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

/// Flush one formatted line + `\n`, counting it against the bound.
/// A line that clamped against its buffer gets a visible `+<OV>` tail —
/// the bound is the byte budget, the marker keeps a clipped field from
/// ever passing as complete.
fn emit(lines: &mut usize, f: &LineFmt) {
    puts(f.as_bytes());
    if f.truncated() {
        puts(b"+<OV>");
    }
    putb(b'\n');
    *lines += 1;
}

/// Called from `timer_tick` every BSP tick (unconditional call site).
/// Cheap when the machine is healthy and unarmed: a handful of Relaxed
/// atomics per tick. The dump — and the once-per-arm banner — are the
/// only parts gated on `WATCHDOG_ARMED`.
pub fn on_tick() {
    let tick = stallwatch::tick_count_next();
    let seq = stallwatch::UART_BYTE_SEQ.load(Ordering::Relaxed);
    let armed = stallwatch::armed();

    let mut st = stallwatch::load_state();
    let outcome = st.tick(tick, seq, armed);
    stallwatch::store_state(&st);

    if armed && stallwatch::claim_banner() {
        puts(b"[WATCHDOG] stallwatch armed thr=");
        let mut b = [0u8; 96];
        let mut f = LineFmt::new(&mut b);
        f.dec(stallwatch::QUIET_THRESHOLD_TICKS);
        f.s(b"t redump=");
        f.dec(stallwatch::REDUMP_EVERY_TICKS);
        f.s(b"t maxdumps=");
        f.dec(stallwatch::MAX_DUMPS);
        puts(f.as_bytes());
        putb(b'\n');
    }

    // Mute falling edge → recovery marker. Deliberately UNBRACKETED so
    // it survives the scripted-shell noise-strip: it is the post-mute
    // "the console is back" token a gate can match (a `[WATCHDOG]` tag
    // would be stripped as noise before the matcher sees it).
    if stallwatch::mute_lifted_edge() {
        puts(b"stallwatch: mute lifted d=");
        let mut b = [0u8; 24];
        let mut f = LineFmt::new(&mut b);
        f.dec(stallwatch::mute_dropped());
        puts(f.as_bytes());
        putb(b'\n');
    }

    if outcome == TickOutcome::Dump {
        dump(false, tick, seq, st.quiet);
    }
}

/// `SYS_STALLWATCH` ARM/DISARM ops.
pub fn arm() {
    stallwatch::set_armed(true);
}
pub fn disarm() {
    stallwatch::set_armed(false);
}

/// `SYS_STALLWATCH OP_DUMP`: an operator-forced snapshot. Does not
/// consume the auto-dump budget (manual dumps are counted separately
/// and reported as `man=` in the footer).
pub fn dump_now() {
    stallwatch::note_manual_dump();
    let tick = stallwatch::tick_count();
    let seq = stallwatch::UART_BYTE_SEQ.load(Ordering::Relaxed);
    let quiet = stallwatch::load_state().quiet;
    dump(true, tick, seq, quiet);
}

fn dump(manual: bool, tick: u64, seq: u64, quiet: u64) {
    if DUMP_ACTIVE.swap(true, Ordering::Acquire) {
        puts(b"[WATCHDOG] dump skipped (already emitting)\n");
        return;
    }
    let mut lines = 0usize;
    let mut buf = [0u8; 320];

    {
        let mut f = LineFmt::new(&mut buf);
        f.s(b"[WATCHDOG] stall-dump ");
        f.put(if manual { b'm' } else { b'a' });
        f.s(b" n=");
        f.dec(stallwatch::dumps_total());
        f.s(b" tick=");
        f.dec(tick);
        f.s(b" useq=");
        f.dec(seq);
        f.s(b" quiet=");
        f.dec(quiet);
        f.s(b" irq=");
        f.dec(stallwatch::IRQ_ENTRY_SEQ.load(Ordering::Relaxed));
        f.s(b" ser=");
        f.put(if crate::serial::SERIAL.is_locked() {
            b'H'
        } else {
            b'.'
        });
        f.put(if crate::serial::SERIAL2.is_locked() {
            b'H'
        } else {
            b'.'
        });
        f.s(b" mdrop=");
        f.dec(stallwatch::mute_dropped());
        emit(&mut lines, &f);
    }

    // `MAX_DUMP_LINES - 2` reserves the truncation footer + done line.
    let row_budget = stallwatch::MAX_DUMP_LINES.saturating_sub(2);

    for cpu in 0..crate::sched::placement::CORE_QUEUE_COUNT {
        if lines >= row_budget {
            break;
        }
        let mut f = LineFmt::new(&mut buf);
        f.s(b"[WATCHDOG] q");
        f.dec(cpu as u64);
        {
            // Guard dies at block end — never held across the per-thread
            // scan below (a queue guard outliving the loop would skew the
            // very evidence the dump exists to capture).
            match CORE_QUEUES[cpu].try_lock() {
                Some(q) => {
                    f.s(b" cur=");
                    f.opt_usize(q.current);
                    f.s(b" idle=");
                    f.opt_usize(q.idle_idx);
                    f.s(b" ready=");
                    f.dec(q.ready_count as u64);
                    f.s(b" lt=");
                    f.hex(q.local_ticks);
                    f.s(b" prog=");
                    f.hex(q.last_programmed_delay);
                }
                None => {
                    // A queue lock held at dump time IS evidence (the
                    // holder is the wedge suspect) — report, never spin.
                    f.s(b" table busy");
                }
            }
        }
        emit(&mut lines, &f);
    }

    let mut skipped: u64 = 0;
    for idx in 0..MAX_THREADS {
        if lines >= row_budget {
            // Past the bound: still classify each remaining slot so the
            // footer can name how much evidence was suppressed. Empty
            // slots cost one failed try_lock + one Option check.
            match THREADS[idx].try_lock() {
                Some(guard) => {
                    if guard.is_some() {
                        skipped += 1;
                    }
                }
                None => {
                    skipped += 1;
                }
            }
            continue;
        }
        match THREADS[idx].try_lock() {
            Some(guard) => {
                let Some(entry) = guard.as_ref() else {
                    continue;
                };
                let t = &entry.tcb;
<<<<<<< HEAD
                let mut f = LineFmt::new(&mut buf);
                f.s(b"[WATCHDOG] t");
                f.dec(idx as u64);
                f.s(b" tid=");
                f.hex(t.tid);
                f.s(b" gen=");
                f.hex(t.generation);
                f.s(b" st=");
                f.dec(t.state as u64);
                f.s(b" dy=");
                f.put(if t.dying { b'1' } else { b'0' });
                f.s(b" pb=");
                f.opt_usize(t.prev_blocked);
                f.s(b" nb=");
                f.opt_usize(t.next_blocked);
                f.s(b" pr=");
                f.opt_usize(t.prev_ready);
                f.s(b" nr=");
                f.opt_usize(t.next_ready);
                f.s(b" nbits=");
                f.hex(t.notification_bits);
                f.s(b" sf=");
                f.hex(t.syscall_frame);
                f.s(b" ktop=");
                f.hex(t.kernel_stack_top);
                f.s(b" srsp=");
                f.hex(entry.switch_ctx.rsp);
                f.s(b" pipc=");
                f.put(if t.pending_ipc.is_some() { b'1' } else { b'0' });
                f.s(b" rt=");
                f.opt_usize(t.reply_thread);
                f.s(b" swp=");
                f.opt_u8(t.switch_out_pending);
                f.s(b" on=");
                f.opt_u8(t.active_on_cpu);
                f.s(b" mig=");
                f.put(if t.is_migrating { b'1' } else { b'0' });
                f.s(b" dl=");
                f.hex(t.ipc_deadline);
                f.s(b" \"");
                f.name(&t.name, t.name_len);
                f.put(b'"');
                emit(&mut lines, &f);
=======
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
>>>>>>> 373fb17e1 (fix(lane07): reply-pin split — reply_thread (owed) vs reply_server (wait))
                // Saved-frame decode: a parked syscall waiter keeps its
                // frame near the top of its kernel stack — decode
                // rax/rsi/rip when the pointer lands in its own slot so
                // a wiped frame (the recv-stale signature) is
                // self-describing. `frame_decodable` keeps the read
                // inside the usable stack window (never the guard band).
                let ktop = t.kernel_stack_top;
                if lines < row_budget
                    && stallwatch::frame_decodable(
                        t.syscall_frame,
                        ktop,
                        STACK_SIZE as u64,
                    )
                {
                    let sf = unsafe {
                        &*(t.syscall_frame as *const crate::syscall::abi::SyscallFrame)
                    };
                    let mut fr = LineFmt::new(&mut buf);
                    fr.s(b"[WATCHDOG]   fr t");
                    fr.dec(idx as u64);
                    fr.s(b" rax=");
                    fr.hex(sf.rax);
                    fr.s(b" rsi=");
                    fr.hex(sf.rsi);
                    fr.s(b" rdi=");
                    fr.hex(sf.rdi);
                    fr.s(b" rip=");
                    fr.hex(sf.user_rip);
                    fr.s(b" ursp=");
                    fr.hex(sf.user_rsp);
                    emit(&mut lines, &fr);
                }
            }
            None => {
                // `table busy` on a TCB slot: the holder is the wedge
                // suspect — report it, never spin on the lock.
                let mut f = LineFmt::new(&mut buf);
                f.s(b"[WATCHDOG] table busy t");
                f.dec(idx as u64);
                emit(&mut lines, &f);
            }
        }
    }

    if skipped > 0 {
        let mut f = LineFmt::new(&mut buf);
        f.s(b"[WATCHDOG] truncated skipped=");
        f.dec(skipped);
        emit(&mut lines, &f);
    }
    {
        let mut f = LineFmt::new(&mut buf);
        f.s(b"[WATCHDOG] done auto=");
        f.dec(stallwatch::dumps_auto());
        f.s(b" man=");
        f.dec(stallwatch::dumps_manual());
        f.s(b" tick=");
        f.dec(tick);
        emit(&mut lines, &f);
    }
    DUMP_ACTIVE.store(false, Ordering::Release);
}
