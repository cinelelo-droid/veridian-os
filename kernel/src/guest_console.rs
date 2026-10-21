//! # Lane-04 host-console guest bridge — `SYS_GUEST_RUN` owner
//!
//! The `guest`/`vconsole` shell verb's kernel half: boot a fresh
//! lane-04 Linux guest on the calling CPU and attach the host's own
//! COM1 wire to the guest's emulated COM2 for the bounded session.
//!
//! ## Wire contract
//!
//! * **In** — while the session is armed the arch backend drains the
//!   machine's physical COM1 (the `-serial stdio` wire the operator is
//!   typing on) through the BOL-tracked `~.` escape parser
//!   (`uart16550_com2::GuestEscape`) into the guest's emulated COM2 RX
//!   ring, byte-for-byte, with RDAI/IRQ3 delivery unchanged. A `~.` at
//!   line start ends the session instead of forwarding.
//! * **Out** — guest COM2 THR bytes are mirrored verbatim back onto
//!   COM1 (`console_mirror`), so the `busybox sh -i` prompt, its
//!   `ESC[6n` cursor queries, and command output reach the operator
//!   byte-exact. The second `-serial` socket transport keeps working in
//!   parallel (the scripted-workload path is never displaced).
//! * **Standdown** — `guest_console_active` on the shared telemetry
//!   page tells init's polled COM1 input driver to stop draining 0x3f8
//!   for the session; without it the two drains would split the
//!   keystrokes.
//!
//! ## Why the run lives inside the syscall
//!
//! The caller's thread parks in kernel for the whole session — the
//! same `without_interrupts` critical-section discipline the boot-time
//! smoke already uses: with host IF=0 the LAPIC/PIT ticks queue
//! (one pending tick lands on restore) and nothing preempts the CPU
//! that owns the VMCB/host-save state. The session is bounded by the
//! audited lane-04 budget (quiet/absolute exit caps), not wall clock —
//! an idle prompt burns exits at the guest tick rate and hits the
//! quiet bound honestly rather than pinning the CPU forever.
//!
//! ## CPU0 requirement
//!
//! The VMCB and HSAVE are per-CPU objects owned by BSP (`BSP_SVM`,
//! `init_bsp_svm`'s `cpu_id != 0` gate). A caller arriving on another
//! core gets `SYS_ERR_GUEST_RETRY` after the handler arms a
//! self-migration to CPU0 — the init side yields once and retries.

#![allow(dead_code)]

use core::sync::atomic::{AtomicBool, Ordering};

// The pure session-report half lives beside the device model so the
// r01a-host suite mounts it (`uart16550_com2.rs` is already `#[path]`-ed
// into the test crate); this file keeps only the kernel-glue halves —
// arming, telemetry flag, backend dispatch.
pub use crate::arch::x86_64::uart16550_com2::{
    GuestConsoleOutcome, classify_end_reason, pack_report,
};
use crate::syscall::abi::{
    SYS_ERR_GUEST_ACTIVE, SYS_ERR_GUEST_PAYLOAD, SYS_ERR_GUEST_RETRY,
    SYS_ERR_GUEST_UNSUPPORTED,
};

// The `GUEST_RUN_END_*` reason codes exist in three places by ABI
// contract: the pure model (single source the backends classify
// against), `syscall::abi` (kernel's public ABI table), and
// `shared/src/syscall_abi.rs` (the ring-3 twin). Pin the kernel pair at
// compile time; the shared twin is pinned by the host test suite's
// abi_gates.
const _: () = {
    use crate::arch::x86_64::uart16550_com2 as m;
    use crate::syscall::abi as a;
    assert!(m::GUEST_RUN_END_DETACH == a::GUEST_RUN_END_DETACH);
    assert!(m::GUEST_RUN_END_POWEROFF == a::GUEST_RUN_END_POWEROFF);
    assert!(m::GUEST_RUN_END_QUIET == a::GUEST_RUN_END_QUIET);
    assert!(m::GUEST_RUN_END_CAP == a::GUEST_RUN_END_CAP);
    assert!(m::GUEST_RUN_END_FAULT == a::GUEST_RUN_END_FAULT);
};

/// Single-session arming flag — one physical COM1 wire, one bridge.
/// A second `SYS_GUEST_RUN` fails fast with `SYS_ERR_GUEST_ACTIVE`
/// instead of stealing the wire mid-session.
static GUEST_CONSOLE_ARMED: AtomicBool = AtomicBool::new(false);

/// `SYS_GUEST_RUN` dispatcher body — the arming gate + run + report
/// pack. Compiled unconditionally so the verb exists in every build;
/// without `hypervisor-linux-smoke` it returns the honest
/// `SYS_ERR_GUEST_UNSUPPORTED`.
#[cfg(feature = "hypervisor-linux-smoke")]
pub fn sys_guest_run() -> u64 {
    if GUEST_CONSOLE_ARMED.swap(true, Ordering::AcqRel) {
        crate::serial_println!("[GCONS] run refused: session already armed");
        return SYS_ERR_GUEST_ACTIVE;
    }
    let outcome = guest_console_run_locked();
    GUEST_CONSOLE_ARMED.store(false, Ordering::Release);
    match outcome {
        Ok(outcome) => pack_report(&outcome),
        Err(code) => code,
    }
}

#[cfg(not(feature = "hypervisor-linux-smoke"))]
pub fn sys_guest_run() -> u64 {
    SYS_ERR_GUEST_UNSUPPORTED
}

/// The gated run: CPU0 check → payload check → arming markers → the
/// arch backend's bounded `without_interrupts` session → exit marker.
#[cfg(feature = "hypervisor-linux-smoke")]
fn guest_console_run_locked() -> Result<GuestConsoleOutcome, u64> {
    // CPU0 requirement: the VMCB/HSAVE are BSP-owned objects. On a
    // foreign core we widen the caller's affinity to include CPU0, arm
    // a pending self-migration, and hand the caller a typed retry —
    // it yields once, reschedules onto CPU0, and calls again.
    if crate::mm::tlb::current_cpu_index() != 0 {
        if let Some(idx) = crate::sched::scheduler::current_thread_idx() {
            crate::sched::scheduler::with_tcb_mut(idx, |tcb| {
                tcb.affinity_mask |= 1;
            });
            let _ = crate::sched::scheduler::request_current_thread_migration(idx, 0);
        }
        return Err(SYS_ERR_GUEST_RETRY);
    }

    if !crate::arch::x86_64::vmx::linux_guest_payload_present() {
        return Err(SYS_ERR_GUEST_PAYLOAD);
    }

    crate::serial_println!(
        "[GCONS] enter — COM1 claimed for guest console (escape: '~.' at line start)"
    );
    crate::syscall::set_guest_console_active(true);
    // The whole launch+session runs inside `without_interrupts`: with
    // host IF=0 the LAPIC/PIT ticks queue, nothing preempts the CPU off
    // its VMCB/HSAVE ownership, and — measured on this WSL2 host — the
    // count of L1 ring-3 re-entries (the known nested-virt emulation
    // limit documented in kernel/logs/lane04/REPRODUCE.md) stays zero
    // for the session's duration. The affinity pin is belt-and-braces
    // so even a deferred preemption landing at unmask time cannot move
    // the session off CPU0's BSP-owned VMCB.
    if let Some(idx) = crate::sched::scheduler::current_thread_idx() {
        let _ = crate::sched::scheduler::set_affinity(idx, 1);
    }
    let result = crate::arch::x86_64::interrupts::without_interrupts(|| unsafe {
        core::ptr::write_bytes(
            (*core::ptr::addr_of_mut!(GUEST_LAUNCH_STACK)).0.as_mut_ptr(),
            GUEST_LAUNCH_STACK_FILL,
            GUEST_LAUNCH_STACK_BYTES,
        );
        run_on_guest_launch_stack();
        (*core::ptr::addr_of_mut!(GUEST_LAUNCH_RESULT)).take()
    });
    crate::syscall::set_guest_console_active(false);
    let stack_high_water = guest_launch_stack_high_water();

    match result {
        Some(Ok(outcome)) => {
            crate::serial_println!(
                "[GCONS] exit reason={} com2(tx={} rx={} drop={}) stack_hw={}B",
                outcome.end_reason,
                outcome.com2_tx,
                outcome.com2_rx_guest,
                outcome.com2_dropped,
                stack_high_water
            );
            Ok(outcome)
        }
        Some(Err(err)) => {
            crate::serial_println!(
                "[GCONS] run failed to arm: {:?} stack_hw={}B",
                err,
                stack_high_water
            );
            Err(SYS_ERR_GUEST_UNSUPPORTED)
        }
        None => {
            // The naked trampoline returned without a parked result —
            // only reachable if `guest_launch_body` never ran (a
            // stack-switch defect), which is a kernel bug, not a guest
            // condition.
            crate::serial_println!("[GCONS] launch-stack trampoline returned no result");
            Err(SYS_ERR_GUEST_UNSUPPORTED)
        }
    }
}

/// TEMP-BISECT: run `guest_launch_body` on the private launch stack
/// from an arbitrary kernel context (used by a boot-time hook to test
/// the stack switch outside the syscall path).
#[cfg(feature = "hypervisor-linux-smoke")]
pub fn guest_launch_on_stack_for_test() {
    unsafe {
        core::ptr::write_bytes(
            (*core::ptr::addr_of_mut!(GUEST_LAUNCH_STACK)).0.as_mut_ptr(),
            GUEST_LAUNCH_STACK_FILL,
            GUEST_LAUNCH_STACK_BYTES,
        );
        run_on_guest_launch_stack();
        let r = (*core::ptr::addr_of_mut!(GUEST_LAUNCH_RESULT)).take();
        crate::serial_println!(
            "[BISECT] launch-stack test result present={} stack_hw={}B",
            r.is_some(),
            guest_launch_stack_high_water()
        );
    }
}

/// Deepest byte touched on the private launch stack — first non-fill
/// offset converted to bytes-from-the-top. `SYS_GUEST_RUN` is
/// single-session gated so the scan races nothing.
#[cfg(feature = "hypervisor-linux-smoke")]
fn guest_launch_stack_high_water() -> usize {
    unsafe {
        let base = (*core::ptr::addr_of_mut!(GUEST_LAUNCH_STACK)).0.as_ptr();
        let mut untouched = 0usize;
        while untouched < GUEST_LAUNCH_STACK_BYTES
            && *base.add(untouched) == GUEST_LAUNCH_STACK_FILL
        {
            untouched += 1;
        }
        GUEST_LAUNCH_STACK_BYTES - untouched
    }
}

// ---------------------------------------------------------------------------
// Dedicated launch stack
// ---------------------------------------------------------------------------
//
// The lane-04 launch path has a ~197 KiB debug frame —
// `launch_linux_guest_console`'s prologue probes 0x30c18 bytes —
// because the whole guest object graph (`SvmLinuxGuest` →
// `PreparedLinuxGuest`, VMCB page, capability/init reports) travels by
// value and the debug codegen reserves a slot per temporary. The
// boot-time smoke reaches that appetite on the BSP's boot stack; the
// shell `guest` verb reaches it on the caller's 256 KiB managed kernel
// stack (sched::scheduler::STACK_SIZE), of which ~66 KiB is already
// spent by the syscall dispatch chain — measured on hardware: the
// frame's final stack-probe page faulted 0x6a8 bytes into
// KERNEL_STACKS slot 10's guard band (≈263 KiB appetite vs 256 KiB
// usable), escalating to a double fault.
//
// Shrinking the frame is fragile (any refactor re-blows it) and the
// scheduler exposes no kernel-thread spawn API, so the session runs on
// a dedicated 512 KiB private stack instead. Safety rests on the
// gates already proven above: CPU0-pinned caller, single-session
// `GUEST_CONSOLE_ARMED`, and the whole switch inside
// `without_interrupts` — nothing can co-tenant or preempt the stack.
const GUEST_LAUNCH_STACK_BYTES: usize = 512 * 1024;
const GUEST_LAUNCH_STACK_FILL: u8 = 0x5a;

#[repr(C, align(4096))]
struct GuestLaunchStack([u8; GUEST_LAUNCH_STACK_BYTES]);

#[cfg(feature = "hypervisor-linux-smoke")]
static mut GUEST_LAUNCH_STACK: GuestLaunchStack =
    GuestLaunchStack([0; GUEST_LAUNCH_STACK_BYTES]);

#[cfg(feature = "hypervisor-linux-smoke")]
static mut GUEST_LAUNCH_RESULT: Option<
    Result<GuestConsoleOutcome, crate::arch::x86_64::hypervisor::HypervisorError>,
> = None;

/// The function actually run on the private stack: the real launch,
/// with the outcome parked in a static for the caller's own stack to
/// collect (naked fns cannot return Rust `Result`s across the asm
/// boundary honestly, so the handoff is explicit).
#[cfg(feature = "hypervisor-linux-smoke")]
extern "C" fn guest_launch_body() {
    let result = crate::arch::x86_64::hypervisor::launch_linux_guest_console();
    unsafe {
        *core::ptr::addr_of_mut!(GUEST_LAUNCH_RESULT) = Some(result);
    }
}

/// Switch to `GUEST_LAUNCH_STACK` and run `guest_launch_body` there,
/// then restore the caller's stack. `rbp` holds the old stack head
/// across the switch so the epilogue needs no scratch register and no
/// extra frame. The callee is entered with a 16-byte-aligned `rsp`
/// (SysV entry expects rsp%16 == 8 after the pushed return address).
///
/// # Safety
/// Only called from `guest_console_run_locked`, which has already
/// proven: CPU0 (`init_bsp_svm`'s BSP-owned VMCB/HSAVE), single
/// session (`GUEST_CONSOLE_ARMED`), interrupts masked for the whole
/// switch (the enclosing `without_interrupts`). `GUEST_LAUNCH_STACK`
/// therefore has exactly one tenant at a time.
#[cfg(feature = "hypervisor-linux-smoke")]
#[unsafe(naked)]
unsafe extern "C" fn run_on_guest_launch_stack() {
    core::arch::naked_asm!(
        "push rbp",
        "mov rbp, rsp",
        "lea rsp, [rip + {stack}]",
        "add rsp, {bytes}",
        "and rsp, -16",
        "call {body}",
        "mov rsp, rbp",
        "pop rbp",
        "ret",
        stack = sym GUEST_LAUNCH_STACK,
        bytes = const GUEST_LAUNCH_STACK_BYTES,
        body = sym guest_launch_body,
    );
}
