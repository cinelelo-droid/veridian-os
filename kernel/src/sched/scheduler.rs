//! # Priority-Based Preemptive Scheduler
//!
//! 256 priority levels with round-robin within each level.
//! Decentralized per-core run queues to prevent spinlock contention.
//! Uses fine-grained locking on thread slots rather than a single global lock.

#[cfg(feature = "r01c2-smp-migration")]
use core::sync::atomic::AtomicUsize;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use crate::irqmutex::IrqMutex as Mutex;

use super::placement::{self, ThreadPlacement, CORE_QUEUE_COUNT};
use super::sc::SchedContext;
use super::tcb::{Tcb, ThreadState};
use crate::arch::x86_64::fpu_policy::{
    eager_save_verdict, move_allowed, retire_record, EagerSave, FpuOwner,
};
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
/// `KERNEL_STACKS` is one static array of page-aligned slots; each slot's
/// first 4 KiB is a guard band unmapped by `mm::stack_guard::install`, so
/// an underflow faults on the slot's own guard instead of silently
/// rewriting the neighbouring slot's top page — which is exactly where a
/// blocked thread's parked syscall frame lives (`kernel_stack_top - 0x80`).
/// On the debug build the SYS_TCB_CREATE chain (`dispatch` ~76 KiB +
/// `create_managed_user_thread` ~22 KiB + `alloc_slot` ~21 KiB + `Tcb`
/// construction ~10 KiB ≈ 130 KiB) exceeded the previous 128 KiB slot and
/// zeroed a neighbour's parked frame, surfacing as lost IPC wakes (the
/// storage-d2 late-lookup timeouts: the registry's BlockedOnReceive
/// waiter's frame read `rax = 0`, so SYS_CALL pops treated it as residual
/// linkage — and the lane-04 build's stale-pop repair then re-linked it
/// unconditionally, creating the durable head-of-line poison behind
/// "Failed to register!"). 256 KiB usable + guard restores ~2x headroom
/// over the measured worst chain AND makes any residual underflow a loud
/// #PF rather than a silent wipe.
///
/// LANE-06 round-2: this budget is ALSO the IRQ budget — IRQ vectors
/// (32-47 + IPIs 250-252) run on the interrupted stack (ist=0 in the
/// IDT), so the worst-case bound is
/// deepest_kernel_chain + irq_appetite ~ 130 KiB + 8.7 KiB measured
/// ([IRQ] stack hi-water=12608 on -smp 4;
/// R01E_INTERRUPT_RESERVE_BYTES carries the pinned margin). Nested
/// IRQs cannot add to it: every IDT gate is an interrupt gate and the
/// probe counted nest=0 over >400k entries. ADR-0011 records why a
/// dedicated IST stack for IRQs was rejected: it would SHRINK the
/// handler headroom (16 KiB IST vs >= 117 KiB residual here) while
/// re-introducing the stack-switch complexity the audit set out to
/// remove.
pub const STACK_SIZE: usize = 256 * 1024;

/// LANE-06: bytes reserved at the LOW end of every `KERNEL_STACKS` slot —
/// carved out as an unmapped hardware guard page by
/// `mm::stack_guard::install` during `mm::init`. The band sits at the slot
/// base, so a downward underflow faults on THIS slot's guard before it can
/// reach the previous slot's parked frame: the neighbouring-slot wipe class
/// the 256 KiB sizing alone could only make unlikely is now closed by the
/// MMU. `STACK_SIZE` stays the USABLE depth — the guard band rides on top
/// of it, not instead of it.
pub const KERNEL_STACK_GUARD_SIZE: usize = 4096;

// Measured from the debug ELF for the R0.1E failure path: `dispatch` reserves
// 0xb798 bytes and `create_managed_user_thread` reserves 0x53c0.  Reserve an
// additional 16 KiB for the syscall/interrupt boundary and reject reductions
// that reintroduce that proven underflow.
//
// LANE-06 round-2 (`lane06-irq-stack-probe`, docs/ring0/decisions/
// ADR-0011): IRQ vectors 32-255 run on the interrupted stack by design —
// QEMU -smp 4 measured the full handler appetite (stub + dispatch +
// timer→scheduler→execute_switch→switch_to leaf, the deepest chain) at
// 8656 B self-consumption, worst combined depth 12608 B, zero nested
// entries over >400k IRQs. The reserve must cover the measured appetite
// with >= ~1.9x margin: 16 KiB pins 8656 B at 1.89x (round up; the chain
// can only grow, never shrink silently — the host suite pins this
// constant against the measured bound).
const R01E_DISPATCH_FRAME_BYTES: usize = 0xb798;
const R01E_MANAGED_TCB_FRAME_BYTES: usize = 0x53c0;
const R01E_INTERRUPT_RESERVE_BYTES: usize = 16 * 1024;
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

/// Aligned stack slot: `[guard band][usable STACK_SIZE]`.
///
/// `align(4096)` keeps every slot's guard band exactly page-aligned (the
/// installer unmaps whole pages), and the guard sits at offset 0 — the
/// first bytes a downward underflow crosses. Usable depth is unchanged:
/// `bytes` is still a full `STACK_SIZE`, so `get_kernel_stack_ptr` /
/// `get_kernel_stack_top` semantics are identical to the pre-guard
/// layout; only the slot STRIDE grew (256 KiB + 4 KiB).
#[repr(C, align(4096))]
struct StackPage {
    _guard: [u8; KERNEL_STACK_GUARD_SIZE],
    bytes: [u8; STACK_SIZE],
}

// The installer's page-at-a-time unmap requires: guard at offset 0,
// `bytes` immediately above it, slot stride a whole number of pages.
const _: () = assert!(core::mem::align_of::<StackPage>() == 4096);
const _: () = assert!(core::mem::offset_of!(StackPage, _guard) == 0);
const _: () = assert!(core::mem::offset_of!(StackPage, bytes) == KERNEL_STACK_GUARD_SIZE);
const _: () = assert!(core::mem::size_of::<StackPage>() % 4096 == 0);
const _: () = assert!(
    core::mem::size_of::<StackPage>() == STACK_SIZE + KERNEL_STACK_GUARD_SIZE
);

static mut KERNEL_STACKS: [StackPage; MAX_THREADS] = {
    const INIT: StackPage = StackPage {
        _guard: [0u8; KERNEL_STACK_GUARD_SIZE],
        bytes: [0u8; STACK_SIZE],
    };
    [INIT; MAX_THREADS]
};

/// Guard-band geometry of the `KERNEL_STACKS` array — consumed once by
/// `mm::stack_guard::install` during `mm::init`. The table base is the
/// first slot's guard byte (slot 0's band), and every band sits
/// `stride` apart, so `count` page-sized unmaps cover the whole array.
pub fn kernel_stack_guard_table() -> crate::mm::stack_guard::GuardTable {
    crate::mm::stack_guard::GuardTable {
        base: &raw const KERNEL_STACKS as u64,
        stride: core::mem::size_of::<StackPage>() as u64,
        count: MAX_THREADS,
        name: "KERNEL_STACKS",
    }
}

/// Is `rsp` inside the USABLE region of some `KERNEL_STACKS` slot?
/// O(1): slot geometry lets the range check stay a divide instead of a
/// 256-entry scan. Guard bands reject — a parked frame can never
/// legitimately live in the first 4 KiB of a slot.
fn kernel_stacks_usable_contains(rsp: u64) -> bool {
    let base = unsafe { KERNEL_STACKS[0].bytes.as_ptr() as u64 }
        - KERNEL_STACK_GUARD_SIZE as u64;
    let stride = core::mem::size_of::<StackPage>() as u64;
    if rsp < base {
        return false;
    }
    let slot = (rsp - base) / stride;
    if slot >= MAX_THREADS as u64 {
        return false;
    }
    (rsp - base) % stride >= KERNEL_STACK_GUARD_SIZE as u64
}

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

#[derive(Clone, Copy)]
struct PendingSwitch {
    old_idx: Option<usize>,
    new_idx: usize,
    new_vspace: PhysAddr,
    old_vspace: PhysAddr,
    new_kernel_stack: u64,
    force_tlb_flush: bool,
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
    /// C6 follow-up: `Tcb::generation` of `fpu_owner` when it was
    /// recorded. Slots are recycled, so the index alone cannot tell the
    /// owner from a later occupant of the same slot; a mismatch means the
    /// owner is dead and its live registers belong to nobody.
    pub fpu_owner_gen: u64,
}

impl CoreQueue {
    /// hark/fpu-ipi: this core's lazy-FPU ownership record as one value.
    pub fn fpu_record(&self) -> Option<FpuOwner> {
        self.fpu_owner.map(|idx| FpuOwner { idx, generation: self.fpu_owner_gen })
    }

    /// hark/fpu-ipi: replace the ownership record (`None` drops it).
    pub fn set_fpu_record(&mut self, record: Option<FpuOwner>) {
        match record {
            Some(o) => {
                self.fpu_owner = Some(o.idx);
                self.fpu_owner_gen = o.generation;
            }
            None => self.fpu_owner = None,
        }
    }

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
            fpu_owner_gen: 0,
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

/// Lane-06 wedge forensics: heartbeat period in global PIT ticks
/// (~10 ms each at ~100 Hz => ~2 s per beat). Beats are driven off the
/// TICKS counter, NOT local_ticks: a core's local_ticks domain freezes
/// whenever its oneshot timer is disarmed (delay==0), which is exactly
/// the "dead core" condition the heartbeat must still be able to expose
/// via *missing* beats — but a live core must beat regardless of its
/// armed-timer state, so the wall-clock tick counter is the authority.
#[cfg(feature = "lane06-hb")]
const LANE06_HB_PERIOD_TICKS: u64 = 200;
/// Lane-06 wedge forensics: last beat index emitted per core.
#[cfg(feature = "lane06-hb")]
static LANE06_HB_BEAT: [AtomicU64; CORE_QUEUE_COUNT] =
    [const { AtomicU64::new(0) }; CORE_QUEUE_COUNT];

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
    // L13-2: the traced thread's VSpace can die under this diagnostic
    // walk (kill races the trace) — pin the record so the page tables
    // cannot be reclaimed between here and inspect_page; a refused pin
    // degrades the trace to leaf=0 rather than walking freed tables.
    let vspace_pinned = vspace != PhysAddr::ZERO && crate::mm::vmm::pin_vspace_walk(vspace);
    let code = (rip != 0 && vspace_pinned)
        .then(|| PageTableManager::new_for_process(vspace).inspect_page(VirtAddr::new(rip)));
    let stack = (rsp != 0 && vspace_pinned)
        .then(|| PageTableManager::new_for_process(vspace).inspect_page(VirtAddr::new(rsp - 1)));
    if vspace_pinned {
        crate::mm::vmm::unpin_vspace_walk(vspace);
    }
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
            // LANE-09 r10: the row belongs to the occupant, not the slot —
            // a recycled slot must not inherit the previous thread's
            // counters. tid=0 keeps the placeholder invisible.
            crate::syscall::clear_sched_row(i);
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
            // LANE-09 r10: slot free hides the row.
            crate::syscall::clear_sched_row(idxs[i]);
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
    // priority; the base-priority argument is only the fallback for a
    // missing TCB. The TCB lock is free here — every call site drops it
    // before requeueing.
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
            #[cfg(feature = "pi-inheritance")]
            {
                entry.tcb.ready_pri = pri as u8;
            }
            // LANE-09 r10: tail-insert IS the queue-entry event — stamp
            // the wait clock and republish the row. A re-placement
            // (reprio, preempt-requeue) restarts the stint. Idle-
            // reserved slots are exempt: the idle sits queue-resident
            // BY DESIGN — its residency is fallback, not starvation, so
            // it must never carry the STARVED flag.
            if !placement::is_idle_thread_index(idx) {
                entry.tcb.sched_ready_since = crate::arch::x86_64::timer::ticks();
            }
            crate::syscall::publish_sched_row(idx, &entry.tcb);
        }
        queue.tail = Some(idx);
    } else {
        let mut thread = THREADS[idx].lock();
        if let Some(ref mut entry) = *thread {
            entry.tcb.prev_ready = None;
            entry.tcb.next_ready = None;
            #[cfg(feature = "pi-inheritance")]
            {
                entry.tcb.ready_pri = pri as u8;
            }
            // LANE-09 r10: same stamp on the empty-queue arm — with the
            // same idle-reserved exemption (fallback, not starvation).
            if !placement::is_idle_thread_index(idx) {
                entry.tcb.sched_ready_since = crate::arch::x86_64::timer::ticks();
            }
            crate::syscall::publish_sched_row(idx, &entry.tcb);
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
    // Lane-10 root fix: idle-reserved indices (0..3) must never enter the
    // migration funnel. An idle `switch_ctx` is not a portable frame -- on
    // the BSP it is the live continuation of the boot execution context on
    // the physmap-aliased boot stack. Delivering it to a remote ready list
    // lets a foreign core consume that frame while the owning core's idle
    // fallback can consume it too (double dispatch); `switch_to`'s `ret`
    // then faults on the picked-over stack -- the observed cross-core
    // first-dispatch crash.
    if !placement::migration_candidate_is_legal(thread_idx) {
        return Err("cannot migrate an idle-reserved thread");
    }
    let mut thread = THREADS[thread_idx].lock();
    let entry = thread.as_mut().ok_or("thread not found")?;
    if entry.tcb.assigned_cpu as usize != source_cpu
        || entry.tcb.state != ThreadState::Ready
        || entry.tcb.active_on_cpu.is_some()
    {
        return Err("thread is not a source-ready migration candidate");
    }
    if entry.tcb.is_migrating {
        return Err("thread is already migrating");
    }
    entry.tcb.migration_generation = entry.tcb.migration_generation.wrapping_add(1);
    let local_sequence = entry.tcb.migration_generation;
    let message =
        placement::MigrationMessage::for_tcb(thread_idx, source_cpu, target_cpu, local_sequence);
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
) -> Result<(), &'static str> {
    if thread_idx >= MAX_THREADS || !placement::valid_cpu(source_cpu) {
        return Err("invalid timed-out migration");
    }
    let mut source_queue = CORE_QUEUES[source_cpu].lock();
    let mut thread = THREADS[thread_idx].lock();
    let entry = thread.as_mut().ok_or("thread not found")?;
    if entry.tcb.assigned_cpu as usize != source_cpu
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
    let _ = destination_cpu;
    drop(thread);
    push_ready_back_inner(&mut source_queue, priority, thread_idx);
    #[cfg(feature = "r01c2-smp-migration")]
    if r01c2_is_rx(thread_idx) && R01C2_TIMEOUT_HELD_MESSAGE.load(Ordering::Acquire) == sequence {
        let message = placement::MigrationMessage::for_tcb(
            thread_idx,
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
                    ))
                } else {
                    None
                }
            })
        };
        if let Some((source_cpu, destination_cpu, sequence, priority)) = candidate {
            #[cfg(not(feature = "r01c2-smp-migration"))]
            let _ = destination_cpu;
            #[cfg(feature = "r01c2-smp-migration")]
            if r01c2_is_tracked(thread_idx) {
                let message = placement::MigrationMessage::for_tcb(
                    thread_idx,
                    source_cpu,
                    destination_cpu,
                    sequence,
                );
                r01c2_trace("ROLLBACK_BEGIN", message, source_cpu, "InTransit");
            }
            let _ = rollback_timed_out_migration(thread_idx, source_cpu, sequence, priority);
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
    THREADS[thread_idx]
        .lock()
        .as_ref()
        .map(|entry| entry.tcb.effective_priority as usize)
        .unwrap_or(0)
}

#[cfg(not(feature = "pi-inheritance"))]
#[inline]
fn priority_for_thread(thread_idx: usize) -> usize {
    THREADS[thread_idx]
        .lock()
        .as_ref()
        .map(|entry| entry.tcb.priority as usize)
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

/// D4: the placement input for `push_ready_back_inner` is the effective
/// priority; the base-priority argument is only the fallback for a missing
/// TCB.
#[cfg(feature = "pi-inheritance")]
fn pi_placement_priority(idx: usize, fallback: usize) -> usize {
    THREADS[idx]
        .lock()
        .as_ref()
        .map(|entry| entry.tcb.effective_priority as usize)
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
            let guard = THREADS[donor].lock();
            match guard.as_ref() {
                Some(entry) if !entry.tcb.dying => entry.tcb.effective_priority,
                _ => return,
            }
        };
        let (changed, onward) = {
            let mut guard = THREADS[peer].lock();
            match guard.as_mut() {
                Some(entry) if !entry.tcb.dying => {
                    let old_effective = entry.tcb.effective_priority;
                    let record =
                        crate::sched::pi::apply_offer(entry.tcb.donated_by, donor, donor_eff);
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
        let mut guard = THREADS[peer].lock();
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
        let mut guard = THREADS[donor].lock();
        match guard.as_mut() {
            Some(entry) => {
                let old = entry.tcb.pi_donated_to;
                if old != new_peer {
                    entry.tcb.pi_donated_to = new_peer;
                }
                old
            }
            None => return,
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
/// its effective priority donates along the `reply_server` dependency.
/// Called at the reply-link pairing sites (the 10.1 invariant is not
/// touched; this only observes the pairing that already happens there).
#[cfg(feature = "pi-inheritance")]
pub(crate) fn pi_note_reply_wait(client_idx: usize, server_idx: usize) {
    pi_move_donation(client_idx, Some(server_idx));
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
            // Lane-10: idle-reserved indices are never legitimate mailbox
            // payloads -- `begin_remote_migration` refuses them, so any
            // message naming one is stale or corrupt; drop it.
            if migrated_idx >= MAX_THREADS
                || !crate::sched::placement::migration_candidate_is_legal(migrated_idx)
                || !message.checksum_is_valid()
            {
                None
            } else {
                let mut guard = THREADS[migrated_idx].lock();
                guard.as_mut().and_then(|entry| {
                    if entry.tcb.assigned_cpu == message.source_cpu as u8
                        && entry.tcb.state == ThreadState::Ready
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
                        Some(priority)
                    } else {
                        None
                    }
                })
            }
        };
        if let Some(priority) = delivery {
            push_ready_back_inner(q, priority, migrated_idx);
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
    // C2-D4 (feature `pi-inheritance`): the queue level is the one recorded
    // at insert (`ready_pri`) — a donation may have raised the effective
    // priority while the thread sat queued. The default arm is byte-for-byte
    // the pre-gate code: the zero-delta identity gate is literal.
    #[cfg(feature = "pi-inheritance")]
    let (prev, next, pri) = {
        let thread = THREADS[thread_idx].lock();
        if let Some(ref entry) = *thread {
            (
                entry.tcb.prev_ready,
                entry.tcb.next_ready,
                entry.tcb.ready_pri as usize,
            )
        } else {
            return;
        }
    };
    #[cfg(not(feature = "pi-inheritance"))]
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
        // LANE-09 r10: unlink IS the queue-exit event — charge the stint
        // into the wait accumulator and clear the residency stamp. The
        // republish keeps the row's `state` honest for stale-drops and
        // suspends too (the flag keys on ready_since, so it cannot lie).
        if was_in_queue && entry.tcb.sched_ready_since != 0 {
            let now = crate::arch::x86_64::timer::ticks();
            entry.tcb.sched_wait_ticks = entry
                .tcb
                .sched_wait_ticks
                .saturating_add(now.saturating_sub(entry.tcb.sched_ready_since));
            entry.tcb.sched_ready_since = 0;
        }
        crate::syscall::publish_sched_row(thread_idx, &entry.tcb);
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

    let mut threads = THREADS[cpu_id].lock();
    *threads = Some(ThreadEntry {
        tcb: idle_tcb,
        switch_ctx: crate::arch::Context::zero(),
        sched_ctx: SchedContext::default(),
    });
    // LANE-09 r10: idle rows exist too — publish so `top` shows the
    // per-core idle slots rather than an empty first page. A no-op
    // before the telemetry page exists.
    if let Some(ref entry) = *threads {
        crate::syscall::publish_sched_row(cpu_id, &entry.tcb);
    }

    CORE_QUEUES[cpu_id].lock().current = Some(cpu_id);
}

/// Initialize the scheduler subsystem on the BSP.
pub fn init() {
    init_ap_idle(0);
    crate::serial_println!("[SCHED] Initialized heapless scheduler on BSP");
}

/// Lane-10 (2026-10-15): spawn-time CPU spread — RESOLVED.
///
/// The original "cross-core first dispatch crashes `switch_to` at `retq`"
/// defect (WSL2-KVM SMP4, kernel/logs/lane10/ADJUDICATION.md §9) was
/// root-caused to an ownership violation, not to spawn placement or the
/// `Context::new_user_thread` frame: a pushed-back IDLE thread sits in
/// its core's ready list at priority 0 with an all-CPU affinity mask, so
/// `handle_pull_task_ipi` work stealing (and the migrate/affinity verbs)
/// could migrate an idle-reserved index (0..3) into a foreign run queue.
/// The idle `switch_ctx` is not a portable frame — on the BSP it is the
/// live boot-execution continuation saved on the physmap-aliased boot
/// stack — so a remote first dispatch consumed a frame that the owning
/// core's idle fallback could consume concurrently (double dispatch),
/// and `switch_to`'s `ret` faulted on the picked-over stack.
///
/// Every migration funnel now refuses `idx < 4` via
/// `placement::migration_candidate_is_legal` (see `begin_remote_migration`
/// and the r01a-host regression `idle_reserved_indices_can_never_enter_
/// remote_migration`). With idle placement permanently core-local, remote
/// first dispatch only ever involves `KERNEL_STACKS`-resident frames —
/// spread is safe and stays enabled.

/// Spawn-time placement cursor for the round-robin spread over the
/// online CPU set.
static SPAWN_CPU_CURSOR: AtomicU64 = AtomicU64::new(0);

/// Spawn-time placement policy: round-robin over `ONLINE_TLB_CPUS` once
/// the scheduler is live; BSP-only before that and on UP topologies.
fn spawn_placement_cpu() -> u8 {
    if !SCHEDULER_ACTIVE.load(Ordering::Acquire) {
        return 0;
    }
    let online =
        crate::mm::tlb::ONLINE_TLB_CPUS.load(Ordering::Acquire) & ((1u64 << CORE_QUEUE_COUNT) - 1);
    if online == 0 || online == 1 {
        return 0; // BSP-only topology (UP boot or pre-AP): nothing to spread across
    }
    let cursor = SPAWN_CPU_CURSOR.fetch_add(1, Ordering::Relaxed) as usize;
    for off in 0..CORE_QUEUE_COUNT {
        let cpu = (cursor + off) % CORE_QUEUE_COUNT;
        if online & (1u64 << cpu) != 0 {
            return cpu as u8;
        }
    }
    0
}

/// Wake a remote core whose run queue just received a spawned thread.
fn preempt_remote_if_needed(target_cpu: usize) {
    let my_cpu = crate::mm::tlb::current_cpu_index();
    if target_cpu != my_cpu {
        unsafe {
            crate::arch::x86_64::smp::send_preemption_ipi(
                crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(target_cpu as u8)
                    .expect("scheduler target must be a logical CPU"),
            );
        }
    }
}

/// Create a new user thread.
///
/// LANE-09 invariant pin — the `alloc_slot` expect is BOOT-ONLY, not
/// ring-3 reachable: the only callers are `loader::spawn_user_process`
/// (the init load, `main.rs`) and `component::consumer::spawn_component`
/// (the embedded-manifest spawn pipeline — `consumer.rs` documents
/// "there is no SYS_SPAWN"; components spawn at boot, never by
/// syscall). The runtime thread-creation path an agent can actually
/// reach is `SYS_TCB_CREATE` → `create_managed_user_thread`, which
/// already refuses typed (`ok_or("no free thread slots")` → `u64::MAX`).
/// Pool exhaustion at boot needs >252 threads in the init+manifest set —
/// that is a boot-config defect, and a fail-closed halt is the
/// established boot style. `Option` propagation would only move the
/// panic to the two boot callers' own `expect`s.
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
) -> usize {
    let idx = alloc_slot().expect("[SCHED] No free thread slots!");
    let stack_top = get_kernel_stack_top(idx);

    let mut tcb = Tcb::new(name);
    tcb.priority = priority;
    #[cfg(feature = "pi-inheritance")]
    {
        tcb.effective_priority = priority;
    }
    tcb.state = ThreadState::Ready; // CRITICAL: Thread must be ready to be scheduled!
    tcb.configure_user(entry, user_stack_top, vspace);
    tcb.kernel_stack_top = stack_top;
    // Lane-10: round-robin spawn spread over the online CPU set.
    let assigned = spawn_placement_cpu();
    tcb.assigned_cpu = assigned;
    tcb.set_user_arg0(user_arg0);
    tcb.set_cspace(cspace);

    let switch_ctx =
        crate::arch::Context::new_user_thread(stack_top, entry, user_stack_top, rdi, rsi);
    let sched_ctx = SchedContext::default();

    *THREADS[idx].lock() = Some(ThreadEntry {
        tcb,
        switch_ctx,
        sched_ctx,
    });

    let mut q = CORE_QUEUES[assigned as usize].lock();
    push_ready_back_inner(&mut q, priority as usize, idx);
    drop(q);
    preempt_remote_if_needed(assigned as usize);

    crate::serial_println!(
        "[SCHED] Created user thread \"{}\" idx={}, stack_top={:#x}, cpu={}",
        name,
        idx,
        stack_top,
        assigned
    );
    r01e_trace_tcb("TCB_CREATE", idx);
    r01e_trace_tcb("TCB_CONTEXT_INIT", idx);
    r01e_trace_tcb("TCB_VSPACE_ASSIGN", idx);
    r01e_trace_tcb("TCB_CODE_MAP", idx);
    r01e_trace_tcb("TCB_STACK_MAP", idx);
    r01e_trace_tcb("TCB_ENQUEUE", idx);
    #[cfg(feature = "r01e-tcb-pf-diagnostic")]
    crate::serial_println!("[R01E] TCB mapping validated");
    idx
}

/// Create an inactive managed user thread.
///
/// `user_argv` is the packed startup-argument descriptor from
/// `SYS_TCB_CREATE` rdx (`(len << 48) | page_va`, 0 = none): stored on
/// the TCB and unpacked by `configure_user_thread` into the child's
/// initial RDI/RSI at every (re)configure.
///
/// `name_ptr`/`name_len` are the syscall's R10/R8 debug-name pair
/// (LANE-09 thread naming): `name_len == 0` — the pre-name
/// reserved-zero form every extant caller emits — selects the legacy
/// "tcb-child" placeholder; otherwise a bounded
/// (<= `USER_TCB_NAME_MAX_LEN`) UTF-8 copyin out of the CALLER's
/// VSpace (still the active one inside the syscall, same discipline
/// as `SYS_PRINT`) stamps the TCB at create, so [SCHED]/[FAULT]/
/// watchdog prints carry the component name. The pair is decoded
/// BEFORE `alloc_slot` — a malformed descriptor refuses the create
/// without consuming a thread slot, and the refusal rides the same
/// `Err` → `u64::MAX` + serial-log path as slot exhaustion.
pub fn create_managed_user_thread(
    name_ptr: u64,
    name_len: u64,
    priority: u8,
    cspace_root: Capability,
    vspace_root: PhysAddr,
    user_arg0: u64,
    user_argv: u64,
) -> Result<usize, &'static str> {
    let mut name_buf =
        [0u8; veridian_shared::syscall_abi::USER_TCB_NAME_MAX_LEN as usize];
    let name: &str = if name_len == 0 {
        "tcb-child"
    } else {
        if name_len > veridian_shared::syscall_abi::USER_TCB_NAME_MAX_LEN
            || name_ptr == 0
        {
            return Err("malformed TCB name descriptor");
        }
        // name_len ∈ 1..=32 — the try_from cannot fail on a 64-bit
        // host; kept fail-closed rather than a raw `as` cast.
        let len =
            usize::try_from(name_len).map_err(|_| "TCB name length out of range")?;
        crate::mm::usercopy::copy_from_user(name_ptr, &mut name_buf[..len])
            .map_err(|_| "TCB name range not mapped in caller VSpace")?;
        core::str::from_utf8(&name_buf[..len]).map_err(|_| "TCB name is not UTF-8")?
    };
    let idx = alloc_slot().ok_or("no free thread slots")?;
    let stack_top = get_kernel_stack_top(idx);

    let mut tcb = Tcb::new(name);
    tcb.priority = priority;
    #[cfg(feature = "pi-inheritance")]
    {
        tcb.effective_priority = priority;
    }
    tcb.state = ThreadState::Inactive;
    tcb.kernel_stack_top = stack_top;
    tcb.vspace_root = vspace_root;
    tcb.set_cspace(cspace_root);
    tcb.set_user_arg0(user_arg0);
    tcb.set_user_argv(user_argv);
    // Lane-10: managed children spread across online CPUs.
    let assigned = spawn_placement_cpu();
    tcb.assigned_cpu = assigned;

    {
        let mut slot = THREADS[idx].lock();
        *slot = Some(ThreadEntry {
            tcb,
            switch_ctx: crate::arch::Context::zero(),
            sched_ctx: SchedContext::default(),
        });
        // LANE-09 r10: a managed child is created Inactive and may sit
        // pre-start indefinitely — publish now so `top` shows the named
        // row (state=inactive) instead of an invisible slot until the
        // first queue link.
        if let Some(ref entry) = *slot {
            crate::syscall::publish_sched_row(idx, &entry.tcb);
        }
    }

    crate::serial_println!(
        "[SCHED] Created managed user thread \"{}\" idx={}, stack_top={:#x}, cpu={}",
        name,
        idx,
        stack_top,
        assigned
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

/// Retrieve thread index by TID.
///
/// Placeholder/reserved slots (tid == Tcb::PLACEHOLDER_TID) are never
/// returned; they are not addressable as real threads.  Idle-reserved
/// indices (0..3) are never returned either: their TCBs carry real TIDs
/// for log readability, but the TID namespace is a verb-target oracle
/// (`SYS_TCB_BIND_THREAD`, `SYS_TCB_MIGRATE`, `SYS_POLICY_INJECT`) and
/// idles must stay outside it — the downstream CSpace-root gate happens
/// to refuse them today because idles have no CSpace, which is
/// incidental, not a contract.
pub fn thread_idx_by_tid(tid: u64) -> Option<usize> {
    if tid == Tcb::PLACEHOLDER_TID {
        return None;
    }
    for idx in 0..MAX_THREADS {
        // Lane-14 (sec-capiso): idle-reserved slots are not
        // TID-addressable.
        if placement::is_idle_thread_index(idx) {
            continue;
        }
        if let Some(entry) = &*THREADS[idx].lock() {
            if entry.tcb.tid == tid && entry.tcb.tid != Tcb::PLACEHOLDER_TID {
                return Some(idx);
            }
        }
    }
    None
}

/// L07 lazy-liveness probe backing `SYS_TCB_STATE`: does `tid` still
/// name a schedulable thread? Returns its `ThreadState` discriminant, or
/// `None` when the tid names nothing a caller could still reach —
/// * an absent or recycled slot (the tid is re-checked under the slot
///   lock: tids are allocated monotonically from `NEXT_TID` and never
///   reused, so a slot re-bound between the index lookup and the read
///   can never alias the probe target),
/// * a `dying` thread (`SYS_TCB_DELETE`/`SYS_PROCESS_EXIT` mark it
///   before teardown — it is never rescheduled even while the slot
///   still exists), or
/// * a permanently `Inactive` thread (the exit-park and fault-restart
///   state — an Inactive thread never resumes on its own).
///
/// `Suspended`/`Faulted`/`BlockedOnException` count as LIVE: a
/// supervisor or fault handler can still resume/restart them, so the
/// registered binding keeps resolving.
pub fn tid_state_if_live(tid: u64) -> Option<u8> {
    let idx = thread_idx_by_tid(tid)?;
    with_tcb_mut(idx, |tcb| {
        if tcb.tid == tid && !tcb.dying && tcb.state != ThreadState::Inactive {
            Some(tcb.state as u8)
        } else {
            None
        }
    })
    .flatten()
}

fn pick_next_inner(q: &mut CoreQueue) -> usize {
    for pri in (0..NUM_PRIORITIES).rev() {
        let mut curr = q.ready[pri].head;
        while let Some(idx) = curr {
            let (next, runnable, save_pending) = {
                let thread = THREADS[idx].lock();
                if let Some(ref entry) = *thread {
                    (
                        entry.tcb.next_ready,
                        entry.tcb.state == ThreadState::Ready && !entry.tcb.is_migrating,
                        entry.tcb.switch_out_pending.is_some(),
                    )
                } else {
                    (None, false, false)
                }
            };
            // L11 (deferred-save window): a Ready thread whose register
            // save is still deferred to its outgoing core's switch_to
            // (`switch_out_pending`) is a legitimate queue entry but its
            // `switch_ctx` does NOT yet hold the saved context — picking
            // it now hands switch_to a stale rsp that can point at reused,
            // zeroed stack (the L13-7 corrupt resume frame). Skip it
            // WITHOUT unlinking: the entry stays queued and becomes
            // pickable as soon as the deferred save lands. Truly stale
            // entries below are still unlinked (the old contract).
            if save_pending {
                curr = next;
                continue;
            }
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
    if let Some(cur_idx) = q.current {
        let mut state_is_running = false;
        let mut pri = 0;
        let mut assigned = cpu as u8;
        {
            let mut threads = THREADS[cur_idx].lock();
            if let Some(ref mut entry) = *threads {
                pri = entry.tcb.priority as usize;
                assigned = entry.tcb.assigned_cpu;
                if entry.tcb.state == ThreadState::Running {
                    state_is_running = true;
                    entry.tcb.state = ThreadState::Ready;
                    entry.sched_ctx.replenish(q.local_ticks);
                    // A running TCB may request its own migration, but the
                    // request becomes effective only at this handoff.  This
                    // keeps its source execution context and source queue
                    // ownership intact until it is no longer running.
                    // Lane-10: an idle-reserved index can never migrate --
                    // drop (rather than honour) any stale pending target so
                    // `assigned` below can only name this CPU for it.
                    if crate::sched::placement::migration_candidate_is_legal(cur_idx) {
                        if let Some(target_cpu) = entry.tcb.pending_migration_target.take() {
                            assigned = target_cpu;
                        }
                    } else {
                        entry.tcb.pending_migration_target = None;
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

                let message = match begin_remote_migration(cur_idx, cpu, assigned as usize) {
                    Ok(message) => message,
                    Err(_) => {
                        push_ready_back_inner(q, pri, cur_idx);
                        drain_push_mailbox(q, cpu);
                        let next_idx = pick_next_inner(q);
                        return do_switch_inner(q, cpu, cur_idx, next_idx);
                    }
                };
                if !enqueue_remote_ready(message) {
                    // A bounded mailbox must not turn a runnable thread into a
                    // lost thread. Restore the only source placement instead.
                    rollback_remote_migration(cur_idx, cpu);
                    push_ready_back_inner(q, pri, cur_idx);
                }
            }
        }

        // Process incoming migrated threads
        drain_push_mailbox(q, cpu);

        let next_idx = pick_next_inner(q);
        return do_switch_inner(q, cpu, cur_idx, next_idx);
    }
    None
}

fn do_switch_inner(
    q: &mut CoreQueue,
    cpu: usize,
    old_idx: usize,
    mut new_idx: usize,
) -> Option<PendingSwitch> {
    loop {
        if old_idx == new_idx {
            let mut thread = THREADS[old_idx].lock();
            if let Some(ref mut entry) = *thread {
                entry.tcb.state = ThreadState::Running;
                entry.tcb.active_on_cpu = Some(cpu as u8);
                // Re-picked without leaving the core: no save is pending.
                entry.tcb.switch_out_pending = None;
                // LANE-09 r10: a re-pick is not a dispatch (no context
                // switch) — republish state only; the preempt+repick
                // cycle also transiently stamped ready_since, and this
                // clears it back to the honest "running, not queued".
                entry.tcb.sched_ready_since = 0;
                crate::syscall::publish_sched_row(old_idx, &entry.tcb);
            }
            return None;
        }

        let mut force_tlb_flush = false;
        let mut new_vspace = PhysAddr::ZERO;
        let mut new_kernel_stack = 0u64;

        // Respect lock ordering by lock indices to avoid deadlocks
        let (first, second) = if old_idx < new_idx {
            (old_idx, new_idx)
        } else {
            (new_idx, old_idx)
        };

        let mut first_lock = THREADS[first].lock();
        let mut second_lock = THREADS[second].lock();

        // Lane-10 hard guard: an idle-reserved index is legal only when it
        // is THIS core's own idle. With the migration funnel closed to
        // idx<4 this cannot trigger; if a stale mailbox or corrupted ready
        // list ever produced a foreign idle index, dispatching it would
        // consume a non-portable frame owned by another core.
        if crate::sched::placement::is_idle_thread_index(new_idx) && Some(new_idx) != q.idle_idx {
            drop(second_lock);
            drop(first_lock);
            new_idx = q.idle_idx.unwrap_or(cpu); // Switch to local idle
            continue;
        }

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
            new_idx = q.idle_idx.unwrap_or(cpu); // Switch to local idle thread
            continue;
        }

        {
            let new_entry = if new_idx == first {
                first_lock.as_mut()
            } else {
                second_lock.as_mut()
            };
            if let Some(entry) = new_entry {
                if entry.tcb.tlb_stale.swap(false, Ordering::Acquire) {
                    force_tlb_flush = true;
                }
                entry.tcb.state = ThreadState::Running;
                entry.tcb.active_on_cpu = Some(cpu as u8);
                // LANE-09 r10: the dispatch event — count it and stamp
                // the last-run tick in the global PIT domain (the
                // domain `uptime_ticks` republishes; `top` ages rows
                // against it). The pop already cleared ready_since and
                // charged wait_ticks in remove_from_ready_queues_inner.
                entry.tcb.sched_dispatches =
                    entry.tcb.sched_dispatches.saturating_add(1);
                entry.tcb.sched_last_run_tick = crate::arch::x86_64::timer::ticks();
                crate::syscall::publish_sched_row(new_idx, &entry.tcb);
                new_vspace = entry.tcb.vspace_root;
                new_kernel_stack = entry.tcb.kernel_stack_top;

                crate::arch::x86_64::tss::reset_io_ports();
                for &(start, end) in &entry.tcb.allowed_io_ranges {
                    if start <= end && end > 0 {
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
        let old_vspace = if let Some(entry) = old_entry {
            entry.tcb.vspace_root
        } else {
            PhysAddr::ZERO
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
            old_vspace,
            new_kernel_stack,
            force_tlb_flush,
        });
    }
}

/// Periodic timer tick callback.
pub fn timer_tick(_tick: u64) {
    #[cfg(feature = "lane06-irq-stack-probe")]
    crate::irq_probe::sample();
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
    let mut ipc_timeouts = [(0usize, 0u64); MAX_TIMERS];
    let mut ipc_timeout_count = 0usize;
    // lane06-hb: liveness fields snapshotted under the queue lock when the
    // beat boundary crosses; the serial write happens after the lock is
    // dropped (see below — try_lock, never spins in IRQ context).
    #[cfg(feature = "lane06-hb")]
    let mut hb_pending: Option<(usize, Option<usize>, usize, u64, u64)> = None;
    if let Some(mut q) = CORE_QUEUES[cpu].try_lock() {
        let elapsed = account_tick_domain(&mut q, true);

        #[cfg(feature = "lane06-hb")]
        {
            let beat = _tick / LANE06_HB_PERIOD_TICKS;
            if beat > LANE06_HB_BEAT[cpu].swap(beat, Ordering::Relaxed) {
                hb_pending = Some((cpu, q.current, q.ready_count, _tick, q.local_ticks));
            }
        }

        // Awaken expired timers
        //
        // C1 (PLAN-PHASE7 7.4): an expired event for an IPC-blocked
        // thread (BlockedOnSend/BlockedOnReceive) is an IPC TIMEOUT — the
        // thread is marked timed-out (the resumed handler returns the
        // typed error) and collected for the post-lock purge so a later
        // sender can never deliver into a gone waiter.
        //
        // The TCB's armed `ipc_deadline` is the authority: a delivered or
        // re-armed wait leaves a stale heap entry behind, and an unchecked
        // pop would manufacture a timeout for a wait that is still live or
        // untimed.  The check also pins the event to the core whose
        // `local_ticks` domain armed it — a migrated-then-re-armed wait's
        // deadline belongs to a different domain — and refuses to wake a
        // `dying` thread whose waits are already dead.  Stale events are
        // dropped without touching the thread — they must never enqueue it
        // (a blocked, running, or deleted thread has no business re-entering
        // this queue through a dead timer).
        while let Some(evt) = q.timer_queue.peek() {
            let (event_deadline, thread_idx) = (evt.deadline, evt.thread_idx);
            if event_deadline <= q.local_ticks {
                q.timer_queue.pop();
                let mut timed_out_generation = None;
                {
                    let mut thread = THREADS[thread_idx].lock();
                    if let Some(entry) = thread.as_mut() {
                        // Lane-08 IRQ stage-1: BlockedOnNotification joins
                        // the timeout set — SYS_WAIT arms the same r15
                        // deadline as IPC (0 = forever, and
                        // `armed_deadline != 0` inside
                        // `expired_timer_is_live_wake` keeps unarmed waits
                        // untouchable: their timer events are stale and
                        // drop without waking).
                        let ipc_blocked = matches!(
                            entry.tcb.state,
                            ThreadState::BlockedOnSend
                                | ThreadState::BlockedOnReceive
                                | ThreadState::BlockedOnNotification
                        );
                        if placement::expired_timer_is_live_wake(
                            ipc_blocked,
                            entry.tcb.dying,
                            entry.tcb.ipc_deadline,
                            event_deadline,
                            entry.tcb.assigned_cpu as usize,
                            cpu,
                        ) {
                            timed_out_generation = Some(entry.tcb.generation);
                            entry.tcb.ipc_timed_out = true;
                            entry.tcb.ipc_deadline = 0;
                        }
                    }
                };
                if let Some(generation) = timed_out_generation {
                    ipc_timeouts[ipc_timeout_count] = (thread_idx, generation);
                    ipc_timeout_count += 1;
                }
            } else {
                break;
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
    for &(thread_idx, generation) in &ipc_timeouts[..ipc_timeout_count] {
        if crate::cap::space::remove_timed_out_thread_from_ipc_queues(thread_idx, generation) {
            // L03-IPC (dequeue→wake sweep): pin this authority wake to the
            // wait that actually timed out — `ipc_timed_out` is still set
            // only for that instance. Between the expiry scan above and
            // this deferred purge the waiter may have consumed the flag on
            // a racing delivery wake and re-blocked into a FRESH
            // same-generation wait (the wait-instance residue
            // `wake_target_is_live` cannot express); an unpinned
            // `|_| true` confirm then wakes that new wait with no delivery
            // — the receiver reads its own unwritten frame (input regs
            // echoed back), its live receiver link is orphaned for the
            // next stale-pop, and the mid-`block_current` Ready+enqueue
            // can push a ready entry whose switch frame was never saved
            // (L13-7 corrupt resume frame). With the pin, a recycled wait
            // is refused and completes on its own edge (delivery, armed
            // deadline); the genuinely timed-out waiter still has the
            // flag set and is woken exactly as before.
            unblock_thread_at(thread_idx, Some(generation), |e| e.tcb.ipc_timed_out);
        }
    }

    // Run outside a core-queue lock: timeout recovery may need to acquire the
    // source queue of any CPU, and must never nest unrelated run-queue locks.
    rollback_expired_migrations(migration_epoch);

    // LANE-06 wedge forensics (opt-in via --features lane06-hb): emit the
    // per-core heartbeat AFTER the queue lock is dropped. The line is one
    // serialized write through SERIAL.try_lock — if the port is contended
    // (e.g. an interrupted SYS_PRINT holds it on this core, or another
    // core is mid-line) the beat is SKIPPED rather than spinning in IRQ
    // context, so this can never wedge the lock it observes. Reading the
    // evidence: [HB] lines continuing on all four cores after a shell
    // mid-print stall = scheduler+timer+serial path alive -> the wedge is
    // in the shell/console threads or their notification pairing; beats
    // stopping on one core = that core's tick/sched is dead; beats
    // stopping everywhere = the serial TX path itself is gone. cur=<idx>
    // cross-references '[SCHED] Created managed user thread "<name>"
    // idx=N' boot prints (cur=- means the idle slot/None).
    #[cfg(feature = "lane06-hb")]
    if let Some((hb_cpu, hb_cur, hb_rq, hb_tk, hb_lt)) = hb_pending {
        if let Some(mut serial) = crate::serial::SERIAL.try_lock() {
            use core::fmt::Write;
            match hb_cur {
                Some(idx) => {
                    let _ = write!(serial, "[HB] c{} tk={} lt={} cur={} rq={}\n",
                        hb_cpu, hb_tk, hb_lt, idx, hb_rq);
                }
                None => {
                    let _ = write!(serial, "[HB] c{} tk={} lt={} cur=- rq={}\n",
                        hb_cpu, hb_tk, hb_lt, hb_rq);
                }
            }
        }
    }

    if let Some(pending) = pending {
        execute_switch(pending);
    }
}

/// R3 (L07 SMP flake): advance this core's `local_ticks` by the time the
/// armed one-shot has ACTUALLY consumed since the last accounting point,
/// read back from the hardware, and leave `last_programmed_delay` holding
/// what is still in flight.
///
/// The old rule — every vector-32 entry adds the whole
/// `last_programmed_delay` — assumes each interrupt belongs to the most
/// recent programming. It does not when the one-shot expires inside an
/// IF=0 window (syscall path, scheduler locks) and `schedule_next_timer`
/// re-arms before the IRQ is taken: the latched IRQ then lands right
/// after the re-arm and is credited with the NEW full delay. A SYS_CALL
/// client that blocks with a 1 s deadline on a core that goes idle is the
/// worst case — the re-arm delay IS the deadline, so the stale IRQ
/// expires it at once (temporary r3-probe, commit 0b066c255: 0.5 s / 1 s
/// CALL deadlines firing after 0.4–9 ms real; the caller core's tick
/// domain 13–28x ahead of the TSC; each warp = exactly the armed
/// deadline). Hardware read-back makes
/// a stale IRQ credit only the few µs that really passed.
///
/// Must only run on the core that owns `q` (the count register is per
/// core) — every caller (`timer_tick`, `schedule_next_timer`,
/// `arm_ipc_timeout`) does; `unblock_thread_at` no longer re-arms a remote
/// queue.
/// `at_tick`: without read-back support, keep the legacy whole-delay
/// credit on a tick and credit nothing on a re-arm.
fn account_tick_domain(q: &mut CoreQueue, at_tick: bool) -> u64 {
    use crate::arch::Timer;
    let (used, in_flight) = placement::tick_domain_advance(
        q.last_programmed_delay,
        crate::arch::TimerImpl::oneshot_remaining_micros(),
        at_tick,
    );
    q.local_ticks += used;
    q.last_programmed_delay = in_flight;
    used
}

pub fn schedule_next_timer(q: &mut CoreQueue) {
    use crate::arch::Timer;
    // R3: close the books on the outgoing programming before re-arming —
    // the partial interval it already ran is real elapsed time, and the
    // fresh delay recorded below must be the only thing a later IRQ can
    // credit.
    account_tick_domain(q, false);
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

    // SEC-15 (C1 tick domain): `set_oneshot` clamps its hardware count at
    // 32 bits, so a delay past `oneshot_max_micros` would fire EARLY while
    // `last_programmed_delay` still advanced `local_ticks` by the full
    // request on the next IRQ — warping this core's tick domain past real
    // elapsed time and prematurely expiring every other armed timer (a
    // user-supplied IPC timeout can reach that range). Clamp so the
    // recorded delay equals the programmed one; a still-pending event is
    // re-armed with its true remainder on the following tick.
    delay = delay.min(crate::arch::TimerImpl::oneshot_max_micros());

    q.last_programmed_delay = delay;
    crate::arch::TimerImpl::set_oneshot(delay);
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

/// Block current thread.
pub fn block_current(state: ThreadState) {
    block_current_with(|_, _| state);
}

/// IPC-LR: park a `SYS_CALL` caller that queued on the send queue.
/// The park state is chosen under the same `THREADS` hold as the write:
/// a server on another core may have popped the still-running caller and
/// upgraded its send wait into a reply wait (`reply_wait::begin`) —
/// overwriting that with `BlockedOnSend` would break the pairing and the
/// server's reply would fail `belongs_to` (see
/// `reply_wait::call_park_state`). A wait already ended (`Ready`) stays a
/// no-op exactly as in `block_current`.
pub fn block_current_call_wait() {
    block_current_with(|current, peer| crate::ipc::reply_wait::call_park_state(current, peer));
}

fn block_current_with<F>(choose: F)
where
    F: FnOnce(ThreadState, Option<usize>) -> ThreadState,
{
    let irq_was_enabled = disable_interrupts();
    let cpu = crate::mm::tlb::current_cpu_index();
    let pending = {
        let mut q = CORE_QUEUES[cpu].lock();
        if let Some(cur_idx) = q.current {
            let mut state_is_blocked = false;
            {
                let mut current_thread = THREADS[cur_idx].lock();
                if let Some(ref mut entry) = *current_thread {
                    let s = entry.tcb.state;
                    let state = choose(s, entry.tcb.reply_server);
                    if s == ThreadState::Running
                        || s == ThreadState::BlockedOnSend
                        || s == ThreadState::BlockedOnReceive
                        || s == ThreadState::BlockedOnNotification
                        || s == ThreadState::BlockedOnException
                        || s == ThreadState::Faulted
                        || s == state
                    {
                        entry.tcb.state = state;
                        state_is_blocked = true;
                        // LANE-09 r10: every self-park funnels here —
                        // republish so the row's `state` column shows
                        // the real blocked state (the endpoint-side
                        // park writes run ahead of this call).
                        crate::syscall::publish_sched_row(cur_idx, &entry.tcb);
                    }
                }
            }
            if state_is_blocked {
                let next_idx = pick_next_inner(&mut q);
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
}

/// LANE-09: drop every stale `TimerEvent` from `q.timer_queue`.
///
/// The timer heap is the scheduler's bounded deadline book — a
/// `heapless::BinaryHeap` of `MAX_TIMERS` (= `MAX_THREADS`) slots, the
/// kernel's closest analogue of a heap allocation. Entries go STALE by
/// design: a normal IPC wake clears the TCB's armed `ipc_deadline` but
/// deliberately leaves the heap entry for the expiry scan to pop and
/// discard. Under arm→wake cycles the queue can therefore fill to
/// capacity while few *live* waits exist — and a full queue used to
/// degrade `arm_ipc_timeout` into silently arming nothing (the caller's
/// bounded wait became an unbounded block — the OOM-analogue wedge).
///
/// The purge keeps exactly the events that can still fire a live wait —
/// the same `ipc_deadline` authority the expiry scan consults, expressed
/// as [`placement::timer_event_is_live_for_purge`] — and drops the rest.
/// Called under the `CORE_QUEUES[cpu]` lock from `arm_ipc_timeout`'s
/// retry path; `THREADS[i]` locks nest inside it exactly as the expiry
/// scan already does. Returns the number of events kept.
fn purge_stale_timer_events(q: &mut CoreQueue, cpu: usize) -> usize {
    // Drain-then-reinsert: BinaryHeap has no retain. `kept` is bounded
    // by MAX_TIMERS (4 KiB of TimerEvents — same footprint the tick
    // handler's `ipc_timeouts` array already commits on this stack).
    let mut kept: heapless::Vec<TimerEvent, MAX_TIMERS> = heapless::Vec::new();
    while let Some(evt) = q.timer_queue.pop() {
        let live = THREADS[evt.thread_idx]
            .lock()
            .as_ref()
            .map(|entry| {
                placement::timer_event_is_live_for_purge(
                    entry.tcb.ipc_deadline,
                    evt.deadline,
                    entry.tcb.dying,
                    entry.tcb.assigned_cpu as usize,
                    cpu,
                )
            })
            .unwrap_or(false);
        if live {
            // `kept` can never exceed the queue's own capacity — every
            // element came out of it — so the push cannot fail.
            let _ = kept.push(evt);
        }
    }
    let kept_count = kept.len();
    for evt in kept.iter().copied() {
        let _ = q.timer_queue.push(evt);
    }
    kept_count
}

/// C1 (PLAN-PHASE7 7.4): arm the current thread's IPC-block timeout.
/// Called by a blocking IPC handler BEFORE block_current when the caller
/// supplied a non-zero R15 timeout (microseconds). Records the absolute
/// deadline in the owning core's local-tick domain and enqueues the
/// timer-queue wake. The timer infrastructure existed but had NO user —
/// this is its first.
///
/// LANE-09 (heap-side exhaustion hardening): a full `timer_queue` no
/// longer silently degrades the bounded wait into an unbounded block.
/// On push failure the queue is first purged of stale events
/// (delivered/re-armed waits leave heap entries behind — see
/// [`purge_stale_timer_events`]); if the retry still refuses, the wait
/// is marked `ipc_timed_out` so the already-committed queue link is
/// stale per `is_live_waiter`, and `false` is returned — the dispatch
/// arm then unlinks the waiter and returns `SYS_ERR_TIMER_EXHAUSTED`
/// instead of blocking. In the current model the post-purge refusal is
/// unreachable (MAX_TIMERS >= MAX_THREADS with one deadline per thread
/// means a full queue always holds a purgeable stale entry) — it stays
/// as the honest typed refusal for any future bound relaxation.
///
/// Returns `true` when the deadline is armed (or `false` on refusal —
/// and when no current thread exists, which no syscall-dispatch caller
/// ever hits).
pub fn arm_ipc_timeout(timeout_us: u64) -> bool {
    let cpu = crate::mm::tlb::current_cpu_index();
    let Some(idx) = current_thread_idx() else {
        return false;
    };
    let mut q = CORE_QUEUES[cpu].lock();
    // R3: bring this core's tick domain up to now before stamping the
    // deadline — `local_ticks` otherwise still reads the last accounting
    // point (up to one programmed interval stale) and a short bound would
    // expire that much early. Own core only (`cpu` is the current one).
    account_tick_domain(&mut q, false);
    let deadline = q.local_ticks.saturating_add(timeout_us);
    let event = TimerEvent {
        deadline,
        thread_idx: idx,
    };
    if q.timer_queue.push(event).is_err() {
        let kept = purge_stale_timer_events(&mut q, cpu);
        crate::serial_println!(
            "[MM] timer queue full on cpu={} — purged stale events (kept={})",
            cpu,
            kept
        );
        if q.timer_queue.push(event).is_err() {
            // Defensive witness: unreachable while
            // MAX_TIMERS >= MAX_THREADS and one deadline per thread —
            // a full queue then always holds a purgeable stale entry.
            crate::serial_println!(
                "[MM] timer queue exhausted on cpu={} cap={} — bounded wait refused",
                cpu,
                MAX_TIMERS
            );
            drop(q);
            if let Some(entry) = THREADS[idx].lock().as_mut() {
                // IPC-RR: a delivery already committed into this wait (a
                // mid-park receiver's message store, a claimed plain-SEND
                // wait, a mid-park CALL's reply) won — it needs no bound.
                // Marking it timed out would refuse a delivered wait and
                // let `take_ipc_timeout` drain what the peer was told it
                // delivered. Consume the mark and report the arm as done.
                if !crate::ipc::reply_wait::arm_refusal_may_time_out(
                    entry.tcb.ipc_wait_committed,
                ) {
                    entry.tcb.ipc_wait_committed = false;
                    entry.tcb.ipc_deadline = 0;
                    entry.tcb.ipc_timed_out = false;
                    return true;
                }
                entry.tcb.ipc_deadline = 0;
                entry.tcb.ipc_timed_out = true;
            }
            return false;
        }
    }
    if let Some(entry) = THREADS[idx].lock().as_mut() {
        // IPC-LR: a reply committed into this wait before the caller got
        // here (a server paired the queued CALL while it was still
        // mid-park) already won the reply-vs-timeout race — stamping a
        // deadline now could still time out a delivered call. Consume the
        // mark and leave the wait unarmed; the heap event just pushed is
        // stale (deadline mismatch) and drops at expiry.
        // IPC-RR: same for a message stored into a still-running
        // receiver (`set_pending_ipc` / REPLY_RECV frame write) and for a
        // plain-SEND wait a receiver claimed before its owner got here.
        if crate::ipc::reply_wait::arm_may_stamp_deadline(entry.tcb.ipc_wait_committed) {
            entry.tcb.ipc_deadline = deadline;
        } else {
            entry.tcb.ipc_wait_committed = false;
        }
        entry.tcb.ipc_timed_out = false;
    }
    true
}

/// C1: consume the timed-out flag from the resumed handler. True means the
/// wake was the deadline, not a message: the caller must return
/// SYS_ERR_IPC_TIMEOUT. Also clears the deadline (a normal wake leaves a
/// stale entry in the timer queue; the expired-loop ignores threads that
/// are no longer IPC-blocked).
///
/// L03-IPC (dequeue→wake sweep): a timed-out wait is DEAD — drop every
/// wait-instance token a racing delivery may still have committed between
/// the queue purge and this resume (`pending_ipc`, `pending_send_error`,
/// `reply_server`, `notification_bits`).  They belong to the wait that
/// timed out; left in place they resurrect into the thread's NEXT wait —
/// a stale delivery — and `reply_server` in particular is the
/// caller-side reply-wait pin the generation-gated unblocks consult.
/// `reply_thread` (the server-side owed pin) is deliberately NOT
/// drained here: a thread whose nested call timed out still owes ITS
/// own caller a reply.
pub fn take_ipc_timeout() -> bool {
    let Some(idx) = current_thread_idx() else {
        return false;
    };
    let mut timed_out = false;
    if let Some(entry) = THREADS[idx].lock().as_mut() {
        timed_out = entry.tcb.ipc_timed_out;
        // IPC-LR: the commit gate (`reply_wait::reply_may_commit`) refuses
        // a timed-out wait and a commit disarms the deadline under the
        // same lock the expiry scan marks under — both can never hold.
        debug_assert!(!(timed_out && entry.tcb.ipc_wait_committed));
        entry.tcb.ipc_timed_out = false;
        entry.tcb.ipc_wait_committed = false;
        entry.tcb.ipc_deadline = 0;
        if timed_out {
            // SEC-15 (lane15): the timed-out wait is DEAD — drain every
            // wait-instance field it could have committed behind the
            // flag's back. The `ipc_timed_out` early-return in every
            // blocking IPC arm abandons the wait without consuming its
            // outcomes, so a delivery that won the pop→store race against
            // the timeout purge (the store gates did not consult the flag)
            // would leave `pending_ipc` armed on a running thread — the
            // next recv wait it parks reads STALE at every pop
            // (`pending_ipc.is_some()` fails the delivery gate) while the
            // link is otherwise live: the observed storage-d2 registry
            // wedge. Same class for `pending_send_error` (a peer's
            // error-wake landing in the same window), `reply_server`
            // (the caller-side reply pairing must die with the wait — the peer side
            // drops its own pairing when this waiter fails `belongs_to`),
            // and `notification_bits` (staged signal that lost the race).
            // A thread that resumes on a NON-timeout edge keeps its fields
            // for the normal consume paths.
            entry.tcb.pending_ipc = None;
            entry.tcb.pending_send_error = None;
            entry.tcb.reply_server = None;
            entry.tcb.notification_bits = 0;
        }
    }
    timed_out
}

/// Wake `thread_idx` out of an IPC/notification wait.
///
/// L03-IPC (dequeue→wake sweep): every caller that reached `thread_idx`
/// through a wait-queue pop (`PoppedPeer` receipt) MUST pass that
/// receipt's generation as `Some(gen)` — `placement::wake_target_is_live`
/// refuses a recycled slot (a new occupant re-blocked in a fresh wait is
/// never spuriously woken) and a `dying` mark (delete/suspend teardown
/// owns the thread).  `None` is the authority-wake form for the timer
/// purge and supervisor paths that hold no receipt.
///
/// `confirm` is the wait-instance pin: it runs under the same
/// THREADS+CORE_QUEUES hold as the generation/dying/state gate, so a
/// caller-chosen token — `pending_ipc.is_some()` for a committed
/// delivery, `reply_thread == Some(peer)` for a reply edge, intrusive
/// links still clear for a popped sender, a payload write for a
/// notification waiter — stays atomic with the wake.  A same-generation
/// thread that consumed the delivery, timed out, and re-blocked in a NEW
/// wait fails the pin and is left parked.  `|_| true` when no token
/// applies.  A `false` return abandons the wake; the caller's committed
/// state is untouched (the pop already consumed the queue link — the
/// wait is dropped, matching the stale-pop contract).
/// L07: generation-gated unblock for the dead-endpoint drain — a slot
/// that turned over between queue-pop and wake refuses the wake.
pub(crate) fn unblock_thread_at_gen(thread_idx: usize, generation: Option<u64>) {
    unblock_thread_at(thread_idx, generation, |_| true);
}

pub(crate) fn unblock_thread_at<F>(thread_idx: usize, generation: Option<u64>, confirm: F)
where
    F: FnOnce(&mut ThreadEntry) -> bool,
{
    // Lane-14 (sec-capiso): an idle-reserved index is never a legitimate
    // wake target — idles are never IPC-blocked, so reaching here would
    // mean a corrupted queue entry; drop rather than touch the slot.
    #[cfg(feature = "lane06-irq-stack-probe")]
    crate::irq_probe::sample();
    if placement::is_idle_thread_index(thread_idx) {
        return;
    }

    /// Unblock a thread (authority-wake form; no generation receipt, no pin).
    /// SEC-15 (lane15) compatibility wrapper over the confirm-pin primitive.
    pub fn unblock_thread(thread_idx: usize) {
        unblock_thread_at(thread_idx, None, |_| true);
    }

    /// SEC-15 (lane15): generation-gated unblock — the caller holds a
    /// `PoppedPeer`/reply-target receipt captured under an earlier lock take;
    /// between the pop and the wake the slot can be reaped and reused, and an
    /// unconditional `unblock_thread` would steal the NEW occupant's wait.
    /// The generation check happens inside `unblock_thread_at` under the TCB
    /// lock, so the wake is atomic with the identity check.
    pub fn unblock_thread_at_generation(thread_idx: usize, generation: u64) {
        unblock_thread_at(thread_idx, Some(generation), |_| true);
    }

    // C2-D3/D7 (feature `pi-inheritance`): the wait this thread was blocked
    // on has ended — release its recorded donation edge. Runs before any
    // scheduler lock is taken; a thread with no edge is a cheap no-op.
    #[cfg(feature = "pi-inheritance")]
    pi_release_donation(thread_idx);
    let mut confirm = Some(confirm);
    loop {
        let cpu = {
            let thread = THREADS[thread_idx].lock();
            thread
                .as_ref()
                .map(|entry| entry.tcb.assigned_cpu as usize)
                .unwrap_or(0)
        };

        let mut q = CORE_QUEUES[cpu].lock();
        let mut thread = THREADS[thread_idx].lock();
        if let Some(ref mut entry) = *thread {
            if entry.tcb.assigned_cpu as usize != cpu {
                drop(thread);
                drop(q);
                continue;
            }
            let wakeable = matches!(
                entry.tcb.state,
                ThreadState::BlockedOnSend
                    | ThreadState::BlockedOnReceive
                    | ThreadState::BlockedOnNotification
            );
            if !placement::wake_target_is_live(
                wakeable,
                entry.tcb.dying,
                entry.tcb.generation,
                generation,
            ) || !confirm.take().map(|c| c(entry)).unwrap_or(false)
            {
                return;
            }
            entry.tcb.ipc_deadline = 0;
            entry.tcb.state = ThreadState::Ready;
            entry.sched_ctx.replenish(q.local_ticks);
            let pri = entry.tcb.priority as usize;
            drop(thread);
            push_ready_back_inner(&mut q, pri, thread_idx);
            // R3 (L07 SMP flake): `schedule_next_timer` programs the LAPIC
            // of the core it RUNS on and stamps the queue's
            // `last_programmed_delay`. For a remote target it armed THIS
            // (the waker's) core with the remote queue's delay — typically
            // 1 us — behind this core's own bookkeeping, and stamped the
            // remote queue with a delay its hardware never got. The early
            // unrecorded tick credited the waker's core a whole programmed
            // interval: a SYS_CALL client wakes the server, then blocks with
            // its deadline as the next re-arm, so the warp was often the
            // entire deadline (one of the two forward-warp sources behind
            // 1 s CALL deadlines expiring after ~1-9 ms real; the other is
            // fixed in `account_tick_domain`). Re-arm only our own core; a
            // remote idle core is kicked by the preemption IPI below and
            // re-arms its own timer in `execute_switch`.
            let my_cpu = crate::mm::tlb::current_cpu_index();
            if q.current == q.idle_idx && cpu == my_cpu {
                schedule_next_timer(&mut q);
            }

            if cpu != my_cpu {
                unsafe {
                    crate::arch::x86_64::smp::send_preemption_ipi(
                        crate::arch::x86_64::smp_bootstrap_model::LogicalCpuId::try_new(cpu as u8)
                            .expect("scheduler target must be a logical CPU"),
                    );
                }
            }
        }
        break;
    }
}

/// L07 dead-endpoint delivery: fail every waiter bound to a just-deleted
/// thread — the dead-service wedge fix. Callers get a bounded typed
/// failure (`SYS_ERR_IPC_PEER_DEAD`) instead of waiting on a reply (or a
/// dequeue) that can never arrive.
///
/// (c) Reply-waiters: a `SYS_CALL` client parked in `BlockedOnReceive`
/// with `reply_server == Some(dying_idx)` waits on a reply that can never
/// be sent — the typed error is stamped into its saved frame's `rax`
/// (where the CALL resume reads the result) and the thread is unblocked.
/// A `reply_server` naming the dead thread on a non-CALL waiter is a
/// stale one-sided link (reply and timeout paths never re-clear the
/// caller's record) — it is cleared so a dead name cannot wedge a later
/// reply check. The server-side edge is symmetric: any `reply_thread`
/// owed pin naming the dead thread is a reply that can never be
/// delivered — it is dropped so the server's next REPLY_RECV takes
/// None instead of failing "not waiting" against a dead client.
///
/// (a)/(b) Senders queued on the dead thread's endpoints are drained by
/// `cap::space::fail_dead_server_endpoints`, which also latches each
/// orphaned endpoint server-dead.
///
/// Called from `delete_thread` after the slot is freed, with no
/// scheduler locks held; every THREADS visit here is a fresh lock, and
/// `unblock_thread` honours the established CORE_QUEUES -> THREADS
/// pairing.
fn fail_dead_ipc_peers(dying_idx: usize) {
    for idx in 0..MAX_THREADS {
        if idx == dying_idx {
            continue;
        }
        let wake = {
            let mut guard = THREADS[idx].lock();
            match guard.as_mut() {
                Some(entry) if entry.tcb.reply_server == Some(dying_idx) => {
                    entry.tcb.reply_server = None;
                    // Lane-07 (reply-pin split): `reply_thread` is now a
                    // SEPARATE server-side obligation — a peer whose own
                    // owed pin names the dead thread holds a dead
                    // pairing; clear it so its next REPLY_RECV takes
                    // None instead of failing a "not waiting" probe.
                    if entry.tcb.reply_thread == Some(dying_idx) {
                        entry.tcb.reply_thread = None;
                    }
                    let reply_waiter = !entry.tcb.dying
                        && entry.tcb.state == ThreadState::BlockedOnReceive
                        && entry.tcb.syscall_frame != 0
                        && unsafe {
                            (*(entry.tcb.syscall_frame
                                as *const crate::syscall::abi::SyscallFrame))
                                .rax
                                == crate::syscall::abi::SYS_CALL
                        };
                    if reply_waiter {
                        unsafe {
                            (*(entry.tcb.syscall_frame
                                as *mut crate::syscall::abi::SyscallFrame))
                                .rax = crate::syscall::abi::SYS_ERR_IPC_PEER_DEAD;
                        }
                        Some(entry.tcb.generation)
                    } else {
                        None
                    }
                }
                Some(entry) => {
                    // Not a reply-waiter on the dead thread, but it may
                    // still OWE the dead thread a reply — a pairing whose
                    // client half is gone is dead; drop the stale pin.
                    if entry.tcb.reply_thread == Some(dying_idx) {
                        entry.tcb.reply_thread = None;
                    }
                    None
                }
                _ => None,
            }
        };
        if let Some(generation) = wake {
            // Generation-gated wake: a slot that turned over between the
            // stamp and here refuses the wake.
            unblock_thread_at_gen(idx, Some(generation));
        }
    }

    crate::cap::space::fail_dead_server_endpoints(
        dying_idx,
        crate::syscall::abi::SYS_ERR_IPC_PEER_DEAD,
    );
}

/// Get the index of the current running thread on the local CPU.
pub fn current_thread_idx() -> Option<usize> {
    let cpu = crate::mm::tlb::current_cpu_index();
    if !placement::valid_cpu(cpu) {
        return None;
    }
    CORE_QUEUES[cpu].lock().current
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
    // SEC-15: bound the index like the sibling verbs — the loop below
    // indexes `THREADS[thread_idx]` directly.
    if thread_idx >= MAX_THREADS {
        return Err("invalid thread index");
    }
    // Lane-14 (sec-capiso): idle-reserved indices are never legal verb
    // targets.  A preempted idle sits in its core's ready list at
    // priority 0 with state `Ready`, so this verb's (absence of) state
    // preconditions does not exclude it: a reprioritised idle would be
    // pushed back at the NEW priority and picked ahead of real work —
    // starvation of the owning core.  Same fail-closed idiom as
    // `set_affinity`/`migrate_thread_core`.
    if placement::is_idle_thread_index(thread_idx) {
        return Err("cannot set priority on an idle-reserved thread");
    }
    loop {
        let cpu = {
            let thread = THREADS[thread_idx].lock();
            thread
                .as_ref()
                .map(|entry| entry.tcb.assigned_cpu as usize)
                .ok_or("thread not found")?
        };

        let mut q = CORE_QUEUES[cpu].lock();
        let mut thread = THREADS[thread_idx].lock();
        let entry = thread.as_mut().ok_or("thread not found")?;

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
        // LANE-09 r10: mirror the priority verdict immediately — the
        // re-placement below also publishes, but a non-Ready target
        // (blocked/running) never requeues, and `top` must still show
        // the knob landed.
        crate::syscall::publish_sched_row(thread_idx, &entry.tcb);
        // C2-D4: a base-priority change recomputes the effective priority
        // (the donation record is untouched) and refreshes this thread's own
        // onward donation edge, if any.
        #[cfg(feature = "pi-inheritance")]
        let pi_onward = {
            entry.tcb.effective_priority =
                crate::sched::pi::recompute_effective(new_priority, entry.tcb.donated_by);
            entry.tcb.pi_donated_to
        };
        if was_ready {
            drop(thread);
            remove_from_ready_queues_inner(&mut q, thread_idx);
            push_ready_back_inner(&mut q, new_priority as usize, thread_idx);
        }
        #[cfg(feature = "pi-inheritance")]
        if let Some(peer) = pi_onward {
            pi_offer_chain(thread_idx, peer, 0);
        }
        return Ok(());
    }
}

/// Suspend thread execution.
pub fn suspend_thread(thread_idx: usize) -> Result<(), &'static str> {
    // SEC-15: bound the index like the sibling verbs (`set_affinity`,
    // `migrate_thread_core`) — the loop below indexes
    // `THREADS[thread_idx]` directly.
    if thread_idx >= MAX_THREADS {
        return Err("invalid thread index");
    }
    // Lane-14 (sec-capiso): idle-reserved indices are never legal verb
    // targets.  The `Ready` arm below is not a proof against idles — a
    // preempted idle IS `Ready` in its core's ready list — so suspend
    // must fail closed on the index itself.
    if placement::is_idle_thread_index(thread_idx) {
        return Err("cannot suspend an idle-reserved thread");
    }
    let irq_was_enabled = disable_interrupts();
    let mut pending = None;
    let result = loop {
        let cpu = {
            let thread = THREADS[thread_idx].lock();
            match thread.as_ref().map(|entry| entry.tcb.assigned_cpu as usize) {
                Some(c) => c,
                None => break Err("thread not found"),
            }
        };

        let mut q = CORE_QUEUES[cpu].lock();
        let mut thread = THREADS[thread_idx].lock();
        let Some(entry) = thread.as_mut() else {
            break Err("thread not found");
        };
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
                // LANE-09 r10: the Suspended write must reach the row
                // BEFORE the unlink republish — remove re-locks and
                // publishes, so ordering the state write first keeps
                // the row's `state` column honest.
                crate::syscall::publish_sched_row(thread_idx, &entry.tcb);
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
                // LANE-09 r10: blocked→suspended never touches a ready
                // queue — publish is the only mirror.
                crate::syscall::publish_sched_row(thread_idx, &entry.tcb);
                break Ok(());
            }
            ThreadState::Running => {
                if q.current != Some(thread_idx) {
                    break Err("running thread is not current on its core");
                }
                // SEC-15 (syscall/IPC lane): the switch-out below is a
                // LOCAL context switch — `execute_switch` saves the live
                // callee-saved registers of THIS cpu into the target's
                // `switch_ctx` and resumes the picked thread on THIS
                // cpu. A `Running` target on the executing core is the
                // caller itself (self-suspend); a `Running` target on a
                // DIFFERENT core would make this cpu switch into a
                // thread pinned elsewhere while the real target keeps
                // physically executing marked `Suspended` — cross-core
                // context corruption on both cores. There is no
                // remote-suspend IPI path, so refuse fail-closed: the
                // authority holder may retry once the target blocks,
                // yields, or suspends itself.
                if cpu != crate::mm::tlb::current_cpu_index() {
                    break Err("cannot suspend a thread running on another core");
                }
                entry.tcb.state = ThreadState::Suspended;
                // LANE-09 r10: running→suspended — publish before the
                // switch pick so the row's last mirrored state is the
                // honest park, not Running.
                crate::syscall::publish_sched_row(thread_idx, &entry.tcb);
                drop(thread);
                let next_idx = pick_next_inner(&mut q);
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
    // SEC-15: bound the index like the sibling verbs — the loop below
    // indexes `THREADS[thread_idx]` directly.
    if thread_idx >= MAX_THREADS {
        return Err("invalid thread index");
    }
    // Lane-14 (sec-capiso): idle-reserved indices are never legal verb
    // targets — a `Suspended` idle is only reachable through a suspend
    // that this class now refuses, and resume pushes the index back
    // into the ready list at its (possibly reprioritised) slot.
    if placement::is_idle_thread_index(thread_idx) {
        return Err("cannot resume an idle-reserved thread");
    }
    loop {
        let cpu = {
            let thread = THREADS[thread_idx].lock();
            thread
                .as_ref()
                .map(|entry| entry.tcb.assigned_cpu as usize)
                .ok_or("thread not found")?
        };

        let mut q = CORE_QUEUES[cpu].lock();
        let mut thread = THREADS[thread_idx].lock();
        let entry = thread.as_mut().ok_or("thread not found")?;

        if entry.tcb.assigned_cpu as usize != cpu {
            drop(thread);
            drop(q);
            continue;
        }

        if entry.tcb.state != ThreadState::Suspended {
            return Err("thread is not suspended");
        }
        entry.tcb.state = ThreadState::Ready;
        let pri = entry.tcb.priority as usize;
        drop(thread);
        push_ready_back_inner(&mut q, pri, thread_idx);
        return Ok(());
    }
}

/// Set the CPU affinity mask for a thread.
pub fn set_affinity(thread_idx: usize, affinity_mask: u64) -> Result<(), &'static str> {
    if thread_idx >= MAX_THREADS {
        return Err("invalid thread index");
    }
    // Lane-10: idle-reserved slots are pinned to their CPU -- the
    // Ready+inactive migration branch below must never run for them.
    if !placement::migration_candidate_is_legal(thread_idx) {
        return Err("cannot set affinity on an idle-reserved thread");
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
            {
                let thread = THREADS[thread_idx].lock();
                let entry = thread.as_ref().ok_or("thread not found")?;
                if entry.tcb.assigned_cpu as usize != current_cpu
                    || entry.tcb.state != ThreadState::Ready
                {
                    return Err("thread state changed during affinity migration");
                }
                // hark/fpu-ipi: the thread may have run on `current_cpu`
                // and re-acquired the FPU after the flush above; final
                // check under the source queue lock.
                if !move_allowed(q_current.fpu_record(), thread_idx, entry.tcb.generation) {
                    return Err("thread re-acquired the FPU during affinity migration");
                }
            }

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
                    push_ready_back_inner(
                        &mut q_current,
                        priority_for_thread(thread_idx),
                        thread_idx,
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
                push_ready_back_inner(&mut q_current, priority_for_thread(thread_idx), thread_idx);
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
            // hark/fpu-ipi: a Suspended / Faulted (or re-configured
            // Inactive) thread that ran on `current_cpu` still owns that
            // core's live FPU registers — nothing is saved on a context
            // switch. Rewriting `assigned_cpu` without a flush made it resume
            // on `valid_cpu` from a stale TCB buffer, and `current_cpu` later
            // XSAVEd its old registers over the newer state. Flush first,
            // then re-check everything under the source queue lock (order
            // CORE_QUEUES -> THREADS): the thread may have been resumed and
            // run in between.
            if !ensure_fpu_saved(thread_idx, current_cpu) {
                return Err("thread FPU state is busy during affinity change");
            }
            let q_current = CORE_QUEUES[current_cpu].lock();
            let mut thread = THREADS[thread_idx].lock();
            if let Some(entry) = thread.as_mut() {
                if entry.tcb.assigned_cpu as usize != current_cpu
                    || entry.tcb.state != state
                    || entry.tcb.active_on_cpu.is_some()
                {
                    return Err("thread state changed during affinity change");
                }
                if !move_allowed(q_current.fpu_record(), thread_idx, entry.tcb.generation) {
                    return Err("thread re-acquired the FPU during affinity change");
                }
                entry.tcb.affinity_mask = affinity_mask;
                entry.tcb.assigned_cpu = valid_cpu as u8;
            }
            drop(thread);
            drop(q_current);
        }

        if (state == ThreadState::Running || is_active) && current_cpu == my_cpu {
            yield_now();
        }
    } else if let Some(ref mut entry) = *THREADS[thread_idx].lock() {
        entry.tcb.affinity_mask = affinity_mask;
    }

    Ok(())
}

/// Migrate a thread to another CPU core.
pub fn migrate_thread_core(thread_idx: usize, target_cpu: usize) -> Result<(), &'static str> {
    if thread_idx >= MAX_THREADS {
        return Err("invalid thread index");
    }
    // Lane-10: idle-reserved slots are permanently owned by their CPU; a
    // Ready+inactive idle would otherwise pass the checks below.
    if !placement::migration_candidate_is_legal(thread_idx) {
        return Err("cannot migrate an idle-reserved thread");
    }
    if ThreadPlacement::new().enqueue(target_cpu).is_err() {
        return Err("invalid target CPU");
    }

    let (source_cpu, priority) = {
        let thread = THREADS[thread_idx].lock();
        let entry = thread.as_ref().ok_or("thread not found")?;
        if entry.tcb.assigned_cpu as usize == target_cpu {
            return Ok(());
        }
        if entry.tcb.is_migrating {
            return Err("thread is already migrating");
        }
        if entry.tcb.state != ThreadState::Ready || entry.tcb.active_on_cpu.is_some() {
            return Err("only a non-running Ready thread may migrate");
        }
        (entry.tcb.assigned_cpu as usize, entry.tcb.priority as usize)
    };

    // hark/fpu-ipi: flush (locally or via the flush IPI), then re-check
    // under the source queue lock that the thread did not run on
    // `source_cpu` and re-acquire the FPU in between — while that lock is
    // held and the thread is pulled from the ready list it cannot run there
    // again, so the check is final.
    let mut fpu_attempts = 0usize;
    let mut source_queue = loop {
        if !ensure_fpu_saved(thread_idx, source_cpu) {
            return Err("thread FPU state is busy during migration");
        }
        let source_queue = CORE_QUEUES[source_cpu].lock();
        let generation = THREADS[thread_idx]
            .lock()
            .as_ref()
            .map(|e| e.tcb.generation)
            .ok_or("thread not found")?;
        if move_allowed(source_queue.fpu_record(), thread_idx, generation) {
            break source_queue;
        }
        drop(source_queue);
        fpu_attempts += 1;
        if fpu_attempts >= FPU_MOVE_ATTEMPTS {
            return Err("thread re-acquired the FPU during migration");
        }
    };
    let message = begin_remote_migration(thread_idx, source_cpu, target_cpu)?;
    remove_from_ready_queues_inner(&mut source_queue, thread_idx);
    #[cfg(feature = "r01c2-smp-migration")]
    if r01c2_is_tracked(thread_idx) {
        r01c2_trace("SOURCE_REMOVE", message, source_cpu, "InTransit");
    }
    if !enqueue_remote_ready(message) {
        rollback_remote_migration(thread_idx, source_cpu);
        push_ready_back_inner(&mut source_queue, priority, thread_idx);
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
) -> Result<(), &'static str> {
    if thread_idx >= MAX_THREADS || !placement::valid_cpu(target_cpu) {
        return Err("invalid self-migration target");
    }
    // Lane-10: an idle TCB may not self-request migration either.
    if !placement::migration_candidate_is_legal(thread_idx) {
        return Err("cannot migrate an idle-reserved thread");
    }
    let cpu = crate::mm::tlb::current_cpu_index();
    if current_thread_idx() != Some(thread_idx) {
        return Err("self-migration caller is not the target TCB");
    }

    let mut thread = THREADS[thread_idx].lock();
    let entry = thread.as_mut().ok_or("thread not found")?;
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
    // SEC-15: bound the index like the sibling verbs — `THREADS` is
    // indexed directly below.
    if thread_idx >= MAX_THREADS {
        return Err("invalid thread index");
    }
    // Lane-14 (sec-capiso): idle-reserved indices are never legal verb
    // targets.  The `state != Running` gate below does not exclude a
    // preempted idle (`Ready` in its core's ready list): configuring it
    // would rewrite `switch_ctx` to a USER frame and its `vspace_root`
    // to a caller-chosen PML4, and the next idle fallback dispatch
    // would consume that frame — a ring-3 entry under a kernel-owned
    // slot.  Fail closed on the index.
    if placement::is_idle_thread_index(thread_idx) {
        return Err("cannot configure an idle-reserved thread");
    }
    // hark/fpu-ipi: hold the thread's `assigned_cpu` queue (order
    // CORE_QUEUES -> THREADS) so the lazy-FPU record naming this slot can
    // be retired together with the image below.
    let (mut q, mut thread) = loop {
        let cpu = THREADS[thread_idx]
            .lock()
            .as_ref()
            .map(|e| e.tcb.assigned_cpu as usize)
            .ok_or("thread not found")?;
        if cpu >= CORE_QUEUE_COUNT {
            return Err("thread has an invalid assigned CPU");
        }
        let q = CORE_QUEUES[cpu].lock();
        let thread = THREADS[thread_idx].lock();
        match thread.as_ref() {
            None => return Err("thread not found"),
            Some(e) if e.tcb.assigned_cpu as usize != cpu => {
                drop(thread);
                drop(q);
                continue;
            }
            Some(_) => break (q, thread),
        }
    };
    let entry_slot = thread.as_mut().ok_or("thread not found")?;

    if entry_slot.tcb.state == ThreadState::Running {
        return Err("cannot configure running thread");
    }

    // L03-argv: seed the child entry ABI (RDI = argv page VA,
    // RSI = byte len) from the descriptor stored at SYS_TCB_CREATE.
    // `unpack_user_argv` was already validated there; `unwrap_or`
    // degrades a malformed descriptor to the legacy zeroed registers
    // rather than panicking in the configure path.
    let (entry_rdi, entry_rsi) =
        veridian_shared::syscall_abi::unpack_user_argv(entry_slot.tcb.user_argv)
            .unwrap_or((0, 0));
    entry_slot.switch_ctx = crate::arch::Context::new_user_thread(
        entry_slot.tcb.kernel_stack_top,
        entry,
        user_stack_top,
        entry_rdi,
        entry_rsi,
    );
    // L13-11: record where this thread's init frame landed. The rip=0
    // recurrences faulted on a stack whose top carried no init frame at
    // all — if the consumed thread's frame was written at a different
    // kernel_stack_top than the stack it later faulted on, the ring pair
    // (this record vs the [L13-9] slot dump) names the divergence.
    {
        let cpu = crate::mm::tlb::current_cpu_index();
        swtrace_record(
            6,
            cpu,
            -1,
            thread_idx as i64,
            entry_slot.switch_ctx.rsp,
            entry_slot.tcb.kernel_stack_top,
        );
    }
    entry_slot.tcb.context = super::tcb::CpuContext::new_user(entry, user_stack_top);
    entry_slot.tcb.vspace_root = vspace;
    // C6 follow-up: a re-configured TCB starts a new image (spawn service
    // `tcb_warm` reuse) — it must not resume the previous image's saved
    // x87/SSE/AVX state, nor the live registers a core may still hold for
    // this (unchanged) slot+generation. `fpu_init = false` makes the next
    // #NM load the init image even when this thread is still the core's
    // recorded owner (`fpu_policy::nm_plan`).
    entry_slot.tcb.fpu_init = false;
    // hark/fpu-ipi: and drop the core's ownership claim on this slot: the
    // registers it names belong to the previous image (same slot and
    // generation), so they are never saved into the re-configured TCB and
    // no core keeps a live claim on it. `q` is the `assigned_cpu` queue —
    // the only core a record for this thread can live on.
    let record = retire_record(q.fpu_record(), thread_idx);
    q.set_fpu_record(record);
    if let Some(root_cap) = cspace_root {
        entry_slot.tcb.set_cspace(root_cap);
    }
    entry_slot.tcb.state = ThreadState::Inactive;
    // LANE-09 r10: a re-configured thread goes back to Inactive — mirror
    // it so `top` does not keep showing the stale pre-configure state.
    crate::syscall::publish_sched_row(thread_idx, &entry_slot.tcb);
    drop(thread);
    drop(q);
    r01e_trace_tcb("TCB_CONTEXT_INIT", thread_idx);
    Ok(())
}

/// Start thread execution.
pub fn start_thread(thread_idx: usize) -> Result<(), &'static str> {
    // SEC-15: bound the index like the sibling verbs — the loop below
    // indexes `THREADS[thread_idx]` directly.
    if thread_idx >= MAX_THREADS {
        return Err("invalid thread index");
    }
    // Lane-14 (sec-capiso): idle-reserved indices are never legal verb
    // targets — today's refusal rides on `context.rip == 0`, which is
    // incidental (a Suspended+reconfigured idle would clear it).
    if placement::is_idle_thread_index(thread_idx) {
        return Err("cannot start an idle-reserved thread");
    }
    loop {
        let cpu = {
            let thread = THREADS[thread_idx].lock();
            thread
                .as_ref()
                .map(|entry| entry.tcb.assigned_cpu as usize)
                .ok_or("thread not found")?
        };

        let mut q = CORE_QUEUES[cpu].lock();
        let mut thread = THREADS[thread_idx].lock();
        let entry = thread.as_mut().ok_or("thread not found")?;

        if entry.tcb.assigned_cpu as usize != cpu {
            drop(thread);
            drop(q);
            continue;
        }

        if entry.tcb.context.rip == 0 {
            return Err("thread has not been configured");
        }

        if entry.tcb.state != ThreadState::Inactive && entry.tcb.state != ThreadState::Suspended {
            return Err("thread is already started/active");
        }

        entry.tcb.state = ThreadState::Ready;
        entry.sched_ctx.replenish(q.local_ticks);
        let pri = entry.tcb.priority as usize;
        drop(thread);
        push_ready_back_inner(&mut q, pri, thread_idx);
        drop(q);
        // Lane-10: a spread start lands on a remote
        // queue — wake that core now.
        preempt_remote_if_needed(cpu);
        r01e_trace_tcb("TCB_ENQUEUE", thread_idx);
        return Ok(());
    }
}

/// Resume thread from faulted state.
pub fn fault_reply_thread(
    thread_idx: usize,
    action: u64,
    restart_entry: Option<u64>,
    fault_patch: Option<FaultPatchRequest>,
) -> Result<(), &'static str> {
    // SEC-15: bound the index like the sibling verbs — the loop below
    // indexes `THREADS[thread_idx]` directly.
    if thread_idx >= MAX_THREADS {
        return Err("invalid thread index");
    }
    // Lane-14 (sec-capiso): idle-reserved indices are never legal verb
    // targets.  `Faulted`/`BlockedOnException` is a genuine
    // state-proof today (fault entry is ring-3-gated; idles never run
    // ring 3) — this gate is defence-in-depth so the exclusion does not
    // depend on that routing staying intact.
    if placement::is_idle_thread_index(thread_idx) {
        return Err("cannot fault-reply an idle-reserved thread");
    }
    loop {
        let cpu = {
            let thread = THREADS[thread_idx].lock();
            thread
                .as_ref()
                .map(|entry| entry.tcb.assigned_cpu as usize)
                .ok_or("thread not found")?
        };

        let mut q = CORE_QUEUES[cpu].lock();
        let mut thread = THREADS[thread_idx].lock();
        let entry = thread.as_mut().ok_or("thread not found")?;

        if entry.tcb.assigned_cpu as usize != cpu {
            drop(thread);
            drop(q);
            continue;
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
                // LANE-09 r10: mirror the park so `top` shows Inactive.
                crate::syscall::publish_sched_row(thread_idx, &entry.tcb);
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

        if let Some(priority) = ready_priority {
            drop(thread);
            push_ready_back_inner(&mut q, priority as usize, thread_idx);
        }
        return Ok(());
    }
}

/// Delete a thread.
pub fn delete_thread(thread_idx: usize) -> Result<(), &'static str> {
    // SEC-15: bound the index like the sibling verbs — the preflight
    // and the loop below index `THREADS[thread_idx]` directly.
    if thread_idx >= MAX_THREADS {
        return Err("invalid thread index");
    }
    // Lane-14 (sec-capiso): idle-reserved indices are never legal verb
    // targets.  A preempted idle (`Ready`, not `q.current`, no deferred
    // switch-out) passes every gate below: freeing its slot leaves
    // `q.idle_idx` dangling, and the next pick hands `do_switch_inner`
    // a `None` entry — a dispatch with `new_vspace`/`new_kernel_stack`
    // both ZERO.  Fail closed before the dying mark so a refused delete
    // can never poison the idle slot.
    if placement::is_idle_thread_index(thread_idx) {
        return Err("cannot delete an idle-reserved thread");
    }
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
    }

    // T2: mark the TCB as dying before any queue access. Once this bit is
    // visible, no endpoint queue can re-enqueue this thread, and the slot
    // cannot be reused until delete_thread finishes and the slot is erased.
    {
        let mut thread = THREADS[thread_idx].lock();
        let entry = thread.as_mut().ok_or("thread not found")?;
        entry.tcb.dying = true;
    }

    // Purge the thread from every IPC/notification queue while holding NO
    // scheduler lock (CAP_SPACE must never be taken under a THREADS/CORE_QUEUES
    // lock). This is called unconditionally; the inner backstop below is kept.
    crate::cap::space::remove_thread_from_ipc_queues(thread_idx);

    loop {
        let (cpu, state) = {
            let thread = THREADS[thread_idx].lock();
            let entry = thread.as_ref().ok_or("thread not found")?;
            (entry.tcb.assigned_cpu as usize, entry.tcb.state)
        };

        if state != ThreadState::Running && state != ThreadState::Ready {
            crate::cap::space::remove_thread_from_ipc_queues(thread_idx);
        }

        let mut q = CORE_QUEUES[cpu].lock();
        let mut thread = THREADS[thread_idx].lock();
        let entry = thread.as_mut().ok_or("thread not found")?;

        if entry.tcb.assigned_cpu as usize != cpu {
            drop(thread);
            drop(q);
            continue;
        }

        // AUD-055 authoritative gate: while the thread still owns this core's
        // switch slot — it is `q.current` (executing here, or its state was
        // published but the switch has not happened) or its register save is
        // deferred (`switch_out_pending`) — deletion must fail closed. A
        // refused delete must leave a live thread fully functional, so the
        // T2 dying mark is undone before returning.
        if entry.tcb.switch_out_pending.is_some() || q.current == Some(thread_idx) {
            entry.tcb.dying = false;
            drop(thread);
            drop(q);
            return Err("thread owns a core switch slot (current or mid switch-out)");
        }

        // §9.4/A3 authoritative gate: the thread has entered (or is in the
        // process of entering) a vCPU run.  Undo the T2 dying mark and refuse
        // so the runner can return and clear `active_vcpu` itself.
        if entry.tcb.active_vcpu.load(Ordering::Acquire) != 0 {
            entry.tcb.dying = false;
            drop(thread);
            drop(q);
            return Err("thread is inside a vCPU run (authoritative gate)");
        }

        match entry.tcb.state {
            ThreadState::Running => {
                // Unreachable while the gate above stands (a Running thread
                // is always current on its core); kept as belt-and-braces.
                entry.tcb.dying = false;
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
            | ThreadState::BlockedOnException => {}
        }

        let entry = thread.as_mut().ok_or("thread not found")?;
        // hark/fpu-ipi: invalidate this core's lazy-FPU claim on the dying
        // slot (`q` is the thread's `assigned_cpu` queue — the only core a
        // record for it can live on, since every placement change flushes
        // first). The generation check already made a leftover record
        // inert; dropping it means no core keeps naming a freed TCB.
        let record = retire_record(q.fpu_record(), thread_idx);
        q.set_fpu_record(record);
        // C2-D7 (feature `pi-inheritance`): capture the dying thread's
        // recorded donation edge before the fields are cleared; the release
        // runs after both scheduler locks are dropped below.
        #[cfg(feature = "pi-inheritance")]
        let pi_dead_link = entry.tcb.pi_donated_to.take();
        // A dying thread's armed IPC timeout is dead with its wait: clear it
        // so the field never claims a live wait that no longer exists (the
        // armed-authority check also refuses `dying` at fire time, and any
        // heap entry left behind is a stale event to drop).
        entry.tcb.ipc_deadline = 0;
        entry.tcb.ipc_timed_out = false;
        entry.tcb.pending_ipc = None;
        entry.tcb.pending_send_error = None;
        entry.tcb.reply_thread = None;
        entry.tcb.reply_server = None;
        entry.tcb.notification_bits = 0;
        entry.tcb.prev_ready = None;
        entry.tcb.next_ready = None;
        entry.tcb.prev_blocked = None;
        entry.tcb.next_blocked = None;
        entry.tcb.active_on_cpu = None;

        let provisioned_stack = entry.tcb.provisioned_user_stack.map(|phys| {
            (
                entry.tcb.vspace_root,
                phys,
                entry.tcb.provisioned_user_stack_va,
            )
        });
        // LANE-03 kill-side teardown: the dead thread's (vspace,
        // generation) identity, captured before the slot clears so a
        // recycled occupant can never be mistaken for this generation
        // by the pending-exit reaper.
        let doomed_vspace = entry.tcb.vspace_root;
        let doomed_gen = entry.tcb.generation;

        // Free the slot and release BOTH scheduler locks before any VMM
        // edit: unmap_page takes the page-table edit lock and the TLB
        // coordinator, and holding THREADS/CORE_QUEUES across that edit
        // closes an AB-BA cycle with the shootdown completion path.
        *thread = None;
        drop(thread);
        drop(q);
        // LANE-09 r10: slot freed — hide the row so `top` cannot show a
        // dead thread's stale counters as if it were still live.
        crate::syscall::clear_sched_row(thread_idx);

        // LANE-03: release every dead TCB-object binding that still names
        // this thread index. `alloc_slot` recycles scheduler slots, so a
        // stale `bound_thread_idx` would silently alias the next thread
        // created here — every `SYS_TCB_*` verb resolves its target
        // through that binding — and `SYS_TCB_CREATE` refuses a
        // still-bound object (a supervisor's retained TCB cap could then
        // never re-bind for the next generation). TCB objects are
        // scheduler-managed and survive; this sweep is their only
        // release point. The sweep is generation-exact — the slot may
        // already host a new occupant, whose live binding must survive
        // while the dead generation's pair is tombstoned. Runs with no
        // scheduler locks held — same CAP_SPACE ordering contract as
        // `remove_thread_from_ipc_queues`.
        crate::cap::space::unbind_tcb_objects_for_thread(thread_idx);
        // L07 dead-endpoint delivery — runs only after the delete has
        // committed (a refused delete must never touch callers). A caller
        // bound to the dead thread gets a bounded failure, never an
        // unbounded wedge:
        //   (c) every reply-waiter (BlockedOnReceive naming this thread in
        //       `reply_server` from a SYS_CALL frame) wakes to
        //       SYS_ERR_IPC_PEER_DEAD; stale one-sided links to the dead
        //       thread are cleared;
        //   (a)/(b) every sender queued on an endpoint this thread last
        //       served (and that has no other receiver parked) wakes to
        //       the same typed error, and the endpoint latches server-dead
        //       so a later send fails immediately until a receiver
        //       re-engages.
        // No scheduler lock is held here; the sweeps take their own.
        fail_dead_ipc_peers(thread_idx);

        // C2-D7 (feature `pi-inheritance`): a dying/exited donor leaves no
        // stale record — release its donation edge on the recorded peer.
        #[cfg(feature = "pi-inheritance")]
        if let Some(peer) = pi_dead_link {
            pi_release_at(thread_idx, peer, 0);
        }

        if let Some((vspace_root, stack_phys, stack_va)) = provisioned_stack {
            // NEW-2: if the thread's VSpace is already dead
            // (`destroy_vspace` ran first — the process-teardown order is
            // vspace then threads), the stack leaf and its page tables
            // were reclaimed there once. Re-walking them is a UAF and a
            // second free of stack_phys is a double-free — skip both.
            // A live VSpace (lone-thread kill) keeps the old path.
            //
            // L13-2: the liveness check alone raced a concurrent destroy —
            // the record could be released between the read and the unmap,
            // leaving the walk on freed tables. Pin the record instead: a
            // refused pin means dead / mid-teardown (the destroyer owns
            // the stack leaf and its tables) or saturated — in every case
            // skipping unmap+free is the leak-safe direction.
            let vspace_pinned =
                vspace_root != PhysAddr::ZERO && crate::mm::vmm::pin_vspace_walk(vspace_root);
            if vspace_root != PhysAddr::ZERO && !vspace_pinned {
                crate::serial_println!(
                    "[SCHED] delete_thread: vspace {:#x} dead or reclaiming — provisioned stack {:#x} was reclaimed with the tables",
                    vspace_root.as_u64(),
                    stack_phys.as_u64()
                );
            } else {
                if vspace_pinned && stack_va != 0 {
                    let mut vmm = PageTableManager::new_for_process(vspace_root);
                    let unmapped = vmm.unmap_page(VirtAddr::new(stack_va));
                    crate::mm::vmm::unpin_vspace_walk(vspace_root);
                    match unmapped {
                        Ok(_) => {}
                        Err(crate::mm::vmm::UnmapError::NotMapped) => {
                            crate::serial_println!(
                                "[SCHED] delete_thread: stack VA {:#x} was not mapped",
                                stack_va
                            );
                        }
                        Err(err) => {
                            // PTE removed but the shootdown is unproven on some
                            // CPU: the R0.1D contract forbids reclaiming the
                            // frame. Leak it rather than risk reuse.
                            crate::serial_println!(
                                "[SCHED] delete_thread: stack shootdown failed ({:?}); stack frame NOT reclaimed",
                                err
                            );
                            return Ok(());
                        }
                    }
                } else if vspace_pinned {
                    crate::mm::vmm::unpin_vspace_walk(vspace_root);
                }
                let _ = crate::mm::pmm::PMM.lock().free(stack_phys, 0);
            }
        }

        // LANE-03 kill-side teardown: when the deleted thread was the
        // last tenant of a registered, non-shared VSpace, record the
        // destroy intent so the post-switch reaper
        // (`clear_last_switched_out` → `reap_exited_thread`) tears the
        // address space down exactly as it does for SYS_PROCESS_EXIT.
        // Skipped when another thread still references the root (shared
        // VSpace), when the root was never registered, or when the
        // reaper already owns it (the exit path records before the
        // sibling gate deletes). A full pending table drops the record —
        // the slot's object stays allocated and `sweep_dead_owner_vspaces`
        // remains the backstop; it is bounded (≤ live children) in
        // practice.
        if doomed_vspace != PhysAddr::ZERO
            && crate::mm::vmm::vspace_is_registered(doomed_vspace)
            && !vspace_referenced(doomed_vspace)
            && !pending_exit_names(doomed_vspace)
        {
            let _ = record_pending_exit(thread_idx, doomed_gen, doomed_vspace);
        }

        return Ok(());
    }
}

/// Fastpath context switch bypassing ready queues (for synchronous IPC).
pub fn fastpath_switch(new_idx: usize, old_state: ThreadState) {
    let irq_was_enabled = disable_interrupts();
    let cpu = crate::mm::tlb::current_cpu_index();
    let pending = {
        let mut q = CORE_QUEUES[cpu].lock();
        if let Some(cur_idx) = q.current {
            {
                let mut current_thread = THREADS[cur_idx].lock();
                if let Some(ref mut entry) = *current_thread {
                    entry.tcb.state = old_state;
                }
            }
            do_switch_inner(&mut q, cpu, cur_idx, new_idx)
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
fn ensure_fpu_saved_in_queue(q: &mut CoreQueue, queue_cpu: usize, thread_idx: usize) -> bool {
    if q.fpu_owner == Some(thread_idx) {
        if let Some(mut guard) = THREADS[thread_idx].try_lock() {
            // C6 follow-up: the record may name this slot under a dead
            // generation (slot recycled). Those registers belong to
            // nobody: drop the record, nothing of THIS thread to save.
            let owner = q.fpu_owner.map(|idx| FpuOwner { idx, generation: q.fpu_owner_gen });
            let generation = guard.as_ref().map(|e| e.tcb.generation);
            match generation.map(|g| eager_save_verdict(owner, thread_idx, g)) {
                Some(EagerSave::Owner) => {}
                Some(EagerSave::NotOwner) => return true,
                Some(EagerSave::StaleRecord) | None => {
                    q.fpu_owner = None;
                    return true;
                }
            }
            // C6: the owner's live state sits in `queue_cpu`'s registers. An
            // XSAVE executed on any other core would capture THAT core's
            // registers (another thread's state) into this TCB and drop the
            // real state. Refuse; callers keep the source placement.
            if queue_cpu != crate::mm::tlb::current_cpu_index() {
                return false;
            }
            if let Some(entry) = guard.as_mut() {
                // C6: CR0.TS is set on every switch, so it may still be
                // set here. XSAVE with TS=1 raises #NM in ring 0 and the
                // #NM handler re-locks this core queue (already held by
                // the caller) -> deadlock. Clear TS around the save and
                // re-arm it: fpu_owner becomes None, so the thread running
                // here must trap on its next FPU use and restore its own.
                crate::arch::x86_64::context::clear_ts();
                unsafe {
                    crate::arch::x86_64::context::fpu_save_on(queue_cpu, &mut entry.tcb.fpu_state);
                }
                crate::arch::x86_64::context::set_ts();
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
///
/// hark/fpu-ipi: when `cpu_id` is not the calling core and the thread is
/// its recorded owner, the save is done ON `cpu_id` through a synchronous,
/// acknowledged flush IPI (`fpu_flush::flush_remote`) instead of failing
/// closed. `true` means: no state of `thread_idx` is live in `cpu_id`'s
/// registers any more (at the moment of the ack). Callers that then move
/// the thread must re-check `move_allowed` under the source queue lock —
/// the thread may be dispatched on `cpu_id` and re-acquire the FPU between
/// this call and that lock. Caller holds no scheduler lock.
pub fn ensure_fpu_saved(thread_idx: usize, cpu_id: usize) -> bool {
    if cpu_id >= CORE_QUEUE_COUNT || thread_idx >= MAX_THREADS {
        return false;
    }
    if cpu_id == crate::mm::tlb::current_cpu_index() {
        let mut q = CORE_QUEUES[cpu_id].lock();
        return ensure_fpu_saved_in_queue(&mut q, cpu_id, thread_idx);
    }
    {
        let q = CORE_QUEUES[cpu_id].lock();
        if q.fpu_owner != Some(thread_idx) {
            return true;
        }
    }
    crate::sched::fpu_flush::flush_remote(cpu_id, thread_idx)
}

/// hark/fpu-ipi: bounded flush + re-check rounds before a migration that
/// keeps losing the race against its own thread re-acquiring the FPU on
/// the source core gives up (the source placement is kept).
const FPU_MOVE_ATTEMPTS: usize = 4;

pub static mut LAST_SWITCHED_OUT: [Option<usize>; CORE_QUEUE_COUNT] = [None; CORE_QUEUE_COUNT];

// ─── A3 process-exit machinery (PLAN-PHASE7 7.3) ────────────────────────

/// VSpaces whose owning process exited or was killed: the thread index,
/// the thread's generation stamp, and the VSpace root to destroy once
/// that thread is switched out for good (exit path) or already deleted
/// (kill path). Recorded by the SYS_PROCESS_EXIT handler before it
/// blocks itself permanently and by `delete_thread` for a killed
/// thread's last-tenant VSpace; consumed by the reaper below.
///
/// LANE-03: the generation stamps the exact dead thread. A scheduler
/// slot is recycled on death, so a record carrying only the index could
/// linger against a new-generation occupant — the reaper would then
/// wait forever for a thread that never dies, and its trailing
/// `delete_thread` could even kill the WRONG (live, recycled) thread.
/// The readiness gate below treats a generation mismatch exactly like
/// an empty slot: the recorded generation is gone, reap now.
pub static PENDING_EXIT_VSPACES: Mutex<[(usize, u64, crate::mm::address::PhysAddr); 8]> =
    Mutex::new([(0, 0, crate::mm::address::PhysAddr::ZERO); 8]);

/// Record a dead/dying process's teardown intent. Bounded; a full table
/// refuses (fail-closed — the process stays blocked, the reaper retries).
pub fn record_pending_exit(
    thread_idx: usize,
    generation: u64,
    vspace: crate::mm::address::PhysAddr,
) -> bool {
    let mut table = PENDING_EXIT_VSPACES.lock();
    for slot in table.iter_mut() {
        if slot.0 == 0 {
            *slot = (thread_idx, generation, vspace);
            return true;
        }
    }
    false
}

/// R-19-3 §3.10: undo a `record_pending_exit` when the CSpace destroy it
/// preceded fails — the record was speculative and the process stays
/// intact, so the table entry must not leak. LANE-03: matched on
/// `(idx, generation)` — a recycled slot's newer record must survive.
pub fn release_pending_exit(thread_idx: usize, generation: u64) {
    let mut table = PENDING_EXIT_VSPACES.lock();
    for slot in table.iter_mut() {
        if slot.0 == thread_idx && slot.1 == generation {
            *slot = (0, 0, crate::mm::address::PhysAddr::ZERO);
        }
    }
}

/// L13-T1: is `root` already claimed by the A3 pending-exit reaper?
/// `SYS_PROCESS_EXIT` records the intent BEFORE the CSpace dies, so a
/// pending-exit VSpace looks owner-dead to the orphan sweep — the reaper
/// owns its destroy and the sweep must not race it.
///
/// Sentinel note: `slot.0 == 0` means "empty" — safe only because
/// `alloc_slot` never hands out indices 0-3 (per-CPU idle threads,
/// which cannot call `SYS_PROCESS_EXIT`). User-exitable threads always
/// have index >= 4.
pub fn pending_exit_names(root: crate::mm::address::PhysAddr) -> bool {
    let table = PENDING_EXIT_VSPACES.lock();
    table.iter().any(|slot| slot.0 != 0 && slot.2 == root)
}

/// L13-T1: does any thread slot still name `root` as its VSpace? The
/// registry record's owner is the *registrar's* CSpace (init creates the
/// agents' VSpaces), so a dead owner does not imply an unused VSpace —
/// sweeping a live tenant's address space under it would be UAF. Any
/// reference counts, regardless of state: a merely-blocked tenant will
/// run again, and a dying tenant's VSpace is claimed by the pending-exit
/// reaper anyway.
pub fn vspace_referenced(root: crate::mm::address::PhysAddr) -> bool {
    for idx in 0..MAX_THREADS {
        let refers = with_tcb_mut(idx, |tcb| tcb.vspace_root == root).unwrap_or(false);
        if refers {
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
fn reap_exited_thread(thread_idx: usize, thread_gen: u64) {
    // Find the pending record — LANE-03: matched on (idx, generation)
    // so a recycled slot's newer record (or a live reoccupant) is never
    // confused with this dead generation's teardown intent.
    let vspace = {
        let table = PENDING_EXIT_VSPACES.lock();
        let mut found = crate::mm::address::PhysAddr::ZERO;
        for slot in table.iter() {
            if slot.0 == thread_idx && slot.1 == thread_gen {
                found = slot.2;
            }
        }
        found
    };
    if vspace.as_u64() == 0 {
        return;
    }

    // Try the VSpace destroy first. Retry later while it is still active.
    // L13-T1: the registered-record variant — the orphan sweep shares
    // destroy authority for dead-owner records. "Already in progress"
    // means another destroyer holds the claim: keep the record and let
    // the next pass observe the outcome. "Already released" means that
    // destroyer finished — this VSpace is reclaimed; falling through to
    // the record-drop below is correct, and is NOT a leak.
    let destroy_result = crate::mm::vmm::destroy_vspace_registered(vspace);
    // L13-2: "teardown observer active" (a walk pin held by e.g.
    // unmap_frame_translations / a provisioned-stack unmap) is the same
    // retry class as a live CPU or an in-flight destroy — transient,
    // never a failure: keep the record and let the next switch retry.
    let still_active = matches!(
        destroy_result,
        Err("cannot destroy the active VSpace"
            | "cannot destroy a VSpace active on a CPU"
            | "VSpace destroy already in progress"
            | "VSpace teardown observer active")
    );
    if still_active {
        return; // record stays; the next clear_last_switched_out retries
    }

    // Consume the record and finish the teardown.
    {
        let mut table = PENDING_EXIT_VSPACES.lock();
        for slot in table.iter_mut() {
            if slot.0 == thread_idx && slot.1 == thread_gen {
                *slot = (0, 0, crate::mm::address::PhysAddr::ZERO);
            }
        }
    }
    if let Err(reason) = destroy_result {
        if reason == "VSpace record already released" {
            // A concurrent destroyer (orphan sweep) reclaimed it — the
            // pending record is consumed as success, not a leak.
        } else {
            crate::serial_println!(
                "[A3] process exit: vspace destroy FAILED idx={} reason={} (record dropped)",
                thread_idx,
                reason
            );
        }
    }
    // LANE-03: only delete when the slot still hosts the recorded
    // generation. On the kill path the slot is already empty (or was
    // recycled by a new-generation occupant) — deleting unconditionally
    // would tear down a live re-spawned thread that happens to share
    // the index.
    let occupant_gen = {
        let thread = THREADS[thread_idx].lock();
        thread.as_ref().map(|e| e.tcb.generation)
    };
    if occupant_gen == Some(thread_gen) {
        let _ = delete_thread(thread_idx);
    }

    // Bringup evidence: when the last pending exit is reaped and a
    // baseline exists, assert full conservation (PMM + typed registries).
    #[cfg(feature = "bringup-self-tests")]
    {
        let drained = {
            let table = PENDING_EXIT_VSPACES.lock();
            table.iter().all(|slot| slot.0 == 0)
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
                        destroy_result
                    );
                } else {
                    crate::serial_println!(
                        "[A3] process exit: FAIL pmm {}->{} counts {:?} -> {:?} destroy={:?}",
                        pmm_before,
                        pmm_after,
                        counts_before,
                        counts_after,
                        destroy_result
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
    let current_idx = current_thread_idx();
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
                    }
                }
            }
        }
    }

    // A3 reaper sweep: process every pending exit whose thread is already
    // dying + Inactive (permanently blocked). LANE-03: an empty slot or a
    // generation mismatch is equally ready — the recorded generation is
    // gone (kill path: `delete_thread` erased it before recording), so
    // only the VSpace teardown remains. Runs in this (current) context
    // with no scheduler locks held; reap_exited_thread retries while the
    // recorded VSpace is still the active CR3 somewhere.
    let due: [(usize, u64); 8] = {
        let table = PENDING_EXIT_VSPACES.lock();
        let mut idxs = [(0usize, 0u64); 8];
        let mut n = 0usize;
        for slot in table.iter() {
            if slot.0 != 0 && n < 8 {
                idxs[n] = (slot.0, slot.1);
                n += 1;
            }
        }
        idxs
    };
    for (idx, thread_gen) in due.iter() {
        if *idx == 0 {
            continue;
        }
        let ready = {
            let thread = THREADS[*idx].lock();
            match thread.as_ref() {
                Some(entry) => {
                    entry.tcb.generation != *thread_gen
                        || (entry.tcb.dying && entry.tcb.state == ThreadState::Inactive)
                }
                None => true,
            }
        };
        if ready {
            reap_exited_thread(*idx, *thread_gen);
        }
    }
}

// --- L13-9: consume-provenance ring -----------------------------------
// The storage-profile kernel #PF at RIP=0 (lane07, kept alive through
// L13-7/L13-8) showed a `ret` consuming a zeroed slot on a live kernel
// stack while every validator stayed silent. To name the producer/
// consumer pair on the next recurrence, every path that hands the CPU
// another thread's frame records the tuple here; the fatal fault path
// drains the rings so the last consume before the crash is
// self-describing. Per-cpu rings: writers never share state across
// cores (a fault-side reader may still tear a foreign entry -- the seq
// field exposes that honestly).
#[derive(Clone, Copy)]
pub struct SwTraceEntry {
    pub seq: u64,
    pub kind: u8,
    pub cpu: u8,
    pub old_idx: i64,
    pub new_idx: i64,
    pub new_rsp: u64,
    pub ret_slot: u64,
}

const SWTRACE_CAP: usize = 16;

const SWTRACE_EMPTY: SwTraceEntry = SwTraceEntry {
    seq: 0,
    kind: 0,
    cpu: 0,
    old_idx: -1,
    new_idx: -1,
    new_rsp: 0,
    ret_slot: 0,
};

static mut SWTRACE: [[SwTraceEntry; SWTRACE_CAP]; 4] = [[SWTRACE_EMPTY; SWTRACE_CAP]; 4];
static SWTRACE_SEQ: AtomicU64 = AtomicU64::new(0);

/// kind: 0 = execute_switch/switch_to consume; 1 = fastpath CALL direct
/// resume; 2 = fastpath REPLY direct resume; 3 = fastpath chained
/// requeue of a frame-published client (its published mock is later
/// consumed by a normal pick); 4 = publish_fastpath_resume_frame wrote a
/// mock (new_rsp = published switch_ctx.rsp, ret_slot = trampoline);
/// 5 = switch_to deferred save parked `old` at the rsp in new_rsp;
/// 6 = configure_user_thread wrote an init frame (new_rsp = frame rsp,
/// ret_slot = kernel_stack_top); 7 = syscall frame landed off the
/// canonical stack_top-0x80 slot (new_rsp = frame ptr, ret_slot =
/// live kernel_rsp) — a stale/cross-thread kernel_rsp named itself.
pub fn swtrace_record(
    kind: u8,
    cpu: usize,
    old_idx: i64,
    new_idx: i64,
    new_rsp: u64,
    ret_slot: u64,
) {
    if cpu >= 4 {
        return;
    }
    let seq = SWTRACE_SEQ.fetch_add(1, Ordering::AcqRel) + 1;
    unsafe {
        SWTRACE[cpu][(seq as usize) % SWTRACE_CAP] = SwTraceEntry {
            seq,
            kind,
            cpu: cpu as u8,
            old_idx,
            new_idx,
            new_rsp,
            ret_slot,
        };
    }
}

/// Drained by the kernel-origin fatal fault path: the last per-cpu
/// consumes plus the slot state of the thread that was current when
/// the fault fired.
pub fn dump_fault_provenance() {
    let cpu = crate::mm::tlb::current_cpu_index();
    crate::serial_println!(
        "[L13-9] consume provenance (kind 0=switch_to 1=fp-call 2=fp-reply 3=fp-requeue 4=publish 5=defer-save 6=configure 7=xstack-frame):"
    );
    for c in 0..4usize {
        let mut seqs = [0u64; SWTRACE_CAP];
        let mut count = 0usize;
        for i in 0..SWTRACE_CAP {
            let e = unsafe { SWTRACE[c][i] };
            if e.seq != 0 {
                seqs[count] = e.seq;
                count += 1;
            }
        }
        for i in 1..count {
            let mut j = i;
            while j > 0 && seqs[j - 1] > seqs[j] {
                seqs.swap(j - 1, j);
                j -= 1;
            }
        }
        for s in 0..count {
            let e = unsafe { SWTRACE[c][(seqs[s] as usize) % SWTRACE_CAP] };
            if e.seq != seqs[s] {
                continue;
            }
            crate::serial_println!(
                "[L13-9]   seq={} kind={} cpu={} old={} new={} new_rsp={:#x} ret_slot={:#x}",
                e.seq,
                e.kind,
                e.cpu,
                e.old_idx,
                e.new_idx,
                e.new_rsp,
                e.ret_slot
            );
        }
    }
    if cpu < 4 {
        let cur = unsafe { LAST_SWITCHED_OUT[cpu] };
        crate::serial_println!("[L13-9] cpu={} last_switched_out={:?}", cpu, cur);
    }
    if let Some(idx) = current_thread_idx() {
        let info = THREADS[idx].try_lock().and_then(|g| {
            g.as_ref().map(|e| {
                (
                    e.tcb.state,
                    e.tcb.tid,
                    e.tcb.kernel_stack_top,
                    e.switch_ctx.rsp,
                    e.tcb.syscall_frame,
                    e.tcb.assigned_cpu,
                    e.tcb.reply_thread,
                    e.tcb.reply_server,
                )
            })
        });
        crate::serial_println!(
            "[L13-9] current idx={} (state,tid,kstack_top,sw_rsp,sysframe,cpu,reply_thread,reply_server)={:?}",
            idx,
            info
        );
        // L13-11: the run5/run8 rip=0 faults faulted on a window whose
        // pre-fault contents the pushed CPU frame overwrote. The residue
        // that survives is the *rest* of the current thread's kernel
        // stack — abandoned ISR frames, published mocks, stale call
        // frames. Dense-dump the top 4 KiB: every word shown, so a
        // publish that landed off the canonical frame base (or a second
        // frame above it) cannot hide behind the zero padding.
        if let Some(g) = THREADS[idx].try_lock() {
            if let Some(e) = g.as_ref() {
                let top = e.tcb.kernel_stack_top;
                if top >= 0xffff_8000_0000_0000 {
                    let base = top.saturating_sub(0x1000);
                    crate::serial_println!(
                        "[L13-11] stack window [{:#x},{:#x}) — all words:",
                        base,
                        top
                    );
                    let mut addr = base;
                    while addr < top {
                        let w = unsafe { *(addr as *const u64) };
                        crate::serial_println!("[L13-11]   {:#018x}: {:#018x}", addr, w);
                        addr += 8;
                    }
                }
            }
        }
    } else {
        crate::serial_println!("[L13-9] current idx=None");
    }
}

/// L13-11: (live CPU_LOCAL.kernel_rsp, THREADS[idx].tcb.kernel_stack_top).
/// The syscall frame should always land at stack_top-0x80; a divergence
/// means `mov rsp, gs:[8]` consumed a stale/cross-thread kernel_rsp.
pub fn kernel_rsp_and_stack_top(idx: usize) -> (u64, u64) {
    let cpu = crate::mm::tlb::current_cpu_index();
    let krsp = if cpu < 4 {
        unsafe { crate::arch::x86_64::syscall::CPU_LOCAL[cpu].kernel_rsp }
    } else {
        0
    };
    let ktop = THREADS[idx]
        .try_lock()
        .and_then(|g| g.as_ref().map(|e| e.tcb.kernel_stack_top))
        .unwrap_or(0);
    (krsp, ktop)
}

fn execute_switch(pending: PendingSwitch) {
    clear_last_switched_out();
    let cpu = crate::mm::tlb::current_cpu_index();
    crate::mm::vmm::update_vspace_affinity(pending.old_vspace, pending.new_vspace, cpu);

    let old_idx = pending.old_idx.unwrap();
    let new_idx = pending.new_idx;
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
        &mut lock.as_mut().unwrap().switch_ctx as *mut crate::arch::Context as usize
    } as *mut crate::arch::Context;

    // L13-8 (publication order, consume side): the resume frame used to
    // be read twice through a raw pointer into THREADS[new_idx] captured
    // before the slot lock was released -- once by the L13-7 validator
    // and once by switch_to's `mov rsp, [rsi+48]`. Between the two reads
    // no guard was held, so any writer that can still reach the slot's
    // switch_ctx (a remote fault_reply/configure on SMP, or a future
    // publication site) could move the frame under the validator and
    // hand switch_to an rsp that was never checked -- the torn consume
    // behind the storage-profile kernel #PF at RIP=0 landing on a stack
    // window that had never carried a frame. Snapshot the SwitchContext
    // while the lock is still held: validator and switch_to now consume
    // the same frozen value, so the checked frame is by construction the
    // frame that is used. switch_to only *reads* `new` (the rsp word at
    // +48); a stack-local copy is a complete stand-in. The deferred
    // callee-saved register save still targets the real `old` entry.
    let new_ctx_snapshot = {
        let lock = THREADS[new_idx].lock();
        lock.as_ref().unwrap().switch_ctx
    };
    let new_ctx = &new_ctx_snapshot as *const crate::arch::Context;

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
    if cpu >= 4 {
        // Defensive: without r02b-i1-logical-topology, cpu may be a raw
        // APIC ID > 3. Skip GS_BASE update rather than OOB-accessing.
        return;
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

        LAST_SWITCHED_OUT[cpu] = pending.old_idx;

        {
            let mut q = CORE_QUEUES[cpu].lock();
            schedule_next_timer(&mut q);
        }

        // ── Lane-10 dispatch watchdog ───────────────────────────────────
        // `switch_to` loads `new_ctx.rsp`, pops six words and `ret`s on the
        // qword at rsp+0x30.  The lane-10 crash was a remote first dispatch
        // consuming a non-portable frame (an idle-reserved ctx delivered to
        // a foreign queue — the physmap-aliased boot stack on the BSP).
        // The funnel is now closed (migration_candidate_is_legal), so this
        // check must stay silent; if it ever fires, the tuple below names
        // the offender before the fault does.
        {
            let new_rsp = unsafe { (*new_ctx).rsp };
            let old_rsp = unsafe { (*old_ctx).rsp };
            let canonical = |a: u64| a == 0 || (a >> 47 == 0) || (a >> 47 == 0x1ffff);
            if !canonical(new_rsp) || new_rsp == 0 {
                crate::serial_println!(
                    "[SWX-BAD] cpu={} old_idx={} new_idx={} old_rsp={:#x} new_rsp={:#x} (noncanonical/zero rsp)",
                    cpu,
                    old_idx,
                    new_idx,
                    old_rsp,
                    new_rsp
                );
            }
            if canonical(new_rsp) && new_rsp != 0 {
                let ret_slot = unsafe { *((new_rsp as usize).wrapping_add(48) as *const u64) };
                if ret_slot >> 32 != 0xffff_ffff {
                    let (new_assigned, new_state, new_kstack) = {
                        let nt = THREADS[new_idx].lock();
                        nt.as_ref()
                            .map(|e| {
                                (
                                    e.tcb.assigned_cpu as usize,
                                    e.tcb.state,
                                    e.tcb.kernel_stack_top,
                                )
                            })
                            .unwrap_or((usize::MAX, ThreadState::Inactive, 0))
                    };
                    crate::serial_println!(
                        "[SWX-BAD] cpu={} old_idx={} old_rsp={:#x} new_idx={} new_rsp={:#x} ret_slot={:#x} assigned={} state={:?} kstack_top={:#x}",
                        cpu,
                        old_idx,
                        old_rsp,
                        new_idx,
                        new_rsp,
                        ret_slot,
                        new_assigned,
                        new_state,
                        new_kstack
                    );
                    for off in (0usize..=112).step_by(8) {
                        let w = unsafe { *((new_rsp as usize).wrapping_add(off) as *const u64) };
                        crate::serial_println!("[SWX-BAD]   [+{:#03x}] = {:#x}", off, w);
                    }
                }
            }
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
        // L13-7: validate the resume frame switch_to is about to consume.
        // switch_to loads `new_ctx.rsp`, pops six callee-saved words and
        // `ret`s on the seventh slot ([rsp + 0x30]): a null or torn slot
        // becomes a ring-0 fetch at a wild RIP — the latent
        // `[FATAL] unhandled page fault origin=kernel (rip=0)` class
        // lane07 observed once on the storage profile. Invariant: a saved
        // rsp always points inside a kernel stack owned by the target
        // (normal threads: strictly their own slot's stack; the BSP idle
        // legitimately lives on the bootloader stack) and the return slot
        // is always a populated code address (the initial user-thread
        // trampoline, a deferred switch resume, or the IPC fastpath
        // resume trampoline). Anything else means the frame was never
        // populated, was clobbered by a torn cross-stack save, or names a
        // recycled slot's stack — refuse the switch and halt with the
        // full context so the next occurrence is self-describing.
        {
            let new_rsp = unsafe { (*new_ctx).rsp };
            let stack_top = pending.new_kernel_stack;
            let stack_base = stack_top.saturating_sub(STACK_SIZE as u64);
            let own_stack_ok = stack_top != 0
                && new_rsp >= stack_base
                && new_rsp <= stack_top.saturating_sub(0x38)
                && (new_rsp & 7) == 0;
            // KERNEL_STACKS slots are guard-banded but still one strided
            // array — the usable-range test below is O(1) slot arithmetic.
            // It also rejects guard bands: a resume rsp that lands inside
            // a band means the parked frame sat below the usable floor,
            // which is itself corruption evidence, not a valid target.
            let boot_ok = unsafe {
                crate::BOOT_INFO
                    .map(|bi| {
                        // BootInfo records the boot stack's PHYSICAL
                        // bounds (bootloader `stack_phys`), while the
                        // BSP idle's saved continuation rsp dereferences
                        // through the physmap alias — accept either
                        // domain, or the first BSP-idle resume reads as
                        // corrupt and panics (observed deterministically
                        // on the lane-07 svc-kill path).
                        let top = bi.kernel_stack_top;
                        let base = top.saturating_sub(bi.kernel_stack_size);
                        let dm = crate::mm::address::DIRECT_MAP_OFFSET;
                        let in_win = |rsp: u64| {
                            rsp >= base && rsp <= top.saturating_sub(0x38)
                        };
                        in_win(new_rsp) || (new_rsp >= dm && in_win(new_rsp - dm))
                    })
                    .unwrap_or(false)
            };
            let frame_ok = if new_idx >= CORE_QUEUE_COUNT {
                own_stack_ok
            } else {
                // Idle class (idx < CORE_QUEUE_COUNT): AP idles resume on
                // KERNEL_STACKS[cpu]; the BSP idle's saved context lives on
                // the bootloader stack.
                (new_rsp & 7) == 0
                    && (own_stack_ok || kernel_stacks_usable_contains(new_rsp) || boot_ok)
            };
            let ret_slot = if frame_ok {
                unsafe { *((new_rsp + 0x30) as *const u64) }
            } else {
                0
            };
            // Every legitimate resume target is kernel text (the user
            // thread trampoline, a deferred switch_to return site, the
            // IPC fastpath resume trampoline): require a canonical
            // higher-half address so a torn frame holding null *or*
            // low-garbage is refused before `ret` consumes it.
            let ret_ok = ret_slot >= 0xFFFF8000_0000_0000;
            if !frame_ok || !ret_ok {
                crate::serial_println!(
                    "[L13-7] CORRUPT RESUME FRAME refused before switch_to: \
                     cpu={} old_idx={:?} new_idx={} switch_rsp={:#x} \
                     stack=[{:#x},{:#x}) ret_slot={:#x}",
                    cpu,
                    pending.old_idx,
                    new_idx,
                    new_rsp,
                    stack_base,
                    stack_top,
                    ret_slot
                );
                if frame_ok {
                    for w in 0..7u64 {
                        crate::serial_println!(
                            "[L13-7]   frame+{:#04x} = {:#018x}",
                            w * 8,
                            unsafe { *((new_rsp + w * 8) as *const u64) }
                        );
                    }
                }
                let new_state = THREADS[new_idx].lock().as_ref().map(|e| {
                    (
                        e.tcb.state,
                        e.tcb.generation,
                        e.tcb.tid,
                        e.tcb.kernel_stack_top,
                    )
                });
                // Full wait/save context of the refused frame —
                // `rsp == syscall_frame - 56` names a stale fastpath mock
                // (a pick consumed the pre-save switch_ctx of a thread
                // whose deferred switch-out save had not landed), while a
                // non-matching rsp names a different producer.
                let new_wait_ctx = THREADS[new_idx].lock().as_ref().map(|e| {
                    (
                        e.tcb.syscall_frame,
                        e.tcb.switch_out_pending,
                        e.tcb.is_migrating,
                        e.tcb.dying,
                        e.tcb.assigned_cpu,
                        e.tcb.active_on_cpu,
                        e.tcb.ipc_deadline,
                    )
                });
                crate::serial_println!(
                    "[L13-7]   new_wait(syscall_frame={:?} sw_out={:?} migr={:?} dying={:?} cpu={:?} on={:?} deadline={:?}) rsp_vs_mock={:?}",
                    new_wait_ctx.map(|t| t.0),
                    new_wait_ctx.map(|t| t.1),
                    new_wait_ctx.map(|t| t.2),
                    new_wait_ctx.map(|t| t.3),
                    new_wait_ctx.map(|t| t.4),
                    new_wait_ctx.map(|t| t.5),
                    new_wait_ctx.map(|t| t.6),
                    new_wait_ctx.map(|t| {
                        if t.0 != 0 {
                            (new_rsp as i64).wrapping_sub(t.0 as i64 - 56)
                        } else {
                            i64::MIN
                        }
                    })
                );
                let old_state = pending.old_idx.and_then(|oi| {
                    THREADS[oi].lock().as_ref().map(|e| {
                        (
                            e.tcb.state,
                            e.tcb.generation,
                            e.tcb.tid,
                            e.tcb.kernel_stack_top,
                        )
                    })
                });
                crate::serial_println!(
                    "[L13-7]   new_thread={:?} old_thread={:?}",
                    new_state,
                    old_state
                );
                panic!(
                    "L13-7 corrupt resume frame: new_idx={} switch_rsp={:#x}",
                    new_idx, new_rsp
                );
            }
            swtrace_record(
                0,
                cpu,
                pending.old_idx.map(|i| i as i64).unwrap_or(-1),
                new_idx as i64,
                new_rsp,
                ret_slot,
            );
        }
        // LANE-06 IRQ-stack probe: the deepest point of the timer/IPI
        // handler chain is here, one call above switch_to. Sampling then
        // disarming the in-flight flag keeps post-switch execution on the
        // NEW thread's stack out of this IRQ's budget.
        #[cfg(feature = "lane06-irq-stack-probe")]
        crate::irq_probe::note_switch_away();
        unsafe { crate::arch::Context::switch_to(old_ctx, new_ctx) };

        // L13-11: execution now continues in the *new* thread — `old_ctx`
        // still names the outgoing slot's SwitchContext, whose rsp word was
        // just written by switch_to's deferred save (`mov [rdi+48], rsp`).
        // Record that parked position: on the rip=0 recurrences the fatal
        // thread's *own* sw_rsp is a deep save (0x…b11b8), and this gives
        // the ring the store-side counterpart of every consume.
        {
            let old_saved_rsp = unsafe { (*old_ctx).rsp };
            swtrace_record(
                5,
                cpu,
                pending.old_idx.map(|i| i as i64).unwrap_or(-1),
                new_idx as i64,
                old_saved_rsp,
                0,
            );
        }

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
        #[cfg(feature = "lane06-irq-stack-probe")]
        crate::irq_probe::sample();
        #[cfg(feature = "r01c1-runtime-mpmc")]
        r01c1_note_pull_wakeup(my_cpu, thief_cpu);

        if thief_cpu == my_cpu {
            continue;
        }

        let stolen_idx = {
            let mut q = CORE_QUEUES[my_cpu].lock();
            let mut candidate = None;

            for pri in 0..NUM_PRIORITIES {
                let mut current_opt = q.ready[pri].head;
                while let Some(idx) = current_opt {
                    // Lane-10: never offer an idle-reserved slot as a steal
                    // victim -- a pushed-back idle sits in the source ready
                    // list (pri 0) with an all-CPU affinity mask.
                    if !crate::sched::placement::migration_candidate_is_legal(idx) {
                        current_opt = THREADS[idx]
                            .try_lock()
                            .and_then(|guard| guard.as_ref().and_then(|e| e.tcb.next_ready));
                        continue;
                    }
                    let mut valid = false;
                    let mut next = None;
                    if let Some(guard) = THREADS[idx].try_lock() {
                        if let Some(entry) = guard.as_ref() {
                            next = entry.tcb.next_ready;
                            if (entry.tcb.affinity_mask & (1 << thief_cpu)) != 0 {
                                valid = true;
                            }
                        }
                    }

                    if valid {
                        candidate = Some(idx);
                        break;
                    }
                    current_opt = next;
                }
                if candidate.is_some() {
                    break;
                }
            }
            if let Some(idx) = candidate {
                remove_from_ready_queues_inner(&mut q, idx);
            }
            candidate
        };

        if let Some(idx) = stolen_idx {
            // `ensure_fpu_saved` locks the source queue itself; it must run
            // after the source-queue guard above has been released.
            if !ensure_fpu_saved(idx, my_cpu) {
                let priority = priority_for_thread(idx);
                let mut source_queue = CORE_QUEUES[my_cpu].lock();
                push_ready_back_inner(&mut source_queue, priority, idx);
                continue;
            }
            let message = match begin_remote_migration(idx, my_cpu, thief_cpu) {
                Ok(message) => message,
                Err(_) => {
                    let priority = priority_for_thread(idx);
                    let mut source_queue = CORE_QUEUES[my_cpu].lock();
                    push_ready_back_inner(&mut source_queue, priority, idx);
                    continue;
                }
            };
            if !enqueue_remote_ready(message) {
                rollback_remote_migration(idx, my_cpu);
                let priority = priority_for_thread(idx);
                let mut source_queue = CORE_QUEUES[my_cpu].lock();
                push_ready_back_inner(&mut source_queue, priority, idx);
            }
        }
    }
}
