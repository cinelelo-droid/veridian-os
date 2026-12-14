//! # Priority-Based Preemptive Scheduler
//!
//! 256 priority levels with round-robin within each level.
//! Decentralized per-core run queues to prevent spinlock contention.
//! Uses fine-grained locking on thread slots rather than a single global lock.

#[cfg(feature = "r01c2-smp-migration")]
use core::sync::atomic::AtomicUsize;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use spin::Mutex;

use super::lifetime::{self, SwitchTarget, TcbIdentity};
use super::placement::{self, ThreadPlacement, CORE_QUEUE_COUNT};
use super::sc::SchedContext;
use super::tcb::{Tcb, ThreadState};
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
    unsafe {
        let stack_ptr = KERNEL_STACKS[idx].bytes.as_ptr();
        stack_ptr as u64 + STACK_SIZE as u64
    }
}

/// Retrieve the raw stack pointer base for a thread slot.
pub unsafe fn get_kernel_stack_ptr(idx: usize) -> u64 {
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
    old_vspace: PhysAddr,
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
    /// TCB generation at arm time. A timer that survives a normal wake must
    /// never expire into a later occupant of the same slot.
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
}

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
static IOPB_REFRESH_REQUEST: [AtomicU64; CORE_QUEUE_COUNT] =
    [const { AtomicU64::new(0) }; CORE_QUEUE_COUNT];
static IOPB_REFRESH_ACK: [AtomicU64; CORE_QUEUE_COUNT] =
    [const { AtomicU64::new(0) }; CORE_QUEUE_COUNT];
const IOPB_REFRESH_ACK_SPINS: usize = 50_000_000;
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
    let rip = tcb.context.rip;
    let rsp = tcb.context.rsp;
    drop(guard);

    let code_start = rip & !0xfff;
    let stack_start = rsp.saturating_sub(0x1000) & !0xfff;
    let code = (rip != 0)
        .then(|| PageTableManager::new_for_process(vspace).inspect_page(VirtAddr::new(rip)));
    let stack = (rsp != 0)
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
pub fn r01c2_note_notification_signal(waiter: Option<usize>) {
    if waiter == Some(R01C2_RX_TCB.load(Ordering::Acquire)) {
        R01C2_WAKE_ACCEPTED.fetch_add(1, Ordering::AcqRel);
        crate::serial_println!(
            "[R01C2] WAKE_ACCEPT cpu={} tcb_id={}",
            crate::mm::tlb::current_cpu_index(),
            waiter.unwrap()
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
        }
        queue.tail = Some(idx);
    } else {
        let mut thread = THREADS[idx].lock();
        if let Some(ref mut entry) = *thread {
            entry.tcb.prev_ready = None;
            entry.tcb.next_ready = None;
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
    let admitted = PUSH_MAILBOXES[target_cpu].enqueue(message).is_ok();
    #[cfg(feature = "r01c2-smp-migration")]
    if admitted && r01c2_is_tracked(message.tcb_id) {
        r01c2_trace("MAILBOX_ENQUEUE", message, source_cpu, "InTransit");
    }
    match placement::remote_dispatch(source_cpu, target_cpu, admitted) {
        Ok(placement::RemoteDispatch::EnqueueTarget) => {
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
fn begin_remote_migration(
    thread_idx: usize,
    source_cpu: usize,
    target_cpu: usize,
) -> Result<placement::MigrationMessage, &'static str> {
    if !placement::valid_cpu(source_cpu) || !placement::valid_cpu(target_cpu) {
        return Err("invalid migration CPU");
    }
    if source_cpu == target_cpu {
        return Err("migration target equals source");
    }
    let mut thread = THREADS[thread_idx].lock();
    let entry = thread.as_mut().ok_or("thread not found")?;
    if entry.tcb.dying
        || entry.tcb.assigned_cpu as usize != source_cpu
        || entry.tcb.state != ThreadState::Ready
        || entry.tcb.active_on_cpu.is_some()
    {
        return Err("thread is not a source-ready migration candidate");
    }
    if entry.tcb.is_migrating {
        return Err("thread is already migrating");
    }
    if (entry.tcb.affinity_mask >> target_cpu) & 1 == 0 {
        return Err("migration destination is outside the affinity mask");
    }
    entry.tcb.migration_generation = entry.tcb.migration_generation.wrapping_add(1);
    let local_sequence = entry.tcb.migration_generation;
    let message = placement::MigrationMessage::for_tcb(
        thread_idx,
        entry.tcb.generation,
        source_cpu,
        target_cpu,
        local_sequence,
    );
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
    if let Some(entry) = THREADS[thread_idx].lock().as_mut() {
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
    let mut source_queue = CORE_QUEUES[source_cpu].lock();
    let mut thread = THREADS[thread_idx].lock();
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
    drop(thread);
    if !push_ready_checked_inner(&mut source_queue, source_cpu, thread_idx, identity) {
        return Err("timed-out migration target changed before rollback");
    }
    let _ = priority;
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
            let thread = THREADS[thread_idx].lock();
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
fn priority_for_thread(thread_idx: usize) -> usize {
    THREADS[thread_idx]
        .lock()
        .as_ref()
        .map(|entry| entry.tcb.priority as usize)
        .unwrap_or(0)
}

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
/// The caller must not hold CORE_QUEUES[cpu]; do_switch_inner holds
/// it across the call and uses the locked variant instead (sec24).
fn release_unentered_claim(idx: usize, cpu: usize) {
    let Some(identity) = unclaim_to_ready(idx, cpu) else {
        return;
    };
    let _ = enqueue_ready_identity(cpu, idx, identity);
}

/// Locked variant of release_unentered_claim for do_switch_inner,
/// whose caller already holds CORE_QUEUES[cpu] (sec24): requeue
/// through the checked linker on the held queue. Re-locking the
/// same spin mutex would deadlock this CPU if an arm ever fires;
/// arm A is reachable when a concurrent set_affinity moves the
/// assignment between claim and revalidation.
fn release_unentered_claim_locked(q: &mut CoreQueue, idx: usize, cpu: usize) {
    let Some(identity) = unclaim_to_ready(idx, cpu) else {
        return;
    };
    let _ = push_ready_checked_inner(q, cpu, idx, identity);
}

/// Shared guard and mutation for both release variants: only a
/// thread still Running on cpu with no switch-out fence pending
/// is returned to Ready. Any other shape is left untouched.
fn unclaim_to_ready(idx: usize, cpu: usize) -> Option<TcbIdentity> {
    let mut thread = THREADS[idx].lock();
    let entry = thread.as_mut()?;
    if entry.tcb.state != ThreadState::Running
        || entry.tcb.active_on_cpu != Some(cpu as u8)
        || entry.tcb.switch_out.is_some()
    {
        return None;
    }
    entry.tcb.active_on_cpu = None;
    entry.tcb.state = ThreadState::Ready;
    Some(identity_of(entry, idx))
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
            if migrate_thread_core_identity(idx, record.identity.generation, target as usize).is_ok() {
                return;
            }
            // Refused before any handoff: keep the source placement
            // below instead of stranding a Ready TCB this handoff
            // never enqueued. An in-flight begin owns the placement.
            let still_source = THREADS[idx]
                .lock()
                .as_ref()
                .map_or(false, |entry| {
                    record.identity.matches(idx, entry.tcb.generation)
                        && !entry.tcb.is_migrating
                });
            if !still_source {
                return;
            }
        }
    }
    let _ = enqueue_ready_identity(assigned, idx, record.identity);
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
                    if entry.tcb.generation == message.tcb_generation
                        && entry.tcb.assigned_cpu == message.source_cpu as u8
                        && entry.tcb.state == ThreadState::Ready
                        && !entry.tcb.dying
                        && entry.tcb.active_on_cpu.is_none()
                        && entry.tcb.is_migrating
                        && entry.tcb.migration_sequence == message.sequence
                        && message.destination_cpu == cpu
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

fn remove_from_ready_queues_inner(q: &mut CoreQueue, thread_idx: usize) {
    let (prev, next, pri) = {
        let thread = THREADS[thread_idx].lock();
        if let Some(ref entry) = *thread {
            (
                entry.tcb.prev_ready,
                entry.tcb.next_ready,
                entry.tcb.priority as usize,
            )
        } else {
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
    idle_tcb.assigned_cpu = cpu_id as u8;
    idle_tcb.kernel_stack_top = get_kernel_stack_top(cpu_id);
    // Latent defect found by A3 (2026-09-05): idle threads had
    // vspace_root = ZERO, so switches TO idle never reloaded CR3 — the
    // CPU kept executing on the last user VSpace's page-table root (and a
    // torn-down VSpace could never be reclaimed: "active" forever). Idle
    // carries the kernel PML4: the switch reloads CR3 to the kernel root.
    idle_tcb.vspace_root = crate::mm::vmm::active_pml4();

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
) -> Result<usize, &'static str> {
    if !crate::mm::vmm::vspace_thread_admission_begin(vspace) {
        return Err("VSpace is being destroyed");
    }
    let Some(idx) = alloc_slot() else {
        crate::mm::vmm::vspace_thread_admission_end(vspace);
        return Err("no free thread slots");
    };
    let stack_top = get_kernel_stack_top(idx);

    let mut tcb = Tcb::new(name);
    tcb.priority = priority;
    tcb.state = ThreadState::Ready; // CRITICAL: Thread must be ready to be scheduled!
    tcb.configure_user(entry, user_stack_top, vspace);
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
    Ok(idx)
}

/// Create an inactive managed user thread.
pub fn create_managed_user_thread(
    name: &str,
    priority: u8,
    cspace_root: Capability,
    vspace_root: PhysAddr,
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
    tcb.state = ThreadState::Inactive;
    tcb.kernel_stack_top = stack_top;
    tcb.vspace_root = vspace_root;
    tcb.set_cspace(cspace_root);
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
    let mut thread = THREADS.get(idx)?.lock();
    let entry = thread.as_mut()?;
    Some(f(&mut entry.tcb))
}

/// Resolve a TID to the stable identity of its current occupant.
///
/// The generation is captured under the same slot lock that matched
/// the TID, so the returned `(index, generation)` names exactly the
/// thread the scan saw. Callers must act through identity-checked
/// doors: a bare index resolved from a TID is an ABA hazard, because
/// the slot can be recycled by a different thread between the scan
/// and the mutation (wave47 lane3 policy/migrate fix).
///
/// Placeholder/reserved slots (tid == Tcb::PLACEHOLDER_TID) are never
/// returned; they are not addressable as real threads. A dying
/// occupant still resolves: the identity doors refuse it explicitly
/// instead of the scan silently reporting "not found".
pub fn thread_identity_by_tid(tid: u64) -> Option<TcbIdentity> {
    if tid == Tcb::PLACEHOLDER_TID {
        return None;
    }
    for idx in 0..MAX_THREADS {
        if let Some(entry) = &*THREADS[idx].lock() {
            if entry.tcb.tid == tid {
                return Some(TcbIdentity::new(idx, entry.tcb.generation));
            }
        }
    }
    None
}

fn timer_tick_inner(q: &mut CoreQueue, cpu: usize, elapsed_micros: u64) -> Option<PendingSwitch> {
    if let Some(cur_idx) = q.current {
        let exhausted = {
            let mut threads = THREADS[cur_idx].lock();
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
    let cur_idx = q.current?;
    drain_push_mailbox(q, cpu);

    let idle_idx = q.idle_idx.unwrap_or(cpu);
    if cur_idx == idle_idx {
        if q.ready_count == 0 {
            return None;
        }
        let next_idx = claim_next_inner(q, cpu);
        return do_switch_inner(q, cpu, cur_idx, next_idx);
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
            release_unentered_claim_locked(q, new_idx, cpu);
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
        crate::arch::x86_64::tss::replace_io_ports(&entry.tcb.allowed_io_ranges);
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
            release_unentered_claim_locked(q, new_idx, cpu);
            return None;
        }
        let Some(switch) = entry.tcb.switch_out else {
            drop(thread);
            release_unentered_claim_locked(q, new_idx, cpu);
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

    Some(PendingSwitch {
        old_idx: Some(old_idx),
        new_idx,
        new_vspace,
        old_vspace,
        new_kernel_stack,
        force_tlb_flush,
        old_completion,
    })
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
    let mut ipc_timeouts: [usize; 8] = [0; 8];
    let mut ipc_timeout_count = 0usize;
    if let Some(mut q) = CORE_QUEUES[cpu].try_lock() {
        let elapsed = q.last_programmed_delay;
        q.local_ticks += elapsed;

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

        pending = timer_tick_inner(&mut q, cpu, elapsed);

        if pending.is_none() {
            schedule_next_timer(&mut q);
        }
    } else {
        // CRITICAL FIX: If we couldn't acquire the lock, we MUST re-arm the oneshot timer,
        // otherwise the scheduler on this core will permanently halt!
        use crate::arch::Timer;
        crate::arch::TimerImpl::set_oneshot(10); // Try again very soon (10us)
    }

    // C1 (PLAN-PHASE7 7.4): purge IPC-timed-out waiters from every
    // endpoint/notification wait queue with NO scheduler lock held
    // (CAP_SPACE must never be taken under a CORE_QUEUES lock — the same
    // law delete_thread follows). A later sender can then never deliver
    // into a waiter that already returned SYS_ERR_IPC_TIMEOUT.
    for i in 0..ipc_timeout_count {
        crate::cap::space::remove_thread_from_ipc_queues(ipc_timeouts[i]);
    }

    // Run outside a core-queue lock: timeout recovery may need to acquire the
    // source queue of any CPU, and must never nest unrelated run-queue locks.
    rollback_expired_migrations(migration_epoch);

    if let Some(pending) = pending {
        execute_switch(pending);
    }
}

pub fn schedule_next_timer(q: &mut CoreQueue) {
    use crate::arch::Timer;
    let mut delay: u64 = 0; // 0 means disabled (infinite)

    // Check thread budget
    if let Some(cur_idx) = q.current {
        if q.idle_idx.is_none() || cur_idx != q.idle_idx.unwrap() {
            let threads = THREADS[cur_idx].lock();
            if let Some(ref entry) = *threads {
                delay = entry.sched_ctx.remaining;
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

    q.last_programmed_delay = delay;
    crate::arch::TimerImpl::set_oneshot(delay);
}

/// Yield current timeslice.
pub fn yield_now() {
    let irq_was_enabled = disable_interrupts();
    let cpu = crate::mm::tlb::current_cpu_index();
    service_ioport_iopb_refresh(cpu);
    let pending = {
        let mut q = CORE_QUEUES[cpu].lock();
        reschedule_current_inner(&mut q, cpu)
    };
    if let Some(pending) = pending {
        execute_switch(pending);
    }
    restore_interrupts(irq_was_enabled);
}

fn refresh_current_ioport_iopb(cpu: usize) {
    if !placement::valid_cpu(cpu) {
        return;
    }
    let current = CORE_QUEUES[cpu].lock().current;
    let ranges = current
        .and_then(|idx| {
            with_tcb_mut(idx, |tcb| {
                (tcb.active_on_cpu == Some(cpu as u8) && !tcb.dying)
                    .then_some(tcb.allowed_io_ranges)
            })
            .flatten()
        })
        .unwrap_or([(0, 0); 4]);
    crate::arch::x86_64::tss::set_current_ioport_ranges(&ranges);
}

fn service_ioport_iopb_refresh(cpu: usize) {
    if !placement::valid_cpu(cpu) {
        return;
    }
    loop {
        let request = IOPB_REFRESH_REQUEST[cpu].load(Ordering::Acquire);
        if request == IOPB_REFRESH_ACK[cpu].load(Ordering::Relaxed) {
            return;
        }
        refresh_current_ioport_iopb(cpu);
        IOPB_REFRESH_ACK[cpu].store(request, Ordering::Release);
    }
}

/// Synchronously rebuild a CPU's live I/O bitmap after capability revocation.
/// The preemption IPI handler reaches `yield_now`, which services the request
/// before scheduling and acknowledges only after the local TSS has been reset.
pub fn synchronize_ioport_iopb(cpu: usize) -> Result<(), &'static str> {
    if !placement::valid_cpu(cpu) {
        return Err("invalid CPU for I/O bitmap refresh");
    }

    let current_cpu = crate::mm::tlb::current_cpu_index();
    if cpu == current_cpu {
        let irq_was_enabled = disable_interrupts();
        refresh_current_ioport_iopb(cpu);
        restore_interrupts(irq_was_enabled);
        return Ok(());
    }

    let logical_cpu = crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(cpu as u8)
        .map_err(|_| "invalid logical CPU for I/O bitmap refresh")?;
    let irq_was_enabled = disable_interrupts();
    let request = IOPB_REFRESH_REQUEST[cpu]
        .fetch_add(1, Ordering::AcqRel)
        .wrapping_add(1);
    let request = if request == 0 {
        IOPB_REFRESH_REQUEST[cpu].store(1, Ordering::Release);
        1
    } else {
        request
    };

    if let Err(err) =
        unsafe { crate::arch::x86_64::smp::send_preemption_ipi_bounded(logical_cpu) }
    {
        restore_interrupts(irq_was_enabled);
        return Err(err);
    }
    for _ in 0..IOPB_REFRESH_ACK_SPINS {
        if IOPB_REFRESH_ACK[cpu].load(Ordering::Acquire) == request {
            restore_interrupts(irq_was_enabled);
            return Ok(());
        }
        core::hint::spin_loop();
    }

    restore_interrupts(irq_was_enabled);
    Err("timed out waiting for remote I/O bitmap refresh")
}

/// Block current thread.
pub fn block_current(state: ThreadState) {
    let irq_was_enabled = disable_interrupts();
    let cpu = crate::mm::tlb::current_cpu_index();
    let mut timeout_won = false;
    let mut timeout_idx: Option<usize> = None;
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
                        timeout_idx = Some(cur_idx);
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
    }
    restore_interrupts(irq_was_enabled);
    // Timeout won before parking: the endpoint already queued
    // this thread as a waiter, and no timer event will purge
    // it (the deadline was consumed here, e.g. timer-queue
    // push failure in arm_ipc_timeout). Purge with no
    // scheduler lock held, exactly like timer_tick, so a
    // later sender never pops a waiter that already returned
    // SYS_ERR_IPC_TIMEOUT ("receiver slot reused" stale pop).
    if timeout_won {
        if let Some(idx) = timeout_idx {
            crate::cap::space::remove_thread_from_ipc_queues(idx);
        }
    }
}

/// C1 (PLAN-PHASE7 7.4): arm the current thread's IPC-block timeout.
/// Called by a blocking IPC handler BEFORE block_current when the caller
/// supplied a non-zero R15 timeout (microseconds). Records the absolute
/// deadline in the owning core's local-tick domain and enqueues the
/// timer-queue wake. The timer infrastructure existed but had NO user —
/// this is its first.
pub fn arm_ipc_timeout(timeout_us: u64) {
    let cpu = crate::mm::tlb::current_cpu_index();
    let Some(idx) = current_thread_idx() else { return };
    let mut q = CORE_QUEUES[cpu].lock();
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
        }
    }
}

/// C1: consume the timed-out flag from the resumed handler. True means the
/// wake was the deadline, not a message: the caller must return
/// SYS_ERR_IPC_TIMEOUT. Also clears the deadline (a normal wake leaves a
/// stale entry in the timer queue; the expired-loop ignores threads that
/// are no longer IPC-blocked).
pub fn take_ipc_timeout() -> bool {
    let Some(idx) = current_thread_idx() else { return false };
    let mut timed_out = false;
    if let Some(entry) = THREADS[idx].lock().as_mut() {
        timed_out = entry.tcb.ipc_timed_out;
        entry.tcb.ipc_timed_out = false;
        entry.tcb.ipc_deadline = 0;
    }
    timed_out
}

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
    let cpu = crate::mm::tlb::current_cpu_index();
    if !placement::valid_cpu(cpu) {
        return None;
    }
    CORE_QUEUES[cpu].lock().current
}

#[cfg(feature = "bringup-self-tests")]
pub fn context_switch_count_for_self_test() -> u64 {
    CONTEXT_SWITCHES.load(Ordering::Relaxed)
}

/// Commit the current TCB's cached I/O permissions to the local hardware TSS.
/// Keep the TCB locked and exclude local scheduling until the bitmap is ready.
/// A missing current TCB denies all ports. Remote active TSSs are not touched.
pub fn refresh_current_io_ports() {
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        if let Some(idx) = current_thread_idx() {
            if with_tcb_mut(idx, |tcb| {
                crate::arch::x86_64::tss::replace_io_ports(&tcb.allowed_io_ranges);
            })
            .is_some()
            {
                return;
            }
        }
        crate::arch::x86_64::tss::replace_io_ports(&[(0, 0); 4]);
    });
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
    SCHEDULER_ACTIVE.store(true, Ordering::Release);
    crate::serial_println!("[SCHED] Scheduler started — preemptive multitasking active");

    // CRITICAL: Bootstrap the tickless timer. Without this, the LAPIC Timer
    // remains masked/stopped and the first timer interrupt never fires.
    // This arms the initial oneshot to wake the idle CPU and preempt into
    // the first ready user thread.
    let cpu = crate::mm::tlb::current_cpu_index();
    if let Some(mut q) = CORE_QUEUES[cpu].try_lock() {
        schedule_next_timer(&mut q);
    } else {
        // Fallback: just fire a tick in 1ms
        use crate::arch::Timer;
        crate::arch::TimerImpl::set_oneshot(1000);
    }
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

        if entry.tcb.priority == new_priority {
            return Ok(());
        }
        let was_ready = entry.tcb.state == ThreadState::Ready;
        entry.tcb.priority = new_priority;
        let identity = identity_of(entry, thread_idx);
        if was_ready {
            drop(thread);
            remove_from_ready_queues_inner(&mut q, thread_idx);
            if !push_ready_checked_inner(&mut q, cpu, thread_idx, identity) {
                return Err("thread changed while changing priority");
            }
        }
        return Ok(());
    }
}

/// Apply an AI policy (budget, period, priority cap) to exactly the
/// TCB occupant named by `identity`, atomically.
///
/// Wave47 lane3 ABA fix: `SYS_POLICY_INJECT` used to resolve the
/// target TID to a bare index, mutate `sched_ctx` on whoever then
/// occupied the slot, and only afterwards run the identity-checked
/// priority leg. A recycled slot received another thread's budget;
/// a dying occupant received the budget and then an error from the
/// priority leg (partial application); an emptied slot returned
/// silent `Ok`. Here generation and `!dying` are revalidated under
/// the queue+thread locks before any field moves, budget/period/
/// remaining and the capped priority commit in the same critical
/// section, and a failed ready-queue relink rolls every field back
/// (when the occupant is still the named one) before refusing.
/// Returns the resulting priority.
pub fn apply_policy_identity(
    identity: TcbIdentity,
    new_budget: u64,
    new_period: u64,
    priority_cap: u8,
) -> Result<u8, &'static str> {
    let thread_idx = identity.index;
    if thread_idx >= MAX_THREADS {
        return Err("invalid thread index");
    }
    loop {
        let cpu = {
            let thread = THREADS[thread_idx].lock();
            match thread.as_ref() {
                Some(entry)
                    if identity.matches(thread_idx, entry.tcb.generation)
                        && !entry.tcb.dying =>
                {
                    entry.tcb.assigned_cpu as usize
                }
                _ => return Err("stale thread identity"),
            }
        };

        let mut q = CORE_QUEUES[cpu].lock();
        // Snapshot-and-commit under the thread lock; the queue lock is
        // already held so a Ready occupant cannot be claimed or
        // relinked by another CPU while its priority changes.
        let (old_budget, old_period, old_remaining, old_priority, new_priority, was_ready) = {
            let mut thread = THREADS[thread_idx].lock();
            let entry = thread.as_mut().ok_or("stale thread identity")?;
            if !identity.matches(thread_idx, entry.tcb.generation) || entry.tcb.dying {
                return Err("stale thread identity");
            }
            if entry.tcb.assigned_cpu as usize != cpu {
                drop(thread);
                drop(q);
                continue;
            }
            let snapshot = (
                entry.sched_ctx.budget,
                entry.sched_ctx.period,
                entry.sched_ctx.remaining,
                entry.tcb.priority,
            );
            let new_priority = entry.tcb.priority.min(priority_cap);
            entry.sched_ctx.budget = new_budget;
            entry.sched_ctx.period = new_period;
            entry.sched_ctx.remaining = new_budget.min(entry.sched_ctx.remaining);
            entry.tcb.priority = new_priority;
            (
                snapshot.0,
                snapshot.1,
                snapshot.2,
                snapshot.3,
                new_priority,
                entry.tcb.state == ThreadState::Ready,
            )
        };

        if was_ready && new_priority != old_priority {
            remove_from_ready_queues_inner(&mut q, thread_idx);
            if !push_ready_checked_inner(&mut q, cpu, thread_idx, identity) {
                // The occupant changed state (e.g. began dying) between
                // the commit and the relink. Roll the policy fields
                // back if this slot still holds the named occupant --
                // a recycled slot's new thread was never touched --
                // and relink it at its restored priority if it is
                // still Ready, so refusal leaves no partial policy.
                let restore_ready = {
                    let mut thread = THREADS[thread_idx].lock();
                    match thread.as_mut() {
                        Some(entry)
                            if identity.matches(thread_idx, entry.tcb.generation) =>
                        {
                            entry.sched_ctx.budget = old_budget;
                            entry.sched_ctx.period = old_period;
                            entry.sched_ctx.remaining = old_remaining;
                            entry.tcb.priority = old_priority;
                            entry.tcb.state == ThreadState::Ready && !entry.tcb.dying
                        }
                        _ => false,
                    }
                };
                if restore_ready {
                    let _ = push_ready_checked_inner(&mut q, cpu, thread_idx, identity);
                }
                return Err("thread changed while applying policy");
            }
        }
        return Ok(new_priority);
    }
}

/// Suspend thread execution.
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
) -> Result<(), &'static str> {
    let irq_was_enabled = disable_interrupts();
    let mut pending = None;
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
            | ThreadState::BlockedOnNotification
            | ThreadState::Faulted
            | ThreadState::BlockedOnException => {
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
                break Ok(());
            }
        }
    };

    if let Some(p) = pending {
        execute_switch(p);
    }
    restore_interrupts(irq_was_enabled);
    result
}

/// Resume suspended thread.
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

        if entry.tcb.dying {
            return Err("thread is being deleted");
        }
        if entry.tcb.state != ThreadState::Suspended {
            return Err("thread is not suspended");
        }
        entry.tcb.state = ThreadState::Ready;
        let identity = identity_of(entry, thread_idx);
        drop(thread);
        if !push_ready_checked_inner(&mut q, cpu, thread_idx, identity) {
            return Err("thread changed while resuming");
        }
        return Ok(());
    }
}

/// Set the CPU affinity mask for a thread.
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
        if entry.tcb.generation != generation {
            return Err("stale thread identity");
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
                if entry.tcb.generation != generation
                    || entry.tcb.assigned_cpu as usize != current_cpu
                    || entry.tcb.state != ThreadState::Ready
                    || entry.tcb.dying
                    || entry.tcb.is_migrating
                {
                    return Err("thread state changed during affinity migration");
                }
                identity_of(entry, thread_idx)
            };

            remove_from_ready_queues_inner(&mut q_current, thread_idx);
            if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
                entry.tcb.affinity_mask = affinity_mask;
            }
            let message = match begin_remote_migration(thread_idx, current_cpu, valid_cpu) {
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
            ) {
                return Err("cannot migrate a blocked thread through affinity");
            }
            if state == ThreadState::Running || is_active {
                return Err("cannot migrate a running thread through affinity");
            }
            let mut thread = THREADS[thread_idx].lock();
            let Some(entry) = thread.as_mut() else {
                return Err("stale thread identity");
            };
            if entry.tcb.generation != generation || entry.tcb.dying {
                return Err("stale thread identity");
            }
            if entry.tcb.state != state || entry.tcb.active_on_cpu.is_some() {
                return Err("thread state changed during affinity migration");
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
                    }
                }
            }
        }

        if (state == ThreadState::Running || is_active) && current_cpu == my_cpu {
            yield_now();
        }
    } else {
        let mut thread = THREADS[thread_idx].lock();
        let Some(ref mut entry) = *thread else {
            return Err("stale thread identity");
        };
        if entry.tcb.generation != generation {
            return Err("stale thread identity");
        }
        if entry.tcb.is_migrating {
            return Err("thread state changed during affinity migration");
        }
        entry.tcb.affinity_mask = affinity_mask;
    }

    Ok(())
}

/// Migrate a thread to another CPU core.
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
) -> Result<(), &'static str> {
    if thread_idx >= MAX_THREADS {
        return Err("invalid thread index");
    }
    if ThreadPlacement::new().enqueue(target_cpu).is_err() {
        return Err("invalid target CPU");
    }
    // Wave47 (Lane 6): a configured run queue is not an online CPU.
    // On an smp=1 boot the AI daemon asked to migrate a thread to
    // Core 1; the handoff IPI then panicked the kernel
    // ("scheduler IPI target must resolve in the frozen topology").
    // Refuse migration to an offline CPU instead.
    if crate::mm::tlb::ONLINE_TLB_CPUS.load(Ordering::Acquire) & (1u64 << target_cpu) == 0 {
        return Err("migration target CPU is offline");
    }

    let (source_cpu, identity) = {
        let thread = THREADS[thread_idx].lock();
        let entry = thread.as_ref().ok_or("thread not found")?;
        if entry.tcb.generation != generation {
            return Err("stale thread identity");
        }
        if entry.tcb.assigned_cpu as usize == target_cpu {
            return Ok(());
        }
        if entry.tcb.affinity_mask & (1u64 << target_cpu) == 0 {
            return Err("migration target is outside affinity mask");
        }
        if entry.tcb.is_migrating || entry.tcb.dying {
            return Err("thread is already migrating or dying");
        }
        if entry.tcb.state != ThreadState::Ready || entry.tcb.active_on_cpu.is_some() {
            return Err("only a non-running Ready thread may migrate");
        }
        (entry.tcb.assigned_cpu as usize, identity_of(entry, thread_idx))
    };

    if !ensure_fpu_saved(thread_idx, source_cpu) {
        return Err("thread FPU state is busy during migration");
    }

    let mut source_queue = CORE_QUEUES[source_cpu].lock();
    let message = begin_remote_migration(thread_idx, source_cpu, target_cpu)?;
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
    identity: TcbIdentity,
    target_cpu: usize,
) -> Result<(), &'static str> {
    let thread_idx = identity.index;
    if thread_idx >= MAX_THREADS || !placement::valid_cpu(target_cpu) {
        return Err("invalid self-migration target");
    }
    if crate::mm::tlb::ONLINE_TLB_CPUS.load(Ordering::Acquire) & (1u64 << target_cpu) == 0 {
        return Err("self-migration target CPU is offline");
    }
    let cpu = crate::mm::tlb::current_cpu_index();
    if current_thread_idx() != Some(thread_idx) {
        return Err("self-migration caller is not the target TCB");
    }

    let mut thread = THREADS[thread_idx].lock();
    let entry = thread.as_mut().ok_or("stale thread identity")?;
    // The TID scan that produced `identity` may predate a slot
    // recycle: only the named occupant may be parked for migration,
    // and a dying occupant refuses instead of recording a target
    // nobody will honour.
    if !identity.matches(thread_idx, entry.tcb.generation) || entry.tcb.dying {
        return Err("stale thread identity");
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
pub fn configure_user_thread(
    thread_idx: usize,
    entry: u64,
    user_stack_top: u64,
    vspace: PhysAddr,
    cspace_root: Option<Capability>,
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

pub fn configure_user_thread_identity(
    thread_idx: usize,
    generation: u64,
    entry: u64,
    user_stack_top: u64,
    vspace: PhysAddr,
    cspace_root: Option<Capability>,
) -> Result<(), &'static str> {
    configure_user_thread_identity_inner(
        thread_idx,
        generation,
        entry,
        user_stack_top,
        vspace,
        cspace_root,
        None,
    )
}

/// Lane 3 proc7: identity commit with a funnel-level re-walk. The
/// syscall door passes the levels of its first walk as
/// `expected_levels`; under this funnel's own admission guard,
/// the page-table edit lock (taken before the target THREAD
/// lock, proc9), immediately before the first commit
/// assignment, the entry page is re-walked and the fresh levels
/// must re-validate and match the baseline (accessed/dirty bits
/// masked, via `sched::spawn::walk_levels_unchanged`). Any
/// divergence or failed validation refuses before any identity
/// field is touched, reporting the matching `SpawnError` reason
/// (`spn-entry-unmapped` class for divergence).
pub fn configure_user_thread_identity_checked(
    thread_idx: usize,
    generation: u64,
    entry: u64,
    user_stack_top: u64,
    vspace: PhysAddr,
    cspace_root: Option<Capability>,
    expected_levels: &[u64],
) -> Result<(), &'static str> {
    configure_user_thread_identity_inner(
        thread_idx,
        generation,
        entry,
        user_stack_top,
        vspace,
        cspace_root,
        Some(expected_levels),
    )
}

fn configure_user_thread_identity_inner(
    thread_idx: usize,
    generation: u64,
    entry: u64,
    user_stack_top: u64,
    vspace: PhysAddr,
    cspace_root: Option<Capability>,
    expected_levels: Option<&[u64]>,
) -> Result<(), &'static str> {
    if !crate::mm::vmm::vspace_thread_admission_begin(vspace) {
        return Err("VSpace is being destroyed");
    }
    // Lane 3 proc9: take the page-table edit lock BEFORE the
    // target THREAD lock (order: admission, edit, THREAD), held
    // across the re-walk and commit below. Funnel shootdowns
    // sweep THREAD locks under their edit guard, so
    // edit-before-THREAD matches that edge; the reverse order
    // would close an AB-BA cycle (sec7 fix (a)). Admission end
    // and tracing run after the closure, i.e. after the edit
    // guard drops. The closure body takes no other lock,
    // allocates nothing, and calls no map/unmap funnel, so the
    // edit lock is never re-entered.
    let result: Result<(), &'static str> =
        crate::mm::vmm::with_page_table_edit_locked(|| {
            let mut thread = THREADS[thread_idx].lock();
            let entry_slot = match thread.as_mut() {
                Some(entry) if entry.tcb.generation == generation => entry,
                Some(_) => return Err("stale thread identity"),
                None => return Err("thread not found"),
            };

            if entry_slot.tcb.state.is_active() || entry_slot.tcb.dying {
                return Err("cannot configure an active or dying thread");
            }

            // Lane 3 proc7 funnel re-walk, now also under the
            // edit lock: still under this funnel's admission
            // guard above and the target THREAD lock held here,
            // and before any identity field is touched, re-walk
            // the entry page in the commit VSpace. Holding EDIT
            // across the walk and commit excludes funnel editors
            // between them, closing the inspect-to-commit window
            // for that class. The fresh window must re-pass spawn
            // admission, and when the door supplied a baseline
            // the fresh levels must match it (accessed/dirty
            // masked). Divergence or failed validation refuses
            // here, with zero identity change.
            let inspection =
                PageTableManager::new_for_process(vspace).inspect_page(VirtAddr::new(entry));
            let mut fresh_levels = [0u64; 4];
            let mut fresh_level_count = 0usize;
            fresh_levels[fresh_level_count] = inspection.pml4e;
            fresh_level_count += 1;
            if let Some(pdpte) = inspection.pdpte {
                fresh_levels[fresh_level_count] = pdpte;
                fresh_level_count += 1;
            }
            if let Some(pde) = inspection.pde {
                fresh_levels[fresh_level_count] = pde;
                fresh_level_count += 1;
            }
            if let Some(pte) = inspection.pte {
                fresh_levels[fresh_level_count] = pte;
                fresh_level_count += 1;
            }
            let fresh_window = crate::sched::spawn::exec_window_for_pte_walk(
                entry,
                &fresh_levels[..fresh_level_count],
            );
            let mut fresh_windows = [crate::sched::spawn::ExecWindow { base: 0, len: 0 }; 1];
            let fresh_window_count = match fresh_window {
                Some(window) => {
                    fresh_windows[0] = window;
                    1
                }
                None => 0,
            };
            let validation = crate::sched::spawn::validate_entry_mapped(
                entry,
                &fresh_windows[..fresh_window_count],
            );
            let unchanged = match expected_levels {
                None => true,
                Some(expected) => crate::sched::spawn::walk_levels_unchanged(
                    expected,
                    &fresh_levels[..fresh_level_count],
                ),
            };
            if validation.is_err() || !unchanged {
                let reason = match validation {
                    Err(err) => err.reason(),
                    Ok(()) => crate::sched::spawn::SpawnError::EntryPointUnmapped.reason(),
                };
                return Err(reason);
            }

            entry_slot.switch_ctx = crate::arch::Context::new_user_thread(
                entry_slot.tcb.kernel_stack_top,
                entry,
                user_stack_top,
                0,
                0,
            );
            entry_slot.tcb.context = super::tcb::CpuContext::new_user(entry, user_stack_top);
            entry_slot.tcb.vspace_root = vspace;
            if let Some(root_cap) = cspace_root {
                entry_slot.tcb.set_cspace(root_cap);
            }
            entry_slot.tcb.state = ThreadState::Inactive;
            drop(thread);
            Ok(())
        });
    crate::mm::vmm::vspace_thread_admission_end(vspace);
    if result.is_ok() {
        r01e_trace_tcb("TCB_CONTEXT_INIT", thread_idx);
    }
    result
}

/// Start thread execution.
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
) -> Result<(), &'static str> {
    deliver_arg_block_at_start(thread_idx, generation)?;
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

        if entry.tcb.context.rip == 0 {
            return Err("thread has not been configured");
        }
        if entry.tcb.dying {
            return Err("thread is being deleted");
        }

        if entry.tcb.state != ThreadState::Inactive && entry.tcb.state != ThreadState::Suspended {
            return Err("thread is already started/active");
        }

        entry.tcb.state = ThreadState::Ready;
        entry.sched_ctx.replenish(q.local_ticks);
        let identity = identity_of(entry, thread_idx);
        drop(thread);
        if !push_ready_checked_inner(&mut q, cpu, thread_idx, identity) {
            return Err("thread changed while starting");
        }
        drop(q);
        r01e_trace_tcb("TCB_ENQUEUE", thread_idx);
        return Ok(());
    }
}

/// Lane 1 wave-13: START delivery of a CONFIGURE-carried arg
/// block (`Tcb::arg_block`), consumed exactly once on the
/// first START of an Inactive thread.
///
/// Delivery reuses the start path's existing initial-state
/// mechanism: the switch frame frozen at CONFIGURE by
/// `Context::new_user_thread` (RDI/RSI seed words 0/0, user
/// RSP = configured stack top). The stored block is copied
/// immediately below that stack top
/// (`spawn::arg_delivery_layout`) and the frame is rewritten
/// with RDI = block pointer, RSI = block length, RSP = block
/// base — the same pointer/length scalar pair the boot doors
/// pass in RDI/RSI (`create_user_thread`). The write is the
/// stored-plan copy (`mm::usercopy::copy_to_user_in_vspace`),
/// whose caller-held precondition is the page-table edit lock
/// held across its validate+execute (wave-11 sec9): this
/// funnel takes EDIT before the target THREAD lock (the
/// proc9 funnel order), inside the VSpace thread-admission
/// guard for the probed VSpace, and rewrites the frame and
/// clears the stored length only after the copy succeeds.
/// Any failure (layout, copy, or a target changed under us)
/// refuses START with the frame and stored block untouched.
///
/// Zero-length stored blocks (every legacy caller) and every
/// non-pending shape (stale identity, dying, unconfigured,
/// already started, or Suspended mid-life) return `Ok(())`
/// without touching admission, EDIT, or user memory, so the
/// caller's legacy checks produce their exact errors and
/// behavior. The stored length is cleared under the same
/// EDIT+THREAD hold, so concurrent starters cannot deliver
/// twice and a concurrent CONFIGURE cannot be clobbered.
fn deliver_arg_block_at_start(thread_idx: usize, generation: u64) -> Result<(), &'static str> {
    let vspace = {
        let thread = THREADS[thread_idx].lock();
        match thread.as_ref() {
            Some(entry)
                if entry.tcb.generation == generation
                    && !entry.tcb.dying
                    && entry.tcb.context.rip != 0
                    && entry.tcb.state == ThreadState::Inactive
                    && entry.tcb.arg_block_len > 0 =>
            {
                entry.tcb.vspace_root
            }
            _ => return Ok(()),
        }
    };
    if !crate::mm::vmm::vspace_thread_admission_begin(vspace) {
        return Err("VSpace is being destroyed");
    }
    let result: Result<(), &'static str> =
        crate::mm::vmm::with_page_table_edit_locked(|| {
            let mut thread = THREADS[thread_idx].lock();
            let entry_slot = match thread.as_mut() {
                Some(entry) if entry.tcb.generation == generation => entry,
                _ => return Err("thread changed while starting"),
            };
            if entry_slot.tcb.dying
                || entry_slot.tcb.context.rip == 0
                || entry_slot.tcb.state != ThreadState::Inactive
                || entry_slot.tcb.vspace_root != vspace
                || entry_slot.tcb.arg_block_len == 0
            {
                return Err("thread changed while starting");
            }
            let len = entry_slot.tcb.arg_block_len;
            let layout = match crate::sched::spawn::arg_delivery_layout(
                entry_slot.tcb.context.rsp,
                len,
            ) {
                Some(layout) => layout,
                None => return Err("arg block does not fit user stack"),
            };
            let block = entry_slot.tcb.arg_block;
            crate::mm::usercopy::copy_to_user_in_vspace(vspace, layout.block_ptr, &block[..len])
                .map_err(|_| "arg block delivery copy failed")?;
            entry_slot.switch_ctx = crate::arch::Context::new_user_thread(
                entry_slot.tcb.kernel_stack_top,
                entry_slot.tcb.context.rip,
                layout.new_rsp,
                layout.block_ptr,
                len as u64,
            );
            entry_slot.tcb.context.rsp = layout.new_rsp;
            entry_slot.tcb.context.rdi = layout.block_ptr;
            entry_slot.tcb.context.rsi = len as u64;
            entry_slot.tcb.arg_block = [0; crate::sched::spawn::MAX_ARG_BLOCK];
            entry_slot.tcb.arg_block_len = 0;
            Ok(())
        });
    crate::mm::vmm::vspace_thread_admission_end(vspace);
    result
}

/// Resume thread from faulted state.
pub fn fault_reply_thread(
    thread_idx: usize,
    action: u64,
    restart_entry: Option<u64>,
    fault_patch: Option<FaultPatchRequest>,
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

        if entry.tcb.dying {
            return Err("thread is being deleted");
        }
        if entry.tcb.state != ThreadState::Faulted
            && entry.tcb.state != ThreadState::BlockedOnException
        {
            return Err("thread is not faulted or blocked on exception");
        }

        let ready_priority = match action {
            0 => {
                // Restart policy: park in Inactive
                entry.tcb.pending_ipc = None;
                entry.tcb.pending_send_error = None;
                entry.tcb.notification_bits = 0;
                entry.tcb.fault_snapshot = None;
                entry.tcb.state = ThreadState::Inactive;
                None
            }
            1 => {
                // Resume policy: retry current context
                entry.tcb.fault_snapshot = None;
                entry.tcb.state = ThreadState::Ready;
                entry.sched_ctx.replenish(q.local_ticks);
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
                entry.tcb.context = super::tcb::CpuContext::new_user(entry_point, user_stack_top);
                entry.tcb.context.rflags = user_rflags;
                entry.tcb.context.rax = user_rax;
                entry.tcb.pending_ipc = None;
                entry.tcb.pending_send_error = None;
                entry.tcb.notification_bits = 0;
                entry.tcb.fault_snapshot = None;
                entry.tcb.state = ThreadState::Ready;
                entry.sched_ctx.replenish(q.local_ticks);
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
                entry.tcb.context = super::tcb::CpuContext::new_user(new_rip, new_rsp);
                entry.tcb.context.rflags = new_rflags;
                entry.tcb.context.rax = new_rax;
                entry.tcb.pending_ipc = None;
                entry.tcb.pending_send_error = None;
                entry.tcb.notification_bits = 0;
                entry.tcb.fault_snapshot = None;
                entry.tcb.state = ThreadState::Ready;
                entry.sched_ctx.replenish(q.local_ticks);
                Some(entry.tcb.priority)
            }
            _ => return Err("invalid fault reply action"),
        };

        if let Some(_priority) = ready_priority {
            let identity = identity_of(entry, thread_idx);
            drop(thread);
            if !push_ready_checked_inner(&mut q, cpu, thread_idx, identity) {
                return Err("thread changed while delivering fault reply");
            }
        }
        return Ok(());
    }
}

/// Delete a thread.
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

    // D-door class for the kill stamp below: a faulted death reports
    // FAULTED, any other kill reports KILLED. Captured under the TCB lock
    // before phase 1 overwrites the state.
    let faulted_death: bool;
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
        faulted_death = matches!(
            entry.tcb.state,
            ThreadState::Faulted | ThreadState::BlockedOnException
        );
        entry.tcb.dying = true;
        entry.tcb.deferred_wake = false;
        entry.tcb.state = ThreadState::Inactive;
        entry.tcb.switch_out = None;
        entry.tcb.pending_ipc = None;
        entry.tcb.pending_send_error = None;
        entry.tcb.clear_reply_target();
        entry.tcb.notification_bits = 0;
    }

    // Abandoned-waiter sweep (Lane 3, Wave 9): phase 1 above is the
    // deletion linearization point — the identity matched under the TCB
    // lock and is now Inactive+dying, so it can never claim again.
    // Sweeping here, rather than after the phase-3 erase, also frees the
    // slots when the erase later returns busy (active users) and the
    // reaper retries; the sweep is idempotent across those retries.
    // It runs before the kill stamp below so a self-waited death stages
    // `Unclaimed` for a future waiter instead of being freed as a met
    // record nobody can claim.
    let swept_waiter_records = sweep_abandoned_exit_waiter(identity);
    if swept_waiter_records > 0 {
        crate::serial_println!(
            "[SCHED] delete_thread: swept {} abandoned exit-wait rendezvous of thread {} gen {}",
            swept_waiter_records,
            identity.index,
            identity.generation
        );
    }

    // D-door kill stamp (Lane 3, Wave 3): the phase-1 publication above is
    // the death of this incarnation. First-terminal-wins keeps an earlier
    // orderly/fault record; a TableFull refusal never blocks the teardown.
    note_thread_exit(
        identity,
        lifetime::exit_status_word(
            if faulted_death {
                lifetime::EXIT_CLASS_FAULTED
            } else {
                lifetime::EXIT_CLASS_KILLED
            },
            0,
        ),
    );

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
                phys,
                entry.tcb.provisioned_user_stack_va,
            )
        });
        entry.tcb.prev_ready = None;
        entry.tcb.next_ready = None;
        entry.tcb.prev_blocked = None;
        entry.tcb.next_blocked = None;
        entry.tcb.active_on_cpu = None;
        entry.tcb.switch_out = None;
        // Erase under the same lock that validated the identity: a subsequent
        // occupant gets a fresh generation and cannot match this identity.
        *thread = None;
        stack
    };

    crate::cap::space::unbind_tcb_objects_for(identity);

    // Lane 7 Wave-6: free this dead thread's IRQ bindings so the registry
    // cannot fill with stale entries. Success path only: this runs after the
    // slot erase, never on the busy/active early-returns above. Teardown-only;
    // there is no unbind syscall and mask/unmask semantics are untouched.
    let freed_irqs =
        crate::syscall::release_interrupts_for_thread(identity.index, identity.generation);
    if freed_irqs > 0 {
        crate::serial_println!(
            "[SCHED] delete_thread: released {} IRQ binding(s) of thread {} gen {}",
            freed_irqs,
            identity.index,
            identity.generation
        );
    }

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
        #[cfg(feature = "r01s-alloc-storm")]
        alloc_storm::participate(cpu_id);

        crate::mm::tlb::r01d_ap_idle_poll(cpu_id);

        #[cfg(feature = "r01c1-runtime-mpmc")]
        r01c1_ap_idle_producer(cpu_id);

        let rflags: u64;
        unsafe {
            core::arch::asm!("pushfq", "pop {}", out(reg) rflags, options(nomem, preserves_flags));
        }
        let has_ready = {
            let irq_was_enabled = disable_interrupts();
            let mut q = CORE_QUEUES[cpu_id].lock();

            // Process incoming migrated threads before deciding if we have work
            drain_push_mailbox(&mut q, cpu_id);

            let hr = q.ready_count > 0;
            drop(q);
            restore_interrupts(irq_was_enabled);
            hr
        };

        if has_ready {
            yield_now();
        } else {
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
                let _ = PULL_REQUESTS[victim].enqueue(cpu_id);
                unsafe {
                    crate::arch::x86_64::smp::send_pull_task_ipi(
                        crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(
                            victim as u8,
                        )
                        .expect("pull victim must be a logical CPU"),
                    );
                }
            }

            unsafe {
                core::arch::asm!("hlt", options(nomem, nostack));
            }
        }
    }
}

/// Eagerly save FPU state through an already-held core queue.
///
/// Returns `false` without modifying ownership if the TCB is contended. The
/// caller must then retain the source placement rather than migrate it with
/// stale FPU state.
fn ensure_fpu_saved_in_queue(q: &mut CoreQueue, thread_idx: usize) -> bool {
    if q.fpu_owner == Some(thread_idx) {
        if let Some(mut guard) = THREADS[thread_idx].try_lock() {
            if let Some(entry) = guard.as_mut() {
                unsafe {
                    crate::arch::x86_64::context::fpu_save(&mut entry.tcb.fpu_state);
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
    let mut q = CORE_QUEUES[cpu_id].lock();
    ensure_fpu_saved_in_queue(&mut q, thread_idx)
}

pub static mut LAST_SWITCHED_OUT: [Option<SwitchCompletion>; CORE_QUEUE_COUNT] =
    [None; CORE_QUEUE_COUNT];

// ─── A3 process-exit machinery (PLAN-PHASE7 7.3) ────────────────────────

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
    let mut table = PENDING_EXIT_VSPACES.lock();
    if table
        .iter()
        .flatten()
        .any(|record| record.identity == identity)
    {
        return true;
    }
    for slot in table.iter_mut() {
        if slot.is_none() {
            *slot = Some(PendingExit {
                identity,
                vspace,
                claimed: false,
                vspace_destroyed: false,
            });
            return true;
        }
    }
    false
}

/// A3 conservation baseline (bringup evidence only): captured before the
/// evidence component spawns, compared by the reaper after full teardown.
#[cfg(feature = "bringup-self-tests")]
pub static A3_EXIT_BASELINE: Mutex<Option<(usize, crate::cap::space::RegistryCounts)>> =
    Mutex::new(None);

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

/// Exit-notice rendezvous table (Lane 3, Wave 3): the death-notice half
/// `SYS_PROCESS_EXIT` and the kill paths were missing. Bounded like
/// `PENDING_EXIT_VSPACES` — a full table refuses fail-closed and the
/// death itself is never blocked by a refusal.
pub static EXIT_NOTICES: Mutex<lifetime::ExitNoticeTable> =
    Mutex::new(lifetime::ExitNoticeTable::new());

/// Publish the terminal `(deceased, status)` transition. First-terminal-wins
/// (a second record for the same incarnation is refused, never overwritten).
/// When the rendezvous completes (`Delivered`), exactly the parked waiter is
/// woken. A refusal (duplicate or full table) is silently ignored: the
/// notice is best-effort, the teardown is not.
pub fn note_thread_exit(identity: TcbIdentity, status: u64) {
    let waiter = {
        let mut table = EXIT_NOTICES.lock();
        match table.record_exit(identity, status) {
            Ok(lifetime::ExitDelivery::Delivered(waiter)) => Some(waiter),
            _ => None,
        }
    };
    if let Some(waiter) = waiter {
        unblock_thread_exact(waiter.index, waiter.generation);
    }
}

/// Park the SYS_EXIT_WAIT caller on the deceased's notice
/// (register-before-exit) or meet an already staged death
/// (exit-before-register). The caller must have published its wait state
/// first (see the door arm); the table only records the rendezvous.
pub fn exit_wait_register(
    deceased: TcbIdentity,
    waiter: TcbIdentity,
) -> Result<lifetime::ExitDelivery, lifetime::ExitNoticeError> {
    EXIT_NOTICES.lock().register_waiter(deceased, waiter)
}

/// Reap-once status read for the SYS_EXIT_WAIT caller that just woke (or
/// met a staged death inline). Only the notified waiter, exactly once.
pub fn exit_wait_claim(
    deceased: TcbIdentity,
    waiter: TcbIdentity,
) -> Result<u64, lifetime::ExitNoticeError> {
    EXIT_NOTICES.lock().claim_status(deceased, waiter)
}

/// Undo an exit-wait wait-state publication without switching: restores
/// Running when the fence was never installed (door refused, or death
/// already staged so the claim runs inline) and consumes only this wait's
/// reply-target edge (which names the deceased), never another rendezvous's.
pub fn unpublish_exit_wait(waiter: TcbIdentity, deceased: TcbIdentity) {
    with_tcb_mut(waiter.index, |tcb| {
        if tcb.generation != waiter.generation {
            return;
        }
        if tcb.state == ThreadState::BlockedOnReceive {
            tcb.state = ThreadState::Running;
        }
        tcb.take_reply_target(deceased);
    });
}

/// Recycle a consumed exit-notice slot (post-claim teardown). Only a
/// `Claimed` tombstone is recycled; live rendezvous survive the sweep.
pub fn release_claimed_exit_notice(identity: TcbIdentity) -> bool {
    EXIT_NOTICES.lock().release_if_claimed(identity)
}

/// Sweep rendezvous abandoned by a deleted waiter (Lane 3, Wave 9).
/// The only production caller is `delete_thread_identified_inner`,
/// immediately after its phase-1 publication (Inactive+dying under the
/// TCB lock): from that linearization point the identity can never
/// wake, claim or re-register — `dying` is sticky for the occupant and
/// slot reuse bumps the generation — so freeing its `AwaitingExit` and
/// `Notified` records cannot lose a claimable death. Evidence is
/// re-captured under the TCB lock and released before the table lock
/// is taken (the `note_thread_exit` pattern, no nested holding); the
/// capture-to-sweep window is safe because reuse only ever replaces
/// the occupant with a different generation, which the sweep's
/// full-identity match cannot touch. Any other evidence shape refuses
/// fail-closed in the guarded sweep.
pub fn sweep_abandoned_exit_waiter(identity: TcbIdentity) -> usize {
    let (slot_present, generation_matches, dying) = match THREADS.get(identity.index) {
        Some(slot) => match slot.lock().as_ref() {
            Some(entry) => (
                true,
                identity.matches(identity.index, entry.tcb.generation),
                entry.tcb.dying,
            ),
            None => (false, false, false),
        },
        None => (false, false, false),
    };
    EXIT_NOTICES.lock().sweep_abandoned_waiter_guarded(
        identity,
        slot_present,
        generation_matches,
        dying,
    )
}

/// Stamp the FAULTED terminal transition for the current thread. Called by
/// the fault-delivery path before it parks the thread. First-terminal-wins:
/// a faulted incarnation reports FAULTED even if a handler later resumes it
/// and it exits orderly afterwards.
pub fn note_current_fault_exit() {
    let Some(idx) = current_thread_idx() else {
        return;
    };
    let identity = match with_tcb_mut(idx, |tcb| TcbIdentity::new(idx, tcb.generation)) {
        Some(identity) => identity,
        None => return,
    };
    note_thread_exit(
        identity,
        lifetime::exit_status_word(lifetime::EXIT_CLASS_FAULTED, 0),
    );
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

    // D-door sweep integration (Lane 3, Wave 3): recycle the consumed
    // notice slot. Only a `Claimed` tombstone is recycled; a staged, parked
    // or undelivered rendezvous survives the sweep for a late waiter.
    release_claimed_exit_notice(identity);

    // Bringup evidence: when the last pending exit is reaped and a
    // baseline exists, assert full conservation (PMM + typed registries).
    #[cfg(feature = "bringup-self-tests")]
    {
        let drained = {
            let table = PENDING_EXIT_VSPACES.lock();
            table.iter().all(|slot| slot.is_none())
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

#[unsafe(no_mangle)]
pub extern "C" fn clear_last_switched_out() {
    let cpu = crate::mm::tlb::current_cpu_index();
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
    }
}

fn execute_switch(pending: PendingSwitch) {
    clear_last_switched_out();
    let cpu = crate::mm::tlb::current_cpu_index();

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
    if pending.new_kernel_stack != 0 {
        crate::arch::x86_64::tss::set_rsp0(pending.new_kernel_stack);
        crate::arch::x86_64::syscall::set_kernel_stack(pending.new_kernel_stack);
    }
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
        unsafe { crate::arch::Context::switch_to(old_ctx, new_ctx) };

        clear_last_switched_out();
    }
}

#[inline]
fn interrupts_enabled() -> bool {
    let rflags: u64;
    unsafe {
        core::arch::asm!("pushfq", "pop {}", out(reg) rflags, options(nomem, preserves_flags));
    }
    (rflags & (1 << 9)) != 0
}

#[inline]
fn disable_interrupts() -> bool {
    let was_enabled = interrupts_enabled();
    if was_enabled {
        unsafe {
            core::arch::asm!("cli", options(nomem, nostack, preserves_flags));
        }
    }
    was_enabled
}

#[inline]
fn restore_interrupts(was_enabled: bool) {
    if was_enabled {
        unsafe {
            core::arch::asm!("sti", options(nomem, nostack, preserves_flags));
        }
    }
}

/// Handles a Work-Stealing PULL_TASK IPI.
pub fn handle_pull_task_ipi() {
    let my_cpu = crate::mm::tlb::current_cpu_index();

    while let Some(thief_cpu) = PULL_REQUESTS[my_cpu].dequeue() {
        #[cfg(feature = "r01c1-runtime-mpmc")]
        r01c1_note_pull_wakeup(my_cpu, thief_cpu);

        if thief_cpu == my_cpu {
            continue;
        }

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
                }
                if candidate.is_some() {
                    break;
                }
            }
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
            }
        }
    }
}
