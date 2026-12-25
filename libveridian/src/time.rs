//! User-space time helpers (orch5-time): monotonic clock, wall clock,
//! civil date and a `sleep_us` that really blocks.
//!
//! All reads are volatile loads from the kernel's read-only telemetry
//! page (`TELEMETRY_USER_VA`, `TelemetryData`): no syscall. The wall
//! clock is `wall_unix_s_at_ref + (sched_now_us - wall_mono_ref_us)/1e6`;
//! `None` means the kernel found no usable RTC ("clock not set").

use crate::syscalls::sched_now_us;
use crate::types::RecvOutput;

pub use time_core::{
    Buf, Civil, civil_from_unix, days_from_civil, format_unix, is_leap, parse_interval_us,
    unix_from_civil,
};

const TELEMETRY_VA: u64 = 0x7FFF_FF00_0000;
const OFF_WALL_STATUS: u64 = 80;
const OFF_WALL_UNIX: u64 = 88;
const OFF_WALL_MONO_REF: u64 = 96;

/// A spawned program's READ-only sleep endpoint (pm mints it at spawn):
/// nobody holds a send right to it, so a deadline receive on it is a pure
/// timed block and grants no authority.
const SLEEP_ENDPOINT_SLOT: u64 = veridian_shared::slot_layout::DOMAIN_PROGRAM_TIMER_SLOT;

/// Last non-timeout receive result (debug aid for the caller's refusal message).
pub static LAST_RC: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);

#[inline(always)]
fn tele(off: u64) -> u64 {
    // SAFETY: the telemetry page is mapped read-only at this VA in every
    // spawned domain; offsets are within the 104-byte repr(C) struct.
    unsafe { core::ptr::read_volatile((TELEMETRY_VA + off) as *const u64) }
}

/// Monotonic microseconds on the scheduler clock (same domain as every
/// IPC deadline). Starts near 0 at boot.
#[inline(always)]
pub fn monotonic_us() -> u64 {
    sched_now_us()
}

/// UTC Unix seconds now, or `None` if the clock is not set.
pub fn wall_now_secs() -> Option<i64> {
    // Read status first: all wall fields are written before status is
    // released, once, before any user domain runs.
    let status = tele(OFF_WALL_STATUS);
    time_core::wall_now(status, tele(OFF_WALL_UNIX), tele(OFF_WALL_MONO_REF), sched_now_us())
}

/// Current UTC civil time, or `None` if the clock is not set.
pub fn wall_now() -> Option<Civil> {
    wall_now_secs().map(civil_from_unix)
}

/// Block for at least `us` microseconds without spinning: a receive with
/// an absolute deadline on an endpoint nobody sends to; the kernel parks
/// the thread until `SYS_ERR_IPC_TIMEOUT`. `Err(())` if the wait could not
/// be armed (no timer endpoint), after a bounded number of early returns.
pub fn sleep_us(us: u64) -> Result<(), ()> {
    if us == 0 {
        return Ok(());
    }
    let ep = SLEEP_ENDPOINT_SLOT;
    let target = sched_now_us().saturating_add(us);
    let mut early = 0u32;
    loop {
        let now = sched_now_us();
        if now >= target {
            return Ok(());
        }
        let mut out = RecvOutput::new();
        let rc = recv_until(ep, &mut out, target);
        if rc != crate::SYS_ERR_IPC_TIMEOUT {
            // Not a timeout: a refusal (bad slot) or an unexpected
            // message. Never turn that into a busy loop.
            LAST_RC.store(rc, core::sync::atomic::Ordering::Relaxed);
            early += 1;
            if early >= 4 {
                return Err(());
            }
        }
    }
}

/// `SYS_RECV` with an absolute `sched_now_us` deadline (R15).
#[inline(always)]
fn recv_until(endpoint: u64, out: &mut RecvOutput, deadline_us: u64) -> u64 {
    let mut word0: u64;
    // SAFETY: same register contract as `syscalls::ipc_receive`, with R15
    // carrying the absolute deadline instead of 0 (block forever).
    unsafe {
        core::arch::asm!(
            "syscall",
            inout("rax") crate::SYS_RECV => word0,
            inout("rdi") endpoint => _,
            inout("rsi") 0u64 => _,
            inout("rdx") 0u64 => _,
            inout("r10") 0u64 => _,
            inout("r8") 0u64 => _,
            inout("r9") 0u64 => _,
            inout("r12") 0u64 => _,
            inout("r14") out as *mut RecvOutput as u64 => _,
            inout("r15") deadline_us => _,
            out("r13") _,
            out("rcx") _,
            out("r11") _,
            options(nostack, preserves_flags)
        );
    }
    word0
}
