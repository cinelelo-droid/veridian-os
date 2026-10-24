//! R3 probe (feature `r3-probe`, measurement only): wake->run latency and
//! per-core tick-domain drift vs the TSC, to tell a lost/late SMP wake from
//! TCG slowness when a bounded IPC wait expires (L07 flake R3).
//!
//! Lock-free: per-thread / per-core atomics written from the scheduler and
//! timer paths; the only serial output happens from syscall context (the
//! resumed timed-out thread, the failing REPLY_RECV server).
use core::sync::atomic::{AtomicU64, Ordering};

use super::scheduler::MAX_THREADS;

const CPUS: usize = 16;

pub static TSC_PER_10MS: AtomicU64 = AtomicU64::new(0);
/// Hardware timer re-armed on the wrong core (remote-queue schedule_next_timer).
pub static FOREIGN_PROG: AtomicU64 = AtomicU64::new(0);
/// timer_tick could not take its own queue lock (set_oneshot(10) path).
/// IPC/notification waits whose deadline fired before `armed` real µs.
pub static EARLY: AtomicU64 = AtomicU64::new(0);
pub static TRYLOCK_MISS: [AtomicU64; CPUS] = [const { AtomicU64::new(0) }; CPUS];

static ARM_TSC: [AtomicU64; MAX_THREADS] = [const { AtomicU64::new(0) }; MAX_THREADS];
static ARM_US: [AtomicU64; MAX_THREADS] = [const { AtomicU64::new(0) }; MAX_THREADS];
static WAKE_TSC: [AtomicU64; MAX_THREADS] = [const { AtomicU64::new(0) }; MAX_THREADS];
static RUN_LAT: [AtomicU64; MAX_THREADS] = [const { AtomicU64::new(0) }; MAX_THREADS];
static MAX_LAT: [AtomicU64; MAX_THREADS] = [const { AtomicU64::new(0) }; MAX_THREADS];
static CORE_LT0: [AtomicU64; CPUS] = [const { AtomicU64::new(0) }; CPUS];
static CORE_TSC0: [AtomicU64; CPUS] = [const { AtomicU64::new(0) }; CPUS];
static CORE_LT: [AtomicU64; CPUS] = [const { AtomicU64::new(0) }; CPUS];
static CORE_TSC: [AtomicU64; CPUS] = [const { AtomicU64::new(0) }; CPUS];

#[inline]
pub fn rdtsc() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}

pub fn tsc_to_us(d: u64) -> u64 {
    let t = TSC_PER_10MS.load(Ordering::Relaxed);
    if t == 0 {
        0
    } else {
        ((d as u128) * 10_000 / (t as u128)) as u64
    }
}

pub fn on_arm(idx: usize, us: u64) {
    if idx < MAX_THREADS {
        ARM_TSC[idx].store(rdtsc(), Ordering::Relaxed);
        ARM_US[idx].store(us, Ordering::Relaxed);
    }
}

pub fn on_wake(idx: usize) {
    if idx < MAX_THREADS {
        WAKE_TSC[idx].store(rdtsc(), Ordering::Relaxed);
    }
}

pub fn on_switch_in(idx: usize) {
    if idx < MAX_THREADS {
        let w = WAKE_TSC[idx].swap(0, Ordering::Relaxed);
        if w != 0 {
            let lat = rdtsc().wrapping_sub(w);
            RUN_LAT[idx].store(lat, Ordering::Relaxed);
            MAX_LAT[idx].fetch_max(lat, Ordering::Relaxed);
        }
    }
}

pub fn on_tick(cpu: usize, lt: u64) {
    if cpu < CPUS {
        let now = rdtsc();
        if CORE_TSC0[cpu].load(Ordering::Relaxed) == 0 {
            CORE_LT0[cpu].store(lt, Ordering::Relaxed);
            CORE_TSC0[cpu].store(now, Ordering::Relaxed);
        }
        CORE_LT[cpu].store(lt, Ordering::Relaxed);
        CORE_TSC[cpu].store(now, Ordering::Relaxed);
    }
}

/// (virtual µs advanced, real µs elapsed) for `cpu` since its first tick,
/// sampled at its latest tick.
fn core_drift(cpu: usize) -> (u64, u64) {
    if cpu >= CPUS {
        return (0, 0);
    }
    let lt = CORE_LT[cpu].load(Ordering::Relaxed) - CORE_LT0[cpu].load(Ordering::Relaxed);
    let real = tsc_to_us(
        CORE_TSC[cpu]
            .load(Ordering::Relaxed)
            .wrapping_sub(CORE_TSC0[cpu].load(Ordering::Relaxed)),
    );
    (lt, real)
}

pub fn timeout_report(idx: usize, cpu: usize) {
    if idx >= MAX_THREADS {
        return;
    }
    let armed = ARM_US[idx].load(Ordering::Relaxed);
    let real = tsc_to_us(rdtsc().wrapping_sub(ARM_TSC[idx].load(Ordering::Relaxed)));
    // Quiet for the shell/console pollers' ms-scale waits (their spam
    // corrupted the scripted-shell transcript); count early ones instead.
    if real < armed {
        EARLY.fetch_add(1, Ordering::Relaxed);
    }
    if armed < 100_000 {
        return;
    }
    let (lt, rt) = core_drift(cpu);
    crate::serial_println!(
        "[R3] timeout tid={} cpu={} armed_us={} real_us={} core_virt_us={} core_real_us={} foreign_prog={} trylock_miss={} early_total={}",
        idx,
        cpu,
        armed,
        real,
        lt,
        rt,
        FOREIGN_PROG.load(Ordering::Relaxed),
        TRYLOCK_MISS[cpu.min(CPUS - 1)].load(Ordering::Relaxed),
        EARLY.load(Ordering::Relaxed)
    );
}

pub fn reply_fail_report(server: usize, caller: usize, cpu: usize) {
    if server >= MAX_THREADS || caller >= MAX_THREADS {
        return;
    }
    let since_arm = tsc_to_us(rdtsc().wrapping_sub(ARM_TSC[caller].load(Ordering::Relaxed)));
    crate::serial_println!(
        "[R3] reply-late server={} cpu={} last_wake_run_us={} max_wake_run_us={} caller={} caller_armed_us={} caller_real_since_arm_us={}",
        server,
        cpu,
        tsc_to_us(RUN_LAT[server].load(Ordering::Relaxed)),
        tsc_to_us(MAX_LAT[server].load(Ordering::Relaxed)),
        caller,
        ARM_US[caller].load(Ordering::Relaxed),
        since_arm
    );
}
