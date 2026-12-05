//! # Priority-Based Preemptive Scheduler
//!
//! 256 priority levels with round-robin within each level.
//! Decentralized per-core run queues to prevent spinlock contention.
//! Uses fine-grained locking on thread slots rather than a single global lock.

#[cfg(feature = "r01c2-smp-migration")]
use core::sync::atomic::AtomicUsize;
#[cfg(feature = "r01c1-runtime-mpmc")]
use core::sync::atomic::AtomicU8;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use spin::Mutex;

use super::lifetime::{self, SwitchTarget, TcbIdentity};
use super::placement::{self, ThreadPlacement, CORE_QUEUE_COUNT};
use super::sc::SchedContext;
use super::tcb::{BlockedOn, Tcb, ThreadState};
use super::timer_rearm;
use crate::arch::CpuContext;
use crate::cap::capability::Capability;
use crate::mm::address::{PhysAddr, VirtAddr};
use crate::mm::vmm::PageTableManager;
use heapless::binary_heap::{BinaryHeap, Max};

/// Number of priority levels.
const NUM_PRIORITIES: usize = 256;
/// Maximum number of threads supported concurrently.
pub const MAX_THREADS: usize = 256;
/// Size of each kernel stack.
///
/// The syscall dispatcher alone has a 47 KiB debug frame and the managed-TCB
/// constructor adds roughly 21 KiB.  Keep one fixed 128 KiB stack so that the
/// same nesting cannot underflow the stack in either build profile.
pub const STACK_SIZE: usize = 128 * 1024;

// Measured from the debug ELF for the R0.1E failure path: `dispatch` reserves
// 0xb798 bytes and `create_managed_user_thread` reserves 0x53c0.  Reserve an
// additional 8 KiB for the syscall/interrupt boundary and reject reductions
// that reintroduce that proven underflow.
const R01E_DISPATCH_FRAME_BYTES: usize = 0xb798;
const R01E_MANAGED_TCB_FRAME_BYTES: usize = 0x53c0;
const R01E_INTERRUPT_RESERVE_BYTES: usize = 8 * 1024;
const R01E_MIN_STACK_BYTES: usize =
    R01E_DISPATCH_FRAME_BYTES + R01E_MANAGED_TCB_FRAME_BYTES + R01E_INTERRUPT_RESERVE_BYTES;
const _: () = assert!(STACK_SIZE >= R01E_MIN_STACK_BYTES);

const FAULT_PATCH_RIP: u64 = 1 << 0;
const FAULT_PATCH_RSP: u64 = 1 << 1;
const FAULT_PATCH_RFLAGS: u64 = 1 << 2;
const FAULT_PATCH_RAX: u64 = 1 << 3;

#[derive(Clone, Copy)]
pub struct FaultPatchRequest {
    pub mask: u64,
    pub rip: u64,
    pub rsp: u64,
    pub rflags: u64,
    pub rax: u64,
}

/// Aligned stack page helper.
#[repr(align(16))]
struct StackPage {
    bytes: [u8; STACK_SIZE],
}

static mut KERNEL_STACKS: [StackPage; MAX_THREADS] = {
    const INIT: StackPage = StackPage {
        bytes: [0u8; STACK_SIZE],
    };
    [INIT; MAX_THREADS]
};

fn get_kernel_stack_top(idx: usize) -> u64 {
    // SAFETY: `KERNEL_STACKS` indexes the per-CPU static table; bounds on this path keep the index in range.
    unsafe {
        let stack_ptr = KERNEL_STACKS[idx].bytes.as_ptr();
        stack_ptr as u64 + STACK_SIZE as u64
    }
}

/// Retrieve the raw stack pointer base for a thread slot.
// SAFETY: contract -- `idx` names a live CPU stack slot.
pub unsafe fn get_kernel_stack_ptr(idx: usize) -> u64 {
    // SAFETY: `KERNEL_STACKS` indexes the per-CPU static table; bounds on this path keep the index in range.
    unsafe { KERNEL_STACKS[idx].bytes.as_ptr() as u64 }
}

/// Thread entry in the scheduler — holds ownership of the TCB and its stack.
pub struct ThreadEntry {
    pub tcb: Tcb,
    pub switch_ctx: crate::arch::Context,
    pub sched_ctx: SchedContext,
}

/// Identity of one completed switch-out. It is published only after the
/// incoming context has switched stacks and CR3; a stale record for a reused
/// slot is rejected by `(index, generation)`.
#[derive(Clone, Copy)]
pub struct SwitchCompletion {
    pub identity: TcbIdentity,
    pub epoch: u64,
}

#[derive(Clone, Copy)]
struct PendingSwitch {
    old_idx: Option<usize>,
    new_idx: usize,
    new_vspace: PhysAddr,
    new_kernel_stack: u64,
    force_tlb_flush: bool,
    old_completion: Option<SwitchCompletion>,
}

#[derive(Clone, Copy)]
struct ReadyQueue {
    head: Option<usize>,
    tail: Option<usize>,
}

impl ReadyQueue {
    const fn new() -> Self {
        Self {
            head: None,
            tail: None,
        }
    }
}

/// Core-local run queue state.
pub const MAX_TIMERS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimerEvent {
    pub deadline: u64,
    pub thread_idx: usize,
<<<<<<< HEAD
    /// Sequence tag assigned by `arm_ipc_timeout` from the owning core's
    /// `next_wait_seq`. `local_ticks` only advances on timer ticks, so
    /// calls armed in the same tick window share a `deadline` value —
    /// without the tag a `TimerEvent` left queued by a completed call is
    /// indistinguishable from the thread's currently armed wait and the
    /// drain would time out a healthy block.
    pub wait_seq: u64,
    /// The slot generation of the arming incarnation, stamped by
    /// `arm_ipc_timeout` from `entry.tcb.generation` (corr-w25-timer-genkey,
    /// F-ISWR-2). `thread_idx` is recyclable and `wait_seq` can repeat
    /// across incarnations, so the (deadline, wait_seq) pair alone cannot
    /// keep a queued event a dead owner left behind from passing for the
    /// live wait a recycled slot armed to the same pair; the drain and
    /// `timer_event_live` conjunct it against `entry.tcb.generation`.
=======
    /// TCB generation at arm time. A timer that survives a normal wake must
    /// never expire into a later occupant of the same slot.
>>>>>>> origin/solo-integration
    pub generation: u64,
}

impl core::cmp::Ord for TimerEvent {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        // Reverse ordering for Min-Heap semantics
        other.deadline.cmp(&self.deadline)
    }
}

impl core::cmp::PartialOrd for TimerEvent {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

pub struct CoreQueue {
    ready: [ReadyQueue; NUM_PRIORITIES],
    pub ready_count: usize,
    pub current: Option<usize>,
    pub idle_idx: Option<usize>,
    pub local_ticks: u64, // Used as current_time_micros
    pub timer_queue: BinaryHeap<TimerEvent, Max, MAX_TIMERS>,
    pub last_programmed_delay: u64,
    /// The thread index that currently owns the FPU state on this core.
    pub fpu_owner: Option<usize>,
    /// F-21-2-1 (21.4a): a running thread's migration decision stages its
    /// mailbox message here instead of publishing immediately. The
    /// outgoing register save is deferred to `switch_to` (AUD-055), so the
    /// message may only be handed to the destination after that save is
    /// durable — the post-save hook `clear_last_switched_out` performs the
    /// mailbox enqueue + IPI, which is the release edge. Rollback paths
    /// cancel the staged message under this same queue lock.
    pub staged_migration: Option<placement::MigrationMessage>,
    /// IPC waiters whose deadline fired but whose endpoint/notification
    /// queue purge could not run because CAP_SPACE was held at the time
    /// (a caller blocked mid-syscall may still hold it inside a
    /// match-scrutinee guard). The purge is retried on each timer tick.
    /// a-sch-corr (F-SCH-1-2a): each entry carries the waiter's tid AND
    /// the `blocked_on` binding captured at mark time — the deferred
    /// purge re-validates the binding before unlinking, so a purge that
    /// lands late can never cut a fresh wait on another object. The
    /// resumed thread's own consume (`take_ipc_timeout`) also unlinks
    /// its stale links, so a deferred entry is a fast-path, not the
    /// correctness floor.
    /// sch-r1-corr (F-SCH-REV-1-6): the entry also carries the
    /// `ipc_block_seq` wait instance captured at mark time — a
    /// same-object re-block inside the deferral window is a different
    /// instance the stale purge must refuse to cut.
    pub deferred_ipc_purge: [(usize, Option<BlockedOn>, u64); MAX_DEFERRED_IPC_PURGE],
    pub deferred_ipc_purge_len: usize,
    /// Monotonic sequence source for `TimerEvent::wait_seq` — bumped on
    /// every `arm_ipc_timeout` so each armed wait is uniquely named even
    /// when `local_ticks` is frozen and deadlines collide.
    pub next_wait_seq: u64,
}

/// Bound on deferred IPC-queue purges retained per core (see
/// `CoreQueue::deferred_ipc_purge`).
pub const MAX_DEFERRED_IPC_PURGE: usize = 16;

/// a-sch-corr (F-SCH-1-2): count of IPC-timeout purge entries dropped
/// because a collect backlog or the deferred backlog was full — the
/// audit's "make the bound visible" counter. A dropped entry is never a
/// lost waiter: the resumed thread's `take_ipc_timeout` consume unlinks
/// its own stale links on the same frame.
pub static DROPPED_IPC_PURGES: AtomicU64 = AtomicU64::new(0);

impl CoreQueue {
    pub const fn new(idle_idx: usize) -> Self {
        Self {
            ready: [ReadyQueue::new(); NUM_PRIORITIES],
            ready_count: 0,
            current: None,
            idle_idx: Some(idle_idx),
            local_ticks: 0,
            timer_queue: BinaryHeap::new(),
            last_programmed_delay: 0,
            fpu_owner: None,
            staged_migration: None,
            deferred_ipc_purge: [(0, None, 0); MAX_DEFERRED_IPC_PURGE],
            deferred_ipc_purge_len: 0,
            next_wait_seq: 1,
        }
    }
}

/// Decentralized core schedulers (cores 0 to 3).
pub static CORE_QUEUES: [Mutex<CoreQueue>; CORE_QUEUE_COUNT] = [
    Mutex::new(CoreQueue::new(0)),
    Mutex::new(CoreQueue::new(1)),
    Mutex::new(CoreQueue::new(2)),
    Mutex::new(CoreQueue::new(3)),
];

/// Lock-free mailboxes for SMP Work-Stealing (pushing tasks to another core).
pub static PUSH_MAILBOXES: [heapless::mpmc::Q8<placement::MigrationMessage>; CORE_QUEUE_COUNT] = [
    heapless::mpmc::Q8::new(),
    heapless::mpmc::Q8::new(),
    heapless::mpmc::Q8::new(),
    heapless::mpmc::Q8::new(),
];

/// Lock-free mailboxes for SMP Work-Stealing requests (thief ID asking for tasks).
pub static PULL_REQUESTS: [heapless::mpmc::Q8<usize>; CORE_QUEUE_COUNT] = [
    heapless::mpmc::Q8::new(),
    heapless::mpmc::Q8::new(),
    heapless::mpmc::Q8::new(),
    heapless::mpmc::Q8::new(),
];

/// Global thread registry with slot-level mutexes.
pub static THREADS: [Mutex<Option<ThreadEntry>>; MAX_THREADS] =
    [const { Mutex::new(None) }; MAX_THREADS];

/// Whether the scheduler has been started.
static SCHEDULER_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Context switch counter (for diagnostics).
static CONTEXT_SWITCHES: AtomicU64 = AtomicU64::new(0);
/// Lifetime observability (bounded, no logging in the critical path).
static SWITCH_OUT_COMPLETIONS: AtomicU64 = AtomicU64::new(0);
static DEFERRED_WAKES: AtomicU64 = AtomicU64::new(0);
static DELETE_BUSY: AtomicU64 = AtomicU64::new(0);
static STALE_TCB_EVENTS: AtomicU64 = AtomicU64::new(0);
static STALE_COMPLETIONS: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LifetimeStats {
    pub switches_completed: u64,
    pub deferred_wakes: u64,
    pub delete_busy: u64,
    pub stale_tcb_events: u64,
    pub stale_completions: u64,
}

pub fn lifetime_stats() -> LifetimeStats {
    LifetimeStats {
        switches_completed: SWITCH_OUT_COMPLETIONS.load(Ordering::Relaxed),
        deferred_wakes: DEFERRED_WAKES.load(Ordering::Relaxed),
        delete_busy: DELETE_BUSY.load(Ordering::Relaxed),
        stale_tcb_events: STALE_TCB_EVENTS.load(Ordering::Relaxed),
        stale_completions: STALE_COMPLETIONS.load(Ordering::Relaxed),
    }
}

#[cfg(feature = "r01e-tcb-pf-diagnostic")]
static R01E_TRACE_SEQUENCE: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01e-tcb-pf-diagnostic")]
static R01E_SWITCH_REPORTED: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01e-tcb-pf-diagnostic")]
static R01E_USER_ENTERED: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01e-tcb-pf-diagnostic")]
static R01E_USER_BOOT_MARKERS: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01e-tcb-pf-diagnostic")]
static R01E_SUBSEQUENT_BOOT_REPORTED: AtomicBool = AtomicBool::new(false);

/// Emits a snapshot only in the opt-in R0.1E diagnostic.  It takes the TCB
/// lock only to copy fields and never runs from an IPI handler.
#[cfg(feature = "r01e-tcb-pf-diagnostic")]
pub fn r01e_trace_tcb(event: &str, thread_idx: usize) {
    let sequence = R01E_TRACE_SEQUENCE.fetch_add(1, Ordering::Relaxed) + 1;
    let cpu = crate::mm::tlb::current_cpu_index();
    let cr3: u64;
    // SAFETY: `mov {}, cr3` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
    }
    let Some(thread) = THREADS.get(thread_idx) else {
        return;
    };
    let guard = thread.lock();
    let Some(entry) = guard.as_ref() else { return };
    let tcb = &entry.tcb;
    let tcb_id = tcb.tid;
    let state = tcb.state;
    let owner_cpu = tcb.active_on_cpu.unwrap_or(tcb.assigned_cpu);
    let vspace = tcb.vspace_root;
    let vspace_gen = tcb.vspace_generation;
    let rip = tcb.context.rip;
    let rsp = tcb.context.rsp;
    drop(guard);

    // F-MEM-REV-1-6: this read-only door walks the STORED root — gate it
    // on the same liveness consult every other stored-root door takes.
    // A dead incarnation's tables may be reclaimed and re-issued; the
    // walk skips instead of inspecting frames it no longer owns.
    let vspace_live = vspace == crate::mm::vmm::active_pml4()
        || crate::mm::vmm::vspace_is_registered_at(vspace, vspace_gen);

    let code_start = rip & !0xfff;
    let stack_start = rsp.saturating_sub(0x1000) & !0xfff;
    let code = (rip != 0 && vspace_live)
        .then(|| PageTableManager::new_for_process(vspace).inspect_page(VirtAddr::new(rip)));
    let stack = (rsp != 0 && vspace_live)
        .then(|| PageTableManager::new_for_process(vspace).inspect_page(VirtAddr::new(rsp - 1)));
    let code_leaf = code.and_then(|walk| walk.leaf).unwrap_or(0);
    let stack_leaf = stack.and_then(|walk| walk.leaf).unwrap_or(0);
    crate::serial_println!(
        "[R01E] {} sequence={} cpu={} tcb_id={} state={} owner_cpu={} cr3={:#x} rip={:#x} rsp={:#x} code_va_start={:#x} code_va_end={:#x} stack_va_start={:#x} stack_va_end={:#x} code_pml4e={:#x} code_pdpte={:#x} code_pde={:#x} code_pte={:#x} code_phys={:#x} stack_pml4e={:#x} stack_pdpte={:#x} stack_pde={:#x} stack_pte={:#x} stack_phys={:#x} page_flags=code:{:#x},stack:{:#x}",
        event,
        sequence,
        cpu,
        tcb_id,
        state,
        owner_cpu,
        cr3,
        rip,
        rsp,
        code_start,
        code_start.saturating_add(0x1000),
        stack_start,
        rsp,
        code.map(|walk| walk.pml4e).unwrap_or(0),
        code.and_then(|walk| walk.pdpte).unwrap_or(0),
        code.and_then(|walk| walk.pde).unwrap_or(0),
        code.and_then(|walk| walk.pte).unwrap_or(0),
        code.and_then(|walk| walk.physical)
            .map(|phys| phys.as_u64())
            .unwrap_or(0),
        stack.map(|walk| walk.pml4e).unwrap_or(0),
        stack.and_then(|walk| walk.pdpte).unwrap_or(0),
        stack.and_then(|walk| walk.pde).unwrap_or(0),
        stack.and_then(|walk| walk.pte).unwrap_or(0),
        stack
            .and_then(|walk| walk.physical)
            .map(|phys| phys.as_u64())
            .unwrap_or(0),
        code_leaf,
        stack_leaf,
    );
}

#[cfg(not(feature = "r01e-tcb-pf-diagnostic"))]
#[inline]
pub fn r01e_trace_tcb(_event: &str, _thread_idx: usize) {}

#[cfg(feature = "r01e-tcb-pf-diagnostic")]
fn r01e_first_user_entry(thread_idx: usize) -> bool {
    if thread_idx >= 64 {
        return false;
    }
    let bit = 1u64 << thread_idx;
    R01E_USER_ENTERED.fetch_or(bit, Ordering::AcqRel) & bit == 0
}

#[cfg(feature = "r01e-tcb-pf-diagnostic")]
fn r01e_first_switch_in(thread_idx: usize) -> bool {
    if thread_idx >= 64 {
        return false;
    }
    let bit = 1u64 << thread_idx;
    R01E_SWITCH_REPORTED.fetch_or(bit, Ordering::AcqRel) & bit == 0
}

#[cfg(not(feature = "r01e-tcb-pf-diagnostic"))]
#[inline]
fn r01e_first_switch_in(_thread_idx: usize) -> bool {
    false
}

/// A syscall from a newly scheduled TCB is the first non-invasive proof that
/// its IRETQ path reached Ring 3.  Keep this separate from `TCB_SWITCH_IN`,
/// which is emitted before the context switch itself.
#[cfg(feature = "r01e-tcb-pf-diagnostic")]
pub fn r01e_note_user_entry(thread_idx: usize) {
    if r01e_first_user_entry(thread_idx) {
        r01e_trace_tcb("TCB_USER_ENTER", thread_idx);
        crate::serial_println!("[R01E] TCB entered Ring 3");
    }
}

/// Records the two expected base-boot payload banners after `SYS_PRINT` has
/// copied and emitted their complete user buffers.  The terminal marker cannot
/// be satisfied by init's earlier bootstrap prints.
#[cfg(feature = "r01e-tcb-pf-diagnostic")]
pub fn r01e_note_user_print(llm_booted: bool, vision_booted: bool) {
    let marker = match (llm_booted, vision_booted) {
        (true, false) => 1u64,
        (false, true) => 2u64,
        _ => return,
    };
    if R01E_USER_BOOT_MARKERS.fetch_or(marker, Ordering::AcqRel) & marker != 0 {
        return;
    }
    crate::serial_println!("[R01E] TCB payload completed");
    if R01E_USER_BOOT_MARKERS.load(Ordering::Acquire) == 3
        && !R01E_SUBSEQUENT_BOOT_REPORTED.swap(true, Ordering::AcqRel)
    {
        crate::serial_println!("[R01E] subsequent userland boot passed");
        crate::serial_println!("[R01E] base boot stabilization passed");
    }
}

#[cfg(not(feature = "r01e-tcb-pf-diagnostic"))]
#[inline]
pub fn r01e_note_user_print(_llm_booted: bool, _vision_booted: bool) {}

/// Print a best-effort page-fault snapshot without blocking on scheduler or
/// TCB locks.  A fault can interrupt either lock's holder, so unavailable
/// fields are deliberately reported as sentinels instead of waiting.
#[cfg(feature = "r01e-tcb-pf-diagnostic")]
pub fn r01e_note_page_fault(frame: &crate::arch::x86_64::interrupts::InterruptFrame, cr2: u64) {
    let sequence = R01E_TRACE_SEQUENCE.fetch_add(1, Ordering::Relaxed) + 1;
    let cpu = crate::mm::tlb::current_cpu_index();
    let cr3: u64;
    // SAFETY: `mov {}, cr3` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
    }
    let current = CORE_QUEUES
        .get(cpu)
        .and_then(|queue| queue.try_lock().and_then(|queue| queue.current));
    let snapshot = current
        .and_then(|idx| {
            THREADS.get(idx).and_then(|thread| {
                thread.try_lock().and_then(|entry| {
                    entry.as_ref().map(|entry| {
                        let tcb = &entry.tcb;
                        (
                            tcb.tid,
                            tcb.state,
                            tcb.active_on_cpu.unwrap_or(tcb.assigned_cpu),
                        )
                    })
                })
            })
        })
        .unwrap_or((u64::MAX, ThreadState::Inactive, u8::MAX));
    crate::serial_println!(
        "[R01E] TCB_PAGE_FAULT sequence={} cpu={} tcb_id={} state={} owner_cpu={} cr3={:#x} rip={:#x} rsp={:#x} code_va_start={:#x} code_va_end={:#x} stack_va_start={:#x} stack_va_end={:#x} page_flags=deferred_on_fault cr2={:#x} error={:#x}",
        sequence,
        cpu,
        snapshot.0,
        snapshot.1,
        snapshot.2,
        cr3,
        frame.rip,
        frame.rsp,
        frame.rip & !0xfff,
        (frame.rip & !0xfff).saturating_add(0x1000),
        frame.rsp.saturating_sub(0x1000) & !0xfff,
        frame.rsp,
        cr2,
        frame.error_code,
    );
}

#[cfg(not(feature = "r01e-tcb-pf-diagnostic"))]
#[inline]
pub fn r01e_note_page_fault(_frame: &crate::arch::x86_64::interrupts::InterruptFrame, _cr2: u64) {}

#[cfg(not(feature = "r01e-tcb-pf-diagnostic"))]
#[inline]
pub fn r01e_note_user_entry(_thread_idx: usize) {}

#[cfg(not(feature = "r01e-tcb-pf-diagnostic"))]
#[inline]
fn r01e_first_user_entry(_thread_idx: usize) -> bool {
    false
}

/// Monotonic scheduler epoch used only to bound an in-flight mailbox handoff.
/// It is not wall-clock time and carries no ABI meaning.
static MIGRATION_EPOCH: AtomicU64 = AtomicU64::new(0);
const MIGRATION_TIMEOUT_TICKS: u64 = 128;

#[cfg(feature = "r01c2-smp-migration")]
const R01C2_WAITED: u64 = 1 << 0;
#[cfg(feature = "r01c2-smp-migration")]
const R01C2_WAKE_EXECUTED: u64 = 1 << 1;
#[cfg(feature = "r01c2-smp-migration")]
const R01C2_BSP_TO_AP3_REQUESTED: u64 = 1 << 2;
#[cfg(feature = "r01c2-smp-migration")]
const R01C2_BSP_TO_AP3_DELIVERED: u64 = 1 << 3;
#[cfg(feature = "r01c2-smp-migration")]
const R01C2_AP3_EXECUTED: u64 = 1 << 4;
#[cfg(feature = "r01c2-smp-migration")]
const R01C2_AP3_TO_BSP_REQUESTED: u64 = 1 << 5;
#[cfg(feature = "r01c2-smp-migration")]
const R01C2_AP3_TO_BSP_DELIVERED: u64 = 1 << 6;
#[cfg(feature = "r01c2-smp-migration")]
const R01C2_BSP_RETURN_EXECUTED: u64 = 1 << 7;
#[cfg(feature = "r01c2-smp-migration")]
const R01C2_TX_AP3_EXECUTED: u64 = 1 << 8;
#[cfg(feature = "r01c2-smp-migration")]
const R01C2_CONTENTION_RX_REQUESTED: u64 = 1 << 9;
#[cfg(feature = "r01c2-smp-migration")]
const R01C2_CONTENTION_TX_REQUESTED: u64 = 1 << 10;
#[cfg(feature = "r01c2-smp-migration")]
const R01C2_CONTENTION_RX_DELIVERED: u64 = 1 << 11;
#[cfg(feature = "r01c2-smp-migration")]
const R01C2_CONTENTION_TX_DELIVERED: u64 = 1 << 12;
#[cfg(feature = "r01c2-smp-migration")]
const R01C2_CONTENTION_RX_EXECUTED: u64 = 1 << 13;
#[cfg(feature = "r01c2-smp-migration")]
const R01C2_CONTENTION_TX_EXECUTED: u64 = 1 << 14;
#[cfg(feature = "r01c2-smp-migration")]
const R01C2_TIMEOUT_ROLLED_BACK: u64 = 1 << 15;
#[cfg(feature = "r01c2-smp-migration")]
static R01C2_TX_TCB: AtomicUsize = AtomicUsize::new(usize::MAX);
#[cfg(feature = "r01c2-smp-migration")]
static R01C2_RX_TCB: AtomicUsize = AtomicUsize::new(usize::MAX);
#[cfg(feature = "r01c2-smp-migration")]
static R01C2_WORKER_TCB: AtomicUsize = AtomicUsize::new(usize::MAX);
#[cfg(feature = "r01c2-smp-migration")]
static R01C2_OBSERVED: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01c2-smp-migration")]
static R01C2_WAKE_ACCEPTED: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01c2-smp-migration")]
static R01C2_WAKE_REJECTED: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "r01c2-smp-migration")]
static R01C2_WAKE_MARKERS_EMITTED: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "r01c2-smp-migration")]
static R01C2_MIGRATION_MARKERS_EMITTED: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "r01c2-smp-migration")]
static R01C2_CONTENTION_MARKER_EMITTED: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "r01c2-smp-migration")]
static R01C2_TIMEOUT_MARKER_EMITTED: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "r01c2-smp-migration")]
static R01C2_ALL_MARKER_EMITTED: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "r01c2-smp-migration")]
static R01C2_TIMEOUT_HELD_MESSAGE: AtomicU64 = AtomicU64::new(0);

#[cfg(feature = "r01c2-smp-migration")]
fn r01c2_is_rx(thread_idx: usize) -> bool {
    thread_idx == R01C2_RX_TCB.load(Ordering::Acquire)
}

#[cfg(feature = "r01c2-smp-migration")]
fn r01c2_is_tracked(thread_idx: usize) -> bool {
    thread_idx == R01C2_TX_TCB.load(Ordering::Acquire)
        || r01c2_is_rx(thread_idx)
        || thread_idx == R01C2_WORKER_TCB.load(Ordering::Acquire)
}

#[cfg(feature = "r01c2-smp-migration")]
fn r01c2_trace(event: &str, message: placement::MigrationMessage, cpu: usize, state: &str) {
    crate::serial_println!(
        "[R01C2] {} seq={} cpu={} tcb_id={} source={} destination={} state={} message_id={:#x}",
        event,
        message.sequence,
        cpu,
        message.tcb_id,
        message.source_cpu,
        message.destination_cpu,
        state,
        message.message_id
    );
}

#[cfg(feature = "r01c2-smp-migration")]
fn r01c2_maybe_emit_markers() {
    let observed = R01C2_OBSERVED.load(Ordering::Acquire);
    if observed & (R01C2_WAITED | R01C2_WAKE_EXECUTED) == (R01C2_WAITED | R01C2_WAKE_EXECUTED)
        && R01C2_WAKE_ACCEPTED.load(Ordering::Acquire) == 1
        && R01C2_WAKE_REJECTED.load(Ordering::Acquire) == 1
        && R01C2_WAKE_MARKERS_EMITTED
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    {
        crate::serial_println!("[R01C2] legitimate wakeup passed");
        crate::serial_println!("[R01C2] duplicate wakeup contained");
    }

    let migrations = R01C2_BSP_TO_AP3_REQUESTED
        | R01C2_BSP_TO_AP3_DELIVERED
        | R01C2_AP3_EXECUTED
        | R01C2_AP3_TO_BSP_REQUESTED
        | R01C2_AP3_TO_BSP_DELIVERED
        | R01C2_BSP_RETURN_EXECUTED;
    if observed & migrations == migrations
        && R01C2_MIGRATION_MARKERS_EMITTED
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    {
        crate::serial_println!("[R01C2] BSP to AP3 migration passed");
        crate::serial_println!("[R01C2] AP3 to BSP migration passed");
    }

    let contention = R01C2_TX_AP3_EXECUTED
        | R01C2_CONTENTION_RX_REQUESTED
        | R01C2_CONTENTION_TX_REQUESTED
        | R01C2_CONTENTION_RX_DELIVERED
        | R01C2_CONTENTION_TX_DELIVERED
        | R01C2_CONTENTION_RX_EXECUTED
        | R01C2_CONTENTION_TX_EXECUTED;
    if observed & contention == contention
        && R01C2_CONTENTION_MARKER_EMITTED
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    {
        crate::serial_println!("[R01C2] bidirectional contention passed");
    }

    if observed & R01C2_TIMEOUT_ROLLED_BACK != 0
        && R01C2_TIMEOUT_MARKER_EMITTED
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    {
        crate::serial_println!("[R01C2] timeout rollback passed");
    }

    if observed & (migrations | contention | R01C2_TIMEOUT_ROLLED_BACK)
        == (migrations | contention | R01C2_TIMEOUT_ROLLED_BACK)
        && R01C2_WAKE_MARKERS_EMITTED.load(Ordering::Acquire)
        && R01C2_ALL_MARKER_EMITTED
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    {
        crate::serial_println!("[R01C2] all SMP ownership tests passed");
    }
}

/// Observation hooks for the opt-in Ring 3 test. They do not alter TCB,
/// mailbox, affinity, or scheduler state.
#[cfg(feature = "r01c2-smp-migration")]
pub fn r01c2_note_notification_wait(thread_idx: usize) {
    if r01c2_is_rx(thread_idx) {
        R01C2_OBSERVED.fetch_or(R01C2_WAITED, Ordering::AcqRel);
        crate::serial_println!(
            "[R01C2] WAKE_REQUEST cpu={} tcb_id={}",
            crate::mm::tlb::current_cpu_index(),
            thread_idx
        );
    }
}

#[cfg(feature = "r01c2-smp-migration")]
pub fn r01c2_note_notification_signal(waiter: Option<(usize, u64)>) {
    // w25-ipc-signal-gen (F-IPC-1): the note carries the delivery's
    // (idx, generation) -- an accept only counts while the slot
    // still holds that incarnation, matching what the gen-checked
    // write+wake will do.
    let accepted = waiter.is_some_and(|(idx, generation)| {
        idx == R01C2_RX_TCB.load(Ordering::Acquire)
            && THREADS
                .get(idx)
                .and_then(|slot| slot.lock().as_ref().map(|entry| entry.tcb.generation))
                == Some(generation)
    });
    if accepted {
        R01C2_WAKE_ACCEPTED.fetch_add(1, Ordering::AcqRel);
        crate::serial_println!(
            "[R01C2] WAKE_ACCEPT cpu={} tcb_id={}",
            crate::mm::tlb::current_cpu_index(),
            R01C2_RX_TCB.load(Ordering::Acquire)
        );
    } else if R01C2_OBSERVED.load(Ordering::Acquire) & R01C2_WAITED != 0
        && R01C2_WAKE_ACCEPTED.load(Ordering::Acquire) == 1
    {
        R01C2_WAKE_REJECTED.fetch_add(1, Ordering::AcqRel);
        crate::serial_println!(
            "[R01C2] WAKE_REJECT_DUPLICATE cpu={} tcb_id={}",
            crate::mm::tlb::current_cpu_index(),
            R01C2_RX_TCB.load(Ordering::Acquire)
        );
    }
    r01c2_maybe_emit_markers();
}

/// A value used only by the R0.1C.1 bounded-MPMC diagnostic.
///
/// It is intentionally not a scheduler TCB token: the test validates the
/// public queue API without manufacturing a second ownership claim for a live
/// thread.
#[cfg(feature = "r01c1-runtime-mpmc")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct R01c1MailboxMessage {
    producer_id: u16,
    sequence_number: u32,
    payload_checksum: u64,
}

#[cfg(feature = "r01c1-runtime-mpmc")]
impl R01c1MailboxMessage {
    const fn new(producer_id: u16, sequence_number: u32) -> Self {
        let payload_checksum = ((producer_id as u64) << 32) ^ sequence_number as u64 ^ 0xC1C1_5AFE;
        Self {
            producer_id,
            sequence_number,
            payload_checksum,
        }
    }

    const fn checksum_is_valid(self) -> bool {
        self.payload_checksum
            == (((self.producer_id as u64) << 32) ^ self.sequence_number as u64 ^ 0xC1C1_5AFE)
    }
}

#[cfg(feature = "r01c1-runtime-mpmc")]
const R01C1_REMOTE_IDLE: u8 = 0;
#[cfg(feature = "r01c1-runtime-mpmc")]
const R01C1_REMOTE_REQUESTED: u8 = 1;
#[cfg(feature = "r01c1-runtime-mpmc")]
const R01C1_REMOTE_PRODUCING: u8 = 2;
#[cfg(feature = "r01c1-runtime-mpmc")]
const R01C1_REMOTE_PRODUCED: u8 = 3;
#[cfg(feature = "r01c1-runtime-mpmc")]
const R01C1_REMOTE_WAITING_FOR_WAKEUP: u8 = 4;
#[cfg(feature = "r01c1-runtime-mpmc")]
const R01C1_REMOTE_COMPLETE: u8 = 5;
#[cfg(feature = "r01c1-runtime-mpmc")]
const R01C1_REMOTE_PRODUCER_CPU: usize = 3;

/// Feature-gated only: a separate mailbox so no scheduler TCB ownership is
/// changed by the diagnostic. It is accessed exclusively through `Q8`'s public
/// API by AP3 (producer) and BSP (consumer).
#[cfg(feature = "r01c1-runtime-mpmc")]
static R01C1_REMOTE_MAILBOX: heapless::mpmc::Q8<R01c1MailboxMessage> = heapless::mpmc::Q8::new();
#[cfg(feature = "r01c1-runtime-mpmc")]
static R01C1_REMOTE_PHASE: AtomicU8 = AtomicU8::new(R01C1_REMOTE_IDLE);
#[cfg(feature = "r01c1-runtime-mpmc")]
static R01C1_REMOTE_WAKEUP_OBSERVED: AtomicBool = AtomicBool::new(false);

/// Execute the non-destructive local portion of the R0.1C.1 runtime smoke.
///
/// The feature is off in ordinary boots. It uses a stack-local `Q8` and only
/// public `enqueue`/`dequeue` calls on the BSP before interrupts and AP startup.
/// The remote AP-to-BSP portion runs separately after AP startup.
#[cfg(feature = "r01c1-runtime-mpmc")]
pub fn run_r01c1_local_mailbox_smoke() {
    use heapless::mpmc::Q8;

    const CAPACITY: usize = 8;
    let queue = Q8::<R01c1MailboxMessage>::new();
    crate::serial_println!("[R01C1] queue initialized");

    let first = R01c1MailboxMessage::new(0, 0);
    assert_eq!(queue.dequeue(), None, "R01C1 queue must start empty");
    assert_eq!(
        queue.enqueue(first),
        Ok(()),
        "R01C1 single producer enqueue"
    );
    assert_eq!(
        queue.dequeue(),
        Some(first),
        "R01C1 single consumer dequeue"
    );
    assert_eq!(queue.dequeue(), None, "R01C1 queue must return to empty");
    crate::serial_println!("[R01C1] single producer passed");

    for sequence in 0..CAPACITY as u32 {
        assert_eq!(queue.enqueue(R01c1MailboxMessage::new(0, sequence)), Ok(()));
    }
    let rejected = R01c1MailboxMessage::new(0, CAPACITY as u32);
    assert_eq!(
        queue.enqueue(rejected),
        Err(rejected),
        "R01C1 exact capacity"
    );
    for sequence in 0..CAPACITY as u32 {
        assert_eq!(queue.dequeue(), Some(R01c1MailboxMessage::new(0, sequence)));
    }
    assert_eq!(queue.dequeue(), None);
    crate::serial_println!("[R01C1] capacity passed");

    // More than 256 operations exercise the queue's U8 sequence-position wrap.
    for sequence in 0..320u32 {
        let message = R01c1MailboxMessage::new(0, sequence);
        assert_eq!(queue.enqueue(message), Ok(()));
        let received = queue.dequeue().expect("R01C1 wraparound receive");
        assert_eq!(received, message);
        assert!(received.checksum_is_valid());
    }
    crate::serial_println!("[R01C1] wraparound passed");

    // Producer and consumer identities are deterministic here; actual 2P/2C
    // parallel interleavings are covered by the host regression before boot.
    for sequence in 0..4u32 {
        assert_eq!(queue.enqueue(R01c1MailboxMessage::new(0, sequence)), Ok(()));
        assert_eq!(queue.enqueue(R01c1MailboxMessage::new(1, sequence)), Ok(()));
    }
    crate::serial_println!("[R01C1] multi producer passed");
    let mut seen = [[false; 4]; 2];
    for _consumer_id in 0..2 {
        for _ in 0..4 {
            let received = queue
                .dequeue()
                .expect("R01C1 deterministic consumer receive");
            assert!(received.checksum_is_valid());
            let producer = received.producer_id as usize;
            let sequence = received.sequence_number as usize;
            assert!(
                producer < 2 && sequence < 4,
                "R01C1 message identity bounds"
            );
            assert!(!seen[producer][sequence], "R01C1 duplicate message");
            seen[producer][sequence] = true;
        }
    }
    assert!(seen.into_iter().flatten().all(|was_seen| was_seen));
    assert_eq!(queue.dequeue(), None);
    crate::serial_println!("[R01C1] multi consumer passed");
}

/// Let AP3 produce exactly one diagnostic message using the public queue API.
/// Called from its existing idle loop; it neither sends an IPI nor touches a
/// TCB, run queue, address space, or scheduler mailbox.
#[cfg(feature = "r01c1-runtime-mpmc")]
fn r01c1_ap_idle_producer(cpu_id: usize) {
    if cpu_id != R01C1_REMOTE_PRODUCER_CPU {
        return;
    }
    if R01C1_REMOTE_PHASE
        .compare_exchange(
            R01C1_REMOTE_REQUESTED,
            R01C1_REMOTE_PRODUCING,
            Ordering::AcqRel,
            Ordering::Acquire,
        )
        .is_ok()
    {
        let message = R01c1MailboxMessage::new(cpu_id as u16, 0);
        assert_eq!(R01C1_REMOTE_MAILBOX.enqueue(message), Ok(()));
        R01C1_REMOTE_PHASE.store(R01C1_REMOTE_PRODUCED, Ordering::Release);
        crate::serial_println!(
            "[R01C1] remote producer cpu={} sequence={}",
            cpu_id,
            message.sequence_number
        );
    }
}

#[cfg(feature = "r01c1-runtime-mpmc")]
fn r01c1_note_pull_wakeup(my_cpu: usize, thief_cpu: usize) {
    if my_cpu == 0
        && thief_cpu == R01C1_REMOTE_PRODUCER_CPU
        && matches!(
            R01C1_REMOTE_PHASE.load(Ordering::Acquire),
            R01C1_REMOTE_PRODUCED | R01C1_REMOTE_WAITING_FOR_WAKEUP
        )
    {
        R01C1_REMOTE_WAKEUP_OBSERVED.store(true, Ordering::Release);
        crate::serial_println!("[R01C1] real wakeup cpu={} producer={}", my_cpu, thief_cpu);
    }
}

/// Arm the AP3-to-BSP test before AP startup so AP3 can produce from its first
/// idle-loop iteration. This performs no interrupt or scheduler operation.
#[cfg(feature = "r01c1-runtime-mpmc")]
pub fn prepare_r01c1_remote_mailbox_smoke() {
    assert_eq!(
        R01C1_REMOTE_MAILBOX.dequeue(),
        None,
        "R01C1 remote mailbox starts empty"
    );
    R01C1_REMOTE_WAKEUP_OBSERVED.store(false, Ordering::Release);
    R01C1_REMOTE_PHASE.store(R01C1_REMOTE_REQUESTED, Ordering::Release);
}

/// Complete R0.1C.1 with one actual AP producer, one BSP consumer, and the
/// existing AP3-to-BSP PULL_TASK IPI. No new unsafe operation is introduced:
/// AP3 emits the existing idle-loop IPI after producing the unique message.
#[cfg(feature = "r01c1-runtime-mpmc")]
pub fn run_r01c1_remote_mailbox_smoke() {
    const SPIN_LIMIT: usize = 20_000_000;

    assert_eq!(
        CORE_QUEUE_COUNT, 4,
        "R01C1 requires the four-core QEMU layout"
    );
    assert_eq!(
        R01C1_REMOTE_PHASE.load(Ordering::Acquire),
        R01C1_REMOTE_PRODUCED,
        "R01C1 AP3 did not produce exactly once during AP startup"
    );

    let expected = R01c1MailboxMessage::new(R01C1_REMOTE_PRODUCER_CPU as u16, 0);
    let received = R01C1_REMOTE_MAILBOX
        .dequeue()
        .expect("R01C1 BSP consumes the AP3 message");
    assert_eq!(received, expected);
    assert!(received.checksum_is_valid());
    assert_eq!(R01C1_REMOTE_MAILBOX.dequeue(), None);
    crate::serial_println!(
        "[R01C1] remote consumer cpu=0 producer={} sequence={}",
        received.producer_id,
        received.sequence_number
    );

    R01C1_REMOTE_PHASE.store(R01C1_REMOTE_WAITING_FOR_WAKEUP, Ordering::Release);
    for _ in 0..SPIN_LIMIT {
        if R01C1_REMOTE_WAKEUP_OBSERVED.load(Ordering::Acquire) {
            break;
        }
        core::hint::spin_loop();
    }
    assert!(
        R01C1_REMOTE_WAKEUP_OBSERVED.load(Ordering::Acquire),
        "R01C1 expected the existing AP3-to-BSP PULL_TASK IPI"
    );
    R01C1_REMOTE_PHASE.store(R01C1_REMOTE_COMPLETE, Ordering::Release);
    crate::serial_println!("[R01C1] runtime saturation passed");
}

/// Atomically claim a free thread slot.
///
/// Protocol:
/// 1. Scan for an empty slot (4..MAX_THREADS).
/// 2. Lock the empty slot.
/// 3. Install a placeholder `ThreadEntry` with state `Inactive` and a
///    placeholder `Tcb` named "reserved" and `tid == Tcb::PLACEHOLDER_TID`.
/// 4. Return the reserved index.
/// 5. The creator (`create_user_thread` or `create_managed_user_thread`) later
///    overwrites the placeholder with the real `ThreadEntry`.
///
/// Reservation audit (T1):
/// - If `alloc_slot` returns `Some(idx)`, the slot is reserved and the caller
///   MUST either overwrite it or explicitly release it.
/// - The current callers (`create_user_thread`, `create_managed_user_thread`)
///   have no failure paths between `alloc_slot` and the final overwrite. If any
///   future path is added that can return between those points, it must release
///   the reservation by writing `*THREADS[idx].lock() = None`.
pub fn alloc_slot() -> Option<usize> {
    // Scan threads starting from slot 4 (slots 0-3 are reserved for core idle threads).
    for i in 4..MAX_THREADS {
        let mut slot = THREADS[i].lock();
        if slot.is_none() {
            let mut tcb = Tcb::reserved_placeholder();
            tcb.state = ThreadState::Inactive;
            *slot = Some(ThreadEntry {
                tcb,
                switch_ctx: crate::arch::Context::zero(),
                sched_ctx: SchedContext::default(),
            });
            return Some(i);
        }
    }
    None
}

/// T1 deferred proof: concurrent multi-AP slot-reservation storm. The
/// module is armed by the feature itself; every CPU claims its slots once
/// (the BSP from the self-test, APs from their idle loops), and the LAST
/// claimant verifies distinctness and releases. Ordering of AP bringup is
/// irrelevant: no CPU blocks waiting for another.
#[cfg(feature = "r01s-alloc-storm")]
pub(crate) mod alloc_storm {
    use super::{alloc_slot, MAX_THREADS, THREADS};
    use core::sync::atomic::{AtomicUsize, Ordering};

    pub const STORM_CPUS: usize = 4;
    pub const STORM_CLAIMS_PER_CPU: usize = 8;
    pub const EXPECTED: usize = STORM_CPUS * STORM_CLAIMS_PER_CPU;
    const UNCLAIMED: usize = usize::MAX;
    const EXHAUSTED: usize = usize::MAX - 1;

    static PHASE: AtomicUsize = AtomicUsize::new(1);
    static TOTAL: AtomicUsize = AtomicUsize::new(0);
    static CLAIMS: [[AtomicUsize; STORM_CLAIMS_PER_CPU]; STORM_CPUS] =
        [const { [const { AtomicUsize::new(UNCLAIMED) }; STORM_CLAIMS_PER_CPU] }; STORM_CPUS];

    pub fn total() -> usize {
        TOTAL.load(Ordering::Acquire)
    }

    /// Claim this CPU's slots; per-slot sentinels make repeated idle-loop
    /// calls claim exactly once per CPU. The last claimant verifies.
    pub fn participate(cpu: usize) {
        if PHASE.load(Ordering::Acquire) != 1 || cpu >= STORM_CPUS {
            return;
        }
        for i in 0..STORM_CLAIMS_PER_CPU {
            if CLAIMS[cpu][i].load(Ordering::Acquire) != UNCLAIMED {
                continue;
            }
            match alloc_slot() {
                Some(slot) => {
                    CLAIMS[cpu][i].store(slot, Ordering::Release);
                    if TOTAL.fetch_add(1, Ordering::AcqRel) + 1 == EXPECTED {
                        verify_and_release();
                        return;
                    }
                }
                None => {
                    CLAIMS[cpu][i].store(EXHAUSTED, Ordering::Release);
                    report_stalled();
                    return;
                }
            }
        }
    }

    fn report_stalled() {
        if PHASE.swap(2, Ordering::AcqRel) != 1 {
            return;
        }
        crate::serial_println!(
            "[R01S] alloc storm: FAIL (slots exhausted at claims={})",
            TOTAL.load(Ordering::Acquire)
        );
    }

    /// Verify all recorded claims are distinct and in bounds, then release
    /// the slots. Returns false on any violation.
    pub fn verify_and_release() -> bool {
        if PHASE.swap(2, Ordering::AcqRel) != 1 {
            return true;
        }
        let mut idxs = [0usize; EXPECTED];
        let mut n = 0usize;
        for cpu in 0..STORM_CPUS {
            for i in 0..STORM_CLAIMS_PER_CPU {
                let v = CLAIMS[cpu][i].load(Ordering::Acquire);
                if v != UNCLAIMED && v != EXHAUSTED {
                    idxs[n] = v;
                    n += 1;
                }
            }
        }
        let mut ok = n == EXPECTED;
        for i in 0..n {
            if idxs[i] < 4 || idxs[i] >= MAX_THREADS {
                ok = false;
            }
            for j in (i + 1)..n {
                if idxs[i] == idxs[j] {
                    ok = false;
                }
            }
        }
        for i in 0..n {
            *THREADS[idxs[i]].lock() = None;
        }
        if ok {
            crate::serial_println!(
                "[R01S] alloc storm: PASS cpus={} claims={} all distinct",
                STORM_CPUS,
                EXPECTED
            );
        } else {
            crate::serial_println!(
                "[R01S] alloc storm: FAIL (verified={} of {}, bounds/distinct={})",
                n,
                EXPECTED,
                ok
            );
        }
        ok
    }
}

pub(crate) fn push_ready_back_inner(q: &mut CoreQueue, pri: usize, idx: usize) {
    remove_from_ready_queues_inner(q, idx);

    // C2-D4 (feature `pi-inheritance`): placement consults the effective
    // priority; the base-priority argument is also the fallback for a
    // contended TCB -- the consult is a `try_lock`, never blocking,
    // because this push is reachable inside hardirq (the timer IRQ's
    // `drain_expired_timer_events` wake requeue).
    #[cfg(feature = "pi-inheritance")]
    let pri = pi_placement_priority(idx, pri);

    let queue = &mut q.ready[pri];
    if let Some(tail_idx) = queue.tail {
        let mut tail_thread = THREADS[tail_idx].lock();
        if let Some(ref mut entry) = *tail_thread {
            entry.tcb.next_ready = Some(idx);
        }
        let mut thread = THREADS[idx].lock();
        if let Some(ref mut entry) = *thread {
            entry.tcb.prev_ready = Some(tail_idx);
            entry.tcb.next_ready = None;
            // a-sch-corr (F-SCH-1-1): record the insert level
            // unconditionally — removal consults it in every build.
            entry.tcb.ready_pri = pri as u8;
        }
        queue.tail = Some(idx);
    } else {
        let mut thread = THREADS[idx].lock();
        if let Some(ref mut entry) = *thread {
            entry.tcb.prev_ready = None;
            entry.tcb.next_ready = None;
            entry.tcb.ready_pri = pri as u8;
        }
        queue.head = Some(idx);
        queue.tail = Some(idx);
    }
    q.ready_count += 1;
}

/// Queue a runnable thread for remote consumption without silently losing it.
///
/// Callers retain or restore the sole source placement when the bounded mailbox
/// is full. The IPI is sent only after the target owns a mailbox entry.
fn enqueue_remote_ready(message: placement::MigrationMessage) -> bool {
    let source_cpu = message.source_cpu;
    let target_cpu = message.destination_cpu;
    if !placement::valid_cpu(source_cpu) || !placement::valid_cpu(target_cpu) {
        return false;
    }
    // A CPU whose bit is clear in ONLINE_TLB_CPUS has no reachable APIC in
    // the frozen topology — enqueueing would panic on the IPI edge. Refuse
    // so callers roll back on the source instead.
    if !veridian_shared::sched_gate::cpu_online(
        crate::mm::tlb::online_cpus_mask(),
        target_cpu,
    ) {
        return false;
    }
    let admitted = PUSH_MAILBOXES[target_cpu].enqueue(message).is_ok();
    #[cfg(feature = "r01c2-smp-migration")]
    if admitted && r01c2_is_tracked(message.tcb_id) {
        r01c2_trace("MAILBOX_ENQUEUE", message, source_cpu, "InTransit");
    }
    match placement::remote_dispatch(source_cpu, target_cpu, admitted) {
        Ok(placement::RemoteDispatch::EnqueueTarget) => {
            // SAFETY: callee contract -- IPI via the mapped LAPIC window.
            unsafe {
                crate::arch::x86_64::smp::send_preemption_ipi(
                    crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(
                        target_cpu as u8,
                    )
                    .expect("remote scheduler target must be a logical CPU"),
                );
            }
            true
        }
        Ok(placement::RemoteDispatch::RetainSource) => false,
        Err(_) => false,
    }
}

/// Reserve exactly one identity for a Ready TCB before it leaves its source
/// queue. Ownership remains at `source_cpu` until `drain_push_mailbox` accepts
/// the matching message on the destination.
///
/// `expected_generation` — a-tcb-r1-corr (F-TCB-REV-1-2) incarnation
/// discipline: when the caller's probe bound `(idx, gen)`, the mutation
/// hold below re-checks it before the stamp, so an erase+recreate in the
/// ensure_fpu_saved/second-acquisition window can never carry the probed
/// thread's migration onto the slot's next occupant. Callers that did not
/// probe (internal steal, staged self-migration) pass the generation they
/// themselves observed, or `None` where no probe exists.
fn begin_remote_migration(
    thread_idx: usize,
    source_cpu: usize,
    target_cpu: usize,
    expected_generation: Option<u64>,
) -> Result<placement::MigrationMessage, &'static str> {
    if !placement::valid_cpu(source_cpu) || !placement::valid_cpu(target_cpu) {
        return Err("invalid migration CPU");
    }
    if !veridian_shared::sched_gate::cpu_online(
        crate::mm::tlb::online_cpus_mask(),
        target_cpu,
    ) {
        return Err("migration target CPU is not online");
    }
    if source_cpu == target_cpu {
        return Err("migration target equals source");
    }
    // R0.10: idle threads are per-CPU, not migratable. Every remote
    // admission funnels through here (steal, affinity, direct, staged
    // self-migration), so one guard covers all paths. A stolen idle whose
    // assigned_cpu moved off its home CPU could be re-picked by the home
    // CPU's unconditional idle fallback — do_switch_inner exempts idx<4
    // from the migrated check — letting two CPUs restore one saved
    // switch_ctx onto a single kernel stack (double execution).
    if thread_idx < CORE_QUEUE_COUNT {
        return Err("idle threads are per-CPU and cannot migrate");
    }
    // fix-w25-sched-smp (F-SCHED-4): reachable inside the pull-IPI
    // hardirq arm (and inside held source queues) -- a contended slot
    // reports Err and the caller's restore arm keeps the candidate
    // queued instead of spinning on it.
    let mut thread = THREADS[thread_idx]
        .try_lock()
        .ok_or("migration candidate TCB is busy")?;
    let entry = thread.as_mut().ok_or("thread not found")?;
<<<<<<< HEAD
    // a-tcb-r1-corr (F-TCB-REV-1-2): the mutation hold re-checks the
    // incarnation the caller's probe bound — the probe hold cannot cover
    // the ensure_fpu_saved/second-acquisition window, and the
    // stamp/message must name the probed occupant, not the slot's next
    // thread.
    if let Some(expected_gen) = expected_generation {
        if entry.tcb.generation != expected_gen {
            return Err("thread incarnation changed since the capability probe");
        }
    }
    if entry.tcb.assigned_cpu as usize != source_cpu
=======
    if entry.tcb.dying
        || entry.tcb.assigned_cpu as usize != source_cpu
>>>>>>> origin/solo-integration
        || entry.tcb.state != ThreadState::Ready
        || entry.tcb.active_on_cpu.is_some()
        || entry.tcb.dying
    {
        return Err("thread is not a source-ready migration candidate");
    }
    if entry.tcb.is_migrating {
        return Err("thread is already migrating");
    }
    entry.tcb.migration_generation = entry.tcb.migration_generation.wrapping_add(1);
    let local_sequence = entry.tcb.migration_generation;
<<<<<<< HEAD
    let mut message =
        placement::MigrationMessage::for_tcb(thread_idx, source_cpu, target_cpu, local_sequence);
    // a-tcb-corr (F-TCB-1-1): stamp the producing incarnation — the
    // destination drain consults it against the live occupant, so a
    // stranded message can never deliver the slot's next thread.
    message.generation = entry.tcb.generation;
=======
    let message = placement::MigrationMessage::for_tcb(
        thread_idx,
        entry.tcb.generation,
        source_cpu,
        target_cpu,
        local_sequence,
    );
>>>>>>> origin/solo-integration
    entry.tcb.is_migrating = true;
    entry.tcb.migration_sequence = message.sequence;
    entry.tcb.migration_deadline = MIGRATION_EPOCH
        .load(Ordering::Acquire)
        .wrapping_add(MIGRATION_TIMEOUT_TICKS);
    entry.tcb.migration_destination = Some(target_cpu as u8);
    #[cfg(feature = "r01c2-smp-migration")]
    if r01c2_is_tracked(thread_idx) {
        r01c2_trace("MIGRATE_REQUEST", message, source_cpu, "Ready");
        r01c2_trace("SOURCE_VALIDATE", message, source_cpu, "Ready");
        if r01c2_is_rx(thread_idx) && source_cpu == 0 && target_cpu == 3 {
            let observed = R01C2_OBSERVED.load(Ordering::Acquire);
            R01C2_OBSERVED.fetch_or(
                if observed & R01C2_BSP_RETURN_EXECUTED != 0 {
                    R01C2_CONTENTION_RX_REQUESTED
                } else {
                    R01C2_BSP_TO_AP3_REQUESTED
                },
                Ordering::AcqRel,
            );
        } else if source_cpu == 3 && target_cpu == 0 {
            if r01c2_is_rx(thread_idx) {
                R01C2_OBSERVED.fetch_or(R01C2_AP3_TO_BSP_REQUESTED, Ordering::AcqRel);
            } else if thread_idx == R01C2_WORKER_TCB.load(Ordering::Acquire)
                && R01C2_OBSERVED.load(Ordering::Acquire) & R01C2_TX_AP3_EXECUTED != 0
            {
                R01C2_OBSERVED.fetch_or(R01C2_CONTENTION_TX_REQUESTED, Ordering::AcqRel);
            }
        }
    }
    Ok(message)
}

fn rollback_remote_migration(thread_idx: usize, source_cpu: usize) {
    // fix-w25-sched-smp (F-SCHED-4): reachable from hardirq arms -- a
    // contended slot skips the clear; the armed migration deadline
    // still fires the reaper, which restores the source placement.
    let Some(mut thread) = THREADS[thread_idx].try_lock() else {
        return;
    };
    if let Some(entry) = thread.as_mut() {
        if entry.tcb.assigned_cpu as usize == source_cpu && entry.tcb.is_migrating {
            entry.tcb.is_migrating = false;
            entry.tcb.migration_sequence = 0;
            entry.tcb.migration_deadline = 0;
            entry.tcb.migration_destination = None;
        }
    }
}

/// Recover one admitted migration when its receiver does not acknowledge the
/// matching message.  The mailbox item is deliberately left in place: its
/// sequence no longer matches, so a later destination drain rejects it as
/// stale.  The source queue therefore remains the sole runnable placement.
fn rollback_timed_out_migration(
    thread_idx: usize,
    source_cpu: usize,
    sequence: u64,
    priority: usize,
    generation: u64,
) -> Result<(), &'static str> {
    if thread_idx >= MAX_THREADS || !placement::valid_cpu(source_cpu) {
        return Err("invalid timed-out migration");
    }
    // fix-w25-sched-smp (F-SCHED-4): the sweep runs inside the timer
    // IRQ tail -- contended locks return Err and the armed deadline
    // stays live for the next sweep instead of parking the handler.
    let Some(mut source_queue) = CORE_QUEUES[source_cpu].try_lock() else {
        return Err("timed-out migration source queue is busy");
    };
    let mut thread = THREADS[thread_idx]
        .try_lock()
        .ok_or("timed-out migration TCB is busy")?;
    let entry = thread.as_mut().ok_or("thread not found")?;
    if entry.tcb.generation != generation
        || entry.tcb.assigned_cpu as usize != source_cpu
        || entry.tcb.state != ThreadState::Ready
        || !entry.tcb.is_migrating
        || entry.tcb.migration_sequence != sequence
    {
        return Err("migration no longer eligible for timeout rollback");
    }
    entry.tcb.is_migrating = false;
    entry.tcb.migration_sequence = 0;
    entry.tcb.migration_deadline = 0;
    let destination_cpu = entry.tcb.migration_destination.take();
    let identity = identity_of(entry, thread_idx);
    let _ = destination_cpu;
    // a-tcb-corr (F-TCB-1-3): the bookkeeping still clears, but a marked
    // thread's source placement is never re-admitted — re-admission
    // would queue a zombie.
    let still_dying = entry.tcb.dying;
    drop(thread);
<<<<<<< HEAD
    // F-21-2-1 (21.4a): if the message is still staged on the source — the
    // decision reverted before the save-completion publication edge —
    // cancel it so it can never be delivered after rollback. An
    // already-published entry stays handled by destination-side staleness
    // (sequence/is_migrating validation), unchanged.
    if matches!(
        source_queue.staged_migration,
        Some(m) if m.tcb_id == thread_idx && m.sequence == sequence
    ) {
        source_queue.staged_migration = None;
    }
    if !still_dying {
        push_ready_back_inner(&mut source_queue, priority, thread_idx);
    }
=======
    if !push_ready_checked_inner(&mut source_queue, source_cpu, thread_idx, identity) {
        return Err("timed-out migration target changed before rollback");
    }
    let _ = priority;
>>>>>>> origin/solo-integration
    #[cfg(feature = "r01c2-smp-migration")]
    if r01c2_is_rx(thread_idx) && R01C2_TIMEOUT_HELD_MESSAGE.load(Ordering::Acquire) == sequence {
        let message = placement::MigrationMessage::for_tcb(
            thread_idx,
            identity.generation,
            source_cpu,
            destination_cpu.unwrap_or(source_cpu as u8) as usize,
            sequence,
        );
        r01c2_trace("ROLLBACK_END", message, source_cpu, "Runnable");
        R01C2_OBSERVED.fetch_or(R01C2_TIMEOUT_ROLLED_BACK, Ordering::AcqRel);
        r01c2_maybe_emit_markers();
    }
    Ok(())
}

#[inline]
fn migration_deadline_expired(now: u64, deadline: u64) -> bool {
    deadline != 0 && now.wrapping_sub(deadline) < (1u64 << 63)
}

/// Sweep only admitted migrations whose destination has not accepted the
/// matching identity by its bounded scheduler deadline. The rollback keeps the
/// source run queue as the sole runnable placement.
fn rollback_expired_migrations(now: u64) {
    for thread_idx in 0..MAX_THREADS {
        let candidate = {
            // fix-w25-sched-smp (F-SCHED-4): the sweep runs inside the
            // timer IRQ tail -- a contended slot is skipped, its armed
            // deadline survives for the next sweep.
            let Some(thread) = THREADS[thread_idx].try_lock() else {
                continue;
            };
            thread.as_ref().and_then(|entry| {
                if entry.tcb.is_migrating
                    && entry.tcb.state == ThreadState::Ready
                    && migration_deadline_expired(now, entry.tcb.migration_deadline)
                {
                    Some((
                        entry.tcb.assigned_cpu as usize,
                        entry
                            .tcb
                            .migration_destination
                            .unwrap_or(entry.tcb.assigned_cpu) as usize,
                        entry.tcb.migration_sequence,
                        entry.tcb.priority as usize,
                        entry.tcb.generation,
                    ))
                } else {
                    None
                }
            })
        };
        if let Some((source_cpu, destination_cpu, sequence, priority, generation)) = candidate {
            #[cfg(not(feature = "r01c2-smp-migration"))]
            let _ = destination_cpu;
            #[cfg(feature = "r01c2-smp-migration")]
            if r01c2_is_tracked(thread_idx) {
                let message = placement::MigrationMessage::for_tcb(
                    thread_idx,
                    generation,
                    source_cpu,
                    destination_cpu,
                    sequence,
                );
                r01c2_trace("ROLLBACK_BEGIN", message, source_cpu, "InTransit");
            }
            let _ = rollback_timed_out_migration(
                thread_idx,
                source_cpu,
                sequence,
                priority,
                generation,
            );
        }
    }
}

#[inline]
// C2-D4 (feature `pi-inheritance`): the scheduling-visible priority is the
// effective one. The default arm is byte-for-byte the pre-gate definition
// (attribute included) — the zero-delta identity gate is literal.
#[cfg(feature = "pi-inheritance")]
#[inline]
fn priority_for_thread(thread_idx: usize) -> usize {
    // fix-w25-sched-smp (F-SCHED-4): try-lock -- this helper also runs
    // inside the pull-IPI hardirq arm where a contended slot must never
    // be spun on; busy falls back to the absent-TCB arm verbatim.
    THREADS[thread_idx]
        .try_lock()
        .and_then(|guard| {
            guard
                .as_ref()
                .map(|entry| entry.tcb.effective_priority as usize)
        })
        .unwrap_or(0)
}

<<<<<<< HEAD
#[cfg(not(feature = "pi-inheritance"))]
#[inline]
fn priority_for_thread(thread_idx: usize) -> usize {
    // fix-w25-sched-smp (F-SCHED-4): try-lock -- same hardirq discipline
    // as the pi-inheritance twin.
    THREADS[thread_idx]
        .try_lock()
        .and_then(|guard| guard.as_ref().map(|entry| entry.tcb.priority as usize))
        .unwrap_or(0)
}

// ─── C2 priority inheritance (PLAN-PHASE11 11.1, feature `pi-inheritance`) ──
//
// All PI code is gated by the feature: no PI code is reachable in the
// default profile. Donation is priority-only — `SchedContext` remains the
// sole CPU-time authority and is never touched here (D6). Donation writes
// touch only the donor's and the peer's THREADS locks, inside the existing
// event critical sections (D7): every helper below takes one TCB lock at a
// time, so no new lock-order edges are created.
//
// corr-w25-sched-nits (F-SCHED-17): every acquisition below is a
// `try_lock`, never a blocking `lock` -- the helpers are reachable
// from hardirq-context callers (the timer IRQ's purge loop and the
// `drain_expired_timer_events` wake requeue), where a blocking
// acquisition can spin on a preempted holder forever (the F-SCHED-4
// same-CPU deadlock class). A contended consult ends the leg early:
// the donation edge stays stale until the next PI event re-derives
// it -- bookkeeping only, bounded by the chain's own depth cap.

/// D4: the placement input for `push_ready_back_inner` is the effective
/// priority; the base-priority argument is only the fallback for a missing
/// TCB.
#[cfg(feature = "pi-inheritance")]
fn pi_placement_priority(idx: usize, fallback: usize) -> usize {
    // corr-w25-sched-nits (F-SCHED-17): `try_lock` -- reachable from
    // `push_ready_back_inner` inside the timer IRQ's
    // `drain_expired_timer_events` wake requeue; a contended slot
    // falls back to the caller's base priority and the next push
    // consults the effective priority again, so the deferral is
    // bounded (never a spin on a preempted holder).
    THREADS[idx]
        .try_lock()
        .and_then(|guard| {
            guard
                .as_ref()
                .map(|entry| entry.tcb.effective_priority as usize)
        })
        .unwrap_or(fallback)
}

/// Offer `donor`'s effective priority to `peer`, then propagate the change
/// along the recorded dependency edges (`pi_donated_to`), bounded by
/// `pi::MAX_DONATION_DEPTH` hops total and silent on depth overflow (D2).
///
/// The refresh is direction-symmetric: a record that already names `donor`
/// is rewritten with the donor's CURRENT effective, so a cascade can lower
/// a propagated donation as well as raise it.
///
/// Callers must hold no THREADS lock for the donor or the peer.
#[cfg(feature = "pi-inheritance")]
fn pi_offer_chain(mut donor: usize, mut peer: usize, hops_done: usize) {
    let mut hops = hops_done;
    while donor != peer && crate::sched::pi::depth_open(hops) {
        let donor_eff = {
            // corr-w25-sched-nits (F-SCHED-17): `try_lock` -- the
            // offer/release callers are hardirq-reachable, so a
            // contended slot ends the chain here instead of spinning
            // on a preempted holder.
            let Some(guard) = THREADS[donor].try_lock() else {
                return;
            };
            match guard.as_ref() {
                Some(entry) if !entry.tcb.dying => entry.tcb.effective_priority,
                _ => return,
            }
        };
        let (changed, onward) = {
            // corr-w25-sched-nits (F-SCHED-17): `try_lock` -- same
            // hardirq discipline; a dropped offer leaves the donation
            // record stale until the next PI event re-derives it
            // (bookkeeping only, never a correctness input).
            let Some(mut guard) = THREADS[peer].try_lock() else {
                return;
            };
            match guard.as_mut() {
                Some(entry) if !entry.tcb.dying => {
                    let old_effective = entry.tcb.effective_priority;
                    let record = crate::sched::pi::apply_offer(
                        entry.tcb.donated_by,
                        donor,
                        donor_eff,
                    );
                    if record != entry.tcb.donated_by {
                        entry.tcb.donated_by = record;
                        entry.tcb.effective_priority =
                            crate::sched::pi::recompute_effective(entry.tcb.priority, record);
                    }
                    (
                        entry.tcb.effective_priority != old_effective,
                        entry.tcb.pi_donated_to,
                    )
                }
                _ => return,
            }
        };
        match (changed, onward) {
            // The recipient's effective moved and it is itself a donor:
            // refresh its onward donation with the new effective.
            (true, Some(next)) => {
                donor = peer;
                peer = next;
                hops += 1;
            }
            _ => return,
        }
    }
}

/// Clear `donor`'s record on `peer` and cascade the effective drop along
/// `peer`'s own onward donation edge (D4 recompute). `hops_done` is the
/// number of donation hops already traversed in this event.
#[cfg(feature = "pi-inheritance")]
pub(crate) fn pi_release_at(donor: usize, peer: usize, hops_done: usize) {
    let (changed, onward) = {
        // corr-w25-sched-nits (F-SCHED-17): `try_lock` -- the release
        // callers include the timer-IRQ purge loop; a contended peer
        // keeps its stale record until the next PI event re-derives
        // it (bookkeeping only, bounded by the depth cap).
        let Some(mut guard) = THREADS[peer].try_lock() else {
            return;
        };
        match guard.as_mut() {
            Some(entry) => {
                let old_effective = entry.tcb.effective_priority;
                let record = crate::sched::pi::apply_release(entry.tcb.donated_by, donor);
                if record != entry.tcb.donated_by {
                    entry.tcb.donated_by = record;
                    entry.tcb.effective_priority =
                        crate::sched::pi::recompute_effective(entry.tcb.priority, record);
                }
                (
                    entry.tcb.effective_priority != old_effective,
                    entry.tcb.pi_donated_to,
                )
            }
            None => return,
        }
    };
    if let (true, Some(next)) = (changed, onward) {
        // The recipient's effective dropped; refresh its onward donation
        // with the new (lower) effective — bounded like any propagation.
        pi_offer_chain(peer, next, hops_done + 1);
    }
}

/// D3/D4: move `donor`'s donation edge to `new_peer` — releases the record
/// on the old peer (if any), records the edge, and offers to the new peer.
/// `None` releases the edge outright (delivery pop, timeout wake, queue
/// purge, exit, unblock). Called by the endpoint publish/pop/purge paths
/// and by the reply-link pairing sites.
///
/// Callers must hold no THREADS lock for `donor` or the involved peers.
#[cfg(feature = "pi-inheritance")]
pub(crate) fn pi_move_donation(donor: usize, new_peer: Option<usize>) {
    let old_peer = {
        // corr-w25-sched-nits (F-SCHED-17): `try_lock` --
        // `pi_release_donation`/`pi_note_reply_wait` callers run on
        // hardirq-reachable paths (timer-IRQ purge, unblock); a
        // contended donor keeps its edge until the next PI event
        // re-derives it.
        let Some(mut guard) = THREADS[donor].try_lock() else {
            return;
        };
        match guard.as_mut() {
            // a-tcb-corr (F-TCB-1-6 partial): a marked donor's edge is
            // never re-grafted — the full (idx,generation) graft
            // discipline carries to the PI follow-up audit.
            Some(entry) if !entry.tcb.dying => {
                let old = entry.tcb.pi_donated_to;
                if old != new_peer {
                    entry.tcb.pi_donated_to = new_peer;
                }
                old
            }
            _ => return,
        }
    };
    if let Some(old) = old_peer {
        if Some(old) != new_peer {
            pi_release_at(donor, old, 0);
        }
    }
    if let Some(peer) = new_peer {
        pi_offer_chain(donor, peer, 0);
    }
}

/// D3: release `donor`'s recorded donation edge entirely — the wait that
/// created it ended (delivered, timed out, purged, exited, unblocked).
#[cfg(feature = "pi-inheritance")]
pub(crate) fn pi_release_donation(donor: usize) {
    pi_move_donation(donor, None);
}

/// D3: a reply-wait publish — `client` now waits on `server`'s reply, so
/// its effective priority donates along the `reply_thread` dependency.
/// Called at the reply-link pairing sites (the 10.1 invariant is not
/// touched; this only observes the pairing that already happens there).
#[cfg(feature = "pi-inheritance")]
pub(crate) fn pi_note_reply_wait(client_idx: usize, server_idx: usize) {
    pi_move_donation(client_idx, Some(server_idx));
=======
#[inline]
pub(crate) fn identity_of(entry: &ThreadEntry, idx: usize) -> TcbIdentity {
    TcbIdentity::new(idx, entry.tcb.generation)
}

/// Linearization point for leaving a CPU. The TCB remains `SwitchingOut` with
/// `active_on_cpu` set until the incoming context calls
/// `complete_switch_out_record`; no queue, wake, delete or migration path may
/// treat it as runnable before that.
pub(crate) fn begin_switch_out_locked(
    entry: &mut ThreadEntry,
    idx: usize,
    cpu: usize,
    target: SwitchTarget,
) -> Result<SwitchCompletion, &'static str> {
    let mut epoch = entry.tcb.switch_epoch.wrapping_add(1);
    if epoch == 0 {
        epoch = 1;
    }
    let switch = lifetime::begin_switch_out(
        entry.tcb.state,
        entry.tcb.active_on_cpu,
        cpu as u8,
        target,
        epoch,
    )
    .map_err(|_| "thread is not switchable from this CPU")?;
    entry.tcb.switch_epoch = epoch;
    entry.tcb.switch_out = Some(switch);
    entry.tcb.state = ThreadState::SwitchingOut;
    Ok(SwitchCompletion {
        identity: identity_of(entry, idx),
        epoch,
    })
}

/// Return a thread that was claimed but never actually switched to.
fn release_unentered_claim(idx: usize, cpu: usize) {
    let identity = {
        let mut thread = THREADS[idx].lock();
        let Some(entry) = thread.as_mut() else { return };
        if entry.tcb.state != ThreadState::Running
            || entry.tcb.active_on_cpu != Some(cpu as u8)
            || entry.tcb.switch_out.is_some()
        {
            return;
        }
        entry.tcb.active_on_cpu = None;
        entry.tcb.state = ThreadState::Ready;
        identity_of(entry, idx)
    };
    let _ = enqueue_ready_identity(cpu, idx, identity);
}

fn cancel_switch_out_locked(entry: &mut ThreadEntry) -> bool {
    if entry.tcb.state != ThreadState::SwitchingOut {
        return false;
    }
    entry.tcb.switch_out = None;
    entry.tcb.state = ThreadState::Running;
    true
}

/// Enqueue a Ready TCB only if its identity and placement still match.
/// The caller holds the destination queue lock; the final state check and the
/// intrusive-link publication therefore cannot race a claim or an erase.
pub(crate) fn push_ready_checked_inner(
    q: &mut CoreQueue,
    cpu: usize,
    idx: usize,
    identity: TcbIdentity,
) -> bool {
    {
        let thread = THREADS[idx].lock();
        let valid = match thread.as_ref() {
            Some(entry) => {
                identity.matches(idx, entry.tcb.generation)
                    && entry.tcb.state == ThreadState::Ready
                    && !entry.tcb.dying
                    && entry.tcb.active_on_cpu.is_none()
                    && entry.tcb.assigned_cpu as usize == cpu
            }
            None => false,
        };
        if !valid {
            STALE_TCB_EVENTS.fetch_add(1, Ordering::Relaxed);
            return false;
        }
    }

    remove_from_ready_queues_inner(q, idx);
    let pri = {
        let thread = THREADS[idx].lock();
        match thread.as_ref() {
            Some(entry)
                if identity.matches(idx, entry.tcb.generation)
                    && entry.tcb.state == ThreadState::Ready
                    && !entry.tcb.dying
                    && entry.tcb.active_on_cpu.is_none()
                    && entry.tcb.assigned_cpu as usize == cpu =>
            {
                entry.tcb.priority as usize
            }
            _ => {
                STALE_TCB_EVENTS.fetch_add(1, Ordering::Relaxed);
                return false;
            }
        }
    };

    let queue = &mut q.ready[pri];
    if let Some(tail_idx) = queue.tail {
        if tail_idx == idx {
            return false;
        }
        if let Some(ref mut entry) = *THREADS[tail_idx].lock() {
            entry.tcb.next_ready = Some(idx);
        }
        if let Some(ref mut entry) = *THREADS[idx].lock() {
            entry.tcb.prev_ready = Some(tail_idx);
            entry.tcb.next_ready = None;
        }
        queue.tail = Some(idx);
    } else {
        if let Some(ref mut entry) = *THREADS[idx].lock() {
            entry.tcb.prev_ready = None;
            entry.tcb.next_ready = None;
        }
        queue.head = Some(idx);
        queue.tail = Some(idx);
    }
    q.ready_count += 1;
    true
}

/// Enqueue on `cpu` if the exact TCB identity is still Ready there.
pub(crate) fn enqueue_ready_identity(cpu: usize, idx: usize, identity: TcbIdentity) -> bool {
    if !placement::valid_cpu(cpu) || idx >= MAX_THREADS {
        STALE_TCB_EVENTS.fetch_add(1, Ordering::Relaxed);
        return false;
    }
    let mut q = CORE_QUEUES[cpu].lock();
    if !push_ready_checked_inner(&mut q, cpu, idx, identity) {
        return false;
    }
    drop(q);
    if cpu != crate::mm::tlb::current_cpu_index() {
        unsafe {
            crate::arch::x86_64::smp::send_preemption_ipi(
                crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(cpu as u8)
                    .expect("scheduler target must be a logical CPU"),
            );
        }
    }
    true
}

/// Claim the next runnable thread for `cpu` under the run-queue lock.
///
/// Ready -> Running and the queue removal are one linearization: a concurrent
/// delete either observes Ready and makes the TCB Inactive first (then the
/// claim fails), or observes Running and refuses the delete.
fn claim_next_inner(q: &mut CoreQueue, cpu: usize) -> usize {
    for pri in (0..NUM_PRIORITIES).rev() {
        let mut curr = q.ready[pri].head;
        while let Some(idx) = curr {
            let next = {
                let thread = THREADS[idx].lock();
                thread.as_ref().and_then(|entry| entry.tcb.next_ready)
            };
            let claimable = {
                let thread = THREADS[idx].lock();
                match thread.as_ref() {
                    Some(entry) => lifetime::claim_ready(
                        entry.tcb.state,
                        entry.tcb.active_on_cpu,
                        entry.tcb.assigned_cpu,
                        cpu as u8,
                        entry.tcb.is_migrating,
                        entry.tcb.dying,
                    )
                    .is_ok(),
                    None => false,
                }
            };
            if claimable {
                let claimed = {
                    let mut thread = THREADS[idx].lock();
                    match thread.as_mut() {
                        Some(entry)
                            if lifetime::claim_ready(
                                entry.tcb.state,
                                entry.tcb.active_on_cpu,
                                entry.tcb.assigned_cpu,
                                cpu as u8,
                                entry.tcb.is_migrating,
                                entry.tcb.dying,
                            )
                            .is_ok() =>
                        {
                            entry.tcb.state = ThreadState::Running;
                            entry.tcb.active_on_cpu = Some(cpu as u8);
                            entry.sched_ctx.replenish(q.local_ticks);
                            true
                        }
                        _ => false,
                    }
                };
                if claimed {
                    remove_from_ready_queues_inner(q, idx);
                    return idx;
                }
            }
            remove_from_ready_queues_inner(q, idx);
            curr = next;
        }
    }
    q.idle_idx.unwrap_or(0)
}

/// Direct handoff from a blocked queue to execution (fastpath IPC). The peer
/// was already removed from its endpoint queue by the caller under CAP_SPACE.
pub(crate) fn claim_blocked_handoff(idx: usize, cpu: usize) -> bool {
    let mut thread = THREADS[idx].lock();
    let Some(entry) = thread.as_mut() else { return false };
    if lifetime::claim_blocked_handoff(
        entry.tcb.state,
        entry.tcb.active_on_cpu,
        entry.tcb.assigned_cpu,
        cpu as u8,
        entry.tcb.is_migrating,
        entry.tcb.dying,
    )
    .is_err()
    {
        return false;
    }
    entry.tcb.state = ThreadState::Running;
    entry.tcb.active_on_cpu = Some(cpu as u8);
    true
}

/// Publish the outgoing TCB's post-switch state after the context is saved.
/// Runs in the incoming context with no scheduler lock held.
pub(crate) fn complete_switch_out_record(record: SwitchCompletion) {
    let idx = record.identity.index;
    let mut migration_target = None;
    let final_state = {
        let mut thread = THREADS[idx].lock();
        let Some(entry) = thread.as_mut() else {
            STALE_COMPLETIONS.fetch_add(1, Ordering::Relaxed);
            return;
        };
        if !record.identity.matches(idx, entry.tcb.generation)
            || entry.tcb.state != ThreadState::SwitchingOut
        {
            STALE_COMPLETIONS.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let Some(switch) = entry.tcb.switch_out.take() else {
            STALE_COMPLETIONS.fetch_add(1, Ordering::Relaxed);
            return;
        };
        if switch.epoch != record.epoch {
            entry.tcb.switch_out = Some(switch);
            STALE_COMPLETIONS.fetch_add(1, Ordering::Relaxed);
            return;
        }
        entry.tcb.active_on_cpu = None;
        migration_target = entry.tcb.pending_migration_target.take();
        if migration_target.is_none() && entry.tcb.assigned_cpu as usize != switch.source_cpu as usize
        {
            migration_target = Some(entry.tcb.assigned_cpu);
        }
        let state = lifetime::complete_switch_out(switch);
        entry.tcb.state = state;
        state
    };
    SWITCH_OUT_COMPLETIONS.fetch_add(1, Ordering::Relaxed);

    if final_state != ThreadState::Ready {
        return;
    }
    let assigned = match THREADS[idx].lock().as_ref() {
        Some(entry) if record.identity.matches(idx, entry.tcb.generation) => {
            entry.tcb.assigned_cpu as usize
        }
        _ => {
            STALE_COMPLETIONS.fetch_add(1, Ordering::Relaxed);
            return;
        }
    };
    if let Some(target) = migration_target {
        if target as usize != assigned {
            let _ = migrate_thread_core_identity(idx, record.identity.generation, target as usize);
            return;
        }
    }
    let _ = enqueue_ready_identity(assigned, idx, record.identity);
>>>>>>> origin/solo-integration
}

/// Move every admissible remote handoff into this CPU's ready queue.
///
/// A mailbox entry is removed only after its TCB can be inspected under the
/// normal blocking lock. A contended TCB therefore cannot make a runnable
/// thread disappear from the scheduler.
fn drain_push_mailbox(q: &mut CoreQueue, cpu: usize) {
    while let Some(message) = PUSH_MAILBOXES[cpu].dequeue() {
        #[cfg(feature = "r01c2-smp-migration")]
        if r01c2_is_tracked(message.tcb_id) {
            r01c2_trace("MAILBOX_DEQUEUE", message, cpu, "InTransit");
        }
        #[cfg(feature = "r01c2-smp-migration")]
        if cpu == 2
            && r01c2_is_rx(message.tcb_id)
            && message.source_cpu == 3
            && message.destination_cpu == 2
            && R01C2_TIMEOUT_HELD_MESSAGE
                .compare_exchange(0, message.sequence, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
        {
            // Feature-only fault point: the legitimate message was dequeued
            // but intentionally receives no destination acceptance. The
            // production deadline path must restore its sole source owner.
            r01c2_trace("MAILBOX_DEQUEUE", message, cpu, "AwaitingAck");
            continue;
        }
        let migrated_idx = message.tcb_id;
        let delivery = {
            if migrated_idx >= MAX_THREADS || !message.checksum_is_valid() {
                None
            } else {
                let mut guard = THREADS[migrated_idx].lock();
                guard.as_mut().and_then(|entry| {
<<<<<<< HEAD
                    // a-tcb-corr (F-TCB-1-1/-1-3/-1-7): the tuple now
                    // carries the producer-stamped slot generation (a
                    // stranded message can never deliver the recycled
                    // slot's next thread), a `!dying` read-side gate
                    // (no re-admission of a marked thread), and the
                    // affinity-mask consult — a destination outside the
                    // mask refuses before any queue write.
                    if entry.tcb.assigned_cpu == message.source_cpu as u8
=======
                    if entry.tcb.generation == message.tcb_generation
                        && entry.tcb.assigned_cpu == message.source_cpu as u8
>>>>>>> origin/solo-integration
                        && entry.tcb.state == ThreadState::Ready
                        && !entry.tcb.dying
                        && entry.tcb.active_on_cpu.is_none()
                        && entry.tcb.is_migrating
                        && entry.tcb.migration_sequence == message.sequence
                        && message.destination_cpu == cpu
                        && entry.tcb.generation == message.generation
                        && !entry.tcb.dying
                        && entry.tcb.affinity_mask & (1u64 << cpu) != 0
                    {
                        let priority = entry.tcb.priority as usize;
                        // This mutation shares the same TCB lock as validation,
                        // excluding a concurrent timeout rollback from creating
                        // a source/destination double placement.
                        entry.tcb.assigned_cpu = cpu as u8;
                        entry.tcb.is_migrating = false;
                        entry.tcb.migration_sequence = 0;
                        entry.tcb.migration_deadline = 0;
                        entry.tcb.migration_destination = None;
                        Some((priority, identity_of(entry, migrated_idx)))
                    } else {
                        None
                    }
                })
            }
        };
        if let Some((priority, identity)) = delivery {
            let _ = priority;
            if !push_ready_checked_inner(q, cpu, migrated_idx, identity) {
                continue;
            }
            #[cfg(feature = "r01c2-smp-migration")]
            if r01c2_is_tracked(migrated_idx) {
                r01c2_trace("DEST_VALIDATE", message, cpu, "Ready");
                r01c2_trace("DEST_INSERT", message, cpu, "Ready");
                r01c2_trace("OWNER_UPDATE", message, cpu, "Ready");
                if r01c2_is_rx(migrated_idx)
                    && message.source_cpu == 0
                    && message.destination_cpu == 3
                {
                    let observed = R01C2_OBSERVED.load(Ordering::Acquire);
                    R01C2_OBSERVED.fetch_or(
                        if observed & R01C2_BSP_RETURN_EXECUTED != 0 {
                            R01C2_CONTENTION_RX_DELIVERED
                        } else {
                            R01C2_BSP_TO_AP3_DELIVERED
                        },
                        Ordering::AcqRel,
                    );
                } else if message.source_cpu == 3 && message.destination_cpu == 0 {
                    if r01c2_is_rx(migrated_idx) {
                        R01C2_OBSERVED.fetch_or(R01C2_AP3_TO_BSP_DELIVERED, Ordering::AcqRel);
                    } else if migrated_idx == R01C2_WORKER_TCB.load(Ordering::Acquire) {
                        // Delivery is impossible without a validated request;
                        // record both sides even if the source and target
                        // interleave between the two observation hooks.
                        R01C2_OBSERVED.fetch_or(
                            R01C2_CONTENTION_TX_REQUESTED | R01C2_CONTENTION_TX_DELIVERED,
                            Ordering::AcqRel,
                        );
                    }
                }
                r01c2_maybe_emit_markers();
            }
        }
    }
}

pub(crate) fn remove_from_ready_queues_inner(q: &mut CoreQueue, thread_idx: usize) {
    // a-sch-corr (F-SCH-1-1): the queue level is ALWAYS the one recorded
    // at insert (`ready_pri`) — `set_thread_priority` mutates the live
    // `priority` before calling this, and under PI a donation may have
    // raised the effective priority while the thread sat queued. Reading
    // the live priority here fixes up the NEW level's head while the
    // node still occupies the OLD level: a stale level head, a wedged
    // level, and a node grafted into a level it never joined. With the
    // recorded level the splice repairs exactly the level the node is
    // linked into — consistent by construction.
    let (prev, next, pri) = {
        let thread = THREADS[thread_idx].lock();
        if let Some(ref entry) = *thread {
            (
                entry.tcb.prev_ready,
                entry.tcb.next_ready,
                entry.tcb.ready_pri as usize,
            )
        } else {
            // corr-w25-ipc-doors (F-ITA-REV-2): the entry is erased, so
            // its own links died with it -- but the node may still be
            // queue-linked, and an early return abandons it as a dead
            // `queue.head` that masks the level forever (the pick loop
            // resolves it to `next == None` and stalls). Reclaim by
            // table scan: the live neighbours still naming this index
            // are the only handles on its position -- `next_ready`
            // names its predecessor, `prev_ready` its successor, and
            // either reports the level through its recorded
            // `ready_pri`.
            let mut pred = None;
            let mut succ = None;
            let mut level = None;
            for i in 0..MAX_THREADS {
                if i == thread_idx {
                    continue;
                }
                let other = THREADS[i].lock();
                let Some(ref e) = *other else {
                    continue;
                };
                if e.tcb.next_ready == Some(thread_idx) {
                    pred = Some(i);
                    level = Some(e.tcb.ready_pri as usize);
                }
                if e.tcb.prev_ready == Some(thread_idx) {
                    succ = Some(i);
                    level = Some(e.tcb.ready_pri as usize);
                }
            }
            // No neighbour names it -- fall back to the head/tail
            // cursors (a sole-member dead node owns no inbound link);
            // still nothing means the node was never linked here.
            let Some(pri) = level.or_else(|| {
                (0..NUM_PRIORITIES).find(|&l| {
                    q.ready[l].head == Some(thread_idx) || q.ready[l].tail == Some(thread_idx)
                })
            }) else {
                return;
            };
            let queue = &mut q.ready[pri];
            let mut was_in_queue = false;
            if queue.head == Some(thread_idx) {
                queue.head = succ;
                was_in_queue = true;
            }
            if queue.tail == Some(thread_idx) {
                queue.tail = pred;
                was_in_queue = true;
            }
            if pred.is_some() || succ.is_some() {
                was_in_queue = true;
            }
            // Re-verify each neighbour's link still names the dead
            // index before rewriting it -- the scan ran under dropped
            // per-slot holds, so a re-linked neighbour is not ours to
            // splice (the F-SCH-REV-1-1 identity discipline).
            if let Some(pred_idx) = pred {
                if let Some(ref mut e) = *THREADS[pred_idx].lock() {
                    if e.tcb.next_ready == Some(thread_idx) {
                        e.tcb.next_ready = succ;
                    }
                }
            }
            if let Some(succ_idx) = succ {
                if let Some(ref mut e) = *THREADS[succ_idx].lock() {
                    if e.tcb.prev_ready == Some(thread_idx) {
                        e.tcb.prev_ready = pred;
                    }
                }
            }
            if was_in_queue {
                q.ready_count = q.ready_count.saturating_sub(1);
            }
            return;
        }
    };

    let queue = &mut q.ready[pri];
    let mut was_in_queue = false;

    if queue.head == Some(thread_idx) {
        queue.head = next;
        was_in_queue = true;
    }
    if queue.tail == Some(thread_idx) {
        queue.tail = prev;
        was_in_queue = true;
    }
    if prev.is_some() || next.is_some() {
        was_in_queue = true;
    }

    if let Some(prev_idx) = prev {
        let mut prev_thread = THREADS[prev_idx].lock();
        if let Some(ref mut entry) = *prev_thread {
            entry.tcb.next_ready = next;
        }
    }
    if let Some(next_idx) = next {
        let mut next_thread = THREADS[next_idx].lock();
        if let Some(ref mut entry) = *next_thread {
            entry.tcb.prev_ready = prev;
        }
    }

    let mut thread = THREADS[thread_idx].lock();
    if let Some(ref mut entry) = *thread {
        entry.tcb.prev_ready = None;
        entry.tcb.next_ready = None;
    }

    if was_in_queue {
        q.ready_count = q.ready_count.saturating_sub(1);
    }
}

/// Initialize the core-local idle thread.
pub fn init_ap_idle(cpu_id: usize) {
    let mut idle_tcb = Tcb::new(match cpu_id {
        0 => "idle0",
        1 => "idle1",
        2 => "idle2",
        3 => "idle3",
        _ => "idle",
    });
    idle_tcb.state = ThreadState::Running;
    idle_tcb.active_on_cpu = Some(cpu_id as u8);
    idle_tcb.priority = 0;
    #[cfg(feature = "pi-inheritance")]
    {
        idle_tcb.effective_priority = 0;
    }
    idle_tcb.assigned_cpu = cpu_id as u8;
    idle_tcb.kernel_stack_top = get_kernel_stack_top(cpu_id);
    // Latent defect found by A3 (2026-09-05): idle threads had
    // vspace_root = ZERO, so switches TO idle never reloaded CR3 — the
    // CPU kept executing on the last user VSpace's page-table root (and a
    // torn-down VSpace could never be reclaimed: "active" forever). Idle
    // carries the kernel PML4: the switch reloads CR3 to the kernel root.
    idle_tcb.vspace_root = crate::mm::vmm::active_pml4();
    // The kernel PML4 is structurally alive and never registry-tracked —
    // the binding stays phys-only (generation 0) by design.
    idle_tcb.vspace_generation = crate::mm::vmm::vspace_generation_of(idle_tcb.vspace_root);

    let mut threads = THREADS[cpu_id].lock();
    *threads = Some(ThreadEntry {
        tcb: idle_tcb,
        switch_ctx: crate::arch::Context::zero(),
        sched_ctx: SchedContext::default(),
    });

    CORE_QUEUES[cpu_id].lock().current = Some(cpu_id);
}

/// Initialize the scheduler subsystem on the BSP.
pub fn init() {
    init_ap_idle(0);
    crate::serial_println!("[SCHED] Initialized heapless scheduler on BSP");
}

/// Create a new user thread.
///
/// F-MG2-3: returns `None` when the thread table is exhausted
/// (`alloc_slot` scans `4..MAX_THREADS`, MAX_THREADS=256). Callers
/// are boot paths today; the door path routes through the managed
/// `create_managed_user_thread` fallible variant.
pub fn create_user_thread(
    name: &str,
    priority: u8,
    entry: u64,
    user_stack_top: u64,
    vspace: PhysAddr,
    rdi: u64,
    rsi: u64,
    user_arg0: u64,
    cspace: crate::cap::capability::Capability,
<<<<<<< HEAD
) -> Option<usize> {
    let idx = alloc_slot()?;
=======
) -> Result<usize, &'static str> {
    if !crate::mm::vmm::vspace_thread_admission_begin(vspace) {
        return Err("VSpace is being destroyed");
    }
    let Some(idx) = alloc_slot() else {
        crate::mm::vmm::vspace_thread_admission_end(vspace);
        return Err("no free thread slots");
    };
>>>>>>> origin/solo-integration
    let stack_top = get_kernel_stack_top(idx);

    let mut tcb = Tcb::new(name);
    tcb.priority = priority;
    #[cfg(feature = "pi-inheritance")]
    {
        tcb.effective_priority = priority;
    }
    tcb.state = ThreadState::Ready; // CRITICAL: Thread must be ready to be scheduled!
    tcb.configure_user(entry, user_stack_top, vspace, rdi);
    tcb.kernel_stack_top = stack_top;
    tcb.assigned_cpu = 0; // Default to Core 0
    tcb.set_user_arg0(user_arg0);
    tcb.set_cspace(cspace);

    let switch_ctx =
        crate::arch::Context::new_user_thread(stack_top, entry, user_stack_top, rdi, rsi);
    let sched_ctx = SchedContext::default();

    let identity = TcbIdentity::new(idx, tcb.generation);
    *THREADS[idx].lock() = Some(ThreadEntry {
        tcb,
        switch_ctx,
        sched_ctx,
    });

    let mut q = CORE_QUEUES[0].lock();
    if !push_ready_checked_inner(&mut q, 0, idx, identity) {
        drop(q);
        *THREADS[idx].lock() = None;
        crate::mm::vmm::vspace_thread_admission_end(vspace);
        return Err("failed to enqueue new thread");
    }
    drop(q);
    crate::mm::vmm::vspace_thread_admission_end(vspace);

    crate::serial_println!(
        "[SCHED] Created user thread \"{}\" idx={}, stack_top={:#x}",
        name,
        idx,
        stack_top
    );
    r01e_trace_tcb("TCB_CREATE", idx);
    r01e_trace_tcb("TCB_CONTEXT_INIT", idx);
    r01e_trace_tcb("TCB_VSPACE_ASSIGN", idx);
    r01e_trace_tcb("TCB_CODE_MAP", idx);
    r01e_trace_tcb("TCB_STACK_MAP", idx);
    r01e_trace_tcb("TCB_ENQUEUE", idx);
    #[cfg(feature = "r01e-tcb-pf-diagnostic")]
    crate::serial_println!("[R01E] TCB mapping validated");
<<<<<<< HEAD
    Some(idx)
}

/// G-19-1 / R-20-1: create a kernel-mode thread — an ordinary scheduled
/// TCB whose first frame `ret`s into `entry` on its own kernel stack.
/// Internal service threads (the reclaim drainer) use this; they are
/// never reachable through a cap, carry the kernel PML4 like the idle
/// threads (their A3 note: a kernel-context switch must reload CR3 to
/// the kernel root, never inherit the outgoing thread's user VSpace),
/// and stay pinned to the spawning BSP queue.
pub fn create_kernel_thread(
    name: &str,
    priority: u8,
    entry: extern "C" fn() -> !,
) -> Option<usize> {
    let idx = alloc_slot()?;
    let stack_top = get_kernel_stack_top(idx);

    let mut tcb = Tcb::new(name);
    tcb.priority = priority;
    #[cfg(feature = "pi-inheritance")]
    {
        tcb.effective_priority = priority;
    }
    tcb.state = ThreadState::Ready;
    tcb.kernel_stack_top = stack_top;
    tcb.assigned_cpu = 0;
    tcb.vspace_root = crate::mm::vmm::active_pml4();
    tcb.vspace_generation = crate::mm::vmm::vspace_generation_of(tcb.vspace_root);
    tcb.affinity_mask = 1; // BSP-local service thread

    *THREADS[idx].lock() = Some(ThreadEntry {
        tcb,
        switch_ctx: crate::arch::Context::new_kernel_thread(stack_top, entry as u64),
        sched_ctx: SchedContext::default(),
    });

    let mut q = CORE_QUEUES[0].lock();
    push_ready_back_inner(&mut q, priority as usize, idx);

    crate::serial_println!(
        "[SCHED] Created kernel thread \"{}\" idx={}, stack_top={:#x}",
        name,
        idx,
        stack_top
    );
    Some(idx)
=======
    Ok(idx)
>>>>>>> origin/solo-integration
}

/// Create an inactive managed user thread.
///
/// F-LS-7 (documented-and-pinned disposition): the child's root pair
/// is composed by the CALLER -- `SYS_TCB_CREATE` passes the caller's
/// own pair verbatim (the same-authority sibling primitive, frozen
/// ABI row 19 `inherits caller CSpace+VSpace+priority`), and
/// `SYS_TCB_CONFIGURE` is the mandatory restrict step for an
/// isolated child: r8 installs a different CSpace root (GRANT-gated
/// post-F-LS-1) and r10 a registered vspace, so the inherited pair
/// is only ever a starting point the door contract requires the
/// spawner to narrow before `SYS_TCB_START`. The inherit-then-
/// restrict order is intended and pinned by this lane; the callee
/// names the pair `inherited_*` so the provenance is explicit at
/// the install site rather than implied by the door.
pub fn create_managed_user_thread(
    name: &str,
    priority: u8,
    inherited_cspace: Capability,
    inherited_vspace: PhysAddr,
    user_arg0: u64,
) -> Result<usize, &'static str> {
    if !crate::mm::vmm::vspace_thread_admission_begin(vspace_root) {
        return Err("VSpace is being destroyed");
    }
    let Some(idx) = alloc_slot() else {
        crate::mm::vmm::vspace_thread_admission_end(vspace_root);
        return Err("no free thread slots");
    };
    let stack_top = get_kernel_stack_top(idx);

    let mut tcb = Tcb::new(name);
    tcb.priority = priority;
    #[cfg(feature = "pi-inheritance")]
    {
        tcb.effective_priority = priority;
    }
    tcb.state = ThreadState::Inactive;
    tcb.kernel_stack_top = stack_top;
    tcb.vspace_root = inherited_vspace;
    tcb.vspace_generation = crate::mm::vmm::vspace_generation_of(inherited_vspace);
    tcb.set_cspace(inherited_cspace);
    tcb.set_user_arg0(user_arg0);
    tcb.assigned_cpu = 0; // Default to Core 0

    *THREADS[idx].lock() = Some(ThreadEntry {
        tcb,
        switch_ctx: crate::arch::Context::zero(),
        sched_ctx: SchedContext::default(),
    });

    crate::mm::vmm::vspace_thread_admission_end(vspace_root);

    crate::serial_println!(
        "[SCHED] Created managed user thread \"{}\" idx={}, stack_top={:#x}",
        name,
        idx,
        stack_top
    );
    r01e_trace_tcb("TCB_CREATE", idx);
    r01e_trace_tcb("TCB_VSPACE_ASSIGN", idx);
    Ok(idx)
}

/// Access TCB mutably under lock.
pub fn with_tcb_mut<F, R>(idx: usize, f: F) -> Option<R>
where
    F: FnOnce(&mut Tcb) -> R,
{
    // fix-w25-sched-smp (F-SCHED-4): the THREADS hold is reachable at
    // IF=1 (idle-loop/reclaim drain legs), so it is IRQ-atomic like every
    // other lock-held arm -- a hardirq acquirer can never spin on a mutex
    // a preempted context still holds.
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        let mut thread = THREADS.get(idx)?.lock();
        let entry = thread.as_mut()?;
        Some(f(&mut entry.tcb))
    })
}

/// w25-ipc-signal-gen (F-IPC-1): generation-checked mutable TCB
/// access -- the caller's write lands only while the slot still
/// holds the incarnation its earlier consult/pop captured. `None`
/// on an absent slot or a generation mismatch: a recycled slot is
/// a different thread, and the deferred write drops in place.
pub fn with_tcb_mut_if_generation<F, R>(idx: usize, generation: u64, f: F) -> Option<R>
where
    F: FnOnce(&mut Tcb) -> R,
{
    // fix-w25-sched-smp (F-SCHED-4): same IRQ-atomic discipline as
    // with_tcb_mut -- the deferred IRQ-delivery drain leg runs this at
    // IF=1 on the idle loop and the reclaim `sti` sweep.
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        let mut thread = THREADS.get(idx)?.lock();
        let entry = thread.as_mut()?;
        if entry.tcb.generation != generation {
            return None;
        }
        Some(f(&mut entry.tcb))
    })
}

/// IPC-FASE1: true while any live TCB holds `frame_obj_id` as its bound
/// IPC buffer. The binding itself is the frame's reclaim pin — the
/// frame-reclaim gate calls this under `CAP_SPACE` (`THREADS[i]` is the
/// leaf rung in the lock order) instead of a per-object counter, so the
/// pin can never drift from the bindings that hold it.
pub(crate) fn any_ipc_buffer_binding(frame_obj_id: u64) -> bool {
    THREADS.iter().any(|slot| {
        slot.lock()
            .as_ref()
            .is_some_and(|entry| {
                entry
                    .tcb
                    .ipc_buffer
                    .is_some_and(|binding| binding.frame_ref == frame_obj_id)
            })
    })
}

/// §9.4/A3: mark the current runner as entering a vCPU run and hand back
/// an `ActiveVcpuGuard` that clears the marker when the run returns.  The
/// initial write is performed under the runner's own `THREADS` lock so
/// `delete_thread` cannot observe a stale zero and free the slot.
pub fn enter_vcpu_run(thread_idx: usize) -> Option<crate::vm::ActiveVcpuGuard> {
    let mut thread = THREADS.get(thread_idx)?.lock();
    let entry = thread.as_mut()?;
    // SAFETY: TCBs live in the static `THREADS` array and the slot is not
    // reused while `active_vcpu` is non-zero (`delete_thread` gate).
    let cell = unsafe { &*(&entry.tcb.active_vcpu as *const _) };
    Some(crate::vm::ActiveVcpuGuard::new(
        cell,
        crate::vm::VM_ACTIVE_VCPU_ENTERING,
    ))
}

/// Retrieve thread index by TID, witnessed by the slot's generation.
///
/// a-tcb-corr (F-TCB-1-4): the probe binds (idx, generation) under ONE
/// lock — the pair describes a single incarnation, so a later mutator
/// can revalidate the same THREADS identity instead of trusting a bare
/// index an erase+recycle window could reissue.
///
/// Placeholder/reserved slots (tid == Tcb::PLACEHOLDER_TID) are never
/// returned; they are not addressable as real threads.
pub fn thread_idx_by_tid(tid: u64) -> Option<(usize, u64)> {
    if tid == Tcb::PLACEHOLDER_TID {
        return None;
    }
    for idx in 0..MAX_THREADS {
        if let Some(entry) = &*THREADS[idx].lock() {
            if entry.tcb.tid == tid && entry.tcb.tid != Tcb::PLACEHOLDER_TID {
                return Some((idx, entry.tcb.generation));
            }
        }
    }
    None
}

<<<<<<< HEAD
/// corr-w25-sched-nits (F-SCHED-16): bounded retry budget for a
/// contended TCB consult in the pick/steal scans. Each retry is one
/// `try_lock` + `spin_loop`, so a scan is still strictly
/// non-blocking inside hardirq (the F-SCHED-4 discipline); the bound
/// only stretches how long transient (remote-held) contention is
/// tolerated before the pre-heal defer-to-next-pass residual
/// applies.
const PICK_CONTENTION_RETRIES: usize = 8;

fn pick_next_inner(q: &mut CoreQueue) -> usize {
    // corr-w25-sched-nits (F-SCHED-16): a contended candidate is
    // retried through a bounded budget instead of abandoning the
    // whole priority level on first contention -- transient remote
    // holds resolve inside the bound, so the remainder of the level
    // is no longer skipped behind a lower-priority pick (the
    // transient priority inversion). A node still busy after the
    // bound ends this level's scan exactly as before; the pick
    // defers to the next pass, never spins unboundedly.
    for pri in (0..NUM_PRIORITIES).rev() {
        let mut contention_budget = PICK_CONTENTION_RETRIES;
        let mut curr = q.ready[pri].head;
        while let Some(idx) = curr {
            let (next, runnable) = {
                let Some(thread) = THREADS[idx].try_lock() else {
                    // fix-w25-sched-smp (F-SCHED-4): a contended
                    // candidate is never spun on inside the
                    // timer IRQ -- bounded retries only.
                    if contention_budget > 0 {
                        contention_budget -= 1;
                        core::hint::spin_loop();
                        continue;
                    }
                    break;
                };
                if let Some(ref entry) = *thread {
                    (
                        entry.tcb.next_ready,
                        // a-tcb-corr (F-TCB-1-3): `!dying` — a marked
                        // thread is never a pick candidate even if its
                        // node is still linked.
                        entry.tcb.state == ThreadState::Ready
                            && !entry.tcb.is_migrating
                            && !entry.tcb.dying,
                    )
                } else {
                    (None, false)
                }
            };
            if runnable {
                remove_from_ready_queues_inner(q, idx);
                return idx;
            }
            remove_from_ready_queues_inner(q, idx);
            curr = next;
        }
    }
    q.idle_idx.unwrap_or(0)
}

=======
>>>>>>> origin/solo-integration
fn timer_tick_inner(q: &mut CoreQueue, cpu: usize, elapsed_micros: u64) -> Option<PendingSwitch> {
    if let Some(cur_idx) = q.current {
        let exhausted = {
            // fix-w25-sched-smp (F-SCHED-4): a contended incumbent is
            // not spun on inside hardirq -- the budget check defers to
            // the next tick (the accounting span stays charged).
            let Some(mut threads) = THREADS[cur_idx].try_lock() else {
                return None;
            };
            if let Some(ref mut entry) = *threads {
                entry.sched_ctx.check_replenish(q.local_ticks);
                entry.sched_ctx.tick_elapsed(elapsed_micros)
            } else {
                false
            }
        };

        if exhausted && q.ready_count > 0 {
            return reschedule_current_inner(q, cpu);
        }

        if q.current == q.idle_idx && q.ready_count > 0 {
            return reschedule_current_inner(q, cpu);
        }
    }
    None
}

fn reschedule_current_inner(q: &mut CoreQueue, cpu: usize) -> Option<PendingSwitch> {
<<<<<<< HEAD
    if let Some(cur_idx) = q.current {
        let mut state_is_running = false;
        let mut pri = 0;
        let mut assigned = cpu as u8;
        let mut incumbent_gen = 0u64;
        {
            // fix-w25-sched-smp (F-SCHED-4): reachable from the 250-IPI
            // and timer IRQ -- a contended incumbent defers the whole
            // reschedule instead of spinning inside hardirq. Returning
            // `None` before any mutation keeps every caller's
            // deferred-retry shape intact.
            let Some(mut threads) = THREADS[cur_idx].try_lock() else {
                return None;
            };
            if let Some(ref mut entry) = *threads {
                pri = entry.tcb.priority as usize;
                assigned = entry.tcb.assigned_cpu;
                incumbent_gen = entry.tcb.generation;
                if entry.tcb.state == ThreadState::Running {
                    // a-tcb-r1-corr (F-TCB-REV-1-1): a marked current must
                    // not re-enter Ready. SYS_PROCESS_EXIT marks then
                    // blocks, and a timer IRQ in that mark→block window
                    // demotes the just-marked exiter here: `dying &&
                    // Ready` is a permanent wedge — pick_next_inner's
                    // `!dying` never selects it, the reaper probes
                    // `dying && Inactive`, and the committed-exit gate
                    // refuses the delete — so this arm parks it in the
                    // collectable shape instead. The rest of this pass
                    // drains, picks, and switches away exactly as an
                    // ordinary exit-park does; `block_current(Inactive)`
                    // remains the backstop for the no-IRQ path.
                    if entry.tcb.dying {
                        entry.tcb.state = ThreadState::Inactive;
                    } else {
                        state_is_running = true;
                        entry.tcb.state = ThreadState::Ready;
                        entry.sched_ctx.replenish(q.local_ticks);
                        // A running TCB may request its own migration, but the
                        // request becomes effective only at this handoff.  This
                        // keeps its source execution context and source queue
                        // ownership intact until it is no longer running.
                        if let Some(target_cpu) = entry.tcb.pending_migration_target.take() {
                            assigned = target_cpu;
                        }
                        // `assigned_cpu` may have been set by an affinity request
                        // while this CPU was still executing the TCB. Keep source
                        // ownership until the mailbox consumer accepts delivery.
                        if assigned as usize != cpu {
                            entry.tcb.assigned_cpu = cpu as u8;
                            // This reschedule is the handoff boundary: the old
                            // context is no longer permitted to claim execution
                            // on the source while its sole runnable placement is
                            // moved through the remote mailbox.
                            // `clear_last_switched_out` may clear it later too.
                            entry.tcb.active_on_cpu = None;
                        }
                    }
                }
            }
        }

        if state_is_running {
            if assigned as usize == cpu {
                push_ready_back_inner(q, pri, cur_idx);
            } else {
                // Thread is migrating. Save FPU state through the queue guard
                // already held by this scheduler path; a failed TCB try-lock
                // retains the source placement.
                if !ensure_fpu_saved_in_queue(q, cpu, cur_idx) {
                    if let Some(ref mut entry) = *THREADS[cur_idx].lock() {
                        entry.tcb.assigned_cpu = cpu as u8;
                        entry.tcb.is_migrating = false;
                        entry.tcb.migration_sequence = 0;
                        entry.tcb.migration_deadline = 0;
                        entry.tcb.migration_destination = None;
                    }
                    push_ready_back_inner(q, pri, cur_idx);
                    drain_push_mailbox(q, cpu);
                    let next_idx = pick_next_inner(q);
                    return do_switch_inner(q, cpu, cur_idx, next_idx);
                }

                let message = match begin_remote_migration(
                    cur_idx,
                    cpu,
                    assigned as usize,
                    Some(incumbent_gen),
                ) {
                    Ok(message) => message,
                    Err(_) => {
                        push_ready_back_inner(q, pri, cur_idx);
                        drain_push_mailbox(q, cpu);
                        let next_idx = pick_next_inner(q);
                        return do_switch_inner(q, cpu, cur_idx, next_idx);
                    }
                };
                // F-21-2-1 (21.4a): do NOT publish here. The outgoing
                // thread's register save is deferred to switch_to in
                // execute_switch (AUD-055); publishing now would let the
                // destination restore a context that was never written.
                // Stage the message on this queue — the post-save hook
                // (clear_last_switched_out) performs the mailbox enqueue +
                // IPI, which is the release edge. The destination needs no
                // additional gate.
                q.staged_migration = Some(message);
            }
        }

        // Process incoming migrated threads
        drain_push_mailbox(q, cpu);

        let next_idx = pick_next_inner(q);
        let pending = do_switch_inner(q, cpu, cur_idx, next_idx);
        if pending.is_none() && q.staged_migration.is_some() {
            // Defensive: a staged migration implies a real switch (the
            // migrating thread is is_migrating and can never be re-picked
            // as old==new). If no switch was produced regardless, cancel
            // the staged publication and restore the migration bookkeeping
            // — the thread stays Running on this CPU with its source
            // placement intact.
            q.staged_migration = None;
            rollback_remote_migration(cur_idx, cpu);
        }
        return pending;
=======
    let cur_idx = q.current?;
    drain_push_mailbox(q, cpu);

    let idle_idx = q.idle_idx.unwrap_or(cpu);
    if cur_idx == idle_idx {
        if q.ready_count == 0 {
            return None;
        }
        let next_idx = claim_next_inner(q, cpu);
        return do_switch_inner(q, cpu, cur_idx, next_idx);
>>>>>>> origin/solo-integration
    }

    let mut keep_running = false;
    {
        let mut threads = THREADS[cur_idx].lock();
        let Some(entry) = threads.as_mut() else {
            return None;
        };
        if entry.tcb.state != ThreadState::Running {
            return None;
        }
        entry.sched_ctx.replenish(q.local_ticks);

        // Consume a self-migration request only at this handoff. The TCB keeps
        // its source context until the completion record publishes Ready.
        let pending_migration = entry.tcb.pending_migration_target;
        let assigned = entry.tcb.assigned_cpu;
        if q.ready_count == 0 && pending_migration.is_none() && assigned as usize == cpu {
            keep_running = true;
        } else {
            if assigned as usize != cpu && pending_migration.is_none() {
                // Affinity changed while this CPU still executed the TCB.
                entry.tcb.assigned_cpu = cpu as u8;
                entry.tcb.pending_migration_target = Some(assigned);
            }
            if begin_switch_out_locked(entry, cur_idx, cpu, SwitchTarget::Ready).is_err() {
                return None;
            }
        }
    }
    if keep_running {
        return None;
    }

    let next_idx = claim_next_inner(q, cpu);
    do_switch_inner(q, cpu, cur_idx, next_idx)
}

fn do_switch_inner(
    q: &mut CoreQueue,
    cpu: usize,
    old_idx: usize,
    mut new_idx: usize,
) -> Option<PendingSwitch> {
    let idle_idx = q.idle_idx.unwrap_or(cpu);

    if old_idx == new_idx {
        let mut thread = THREADS[old_idx].lock();
        if let Some(ref mut entry) = *thread {
            // A cancelled handoff may only be unwound while this CPU still
            // owns the TCB; it was never published as runnable.
            cancel_switch_out_locked(entry);
            if entry.tcb.active_on_cpu.is_none() || old_idx == idle_idx {
                entry.tcb.active_on_cpu = Some(cpu as u8);
                // Re-picked without leaving the core: no save is pending.
                entry.tcb.switch_out_pending = None;
            }
        }
        return None;
    }

    // The destination was claimed by `claim_next_inner` (or is the idle
    // fallback). Revalidate under the TCB lock; nobody else can turn a
    // Running/active TCB into a different placement.
    if new_idx != idle_idx {
        let valid = {
            let thread = THREADS[new_idx].lock();
            match thread.as_ref() {
                Some(entry) => {
                    entry.tcb.state == ThreadState::Running
                        && entry.tcb.active_on_cpu == Some(cpu as u8)
                        && entry.tcb.assigned_cpu as usize == cpu
                        && !entry.tcb.dying
                        && entry.tcb.switch_out.is_none()
                }
                None => false,
            }
        };
        if !valid {
            release_unentered_claim(new_idx, cpu);
            new_idx = idle_idx;
            if new_idx == old_idx {
                let mut thread = THREADS[old_idx].lock();
                if let Some(ref mut entry) = *thread {
                    cancel_switch_out_locked(entry);
                }
                return None;
            }
        }
    }

    let mut force_tlb_flush = false;
    let (new_vspace, new_kernel_stack) = {
        let mut thread = THREADS[new_idx].lock();
        let Some(entry) = thread.as_mut() else {
            return None;
        };
        if entry.tcb.tlb_stale.swap(false, Ordering::Acquire) {
            force_tlb_flush = true;
        }
        crate::arch::x86_64::tss::reset_io_ports();
        for &(start, end) in &entry.tcb.allowed_io_ranges {
            if start <= end && end > 0 {
                for port in start..=end {
                    crate::arch::x86_64::tss::enable_io_port(port);
                }
            }
        }
        (entry.tcb.vspace_root, entry.tcb.kernel_stack_top)
    };

    // The outgoing TCB must already be in the SwitchingOut fence. Its context
    // and stack stay owned until the completion record is published.
    let (old_vspace, old_completion) = if old_idx == idle_idx {
        let vspace = THREADS[old_idx]
            .lock()
            .as_ref()
            .map(|entry| entry.tcb.vspace_root)
            .unwrap_or(PhysAddr::ZERO);
        (vspace, None)
    } else {
        let thread = THREADS[old_idx].lock();
        let Some(entry) = thread.as_ref() else {
            return None;
        };
        if entry.tcb.state != ThreadState::SwitchingOut {
            drop(thread);
            release_unentered_claim(new_idx, cpu);
            return None;
        }
        let Some(switch) = entry.tcb.switch_out else {
            drop(thread);
            release_unentered_claim(new_idx, cpu);
            return None;
        };
        (
            entry.tcb.vspace_root,
            Some(SwitchCompletion {
                identity: identity_of(entry, old_idx),
                epoch: switch.epoch,
            }),
        )
    };

    q.current = Some(new_idx);
    CONTEXT_SWITCHES.fetch_add(1, Ordering::Relaxed);
    crate::syscall::record_context_switch();

<<<<<<< HEAD
        // Check if the target thread has been migrated to another CPU in the window
        // between pick_next_inner and do_switch_inner.
        let migrated = {
            let new_entry = if new_idx == first {
                first_lock.as_ref()
            } else {
                second_lock.as_ref()
            };
            if let Some(entry) = new_entry {
                new_idx >= 4 && entry.tcb.assigned_cpu as usize != cpu
            } else {
                false
            }
        };

        if migrated {
            // Drop locks and switch to the idle thread instead.
            // Since the locks are ordered, dropping them avoids deadlocks.
            drop(second_lock);
            drop(first_lock);
            new_idx = cpu; // Switch to local idle thread
            continue;
        }

        {
            let new_entry = if new_idx == first {
                first_lock.as_mut()
            } else {
                second_lock.as_mut()
            };
            if let Some(entry) = new_entry {
                if entry.tcb.tlb_stale.swap(false, Ordering::Acquire)
                    // F-TLB-7: an armed-but-undrained deferred stale sweep
                    // for this thread's root also forces the flush -- the
                    // arm..drain window is closed at the dispatch consult.
                    || crate::mm::tlb::stale_sweep_pending_for(entry.tcb.vspace_root)
                {
                    force_tlb_flush = true;
                }
                entry.tcb.state = ThreadState::Running;
                entry.tcb.active_on_cpu = Some(cpu as u8);
                new_vspace = entry.tcb.vspace_root;
                new_kernel_stack = entry.tcb.kernel_stack_top;

                crate::arch::x86_64::tss::reset_io_ports();
                // a-sys-corr (F-SYS-1-5): ranges are Option — a
                // Some((0, 0)) port-0-only grant is a real grant the
                // old `end > 0` sentinel guard would have dropped.
                for &(start, end) in entry.tcb.allowed_io_ranges.iter().flatten() {
                    if start <= end {
                        for port in start..=end {
                            crate::arch::x86_64::tss::enable_io_port(port);
                        }
                    }
                }
            }
        }

        q.current = Some(new_idx);
        CONTEXT_SWITCHES.fetch_add(1, Ordering::Relaxed);
        crate::syscall::record_context_switch();

        let old_entry = if old_idx == first {
            first_lock.as_ref()
        } else {
            second_lock.as_ref()
        };
        // AUD-055 (PLAN-PHASE8 8.3): the outgoing thread's register save is
        // deferred to switch_to in execute_switch, but its state was already
        // published and it may already be visible in a ready or migration
        // mailbox queue. Mark the deferred save under the same locks (both
        // THREADS locks held, CORE_QUEUES held by the caller) so deletion can
        // never free the slot mid-save. The flag carries THIS cpu id: the
        // post-switch clear (clear_last_switched_out) only clears a flag it
        // owns, so a stale clear racing a later switch-out on another cpu
        // (migration) cannot reopen the window.
        {
            let old_entry_mut = if old_idx == first {
                first_lock.as_mut()
            } else {
                second_lock.as_mut()
            };
            if let Some(entry) = old_entry_mut {
                entry.tcb.switch_out_pending = Some(cpu as u8);
            }
        };

        // crate::serial_println!("[SWITCH DBG] cpu={}, old_idx={}, new_idx={}",
        //                        cpu, old_idx, new_idx);

        return Some(PendingSwitch {
            old_idx: Some(old_idx),
            new_idx,
            new_vspace,
            new_kernel_stack,
            force_tlb_flush,
        });
    }
=======
    Some(PendingSwitch {
        old_idx: Some(old_idx),
        new_idx,
        new_vspace,
        old_vspace,
        new_kernel_stack,
        force_tlb_flush,
        old_completion,
    })
>>>>>>> origin/solo-integration
}

/// F-SCHED-2 (w25-sched-idle): microseconds elapsed on timer ticks
/// that could not take this queue's lock. A failed tick still fired --
/// an armed interval elapsed -- but the fail path can neither charge
/// `local_ticks` nor update `q.last_programmed_delay` (both live under
/// the lock). The fired interval is carried here so the next held
/// tick charges real elapsed time; `arch::x86_64::last_oneshot_us`
/// (the shadow `set_oneshot` writes at every arm) names the interval
/// that fired.
static UNACCOUNTED_TICK_US: [AtomicU64; CORE_QUEUE_COUNT] =
    [const { AtomicU64::new(0) }; CORE_QUEUE_COUNT];

/// fix-w25-sched-smp (F-SCHED-7): per-CPU TSC watermark of the last
/// *charged* tick. The elapsed charge is now measured wall time between
/// IRQ deliveries -- the LAPIC-programmed interval is a floor, not the
/// measure -- so IRQ delivery latency lands inside `local_ticks`
/// instead of being silently dropped. A zero slot means "no prior
/// charge" and falls back to the programmed interval (the pre-heal
/// shape verbatim).
static LAST_TICK_TSC: [AtomicU64; CORE_QUEUE_COUNT] =
    [const { AtomicU64::new(0) }; CORE_QUEUE_COUNT];

/// fix-w25-sched-smp (F-SCHED-7): microseconds of the most recent
/// post-lock tail (timer drain + migration reaper + execute_switch)
/// that ran inside the NEXT armed interval. The next tick subtracts
/// this span from the budget charge of *its* `q.current` -- the tail
/// is charged to the thread it actually ran under (recorded at IRQ
/// time), not to whichever thread is current when the following tick
/// fires.
static LAST_TAIL_US: [AtomicU64; CORE_QUEUE_COUNT] =
    [const { AtomicU64::new(0) }; CORE_QUEUE_COUNT];

/// corr-w25-sched-nits (F-SCHED-15): the open tail window's start
/// TSC, published by `timer_tick` only on a pending-switch pass and
/// consumed inside `execute_switch` at the last IRQ-time point
/// (pre-`switch_to`). The reap sweep + switch machinery then land
/// INSIDE the measured tail -- charged to the outgoing thread --
/// instead of escaping into the next tick's `elapsed` under the NEW
/// incumbent's budget. `0` = no open window; every non-timer
/// `execute_switch` entry sees it and skips the close.
static TAIL_START_TSC: [AtomicU64; CORE_QUEUE_COUNT] =
    [const { AtomicU64::new(0) }; CORE_QUEUE_COUNT];

/// fix-w25-sched-smp (F-SCHED-7): resolved invariant-TSC frequency
/// used to turn `LAST_TICK_TSC` deltas into microseconds. `0` means
/// "not resolved yet"; `u64::MAX` means "no frequency source" (the
/// charge falls back to the armed shadow verbatim). The resolution
/// runs once; CPUID leaves are architectural and usable in IRQ
/// context.
static SCHED_TSC_HZ: AtomicU64 = AtomicU64::new(0);

/// fix-w25-sched-smp (F-SCHED-8): pull-IPI mailboxes (`PULL_REQUESTS`)
/// that could not accept an enqueue, or whose dequeued request could
/// not be serviced inside hardirq because the local queue was
/// contended. Every lost pull delivery is now counted -- the channel
/// is observable instead of silently dropping `let _ = enqueue(...)`.
pub static DROPPED_PULL_REQUESTS: AtomicU64 = AtomicU64::new(0);

fn sched_tsc_hz() -> u64 {
    let hz = SCHED_TSC_HZ.load(Ordering::Acquire);
    if hz != 0 {
        return if hz == u64::MAX { 0 } else { hz };
    }
    let resolved = crate::arch::x86_64::bootstrap_deadline::select_cpuid_frequency(
        &crate::arch::x86_64::bootstrap_deadline::HardwareCpuid,
    )
    .map(|selected| selected.frequency_hz)
    .unwrap_or(u64::MAX);
    SCHED_TSC_HZ.store(resolved, Ordering::Release);
    if resolved == u64::MAX {
        0
    } else {
        resolved
    }
}

#[inline]
fn tsc_ticks_to_us(delta: u64) -> u64 {
    let hz = sched_tsc_hz();
    if hz == 0 || delta == 0 {
        return 0;
    }
    delta / (hz / 1_000_000).max(1)
}

/// Periodic timer tick callback.
pub fn timer_tick(_tick: u64) {
    if !SCHEDULER_ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let cpu = crate::mm::tlb::current_cpu_index();
    if !placement::valid_cpu(cpu) {
        return;
    }

    let migration_epoch = MIGRATION_EPOCH
        .fetch_add(1, Ordering::AcqRel)
        .wrapping_add(1);

    let mut pending = None;
    // C1 (PLAN-PHASE7 7.4): IPC-timeout collection — filled by the
    // expired-timer loop under the queue lock, purged after it is
    // released (CAP_SPACE never under CORE_QUEUES).
    // sch-r1-corr (F-SCH-REV-1-6): the collect/defer tuples carry the
    // wait instance (`ipc_block_seq`) captured at mark time alongside
    // the object binding — a same-object re-block inside the deferral
    // window is a different wait the stale purge must refuse to cut.
    let mut ipc_timeouts: [(usize, Option<BlockedOn>, u64); 8] = [(0, None, 0); 8];
    let mut ipc_timeout_count = 0usize;
    // Deferred backlog plus this tick's expiries: pulled out of the queue
    // lock so the apply phase runs with no run-queue lock held.
    let mut purge_backlog: [(usize, Option<BlockedOn>, u64); MAX_DEFERRED_IPC_PURGE + 8] =
        [(0, None, 0); MAX_DEFERRED_IPC_PURGE + 8];
    let mut purge_backlog_len = 0usize;
    let mut tail_owner: Option<usize> = None;
    let mut tail_start_tsc: u64 = 0;
    if let Some(mut q) = CORE_QUEUES[cpu].try_lock() {
        // fix-w25-sched-smp (F-SCHED-7): charge MEASURED elapsed -- the
        // wall-time span since the last charged tick -- not the armed
        // `last_oneshot_us` shadow. IRQ delivery latency and re-arm
        // drift land inside the accounting instead of being dropped.
        // The measured delta covers every tick since the last charge
        // (failed arms included), so `carried` is subsumed on the
        // measured arm and only floors a degenerate delta / the first
        // tick before a watermark exists.
        let now = crate::arch::x86_64::bootstrap_deadline::read_ordered_tsc();
        let prev = LAST_TICK_TSC[cpu].swap(now, Ordering::AcqRel);
        let carried = UNACCOUNTED_TICK_US[cpu].swap(0, Ordering::AcqRel);
        let measured = tsc_ticks_to_us(now.saturating_sub(prev));
        let elapsed = if prev != 0 && measured != 0 {
            measured.max(carried)
        } else {
            crate::arch::x86_64::last_oneshot_us(cpu) + carried
        };
        q.local_ticks += elapsed;
        // IPC-FASE5: the BSP's `local_ticks` face is the published
        // scheduler clock — every ABI deadline (R15) is an instant on
        // it. Single writer (logical cpu 0) at the single mutation
        // point, so the mirror is `local_ticks` verbatim between ticks
        // and monotonic by construction.
        if cpu == 0 {
            crate::syscall::publish_sched_now_us(q.local_ticks);
        }

<<<<<<< HEAD
        // Awaken expired timers — F-20-1: extracted so the drain is
        // directly drivable by the bringup self-test.
        drain_expired_timer_events(&mut q, &mut ipc_timeouts, &mut ipc_timeout_count);

        let deferred = q.deferred_ipc_purge_len.min(purge_backlog.len());
        purge_backlog[..deferred].copy_from_slice(&q.deferred_ipc_purge[..deferred]);
        q.deferred_ipc_purge_len = 0;
        purge_backlog_len = deferred;
        for i in 0..ipc_timeout_count {
            if purge_backlog_len < purge_backlog.len() {
                purge_backlog[purge_backlog_len] = ipc_timeouts[i];
                purge_backlog_len += 1;
=======
        // Awaken expired timers
        //
        // C1 (PLAN-PHASE7 7.4): an expired event for an IPC-blocked
        // thread (BlockedOnSend/BlockedOnReceive) is an IPC TIMEOUT — the
        // thread is marked timed-out (the resumed handler returns the
        // typed error) and collected for the post-lock purge so a later
        // sender can never deliver into a gone waiter.
        while let Some(evt) = q.timer_queue.peek().copied() {
            if evt.deadline > q.local_ticks {
                break;
>>>>>>> origin/solo-integration
            }
            q.timer_queue.pop();
            let thread_idx = evt.thread_idx;
            if thread_idx >= MAX_THREADS {
                STALE_TCB_EVENTS.fetch_add(1, Ordering::Relaxed);
                continue;
            }

            let mut is_ipc_timeout = false;
            let mut enqueue_now = false;
            let mut identity = None;
            {
                let mut thread = THREADS[thread_idx].lock();
                let Some(entry) = thread.as_mut() else {
                    STALE_TCB_EVENTS.fetch_add(1, Ordering::Relaxed);
                    continue;
                };
                // Identity and deadline are the event's authority. A normal
                // wake clears the deadline; a reused slot has a new generation.
                if entry.tcb.generation != evt.generation
                    || entry.tcb.ipc_deadline != evt.deadline
                {
                    STALE_TCB_EVENTS.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                match entry.tcb.state {
                    ThreadState::BlockedOnSend | ThreadState::BlockedOnReceive => {
                        let delivery_won = match entry.tcb.state {
                            ThreadState::BlockedOnReceive => entry.tcb.pending_ipc.is_some(),
                            ThreadState::BlockedOnSend => entry.tcb.pending_send_error.is_some(),
                            _ => false,
                        };
                        if delivery_won {
                            // A completed delivery/error is the single result.
                            // Its wake path will publish Ready and enqueue.
                            entry.tcb.ipc_deadline = 0;
                        } else {
                            is_ipc_timeout = true;
                            entry.tcb.ipc_timed_out = true;
                            entry.tcb.ipc_deadline = 0;
                            if entry.tcb.active_on_cpu.is_some() {
                                entry.tcb.deferred_wake = true;
                                DEFERRED_WAKES.fetch_add(1, Ordering::Relaxed);
                            } else {
                                entry.tcb.state = ThreadState::Ready;
                                identity = Some(identity_of(entry, thread_idx));
                                enqueue_now = true;
                            }
                        }
                    }
                    ThreadState::SwitchingOut => {
                        let blocked_target = entry
                            .tcb
                            .switch_out
                            .map(|switch| {
                                matches!(
                                    switch.target,
                                    SwitchTarget::Blocked(ThreadState::BlockedOnSend)
                                        | SwitchTarget::Blocked(ThreadState::BlockedOnReceive)
                                )
                            })
                            .unwrap_or(false);
                        if blocked_target {
                            if entry
                                .tcb
                                .switch_out
                                .as_mut()
                                .map(lifetime::note_pending_wake)
                                .unwrap_or(false)
                            {
                                is_ipc_timeout = true;
                                entry.tcb.ipc_timed_out = true;
                                entry.tcb.ipc_deadline = 0;
                                DEFERRED_WAKES.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    }
                    ThreadState::Running => {
                        // Expired between arm_ipc_timeout and block_current.
                        // The subsequent block observes this and does not park.
                        entry.tcb.ipc_timed_out = true;
                        entry.tcb.ipc_deadline = 0;
                        is_ipc_timeout = true;
                    }
                    _ => {}
                }
            }
            if is_ipc_timeout && ipc_timeout_count < 8 {
                ipc_timeouts[ipc_timeout_count] = thread_idx;
                ipc_timeout_count += 1;
            }
            if enqueue_now {
                if let Some(identity) = identity {
                    let _ = push_ready_checked_inner(&mut q, cpu, thread_idx, identity);
                } else {
                    STALE_TCB_EVENTS.fetch_add(1, Ordering::Relaxed);
                }
            }
        }

        // fix-w25-sched-smp (F-SCHED-7): the incumbent's budget charge
        // excludes the previous IRQ's post-lock tail -- that span is
        // charged below to the thread it actually ran under, and
        // `tail_owner` snapshots the current that this tick's preempted
        // context was charged for.
        let prior_tail_us = LAST_TAIL_US[cpu].swap(0, Ordering::AcqRel);
        tail_owner = q.current;
        tail_start_tsc = now;
        pending = timer_tick_inner(&mut q, cpu, elapsed.saturating_sub(prior_tail_us));

        if pending.is_none() {
            schedule_next_timer(&mut q);
        }
    } else {
        let fired = crate::arch::x86_64::last_oneshot_us(cpu);
        UNACCOUNTED_TICK_US[cpu].fetch_add(fired, Ordering::AcqRel);
        // CRITICAL FIX: If we couldn't acquire the lock, we MUST re-arm the oneshot timer,
        // otherwise the scheduler on this core will permanently halt!
        use crate::arch::Timer;
        crate::arch::TimerImpl::set_oneshot(10); // Try again very soon (10us)

        // KV-U-1 (W4): the maintenance tail below must NOT run on a tick
        // that never held the queue. `rollback_expired_migrations` walks
        // MAX_THREADS slots taking BLOCKING THREADS locks (and a timed-out
        // entry then parks the IRQ on `CORE_QUEUES[source]`): in IRQ
        // context a contended acquisition deadlocks outright — the preempted
        // holder can only release after this IRQ returns — and even fully
        // uncontended the scan costs more than the 10us re-arm interval, so
        // the preempted holder of CORE_QUEUES starves before it can ever
        // release its lock (the debug boot wedge: BSP ~100% in timer_tick /
        // rollback_expired_migrations, local_ticks=0). A failed tick now
        // costs O(us): the holder always makes progress inside the re-arm
        // window, and the deferred sweep keeps its cadence on the next
        // successful tick. The per-tick collect/purge state is empty on
        // this path (ipc_timeout_count == purge_backlog_len == 0 and
        // pending == None), so nothing else is skipped.
        return;
    }

    // F-12 (PLAN-PHASE28 28.3) evidence: a typed IPC deadline actually
    // lapsed — the fired leg paired with IPC_TIMEOUT_ARMED in
    // arm_ipc_timeout. Printed post-queue-lock, before the purge.
    for i in 0..ipc_timeout_count {
        crate::serial_println!("[SCHED] IPC_TIMEOUT_FIRED idx={}", ipc_timeouts[i].0);
    }

    // C1 (PLAN-PHASE7 7.4): purge IPC-timed-out waiters from every
    // endpoint/notification wait queue with NO scheduler lock held
    // (CAP_SPACE must never be taken under a CORE_QUEUES lock — the same
    // law delete_thread follows). A later sender can then never deliver
    // into a waiter that already returned SYS_ERR_IPC_TIMEOUT.
    //
    // The purge is gated on CAP_SPACE being immediately free: a thread
    // descheduled inside a blocking IPC handler may still hold CAP_SPACE
    // (the syscall match-scrutinee guard), so a hard lock here would spin
    // forever on a holder that can only release after this IRQ returns.
    // When the lock is busy the waiter stays queued for a later tick —
    // pop-time revalidation already rejects stale waiters, so deferral
    // is safe.
    for i in 0..purge_backlog_len {
        let (idx, expected, expected_seq) = purge_backlog[i];
        // C2-D7 (feature `pi-inheritance`): a timed-out waiter's donation
        // ends in the same critical path — release its recorded edge before
        // the queue purge clears the queue-side bookkeeping.
        #[cfg(feature = "pi-inheritance")]
        pi_release_donation(idx);
        if crate::cap::space::CAP_SPACE.try_lock().is_some() {
            // CAP_SPACE was free on this CPU instants ago: no local holder
            // can appear while the IRQ handler runs, and a remote holder
            // always makes progress, so the internal lock() below is a
            // bounded spin rather than a deadlock.
            //
            // a-sch-corr (F-SCH-1-2a): the purge matches on identity —
            // `expected` is the `blocked_on` binding captured when the
            // timeout was marked. `purge_ipc_waiter` re-checks it and the
            // object's `remove_thread` splices the exact node, never
            // truncating siblings and never cutting a fresh re-block.
            // sch-r1-corr (F-SCH-REV-1-6): `expected_seq` is the
            // `ipc_block_seq` wait instance captured at the same mark —
            // a same-object re-block inside the deferral window refuses.
            crate::cap::space::purge_ipc_waiter(idx, expected, expected_seq);
        } else if let Some(mut q) = CORE_QUEUES[cpu].try_lock() {
            let dlen = q.deferred_ipc_purge_len;
            if dlen < MAX_DEFERRED_IPC_PURGE {
                q.deferred_ipc_purge[dlen] = (idx, expected, expected_seq);
                q.deferred_ipc_purge_len = dlen + 1;
            } else {
                // a-sch-corr: bound made visible — a dropped entry is
                // still recovered by the resumed thread's own consume
                // (`take_ipc_timeout` → `remove_thread_from_ipc_queues`).
                DROPPED_IPC_PURGES.fetch_add(1, Ordering::Relaxed);
                crate::serial_println!(
                    "[SCHED] IPC_PURGE_DROPPED idx={} backlog_full total={}",
                    idx,
                    DROPPED_IPC_PURGES.load(Ordering::Relaxed)
                );
            }
        } else {
            // CORE_QUEUES busy: the consume-side unlink still applies —
            // count the deferral so the bound stays visible.
            DROPPED_IPC_PURGES.fetch_add(1, Ordering::Relaxed);
            crate::serial_println!(
                "[SCHED] IPC_PURGE_DEFERRED_BUSY idx={} total={}",
                idx,
                DROPPED_IPC_PURGES.load(Ordering::Relaxed)
            );
        }
    }

    // Run outside a core-queue lock: timeout recovery may need to acquire the
    // source queue of any CPU, and must never nest unrelated run-queue locks.
    rollback_expired_migrations(migration_epoch);

    if let Some(pending) = pending {
        if tail_start_tsc != 0 {
            // corr-w25-sched-nits (F-SCHED-15): hand the open tail
            // window to the switch path -- `execute_switch` closes it
            // at the last IRQ-time point (pre-`switch_to`) and charges
            // the OUTGOING thread, so the reap sweep + switch
            // machinery can no longer escape the tail charge and land
            // in the next tick's `elapsed` under the NEW incumbent.
            TAIL_START_TSC[cpu].store(tail_start_tsc, Ordering::Release);
        }
        // corr-w25-sched-switch-reap (F-SCHED-11): this execute_switch
        // runs inside the timer-IRQ tail -- mark the window so the
        // reap sweep inside `clear_last_switched_out` defers its
        // blocking-lock work to a non-IRQ pass.
        IN_IRQ_SWITCH[cpu].store(true, Ordering::Release);
        execute_switch(pending);
        IN_IRQ_SWITCH[cpu].store(false, Ordering::Release);
    } else if tail_start_tsc != 0 {
        // fix-w25-sched-smp (F-SCHED-7): the post-lock tail above ran
        // inside the next armed interval. Charge its measured span to
        // the thread it ran under (the current the tick snapshotted at
        // the charge point) and publish it so the next tick's
        // incumbent budget excludes the overlap.
        let tail_us = tsc_ticks_to_us(
            crate::arch::x86_64::bootstrap_deadline::read_ordered_tsc()
                .saturating_sub(tail_start_tsc),
        );
        LAST_TAIL_US[cpu].store(tail_us, Ordering::Release);
        if let Some(idx) = tail_owner {
            if tail_us != 0 {
                if let Some(mut threads) = THREADS[idx].try_lock() {
                    if let Some(ref mut entry) = *threads {
                        entry.sched_ctx.tick_elapsed(tail_us);
                    }
                }
            }
        }
    }
}

pub fn schedule_next_timer(q: &mut CoreQueue) {
    use crate::arch::Timer;
    let mut delay: u64 = 0; // 0 means disabled (infinite)

    // Check thread budget
    if let Some(cur_idx) = q.current {
        if q.idle_idx.is_none() || cur_idx != q.idle_idx.unwrap() {
            // fix-w25-sched-smp (F-SCHED-4): the re-arm runs inside the
            // timer IRQ -- a contended incumbent is never spun on; the
            // delay falls to the timer-queue/idle-heartbeat arms.
            if let Some(threads) = THREADS[cur_idx].try_lock() {
                if let Some(ref entry) = *threads {
                    delay = entry.sched_ctx.remaining;
                }
            }
        }
    }

    // Check timer queue
    if let Some(evt) = q.timer_queue.peek() {
        let evt_delay = if evt.deadline > q.local_ticks {
            evt.deadline - q.local_ticks
        } else {
            1
        };

        if delay == 0 || evt_delay < delay {
            delay = evt_delay;
        }
    }

    // CRITICAL FIX: If we are idle but there are ready threads, schedule
    // an immediate tick to preempt the idle thread and run them.
    if delay == 0 && q.ready_count > 0 {
        delay = 1; // Fire ASAP (1 microsecond)
    }

    // IPC-FASE5: a fully-idle BSP never masks the LAPIC — the published
    // scheduler clock (`sched_now_us`) is the BSP `local_ticks` face and
    // would otherwise freeze while quiet, letting wall-clock drift past
    // armed ABI deadlines unbounded. The heartbeat bounds the lag.
    if delay == 0 && crate::mm::tlb::current_cpu_index() == 0 {
        delay = timer_rearm::IDLE_CLOCK_HEARTBEAT_US;
    }

    q.last_programmed_delay = delay;
    crate::arch::TimerImpl::set_oneshot(delay);
}

/// Drain expired timer events for one core queue.
///
/// C1 (PLAN-PHASE7 7.4): an expired event for an IPC-blocked
/// thread (BlockedOnSend/BlockedOnReceive) is an IPC TIMEOUT — the
/// thread is marked timed-out (the resumed handler returns the
/// typed error) and collected into `ipc_timeouts` for the post-lock
/// purge so a later sender can never deliver into a gone waiter.
///
/// F-20-1: only an event that actually transitioned the thread
/// Blocked→Ready may re-arm the ready queue. A stale TimerEvent
/// (IPC delivered before the deadline) names a Running/migrated/dead
/// thread — pushing it would ghost-enqueue a non-Ready thread
/// (SCHED-002 violation + cross-CPU prev/next corruption via the
/// unfiltered steal scan).
pub(crate) fn drain_expired_timer_events(
    q: &mut CoreQueue,
    ipc_timeouts: &mut [(usize, Option<BlockedOn>, u64); 8],
    ipc_timeout_count: &mut usize,
) {
    // a-fp-corr (F-FP-1-2): an event naming a thread that still
    // owns `q.current` is deferred, not drained — the consult every
    // sibling blocked-thread mutation carries (suspend :3188,
    // delete :4092). At most one live wait can match, so a single
    // deferred slot suffices; it is re-pushed after the loop.
    let mut deferred: Option<TimerEvent> = None;
    while let Some(evt) = q.timer_queue.peek() {
        if evt.deadline <= q.local_ticks {
            let thread_idx = evt.thread_idx;
            let evt_deadline = evt.deadline;
            let evt_wait_seq = evt.wait_seq;
            let evt_generation = evt.generation;
            q.timer_queue.pop();
            let mut is_ipc_timeout = false;
            // a-sch-corr (F-SCH-1-2a): the waiter's `blocked_on` binding
            // is captured at mark time — the deferred/queued purge must
            // name the exact object it intends to unlink, not merely the
            // thread's presence somewhere.
            let mut marked_blocked_on: Option<BlockedOn> = None;
            // sch-r1-corr (F-SCH-REV-1-6): the wait instance too — the
            // purge tuple must name the exact bind, not just the object.
            let mut marked_block_seq: u64 = 0;
            let priority = {
                // fix-w25-sched-smp (F-SCHED-4): the timer drain must
                // never spin on a TCB slot inside hardirq -- a contended
                // entry means the preempted context only releases it
                // after this IRQ returns. Re-push the event and defer
                // the rest of the drain to the next tick; the lapsed
                // deadline is unchanged.
                let Some(mut thread) = THREADS[thread_idx].try_lock() else {
                    let _ = q.timer_queue.push(TimerEvent {
                        deadline: evt_deadline,
                        thread_idx,
                        wait_seq: evt_wait_seq,
                        generation: evt_generation,
                    });
                    break;
                };
                match thread.as_mut() {
                    Some(entry) => {
                        match entry.tcb.state {
                            // The event must still name the wait that armed
                            // it: `ipc_deadline` is cleared on every resume,
                            // and `ipc_wait_seq` is re-stamped on every arm —
                            // an event left queued by a call that already
                            // completed can share the live wait's deadline
                            // (`local_ticks` is frozen between ticks) but
                            // never its sequence tag. A stale event must not
                            // poison an unrelated, unarmed, or re-armed block.
                            // corr-w25-timer-genkey (F-ISWR-2): the event must
                            // also still name the arming INCARNATION — a slot
                            // recycled and re-armed to the same
                            // (deadline, wait_seq) pair inside one tick is a
                            // different wait, and the dead owner's queued
                            // event must not mark it timed-out.
                            ThreadState::BlockedOnSend | ThreadState::BlockedOnReceive
                                if entry.tcb.ipc_deadline == evt_deadline
                                    && entry.tcb.ipc_wait_seq == evt_wait_seq
                                    && entry.tcb.generation == evt_generation =>
                            {
                                // a-fp-corr (F-FP-1-2): a blocked
                                // state published while the thread
                                // still owns its core's switch slot
                                // is inside its own arm->block
                                // window — marking `ipc_timed_out` +
                                // `Ready` and pushing it would
                                // ghost-enqueue a thread that is
                                // still running (the F-IPC-1-1
                                // window class the suspend/delete
                                // consults refuse). Defer the
                                // event: it re-fires once the thread
                                // actually parks, or dies unmatched
                                // once the wait's fields clear.
                                if q.current == Some(thread_idx) {
                                    deferred = Some(TimerEvent {
                                        deadline: evt_deadline,
                                        thread_idx,
                                        wait_seq: evt_wait_seq,
                                        generation: evt_generation,
                                    });
                                } else {
                                    is_ipc_timeout = true;
                                    marked_blocked_on = entry.tcb.blocked_on;
                                    marked_block_seq = entry.tcb.ipc_block_seq;
                                    entry.tcb.ipc_timed_out = true;
                                    entry.tcb.ipc_deadline = 0;
                                    entry.tcb.state = ThreadState::Ready;
                                }
                            }
                            _ => {}
                        }
                        entry.tcb.priority
                    }
                    None => 0,
                }
            };
            if is_ipc_timeout {
                if *ipc_timeout_count < 8 {
                    ipc_timeouts[*ipc_timeout_count] =
                        (thread_idx, marked_blocked_on, marked_block_seq);
                    *ipc_timeout_count += 1;
                } else {
                    // a-sch-corr: collect bound made visible — the
                    // consume-side unlink still recovers the waiter.
                    DROPPED_IPC_PURGES.fetch_add(1, Ordering::Relaxed);
                    crate::serial_println!(
                        "[SCHED] IPC_PURGE_DROPPED idx={} collect_full total={}",
                        thread_idx,
                        DROPPED_IPC_PURGES.load(Ordering::Relaxed)
                    );
                }
            }
            if is_ipc_timeout {
                push_ready_back_inner(q, priority as usize, thread_idx);
            }
        } else {
            break;
        }
    }
    if let Some(evt) = deferred {
        let _ = q.timer_queue.push(evt);
    }
}

/// Yield current timeslice.
pub fn yield_now() {
    let irq_was_enabled = disable_interrupts();
    let cpu = crate::mm::tlb::current_cpu_index();
    let pending = {
        let mut q = CORE_QUEUES[cpu].lock();
        reschedule_current_inner(&mut q, cpu)
    };
    if let Some(pending) = pending {
        execute_switch(pending);
    }
    restore_interrupts(irq_was_enabled);
}

/// fix-w25-sched-smp (F-SCHED-4): vector-250 preemption IPI arm --
/// never a blocking queue acquisition in hardirq. A contended queue
/// defers the reschedule to the next timer tick or drain point; the
/// preempted context is never spun on.
pub fn yield_now_from_ipi() {
    let cpu = crate::mm::tlb::current_cpu_index();
    let pending = match CORE_QUEUES[cpu].try_lock() {
        Some(mut q) => reschedule_current_inner(&mut q, cpu),
        None => None,
    };
    if let Some(pending) = pending {
        // corr-w25-sched-switch-reap (F-SCHED-11): this execute_switch
        // runs inside the vec250 yield-IPI hardirq arm -- same defer
        // discipline as the timer tail.
        IN_IRQ_SWITCH[cpu].store(true, Ordering::Release);
        execute_switch(pending);
        IN_IRQ_SWITCH[cpu].store(false, Ordering::Release);
    }
}

/// Block current thread.
pub fn block_current(state: ThreadState) {
    block_current_inner(state, None);
}

/// G-19-1 / R-20-1: `block_current` that skips the park when `flag` is
/// already set. The flag check rides the same `CORE_QUEUES`+`THREADS`
/// hold that publishes the blocked state — a producer that stores the
/// flag then calls `unblock_thread` can never slip between the check
/// and the mark, closing the check-then-block lost-wakeup window.
/// Returns whether the caller actually parked.
pub fn block_current_unless(
    flag: &core::sync::atomic::AtomicBool,
    state: ThreadState,
) -> bool {
    block_current_inner(state, Some(flag))
}

fn block_current_inner(
    state: ThreadState,
    unless: Option<&core::sync::atomic::AtomicBool>,
) -> bool {
    let irq_was_enabled = disable_interrupts();
    let cpu = crate::mm::tlb::current_cpu_index();
<<<<<<< HEAD
    let mut blocked = false;
    let pending = {
        let mut q = CORE_QUEUES[cpu].lock();
        if unless.is_some_and(|flag| flag.load(Ordering::Acquire)) {
            None
        } else if let Some(cur_idx) = q.current {
            let mut state_is_blocked = false;
            {
                let mut current_thread = THREADS[cur_idx].lock();
                if let Some(ref mut entry) = *current_thread {
                    let s = entry.tcb.state;
                    if s == ThreadState::Running
                        || s == ThreadState::BlockedOnSend
                        || s == ThreadState::BlockedOnReceive
                        || s == ThreadState::BlockedOnNotification
                        || s == ThreadState::BlockedOnException
                        || s == ThreadState::BlockedOnReclaim
                        || s == ThreadState::Faulted
                        || s == state
                    {
                        entry.tcb.state = state;
                        state_is_blocked = true;
                    } else if s == ThreadState::Suspended {
                        // a-ipc-corr (F-IPC-1-1): an external suspend mark
                        // that won the race with this block must be
                        // honored — refusing it left the thread running
                        // while marked, and overwriting it silently lost
                        // the mark. Park for real, preserving the mark:
                        // `q.current` is repointed by the switch, so a
                        // later resume enqueues a parked TCB, never a
                        // live one.
                        state_is_blocked = true;
=======
    let mut timeout_won = false;
    let pending = {
        let mut q = CORE_QUEUES[cpu].lock();
        if let Some(cur_idx) = q.current {
            let mut begin = false;
            {
                let mut current_thread = THREADS[cur_idx].lock();
                if let Some(ref mut entry) = *current_thread {
                    let is_ipc = matches!(
                        state,
                        ThreadState::BlockedOnSend | ThreadState::BlockedOnReceive
                    );
                    // A deadline may expire between arm_ipc_timeout and this
                    // call; the timer event is already gone. Do not block.
                    if is_ipc
                        && (entry.tcb.ipc_timed_out
                            || (entry.tcb.ipc_deadline != 0
                                && q.local_ticks >= entry.tcb.ipc_deadline))
                    {
                        entry.tcb.ipc_timed_out = true;
                        entry.tcb.ipc_deadline = 0;
                        timeout_won = true;
                        // The endpoint already published the wait state. The
                        // timeout is the single observable result, so undo the
                        // early publication and discard an unobservable
                        // pending delivery (caps deposited by a transfer stay
                        // per the C3 contract).
                        if entry.tcb.state.is_blocked() {
                            entry.tcb.state = ThreadState::Running;
                        }
                        entry.tcb.deferred_wake = false;
                        entry.tcb.pending_ipc = None;
                        entry.tcb.pending_send_error = None;
                    } else {
                        let target = match state {
                            s if s.is_blocked() => Some(SwitchTarget::Blocked(s)),
                            ThreadState::Suspended => Some(SwitchTarget::Suspended),
                            ThreadState::Inactive => Some(SwitchTarget::Inactive),
                            _ => None,
                        };
                        if let Some(target) = target {
                            if begin_switch_out_locked(entry, cur_idx, cpu, target).is_ok() {
                                begin = true;
                                if entry.tcb.deferred_wake {
                                    if let Some(switch) = entry.tcb.switch_out.as_mut() {
                                        if lifetime::note_pending_wake(switch) {
                                            DEFERRED_WAKES.fetch_add(1, Ordering::Relaxed);
                                        }
                                    }
                                    entry.tcb.deferred_wake = false;
                                }
                            }
                        }
>>>>>>> origin/solo-integration
                    }
                }
            }
            if begin {
                let next_idx = claim_next_inner(&mut q, cpu);
                do_switch_inner(&mut q, cpu, cur_idx, next_idx)
            } else {
                None
            }
        } else {
            None
        }
    };
    if let Some(pending) = pending {
        execute_switch(pending);
        blocked = true;
    }
    restore_interrupts(irq_was_enabled);
<<<<<<< HEAD
    blocked
}

/// F-12 (PLAN-PHASE28 28.3): the sole `timer_queue` enqueue path.
/// `schedule_next_timer` programs the LAPIC oneshot only on scheduler
/// passes (tick, switch, start); a push that lands while the hardware is
/// masked, or that installs a head earlier than the armed instant, must
/// re-program it here, under the caller's queue lock — no later pass is
/// guaranteed before this CPU halts, and a stranded head deadline can
/// never lapse. A push behind the armed instant is left alone: the
/// pending IRQ fires first and the tick re-arms. Pop is safe unaided —
/// `drain_expired_timer_events` runs only inside `timer_tick`, which
/// always re-arms through `schedule_next_timer` or the switch it
/// produces.
pub(crate) fn push_timer_event(q: &mut CoreQueue, event: TimerEvent) -> Result<(), TimerEvent> {
    use crate::arch::Timer;
    if q.timer_queue.push(event).is_err() {
        // 28.8 (28-rev F-3): the queue's stale occupants — events left
        // behind by waits that already resolved by delivery — can never
        // fire (the drain's deadline+wait_seq gate rejects them) but
        // hold a slot until their deadline lapses. Reclaim them before
        // reporting saturation: full must mean MAX_TIMERS *live* arms,
        // not accumulated garbage, or a busy IPC loop would wedge every
        // later armed wait.
        evict_stale_timer_events(q);
        q.timer_queue.push(event)?;
    }
    if let Some(head) = q.timer_queue.peek() {
        if timer_rearm::head_needs_oneshot(head.deadline, q.local_ticks, q.last_programmed_delay) {
            let delay = timer_rearm::head_delay(head.deadline, q.local_ticks);
            q.last_programmed_delay = delay;
            crate::arch::TimerImpl::set_oneshot(delay);
        }
    }
    Ok(())
}

/// 28.8 (28-rev F-3): an armed event is live only while it still names
/// its wait — the thread is IPC-blocked and its stamped
/// (deadline, wait_seq) pair matches what `arm_ipc_timeout` recorded.
/// A wait resolved by delivery clears `ipc_deadline` on resume and
/// re-arms stamp a new pair; the queued event is then a stale occupant
/// the drain would reject at expiry.
fn timer_event_live(evt: &TimerEvent) -> bool {
    let thread = THREADS[evt.thread_idx].lock();
    match thread.as_ref() {
        Some(entry) => matches!(
            entry.tcb.state,
            ThreadState::BlockedOnSend | ThreadState::BlockedOnReceive
        ) && entry.tcb.ipc_deadline == evt.deadline
            && entry.tcb.ipc_wait_seq == evt.wait_seq
            && entry.tcb.generation == evt.generation,
        None => false,
    }
}

/// 28.8 (28-rev F-3): drop every stale occupant in `q.timer_queue`,
/// keeping only events that still name a live armed wait. Runs under
/// the caller's CORE_QUEUES hold; THREADS locks nest under it in the
/// same order `drain_expired_timer_events` already establishes.
fn evict_stale_timer_events(q: &mut CoreQueue) {
    let mut rebuilt: BinaryHeap<TimerEvent, Max, MAX_TIMERS> = BinaryHeap::new();
    for evt in q.timer_queue.iter() {
        if timer_event_live(evt) {
            let _ = rebuilt.push(*evt);
        }
    }
    q.timer_queue = rebuilt;
=======
    let _ = timeout_won;
>>>>>>> origin/solo-integration
}

/// C1 (PLAN-PHASE7 7.4): arm the current thread's IPC-block timeout.
/// Called by a blocking IPC handler BEFORE block_current when the caller
/// supplied a non-zero R15 deadline (microseconds). Records the absolute
/// deadline in the owning core's local-tick domain and enqueues the
/// timer-queue wake. The timer infrastructure existed but had NO user —
/// this is its first.
///
/// IPC-FASE5: R15 is an ABSOLUTE instant on the published scheduler
/// clock (`TelemetryData.sched_now_us`, the BSP `local_ticks` face),
/// not a relative budget. The arm converts it to the remaining µs
/// against that clock and shifts it into this core's `local_ticks`
/// domain — epochs never compare, rates are equal. A deadline already
/// reached (`deadline <= now`) never queues: `ipc_timed_out` is marked
/// and the caller's consume returns `SYS_ERR_IPC_TIMEOUT` on the same
/// syscall — `IPC_TIMEOUT_LAPSED` is that leg's evidence, the same
/// failure shape `IPC_TIMEOUT_REFUSED` already carried.
///
/// F-12 (PLAN-PHASE28 28.3): the push goes through `push_timer_event`,
/// so an armed deadline re-programs the oneshot even when no scheduler
/// pass follows. IPC_TIMEOUT_ARMED is the armed leg of the lapse
/// evidence; the fired leg (IPC_TIMEOUT_FIRED) is emitted by
/// `timer_tick` when the drain collects the lapsed waiter.
///
/// 28.8 (28-rev F-3): a `timer_queue` push that fails after the
/// stale-occupant eviction (see `push_timer_event`) refuses loudly —
/// `IPC_TIMEOUT_REFUSED` is emitted and the caller gets `false`. A
/// refused arm means >MAX_TIMERS waits are genuinely armed on this core:
/// the requested bounded wait cannot be honored, so the caller must NOT
/// enter the block (it would be an unbounded, unobservable wait) and
/// instead takes the typed SYS_ERR_IPC_TIMEOUT path — the same failure
/// shape as a lapsed deadline. The thread is pre-marked `ipc_timed_out`
/// so the caller's consume runs the same leftover-clear as a real
/// timeout resume.
/// Callers treat `true` as armed-or-unneeded (r15 == 0 never reaches
/// here; no current thread means no wait exists to bound).
///
/// 39.8 (PLAN-PHASE39 39.8(i) — the `IPC_TIMEOUT_ARMED` disposition,
/// TRACK-U disp.4 / the U4 carry owned verbatim by this phase): the
/// armed line is emitted ONCE PER DOOR at the IPC door's own
/// boundary — the first armed wait a domain takes through a given IPC
/// door prints the attributed line; repeat arms through the same door
/// stay silent (a debug-output throttle, not mechanism — under TCG
/// IPC the un-attributed flood drowned COM1 and a throttled survivor
/// carried no context). The tag is named-honest: the domain's NAME
/// lives in init's proc table — unreachable from the scheduler
/// without a SYS_DEBUG_* door (R-U-6) — so the line carries the
/// context the kernel does have verbatim: `door`/`ep` resolved at the
/// door boundary by the syscall dispatcher, and `domain=<vspace-root>`
/// — the arming thread's VSpace root, the kernel-side domain
/// identity. A recycled vspace root aliases to the same tag — the
/// dedup is a throttle heuristic, never an identity claim.
/// `IPC_TIMEOUT_REFUSED` stays per-event — a refused arm is evidence,
/// never throttle-eligible repetition.
static IPC_ARMED_DOORS: Mutex<[Option<(u64, &'static str)>; 128]> =
    Mutex::new([const { None }; 128]);

pub fn arm_ipc_timeout(deadline_us: u64, door: &'static str, ep: u64) -> bool {
    let cpu = crate::mm::tlb::current_cpu_index();
    let Some(idx) = current_thread_idx() else { return true };
    // KV-U-1 (W4): the push below can re-program the LAPIC oneshot
    // (`push_timer_event` -> `set_oneshot`) while `q` is held — the same
    // arm-under-lock window `start()` carried. If this syscall runs at
    // IF=1 an armed tick can preempt mid-hold and storm against the
    // still-held queue, so the hold is IRQ-atomic like every other
    // lock-held arm site.
    let irq_was_enabled = disable_interrupts();
    let mut q = CORE_QUEUES[cpu].lock();
<<<<<<< HEAD
    let now_us = crate::syscall::sched_now_us();
    let Some(remaining_us) = timer_rearm::deadline_remaining(deadline_us, now_us) else {
        // IPC-FASE5: the ABI deadline already lapsed — the wait would be
        // born expired. Same refuse shape as a saturated queue: mark
        // timed-out so the caller's consume clears IPC leftovers and
        // returns the typed error. The door op already parked the caller
        // and linked its wait -- the consume unlinks it and reverts the
        // stamped state (F-IPC5-REV-2).
        let vspace = if let Some(entry) = THREADS[idx].lock().as_mut() {
            entry.tcb.ipc_timed_out = true;
            entry.tcb.vspace_root
        } else {
            PhysAddr::ZERO
        };
        drop(q);
        restore_interrupts(irq_was_enabled);
        crate::serial_println!(
            "[SCHED] IPC_TIMEOUT_LAPSED idx={} deadline={} now={} door={} ep={} domain={:#x}",
            idx,
            deadline_us,
            now_us,
            door,
            ep,
            vspace.as_u64()
        );
        return false;
    };
    let deadline = q.local_ticks.saturating_add(remaining_us);
    let wait_seq = q.next_wait_seq;
    q.next_wait_seq = q.next_wait_seq.wrapping_add(1);
    // corr-w25-timer-genkey (F-ISWR-2): the event pins the arming
    // incarnation, not just the slot index — the generation is read
    // under the same THREADS consult the stamping below uses. It is
    // released before `push_timer_event`, whose stale-eviction sweep
    // takes sibling THREADS holds.
    let generation = THREADS[idx]
        .lock()
        .as_ref()
        .map(|entry| entry.tcb.generation)
        .unwrap_or(0);
    let pushed = push_timer_event(&mut q, TimerEvent {
        deadline,
        thread_idx: idx,
        wait_seq,
        generation,
    })
    .is_ok();
    let vspace = if let Some(entry) = THREADS[idx].lock().as_mut() {
        if pushed {
            entry.tcb.ipc_deadline = deadline;
            entry.tcb.ipc_wait_seq = wait_seq;
            entry.tcb.ipc_timed_out = false;
        } else {
            // The wait can never lapse — mark it timed-out so the
            // caller's resume check reports the typed error and clears
            // IPC leftovers exactly as a drained deadline would.
            entry.tcb.ipc_timed_out = true;
=======
    let deadline = q.local_ticks.saturating_add(timeout_us);
    let generation = {
        let mut thread = THREADS[idx].lock();
        match thread.as_mut() {
            Some(entry) if entry.tcb.state == ThreadState::Running => {
                entry.tcb.ipc_deadline = deadline;
                entry.tcb.ipc_timed_out = false;
                entry.tcb.generation
            }
            _ => return,
        }
    };
    if q
        .timer_queue
        .push(TimerEvent {
            deadline,
            thread_idx: idx,
            generation,
        })
        .is_err()
    {
        // No timer slot: fail closed with an immediate typed timeout instead
        // of parking forever.
        if let Some(entry) = THREADS[idx].lock().as_mut() {
            if entry.tcb.generation == generation {
                entry.tcb.ipc_deadline = 0;
                entry.tcb.ipc_timed_out = true;
            }
>>>>>>> origin/solo-integration
        }
        entry.tcb.vspace_root
    } else {
        PhysAddr::ZERO
    };
    drop(q);
    restore_interrupts(irq_was_enabled);
    if pushed {
        let emit = {
            let mut seen = IPC_ARMED_DOORS.lock();
            let key = (vspace.as_u64(), door);
            if seen.iter().flatten().any(|s| *s == key) {
                false
            } else {
                // A full table fails verbose — the bound throttles
                // repeats, it never silences a door it cannot record.
                if let Some(slot) = seen.iter_mut().find(|s| s.is_none()) {
                    *slot = Some(key);
                }
                true
            }
        };
        if emit {
            crate::serial_println!(
                "[SCHED] IPC_TIMEOUT_ARMED idx={} deadline={} door={} ep={} domain={:#x}",
                idx,
                deadline,
                door,
                ep,
                vspace.as_u64()
            );
        }
    } else {
        crate::serial_println!(
            "[SCHED] IPC_TIMEOUT_REFUSED idx={} deadline={} door={} ep={} domain={:#x}",
            idx,
            deadline,
            door,
            ep,
            vspace.as_u64()
        );
    }
    pushed
}

/// C1: consume the timed-out flag from the resumed handler. True means the
/// wake was the deadline, not a message: the caller must return
/// SYS_ERR_IPC_TIMEOUT. Also clears the deadline (a normal wake leaves a
/// stale entry in the timer queue; the expired-loop ignores threads that
/// are no longer IPC-blocked).
///
/// F-20-8: a timed-out waiter must not carry IPC leftovers into its next
/// operation — `pending_ipc` deposited by a peer racing the deadline would
/// be consumed by the NEXT recv, and a stale `reply_thread` would leave a
/// dangling reply chain. Consume-and-clear both on the timeout resume.
pub fn take_ipc_timeout() -> bool {
    let Some(idx) = current_thread_idx() else { return false };
    let mut timed_out = false;
    if let Some(entry) = THREADS[idx].lock().as_mut() {
        timed_out = entry.tcb.ipc_timed_out;
        entry.tcb.ipc_timed_out = false;
        entry.tcb.ipc_deadline = 0;
        if timed_out {
            // F-20-8: only on a real timeout — a normal wake's delivered
            // pending_ipc must survive until the resume path consumes it.
            entry.tcb.pending_ipc = None;
            entry.tcb.reply_thread = None;
            entry.tcb.pending_send_error = None;
            // F-20-6: the wake flags are mutually exclusive — a timeout
            // consume clears a racing destroy flag so a later resume can
            // never report a stale destroyed error.
            entry.tcb.ipc_object_destroyed = false;
            // a-ipc-corr (F-IPC-1-10): same symmetric clear for a racing
            // suspend-armed cancel — the classes are mutually exclusive,
            // enforce it in code at every consume.
            entry.tcb.ipc_wait_cancelled = false;
            // IPC-FASE3: and a racing reply-loss arm.
            entry.tcb.ipc_reply_lost = false;
            // IPC-FASE4: and a racing bound-signal delivery — the error
            // wake wins; the word residue dies with the wait.
            entry.tcb.ipc_notified = false;
            entry.tcb.notification_bits = 0;
            // IPC-FASE5-corr (F-IPC5-REV-2): a never-armed LAPSED (or
            // queue-full) bail still carries the BlockedOn{Send,Receive}
            // stamp the door op wrote before the arm gate. Revert it to
            // Running so reschedule_current_inner's `state == Running`
            // gate re-enqueues the caller at the next yield. Gated to
            // the parked-state residue -- a truly-fired wait is already
            // Running on its own frame.
            if matches!(
                entry.tcb.state,
                ThreadState::BlockedOnSend | ThreadState::BlockedOnReceive
            ) {
                entry.tcb.state = ThreadState::Running;
            }
        }
    }
    if timed_out {
        // a-sch-corr (F-SCH-1-2a): unlink the timed-out waiter's stale
        // queue links by object identity. The mark-side purge may have
        // been deferred past the 16-slot backlog or dropped while
        // CAP_SPACE was busy, leaving the node physically linked — a
        // later push would splice its live `prev/next_blocked` over the
        // queue and truncate the siblings. The consume runs on the
        // resumed caller's own frame, where CAP_SPACE is free and the
        // links are still honest.
        // IPC-FASE5-corr (F-IPC5-REV-2): a never-armed wait's donation
        // edge ends in the same critical path -- release it before the
        // queue purge clears the queue-side bookkeeping, the mark-side
        // purge's own release-before-purge order.
        #[cfg(feature = "pi-inheritance")]
        pi_release_donation(idx);
        crate::cap::space::remove_thread_from_ipc_queues(idx);
    }
    timed_out
}

<<<<<<< HEAD
/// F-20-6: consume the object-destroyed wake flag from the resumed
/// handler. True means the wait ended because its endpoint/notification
/// was destroyed — the caller must return SYS_ERR_OBJECT_DESTROYED.
/// Clears the same leftovers a timeout does (the wake classes are
/// mutually exclusive; whichever consumes first wins).
pub fn take_ipc_object_destroyed() -> bool {
    let Some(idx) = current_thread_idx() else { return false };
    let destroyed = if let Some(entry) = THREADS[idx].lock().as_mut() {
        let destroyed = entry.tcb.ipc_object_destroyed;
        if destroyed {
            entry.tcb.ipc_object_destroyed = false;
            entry.tcb.ipc_timed_out = false;
            entry.tcb.ipc_deadline = 0;
            entry.tcb.pending_ipc = None;
            entry.tcb.reply_thread = None;
            entry.tcb.pending_send_error = None;
            // a-ipc-corr (F-IPC-1-10): the wake classes are mutually
            // exclusive — a destroy consume clears a racing
            // suspend-armed cancel symmetric with the sibling consumes.
            entry.tcb.ipc_wait_cancelled = false;
            // IPC-FASE3: and a racing reply-loss arm.
            entry.tcb.ipc_reply_lost = false;
            // IPC-FASE4: and a racing bound-signal delivery.
            entry.tcb.ipc_notified = false;
            entry.tcb.notification_bits = 0;
        }
        destroyed
    } else {
        false
    };
    if destroyed {
        // a-sch-corr (F-SCH-1-2a): same identity-gated unlink as the
        // timeout consume — any stale leftover links die here, not at a
        // later push.
        crate::cap::space::remove_thread_from_ipc_queues(idx);
    }
    destroyed
}

/// a-sch-corr (A-SCH-1-1): consume the suspended-IPC cancel flag. True
/// means the wait ended because `suspend_thread` cancelled it — the
/// caller returns the typed SYS_ERR_IPC_CANCELLED instead of an
/// ambiguous success-shaped return. Clears the same leftovers the other
/// wake consumes do (the classes are mutually exclusive).
pub fn take_ipc_wait_cancelled() -> bool {
    let Some(idx) = current_thread_idx() else { return false };
    let cancelled = if let Some(entry) = THREADS[idx].lock().as_mut() {
        let cancelled = entry.tcb.ipc_wait_cancelled;
        if cancelled {
            // sch-r1-corr (F-SCH-REV-1-4): a committed install outranks
            // the cancel flag — `pending_ipc`/`reply_thread` mean a
            // commit-shaped path already resolved the wait (deposit
            // side included), so cancelling here would clear a
            // committed delivery while its caps stay installed.
            // Consume the stale flag and let the payload stand.
            // IPC-FASE4: `ipc_notified` is commit evidence too — a
            // bound-signal delivery already resolved the wait.
            if entry.tcb.pending_ipc.is_some()
                || entry.tcb.reply_thread.is_some()
                || entry.tcb.ipc_notified
            {
                entry.tcb.ipc_wait_cancelled = false;
                return false;
            }
            entry.tcb.ipc_wait_cancelled = false;
            entry.tcb.ipc_timed_out = false;
            entry.tcb.ipc_deadline = 0;
            entry.tcb.pending_ipc = None;
            entry.tcb.reply_thread = None;
            entry.tcb.pending_send_error = None;
            // a-ipc-corr (F-IPC-1-10): the wake classes are mutually
            // exclusive — a cancel consume clears a racing destroy flag
            // symmetric with the sibling consumes.
            entry.tcb.ipc_object_destroyed = false;
            // IPC-FASE3: and a racing reply-loss arm.
            entry.tcb.ipc_reply_lost = false;
            // IPC-FASE4: and a racing bound-signal delivery.
            entry.tcb.ipc_notified = false;
            entry.tcb.notification_bits = 0;
        }
        cancelled
    } else {
        false
    };
    if cancelled {
        // a-ipc-corr (F-IPC-1-8): the same identity-gated unlink the
        // sibling wake consumes carry — a cancelled-while-linked node's
        // stale queue links die here (a suspended wait left linked
        // would ghost-pop a spurious peer wake), not at a later push.
        crate::cap::space::remove_thread_from_ipc_queues(idx);
    }
    cancelled
}

/// IPC-FASE3: consume the reply-loss wake flag. True means the server
/// this thread was reply-waiting on died, was suspended, or had its
/// reply channel torn down before committing a reply — the caller
/// returns the typed SYS_ERR_IPC_REPLY_LOST. Clears the same leftovers
/// the sibling wake consumes do (the classes are mutually exclusive);
/// `reply_thread` is already None by arm time (the sweep consumes it),
/// but the clear stays symmetric.
pub fn take_ipc_reply_lost() -> bool {
    let Some(idx) = current_thread_idx() else { return false };
    let lost = if let Some(entry) = THREADS[idx].lock().as_mut() {
        let lost = entry.tcb.ipc_reply_lost;
        if lost {
            entry.tcb.ipc_reply_lost = false;
            entry.tcb.ipc_timed_out = false;
            entry.tcb.ipc_deadline = 0;
            entry.tcb.pending_ipc = None;
            entry.tcb.reply_thread = None;
            entry.tcb.pending_send_error = None;
            entry.tcb.ipc_object_destroyed = false;
            entry.tcb.ipc_wait_cancelled = false;
            // IPC-FASE4: and a racing bound-signal delivery.
            entry.tcb.ipc_notified = false;
            entry.tcb.notification_bits = 0;
        }
        lost
    } else {
        false
    };
    if lost {
        // a-sch-corr (F-SCH-1-2a): the identity-gated unlink backstop —
        // the reply wait is queue-less but a stale sibling wait's links
        // die here, not at a later push.
        crate::cap::space::remove_thread_from_ipc_queues(idx);
    }
    lost
}

/// IPC-FASE4: consume the bound-signal wake flag. `Some(word)` means
/// the resumed RECV was woken by a signal on its bound notification —
/// report the signal class (`out_sender_tid = u64::MAX`), not a
/// message. Like `pending_ipc` it is a *delivery*, not an error
/// class: it sits outside the error-consume mutual exclusion (each
/// error consume also clears it), and a consult armed it only on a
/// wait this same syscall resumed from.
pub fn take_ipc_notified() -> Option<u64> {
    let idx = current_thread_idx()?;
    if let Some(entry) = THREADS[idx].lock().as_mut() {
        if !entry.tcb.ipc_notified {
            return None;
        }
        entry.tcb.ipc_notified = false;
        let word = entry.tcb.notification_bits;
        entry.tcb.notification_bits = 0;
        Some(word)
    } else {
        None
    }
}

/// IPC-FASE3: arm the reply-loss wake on every client reply-waiting on
/// `server_idx` and clear the server's own `reply_owed` — the reply
/// channel (suspend, delete, PROCESS_EXIT mark, fault-reply teardown)
/// is dying, so the debt resolves to the typed SYS_ERR_IPC_REPLY_LOST
/// rather than a wait forever. Callers run this post-hold (no CQ or
/// THREADS slot held): it takes each THREADS[i] slot separately and
/// `unblock_thread` re-takes the core queue itself.
///
/// Ordering mirrors `wake_with_object_destroyed`: the flag is armed and
/// `reply_thread` consumed inside the slot hold BEFORE the unblock, so
/// a cross-CPU schedule never observes a bare wake. `unblock_thread` is
/// a no-op on a thread that left `BlockedOn*` meanwhile (e.g. a
/// suspended client parks its consume until resume — the armed flag
/// still resolves its next resume step; the flag is cleared by its own
/// consume or a sibling consume, never observed stale on a later wait).
pub fn wake_reply_waiters_of(server_idx: usize) {
    // w25-ipc-signal-gen (F-TCB-DEEP-1): the deferred wake names
    // (idx, generation) pairs captured inside the slot hold -- the
    // post-hold unblock revalidates the same incarnation in-lock,
    // so a slot freed and reincarnated between mark and wake never
    // inherits the stale wake.
    let mut woken: heapless::Vec<(usize, u64), MAX_THREADS> = heapless::Vec::new();
    for (idx, slot) in THREADS.iter().enumerate() {
        let mut thread = slot.lock();
        let Some(entry) = thread.as_mut() else { continue };
        if idx == server_idx {
            // The channel's own debt record dies with it — the clients
            // (if any) wake below; this side is just cleanup.
            entry.tcb.reply_owed = None;
            continue;
        }
        let t = &mut entry.tcb;
        // A reply-waiter is either live `BlockedOnReceive` (the
        // queue-less reply wait) or `Suspended` — suspend preserves
        // `reply_thread`, so the loss arm still has to land; the
        // suspended client resolves it at its next resume step.
        // `unblock_thread` is a no-op on the suspended arm.
        if t.reply_thread == Some(server_idx)
            && !t.dying
            && matches!(
                t.state,
                ThreadState::BlockedOnReceive | ThreadState::Suspended
            )
        {
            t.ipc_reply_lost = true;
            t.reply_thread = None;
            // a-sch-corr (F-SCH-1-3): the wait resolved — disarm its
            // armed deadline under the same hold so a queued TimerEvent
            // cannot later mark a timeout on a resolved wait.
            t.ipc_deadline = 0;
            if t.state == ThreadState::BlockedOnReceive {
                let _ = woken.push((idx, t.generation));
            }
        }
    }
    for (idx, generation) in woken {
        unblock_thread_if_generation(idx, generation);
    }
}

/// F-20-6: wake one waiter whose endpoint/notification is being
/// destroyed. The destroyed flag is set BEFORE the unblock so a
/// cross-CPU schedule can never observe a bare wake.
/// F-EXP-REV-2: the drain captured the waiter's generation at pop —
/// flag + unblock only while the slot still holds that instance. A
/// recycled slot is a different thread and must never inherit a
/// destroy wake (the T4c commit's generation discipline, applied to
/// the destroy leg).
pub fn wake_with_object_destroyed(thread_idx: usize, generation: u64) {
    // a-sch-corr (F-SCH-1-3): the woken waiter's wait ended — disarm its
    // armed deadline under the same hold so a queued TimerEvent cannot
    // later mark a timeout on a wait that already resolved.
    let matched = with_tcb_mut(thread_idx, |tcb| {
        if tcb.generation == generation {
            tcb.ipc_object_destroyed = true;
            tcb.ipc_deadline = 0;
            true
        } else {
            false
        }
    });
    if matched == Some(true) {
        // w25-ipc-signal-gen (F-IPC-1): same deferred-wake class --
        // the wake still validates the incarnation in-lock.
        unblock_thread_if_generation(thread_idx, generation);
    }
}

/// F-20-8: atomic recheck+commit of a pending IPC payload.
///
/// The T4c revalidation and the deposit run in earlier, separate holds —
/// the popped peer can expire (ipc_timed_out / Blocked→Ready) inside that
/// window. Committing anyway would install a `pending_ipc` the timed-out
/// peer's NEXT recv would consume as a ghost, and leave the sender's
/// `reply_thread` dangling. Revalidate generation, expected blocked state,
/// and not-timed-out under the SAME `THREADS` hold that stores the
/// payload: a committed pending_ipc always names a live waiter.
pub fn commit_pending_ipc(
    thread_idx: usize,
    generation: u64,
    expected_state: ThreadState,
    pending: crate::sched::tcb::PendingIpc,
) -> bool {
    match THREADS[thread_idx].lock().as_mut() {
        Some(entry)
            if entry.tcb.generation == generation
                && entry.tcb.state == expected_state
                && !entry.tcb.ipc_timed_out =>
        {
            entry.tcb.set_pending_ipc(pending);
            // a-sch-corr (F-SCH-1-3): the wait ended at commit —
            // disarm the deadline so the drain cannot mark a timeout
            // on a delivery that already committed.
            entry.tcb.ipc_deadline = 0;
            true
        }
        _ => false,
    }
}

/// F-20-8: same atomic recheck for the reply-link commit — set
/// `reply_thread` (and optionally a new blocked state) on a popped peer
/// only if it is still the same live waiter the T4c check validated.
pub fn commit_reply_link(
    thread_idx: usize,
    generation: u64,
    expected_state: ThreadState,
    reply_to: usize,
    new_state: Option<ThreadState>,
) -> bool {
    match THREADS[thread_idx].lock().as_mut() {
        Some(entry)
            if entry.tcb.generation == generation
                && entry.tcb.state == expected_state
                && !entry.tcb.ipc_timed_out =>
        {
            entry.tcb.reply_thread = Some(reply_to);
            if let Some(state) = new_state {
                entry.tcb.state = state;
            }
            // a-sch-corr (F-SCH-1-3): this wait resolved at commit —
            // disarm its deadline under the same hold.
            entry.tcb.ipc_deadline = 0;
            true
        }
        _ => false,
    }
}

/// Unblock a thread.
pub fn unblock_thread(thread_idx: usize) {
    unblock_thread_inner(thread_idx, None);
}

/// w25-ipc-signal-gen (F-TCB-DEEP-1 / F-IPC-1): generation-checked
/// unblock -- a deferred wake names ONE incarnation. The
/// generation is re-verified inside the same `THREADS` hold that
/// flips the state to `Ready` (a pre-check outside would only
/// move the TOCTOU): a slot freed by `delete_thread` and
/// reincarnated between the deferred mark and this wake never
/// inherits the stale wake.
pub fn unblock_thread_if_generation(thread_idx: usize, generation: u64) {
    unblock_thread_inner(thread_idx, Some(generation));
}

/// w25-sys2-atomicity (F-SYS2-5): stamp-checked unblock -- the
/// refused-sender sweep dequeues by index and carries no
/// generation, so the wake pins the per-incarnation
/// `pending_send_error` stamp the sweep itself installed
/// instead. The stamp is re-verified inside the same `THREADS`
/// hold that flips the state to `Ready`: a slot recycled
/// between the sweep's dequeue and this wake carries a
/// different stamp (or none) and the stale wake drops.
pub fn unblock_thread_if_pending_send_error(thread_idx: usize, expected_error: u64) {
    unblock_thread_inner_pred(thread_idx, None, move |tcb| {
        tcb.pending_send_error == Some(expected_error)
    });
}

fn unblock_thread_inner(thread_idx: usize, expected_generation: Option<u64>) {
    unblock_thread_inner_pred(thread_idx, expected_generation, |_| true);
}

fn unblock_thread_inner_pred(
    thread_idx: usize,
    expected_generation: Option<u64>,
    admit: impl Fn(&Tcb) -> bool,
) {
    // C2-D3/D7 (feature `pi-inheritance`): the wait this thread was blocked
    // on has ended — release its recorded donation edge. Runs before any
    // scheduler lock is taken; a thread with no edge is a cheap no-op.
    #[cfg(feature = "pi-inheritance")]
    pi_release_donation(thread_idx);
    // fix-w25-sched-smp (F-SCHED-4): this IF=1-reachable hold is
    // IRQ-atomic like suspend_thread/yield_now.
    let irq_was_enabled = disable_interrupts();
=======
/// Wake exactly the TCB occupant identified by `(index, generation)`.
///
/// A blocked thread becomes Ready and is enqueued under the queue lock; a
/// thread still in `SwitchingOut` records a deferred wake that the completion
/// hook publishes. A stale generation is a no-op (never a wake on a reused
/// slot). Returns true when the event was accepted (immediate or deferred).
pub fn unblock_thread_exact(thread_idx: usize, generation: u64) -> bool {
    if thread_idx >= MAX_THREADS {
        return false;
    }
>>>>>>> origin/solo-integration
    loop {
        let cpu = {
            let thread = THREADS[thread_idx].lock();
            match thread.as_ref() {
                Some(entry)
                    if entry.tcb.generation == generation
                        && !entry.tcb.dying
                        && (entry.tcb.assigned_cpu as usize) < CORE_QUEUE_COUNT =>
                {
                    entry.tcb.assigned_cpu as usize
                }
                _ => {
                    STALE_TCB_EVENTS.fetch_add(1, Ordering::Relaxed);
                    return false;
                }
            }
        };

        let mut q = CORE_QUEUES[cpu].lock();
        let mut thread = THREADS[thread_idx].lock();
<<<<<<< HEAD
        if let Some(ref mut entry) = *thread {
            if entry.tcb.assigned_cpu as usize != cpu {
                drop(thread);
                continue;
            }
            // w25-ipc-signal-gen (F-TCB-DEEP-1): incarnation re-check
            // under the hold that flips the state -- a slot
            // recycled between the deferred mark and this wake is a
            // different thread, and the stale wake drops in place.
            if let Some(expected_gen) = expected_generation {
                if entry.tcb.generation != expected_gen {
                    break;
                }
            }
            // w25-sys2-atomicity (F-SYS2-5): extra admit predicate
            // (e.g. the refused-stamp re-check) rides the same hold
            // -- a stale wake drops in place beside the gen check.
            if !admit(&entry.tcb) {
                break;
            }
            // a-tcb-corr (F-TCB-1-3): never re-admit a marked thread —
            // a zombie's wake is dropped in place, never re-queued.
            if entry.tcb.dying {
                break;
            }
            match entry.tcb.state {
                ThreadState::BlockedOnSend
                | ThreadState::BlockedOnReceive
                | ThreadState::BlockedOnNotification
                | ThreadState::BlockedOnReclaim => {
                    entry.tcb.state = ThreadState::Ready;
                    // corr-w25-sched-affinity-wake (F-SCHED-13): rollover edge
                    entry.sched_ctx.check_replenish(q.local_ticks);
                    let pri = entry.tcb.priority as usize;
                    drop(thread);
                    push_ready_back_inner(&mut q, pri, thread_idx);
                    // fix-w25-sched-smp (F-SCHED-6): publish-then-kick
                    // -- the IPI leaves the held queue.
                    drop(q);

                    let my_cpu = crate::mm::tlb::current_cpu_index();
                    if cpu != my_cpu
                        && veridian_shared::sched_gate::cpu_online(
                            crate::mm::tlb::online_cpus_mask(),
                            cpu,
                        )
                    {
                        // SAFETY: callee contract -- IPI via the mapped LAPIC window.
                        unsafe {
                            crate::arch::x86_64::smp::send_preemption_ipi(
                                crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(
                                    cpu as u8,
                                )
                                .expect("scheduler target must be a logical CPU"),
                            );
                        }
=======
        let Some(entry) = thread.as_mut() else {
            return false;
        };
        if entry.tcb.generation != generation || entry.tcb.dying {
            STALE_TCB_EVENTS.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        if entry.tcb.assigned_cpu as usize != cpu {
            drop(thread);
            drop(q);
            continue;
        }

        match entry.tcb.state {
            ThreadState::BlockedOnSend
            | ThreadState::BlockedOnReceive
            | ThreadState::BlockedOnNotification => {
                if entry.tcb.active_on_cpu.is_some() {
                    // The endpoint published the wait state but block_current
                    // has not installed the SwitchingOut fence yet. Defer the
                    // wake; enqueueing now would create a second runnable CPU.
                    entry.tcb.deferred_wake = true;
                    entry.tcb.ipc_deadline = 0;
                    DEFERRED_WAKES.fetch_add(1, Ordering::Relaxed);
                    return true;
                }
                entry.tcb.state = ThreadState::Ready;
                entry.tcb.ipc_deadline = 0;
                entry.sched_ctx.replenish(q.local_ticks);
                let identity = identity_of(entry, thread_idx);
                drop(thread);
                let enqueued = push_ready_checked_inner(&mut q, cpu, thread_idx, identity);
                drop(q);
                if enqueued && cpu != crate::mm::tlb::current_cpu_index() {
                    unsafe {
                        crate::arch::x86_64::smp::send_preemption_ipi(
                            crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(
                                cpu as u8,
                            )
                            .expect("scheduler target must be a logical CPU"),
                        );
>>>>>>> origin/solo-integration
                    }
                }
                return enqueued;
            }
            ThreadState::SwitchingOut => {
                let accepted = entry
                    .tcb
                    .switch_out
                    .as_mut()
                    .map(lifetime::note_pending_wake)
                    .unwrap_or(false);
                if accepted {
                    entry.tcb.ipc_deadline = 0;
                    DEFERRED_WAKES.fetch_add(1, Ordering::Relaxed);
                }
                return accepted;
            }
            ThreadState::Ready => {
                if entry.tcb.active_on_cpu.is_some() {
                    entry.tcb.deferred_wake = true;
                    DEFERRED_WAKES.fetch_add(1, Ordering::Relaxed);
                    return true;
                }
                let identity = identity_of(entry, thread_idx);
                drop(thread);
                let enqueued = push_ready_checked_inner(&mut q, cpu, thread_idx, identity);
                drop(q);
                if enqueued && cpu != crate::mm::tlb::current_cpu_index() {
                    unsafe {
                        crate::arch::x86_64::smp::send_preemption_ipi(
                            crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(
                                cpu as u8,
                            )
                            .expect("scheduler target must be a logical CPU"),
                        );
                    }
                }
                return enqueued;
            }
            _ => return false,
        }
    }
    restore_interrupts(irq_was_enabled);
}

/// w25-sys2-atomicity (F-SYS2-1): generation-pinned IPC-queue
/// unlink -- the incumbent's generation is re-verified under the
/// `THREADS` hold before the cap-space sweep runs post-hold. A
/// slot recycled between the caller's probe and this call names
/// a different incarnation and the unlink skips. (The re-check
/// and the sweep are split-lock -- the sweep itself consults
/// its own pins; this door keeps the TOCTOU window honest.)
pub fn remove_thread_from_ipc_queues_if_generation(thread_idx: usize, generation: u64) {
    let still_incarnation = THREADS[thread_idx]
        .lock()
        .as_ref()
        .map(|entry| entry.tcb.generation == generation)
        .unwrap_or(false);
    if still_incarnation {
        crate::cap::space::remove_thread_from_ipc_queues(thread_idx);
    }
}

/// Transient pin on one TCB occupant for a multi-step IPC delivery. Delete
/// observes `users != 0` and returns busy instead of freeing the slot; the
/// lease never waits for another lock and is released from Drop.
pub struct TcbLease {
    identity: TcbIdentity,
}

impl Drop for TcbLease {
    fn drop(&mut self) {
        let mut thread = THREADS[self.identity.index].lock();
        if let Some(entry) = thread.as_mut() {
            if entry.tcb.generation == self.identity.generation && entry.tcb.users > 0 {
                entry.tcb.users -= 1;
            }
        }
    }
}

pub fn try_lease_tcb(identity: TcbIdentity) -> Option<TcbLease> {
    if identity.index >= MAX_THREADS {
        return None;
    }
    let mut thread = THREADS[identity.index].lock();
    let entry = thread.as_mut()?;
    if entry.tcb.generation != identity.generation || entry.tcb.dying {
        return None;
    }
    entry.tcb.users = entry.tcb.users.saturating_add(1);
    Some(TcbLease { identity })
}


/// Get the index of the current running thread on the local CPU.
pub fn current_thread_idx() -> Option<usize> {
    // fix-w25-sched-smp (F-SCHED-4): IF=1-reachable queue read --
    // IRQ-atomic like the rest of the lock-held arms.
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        let cpu = crate::mm::tlb::current_cpu_index();
        if !placement::valid_cpu(cpu) {
            return None;
        }
        CORE_QUEUES[cpu].lock().current
    })
}

/// Get the cache color of the current running thread.
pub fn current_thread_cache_color() -> Option<usize> {
    current_thread_idx().and_then(|idx| {
        if let Some(guard) = THREADS[idx].try_lock() {
            guard.as_ref().and_then(|entry| entry.tcb.cache_color)
        } else {
            None
        }
    })
}

/// Start preemption scheduler.
pub fn start() {
    crate::serial_println!("[SCHED] Scheduler started — preemptive multitasking active");

    // CRITICAL: Bootstrap the tickless timer. Without this, the LAPIC Timer
    // remains masked/stopped and the first timer interrupt never fires.
    // This arms the initial oneshot to wake the idle CPU and preempt into
    // the first ready user thread.
    //
    // KV-U-1 (W4): the publish+arm must be IRQ-atomic — the same discipline
    // the block/suspend/switch paths already carry around their
    // CORE_QUEUES holds. `schedule_next_timer` writes the LAPIC
    // initial count while the caller still holds `CORE_QUEUES[cpu]`; with
    // IF=1 the armed ~1us shot can fire inside that hold, after which every
    // tick fails its lock probe and re-arms — and the preempted holder is
    // starved before it can ever release the lock (deterministic in debug,
    // dodged by release timing). Disabling interrupts across the hold lets
    // the lock be released BEFORE the armed tick can be delivered.
    let irq_was_enabled = disable_interrupts();
    SCHEDULER_ACTIVE.store(true, Ordering::Release);
    let cpu = crate::mm::tlb::current_cpu_index();
    if let Some(mut q) = CORE_QUEUES[cpu].try_lock() {
        schedule_next_timer(&mut q);
    } else {
        // Fallback: just fire a tick in 1ms
        use crate::arch::Timer;
        crate::arch::TimerImpl::set_oneshot(1000);
    }
    restore_interrupts(irq_was_enabled);
}

/// Establish the R0.1C.2 runtime fixture from the two Ring 3 TCBs returned by
/// the normal loader. Later feature-gated steps may operate only on these
/// registered entries; this function neither fabricates indices nor changes
/// their placement.
#[cfg(feature = "r01c2-smp-migration")]
pub fn r01c2_prepare_runtime(thread_indices: [usize; 3]) {
    assert_ne!(
        thread_indices[0], thread_indices[1],
        "R01C2 distinct loaded TCBs"
    );
    assert_ne!(
        thread_indices[1], thread_indices[2],
        "R01C2 distinct worker TCB"
    );
    for thread_idx in thread_indices {
        let thread = THREADS[thread_idx].lock();
        let entry = thread.as_ref().expect("R01C2 loader registered TCB");
        assert_eq!(
            entry.tcb.state,
            ThreadState::Ready,
            "R01C2 loaded TCB is runnable"
        );
        assert_eq!(entry.tcb.assigned_cpu, 0, "R01C2 loader owner is BSP");
        assert!(!entry.tcb.is_migrating, "R01C2 no inherited migration");
    }
    R01C2_TX_TCB.store(thread_indices[0], Ordering::Release);
    R01C2_RX_TCB.store(thread_indices[1], Ordering::Release);
    R01C2_WORKER_TCB.store(thread_indices[2], Ordering::Release);
    R01C2_OBSERVED.store(0, Ordering::Release);
    R01C2_WAKE_ACCEPTED.store(0, Ordering::Release);
    R01C2_WAKE_REJECTED.store(0, Ordering::Release);
    R01C2_WAKE_MARKERS_EMITTED.store(false, Ordering::Release);
    R01C2_MIGRATION_MARKERS_EMITTED.store(false, Ordering::Release);
    R01C2_CONTENTION_MARKER_EMITTED.store(false, Ordering::Release);
    R01C2_TIMEOUT_MARKER_EMITTED.store(false, Ordering::Release);
    R01C2_ALL_MARKER_EMITTED.store(false, Ordering::Release);
    R01C2_TIMEOUT_HELD_MESSAGE.store(0, Ordering::Release);
    crate::serial_println!(
        "[R01C2] fixture registered tx={} rx={} worker={}",
        thread_indices[0],
        thread_indices[1],
        thread_indices[2]
    );
}

/// Set thread priority.
<<<<<<< HEAD
///
/// `expected_generation` is the a-tcb-corr (F-TCB-1-4) incarnation
/// discipline: a bound door's probe carries the bound record's
/// (idx, generation), and the mutation hold re-checks it so an
/// erase+recycle between probe and use can never retarget the call
/// onto the slot's next occupant. Internal callers pass `None`.
pub fn set_thread_priority(
    thread_idx: usize,
    new_priority: u8,
    expected_generation: Option<u64>,
) -> Result<(), &'static str> {
    // fix-w25-sched-smp (F-SCHED-4): the queue/thread holds inside are
    // IRQ-atomic -- same IF=1-reachability class as unblock.
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        set_thread_priority_inner(thread_idx, new_priority, expected_generation)
    })
}

fn set_thread_priority_inner(
    thread_idx: usize,
    new_priority: u8,
    expected_generation: Option<u64>,
=======
pub fn set_thread_priority(thread_idx: usize, new_priority: u8) -> Result<(), &'static str> {
    let generation = THREADS
        .get(thread_idx)
        .and_then(|slot| slot.lock().as_ref().map(|entry| entry.tcb.generation))
        .ok_or("thread not found")?;
    set_thread_priority_identity(thread_idx, generation, new_priority)
}

pub fn set_thread_priority_identity(
    thread_idx: usize,
    generation: u64,
    new_priority: u8,
>>>>>>> origin/solo-integration
) -> Result<(), &'static str> {
    loop {
        let cpu = {
            let thread = THREADS[thread_idx].lock();
            match thread.as_ref() {
                Some(entry)
                    if entry.tcb.generation == generation && !entry.tcb.dying =>
                {
                    entry.tcb.assigned_cpu as usize
                }
                _ => return Err("stale thread identity"),
            }
        };

        let mut q = CORE_QUEUES[cpu].lock();
        let mut thread = THREADS[thread_idx].lock();
        let entry = thread.as_mut().ok_or("thread not found")?;
        if entry.tcb.generation != generation {
            return Err("stale thread identity");
        }

        if entry.tcb.assigned_cpu as usize != cpu {
            drop(thread);
            drop(q);
            continue;
        }

        if let Some(expected_gen) = expected_generation {
            if entry.tcb.generation != expected_gen {
                return Err("thread incarnation changed since the capability probe");
            }
        }

        if entry.tcb.priority == new_priority {
            return Ok(());
        }
        let was_ready = entry.tcb.state == ThreadState::Ready;
        entry.tcb.priority = new_priority;
<<<<<<< HEAD
        // C2-D4: a base-priority change recomputes the effective priority
        // (the donation record is untouched) and refreshes this thread's own
        // onward donation edge, if any.
        #[cfg(feature = "pi-inheritance")]
        let pi_onward = {
            entry.tcb.effective_priority =
                crate::sched::pi::recompute_effective(new_priority, entry.tcb.donated_by);
            entry.tcb.pi_donated_to
        };
=======
        let identity = identity_of(entry, thread_idx);
>>>>>>> origin/solo-integration
        if was_ready {
            drop(thread);
            remove_from_ready_queues_inner(&mut q, thread_idx);
            if !push_ready_checked_inner(&mut q, cpu, thread_idx, identity) {
                return Err("thread changed while changing priority");
            }
        }
        #[cfg(feature = "pi-inheritance")]
        if let Some(peer) = pi_onward {
            pi_offer_chain(thread_idx, peer, 0);
        }
        return Ok(());
    }
}

/// Suspend thread execution.
<<<<<<< HEAD
///
/// `expected_generation` — a-tcb-corr (F-TCB-1-4) incarnation
/// discipline, checked inside the mutation hold.
pub fn suspend_thread(
    thread_idx: usize,
    expected_generation: Option<u64>,
=======
pub fn suspend_thread(thread_idx: usize) -> Result<(), &'static str> {
    let generation = THREADS
        .get(thread_idx)
        .and_then(|slot| slot.lock().as_ref().map(|entry| entry.tcb.generation))
        .ok_or("thread not found")?;
    suspend_thread_identity(thread_idx, generation)
}

pub fn suspend_thread_identity(
    thread_idx: usize,
    generation: u64,
>>>>>>> origin/solo-integration
) -> Result<(), &'static str> {
    let irq_was_enabled = disable_interrupts();
    let mut pending = None;
    // a-ipc-corr (F-IPC-1-1): when a suspended wait is cancelled, its
    // node must not stay queue-linked — a Suspended waiter is
    // undeliverable (every delivery gate re-checks state) and its stale
    // links would only ghost-pop a spurious wake into a peer. The
    // unlink runs post-hold because the lock order (CAP_SPACE →
    // CORE_QUEUES → THREADS) forbids nesting CAP_SPACE inside.
    let mut unlink_ipc_waiter = false;
    // w25-sys2-atomicity (F-SYS2-1): the post-hold unlink rides the
    // same incarnation pin as the mark itself -- a slot recycled
    // between the suspend commit and the sweep names a different
    // thread, and the stale unlink would ghost that new waiter's
    // queue position.
    let mut unlink_ipc_gen = 0u64;
    // corr-w25-sched-switch-reap (F-SCHED-10): a suspend whose victim
    // runs on a REMOTE core cannot have its switch performed here --
    // `execute_switch` snapshots the local cpu, so running it on the
    // caller banks the caller's registers into the victim core's
    // switch slot and resumes the remote pick's frame locally (the
    // same idx live on two cores). The remote arm marks the victim
    // Suspended under its own queue hold and records the kick here;
    // the victim's vec250/timer arm reschedules its suspended current
    // away on ITS cpu.
    let mut remote_suspend_kick: Option<usize> = None;
    let result = loop {
        let cpu = {
            let thread = THREADS[thread_idx].lock();
            match thread.as_ref() {
                Some(entry) if entry.tcb.generation == generation => {
                    entry.tcb.assigned_cpu as usize
                }
                Some(_) => break Err("stale thread identity"),
                None => break Err("thread not found"),
            }
        };

        let mut q = CORE_QUEUES[cpu].lock();
        let mut thread = THREADS[thread_idx].lock();
        let Some(entry) = thread.as_mut() else {
            break Err("thread not found");
        };
        if entry.tcb.generation != generation {
            break Err("stale thread identity");
        }
        if entry.tcb.assigned_cpu as usize != cpu {
            drop(thread);
            drop(q);
            continue;
        }
        if let Some(expected_gen) = expected_generation {
            if entry.tcb.generation != expected_gen {
                break Err("thread incarnation changed since the capability probe");
            }
        }
        // a-tcb-corr (A-TCB-1-1): suspending a thread with a mailbox in
        // flight would strand the delivery — the destination's consult
        // no longer sees `Ready`, the rollback cannot restore source
        // placement, and `is_migrating` stays latched until resume.
        // Refuse typed; the flight settles, then suspend proceeds.
        if entry.tcb.is_migrating {
            break Err("thread has a migration in flight");
        }
        match entry.tcb.state {
            ThreadState::Inactive => break Err("cannot suspend inactive thread"),
            ThreadState::Suspended => break Ok(()),
            ThreadState::Ready => {
                entry.tcb.state = ThreadState::Suspended;
                drop(thread);
                remove_from_ready_queues_inner(&mut q, thread_idx);
                break Ok(());
            }
            ThreadState::BlockedOnSend
            | ThreadState::BlockedOnReceive
            | ThreadState::BlockedOnNotification => {
                // a-ipc-corr (F-IPC-1-1): this state published while the
                // thread still owns its core's switch slot means it is
                // inside its own pre-block window — `ep.send`/`ep.receive`/
                // `Notification::wait` staged the blocked state but the
                // push+park have not run. A Suspended mark here would
                // interpose inside that window: `prepare_waiter` would
                // clear the armed cancel flag as "stale", and the thread
                // would keep running while marked with a committed but
                // undeliverable send — then a resume would enqueue a
                // still-`q.current` TCB, the same index schedulable on
                // two cores. Refuse so the caller retries against the
                // settled wait (or accepts the thread's delivered
                // outcome).
                if q.current == Some(thread_idx) {
                    break Err(
                        "thread is inside its pre-block window — retry once it parks",
                    );
                }
                // a-sch-corr (A-SCH-1-1): suspending a thread mid-IPC
                // CANCELS the wait — arm the consume flag so the resumed
                // syscall returns the typed SYS_ERR_IPC_CANCELLED, not an
                // ambiguous success-shaped value.
                // sch-r1-corr (F-SCH-REV-1-4): but only while no
                // commit-shaped install has landed — a `pending_ipc` or
                // `reply_thread` committed in the commit→unblock window
                // must not be cancelled (its deposited caps stay
                // installed; the consume side agrees by refusing).
                if entry.tcb.pending_ipc.is_none() && entry.tcb.reply_thread.is_none() {
                    entry.tcb.ipc_wait_cancelled = true;
                }
                entry.tcb.state = ThreadState::Suspended;
                unlink_ipc_waiter = true;
                unlink_ipc_gen = entry.tcb.generation;
                break Ok(());
            }
            ThreadState::Faulted | ThreadState::BlockedOnException => {
                entry.tcb.state = ThreadState::Suspended;
                break Ok(());
            }
            ThreadState::BlockedOnReclaim => {
                // G-19-1: the same pre-block window class as the IPC
                // arms — the state can be published while the thread
                // still owns its core's switch slot; refuse the mark
                // rather than interpose inside its check→park race.
                if q.current == Some(thread_idx) {
                    break Err(
                        "thread is inside its pre-block window — retry once it parks",
                    );
                }
                entry.tcb.state = ThreadState::Suspended;
                break Ok(());
            }
            ThreadState::SwitchingOut => {
                break Err("cannot suspend a thread that is switching out");
            }
            ThreadState::Running => {
                if q.current != Some(thread_idx) {
                    break Err("running thread is not current on its core");
                }
<<<<<<< HEAD
                entry.tcb.state = ThreadState::Suspended;
                let my_cpu = crate::mm::tlb::current_cpu_index();
                if cpu == my_cpu {
                    // Local suspend (self-suspend): the switch belongs
                    // on this cpu -- the pre-heal shape verbatim.
                    drop(thread);
                    let next_idx = pick_next_inner(&mut q);
                    pending = do_switch_inner(&mut q, cpu, thread_idx, next_idx);
                } else {
                    // corr-w25-sched-switch-reap (F-SCHED-10): the
                    // remote victim's switch runs on the VICTIM core.
                    // The Suspended mark published under the victim's
                    // queue hold is the release edge; `pick_next` +
                    // `do_switch_inner` + `execute_switch` then run on
                    // the victim cpu inside its own reschedule pass
                    // (reschedule_current_inner treats the non-Running
                    // current as a park: no re-queue, pick, switch).
                    remote_suspend_kick = Some(cpu);
                }
=======
                if cpu != crate::mm::tlb::current_cpu_index() {
                    break Err("cannot suspend a running thread from another CPU");
                }
                if begin_switch_out_locked(entry, thread_idx, cpu, SwitchTarget::Suspended)
                    .is_err()
                {
                    break Err("running thread is not switchable");
                }
                drop(thread);
                let next_idx = claim_next_inner(&mut q, cpu);
                pending = do_switch_inner(&mut q, cpu, thread_idx, next_idx);
>>>>>>> origin/solo-integration
                break Ok(());
            }
        }
    };

    if unlink_ipc_waiter {
        // a-ipc-corr (F-IPC-1-1/-1-8): the mark is stamped — the wait it
        // cancelled must not stay queue-linked. Unlink under CAP_SPACE
        // post-hold (never nested under CQ+THREADS).
        // w25-sys2-atomicity (F-SYS2-1): re-verify the pinned
        // incarnation before sweeping -- the check and the sweep are
        // split-lock, so the re-check is done under THREADS and the
        // sweep runs post-hold only when it still names the marked
        // thread.
        let still_incarnation = THREADS[thread_idx]
            .lock()
            .as_ref()
            .map(|entry| entry.tcb.generation == unlink_ipc_gen)
            .unwrap_or(false);
        if still_incarnation {
            crate::cap::space::remove_thread_from_ipc_queues(thread_idx);
        }
    }
    if result.is_ok() {
        // IPC-FASE3: a suspended server's reply channel is dead — its
        // reply-waiting clients resolve `SYS_ERR_IPC_REPLY_LOST` now,
        // not whenever (if ever) the thread resumes. Post-hold, same
        // class as the unlink above.
        wake_reply_waiters_of(thread_idx);
    }
    if let Some(victim_cpu) = remote_suspend_kick {
        // corr-w25-sched-switch-reap (F-SCHED-10): kick the victim so
        // its vec250 arm (or next unconditional reschedule point)
        // performs the suspended current's switch on ITS cpu. The
        // mark is the source of truth, the IPI only the delivery hint
        // -- a contended queue defers to the victim's next tick/drain,
        // same shape as the F-SCHED-4 deferred-retry discipline. An
        // offline target needs no kick: the mark stands either way.
        if veridian_shared::sched_gate::cpu_online(
            crate::mm::tlb::online_cpus_mask(),
            victim_cpu,
        ) {
            // SAFETY: callee contract -- IPI via the mapped LAPIC window.
            unsafe {
                crate::arch::x86_64::smp::send_preemption_ipi(
                    crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(
                        victim_cpu as u8,
                    )
                    .expect("suspend victim must be a logical CPU"),
                );
            }
        }
    }
    if let Some(p) = pending {
        execute_switch(p);
    }
    restore_interrupts(irq_was_enabled);
    result
}

/// Resume suspended thread.
<<<<<<< HEAD
///
/// `expected_generation` — a-tcb-corr (F-TCB-1-4) incarnation
/// discipline, checked inside the mutation hold.
pub fn resume_thread(
    thread_idx: usize,
    expected_generation: Option<u64>,
) -> Result<(), &'static str> {
    // fix-w25-sched-smp (F-SCHED-4): the queue/thread holds inside are
    // IRQ-atomic -- same IF=1-reachability class as unblock.
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        resume_thread_inner(thread_idx, expected_generation)
    })
}

fn resume_thread_inner(
    thread_idx: usize,
    expected_generation: Option<u64>,
=======
pub fn resume_thread(thread_idx: usize) -> Result<(), &'static str> {
    let generation = THREADS
        .get(thread_idx)
        .and_then(|slot| slot.lock().as_ref().map(|entry| entry.tcb.generation))
        .ok_or("thread not found")?;
    resume_thread_identity(thread_idx, generation)
}

pub fn resume_thread_identity(
    thread_idx: usize,
    generation: u64,
>>>>>>> origin/solo-integration
) -> Result<(), &'static str> {
    loop {
        let cpu = {
            let thread = THREADS[thread_idx].lock();
            match thread.as_ref() {
                Some(entry) if entry.tcb.generation == generation => {
                    entry.tcb.assigned_cpu as usize
                }
                Some(_) => return Err("stale thread identity"),
                None => return Err("thread not found"),
            }
        };

        let mut q = CORE_QUEUES[cpu].lock();
        let mut thread = THREADS[thread_idx].lock();
        let entry = thread.as_mut().ok_or("thread not found")?;
        if entry.tcb.generation != generation {
            return Err("stale thread identity");
        }

        if entry.tcb.assigned_cpu as usize != cpu {
            drop(thread);
            drop(q);
            continue;
        }

<<<<<<< HEAD
        if let Some(expected_gen) = expected_generation {
            if entry.tcb.generation != expected_gen {
                return Err("thread incarnation changed since the capability probe");
            }
        }
        // a-tcb-corr (F-TCB-1-3): never re-admit a marked thread.
        if entry.tcb.dying {
            return Err("cannot resume a dying thread");
        }

=======
        if entry.tcb.dying {
            return Err("thread is being deleted");
        }
>>>>>>> origin/solo-integration
        if entry.tcb.state != ThreadState::Suspended {
            return Err("thread is not suspended");
        }
        // a-ipc-corr (F-IPC-1-1): a Suspended mark must always name a
        // parked TCB — if this index still owns its core's switch slot
        // the mark was stamped inside the pre-block window and enqueuing
        // it would schedule the same TCB index on two cores. Refuse.
        if q.current == Some(thread_idx) {
            return Err("suspended thread still owns its core's switch slot");
        }
        // fix-w25-ipc-threads (F-IT-1): a suspended reply-waiter
        // resumes into its SYS_CALL consume chain with no flag
        // armed -- the door would return the raw saved rax as a
        // phantom success while `reply_thread` keeps riding a
        // Running thread. Resolve the residue under the same hold,
        // the same shape the reply leg's Suspended discard arm
        // carries: the pairing dies, the reply-lost arm reports
        // SYS_ERR_IPC_REPLY_LOST on the consume, and the stale
        // deadline is disarmed so it cannot poison a later wait.
        // A standing `pending_ipc` IS the delivered reply -- the
        // pairing dies with it but no loss flag fires.
        if entry.tcb.reply_thread.is_some() {
            entry.tcb.reply_thread = None;
            entry.tcb.ipc_deadline = 0;
            if entry.tcb.pending_ipc.is_none() {
                entry.tcb.ipc_reply_lost = true;
            }
        }
        entry.tcb.state = ThreadState::Ready;
<<<<<<< HEAD
        // corr-w25-sched-affinity-wake (F-SCHED-13): same door as the
        // unblock arm -- a resume inside an open budget period keeps
        // `remaining`/`period_start`; only the rollover edge tops up.
        entry.sched_ctx.check_replenish(q.local_ticks);
        let pri = entry.tcb.priority as usize;
        drop(thread);
        push_ready_back_inner(&mut q, pri, thread_idx);
        // corr-w25-sched-affinity-wake (F-SCHED-14): publish-then-kick
        // -- the same shape unblock's remote arm carries. The Ready
        // node is linked before the IPI, so a halted destination picks
        // it now instead of stranding it runnable-but-undelivered
        // until an unrelated IRQ lands.
        drop(q);
        let my_cpu = crate::mm::tlb::current_cpu_index();
        if cpu != my_cpu
            && veridian_shared::sched_gate::cpu_online(
                crate::mm::tlb::online_cpus_mask(),
                cpu,
            )
        {
            // SAFETY: callee contract -- IPI via the mapped LAPIC window.
            unsafe {
                crate::arch::x86_64::smp::send_preemption_ipi(
                    crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(cpu as u8)
                        .expect("scheduler target must be a logical CPU"),
                );
            }
=======
        let identity = identity_of(entry, thread_idx);
        drop(thread);
        if !push_ready_checked_inner(&mut q, cpu, thread_idx, identity) {
            return Err("thread changed while resuming");
>>>>>>> origin/solo-integration
        }
        return Ok(());
    }
}

/// Set the CPU affinity mask for a thread.
<<<<<<< HEAD
///
/// `expected_generation` — a-tcb-corr (F-TCB-1-4) incarnation
/// discipline, checked inside every mutation hold.
pub fn set_affinity(
    thread_idx: usize,
    affinity_mask: u64,
    expected_generation: Option<u64>,
) -> Result<(), &'static str> {
    // fix-w25-sched-smp (F-SCHED-4): the queue/thread holds inside are
    // IRQ-atomic -- same IF=1-reachability class as unblock.
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        set_affinity_inner(thread_idx, affinity_mask, expected_generation)
    })
}

fn set_affinity_inner(
    thread_idx: usize,
    affinity_mask: u64,
    expected_generation: Option<u64>,
=======
pub fn set_affinity(thread_idx: usize, affinity_mask: u64) -> Result<(), &'static str> {
    let generation = THREADS
        .get(thread_idx)
        .and_then(|slot| slot.lock().as_ref().map(|entry| entry.tcb.generation))
        .ok_or("thread not found")?;
    set_affinity_identity(thread_idx, generation, affinity_mask)
}

pub fn set_affinity_identity(
    thread_idx: usize,
    generation: u64,
    affinity_mask: u64,
>>>>>>> origin/solo-integration
) -> Result<(), &'static str> {
    if thread_idx >= MAX_THREADS {
        return Err("invalid thread index");
    }
    if affinity_mask == 0 {
        return Err("affinity mask cannot be zero");
    }
    let online_mask = crate::mm::tlb::ONLINE_TLB_CPUS.load(Ordering::Acquire);
    if affinity_mask & online_mask == 0 {
        return Err("affinity mask has no online CPU");
    }

    let current_cpu: usize;
    let my_cpu = crate::mm::tlb::current_cpu_index();
    let state: ThreadState;
    let is_active: bool;
    let previous_affinity: u64;

    {
        let mut thread = THREADS[thread_idx].lock();
        let entry = thread.as_mut().ok_or("thread not found")?;
<<<<<<< HEAD
        if let Some(expected_gen) = expected_generation {
            if entry.tcb.generation != expected_gen {
                return Err("thread incarnation changed since the capability probe");
            }
=======
        if entry.tcb.generation != generation {
            return Err("stale thread identity");
>>>>>>> origin/solo-integration
        }
        current_cpu = entry.tcb.assigned_cpu as usize;
        state = entry.tcb.state;
        is_active = entry.tcb.active_on_cpu.is_some();
        previous_affinity = entry.tcb.affinity_mask;
    }

    // If current CPU is no longer valid
    if (affinity_mask & (1 << current_cpu)) == 0 {
        let mut valid_cpu = current_cpu;
        for i in 0..CORE_QUEUE_COUNT {
            if (affinity_mask & (1 << i)) != 0 {
                valid_cpu = i;
                break;
            }
        }

        if state == ThreadState::Ready {
            // Do not recursively lock the source queue through
            // `ensure_fpu_saved` while holding it below.
            if !ensure_fpu_saved(thread_idx, current_cpu) {
                return Err("thread FPU state is busy during affinity migration");
            }
            let mut q_current = CORE_QUEUES[current_cpu].lock();
            let identity = {
                let thread = THREADS[thread_idx].lock();
                let entry = thread.as_ref().ok_or("thread not found")?;
<<<<<<< HEAD
                // a-tcb-r1-corr (F-TCB-REV-1-2): the mutation hold
                // re-checks the incarnation the probe hold bound — an
                // erase+recreate inside the ensure_fpu_saved window can
                // recycle the slot, and remove/begin must name the
                // probed occupant.
                if let Some(expected_gen) = expected_generation {
                    if entry.tcb.generation != expected_gen {
                        return Err("thread incarnation changed since the capability probe");
                    }
                }
                // F-21-2-1 (21.4a): a staged in-flight migration must be
                // rejected before remove/begin — the thread is not queued
                // anywhere, and the begin-failure restore below would
                // otherwise re-enqueue it while its staged message still
                // publishes to the destination (double placement).
                if entry.tcb.assigned_cpu as usize != current_cpu
                    || entry.tcb.state != ThreadState::Ready
                    || entry.tcb.is_migrating
=======
                if entry.tcb.generation != generation
                    || entry.tcb.assigned_cpu as usize != current_cpu
                    || entry.tcb.state != ThreadState::Ready
>>>>>>> origin/solo-integration
                    || entry.tcb.dying
                {
                    return Err("thread state changed during affinity migration");
                }
                identity_of(entry, thread_idx)
            };

            remove_from_ready_queues_inner(&mut q_current, thread_idx);
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                entry.tcb.affinity_mask = affinity_mask;
            }
            let message = match begin_remote_migration(
                thread_idx,
                current_cpu,
                valid_cpu,
                expected_generation,
            ) {
                Ok(message) => message,
                Err(err) => {
                    if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                        entry.tcb.affinity_mask = previous_affinity;
                    }
                    let _ = priority_for_thread(thread_idx);
                    let _ = push_ready_checked_inner(
                        &mut q_current,
                        current_cpu,
                        thread_idx,
                        identity,
                    );
                    return Err(err);
                }
            };
            #[cfg(feature = "r01c2-smp-migration")]
            if r01c2_is_rx(thread_idx) {
                r01c2_trace("SOURCE_REMOVE", message, current_cpu, "InTransit");
            }
            if !enqueue_remote_ready(message) {
                rollback_remote_migration(thread_idx, current_cpu);
                if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                    entry.tcb.affinity_mask = previous_affinity;
                }
                let _ = priority_for_thread(thread_idx);
                let _ = push_ready_checked_inner(&mut q_current, current_cpu, thread_idx, identity);
                return Err("remote mailbox full during affinity migration");
            }
        } else {
            if matches!(
                state,
                ThreadState::BlockedOnSend
                    | ThreadState::BlockedOnReceive
                    | ThreadState::BlockedOnNotification
                    | ThreadState::BlockedOnException
                    | ThreadState::BlockedOnReclaim
            ) {
                return Err("cannot migrate a blocked thread through affinity");
            }
            if state == ThreadState::Running || is_active {
                return Err("cannot migrate a running thread through affinity");
            }
<<<<<<< HEAD
            let mut send_preemption = false;
            {
                let mut thread = THREADS[thread_idx].lock();
                if let Some(entry) = thread.as_mut() {
                    // a-tcb-r1-corr (F-TCB-REV-1-2): the mutation hold
                    // re-checks the probe-bound incarnation on the
                    // direct-write path too — the (idx, gen) discipline
                    // does not exempt it.
                    if let Some(expected_gen) = expected_generation {
                        if entry.tcb.generation != expected_gen {
                            return Err("thread incarnation changed since the capability probe");
=======
            let mut thread = THREADS[thread_idx].lock();
            if let Some(entry) = thread.as_mut() {
                if entry.tcb.generation != generation || entry.tcb.dying {
                    return Err("stale thread identity");
                }
                entry.tcb.affinity_mask = affinity_mask;
                entry.tcb.assigned_cpu = valid_cpu as u8;
                if entry.tcb.state == ThreadState::Running || entry.tcb.active_on_cpu.is_some() {
                    if current_cpu != my_cpu {
                        unsafe {
                            crate::arch::x86_64::smp::send_preemption_ipi(
                                crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(
                                    current_cpu as u8,
                                )
                                .expect("running scheduler target must be a logical CPU"),
                            );
>>>>>>> origin/solo-integration
                        }
                    }
                    // a-tcb-corr (A-TCB-1-1): a direct affinity write under
                    // an in-flight migration diverges the drain's source
                    // revalidation — refuse instead of stranding the
                    // mailbox.
                    if entry.tcb.is_migrating {
                        return Err("cannot reassign a thread with a migration in flight");
                    }
                    // corr-w25-sched-affinity-wake (F-SCHED-12): the
                    // probe-bound state+placement re-check the sibling
                    // Ready arm carries. A resume, start or fault-reply
                    // landing inside the probe->mutation window
                    // re-queues this TCB on the probed cpu, and a bare
                    // `assigned_cpu` write here would leave a live
                    // Ready node spliced onto that queue -- picked,
                    // then demoted to idle by do_switch_inner's
                    // migrated arm: a permanently lost runnable thread.
                    // Any drift refuses; the caller retries the probe.
                    let probed_state_held = entry.tcb.state == state
                        && entry.tcb.assigned_cpu as usize == current_cpu
                        && !entry.tcb.dying;
                    if !probed_state_held {
                        return Err("thread state changed during affinity write");
                    }
                    entry.tcb.affinity_mask = affinity_mask;
                    entry.tcb.assigned_cpu = valid_cpu as u8;
                    if entry.tcb.state == ThreadState::Running || entry.tcb.active_on_cpu.is_some()
                    {
                        if current_cpu != my_cpu {
                            send_preemption = true;
                        }
                    }
                }
            }
            // fix-w25-sched-smp (F-SCHED-6): publish-then-kick -- the
            // preemption IPI leaves the held THREADS guard; a wedged
            // ICR delivery bit can no longer wedge the slot for
            // hardirq acquirers on the target CPU.
            if send_preemption {
                // SAFETY: callee contract -- IPI via the mapped LAPIC window.
                unsafe {
                    crate::arch::x86_64::smp::send_preemption_ipi(
                        crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(
                            current_cpu as u8,
                        )
                        .expect("running scheduler target must be a logical CPU"),
                    );
                }
            }
        }

        if (state == ThreadState::Running || is_active) && current_cpu == my_cpu {
            yield_now();
        }
    } else if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
<<<<<<< HEAD
        // a-tcb-r1-corr (F-TCB-REV-1-2): same-hold incarnation recheck —
        // a recycled slot must not take the probed occupant's mask write.
        if let Some(expected_gen) = expected_generation {
            if entry.tcb.generation != expected_gen {
                return Err("thread incarnation changed since the capability probe");
            }
=======
        if entry.tcb.generation != generation {
            return Err("stale thread identity");
>>>>>>> origin/solo-integration
        }
        entry.tcb.affinity_mask = affinity_mask;
    }

    Ok(())
}

/// Migrate a thread to another CPU core.
<<<<<<< HEAD
///
/// `expected_generation` — a-tcb-corr (F-TCB-1-4) incarnation
/// discipline, checked inside the mutation hold.
pub fn migrate_thread_core(
    thread_idx: usize,
    target_cpu: usize,
    expected_generation: Option<u64>,
) -> Result<(), &'static str> {
    // fix-w25-sched-smp (F-SCHED-4): the queue/thread holds inside are
    // IRQ-atomic -- same IF=1-reachability class as unblock.
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        migrate_thread_core_inner(thread_idx, target_cpu, expected_generation)
    })
}

fn migrate_thread_core_inner(
    thread_idx: usize,
    target_cpu: usize,
    expected_generation: Option<u64>,
=======
pub fn migrate_thread_core(thread_idx: usize, target_cpu: usize) -> Result<(), &'static str> {
    let generation = THREADS
        .get(thread_idx)
        .and_then(|slot| slot.lock().as_ref().map(|entry| entry.tcb.generation))
        .ok_or("thread not found")?;
    migrate_thread_core_identity(thread_idx, generation, target_cpu)
}

pub fn migrate_thread_core_identity(
    thread_idx: usize,
    generation: u64,
    target_cpu: usize,
>>>>>>> origin/solo-integration
) -> Result<(), &'static str> {
    if thread_idx >= MAX_THREADS {
        return Err("invalid thread index");
    }
    if ThreadPlacement::new().enqueue(target_cpu).is_err() {
        return Err("invalid target CPU");
    }

    let (source_cpu, identity) = {
        let thread = THREADS[thread_idx].lock();
        let entry = thread.as_ref().ok_or("thread not found")?;
<<<<<<< HEAD
        if let Some(expected_gen) = expected_generation {
            if entry.tcb.generation != expected_gen {
                return Err("thread incarnation changed since the capability probe");
            }
=======
        if entry.tcb.generation != generation {
            return Err("stale thread identity");
>>>>>>> origin/solo-integration
        }
        if entry.tcb.assigned_cpu as usize == target_cpu {
            return Ok(());
        }
        if entry.tcb.is_migrating || entry.tcb.dying {
            return Err("thread is already migrating or dying");
        }
        // a-tcb-corr (F-TCB-1-3): never migrate a marked thread.
        if entry.tcb.dying {
            return Err("cannot migrate a dying thread");
        }
        if entry.tcb.state != ThreadState::Ready || entry.tcb.active_on_cpu.is_some() {
            return Err("only a non-running Ready thread may migrate");
        }
<<<<<<< HEAD
        // a-tcb-corr (F-TCB-1-7): the request consults the same mask
        // the destination drain enforces — an out-of-mask destination
        // is refused here instead of stranding in the mailbox.
        if entry.tcb.affinity_mask & (1u64 << target_cpu) == 0 {
            return Err("migration target is outside the thread's affinity mask");
        }
        (entry.tcb.assigned_cpu as usize, entry.tcb.priority as usize)
=======
        (entry.tcb.assigned_cpu as usize, identity_of(entry, thread_idx))
>>>>>>> origin/solo-integration
    };

    if !ensure_fpu_saved(thread_idx, source_cpu) {
        return Err("thread FPU state is busy during migration");
    }

    let mut source_queue = CORE_QUEUES[source_cpu].lock();
    let message = begin_remote_migration(thread_idx, source_cpu, target_cpu, expected_generation)?;
    remove_from_ready_queues_inner(&mut source_queue, thread_idx);
    #[cfg(feature = "r01c2-smp-migration")]
    if r01c2_is_tracked(thread_idx) {
        r01c2_trace("SOURCE_REMOVE", message, source_cpu, "InTransit");
    }
    if !enqueue_remote_ready(message) {
        rollback_remote_migration(thread_idx, source_cpu);
        let _ = push_ready_checked_inner(&mut source_queue, source_cpu, thread_idx, identity);
        return Err("remote mailbox full during migration");
    }
    Ok(())
}

/// Request that the currently executing TCB migrate at its next scheduler
/// handoff.  This is deliberately separate from `migrate_thread_core`: a
/// running TCB remains owned by its current CPU until `yield_now` or a timer
/// reschedule has made it Ready and removed its active execution context.
pub fn request_current_thread_migration(
    thread_idx: usize,
    target_cpu: usize,
    expected_generation: Option<u64>,
) -> Result<(), &'static str> {
    if thread_idx >= MAX_THREADS || !placement::valid_cpu(target_cpu) {
        return Err("invalid self-migration target");
    }
    if !veridian_shared::sched_gate::cpu_online(
        crate::mm::tlb::online_cpus_mask(),
        target_cpu,
    ) {
        return Err("self-migration target CPU is not online");
    }
    let cpu = crate::mm::tlb::current_cpu_index();
    if current_thread_idx() != Some(thread_idx) {
        return Err("self-migration caller is not the target TCB");
    }

    let mut thread = THREADS[thread_idx].lock();
    let entry = thread.as_mut().ok_or("thread not found")?;
    if let Some(expected_gen) = expected_generation {
        if entry.tcb.generation != expected_gen {
            return Err("thread incarnation changed since the capability probe");
        }
    }
    if entry.tcb.assigned_cpu as usize != cpu
        || entry.tcb.state != ThreadState::Running
        || entry.tcb.active_on_cpu != Some(cpu as u8)
    {
        return Err("self-migration target is not running on this CPU");
    }
    if target_cpu == cpu {
        return Ok(());
    }
    if entry.tcb.is_migrating || entry.tcb.pending_migration_target.is_some() {
        return Err("thread already has a pending migration");
    }
    if entry.tcb.affinity_mask & (1u64 << target_cpu) == 0 {
        return Err("self-migration target is outside affinity mask");
    }
    entry.tcb.pending_migration_target = Some(target_cpu as u8);
    Ok(())
}

/// Configure user thread execution context.
///
/// `initial_rdi` seeds the delivered entry register (the
/// `create_user_thread` rdi channel of the entry-register convention —
/// R0.8 §3 driver-domain DDENV delivery; `0` keeps the regular
/// convention of a zeroed initial `RDI`).
///
/// `expected_generation` — a-tcb-corr (F-TCB-1-4) incarnation
/// discipline, checked inside the mutation hold.
pub fn configure_user_thread(
    thread_idx: usize,
    entry: u64,
    user_stack_top: u64,
    vspace: PhysAddr,
    cspace_root: Option<Capability>,
    initial_rdi: u64,
    expected_generation: Option<u64>,
) -> Result<(), &'static str> {
    let generation = THREADS
        .get(thread_idx)
        .and_then(|slot| slot.lock().as_ref().map(|entry| entry.tcb.generation))
        .ok_or("thread not found")?;
    configure_user_thread_identity(
        thread_idx,
        generation,
        entry,
        user_stack_top,
        vspace,
        cspace_root,
    )
}

<<<<<<< HEAD
    if let Some(expected_gen) = expected_generation {
        if entry_slot.tcb.generation != expected_gen {
            return Err("thread incarnation changed since the capability probe");
        }
    }

    // a-tcb-corr (F-TCB-1-2): configure is the pre-start transition —
    // only an Inactive TCB may be overwritten. A Ready target would
    // orphan its linked node in place (`ready_count` permanently
    // inflated, the F-SCH-1-1 invariant class); BlockedOn* keeps
    // wait-links + leaks `ipc_wait_cancelled`; Suspended/Faulted erases
    // the park. Never write state while links exist.
    if entry_slot.tcb.state != ThreadState::Inactive {
        return Err("cannot configure a non-inactive thread");
    }
    // a-tcb-corr (F-TCB-1-3): never re-stage a marked thread.
    if entry_slot.tcb.dying {
        return Err("cannot configure a dying thread");
=======
pub fn configure_user_thread_identity(
    thread_idx: usize,
    generation: u64,
    entry: u64,
    user_stack_top: u64,
    vspace: PhysAddr,
    cspace_root: Option<Capability>,
) -> Result<(), &'static str> {
    if !crate::mm::vmm::vspace_thread_admission_begin(vspace) {
        return Err("VSpace is being destroyed");
    }
    let mut thread = THREADS[thread_idx].lock();
    let entry_slot = match thread.as_mut() {
        Some(entry) if entry.tcb.generation == generation => entry,
        Some(_) => {
            drop(thread);
            crate::mm::vmm::vspace_thread_admission_end(vspace);
            return Err("stale thread identity");
        }
        None => {
            drop(thread);
            crate::mm::vmm::vspace_thread_admission_end(vspace);
            return Err("thread not found");
        }
    };

    if entry_slot.tcb.state.is_active() || entry_slot.tcb.dying {
        drop(thread);
        crate::mm::vmm::vspace_thread_admission_end(vspace);
        return Err("cannot configure an active or dying thread");
>>>>>>> origin/solo-integration
    }

    entry_slot.switch_ctx = crate::arch::Context::new_user_thread(
        entry_slot.tcb.kernel_stack_top,
        entry,
        user_stack_top,
        initial_rdi,
        0,
    );
    entry_slot.tcb.context =
        super::tcb::CpuContext::new_user(entry, user_stack_top, initial_rdi);
    entry_slot.tcb.vspace_root = vspace;
    // CREATED_VSPACES is a leaf — re-salt the binding against the live
    // record (or 0 for an untracked root).
    entry_slot.tcb.vspace_generation = crate::mm::vmm::vspace_generation_of(vspace);
    let bound_root = cspace_root.as_ref().map(|cap| cap.object_handle());
    if let Some(root_cap) = cspace_root {
        entry_slot.tcb.set_cspace(root_cap);
    }
    entry_slot.tcb.state = ThreadState::Inactive;
    drop(thread);
<<<<<<< HEAD
    // n-U-2: a root swap drops the old root's derived IoPort ranges —
    // re-poll the UART claim invariant with no THREADS lock held.
    crate::serial::uart_claim_poll();
    // R0.8 Phase 24.5a: a CNode bound as a thread's CSpace root IS a
    // spawned-domain root (ADR-0005). Register it `Minimal` when it
    // carries no profile so SYS_DEVICE_CLAIM's §2.4 OwningRoot check
    // resolves init-spawned driver domains — a bare CNode has no
    // contract-defined OwningRoot and claims against it fail closed.
    // Never clobbers an existing profile; runs after the thread lock
    // drops (CAP_SPACE → THREADS is the established order elsewhere).
    if let Some(handle) = bound_root {
        let mut space = crate::cap::space::CAP_SPACE.lock();
        if space.root_profile(handle).is_none() {
            let _ = space.register_root_profile(
                handle,
                crate::cap::space::RootCspaceProfile::Minimal,
            );
        }
    }
=======
    crate::mm::vmm::vspace_thread_admission_end(vspace);
>>>>>>> origin/solo-integration
    r01e_trace_tcb("TCB_CONTEXT_INIT", thread_idx);
    Ok(())
}

/// Start thread execution.
<<<<<<< HEAD
///
/// `expected_generation` — a-tcb-corr (F-TCB-1-4) incarnation
/// discipline, checked inside the mutation hold.
pub fn start_thread(
    thread_idx: usize,
    expected_generation: Option<u64>,
) -> Result<(), &'static str> {
    // fix-w25-sched-smp (F-SCHED-4): the queue/thread holds inside are
    // IRQ-atomic -- same IF=1-reachability class as unblock.
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        start_thread_inner(thread_idx, expected_generation)
    })
}

fn start_thread_inner(
    thread_idx: usize,
    expected_generation: Option<u64>,
=======
pub fn start_thread(thread_idx: usize) -> Result<(), &'static str> {
    let generation = THREADS
        .get(thread_idx)
        .and_then(|slot| slot.lock().as_ref().map(|entry| entry.tcb.generation))
        .ok_or("thread not found")?;
    start_thread_identity(thread_idx, generation)
}

pub fn start_thread_identity(
    thread_idx: usize,
    generation: u64,
>>>>>>> origin/solo-integration
) -> Result<(), &'static str> {
    loop {
        let cpu = {
            let thread = THREADS[thread_idx].lock();
            match thread.as_ref() {
                Some(entry) if entry.tcb.generation == generation => {
                    entry.tcb.assigned_cpu as usize
                }
                Some(_) => return Err("stale thread identity"),
                None => return Err("thread not found"),
            }
        };

        let mut q = CORE_QUEUES[cpu].lock();
        let mut thread = THREADS[thread_idx].lock();
        let entry = thread.as_mut().ok_or("thread not found")?;
        if entry.tcb.generation != generation {
            return Err("stale thread identity");
        }

        if entry.tcb.assigned_cpu as usize != cpu {
            drop(thread);
            drop(q);
            continue;
        }

        if let Some(expected_gen) = expected_generation {
            if entry.tcb.generation != expected_gen {
                return Err("thread incarnation changed since the capability probe");
            }
        }
        // a-tcb-corr (F-TCB-1-3): never re-admit a marked thread — a
        // REVOKE cap's START in the mark→reap window must not re-queue
        // the zombie.
        if entry.tcb.dying {
            return Err("cannot start a dying thread");
        }

        if entry.tcb.context.rip == 0 {
            return Err("thread has not been configured");
        }
        if entry.tcb.dying {
            return Err("thread is being deleted");
        }

        if entry.tcb.state != ThreadState::Inactive && entry.tcb.state != ThreadState::Suspended {
            return Err("thread is already started/active");
        }

        // corr-w25-ipc-doors (F-IT-REV-3): TCB_START is the second
        // Suspended->Ready door -- a suspended reply-waiter re-admitted
        // here resumes its SYS_CALL consume chain with no flag armed
        // (suspend deliberately skipped the cancel arm on the standing
        // pairing), so word0 would be the saved syscall number: the
        // audited phantom. Resolve the residue under this hold exactly
        // as resume_thread_inner does: the pairing dies, the reply-lost
        // arm reports SYS_ERR_IPC_REPLY_LOST on the consume, and the
        // stale deadline is disarmed. A standing `pending_ipc` IS the
        // delivered reply -- no loss flag fires.
        if entry.tcb.reply_thread.is_some() {
            entry.tcb.reply_thread = None;
            entry.tcb.ipc_deadline = 0;
            if entry.tcb.pending_ipc.is_none() {
                entry.tcb.ipc_reply_lost = true;
            }
        }

        entry.tcb.state = ThreadState::Ready;
<<<<<<< HEAD
        // corr-w25-sched-affinity-wake (F-SCHED-13): a start inside an
        // open budget period must not reset `remaining`/`period_start`
        // -- top up only at the rollover edge.
        entry.sched_ctx.check_replenish(q.local_ticks);
        let pri = entry.tcb.priority as usize;
=======
        entry.sched_ctx.replenish(q.local_ticks);
        let identity = identity_of(entry, thread_idx);
>>>>>>> origin/solo-integration
        drop(thread);
        if !push_ready_checked_inner(&mut q, cpu, thread_idx, identity) {
            return Err("thread changed while starting");
        }
        drop(q);
        r01e_trace_tcb("TCB_ENQUEUE", thread_idx);
        // corr-w25-sched-affinity-wake (F-SCHED-14): publish-then-kick
        // -- a started thread queued on a halted remote core is picked
        // on the IPI, not at the next unrelated IRQ.
        let my_cpu = crate::mm::tlb::current_cpu_index();
        if cpu != my_cpu
            && veridian_shared::sched_gate::cpu_online(
                crate::mm::tlb::online_cpus_mask(),
                cpu,
            )
        {
            // SAFETY: callee contract -- IPI via the mapped LAPIC window.
            unsafe {
                crate::arch::x86_64::smp::send_preemption_ipi(
                    crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(cpu as u8)
                        .expect("scheduler target must be a logical CPU"),
                );
            }
        }
        return Ok(());
    }
}

/// Resume thread from faulted state.
///
/// `expected_generation` — a-tcb-corr (F-TCB-1-4) incarnation
/// discipline, checked inside the mutation hold.
pub fn fault_reply_thread(
    thread_idx: usize,
    action: u64,
    restart_entry: Option<u64>,
    fault_patch: Option<FaultPatchRequest>,
    expected_generation: Option<u64>,
) -> Result<(), &'static str> {
    // fix-w25-sched-smp (F-SCHED-4): the queue/thread holds inside are
    // IRQ-atomic -- same IF=1-reachability class as unblock.
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        fault_reply_thread_inner(
            thread_idx,
            action,
            restart_entry,
            fault_patch,
            expected_generation,
        )
    })
}

fn fault_reply_thread_inner(
    thread_idx: usize,
    action: u64,
    restart_entry: Option<u64>,
    fault_patch: Option<FaultPatchRequest>,
    expected_generation: Option<u64>,
) -> Result<(), &'static str> {
    let generation = THREADS
        .get(thread_idx)
        .and_then(|slot| slot.lock().as_ref().map(|entry| entry.tcb.generation))
        .ok_or("thread not found")?;
    fault_reply_thread_identity(thread_idx, generation, action, restart_entry, fault_patch)
}

pub fn fault_reply_thread_identity(
    thread_idx: usize,
    generation: u64,
    action: u64,
    restart_entry: Option<u64>,
    fault_patch: Option<FaultPatchRequest>,
) -> Result<(), &'static str> {
    loop {
        let (cpu, state) = {
            let thread = THREADS[thread_idx].lock();
<<<<<<< HEAD
            let entry = thread.as_ref().ok_or("thread not found")?;
            (entry.tcb.assigned_cpu as usize, entry.tcb.state)
=======
            match thread.as_ref() {
                Some(entry) if entry.tcb.generation == generation => {
                    entry.tcb.assigned_cpu as usize
                }
                Some(_) => return Err("stale thread identity"),
                None => return Err("thread not found"),
            }
>>>>>>> origin/solo-integration
        };

        // a-ipc-corr (F-IPC-1-7): a faulted thread's stale IPC queue
        // links die on every fault-reply action — field-clear parity
        // with the other faulted-state leftovers (the delete_thread
        // :3619 shape). Runs with no scheduler locks held because
        // CAP_SPACE must never nest under CQ+THREADS; a concurrent
        // suspend that lands inside the gap flips the state check
        // below to Err, so the mark is never overwritten.
        if state == ThreadState::Faulted || state == ThreadState::BlockedOnException {
            crate::cap::space::remove_thread_from_ipc_queues(thread_idx);
        }

        let mut q = CORE_QUEUES[cpu].lock();
        let mut thread = THREADS[thread_idx].lock();
        let entry = thread.as_mut().ok_or("thread not found")?;
        if entry.tcb.generation != generation {
            return Err("stale thread identity");
        }

        if entry.tcb.assigned_cpu as usize != cpu {
            drop(thread);
            drop(q);
            continue;
        }

<<<<<<< HEAD
        if let Some(expected_gen) = expected_generation {
            if entry.tcb.generation != expected_gen {
                return Err("thread incarnation changed since the capability probe");
            }
        }
        // a-tcb-corr (F-TCB-1-3): a Faulted→Ready reply is a
        // re-admission path — refuse it on a marked thread.
        if entry.tcb.dying {
            return Err("cannot fault-reply a dying thread");
        }

=======
        if entry.tcb.dying {
            return Err("thread is being deleted");
        }
>>>>>>> origin/solo-integration
        if entry.tcb.state != ThreadState::Faulted
            && entry.tcb.state != ThreadState::BlockedOnException
        {
            return Err("thread is not faulted or blocked on exception");
        }

        // a-ipc-corr (F-IPC-1-7): the faulted thread's reply-chain
        // fields die with its fault — a stale `reply_thread` would
        // suppress the suspend cancel-arm's gate and feed the reply
        // legs a forged pairing; a stale `reply_owed` would pair a
        // reply to a dead wait. Same parity as delete_thread.
        entry.tcb.reply_thread = None;
        entry.tcb.reply_owed = None;

        let ready_priority = match action {
            0 => {
                // Restart policy: park in Inactive
                entry.tcb.pending_ipc = None;
                entry.tcb.pending_send_error = None;
                entry.tcb.notification_bits = 0;
                entry.tcb.ipc_notified = false;
                entry.tcb.fault_snapshot = None;
                entry.tcb.state = ThreadState::Inactive;
                // ADR-0013 / exit-status-r1-corr (F-ES1-2): the park is
                // terminal — the thread never runs again and the erase
                // is deferred to the reaper's sweep, so stamp the kill
                // record here (EXIT_STATUS is a leaf lock; CQ+THREADS
                // held). First-terminal-wins leaves an earlier FAULTED
                // word standing.
                record_exit_status(
                    thread_idx,
                    entry.tcb.generation,
                    (crate::syscall::EXIT_CLASS_KILLED << 32)
                        | crate::syscall::EXIT_REASON_FAULT_REPLY_PARK,
                );
                None
            }
            1 => {
                // Resume policy: retry current context
                entry.tcb.fault_snapshot = None;
                entry.tcb.state = ThreadState::Ready;
                // corr-w25-sched-affinity-wake (F-SCHED-13): the
                // re-admission rides the rollover edge -- an open
                // budget window keeps `remaining`/`period_start`.
                entry.sched_ctx.check_replenish(q.local_ticks);
                Some(entry.tcb.priority)
            }
            2 => {
                // Restart-at policy
                let entry_point = restart_entry.ok_or("fault reply restart entry required")?;
                let user_stack_top = entry
                    .tcb
                    .fault_snapshot
                    .map(|s| s.rsp)
                    .unwrap_or(entry.tcb.context.rsp);
                let user_rflags = entry.tcb.fault_snapshot.map(|s| s.rflags).unwrap_or(0x202);
                let user_rax = entry.tcb.fault_snapshot.map(|s| s.rax).unwrap_or(0);

                entry.switch_ctx = crate::arch::Context::new_user_thread_with_state(
                    entry.tcb.kernel_stack_top,
                    entry_point,
                    user_stack_top,
                    user_rflags,
                    user_rax,
                    0, // RDI
                    0, // RSI
                );
                entry.tcb.context =
                    super::tcb::CpuContext::new_user(entry_point, user_stack_top, 0);
                entry.tcb.context.rflags = user_rflags;
                entry.tcb.context.rax = user_rax;
                entry.tcb.pending_ipc = None;
                entry.tcb.pending_send_error = None;
                entry.tcb.notification_bits = 0;
                entry.tcb.ipc_notified = false;
                entry.tcb.fault_snapshot = None;
                entry.tcb.state = ThreadState::Ready;
                // corr-w25-sched-affinity-wake (F-SCHED-13): the
                // re-admission rides the rollover edge -- an open
                // budget window keeps `remaining`/`period_start`.
                entry.sched_ctx.check_replenish(q.local_ticks);
                Some(entry.tcb.priority)
            }
            3 => {
                // Patch context policy
                let patch = fault_patch.ok_or("fault context patch payload required")?;
                let snapshot = entry
                    .tcb
                    .fault_snapshot
                    .ok_or("fault snapshot not available")?;

                let new_rip = if (patch.mask & FAULT_PATCH_RIP) != 0 {
                    patch.rip
                } else {
                    snapshot.rip
                };
                let new_rsp = if (patch.mask & FAULT_PATCH_RSP) != 0 {
                    patch.rsp
                } else {
                    snapshot.rsp
                };
                let new_rflags = if (patch.mask & FAULT_PATCH_RFLAGS) != 0 {
                    patch.rflags
                } else {
                    snapshot.rflags
                };
                let new_rax = if (patch.mask & FAULT_PATCH_RAX) != 0 {
                    patch.rax
                } else {
                    snapshot.rax
                };

                entry.switch_ctx = crate::arch::Context::new_user_thread_with_state(
                    entry.tcb.kernel_stack_top,
                    new_rip,
                    new_rsp,
                    new_rflags,
                    new_rax,
                    0, // RDI
                    0, // RSI
                );
                entry.tcb.context = super::tcb::CpuContext::new_user(new_rip, new_rsp, 0);
                entry.tcb.context.rflags = new_rflags;
                entry.tcb.context.rax = new_rax;
                entry.tcb.pending_ipc = None;
                entry.tcb.pending_send_error = None;
                entry.tcb.notification_bits = 0;
                entry.tcb.ipc_notified = false;
                entry.tcb.fault_snapshot = None;
                entry.tcb.state = ThreadState::Ready;
                // corr-w25-sched-affinity-wake (F-SCHED-13): the
                // re-admission rides the rollover edge -- an open
                // budget window keeps `remaining`/`period_start`.
                entry.sched_ctx.check_replenish(q.local_ticks);
                Some(entry.tcb.priority)
            }
            _ => return Err("invalid fault reply action"),
        };

<<<<<<< HEAD
        // IPC-FASE3: the faulted thread's reply fields died above on
        // EVERY action — its reply channel is demolished regardless of
        // whether it restarts, so its reply-waiting clients resolve the
        // typed loss now rather than park until their deadline fires.
        // Both scheduler locks must be dropped before the sweep (it
        // takes THREADS slots and CORE_QUEUES itself).
        drop(thread);
        if let Some(priority) = ready_priority {
            push_ready_back_inner(&mut q, priority as usize, thread_idx);
=======
        if let Some(_priority) = ready_priority {
            let identity = identity_of(entry, thread_idx);
            drop(thread);
            if !push_ready_checked_inner(&mut q, cpu, thread_idx, identity) {
                return Err("thread changed while delivering fault reply");
            }
>>>>>>> origin/solo-integration
        }
        drop(q);
        // corr-w25-sched-affinity-wake (F-SCHED-14): publish-then-kick
        // -- a resumed/restarted faultee queued remote wakes the halted
        // destination on the IPI, not at the next unrelated IRQ. Only
        // when the action actually re-queued (action 0 parks Inactive).
        if ready_priority.is_some() {
            let my_cpu = crate::mm::tlb::current_cpu_index();
            if cpu != my_cpu
                && veridian_shared::sched_gate::cpu_online(
                    crate::mm::tlb::online_cpus_mask(),
                    cpu,
                )
            {
                // SAFETY: callee contract -- IPI via the mapped LAPIC window.
                unsafe {
                    crate::arch::x86_64::smp::send_preemption_ipi(
                        crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(
                            cpu as u8,
                        )
                        .expect("scheduler target must be a logical CPU"),
                    );
                }
            }
        }
        wake_reply_waiters_of(thread_idx);
        return Ok(());
    }
}

/// Delete a thread.
<<<<<<< HEAD
///
/// `expected_generation` — a-tcb-corr (F-TCB-1-4) incarnation
/// discipline: a bound door's probe carries the bound record's
/// (idx, generation); both the preflight and the authoritative hold
/// re-check it, so an erase+recycle between probe and use can never
/// delete the slot's next occupant. Internal callers pass `None`.
///
/// exit-status-r1-corr (F-ES1-2) + r2-corr (F-ES1R1-1): a successful
/// internal delete is a terminal KILLED transition — the impl stamps
/// `KILLED | EXIT_REASON_KERNEL_TEARDOWN` inside the erase hold so the
/// reaping surface observes the real class instead of `exited(0)`.
pub fn delete_thread(
    thread_idx: usize,
    expected_generation: Option<u64>,
) -> Result<(), &'static str> {
    delete_thread_impl(
        thread_idx,
        expected_generation,
        false,
        crate::syscall::EXIT_REASON_KERNEL_TEARDOWN,
    )
}

/// The SYS_TCB_DELETE door's delete — identical gates to
/// `delete_thread`, but the in-erase stamp carries
/// `EXIT_REASON_TCB_DELETE` (the caller authored the kill through the
/// capability door). The arm's own post-delete `record_exit_status`
/// is the same-word same-key write — a no-op under
/// first-terminal-wins, kept for the pin/audit trail.
pub fn delete_thread_door(
    thread_idx: usize,
    expected_generation: Option<u64>,
) -> Result<(), &'static str> {
    delete_thread_impl(
        thread_idx,
        expected_generation,
        false,
        crate::syscall::EXIT_REASON_TCB_DELETE,
    )
}

/// The pending-exit reaper's own erase. Its COMMITTED record is the
/// reaper's to consume, so the door-facing committed-exit refusal
/// (F-TCB-1-5) must not refuse it — every other gate (incarnation,
/// migration, switch slot, vCPU) still stands. The in-erase stamp writes
/// `KILLED | EXIT_REASON_KERNEL_TEARDOWN`: when the victim's own
/// EXITED/FAULTED record already stands, first-terminal-wins makes the
/// stamp a no-op (F-ES1-2 — it can never misreport a recorded death);
/// when the victim was erased inside the commit→stamp window
/// (R-CLASS3-R2-3 — a deleter's mark plus the victim's tick-park
/// before its own `record_exit_status` ran), it is the only record
/// the death gets.
fn delete_thread_reaping(
    thread_idx: usize,
    expected_generation: Option<u64>,
) -> Result<(), &'static str> {
    delete_thread_impl(thread_idx, expected_generation, true, 0)
}

/// `kill_reason` (exit-status-r1-corr / F-ES1-2): the KILLED-class
/// `code` stamped inside the erase hold on the door/internal path.
/// The reaper arm stamps its own `KILLED | EXIT_REASON_KERNEL_TEARDOWN`
/// under first-terminal-wins (R-CLASS3-R2-3) — its `kill_reason`
/// argument stays unused.
fn delete_thread_impl(
    thread_idx: usize,
    expected_generation: Option<u64>,
    reaping: bool,
    kill_reason: u64,
) -> Result<(), &'static str> {
    // fix-w25-sched-smp (F-SCHED-4): the preflight + loop holds inside
    // are IRQ-atomic -- the reaper/drain paths are IF=1-reachable.
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        delete_thread_impl_inner(thread_idx, expected_generation, reaping, kill_reason)
    })
}

fn delete_thread_impl_inner(
    thread_idx: usize,
    expected_generation: Option<u64>,
    reaping: bool,
    kill_reason: u64,
) -> Result<(), &'static str> {
    // AUD-055 (PLAN-PHASE8 8.3) preflight: a thread whose register save is
    // still deferred (mid switch-out) must not enter the dying path at all.
    // The authoritative gate re-checks under both scheduler locks in the
    // loop below; this preflight only avoids poisoning a live thread with a
    // dying mark that the loop would then have to undo.
    {
        let thread = THREADS[thread_idx].lock();
        let entry = thread.as_ref().ok_or("thread not found")?;
        if entry.tcb.switch_out_pending.is_some() {
            return Err("thread is mid switch-out (register save pending)");
        }
        // §9.4/A3 preflight: a runner holding (or about to take) a vCPU
        // latch must not be poisoned with a dying mark.  Authoritative
        // re-check under both scheduler locks follows below.
        if entry.tcb.active_vcpu.load(Ordering::Acquire) != 0 {
            return Err("thread is inside a vCPU run");
        }
        // a-tcb-corr (F-TCB-1-4): a bound door's probe names an
        // incarnation — refuse before the mark lands on the recycled
        // slot's next occupant. Authoritative re-check below.
        if let Some(expected_gen) = expected_generation {
            if entry.tcb.generation != expected_gen {
                return Err("thread incarnation changed since the capability probe");
            }
        }
        // a-tcb-corr (F-TCB-1-1): a mailbox may be in flight naming
        // this slot — refuse typed rather than strand its delivery
        // onto the slot's next occupant. The migration completes or
        // rolls back, then delete proceeds.
        if entry.tcb.is_migrating {
            return Err("thread has a migration in flight");
        }
        // a-tcb-corr (F-TCB-1-5): a COMMITTED pending-exit record is
        // the reaper's lifecycle — a door delete must not erase the
        // slot its recorded destroy names. The commit survives; the
        // door retries once the reaper has consumed it. The reaper's
        // own erase is exempt.
        if !reaping && pending_exit_committed(thread_idx) {
            return Err("thread has a committed pending exit — teardown is the reaper's");
        }
    }

    // T2: mark the TCB as dying before any queue access. Once this bit is
    // visible, no endpoint queue can re-enqueue this thread, and the slot
    // cannot be reused until delete_thread finishes and the slot is erased.
    // i1-corr2/M-I1-1: the mark is not exclusively ours — SYS_PROCESS_EXIT
    // authors the same field (syscall/mod.rs `tcb.dying = true`) before
    // blocking its thread Inactive. Capture the pre-mark value so the
    // fail-closed undos below restore only what THIS mark changed: a
    // refused delete revokes its own mark and leaves the exit path's
    // standing, so the reaper's `dying && Inactive` still fires.
    let was_dying;
    // a-tcb-corr (F-TCB-1-4): the marked incarnation's generation is
    // captured with the mark — the post-erase unbind sweep clears only
    // records still naming THIS (idx, gen), so a fresh re-bind of the
    // recycled index is never over-cleared.
    let dead_generation;
    {
        let mut thread = THREADS[thread_idx].lock();
        let entry = thread.as_mut().ok_or("thread not found")?;
        was_dying = entry.tcb.dying;
        dead_generation = entry.tcb.generation;
        entry.tcb.dying = true;
    }

    // Purge the thread from every IPC/notification queue while holding NO
    // scheduler lock (CAP_SPACE must never be taken under a THREADS/CORE_QUEUES
    // lock). This is called unconditionally; the inner backstop below is kept.
    // w25-sys2-atomicity (F-SYS2-1): pinned to the tombstoned
    // incarnation -- the check and the sweep are split-lock, so the
    // sweep only runs while the slot still carries the deleted thread.
    if THREADS[thread_idx]
        .lock()
        .as_ref()
        .map(|entry| entry.tcb.generation == dead_generation)
        .unwrap_or(false)
    {
        crate::cap::space::remove_thread_from_ipc_queues(thread_idx);
    }

    // The cap-space TCB objects bound to this thread record only the
    // table index — the index is about to be freed and may carry a
    // different thread before the bindings are cleared, so identity
    // (each object's registry id) is captured while the thread still
    // occupies it. A thread may carry SEVERAL bound objects —
    // SYS_TCB_CREATE's own bind plus every probe's scratch-TCB bind
    // (a-i1-corr/A-I1-1: the first-hit capture left the rest
    // stale-bound to the recycled index) — and all must be swept.
    // `delete_thread` may still fail-closed below, and the bindings
    // must stay intact for a live thread, so the clear itself waits
    // until after the erase lands. CAP_SPACE is taken here with no
    // scheduler locks held — the same discipline as the purge above.
    let mut bound_tcb_objects = [0u64; crate::cap::space::MAX_REGISTRY_TCBS];
    let bound_tcb_count = crate::cap::space::tcb_objects_bound_to_thread(
        thread_idx,
        dead_generation,
        &mut bound_tcb_objects,
    );

    // IPC-FASE4 (decision B.11): the dying mark kills the bound
    // notification pairing too — the thread can never take a bound
    // signal again, and a suspended thread's binding survives ONLY
    // while it lives. Cleared under CAP_SPACE (no scheduler locks
    // held — the same discipline as the purge above), both halves,
    // generation-exact like the tcb-object sweep.
    crate::cap::space::clear_bound_notification_for_thread(thread_idx, dead_generation);

    loop {
        let (cpu, state) = {
            let thread = THREADS[thread_idx].lock();
            let entry = thread.as_ref().ok_or("thread not found")?;
            (entry.tcb.assigned_cpu as usize, entry.tcb.state)
        };

        if state != ThreadState::Running && state != ThreadState::Ready {
            // w25-sys2-atomicity (F-SYS2-1): the backstop purge rides
            // the tombstoned incarnation too -- a recycled slot is a
            // different thread and its queue position is not ours to
            // take.
            if THREADS[thread_idx]
                .lock()
                .as_ref()
                .map(|entry| entry.tcb.generation == dead_generation)
                .unwrap_or(false)
            {
                crate::cap::space::remove_thread_from_ipc_queues(thread_idx);
            }
        }

        let mut q = CORE_QUEUES[cpu].lock();
        let mut thread = THREADS[thread_idx].lock();
        let entry = thread.as_mut().ok_or("thread not found")?;

        if entry.tcb.assigned_cpu as usize != cpu {
            drop(thread);
            drop(q);
            continue;
        }

        // a-tcb-corr (F-TCB-1-4): the probe's incarnation must still own
        // the slot — a recycled occupant is refused before any state is
        // unlinked, and the mark below restores on the innocent.
        if let Some(expected_gen) = expected_generation {
            if entry.tcb.generation != expected_gen {
                entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)
                    || pending_exit_committed_for(
                        thread_idx,
                        entry.tcb.vspace_root,
                        entry.tcb.vspace_generation,
                    );
                drop(thread);
                drop(q);
                return Err("thread incarnation changed since the capability probe");
            }
        }

        // a-tcb-corr (F-TCB-1-5): a COMMITTED pending-exit record is the
        // reaper's lifecycle — erase+release would strand its recorded
        // VSpace. Refuse typed; the commit survives. The reaper's own
        // erase (reaping) is the sole exception.
        if !reaping && pending_exit_committed(thread_idx) {
            entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)
                || pending_exit_committed_for(
                    thread_idx,
                    entry.tcb.vspace_root,
                    entry.tcb.vspace_generation,
                );
            drop(thread);
            drop(q);
            return Err("thread has a committed pending exit — teardown is the reaper's");
        }

        // a-tcb-corr (F-TCB-1-1): a mailbox message may still be in
        // flight naming this slot — the drain's revalidation reads
        // is_migrating and would deliver the slot's NEXT occupant to a
        // stale destination. Refuse while the flight is live.
        if entry.tcb.is_migrating {
            entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)
                || pending_exit_committed_for(
                    thread_idx,
                    entry.tcb.vspace_root,
                    entry.tcb.vspace_generation,
                );
            drop(thread);
            drop(q);
            return Err("thread has a migration in flight");
        }

        // AUD-055 authoritative gate: while the thread still owns this core's
        // switch slot — it is `q.current` (executing here, or its state was
        // published but the switch has not happened) or its register save is
        // deferred (`switch_out_pending`) — deletion must fail closed. A
        // refused delete must leave a live thread fully functional, so the
        // T2 dying mark is undone before returning. i1-corr2 ruling + the
        // i2-corr committed-flag discipline: undo to the SAVED flag OR-ed
        // with a standing COMMITTED pending-exit record — once the exit
        // path committed (`mark_dying_commit_pending_exit` flipped the
        // record's committed bit inside the same THREADS hold) the mark
        // is irrevocable by any
        // deleter's undo (the straddler arm: a deleter marking pre-mark
        // but restoring inside the mark→block_current gap keeps the exit's
        // mark standing). A speculative record reads false — a refusal
        // inside the record→destroy-fail→release window revokes only this
        // mark (M-I2-1's inverse stays closed).
        // class3-r2-corr (R-CLASS3-R1-2): the restore is occupant-keyed —
        // `was_dying` only applies while the MARKED incarnation still
        // owns the slot (generation match), and a committed record keeps
        // `dying` only when it names THIS occupant's (vspace,
        // generation). A stale committed record a previous owner left
        // standing can no longer poison a recycled occupant — which would
        // defeat the sweep's `!dying && *committed` drain arm and wedge
        // the live thread's re-enqueue.
        if entry.tcb.switch_out_pending.is_some() || q.current == Some(thread_idx) {
            entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)
                || pending_exit_committed_for(
                    thread_idx,
                    entry.tcb.vspace_root,
                    entry.tcb.vspace_generation,
                );
            drop(thread);
            drop(q);
            return Err("thread owns a core switch slot (current or mid switch-out)");
        }

        // §9.4/A3 authoritative gate: the thread has entered (or is in the
        // process of entering) a vCPU run.  Undo the T2 dying mark and refuse
        // so the runner can return and clear `active_vcpu` itself.
        if entry.tcb.active_vcpu.load(Ordering::Acquire) != 0 {
            entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)
                || pending_exit_committed_for(
                    thread_idx,
                    entry.tcb.vspace_root,
                    entry.tcb.vspace_generation,
                );
            drop(thread);
            drop(q);
            return Err("thread is inside a vCPU run (authoritative gate)");
        }

        match entry.tcb.state {
            ThreadState::Running => {
                // Unreachable while the gate above stands (a Running thread
                // is always current on its core); kept as belt-and-braces.
                entry.tcb.dying = (entry.tcb.generation == dead_generation && was_dying)
                    || pending_exit_committed_for(
                        thread_idx,
                        entry.tcb.vspace_root,
                        entry.tcb.vspace_generation,
                    );
                return Err("cannot delete running thread");
            }
            ThreadState::Ready => {
                drop(thread);
                remove_from_ready_queues_inner(&mut q, thread_idx);
                thread = THREADS[thread_idx].lock();
            }
            ThreadState::Inactive
            | ThreadState::Suspended
            | ThreadState::BlockedOnSend
            | ThreadState::BlockedOnReceive
            | ThreadState::BlockedOnNotification
            | ThreadState::Faulted
            | ThreadState::BlockedOnException
            | ThreadState::BlockedOnReclaim => {}
        }

        let entry = thread.as_mut().ok_or("thread not found")?;
        // C2-D7 (feature `pi-inheritance`): capture the dying thread's
        // recorded donation edge before the fields are cleared; the release
        // runs after both scheduler locks are dropped below.
        #[cfg(feature = "pi-inheritance")]
        let pi_dead_link = entry.tcb.pi_donated_to.take();
        entry.tcb.pending_ipc = None;
        entry.tcb.pending_send_error = None;
        entry.tcb.reply_thread = None;
        entry.tcb.reply_owed = None;
        entry.tcb.notification_bits = 0;
        entry.tcb.ipc_notified = false;
        entry.tcb.prev_ready = None;
        entry.tcb.next_ready = None;
        entry.tcb.prev_blocked = None;
        entry.tcb.next_blocked = None;
        entry.tcb.blocked_on = None;
        entry.tcb.ipc_wait_cancelled = false;
        entry.tcb.ipc_reply_lost = false;
        entry.tcb.active_on_cpu = None;
        // IPC-FASE1: the erased thread's IPC-buffer binding dies with
        // the slot — the binding itself is the frame's reclaim pin, so
        // nothing releases here.
        entry.tcb.ipc_buffer = None;
=======
pub fn delete_thread(thread_idx: usize) -> Result<(), &'static str> {
    let identity = THREADS
        .get(thread_idx)
        .and_then(|slot| {
            slot.lock()
                .as_ref()
                .map(|entry| identity_of(entry, thread_idx))
        })
        .ok_or("thread not found")?;
    delete_thread_identified(identity)
}

/// Delete exactly the TCB occupant named by `identity`.
///
/// Phase 1 publishes Inactive+dying under the TCB lock, so no claim, wake,
/// migration or reply path can act on it afterwards. Phase 2 purges endpoint
/// queues under CAP_SPACE with no scheduler lock. Phase 3 removes the run-queue
/// links and erases the slot only when the quiescence and transient-user
/// counters are clear; a busy delete returns and is retried by the caller
/// (reaper) rather than waiting while holding a scheduler lock.
pub fn delete_thread_identified(identity: TcbIdentity) -> Result<(), &'static str> {
    delete_thread_identified_inner(identity, false)
}

/// Delete a TCB whose VSpace teardown already reclaimed (or permanently
/// leaked) its mapped frames. The provisioned stack must not be unmapped or
/// freed a second time.
pub fn delete_thread_identified_after_vspace_destroy(
    identity: TcbIdentity,
) -> Result<(), &'static str> {
    delete_thread_identified_inner(identity, true)
}

fn delete_thread_identified_inner(
    identity: TcbIdentity,
    vspace_already_destroyed: bool,
) -> Result<(), &'static str> {
    let thread_idx = identity.index;
    if thread_idx >= MAX_THREADS {
        return Err("invalid thread index");
    }

    {
        let mut thread = THREADS[thread_idx].lock();
        let entry = thread.as_mut().ok_or("thread not found")?;
        if !identity.matches(thread_idx, entry.tcb.generation) {
            return Err("stale thread identity");
        }
        match lifetime::delete_admissible(
            entry.tcb.state,
            entry.tcb.active_on_cpu,
            entry.tcb.users,
            entry.tcb.dying,
        ) {
            Ok(()) => {}
            Err(lifetime::LifecycleError::UsersActive) => {
                DELETE_BUSY.fetch_add(1, Ordering::Relaxed);
                return Err("thread has active users");
            }
            Err(_) => {
                DELETE_BUSY.fetch_add(1, Ordering::Relaxed);
                return Err("cannot delete an active thread");
            }
        }
        entry.tcb.dying = true;
        entry.tcb.deferred_wake = false;
        entry.tcb.state = ThreadState::Inactive;
        entry.tcb.switch_out = None;
        entry.tcb.pending_ipc = None;
        entry.tcb.pending_send_error = None;
        entry.tcb.clear_reply_target();
        entry.tcb.notification_bits = 0;
    }
>>>>>>> origin/solo-integration

    crate::cap::space::remove_thread_from_ipc_queues(thread_idx);

    let cpu = {
        let thread = THREADS[thread_idx].lock();
        match thread.as_ref() {
            Some(entry) if identity.matches(thread_idx, entry.tcb.generation) => {
                entry.tcb.assigned_cpu as usize
            }
            Some(_) => return Err("stale thread identity"),
            None => return Ok(()),
        }
    };
    if !placement::valid_cpu(cpu) {
        return Err("thread has an invalid CPU placement");
    }

    let provisioned_stack = {
        let mut q = CORE_QUEUES[cpu].lock();
        remove_from_ready_queues_inner(&mut q, thread_idx);
        let mut thread = THREADS[thread_idx].lock();
        let Some(entry) = thread.as_mut() else {
            return Ok(());
        };
        if !identity.matches(thread_idx, entry.tcb.generation) {
            return Err("stale thread identity");
        }
        if entry.tcb.users != 0 {
            DELETE_BUSY.fetch_add(1, Ordering::Relaxed);
            return Err("thread has active users");
        }
        if entry.tcb.state.is_active() || entry.tcb.active_on_cpu.is_some() {
            DELETE_BUSY.fetch_add(1, Ordering::Relaxed);
            return Err("cannot erase a non-quiescent thread");
        }
        let stack = entry.tcb.provisioned_user_stack.map(|phys| {
            (
                entry.tcb.vspace_root,
                entry.tcb.vspace_generation,
                phys,
                entry.tcb.provisioned_user_stack_va,
            )
        });
<<<<<<< HEAD

        // class3-r3-corr (R-CLASS3-R2-2): capture the ERASED occupant's
        // vspace identity for the post-erase release — the index is
        // live for reissue across the erase→release gap, and the
        // release must hit only a record minted for THIS incarnation,
        // never a recycled occupant's fresh speculative one.
        let erased_vspace = entry.tcb.vspace_root;
        let erased_vspace_gen = entry.tcb.vspace_generation;

        // Free the slot and release BOTH scheduler locks before any VMM
        // edit: unmap_page takes the page-table edit lock and the TLB
        // coordinator, and holding THREADS/CORE_QUEUES across that edit
        // closes an AB-BA cycle with the shootdown completion path.
        // exit-status-r2-corr (F-ES1R1-1): stamp-then-erase — every
        // erase's `KILLED`-class record lands inside THIS CQ+THREADS
        // hold ahead of the slot clear (EXIT_STATUS is leaf-ordered —
        // the fault-reply park already takes it under CQ+THREADS), past
        // every fail point, so no observer can see the index erased
        // with its record absent. class3-r3-corr (R-CLASS3-R2-3): the
        // reaper's erase stamps too — `KILLED | EXIT_REASON_KERNEL_
        // TEARDOWN` is a first-terminal-wins no-op while the victim's
        // own EXITED/FAULTED stands, and is the ONLY record a
        // committed-but-unstamped exit gets (a deleter's mark plus the
        // victim's tick-park inside the commit→stamp window strands the
        // dying+Inactive incumbent before its `record_exit_status`
        // runs). (F-ES1-2's concern — misreporting over a standing
        // terminal record — is exactly what first-terminal-wins
        // forbids.)
        match reaping {
            true => record_exit_status(
                thread_idx,
                dead_generation,
                (crate::syscall::EXIT_CLASS_KILLED << 32)
                    | crate::syscall::EXIT_REASON_KERNEL_TEARDOWN,
            ),
            false => record_exit_status(
                thread_idx,
                dead_generation,
                (crate::syscall::EXIT_CLASS_KILLED << 32) | kill_reason,
            ),
        }
=======
        entry.tcb.prev_ready = None;
        entry.tcb.next_ready = None;
        entry.tcb.prev_blocked = None;
        entry.tcb.next_blocked = None;
        entry.tcb.active_on_cpu = None;
        entry.tcb.switch_out = None;
        // Erase under the same lock that validated the identity: a subsequent
        // occupant gets a fresh generation and cannot match this identity.
>>>>>>> origin/solo-integration
        *thread = None;
        stack
    };

<<<<<<< HEAD
        // IPC-FASE3: the slot is erased — its reply channel is dead
        // regardless of which teardown path got here (door delete,
        // internal teardown, reaper erase). Wake the reply-waiting
        // clients with `SYS_ERR_IPC_REPLY_LOST` post-hold.
        wake_reply_waiters_of(thread_idx);

        // n-U-2: the erased slot's IoPort ranges died with it — re-poll
        // the UART claim invariant (no scheduler locks held here).
        crate::serial::uart_claim_poll();

        // F-ARCH-REV-1-2 (arch-r1-corr): retire the deleted index's FPU
        // owner record on EVERY core's queue — the record lives on
        // whichever CPU the thread last ran FPU state on, which is not
        // necessarily its assigned_cpu after migration. A stale record
        // would refuse a remote `ensure_fpu_saved` indefinitely (the
        // migrate/affinity doors stay fail-closed while the owner CPU
        // stays FPU-quiet) and let the next #NM on that CPU write the
        // dead thread's live registers into the recycled occupant's
        // save area. Each queue lock is taken bare — no scheduler lock
        // is held here.
        for queue in CORE_QUEUES.iter() {
            let mut guard = queue.lock();
            if guard.fpu_owner == Some(thread_idx) {
                guard.fpu_owner = None;
            }
        }

        // i1-corr2/M-I1-1 (ii): a successful erase releases the erased
        // index's pending-exit record. A kill landing inside the unreaped
        // Inactive window (exit marked dying, blocked, reaper not yet
        // fired) erases the thread its record names — without this arm the
        // record + its recorded VSpace strand forever, and ×8 exhausts the
        // table. Released with no scheduler locks held — the record table
        // is its own lock; a no-op when no record exists (the reaper
        // consumed it first, or this thread never recorded one).
        // class3-r1-corr (R-CLASS3-1): the DOOR-facing erase only. The
        // reaper's own erase (`reaping`) must not release — its COMMITTED
        // record has to outlive the erase so reap_exited_thread's
        // `resolved` gate can retain it on a partial destroy. An
        // unconditional release dropped the record before the gate ran,
        // making the retention arm dead code (a dropped record claimed
        // "RETAINED"). The door path is unchanged: a committed record
        // refuses a door erase at the gates above, so this release only
        // ever drains uncommitted/speculative leftovers on a free index.
        // class3-r3-corr (R-CLASS3-R2-2): the release keys the erased
        // occupant's full (idx, vspace, vspace_generation) — a recycled
        // index's fresh record survives the stale drain.
        if !reaping {
            release_pending_exit(thread_idx, erased_vspace, erased_vspace_gen);
        }

        // The index is free: clear EVERY captured cap-space binding so
        // a `bound_tcb_thread_idx` on any of the dead thread's TCB caps
        // fails instead of resolving to whichever thread later
        // occupies the index. Identity-scoped per object — a re-bound
        // object is not touched; CAP_SPACE is taken with no scheduler
        // locks held.
        crate::cap::space::unbind_all_tcb_objects_bound_to(
            &bound_tcb_objects[..bound_tcb_count],
            thread_idx,
            dead_generation,
        );


        // C2-D7 (feature `pi-inheritance`): a dying/exited donor leaves no
        // stale record — release its donation edge on the recorded peer.
        #[cfg(feature = "pi-inheritance")]
        if let Some(peer) = pi_dead_link {
            pi_release_at(thread_idx, peer, 0);
        }

        if let Some((vspace_root, vspace_gen, stack_phys, stack_va)) = provisioned_stack {
            // NEW-2/C2-N1: if the thread's VSpace is already dead
            // (`destroy_vspace` ran first — the process-teardown order is
            // vspace then threads), the stack leaf and its page tables
            // were reclaimed there once. Re-walking them is a UAF and a
            // second free of stack_phys is a double-free — skip both.
            // A live VSpace (lone-thread kill) keeps the old path.
            // C2-N1 tri-state: DESTROYED is proven by a tombstone —
            // skip. NEVER-REGISTERED means the lifecycle is unproven
            // (registry-full at creation or a non-registering path): the
            // page tables may still be live and the stack leaf still
            // mapped, so we defer rather than walk or free — reclaim
            // resolves only if a destroy_vspace later tombstones the
            // root (which reclaims the leaves itself). Fail-closed:
            // the stack frame is retained, never freed under an
            // unproven lifecycle.
            // F-MEM-REV-1-1/-2: generation-exact consult under the same
            // CAP_SPACE hold the unmap+free takes — destroy serializes
            // tombstone+walk there, so the pair is atomic against it.
            let _cap_space = crate::cap::space::CAP_SPACE.lock();
            let registration = if vspace_root == PhysAddr::ZERO {
                crate::mm::vmm::VSpaceRegistration::Registered
            } else {
                crate::mm::vmm::vspace_registration_state_at(vspace_root, vspace_gen)
            };
            match registration {
                crate::mm::vmm::VSpaceRegistration::Destroyed => {
                    crate::serial_println!(
                        "[SCHED] delete_thread: vspace {:#x} already destroyed — provisioned stack {:#x} was reclaimed with the tables",
                        vspace_root.as_u64(),
                        stack_phys.as_u64()
                    );
                }
                crate::mm::vmm::VSpaceRegistration::NeverRegistered => {
                    crate::serial_println!(
                        "[SCHED] delete_thread: vspace {:#x} was never registered — stack {:#x} reclaim DEFERRED (lifecycle unproven)",
                        vspace_root.as_u64(),
                        stack_phys.as_u64()
                    );
                }
                crate::mm::vmm::VSpaceRegistration::Registered => {
                    // fix-w25-fault-entry (F-FE-4): a committed
                    // fastpath consume may still name this thread's
                    // syscall frame across the lock-release boundary
                    // — the sender published (idx,generation) under
                    // its holds and the asm leg consumes `target_kframe`
                    // afterwards. If an armed marker still re-verifies
                    // to THIS incarnation on any CPU, defer the stack
                    // reclaim (retain the frame like the shootdown
                    // arm) rather than free a stack the consume leg
                    // is about to read. The leg clears the marker
                    // itself once the reads complete; the entry
                    // backstop bounds the residual.
                    let consume_in_flight = (0..4).any(|cpu| {
                        let local =
                            unsafe { &*(&raw const crate::arch::x86_64::syscall::CPU_LOCAL[cpu]) };
                        local.fastpath_armed.load(Ordering::Acquire) != 0
                            && local.fastpath_rx_idx.load(Ordering::Acquire)
                                == (thread_idx + 1) as u64
                            && local.fastpath_rx_gen.load(Ordering::Acquire) == dead_generation
                    });
                    if consume_in_flight {
                        crate::serial_println!(
                            "[SCHED] delete_thread: committed fastpath consume in flight — stack {:#x} reclaim DEFERRED (generation re-verify)",
                            stack_phys.as_u64()
=======
    crate::cap::space::unbind_tcb_objects_for(identity);

    if !vspace_already_destroyed {
        if let Some((vspace_root, stack_phys, stack_va)) = provisioned_stack {
            if vspace_root != PhysAddr::ZERO && stack_va != 0 {
                let mut vmm = PageTableManager::new_for_process(vspace_root);
                match vmm.unmap_page(VirtAddr::new(stack_va)) {
                    Ok(_) => {
                        // Reclaim strictly after the acknowledged shootdown.
                        crate::mm::pmm::PMM.lock().free(stack_phys, 0);
                    }
                    Err(crate::mm::vmm::UnmapError::NotMapped) => {
                        // The frame ownership is no longer provable; leaking
                        // is safer than a second free through another path.
                        crate::serial_println!(
                            "[SCHED] delete_thread: stack VA {:#x} was not mapped; frame NOT reclaimed",
                            stack_va
                        );
                    }
                    Err(err) => {
                        crate::serial_println!(
                            "[SCHED] delete_thread: stack shootdown failed ({:?}); stack frame NOT reclaimed",
                            err
>>>>>>> origin/solo-integration
                        );
                    }
                    if vspace_root != PhysAddr::ZERO && stack_va != 0 {
                        let mut vmm = PageTableManager::new_for_process(vspace_root);
                        match vmm.unmap_page(VirtAddr::new(stack_va)) {
                            Ok(_) => {}
                            Err(crate::mm::vmm::UnmapError::NotMapped) => {
                                crate::serial_println!(
                                    "[SCHED] delete_thread: stack VA {:#x} was not mapped",
                                    stack_va
                                );
                            }
                            Err(crate::mm::vmm::UnmapError::ShootdownFailed(phys, e)) => {
                                // PTE removed but the shootdown is unproven on some
                                // CPU: the R0.1D contract forbids reclaiming the
                                // frame. Leak it rather than risk reuse.
                                // F-VSM-REV-2 (corr-w25-fix-vspace-memory-rev):
                                // name the frame + error, re-drive the
                                // acknowledged shootdown once -- only a
                                // persistent wedge still retains the frame.
                                crate::serial_println!(
                                    "[SCHED] delete_thread: stack shootdown failed ({:?}) at {:#x} frame {:#x}; retrying once",
                                    e,
                                    stack_va,
                                    phys.as_u64()
                                );
                                match PageTableManager::retry_vspace_shootdown(
                                    vspace_root,
                                    VirtAddr::new(stack_va),
                                ) {
                                    Ok(()) => {}
                                    Err(e) => {
                                        crate::serial_println!(
                                            "[SCHED] delete_thread: stack frame {:#x} RETAINED ({:?}); stack frame NOT reclaimed",
                                            stack_phys.as_u64(),
                                            e
                                        );
                                        return Ok(());
                                    }
                                }
                            }
                            Err(err) => {
                                crate::serial_println!(
                                    "[SCHED] delete_thread: stack shootdown failed ({:?}); stack frame NOT reclaimed",
                                    err
                                );
                                return Ok(());
                            }
                        }
                    }
                    if let Err(err) = crate::mm::pmm::PMM.lock().free(stack_phys, 0) {
                        crate::serial_println!(
                            "[SCHED] delete_thread: stack frame {:#x} free refused ({:?})",
                            stack_phys.as_u64(),
                            err
                        );
                    }
                }
            }
        }
    }

    Ok(())
}

/// Fastpath context switch bypassing ready queues (for synchronous IPC).
pub fn fastpath_switch(new_idx: usize, old_state: ThreadState) {
    let irq_was_enabled = disable_interrupts();
    let cpu = crate::mm::tlb::current_cpu_index();
    let pending = {
        let mut q = CORE_QUEUES[cpu].lock();
        if let Some(cur_idx) = q.current {
            let begun = {
                let mut current_thread = THREADS[cur_idx].lock();
                match current_thread.as_mut() {
                    Some(entry) => begin_switch_out_locked(
                        entry,
                        cur_idx,
                        cpu,
                        SwitchTarget::Blocked(old_state),
                    )
                    .is_ok(),
                    None => false,
                }
            };
            if begun && claim_blocked_handoff(new_idx, cpu) {
                do_switch_inner(&mut q, cpu, cur_idx, new_idx)
            } else {
                if begun {
                    let mut current_thread = THREADS[cur_idx].lock();
                    if let Some(entry) = current_thread.as_mut() {
                        cancel_switch_out_locked(entry);
                    }
                }
                None
            }
        } else {
            None
        }
    };
    if let Some(pending) = pending {
        execute_switch(pending);
    }
    restore_interrupts(irq_was_enabled);
}

/// AP Core Scheduler loop.
pub fn ap_idle_loop(cpu_id: usize) -> ! {
    crate::serial_println!("[SCHED] AP Core {} scheduler idle loop started", cpu_id);
    loop {
        // F-EXPIRQ-REV-3: the idle loop is a guaranteed drain point for
        // deferred IRQ deliveries — the ISR queues, the delivery leg
        // (CAP_SPACE/THREADS) runs here in thread context.
        crate::syscall::drain_pending_irq_deliveries();

        #[cfg(feature = "r01s-alloc-storm")]
        alloc_storm::participate(cpu_id);

        crate::mm::tlb::r01d_ap_idle_poll(cpu_id);

        #[cfg(feature = "r01c1-runtime-mpmc")]
        r01c1_ap_idle_producer(cpu_id);

        let rflags: u64;
        // SAFETY: `pushfq` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("pushfq", "pop {}", out(reg) rflags, options(nomem, preserves_flags));
        }
        // F-SCHED-1 (w25-sched-idle): the idle decision and the halt
        // form one interrupt-atomic region. The old shape restored
        // interrupts between the ready recheck and `hlt`, so an IPI or
        // timer IRQ landing in that window enqueued work the CPU then
        // slept past until the NEXT interrupt arrived -- a lost
        // wakeup. Interrupts now stay disabled through the recheck and
        // the pull-IPI send; when the queue is still empty the `sti`
        // immediately followed by `hlt` below executes atomically (the
        // instruction after `sti` still runs with interrupt delivery
        // inhibited, so `hlt` enters with any window-latched IRQ
        // pending, and its delivery as IF takes effect wakes the CPU
        // instead of being lost). NMIs sit outside the IF discipline
        // -- the kernel NMI path is leaf-only and never enqueues ready
        // work, so no wakeup source escapes the protocol.
        let irq_was_enabled = disable_interrupts();
        let mut has_ready = {
            let mut q = CORE_QUEUES[cpu_id].lock();

            // Process incoming migrated threads before deciding if we have work
            drain_push_mailbox(&mut q, cpu_id);

            let hr = q.ready_count > 0;
            drop(q);
            hr
        };

        if !has_ready {
            if (rflags & (1 << 9)) == 0 {
                crate::serial_println!(
                    "[WARNING] AP Core {} idle with interrupts disabled! rflags={:#x}",
                    cpu_id,
                    rflags
                );
            }

            // Send Work-Stealing PULL_TASK IPI only to a selected logical CPU.
            #[cfg(feature = "r02b-i1-logical-topology")]
            let queue_count = crate::arch::x86_64::smp::r02bi1_topology()
                .expect("scheduler requires a frozen topology")
                .selected_count() as usize;
            #[cfg(not(feature = "r02b-i1-logical-topology"))]
            let queue_count = CORE_QUEUE_COUNT;
            let victim = (cpu_id + 1) % queue_count;
            if victim != cpu_id {
                // fix-w25-sched-smp (F-SCHED-8): an overflowed pull
                // mailbox is a counted lost pull, not a silent one --
                // the victim's queue keeps its ready scan and the
                // producer's next drain re-asks.
                if PULL_REQUESTS[victim].enqueue(cpu_id).is_err() {
                    DROPPED_PULL_REQUESTS.fetch_add(1, Ordering::Relaxed);
                }
                // SAFETY: callee contract -- IPI via the mapped LAPIC window.
                unsafe {
                    crate::arch::x86_64::smp::send_pull_task_ipi(
                        crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(
                            victim as u8,
                        )
                        .expect("pull victim must be a logical CPU"),
                    );
                }
            }

            // Recheck under the same disabled window: a remote CPU can
            // enqueue into this queue with no local IRQ at all, so the
            // halt decision takes a fresh look after the pull send.
            {
                let mut q = CORE_QUEUES[cpu_id].lock();
                drain_push_mailbox(&mut q, cpu_id);
                has_ready = q.ready_count > 0;
            }

            if !has_ready {
                if irq_was_enabled {
                    // SAFETY: `sti` immediately followed by `hlt` --
                    // the architecturally atomic idle protocol. An IRQ
                    // latched in the APIC during the disabled window is
                    // delivered as IF takes effect and wakes the CPU.
                    unsafe {
                        core::arch::asm!("sti", "hlt", options(nomem, nostack));
                    }
                }
                // IF was already 0 on entry (the warning above): never
                // halt -- no maskable wakeup could arrive. Spin the
                // loop instead; the state stays as the caller left it.
                continue;
            }
        }

        restore_interrupts(irq_was_enabled);
        yield_now();
    }
}

/// Eagerly save FPU state through an already-held core queue.
///
/// `cpu_id` identifies the queue `q` belongs to. Returns `false` without
/// modifying ownership if the TCB is contended, or when the owner record
/// names the thread on a CPU that is not the caller's — the caller must
/// then retain the source placement rather than migrate it with stale
/// FPU state.
fn ensure_fpu_saved_in_queue(q: &mut CoreQueue, cpu_id: usize, thread_idx: usize) -> bool {
    if q.fpu_owner == Some(thread_idx) {
        // F-ARCH-1-3 (a-arch-corr): xsave snapshots the live registers of
        // the CPU it executes on. Only the CPU holding `cpu_id`'s FPU may
        // write this TCB's saved area — a remote caller would store ITS
        // OWN registers and clear the owner record, dropping the real
        // state. Refuse instead: placement is retained and the owning CPU
        // flushes the record on the thread's next #NM or switch-out.
        if crate::mm::tlb::current_cpu_index() != cpu_id {
            return false;
        }
        if let Some(mut guard) = THREADS[thread_idx].try_lock() {
            if let Some(entry) = guard.as_mut() {
                // SAFETY: callee contract -- `state` names a live FpuState under the FPU gate.
                unsafe {
                    // F-ARCH-1-2 (a-arch-corr): CR0.TS is the post-switch
                    // norm, so an FPU-class instruction here would trap
                    // #NM — whose handler re-locks this very queue —
                    // self-deadlock. Scope-clear TS around the save and
                    // re-arm so the lazy-FPU protocol survives.
                    crate::arch::x86_64::context::clear_ts();
                    crate::arch::x86_64::context::fpu_save(&mut entry.tcb.fpu_state);
                    crate::arch::x86_64::context::set_ts();
                }
            }
            q.fpu_owner = None;
        } else {
            return false;
        }
    }
    true
}

/// Eagerly save the FPU state if the thread owns the FPU on the specified core.
/// This prevents FPU state corruption during cross-core migration.
pub fn ensure_fpu_saved(thread_idx: usize, cpu_id: usize) -> bool {
    // fix-w25-sched-smp (F-SCHED-4): reachable from the pull-IPI
    // hardirq arm and IF=1 thread context -- never a blocking queue
    // acquisition; a busy queue reports "not saved" and the caller's
    // defer/Err arm keeps the pending work live.
    let Some(mut q) = CORE_QUEUES[cpu_id].try_lock() else {
        return false;
    };
    ensure_fpu_saved_in_queue(&mut q, cpu_id, thread_idx)
}

pub static mut LAST_SWITCHED_OUT: [Option<SwitchCompletion>; CORE_QUEUE_COUNT] =
    [None; CORE_QUEUE_COUNT];

// ─── A3 process-exit machinery (PLAN-PHASE7 7.3) ────────────────────────

<<<<<<< HEAD
/// VSpaces whose owning process exited: the thread index (not yet reaped),
/// the VSpace root to destroy once that thread is switched out for good,
/// the VSpace incarnation that root was bound against (F-MEM-REV-1-1 —
/// the reaper destroys exactly that incarnation, never a re-issued phys),
/// and `committed` — false while the record is speculative (written by
/// `record_pending_exit` before `destroy_cspace`; released on its
/// failure), flipped under the same THREADS hold that writes the exit's
/// `dying` mark so a deleter observes mark and commit indivisibly.
/// Consumed by the reaper below.
///
/// a-sch-corr (A-SCH-1-2): the empty-slot sentinel is `usize::MAX`,
/// never a real thread index. `0` collided with index 0 — today
/// `alloc_slot` hands out only `4..MAX_THREADS` (the per-core idle
/// threads own 0-3), so the collision is latent; the sentinel makes
/// the table correct under the type, not by convention.
pub static PENDING_EXIT_VSPACES: Mutex<[(usize, crate::mm::address::PhysAddr, u64, bool); 8]> =
    Mutex::new([(usize::MAX, crate::mm::address::PhysAddr::ZERO, 0, false); 8]);

/// ADR-0013 (exit-status channel): bounded per-thread exit-status
/// records — `(thread_idx, generation, status word)`. Written at every
/// terminal transition (SYS_PROCESS_EXIT after the pending-exit commit,
/// every non-reaper `delete_thread_impl` inside the erase hold — the
/// SYS_TCB_DELETE door carrying `EXIT_REASON_TCB_DELETE`, internal kills
/// `EXIT_REASON_KERNEL_TEARDOWN`, the fault-reply park
/// `EXIT_REASON_FAULT_REPLY_PARK` — and `park_faulted` on the
/// parked-thread transition); read-and-popped by
/// `SYS_TCB_EXIT_STATUS` (reap-once). Bounded like
/// the scheduler's thread capacity — no allocation. A full table drops the new
/// record: status is evidence, never a refusal — teardown bookkeeping
/// never blocks on it, and a dropped record degrades to the
/// pre-amendment state ("exited"/"killed" class without a code). A
/// record whose generation is superseded by index reuse is replaced
/// on the next write for that index, so the table cannot leak stale
/// rows past thread-slot recycling.
pub static EXIT_STATUS: Mutex<[(usize, u64, u64); MAX_THREADS]> =
    Mutex::new([(usize::MAX, 0, 0); MAX_THREADS]);

/// Record a terminal status for (thread_idx, generation).
/// First-terminal-wins (ADR-0013 §ordering, exit-status-r1-corr
/// F-ES1-3): a standing same-key record is NEVER overwritten — the
/// earliest terminal transition is the authoritative evidence, so a
/// parked FAULTED's vector/ec word survives a later door-authored
/// KILLED stamp for the same (idx, gen). Same-key, same-word writers
/// (the door arm refreshing the delete's own record) are no-ops under
/// the rule. Then a free slot, then same-index superseded-generation
/// eviction; a full table of fresh records drops the new one
/// (bounded, honest).
pub fn record_exit_status(thread_idx: usize, generation: u64, status_word: u64) {
    let mut table = EXIT_STATUS.lock();
    for slot in table.iter_mut() {
        if slot.0 == thread_idx && slot.1 == generation {
            // First-terminal-wins — the standing record is final.
            return;
        }
    }
    for slot in table.iter_mut() {
        if slot.0 == usize::MAX {
            *slot = (thread_idx, generation, status_word);
            return;
        }
    }
    // Full — a record for a recycled index whose generation moved on
    // can never be read again (stale-binding reads authenticate by the
    // recorded generation); evict it for this index's fresh record.
    for slot in table.iter_mut() {
        if slot.0 == thread_idx && slot.1 != generation {
            *slot = (thread_idx, generation, status_word);
            return;
        }
    }
    // Every record is fresh — drop the new one (advisory posture above).
}

/// Consume (read-and-pop) the status record for (thread_idx,
/// generation). `None` when none exists — alive thread, already
/// reaped, or a generation that no longer matches.
pub fn take_exit_status(thread_idx: usize, generation: u64) -> Option<u64> {
    let mut table = EXIT_STATUS.lock();
    for slot in table.iter_mut() {
        if slot.0 == thread_idx && slot.1 == generation {
            let word = slot.2;
            *slot = (usize::MAX, 0, 0);
            return Some(word);
        }
    }
    None
}

/// ADR-0013: bringup self-test for the exit-status table — write/pop
/// (reap-once), same-key refresh, superseded-generation eviction, and
/// the full-table drop posture. Uses reserved thread indexes past
/// MAX_THREADS so real records are never touched, and leaves the table
/// empty.
#[cfg(feature = "bringup-self-tests")]
pub fn exit_status_self_test() {
    const T0: usize = MAX_THREADS + 100;
    const T1: usize = MAX_THREADS + 101;
    assert_eq!(take_exit_status(T0, 7), None);
    record_exit_status(T0, 7, (1 << 32) | 42);
    assert_eq!(take_exit_status(T0, 7), Some((1 << 32) | 42));
    // reap-once: the popped record is gone.
    assert_eq!(take_exit_status(T0, 7), None);
    // first-terminal-wins (F-ES1-3): a second same-key write never
    // overwrites the standing record — the first read sees the first.
    record_exit_status(T0, 8, 1 << 32);
    record_exit_status(T0, 8, (1 << 32) | 5);
    assert_eq!(take_exit_status(T0, 8), Some(1 << 32));
    // Boot checks can leave more than eight unread terminal records.
    for offset in 0..9 {
        record_exit_status(MAX_THREADS + 200 + offset, 1, (1 << 32) | offset as u64);
    }
    for offset in 0..9 {
        assert_eq!(
            take_exit_status(MAX_THREADS + 200 + offset, 1),
            Some((1 << 32) | offset as u64),
        );
    }
    // full-table drop: every record fresh and foreign-index — the new
    // write is dropped, teardown is never refused.
    {
        let mut table = EXIT_STATUS.lock();
        for (i, slot) in table.iter_mut().enumerate() {
            *slot = (usize::MAX - 1 - i, 9, (2 << 32) | i as u64);
        }
    }
    record_exit_status(T1, 3, 3 << 32);
    assert_eq!(take_exit_status(T1, 3), None);
    // same-index supersede eviction: the stale (T1, gen 3-generation)
    // record is replaced by this index's new incarnation's record.
    {
        let mut table = EXIT_STATUS.lock();
        table[0] = (T1, 9, 9 << 32);
    }
    record_exit_status(T1, 4, 4 << 32);
    assert_eq!(take_exit_status(T1, 9), None);
    assert_eq!(take_exit_status(T1, 4), Some(4 << 32));
    {
        let mut table = EXIT_STATUS.lock();
        for slot in table.iter_mut() {
            *slot = (usize::MAX, 0, 0);
        }
    }
    crate::serial_println!("[B012] exit-status table: PASS (write/pop, first-wins, evict, bound)");
}

/// Record an exiting process's teardown intent. Bounded; a full table
/// refuses (fail-closed — the process stays blocked, the reaper retries).
/// The record lands UNCOMMITTED: the exit can still abort (a
/// `destroy_cspace` failure rolls it back via `release_pending_exit`),
/// so it must not read as exit-committed to a deleter until the mark is
/// being written — `committed` flips only at the mark, never at record.
pub fn record_pending_exit(
    thread_idx: usize,
    vspace: crate::mm::address::PhysAddr,
    vspace_generation: u64,
) -> bool {
=======
#[derive(Clone, Copy)]
pub struct PendingExit {
    pub identity: TcbIdentity,
    pub vspace: crate::mm::address::PhysAddr,
    claimed: bool,
    vspace_destroyed: bool,
}

/// VSpaces whose owning process exited. Each record carries the full TCB
/// identity and a single-claim bit: concurrent reapers can never destroy the
/// same VSpace or delete the same slot twice.
pub static PENDING_EXIT_VSPACES: Mutex<[Option<PendingExit>; 8]> = Mutex::new([None; 8]);

/// Record an exiting process's teardown intent. Bounded; a full table
/// refuses (fail-closed — the process stays blocked, the reaper retries).
pub fn record_pending_exit(identity: TcbIdentity, vspace: crate::mm::address::PhysAddr) -> bool {
>>>>>>> origin/solo-integration
    let mut table = PENDING_EXIT_VSPACES.lock();
    if table
        .iter()
        .flatten()
        .any(|record| record.identity == identity)
    {
        return true;
    }
    for slot in table.iter_mut() {
<<<<<<< HEAD
        if slot.0 == usize::MAX {
            *slot = (thread_idx, vspace, vspace_generation, false);
=======
        if slot.is_none() {
            *slot = Some(PendingExit {
                identity,
                vspace,
                claimed: false,
                vspace_destroyed: false,
            });
>>>>>>> origin/solo-integration
            return true;
        }
    }
    false
}

/// R-19-3 §3.10: undo a `record_pending_exit` when the CSpace destroy it
/// preceded fails — the record was speculative and the process stays
/// intact, so the table entry must not leak. Also the erase-path drain.
/// class3-r3-corr (R-CLASS3-R2-2): the release is keyed on the record's
/// full `(idx, vspace, vspace_generation)` identity — the same triple
/// the reaper's consume keys — because the erase→release gap leaves the
/// freed index live for reissue, and an idx-scoped clear could eat a
/// recycled occupant's fresh speculative record (committed exit gone
/// record-less → VSpace leak + permanent Inactive wedge). Callers pass
/// the identity they recorded: the exit-failure rollback its own
/// `own_vspace`/`own_vspace_generation`, the door erase the erased
/// occupant's captured (vspace_root, vspace_generation). A recycled
/// index still inherits no stale `committed` flag (the row clears to
/// `false`).
pub fn release_pending_exit(
    thread_idx: usize,
    vspace: crate::mm::address::PhysAddr,
    vspace_generation: u64,
) {
    let mut table = PENDING_EXIT_VSPACES.lock();
    for slot in table.iter_mut() {
        if slot.0 == thread_idx && slot.1 == vspace && slot.2 == vspace_generation {
            *slot = (usize::MAX, crate::mm::address::PhysAddr::ZERO, 0, false);
        }
    }
}

/// i2-corr/M-I2-1 (architect's committed-flag ruling): the exit's `dying`
/// mark and the record's `committed` bit flip under ONE THREADS hold —
/// a deleter reads `entry.tcb.dying` and calls `pending_exit_committed`
/// under its own THREADS hold, so it observes both writes or neither:
/// `dying`-marked ⇔ record committed is indivisible to the only reader
/// that can undo the mark. Runs only after `destroy_cspace` succeeded —
/// once the mark is being written the exit cannot abort, which is exactly
/// the point at which the speculative window closes. The table take is a
/// bare scoped lock nested inside THREADS — the same one-way order the
/// deleter's own `pending_exit_committed` call uses (no inverse exists).
pub fn mark_dying_commit_pending_exit(thread_idx: usize) {
    {
        let mut thread = THREADS[thread_idx].lock();
        if let Some(ref mut entry) = *thread {
            entry.tcb.dying = true;
        }
        let mut table = PENDING_EXIT_VSPACES.lock();
        for slot in table.iter_mut() {
            if slot.0 == thread_idx {
                slot.3 = true;
            }
        }
    }
    // IPC-FASE3: the dying mark commits the exit — the reply channel is
    // already dead at mark time, so the reply-waiting clients resolve
    // `SYS_ERR_IPC_REPLY_LOST` now rather than at the reaper's erase.
    // Post-hold: the sweep takes THREADS slots itself.
    wake_reply_waiters_of(thread_idx);
}

/// i2-corr/M-I2-1 (committed-flag ruling): does the pending-exit table
/// carry a COMMITTED record for this index? Read-only scan — safe to call
/// inside the delete gates' CORE_QUEUES + THREADS hold: the table is its
/// own lock, taken bare at every site, so the nest has no inverse. A
/// standing COMMITTED record ⇔ an exit committed (the commit flipped
/// inside the mark's own hold), so `dying` is irrevocable by any
/// deleter's undo. A speculative (uncommitted) record reads false — a
/// deleter refusing inside the record→destroy-fail→release window
/// revokes only its own mark, never installing `dying` on a live
/// thread (the restore itself is occupant-keyed — see
/// `pending_exit_committed_for`).
fn pending_exit_committed(thread_idx: usize) -> bool {
    let table = PENDING_EXIT_VSPACES.lock();
    table
        .iter()
        .any(|(idx, _, _, committed)| *idx == thread_idx && *committed)
}

/// class3-r2-corr (R-CLASS3-R1-2): occupant-keyed committed check —
/// does the table carry a COMMITTED record naming THIS occupant's
/// (idx, vspace, vspace_generation) identity? The fail-closed restores
/// use it so a stale committed record left by the slot's previous owner
/// cannot keep `dying` installed on the recycled occupant: a record is
/// irrevocable evidence only for the incarnation it was minted against.
/// Same bare scoped take as `pending_exit_committed` — the table lock
/// nests under THREADS with no inverse. Called only from the deleter's
/// restore arms (the refusal gates stay idx-scoped: ANY committed record
/// naming the index must refuse an erase+release that would strand its
/// recorded VSpace).
fn pending_exit_committed_for(
    thread_idx: usize,
    vspace: crate::mm::address::PhysAddr,
    vspace_generation: u64,
) -> bool {
    let table = PENDING_EXIT_VSPACES.lock();
    table.iter().any(|(idx, vs, r#gen, committed)| {
        *idx == thread_idx && *vs == vspace && *r#gen == vspace_generation && *committed
    })
}

/// A3 conservation baseline (bringup evidence only): captured before the
/// evidence component spawns, compared by the reaper after full teardown.
#[cfg(feature = "bringup-self-tests")]
pub static A3_EXIT_BASELINE: Mutex<Option<(usize, crate::cap::space::RegistryCounts)>> =
    Mutex::new(None);

<<<<<<< HEAD
/// Post-switch reaper: runs in the NEXT thread's context (from
/// `clear_last_switched_out`, no locks held). A switched-out thread that
/// is dying and Inactive is gone for good: destroy its recorded VSpace —
/// which must be inactive everywhere (CR3 reloaded by the switch chain) —
/// then delete its TCB (frees the slot, unmaps its provisioned stack).
///
/// RETRY discipline: if the destroy refuses because the VSpace is still
/// the ACTIVE CR3 somewhere in the switch chain, the record stays and the
/// next `clear_last_switched_out` retries — correct under any switch
/// interleaving. A non-active destroy error is logged and the record
/// dropped (that VSpace leaks, visibly, rather than wedging process exit).
/// `incumbent_generation` — `Some(gen)` when the sweep probed a
/// dying+Inactive thread still owning the slot (the normal reap); `None`
/// when the slot is already free or recycled to a live, non-dying
/// occupant — a retained record re-driven destroy-only, never erasing a
/// live slot (class3-r1-corr, R-CLASS3-1). `(vspace, vspace_gen)` is the
/// record's own identity, captured by the sweep under the table lock.
/// corr-w25-sched-switch-reap (F-SCHED-11): per-CPU marker set for
/// the span of a hardirq-reachable `execute_switch` -- the timer-IRQ
/// tail and the vec250 yield-IPI arm. `clear_last_switched_out`'s
/// pending-exit sweep reaches blocking CAP_SPACE/THREADS/VMM locks;
/// inside hardirq a preempted IF=1 holder (`drain_pending_irq_deliveries`,
/// the reclaim thread's sti window) can never release before this IRQ
/// returns -- the F-SCHED-4 preempted-holder deadlock class. The sweep
/// defers instead.
static IN_IRQ_SWITCH: [AtomicBool; CORE_QUEUE_COUNT] =
    [const { AtomicBool::new(false) }; CORE_QUEUE_COUNT];

/// corr-w25-sched-switch-reap (F-SCHED-11): latches that a pending-exit
/// reap pass was deferred on this cpu. The PENDING_EXIT_VSPACES table
/// already tolerates arbitrary retry delay -- the next non-IRQ
/// `clear_last_switched_out` drains the backlog -- so the flag is
/// visibility for the deferred class, not a correctness input.
static DEFERRED_REAP: [AtomicBool; CORE_QUEUE_COUNT] =
    [const { AtomicBool::new(false) }; CORE_QUEUE_COUNT];

fn reap_exited_thread(
    thread_idx: usize,
    incumbent_generation: Option<u64>,
    vspace: crate::mm::address::PhysAddr,
    vspace_gen: u64,
) {
    // The record's root AND its bound incarnation arrive pinned by the
    // sweep's own table read: the destroy targets exactly the recorded
    // incarnation; a mismatched one (record stale for a re-issued phys)
    // is refused rather than destroying an innocent table
    // (F-MEM-REV-1-1). A consumed-in-between record costs one tombstone
    // refusal and a keyed no-op consume — cheap and safe.

    // Try the VSpace destroy first. Retry later while it is still active.
    let destroy_result = crate::mm::vmm::destroy_vspace(vspace, vspace_gen);
    let still_active = matches!(
        destroy_result,
        Err("cannot destroy the active VSpace" | "cannot destroy a VSpace active on a CPU")
    );
    if still_active {
        return; // record stays; the next clear_last_switched_out retries
    }

    // a-sch-corr (F-SCH-1-4): delete FIRST — a refused erase (a
    // deferred switch-out save still pending, or a TCB object still
    // bound) must leave the pending-exit record intact so a later reap
    // can retry. `delete_thread`'s door-facing erase releases the
    // record itself on success; the consume below is the belt for the
    // reaping path (which no longer releases — R-CLASS3-1). The old
    // order consumed the record first and silently ignored the refusal —
    // a zombie record is better than a zombie thread whose VSpace
    // record is gone.
    //
    // a-tcb-corr (F-TCB-1-5/-1-4): this is the COMMITTED record's own
    // erase — `delete_thread_reaping` is the sole exemption from the
    // door-facing committed-exit refusal, and the ready probe's
    // generation is re-validated inside so a re-issued index is never
    // reaped under a stale probe.
    //
    // class3-r1-corr (R-CLASS3-1): the erase runs ONLY when the sweep
    // probed a dying+Inactive incumbent. A retained record re-driven
    // with the slot already free (its erase landed on an earlier,
    // partial-destroy pass) or recycled to a live, non-dying occupant
    // runs just the destroy+consume legs — erasing here would either
    // be a no-op or kill the recycled index's innocent owner.
    // "thread not found" means a concurrent reap already erased the
    // slot — equivalent to our own erase landing — so the resolved
    // gate below still owns the record's fate.
    if let Some(thread_generation) = incumbent_generation {
        match delete_thread_reaping(thread_idx, Some(thread_generation)) {
            Ok(()) | Err("thread not found") => {}
            Err(_) => return,
        }
    }

    // class3-corr (F-C3B-1): Consume the record only when the destroy
    // fully settled. A non-`active` `Err` is terminal-complete when the
    // recorded incarnation is already gone or stale — the VSpace needs
    // no record and retries would refuse forever. Every other `Err`
    // (today only the huge-leaf mid-walk arm, whose tombstone is
    // committed but whose tail leaked) RETAINS the record so the
    // still-owned tail stays pinned in the bounded 8-slot table and a
    // later reap can re-drive — a dropped record hid the leak.
    let resolved = match &destroy_result {
        Ok(_) => true,
        Err(reason) => matches!(
            *reason,
            "vspace already destroyed"
                | "vspace incarnation superseded"
                | "vspace incarnation unknown"
                | "invalid VSpace root"
                | "vspace incarnation required"
        ),
    };
    if resolved {
        // class3-r1-corr (R-CLASS3-4): the consume keys on the record's
        // full (idx, vspace, generation) identity — a plain idx-scoped
        // clear could drop a FRESH record minted for a recycled index's
        // next occupant inside the delete→consume window.
        let mut table = PENDING_EXIT_VSPACES.lock();
        for slot in table.iter_mut() {
            if slot.0 == thread_idx && slot.1 == vspace && slot.2 == vspace_gen {
                *slot = (usize::MAX, crate::mm::address::PhysAddr::ZERO, 0, false);
            }
        }
    }
    if let Err(reason) = &destroy_result {
        crate::serial_println!(
            "[A3] process exit: vspace destroy FAILED idx={} reason={} (record {})",
            thread_idx,
            reason,
            if resolved {
                "dropped — destroy settled"
            } else {
                "RETAINED — partial destroy, bounded"
            }
        );
    }
=======
fn claim_pending_exit(identity: TcbIdentity) -> Option<PendingExit> {
    let mut table = PENDING_EXIT_VSPACES.lock();
    let record = table
        .iter_mut()
        .flatten()
        .find(|record| record.identity == identity && !record.claimed)?;
    record.claimed = true;
    Some(*record)
}

fn unclaim_pending_exit(identity: TcbIdentity) {
    let mut table = PENDING_EXIT_VSPACES.lock();
    if let Some(record) = table
        .iter_mut()
        .flatten()
        .find(|record| record.identity == identity)
    {
        record.claimed = false;
    }
}

fn mark_exit_vspace_destroyed(identity: TcbIdentity) {
    let mut table = PENDING_EXIT_VSPACES.lock();
    if let Some(record) = table
        .iter_mut()
        .flatten()
        .find(|record| record.identity == identity)
    {
        record.vspace_destroyed = true;
    }
}

/// Undo an exit intent that failed before the process mutated its threads.
pub fn cancel_pending_exit(identity: TcbIdentity) {
    let mut table = PENDING_EXIT_VSPACES.lock();
    for slot in table.iter_mut() {
        if slot.map(|record| record.identity == identity).unwrap_or(false) {
            *slot = None;
        }
    }
}

fn remove_pending_exit(identity: TcbIdentity) {
    let mut table = PENDING_EXIT_VSPACES.lock();
    for slot in table.iter_mut() {
        if slot.map(|record| record.identity == identity).unwrap_or(false) {
            *slot = None;
        }
    }
}

fn pending_exit_is_quiescent(identity: TcbIdentity) -> bool {
    if identity.index >= MAX_THREADS {
        return false;
    }
    let thread = THREADS[identity.index].lock();
    match thread.as_ref() {
        Some(entry) => {
            entry.tcb.generation == identity.generation
                && entry.tcb.dying
                && entry.tcb.state == ThreadState::Inactive
                && entry.tcb.active_on_cpu.is_none()
                && entry.tcb.switch_out.is_none()
        }
        None => true,
    }
}

fn retryable_destroy_error(reason: &'static str) -> bool {
    matches!(
        reason,
        "cannot destroy the active VSpace"
            | "cannot destroy a VSpace active on a CPU"
            | "VSpace has live thread users"
            | "VSpace has a thread admission in progress"
            | "VSpace teardown already claimed"
    )
}

/// Post-switch reaper: runs in the NEXT thread's context with no scheduler
/// lock held. The record is claimed once, the VSpace is destroyed with the
/// owner's quiescence proven, and only then is the TCB slot erased.
fn reap_exited_thread(identity: TcbIdentity) {
    let Some(record) = claim_pending_exit(identity) else {
        return;
    };
    if !pending_exit_is_quiescent(identity) {
        unclaim_pending_exit(identity);
        return;
    }

    let mut destroy_report = None;
    let mut vspace_destroyed = record.vspace_destroyed;
    if !vspace_destroyed {
        match crate::mm::vmm::destroy_vspace_for_owner(record.vspace, identity) {
            Ok(report) => {
                destroy_report = Some(report);
                vspace_destroyed = true;
                mark_exit_vspace_destroyed(identity);
            }
            Err(reason) if retryable_destroy_error(reason) => {
                // Still active somewhere or a sibling is not quiescent yet.
                unclaim_pending_exit(identity);
                return;
            }
            Err(reason) => {
                crate::serial_println!(
                    "[A3] process exit: vspace destroy FAILED idx={} reason={} (leaked, record advances)",
                    identity.index,
                    reason
                );
                vspace_destroyed = true;
                mark_exit_vspace_destroyed(identity);
            }
        }
    }

    let delete_result = if vspace_destroyed {
        delete_thread_identified_after_vspace_destroy(identity)
    } else {
        delete_thread_identified(identity)
    };
    match delete_result {
        Ok(()) => {}
        Err("thread has active users") | Err("cannot delete an active thread") => {
            // The VSpace is already gone; retry only the TCB erase next sweep.
            unclaim_pending_exit(identity);
            return;
        }
        Err(_) => {}
    }

    remove_pending_exit(identity);
>>>>>>> origin/solo-integration

    // Bringup evidence: when the last pending exit is reaped and a
    // baseline exists, assert full conservation (PMM + typed registries).
    #[cfg(feature = "bringup-self-tests")]
    {
        let drained = {
            let table = PENDING_EXIT_VSPACES.lock();
<<<<<<< HEAD
            table.iter().all(|slot| slot.0 == usize::MAX)
=======
            table.iter().all(|slot| slot.is_none())
>>>>>>> origin/solo-integration
        };
        if drained {
            let baseline = *A3_EXIT_BASELINE.lock();
            if let Some((pmm_before, counts_before)) = baseline {
                let pmm_after = crate::mm::pmm::PMM.lock().free_frames();
                let counts_after = crate::cap::space::registry_counts();
                if pmm_after == pmm_before && counts_after == counts_before {
                    crate::serial_println!(
                        "[A3] process exit: PASS pmm={} registries restored (vspace destroy {:?})",
                        pmm_after,
                        destroy_report
                    );
                    let stats = lifetime_stats();
                    crate::serial_println!(
                        "[AUD055] lifetime: switches={} deferred_wakes={} delete_busy={} stale_events={} stale_completions={}",
                        stats.switches_completed,
                        stats.deferred_wakes,
                        stats.delete_busy,
                        stats.stale_tcb_events,
                        stats.stale_completions
                    );
                } else {
                    crate::serial_println!(
                        "[A3] process exit: FAIL pmm {}->{} counts {:?} -> {:?} destroy={:?}",
                        pmm_before,
                        pmm_after,
                        counts_before,
                        counts_after,
                        destroy_report
                    );
                }
                *A3_EXIT_BASELINE.lock() = None;
            }
        }
    }
}

// SAFETY: `no_mangle` -- the symbol name is the asm/firmware entry contract.
#[unsafe(no_mangle)]
pub extern "C" fn clear_last_switched_out() {
    let cpu = crate::mm::tlb::current_cpu_index();
<<<<<<< HEAD
    let current_idx = current_thread_idx();
    // F-21-2-1 (21.4a): a staged migration message may be published only
    // after the outgoing register save is durable. This function is that
    // post-save point on every entry path — the execute_switch tail for
    // resumed threads, the entry trampolines for fresh ones, and the
    // syscall fastpath. `save_completed` records the TCB slot whose
    // deferred save this call just witnessed completing on this cpu.
    let mut save_completed: Option<usize> = None;
    // SAFETY: `LAST_SWITCHED_OUT` indexes the per-CPU static table; bounds on this path keep the index in range.
    unsafe {
        if let Some(idx) = LAST_SWITCHED_OUT[cpu] {
            if Some(idx) == current_idx {
                LAST_SWITCHED_OUT[cpu] = None;
            } else {
                LAST_SWITCHED_OUT[cpu] = None;
                let mut old_thread = THREADS[idx].lock();
                if let Some(ref mut entry) = *old_thread {
                    entry.tcb.active_on_cpu = None;
                    // AUD-055: the deferred register save that this flag
                    // guarded has completed (this clear runs strictly after
                    // the owning switch_to). Only clear a flag this cpu set:
                    // a migrated thread may already be mid switch-out on
                    // another cpu, which owns its flag now.
                    if entry.tcb.switch_out_pending == Some(cpu as u8) {
                        entry.tcb.switch_out_pending = None;
                        save_completed = Some(idx);
                    }
                }
            }
        }
    }

    // F-21-2-1 (21.4a): publication IS the release edge. The staged
    // migration message is handed to the destination only here — after
    // the save this cpu owed the outgoing thread has completed — so the
    // destination never needs a save-completion gate. The staged slot is
    // taken under CORE_QUEUES[cpu] alone (no other scheduler lock held
    // at this point): bare acquisition, no new lock-order edge.
    if let (Some(idx), true) = (save_completed, cpu < CORE_QUEUE_COUNT) {
        // Queue acquisitions here must be IRQ-atomic: this hook also runs
        // in the syscall fastpath where IF may be 1 — an inbound
        // preemption IPI spins on CORE_QUEUES[cpu] inside yield_now while
        // its preempted holder can never release it.
        let staged = crate::arch::x86_64::interrupts::without_interrupts(|| {
            let mut q = CORE_QUEUES[cpu].lock();
            match q.staged_migration {
                Some(m) if m.tcb_id == idx => q.staged_migration.take(),
                _ => None,
            }
        });
        if let Some(message) = staged {
            if !enqueue_remote_ready(message) {
                // Bounded-mailbox failure at publish time: restore the sole
                // source placement rather than losing a runnable thread.
                rollback_remote_migration(message.tcb_id, message.source_cpu);
                let priority = priority_for_thread(message.tcb_id);
                crate::arch::x86_64::interrupts::without_interrupts(|| {
                    let mut q = CORE_QUEUES[cpu].lock();
                    push_ready_back_inner(&mut q, priority, message.tcb_id);
                });
            }
        }
    }

    // corr-w25-sched-switch-reap (F-SCHED-11): the pending-exit sweep
    // below reaches blocking CAP_SPACE/THREADS/VMM locks through
    // `reap_exited_thread` -> `delete_thread_reaping` ->
    // `remove_thread_from_ipc_queues`/`destroy_vspace`/`PMM.lock()`.
    // On a hardirq-reachable entry (IN_IRQ_SWITCH is set by the timer
    // tail and the vec250 arm around their execute_switch) a preempted
    // IF=1 holder can never release before this IRQ returns -- the
    // same-CPU deadlock F-SCHED-4 converted everywhere except this
    // channel. The record table retries forever by design, so the
    // sweep defers to the next non-IRQ pass.
    if IN_IRQ_SWITCH[cpu].load(Ordering::Acquire) {
        DEFERRED_REAP[cpu].store(true, Ordering::Release);
        return;
    }
    DEFERRED_REAP[cpu].store(false, Ordering::Release);

    // A3 reaper sweep: process every pending exit whose thread is already
    // dying + Inactive (permanently blocked). Runs in this (current)
    // context with no scheduler locks held; reap_exited_thread retries
    // while the recorded VSpace is still the active CR3 somewhere.
    let due: [(usize, crate::mm::address::PhysAddr, u64, bool); 8] = {
        let table = PENDING_EXIT_VSPACES.lock();
        let mut recs = [(usize::MAX, crate::mm::address::PhysAddr::ZERO, 0, false); 8];
        let mut n = 0usize;
        for slot in table.iter() {
            if slot.0 != usize::MAX && n < 8 {
                recs[n] = *slot;
                n += 1;
            }
        }
        recs
    };
    for (idx, vspace, vspace_gen, committed) in due.iter() {
        if *idx == usize::MAX {
            continue;
        }
        // a-tcb-corr (F-TCB-1-4): the probe captures the incarnation
        // with the mark — the erase re-validates it, so an index
        // recycled between probe and use can never carry a stale reap.
        //
        // class3-r1-corr (R-CLASS3-1): a record whose incumbent is
        // already erased (slot reads `None` — its delete landed on an
        // earlier, partial-destroy pass) is re-driven destroy-only so
        // the retried destroy hits the committed tombstone, classifies
        // resolved, and the record finally converges. A COMMITTED record
        // naming a live, non-dying occupant is likewise stale — its own
        // commit would have carried the dying mark — so the same
        // destroy-only re-drive drains it instead of wedging the
        // recycled index's future door deletes. A live occupant's own
        // SPECULATIVE (uncommitted) record is never driven: its mark
        // has not landed and the destroy would tear down a live VSpace.
        //
        // class3-r2-corr (R-CLASS3-R1-1): the erased-incumbent arm now
        // also requires `*committed`. The door erase frees the slot
        // before `release_pending_exit` runs (uart poll + the per-core
        // FPU sweep sit in the gap), so a `None` probe inside that
        // window can pair with a still-SPECULATIVE record — the exit
        // may yet abort (`destroy_cspace` failure → release → process
        // intact). Driving its destroy here would tear down a live,
        // contract-intact VSpace under blocked siblings; the door's
        // own post-erase release is the correct drain for uncommitted
        // leftovers, so the sweep skips them.
        //
        // class3-r3-corr (R-CLASS3-R2-1): the `dying && Inactive` arm
        // now also requires `*committed`. The only producer of
        // `dying && Inactive` over a still-SPECULATIVE record is the
        // deleter-mark transient: a door/internal delete marks the
        // exiting thread dying (T2) inside the record→commit window,
        // and the victim's own timer tick parks the marked-Running
        // current Inactive before the mark→erase span closes. Reaping
        // here would destroy-drive a record whose exit may still
        // abort — the same speculative-destroy class as R-CLASS3-R1-1,
        // through the wider mark→erase window. Skipping is always
        // correct: the deleter's own erase+release (or a refusal's
        // restore) drains the speculative row.
        let incumbent = {
            let thread = THREADS[*idx].lock();
            match thread.as_ref() {
                Some(entry) if entry.tcb.dying && entry.tcb.state == ThreadState::Inactive && *committed => {
                    Some(Some(entry.tcb.generation))
                }
                Some(entry) if !entry.tcb.dying && *committed => Some(None),
                None if *committed => Some(None),
                _ => None,
            }
        };
        if let Some(incarnation) = incumbent {
            reap_exited_thread(*idx, incarnation, *vspace, *vspace_gen);
        }
    }
}

/// corr-w25-sched-nits (F-SCHED-15): close the open timer-tail
/// window at the last IRQ-time point of a switched tick. The reap
/// sweep and the switch machinery above ran inside the armed
/// interval, so the full span is published in `LAST_TAIL_US` and
/// charged to the OUTGOING thread via `tick_elapsed` -- it can no
/// longer leak into the next tick's `elapsed` charged to the NEW
/// incumbent. No-op on every non-timer `execute_switch` entry:
/// `timer_tick` publishes `TAIL_START_TSC` only on a pending-switch
/// pass and the window is consumed exactly once per publication.
fn close_switch_tail(cpu: usize, old_idx: usize) {
    let tail_start = TAIL_START_TSC[cpu].swap(0, Ordering::AcqRel);
    if tail_start == 0 {
        return;
    }
    let tail_us = tsc_ticks_to_us(
        crate::arch::x86_64::bootstrap_deadline::read_ordered_tsc()
            .saturating_sub(tail_start),
    );
    LAST_TAIL_US[cpu].store(tail_us, Ordering::Release);
    if tail_us == 0 {
        return;
    }
    // fix-w25-sched-smp (F-SCHED-4) discipline kept: a contended TCB
    // is never spun on inside hardirq -- the span is already
    // published in `LAST_TAIL_US`, only the incumbent's budget
    // charge defers to a later consult.
    if let Some(mut threads) = THREADS[old_idx].try_lock() {
        if let Some(ref mut entry) = *threads {
            entry.sched_ctx.tick_elapsed(tail_us);
        }
=======
    if cpu >= CORE_QUEUE_COUNT {
        return;
    }
    let record = unsafe { LAST_SWITCHED_OUT[cpu].take() };
    if let Some(record) = record {
        complete_switch_out_record(record);
    }

    // Sweep every unclaimed exit record whose TCB is already quiescent.
    let due: [Option<TcbIdentity>; 8] = {
        let table = PENDING_EXIT_VSPACES.lock();
        let mut ids = [None; 8];
        for (out, slot) in ids.iter_mut().zip(table.iter()) {
            if let Some(record) = slot {
                if !record.claimed {
                    *out = Some(record.identity);
                }
            }
        }
        ids
    };
    for identity in due.iter().flatten() {
        reap_exited_thread(*identity);
>>>>>>> origin/solo-integration
    }
}

fn execute_switch(pending: PendingSwitch) {
    clear_last_switched_out();
    let cpu = crate::mm::tlb::current_cpu_index();
<<<<<<< HEAD
    // F-MM-1-1: the droppable CREATED_VSPACES affinity-mask update is
    // gone — the pending/active atomic publishes around the CR3 install
    // below maintain the authoritative per-CPU live records.
=======
>>>>>>> origin/solo-integration

    let old_idx = pending.old_idx.unwrap();
    let new_idx = pending.new_idx;
    if cpu >= 4 {
        // Defensive: without r02b-i1-logical-topology, cpu may be a raw APIC
        // ID > 3. Undo the handoff instead of leaving a SwitchingOut TCB.
        if old_idx != cpu {
            let mut old_thread = THREADS[old_idx].lock();
            if let Some(entry) = old_thread.as_mut() {
                cancel_switch_out_locked(entry);
            }
        }
        if new_idx != cpu {
            release_unentered_claim(new_idx, cpu);
        }
        return;
    }
    if new_idx >= 4 && r01e_first_switch_in(new_idx) {
        r01e_trace_tcb("TCB_SWITCH_IN", new_idx);
    }

    #[cfg(feature = "r01c2-smp-migration")]
    if r01c2_is_tracked(new_idx) {
        let observed = R01C2_OBSERVED.load(Ordering::Acquire);
        let mut milestone = false;
        if new_idx == R01C2_WORKER_TCB.load(Ordering::Acquire) && cpu == 3 {
            R01C2_OBSERVED.fetch_or(R01C2_TX_AP3_EXECUTED, Ordering::AcqRel);
            milestone = observed & R01C2_TX_AP3_EXECUTED == 0;
        } else if new_idx == R01C2_WORKER_TCB.load(Ordering::Acquire)
            && cpu == 0
            && observed & R01C2_CONTENTION_TX_DELIVERED != 0
        {
            R01C2_OBSERVED.fetch_or(R01C2_CONTENTION_TX_EXECUTED, Ordering::AcqRel);
            milestone = observed & R01C2_CONTENTION_TX_EXECUTED == 0;
        } else if cpu == 0 && observed & R01C2_AP3_TO_BSP_DELIVERED != 0 {
            R01C2_OBSERVED.fetch_or(R01C2_BSP_RETURN_EXECUTED, Ordering::AcqRel);
            milestone = observed & R01C2_BSP_RETURN_EXECUTED == 0;
        } else if cpu == 3 && observed & R01C2_BSP_TO_AP3_DELIVERED != 0 {
            if observed & R01C2_BSP_RETURN_EXECUTED != 0 {
                R01C2_OBSERVED.fetch_or(R01C2_CONTENTION_RX_EXECUTED, Ordering::AcqRel);
                milestone = observed & R01C2_CONTENTION_RX_EXECUTED == 0;
            } else {
                R01C2_OBSERVED.fetch_or(R01C2_AP3_EXECUTED, Ordering::AcqRel);
                milestone = observed & R01C2_AP3_EXECUTED == 0;
            }
        } else if cpu == 0 && R01C2_WAKE_ACCEPTED.load(Ordering::Acquire) == 1 {
            R01C2_OBSERVED.fetch_or(R01C2_WAKE_EXECUTED, Ordering::AcqRel);
            milestone = observed & R01C2_WAKE_EXECUTED == 0;
        }
        if milestone {
            crate::serial_println!("[R01C2] TCB_EXECUTE cpu={} tcb_id={}", cpu, new_idx);
        }
        r01c2_maybe_emit_markers();
    }

    let old_ctx = {
        let mut lock = THREADS[old_idx].lock();
        match lock.as_mut() {
            Some(entry) => {
                &mut entry.switch_ctx as *mut crate::arch::Context
            }
            None => {
                // The outgoing slot may not vanish while it is SwitchingOut.
                STALE_COMPLETIONS.fetch_add(1, Ordering::Relaxed);
                return;
            }
        }
    };

    let new_ctx = {
        let lock = THREADS[new_idx].lock();
        match lock.as_ref() {
            Some(entry) => &entry.switch_ctx as *const crate::arch::Context,
            None => {
                STALE_COMPLETIONS.fetch_add(1, Ordering::Relaxed);
                return;
            }
        }
    };

    if cfg!(debug_assertions) {
        //crate::serial_println!(
        //    "[SWITCH EXEC] cpu={}, old_idx={:?}, new_idx={}, old_ctx={:p}, new_ctx={:p}",
        //    cpu,
        //    pending.old_idx,
        //    new_idx,
        //    old_ctx,
        //    new_ctx
        //);
    }
    // fix-w25-sched-smp (F-SCHED-9): raw-APIC-ID guard above the writes.
    if cpu >= 4 {
        close_switch_tail(cpu, old_idx);
        return;
    }
    if pending.new_kernel_stack != 0 {
        crate::arch::x86_64::tss::set_rsp0(pending.new_kernel_stack);
        crate::arch::x86_64::syscall::set_kernel_stack(pending.new_kernel_stack);
    }
<<<<<<< HEAD

    // F-ARCH-1-2 + F-ARCH-1-3 (a-arch-corr): if the outgoing thread owns
    // this CPU's FPU, capture its live registers HERE — the only CPU that
    // can — before switch_to re-arms CR0.TS. The owner record then never
    // survives a switch into migration reach — on the slowpath via this
    // flush, and on the syscall fastpath via its inline mirror
    // (F-ARCH-REV-1-2, arch-r1-corr) — so `ensure_fpu_saved` from a
    // foreign CPU can never snapshot the wrong registers into a migrated
    // TCB; a lingering record (contended try-lock) is deferred-correct —
    // the owning CPU's next #NM flushes it.
    {
        let mut q = CORE_QUEUES[cpu].lock();
        ensure_fpu_saved_in_queue(&mut q, cpu, old_idx);
    }

    // SAFETY: `wrmsr` -- privileged op; operands/options declare the effects.
=======
>>>>>>> origin/solo-integration
    unsafe {
        let gs_base = &raw mut crate::arch::x86_64::syscall::CPU_LOCAL[cpu] as usize as u64;
        core::arch::asm!(
            "wrmsr",
            in("ecx") 0xC000_0101u32, // IA32_GS_BASE
            in("eax") gs_base as u32,
            in("edx") (gs_base >> 32) as u32,
            options(nostack, preserves_flags)
        );
        core::arch::asm!(
            "wrmsr",
            in("ecx") 0xC000_0102u32, // IA32_KERNEL_GS_BASE
            in("eax") 0u32,
            in("edx") 0u32,
            options(nostack, preserves_flags)
        );

        if pending.new_vspace.as_u64() != 0 {
            crate::mm::tlb::publish_pending_vspace(cpu, pending.new_vspace);
            let current_cr3: u64;
            core::arch::asm!("mov {}, cr3", out(reg) current_cr3, options(nomem, nostack));
            if pending.force_tlb_flush
                || (current_cr3 & 0x000F_FFFF_FFFF_F000) != pending.new_vspace.as_u64()
            {
                core::arch::asm!("mov cr3, {}", in(reg) pending.new_vspace.as_u64(), options(nostack));
            }
            crate::mm::tlb::publish_active_vspace(cpu, pending.new_vspace);
        }

        // Publish affinity only after the architectural CR3 write: clearing
        // the old VSpace earlier would let a concurrent destroy observe it as
        // inactive while this CPU still translates through it.
        if pending.old_vspace != pending.new_vspace {
            crate::mm::vmm::update_vspace_affinity(pending.old_vspace, pending.new_vspace, cpu);
        }

        LAST_SWITCHED_OUT[cpu] = pending.old_completion;

        {
            let mut q = CORE_QUEUES[cpu].lock();
            schedule_next_timer(&mut q);
        }

        if cfg!(debug_assertions) {
            //crate::serial_println!(
            //    "[SWITCH] About to switch_to: old_ctx={:p}, new_ctx={:p}, new_vspace={:#x}, CR3={:#x}",
            //    old_ctx,
            //    new_ctx,
            //    pending.new_vspace.as_u64(),
            //    {
            //        let cr3: u64;
            //        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
            //        cr3
            //    }
            //);
        }
        // corr-w25-sched-nits (F-SCHED-15): the last IRQ-time point
        // of the switched tick -- closing the tail here charges the
        // reap sweep + every switch step above (FPU flush, TSS/GS/CR3
        // writes, timer re-arm) to the outgoing thread instead of
        // the next tick's NEW incumbent.
        close_switch_tail(cpu, old_idx);
        // SAFETY: callee contract -- `switch_to` swaps between the two live Thread frame pointers.
        unsafe { crate::arch::Context::switch_to(old_ctx, new_ctx) };

        clear_last_switched_out();
    }
}

#[inline]
fn interrupts_enabled() -> bool {
    let rflags: u64;
    // SAFETY: `pushfq` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!("pushfq", "pop {}", out(reg) rflags, options(nomem, preserves_flags));
    }
    (rflags & (1 << 9)) != 0
}

#[inline]
fn disable_interrupts() -> bool {
    let was_enabled = interrupts_enabled();
    if was_enabled {
        // SAFETY: `cli` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("cli", options(nomem, nostack, preserves_flags));
        }
    }
    was_enabled
}

#[inline]
fn restore_interrupts(was_enabled: bool) {
    if was_enabled {
        // SAFETY: `sti` -- privileged op; operands/options declare the effects.
        unsafe {
            core::arch::asm!("sti", options(nomem, nostack, preserves_flags));
        }
    }
}

/// Handles a Work-Stealing PULL_TASK IPI.
/// fix-w25-sched-smp (F-SCHED-8): one dequeued pull request per IPI
/// bounds the hardirq scan -- the producer's per-send IPI keeps the
/// drain rate, and a busy victim re-asks on its next drain.
/// fix-w25-sched-smp (F-SCHED-4): the scan/commit phase never spins on
/// this CPU's queue inside hardirq; a contended hold counts the lost
/// service on `DROPPED_PULL_REQUESTS` and leaves the steal for the
/// next delivery.
pub fn handle_pull_task_ipi() {
    let my_cpu = crate::mm::tlb::current_cpu_index();

    let Some(thief_cpu) = PULL_REQUESTS[my_cpu].dequeue() else {
        return;
    };
    #[cfg(feature = "r01c1-runtime-mpmc")]
    r01c1_note_pull_wakeup(my_cpu, thief_cpu);

    if thief_cpu == my_cpu {
        return;
    }

<<<<<<< HEAD
    let (message, stolen_idx) = {
        let Some(mut q) = CORE_QUEUES[my_cpu].try_lock() else {
            // A contended queue is never spun on inside hardirq -- the
            // dequeued pull was not serviced; count the lost pull. The
            // producer's per-send IPI re-lands the request later.
            DROPPED_PULL_REQUESTS.fetch_add(1, Ordering::Relaxed);
            return;
        };
        let mut candidate = None;
        let mut candidate_gen = 0u64;

        for pri in 0..NUM_PRIORITIES {
            let mut steal_budget = PICK_CONTENTION_RETRIES;
            let mut current_opt = q.ready[pri].head;
            while let Some(idx) = current_opt {
                let mut valid = false;
                let mut next = None;
                // corr-w25-sched-nits (F-SCHED-16): same bounded retry
                // as the pick scan -- first-hit contention no longer
                // abandons the rest of a level (a contended node's
                // `next` was unreadable, so the walk used to end
                // here); a still-busy node after the bound ends the
                // level exactly as before.
                let Some(guard) = THREADS[idx].try_lock() else {
                    if steal_budget > 0 {
                        steal_budget -= 1;
                        core::hint::spin_loop();
                        continue;
                    }
                    break;
                };
                {
                    if let Some(entry) = guard.as_ref() {
                        next = entry.tcb.next_ready;
                        // F-20-1: a steal candidate must still be a
                        // live queue member — Ready, not migrating.
                        // Affinity alone would steal a ghost entry
                        // (e.g. a stale-timer push) and rewrite its
                        // prev/next links against the wrong queue.
                        // a-tcb-corr (F-TCB-1-3): `!dying` — a marked
                        // thread is never a steal candidate.
                        if entry.tcb.state == ThreadState::Ready
                            && !entry.tcb.is_migrating
                            && !entry.tcb.dying
                            && (entry.tcb.affinity_mask & (1 << thief_cpu)) != 0
                        {
                            valid = true;
                            // a-tcb-r1-corr (F-TCB-REV-1-2): the
                            // candidate's incarnation rides to the
                            // mutation hold — a slot recycled between
                            // this scan and begin_remote_migration
                            // cannot carry the steal onto the next
                            // occupant.
                            candidate_gen = entry.tcb.generation;
                        }
                    }
=======
        let stolen = {
            let mut q = CORE_QUEUES[my_cpu].lock();
            let mut candidate: Option<(usize, TcbIdentity)> = None;

            for pri in 0..NUM_PRIORITIES {
                let mut current_opt = q.ready[pri].head;
                while let Some(idx) = current_opt {
                    let mut valid = None;
                    let mut next = None;
                    if let Some(guard) = THREADS[idx].try_lock() {
                        if let Some(entry) = guard.as_ref() {
                            next = entry.tcb.next_ready;
                            if entry.tcb.state == ThreadState::Ready
                                && !entry.tcb.is_migrating
                                && !entry.tcb.dying
                                && entry.tcb.active_on_cpu.is_none()
                                && (entry.tcb.affinity_mask & (1 << thief_cpu)) != 0
                            {
                                valid = Some(identity_of(entry, idx));
                            }
                        }
                    }

                    if let Some(identity) = valid {
                        candidate = Some((idx, identity));
                        break;
                    }
                    current_opt = next;
>>>>>>> origin/solo-integration
                }

                if valid {
                    candidate = Some(idx);
                    break;
                }
                current_opt = next;
            }
<<<<<<< HEAD
            if candidate.is_some() {
                break;
=======
            if let Some((idx, _)) = candidate {
                remove_from_ready_queues_inner(&mut q, idx);
            }
            candidate
        };

        if let Some((idx, identity)) = stolen {
            // `ensure_fpu_saved` locks the source queue itself; it must run
            // after the source-queue guard above has been released.
            if !ensure_fpu_saved(idx, my_cpu) {
                let mut source_queue = CORE_QUEUES[my_cpu].lock();
                let _ = push_ready_checked_inner(&mut source_queue, my_cpu, idx, identity);
                continue;
            }
            let message = match begin_remote_migration(idx, my_cpu, thief_cpu) {
                Ok(message) => message,
                Err(_) => {
                    let mut source_queue = CORE_QUEUES[my_cpu].lock();
                    let _ = push_ready_checked_inner(&mut source_queue, my_cpu, idx, identity);
                    continue;
                }
            };
            if !enqueue_remote_ready(message) {
                rollback_remote_migration(idx, my_cpu);
                let mut source_queue = CORE_QUEUES[my_cpu].lock();
                let _ = push_ready_checked_inner(&mut source_queue, my_cpu, idx, identity);
>>>>>>> origin/solo-integration
            }
        }
        let Some(idx) = candidate else {
            return;
        };
        remove_from_ready_queues_inner(&mut q, idx);
        // FPU save + admission stay under the held queue: both reach
        // their TCBs through try-locks (CORE_QUEUES -> THREADS order),
        // and every failure arm restores the candidate in place --
        // the steal never leaks its candidate out of the ready lists.
        if !ensure_fpu_saved_in_queue(&mut q, my_cpu, idx) {
            let priority = priority_for_thread(idx);
            push_ready_back_inner(&mut q, priority, idx);
            return;
        }
        match begin_remote_migration(idx, my_cpu, thief_cpu, Some(candidate_gen)) {
            Ok(message) => (message, idx),
            Err(_) => {
                let priority = priority_for_thread(idx);
                push_ready_back_inner(&mut q, priority, idx);
                return;
            }
        }
    };

    if !enqueue_remote_ready(message) {
        rollback_remote_migration(stolen_idx, my_cpu);
        let priority = priority_for_thread(stolen_idx);
        // The restore must not leak the candidate: a bounded
        // acquisition -- only a remote holder can contend, and remote
        // holders always release under the IRQ-atomic discipline.
        let mut source_queue = CORE_QUEUES[my_cpu].lock();
        push_ready_back_inner(&mut source_queue, priority, stolen_idx);
    }
}
