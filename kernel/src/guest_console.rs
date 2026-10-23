//! # Lane-04 host-console guest bridge — `SYS_GUEST_RUN` owner
//!
//! The `guest`/`vconsole` shell verb's kernel half: attach the host's
//! own COM1 wire to the lane-04 guest's emulated COM2 for the bounded
//! session. `SYS_GUEST_RUN(op)` selects the lifecycle op on RDI —
//! `ATTACH` resumes a session parked by a previous `~.` (SVM backend)
//! or boots fresh, `FRESH` retires any park then boots, `KILL` tears
//! the parked session down through the §9.5 doorbell flush. On the
//! VMX backend a `~.` detach always tears down (no park — the report's
//! `parked` bit stays clear so init never promises a resume that
//! would not come); `KILL` there is a well-formed `NoParked`.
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

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

// The pure session-report half lives beside the device model so the
// r01a-host suite mounts it (`uart16550_com2.rs` is already `#[path]`-ed
// into the test crate); this file keeps only the kernel-glue halves —
// arming, telemetry flag, backend dispatch.
pub use crate::arch::x86_64::uart16550_com2::{
    GUEST_EXEC_CMD_MAX, GuestConsoleOutcome, GuestKillOutcome, SessionDisposition,
    classify_end_reason, kill_outcome_code, pack_report, session_disposition,
    session_disposition_exec,
};
use crate::syscall::abi::{
    GUEST_RUN_OP_ATTACH, GUEST_RUN_OP_EXEC, GUEST_RUN_OP_FRESH, GUEST_RUN_OP_KILL,
    SYS_ERR_GUEST_ACTIVE, SYS_ERR_GUEST_ARG, SYS_ERR_GUEST_OP, SYS_ERR_GUEST_PAYLOAD,
    SYS_ERR_GUEST_RETRY, SYS_ERR_GUEST_UNSUPPORTED,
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
    // Op selectors + KILL outcome codes get the same parity pin.
    assert!(m::GUEST_RUN_END_EXEC == a::GUEST_RUN_END_EXEC);
    assert!(m::GUEST_RUN_OP_ATTACH == a::GUEST_RUN_OP_ATTACH);
    assert!(m::GUEST_RUN_OP_KILL == a::GUEST_RUN_OP_KILL);
    assert!(m::GUEST_RUN_OP_FRESH == a::GUEST_RUN_OP_FRESH);
    assert!(m::GUEST_RUN_OP_EXEC == a::GUEST_RUN_OP_EXEC);
    assert!(m::GUEST_EXEC_CMD_MAX as u64 == a::GUEST_EXEC_CMD_MAX);
    assert!(m::GUEST_KILL_NONE == a::GUEST_KILL_NONE);
    assert!(m::GUEST_KILL_TORN_DOWN == a::GUEST_KILL_TORN_DOWN);
    assert!(m::GUEST_KILL_QUARANTINED == a::GUEST_KILL_QUARANTINED);
};

/// Single-session arming flag — one physical COM1 wire, one bridge.
/// A second `SYS_GUEST_RUN` fails fast with `SYS_ERR_GUEST_ACTIVE`
/// instead of stealing the wire mid-session.
static GUEST_CONSOLE_ARMED: AtomicBool = AtomicBool::new(false);

/// Fresh-boot session ordinal — shared by both backends so
/// `session_id` means "which distinct guest boot" no matter who drove
/// the attach. Counts new boots ONLY: a resumed park keeps the id it
/// was booted under (the SVM launcher does not take an id on the
/// resume arm); the VMX backend — which never parks — takes an id on
/// every attach, which is exactly the truthful accounting there.
#[cfg(feature = "hypervisor-linux-smoke")]
static GUEST_SESSION_SEQ: core::sync::atomic::AtomicU64 =
    core::sync::atomic::AtomicU64::new(0);

/// Allocate the next fresh-boot session ordinal. Callers: SVM's
/// `new_fresh` arm and the VMX launcher (unconditional — every VMX
/// attach is a fresh boot).
#[cfg(feature = "hypervisor-linux-smoke")]
pub fn next_guest_session_id() -> u64 {
    GUEST_SESSION_SEQ.fetch_add(1, Ordering::Relaxed) + 1
}

/// `SYS_GUEST_RUN` dispatcher body — op decode + the arming gate + run
/// + report pack. Compiled unconditionally so the verb exists in every
/// build; without `hypervisor-linux-smoke` it returns the honest
/// `SYS_ERR_GUEST_UNSUPPORTED`.
///
/// RDI op contract (`GUEST_RUN_OP_*`):
///   ATTACH — resume the parked session or boot fresh (0);
///   FRESH  — retire any park, then boot fresh (2);
///   KILL   — §9.5-teardown the parked session, return a
///            `GUEST_KILL_*` code instead of a session report (1);
///   EXEC   — scripted `guest exec`: `cmd_ptr`/`cmd_len` (RSI/RDX) is
///            the command line, staged into `GUEST_LAUNCH_EXEC_*` and
///            typed into the guest's ttyS1 with the `__VGX_$?__` status
///            marker (3).
#[cfg(feature = "hypervisor-linux-smoke")]
pub fn sys_guest_run(op: u64, cmd_ptr: u64, cmd_len: u64) -> u64 {
    match op {
        GUEST_RUN_OP_KILL => {
            // KILL holds the same arming flag for the teardown's
            // duration: it fully serializes kill↔attach (an attach
            // landing mid-teardown fails fast rather than resuming a
            // half-flushed guest) AND refuses while a console session
            // runs — the running attach owns CPU0 with IF=0, so a
            // doorbell flush aimed at its run-CPU mask would stall the
            // caller until that session ended on its own.
            if GUEST_CONSOLE_ARMED.swap(true, Ordering::AcqRel) {
                crate::serial_println!(
                    "[GCONS] kill refused: session armed — detach first"
                );
                return SYS_ERR_GUEST_ACTIVE;
            }
            // The teardown rides the same private launch stack the
            // attach takes — see `guest_console_kill_locked` for why
            // the caller's 256 KiB stack provably cannot host it.
            let outcome = guest_console_kill_locked();
            GUEST_CONSOLE_ARMED.store(false, Ordering::Release);
            match outcome {
                Some(outcome) => kill_outcome_code(outcome),
                None => {
                    crate::serial_println!(
                        "[GCONS] kill-stack trampoline returned no result"
                    );
                    SYS_ERR_GUEST_UNSUPPORTED
                }
            }
        }
        GUEST_RUN_OP_EXEC => {
            // Scripted exec (`guest exec <cmd>`): the command line is
            // a user pointer — validate and copy it in BEFORE the
            // arming gate so a bad argument never disturbs armed/parked
            // state. An empty line, an over-cap length, a bad user
            // window, or a CR/LF (which would split the injection and
            // detach the marker's `$?` from the command's real status)
            // all get the same typed refusal.
            if cmd_len == 0 || cmd_len > GUEST_EXEC_CMD_MAX as u64 {
                crate::serial_println!(
                    "[GCONS] exec refused: bad cmd_len={}",
                    cmd_len
                );
                return SYS_ERR_GUEST_ARG;
            }
            let mut line = [0u8; GUEST_EXEC_CMD_MAX];
            if crate::mm::usercopy::copy_from_user(
                cmd_ptr,
                &mut line[..cmd_len as usize],
            )
            .is_err()
            {
                crate::serial_println!(
                    "[GCONS] exec refused: cmd copyin failed ptr={:#x} len={}",
                    cmd_ptr,
                    cmd_len
                );
                return SYS_ERR_GUEST_ARG;
            }
            let line = &line[..cmd_len as usize];
            if line.contains(&b'\n') || line.contains(&b'\r') {
                crate::serial_println!("[GCONS] exec refused: CR/LF in command line");
                return SYS_ERR_GUEST_ARG;
            }
            if GUEST_CONSOLE_ARMED.swap(true, Ordering::AcqRel) {
                crate::serial_println!("[GCONS] exec refused: session already armed");
                return SYS_ERR_GUEST_ACTIVE;
            }
            // Stage the line for the launch body — the naked stack
            // switch cannot carry arguments, and `GUEST_CONSOLE_ARMED`
            // makes this static single-tenant for the run's duration.
            unsafe {
                (*core::ptr::addr_of_mut!(GUEST_LAUNCH_EXEC_CMD))[..line.len()]
                    .copy_from_slice(line);
            }
            GUEST_LAUNCH_EXEC_LEN.store(line.len() as u64, Ordering::Release);
            let outcome = guest_console_run_locked(false);
            GUEST_LAUNCH_EXEC_LEN.store(0, Ordering::Release);
            GUEST_CONSOLE_ARMED.store(false, Ordering::Release);
            match outcome {
                Ok(outcome) => pack_report(&outcome),
                Err(code) => code,
            }
        }
        GUEST_RUN_OP_ATTACH | GUEST_RUN_OP_FRESH => {
            if GUEST_CONSOLE_ARMED.swap(true, Ordering::AcqRel) {
                crate::serial_println!("[GCONS] run refused: session already armed");
                return SYS_ERR_GUEST_ACTIVE;
            }
            GUEST_LAUNCH_EXEC_LEN.store(0, Ordering::Release);
            let outcome = guest_console_run_locked(op == GUEST_RUN_OP_FRESH);
            GUEST_CONSOLE_ARMED.store(false, Ordering::Release);
            match outcome {
                Ok(outcome) => pack_report(&outcome),
                Err(code) => code,
            }
        }
        _ => {
            crate::serial_println!("[GCONS] run refused: unknown op={}", op);
            SYS_ERR_GUEST_OP
        }
    }
}

#[cfg(not(feature = "hypervisor-linux-smoke"))]
pub fn sys_guest_run(_op: u64, _cmd_ptr: u64, _cmd_len: u64) -> u64 {
    SYS_ERR_GUEST_UNSUPPORTED
}

/// The gated run: CPU0 check → payload check → arming markers → the
/// arch backend's bounded `without_interrupts` session → exit marker.
/// `force_fresh` is `GUEST_RUN_OP_FRESH` — the backend retires a parked
/// session through the §9.5 teardown before booting (it survives to
/// the launch body through `GUEST_LAUNCH_FORCE_FRESH` because the
/// naked stack-switch trampoline takes no arguments).
#[cfg(feature = "hypervisor-linux-smoke")]
fn guest_console_run_locked(force_fresh: bool) -> Result<GuestConsoleOutcome, u64> {
    // CPU0 requirement: the VMCB/HSAVE are BSP-owned objects. On a
    // foreign core we widen the caller's affinity to include CPU0, arm
    // a pending self-migration, and hand the caller a typed retry —
    // it yields once, reschedules onto CPU0, and calls again.
    if crate::mm::tlb::current_cpu_index() != 0 {
        if let Some(idx) = crate::sched::scheduler::current_thread_idx() {
            crate::sched::scheduler::with_tcb_mut(idx, |tcb| {
                tcb.affinity_mask |= 1;
            });
            let arm = crate::sched::scheduler::request_current_thread_migration(idx, 0);
            crate::serial_println!(
                "[GCONS] off-CPU0 attach: idx={} cpu={} migrate-arm={:?}",
                idx,
                crate::mm::tlb::current_cpu_index(),
                arm
            );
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
    // Snapshot the 4 KiB page containing DIRECT_MAP_READY before the
    // run so a post-run diff can measure the clobber's extent: a whole
    // zeroed page means the phys page backing these statics was freed
    // and reused (and then zero-filled) by a PMM client; a sparse diff
    // means a stray write (stack underflow or a wild pointer).
    let flag_page = crate::mm::pmm::direct_map_ready_addr() & !0xfffusize;
    let mut pre_snapshot = [0u8; 4096];
    unsafe {
        core::ptr::copy_nonoverlapping(
            flag_page as *const u8,
            pre_snapshot.as_mut_ptr(),
            4096,
        );
    }
    GUEST_LAUNCH_JOB.store(LAUNCH_JOB_RUN, Ordering::Release);
    GUEST_LAUNCH_FORCE_FRESH.store(force_fresh, Ordering::Release);
    let result = crate::arch::x86_64::interrupts::without_interrupts(|| unsafe {
        core::ptr::write_bytes(
            core::ptr::addr_of_mut!(GUEST_LAUNCH_STACK) as *mut u8,
            GUEST_LAUNCH_STACK_FILL,
            GUEST_LAUNCH_TOTAL_BYTES,
        );
        run_on_guest_launch_stack();
        (*core::ptr::addr_of_mut!(GUEST_LAUNCH_RESULT)).take()
    });
    crate::syscall::set_guest_console_active(false);
    let stack_high_water = guest_launch_stack_high_water();
    let guard_mark = guest_launch_guard_mark();
    let dmap = crate::mm::pmm::direct_map_ready();
    report_flag_page_diff(flag_page, &pre_snapshot);
    if guard_mark != usize::MAX {
        crate::serial_println!(
            "[GCONS][WARN] launch-stack UNDERFLOW: deepest write {}B below stack base (guard={}B)",
            GUEST_LAUNCH_GUARD_BYTES - guard_mark,
            GUEST_LAUNCH_GUARD_BYTES
        );
    }
    if !dmap {
        crate::serial_println!(
            "[GCONS][WARN] DIRECT_MAP_READY observed false after run — stray write into low BSS (launch-stack underflow or neighbour)"
        );
    }

    match result {
        Some(Ok(outcome)) => {
            crate::serial_println!(
                "[GCONS] exit session={} reason={} resumed={} parked={} com2(tx={} rx={} drop={}) stack_hw={}B dmap={}",
                outcome.session_id,
                outcome.end_reason,
                outcome.resumed,
                outcome.parked,
                outcome.com2_tx,
                outcome.com2_rx_guest,
                outcome.com2_dropped,
                stack_high_water,
                dmap
            );
            Ok(outcome)
        }
        Some(Err(err)) => {
            crate::serial_println!(
                "[GCONS] run failed to arm: {:?} stack_hw={}B dmap={}",
                err,
                stack_high_water,
                dmap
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

/// `SYS_GUEST_RUN(op=KILL)` — the §9.5 teardown of the parked session,
/// run on the private launch stack for exactly the reason the launch
/// is: `SvmGuestSession` is ~49 KiB of by-value state (`Option::take`
/// alone probes a 0xc348-byte frame, `mem::replace` and the
/// `teardown_svm_guest_session` argument move each carry another), and
/// the caller's 256 KiB managed stack — ~47 KiB already spent in
/// `dispatch` — provably underflows: 2026-10-23 on WSL2 KVM a `guest
/// kill` double-faulted when `take`'s stack-probe write stepped into
/// `KERNEL_STACKS`' unmapped guard band (RSP landed 0x18 bytes above
/// the band base).
///
/// Unlike the attach path this needs no CPU0 pin and no payload probe:
/// the doorbell owns cross-CPU delivery so the flush initiates from
/// wherever the caller sits. `without_interrupts` still wraps the
/// stack switch itself — an IRQ landing mid-switch could preempt a
/// thread whose `rsp` lives inside `GUEST_LAUNCH_STACK`, and a parked
/// frame there would be wiped by the next fill.
#[cfg(feature = "hypervisor-linux-smoke")]
fn guest_console_kill_locked() -> Option<GuestKillOutcome> {
    GUEST_LAUNCH_JOB.store(LAUNCH_JOB_KILL, Ordering::Release);
    let result = crate::arch::x86_64::interrupts::without_interrupts(|| unsafe {
        core::ptr::write_bytes(
            core::ptr::addr_of_mut!(GUEST_LAUNCH_STACK) as *mut u8,
            GUEST_LAUNCH_STACK_FILL,
            GUEST_LAUNCH_TOTAL_BYTES,
        );
        run_on_guest_launch_stack();
        (*core::ptr::addr_of_mut!(GUEST_LAUNCH_KILL_RESULT)).take()
    });
    let stack_high_water = guest_launch_stack_high_water();
    let guard_mark = guest_launch_guard_mark();
    if guard_mark != usize::MAX {
        crate::serial_println!(
            "[GCONS][WARN] kill launch-stack UNDERFLOW: deepest write {}B below stack base (guard={}B)",
            GUEST_LAUNCH_GUARD_BYTES - guard_mark,
            GUEST_LAUNCH_GUARD_BYTES
        );
    }
    crate::serial_println!(
        "[GCONS] kill done: outcome={:?} stack_hw={}B",
        result,
        stack_high_water
    );
    result
}

/// Deepest byte touched on the private launch stack — first non-fill
/// offset converted to bytes-from-the-top. `SYS_GUEST_RUN` is
/// single-session gated so the scan races nothing.
#[cfg(feature = "hypervisor-linux-smoke")]
fn guest_launch_stack_high_water() -> usize {
    unsafe {
        let base = (*core::ptr::addr_of_mut!(GUEST_LAUNCH_STACK))
            .stack
            .as_ptr();
        let mut untouched = 0usize;
        while untouched < GUEST_LAUNCH_STACK_BYTES
            && *base.add(untouched) == GUEST_LAUNCH_STACK_FILL
        {
            untouched += 1;
        }
        GUEST_LAUNCH_STACK_BYTES - untouched
    }
}

/// First non-fill offset in the guard band, or `usize::MAX` when the
/// band is untouched. A touched guard is the launch-stack underflow
/// signature: the write that clobbered `DIRECT_MAP_READY` on
/// 2026-10-20 (guard sits between the stack base and the low-BSS
/// statics, so an undersized stack writes the guard before it can
/// reach a live static).
#[cfg(feature = "hypervisor-linux-smoke")]
fn guest_launch_guard_mark() -> usize {
    unsafe {
        let base = (*core::ptr::addr_of_mut!(GUEST_LAUNCH_STACK))
            .guard
            .as_ptr();
        let mut i = 0usize;
        while i < GUEST_LAUNCH_GUARD_BYTES {
            if *base.add(i) != GUEST_LAUNCH_STACK_FILL {
                return i;
            }
            i += 1;
        }
        usize::MAX
    }
}

/// Post-run diff of the DIRECT_MAP_READY page against the pre-run
/// snapshot. Prints the changed-byte count, the zeroed-byte count, and
/// the lowest changed qwords — the corruption-extent evidence used to
/// tell "phys page freed + zero-filled by a PMM client" (whole page
/// gone) from "wild spill" (a handful of qwords).
#[cfg(feature = "hypervisor-linux-smoke")]
fn report_flag_page_diff(flag_page: usize, pre: &[u8; 4096]) {
    let post = unsafe { core::slice::from_raw_parts(flag_page as *const u8, 4096) };
    let mut changed = 0usize;
    let mut zeroed = 0usize;
    let mut first = usize::MAX;
    let mut last = 0usize;
    for i in 0..4096 {
        if post[i] != pre[i] {
            changed += 1;
            if post[i] == 0 {
                zeroed += 1;
            }
            if first == usize::MAX {
                first = i;
            }
            last = i;
        }
    }
    if changed == 0 {
        crate::serial_println!("[GCONS] flag-page diff: clean (0/4096 changed)");
        return;
    }
    crate::serial_println!(
        "[GCONS][WARN] flag-page diff: {}B changed ({}B now zero) span=[{:#x}..{:#x}] of {:#x}",
        changed,
        zeroed,
        first,
        last,
        flag_page
    );
    let mut i = first;
    let mut shown = 0u32;
    while i <= last && shown < 8 {
        let q = unsafe { *(flag_page as *const u64).add(i / 8) };
        let pre_q = unsafe { *(pre.as_ptr() as *const u64).add(i / 8) };
        if q != pre_q {
            crate::serial_println!(
                "[GCONS][WARN]   +{:#x}: {:#x} -> {:#x}",
                (i / 8) * 8,
                pre_q,
                q
            );
            shown += 1;
        }
        i += 8;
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
// a dedicated private stack instead. Safety rests on the gates already
// proven above: CPU0-pinned caller, single-session `GUEST_CONSOLE_ARMED`,
// and the whole switch inside `without_interrupts` — nothing can
// co-tenant or preempt the stack.
//
// Sizing, measured 2026-10-22 (KVM, live `guest` verb): the full
// launch+session path descended the entire 512 KiB stack *and*
// 123 368 bytes into the 256 KiB guard — a real appetite of ≈640 KiB
// (`stack_hw=524288B`, guard_mark WARN in
// `guest-console-20261021-211837.serial.txt`). That underflow is also
// the mechanism behind the 2026-10-20 post-detach PMM #PF: an earlier,
// shallower layout let the descent reach `DIRECT_MAP_READY`, after
// which `BuddyAllocator` treated raw phys addrs as direct-mapped VAs.
// 1 MiB puts ~390 KiB of headroom over the measured appetite; the
// 256 KiB guard stays on as the tripwire that would prove any further
// growth before it reaches a live static.
const GUEST_LAUNCH_STACK_BYTES: usize = 1024 * 1024;
/// Guard band below the stack: catches a deeper-than-budget frame
/// before it reaches the low-BSS statics (`DIRECT_MAP_READY` et al.)
/// and — because it shares the fill pattern — *measures* the
/// underflow post-run. 256 KiB doubles the audited appetite headroom.
const GUEST_LAUNCH_GUARD_BYTES: usize = 256 * 1024;
const GUEST_LAUNCH_TOTAL_BYTES: usize =
    GUEST_LAUNCH_GUARD_BYTES + GUEST_LAUNCH_STACK_BYTES;
const GUEST_LAUNCH_STACK_FILL: u8 = 0x5a;

/// `repr(C)` field order is memory order: `guard` lands at the lower
/// addresses, `stack` above it — an underflow descending from the
/// stack top writes `guard` before any neighbouring static.
#[repr(C, align(4096))]
struct GuestLaunchStack {
    guard: [u8; GUEST_LAUNCH_GUARD_BYTES],
    stack: [u8; GUEST_LAUNCH_STACK_BYTES],
}

#[cfg(feature = "hypervisor-linux-smoke")]
static mut GUEST_LAUNCH_STACK: GuestLaunchStack = GuestLaunchStack {
    guard: [0; GUEST_LAUNCH_GUARD_BYTES],
    stack: [0; GUEST_LAUNCH_STACK_BYTES],
};

#[cfg(feature = "hypervisor-linux-smoke")]
static mut GUEST_LAUNCH_RESULT: Option<
    Result<GuestConsoleOutcome, crate::arch::x86_64::hypervisor::HypervisorError>,
> = None;

/// The `GUEST_RUN_OP_FRESH` flag carried into the launch body — set by
/// `guest_console_run_locked` under `GUEST_CONSOLE_ARMED` before the
/// stack switch, read once there (the naked trampoline cannot pass
/// arguments; the arming gate makes the static single-tenant).
#[cfg(feature = "hypervisor-linux-smoke")]
static GUEST_LAUNCH_FORCE_FRESH: AtomicBool = AtomicBool::new(false);

/// `GUEST_RUN_OP_EXEC` command-line staging — written by `sys_guest_run`
/// under `GUEST_CONSOLE_ARMED` before the stack switch (the naked
/// trampoline takes no arguments), read once by `guest_launch_body`.
/// `GUEST_LAUNCH_EXEC_LEN == 0` means a plain attach/fresh run.
#[cfg(feature = "hypervisor-linux-smoke")]
static mut GUEST_LAUNCH_EXEC_CMD: [u8; GUEST_EXEC_CMD_MAX] =
    [0; GUEST_EXEC_CMD_MAX];
#[cfg(feature = "hypervisor-linux-smoke")]
static GUEST_LAUNCH_EXEC_LEN: AtomicU64 = AtomicU64::new(0);

/// Which job `guest_launch_body` performs after the stack switch.
/// `LAUNCH_JOB_KILL` rides the same private stack because the parked
/// `SvmGuestSession` is ~49 KiB of by-value state — `Option::take`,
/// `mem::replace`, and the `teardown_svm_guest_session` argument each
/// reserve ~49 KiB frames that sum past the 256 KiB managed stack
/// (measured live: the 2026-10-23 `guest kill` double fault).
#[cfg(feature = "hypervisor-linux-smoke")]
const LAUNCH_JOB_RUN: u64 = 0;
#[cfg(feature = "hypervisor-linux-smoke")]
const LAUNCH_JOB_KILL: u64 = 1;
#[cfg(feature = "hypervisor-linux-smoke")]
static GUEST_LAUNCH_JOB: AtomicU64 = AtomicU64::new(LAUNCH_JOB_RUN);

/// KILL's handoff slot — `Option` like `GUEST_LAUNCH_RESULT` (`None`
/// back means the trampoline never reached the body: kernel bug, not a
/// guest condition).
#[cfg(feature = "hypervisor-linux-smoke")]
static mut GUEST_LAUNCH_KILL_RESULT: Option<GuestKillOutcome> = None;

/// The function actually run on the private stack: the real launch or
/// the parked-session teardown, with the outcome parked in a static
/// for the caller's own stack to collect (naked fns cannot return Rust
/// values across the asm boundary honestly, so the handoff is
/// explicit).
#[cfg(feature = "hypervisor-linux-smoke")]
extern "C" fn guest_launch_body() {
    if GUEST_LAUNCH_JOB.load(Ordering::Acquire) == LAUNCH_JOB_KILL {
        let outcome = crate::arch::x86_64::hypervisor::kill_parked_guest_console();
        unsafe {
            *core::ptr::addr_of_mut!(GUEST_LAUNCH_KILL_RESULT) = Some(outcome);
        }
        return;
    }
    let force_fresh = GUEST_LAUNCH_FORCE_FRESH.load(Ordering::Acquire);
    let exec_len = GUEST_LAUNCH_EXEC_LEN.load(Ordering::Acquire) as usize;
    let result = if exec_len > 0 {
        // `guest exec`: the staged command line rides into the SVM
        // launcher's exec pump — the VMX backend answers an honest
        // unsupported (no park/exec channel there).
        let cmd = unsafe { &(*core::ptr::addr_of!(GUEST_LAUNCH_EXEC_CMD))[..exec_len] };
        crate::arch::x86_64::hypervisor::launch_linux_guest_exec(force_fresh, cmd)
    } else {
        crate::arch::x86_64::hypervisor::launch_linux_guest_console(force_fresh)
    };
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
        bytes = const GUEST_LAUNCH_TOTAL_BYTES,
        body = sym guest_launch_body,
    );
}
