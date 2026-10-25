//! # Thread Control Block (TCB)
//!
//! The TCB holds all per-thread state: saved CPU registers, capability space
//! root, virtual address space root, scheduling parameters, and fault handling.

use crate::arch::x86_64::gdt::{KERNEL_CS, KERNEL_DS, USER_CS, USER_DS};
use crate::cap::capability::Capability;
use crate::ipc::message::MessageRegisters;
use crate::mm::address::PhysAddr;

/// Thread states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ThreadState {
    /// Thread has not been started yet.
    Inactive = 0,
    /// Thread is ready to run (in the ready queue).
    Ready = 1,
    /// Thread is currently executing on a CPU.
    Running = 2,
    /// Thread is blocked on an IPC operation.
    BlockedOnSend = 3,
    /// Thread is blocked waiting for a message.
    BlockedOnReceive = 4,
    /// Thread is blocked on a notification wait.
    BlockedOnNotification = 5,
    /// Thread has been suspended.
    Suspended = 6,
    /// Thread has faulted and is waiting for a handler to resume it.
    Faulted = 7,
    /// Thread is blocked on an exception (like page fault) waiting for user VM pager.
    BlockedOnException = 8,
}

impl core::fmt::Display for ThreadState {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Inactive => write!(f, "Inactive"),
            Self::Ready => write!(f, "Ready"),
            Self::Running => write!(f, "Running"),
            Self::BlockedOnSend => write!(f, "BlockedOnSend"),
            Self::BlockedOnReceive => write!(f, "BlockedOnReceive"),
            Self::BlockedOnNotification => write!(f, "BlockedOnNotify"),
            Self::Suspended => write!(f, "Suspended"),
            Self::Faulted => write!(f, "Faulted"),
            Self::BlockedOnException => write!(f, "BlockedOnException"),
        }
    }
}

/// Saved CPU register state for context switching.
///
/// This structure is laid out to match the order that registers are
/// pushed/popped during context switch assembly.
#[derive(Debug, Clone)]
#[repr(C)]
pub struct CpuContext {
    // General-purpose registers
    pub rax: u64,
    pub rbx: u64,
    pub rcx: u64,
    pub rdx: u64,
    pub rsi: u64,
    pub rdi: u64,
    pub rbp: u64,
    pub rsp: u64,
    pub r8: u64,
    pub r9: u64,
    pub r10: u64,
    pub r11: u64,
    pub r12: u64,
    pub r13: u64,
    pub r14: u64,
    pub r15: u64,
    // Instruction pointer and flags
    pub rip: u64,
    pub rflags: u64,
    // Segment selectors (for Ring 0 ↔ Ring 3 transitions)
    pub cs: u64,
    pub ss: u64,
}

/// Immutable receipt of an IPC delivery, consumed when the receiver resumes.
#[derive(Debug, Clone)]
pub struct PendingIpc {
    /// Trace only; this slot may already belong to another wait or thread.
    pub sender_idx: usize,
    pub sender_tid: u64,
    pub message: MessageRegisters,
    /// Receiver CSpace slots committed before this pending delivery was made
    /// visible. An empty receipt means the message transferred no caps.
    pub cap_slots: [u64; 3],
    pub cap_count: usize,
}

/// Minimal fault snapshot captured at exception time for recovery policies.
#[derive(Debug, Clone, Copy)]
pub struct FaultSnapshot {
    pub vector: u64,
    pub fault_addr: u64,
    pub error_code: u64,
    pub rax: u64,
    pub rip: u64,
    pub rsp: u64,
    pub rflags: u64,
}

/// FPU/SIMD state buffer.
///
/// XSAVE with AVX/YMM enabled needs more than the legacy 512-byte FXSAVE area.
/// Keep a conservative 4 KiB buffer aligned to the architectural 64-byte
/// requirement so Ring 3 AVX state can be preserved across preemption and
/// cross-core migration.
pub const FPU_STATE_BYTES: usize = 4096;

#[derive(Clone)]
#[repr(C, align(64))]
pub struct FpuState {
    pub data: [u8; FPU_STATE_BYTES],
}

impl core::fmt::Debug for FpuState {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "FpuState(...)")
    }
}

impl FpuState {
    pub const fn new() -> Self {
        Self {
            data: [0; FPU_STATE_BYTES],
        }
    }

    /// C6 follow-up: overwrite the buffer's legacy region + XSAVE header
    /// with the architectural init image (XMM/YMM zero, FCW 0x037F, MXCSR
    /// 0x1F80, XSTATE_BV 0). Restoring it afterwards leaves no previous
    /// owner's register contents visible — unlike `fninit`, which keeps
    /// XMM/YMM.
    pub fn reset_to_init(&mut self) {
        crate::arch::x86_64::fpu_policy::write_init_image(&mut self.data);
    }
}

impl CpuContext {
    /// Create a zeroed context.
    pub const fn zero() -> Self {
        Self {
            rax: 0,
            rbx: 0,
            rcx: 0,
            rdx: 0,
            rsi: 0,
            rdi: 0,
            rbp: 0,
            rsp: 0,
            r8: 0,
            r9: 0,
            r10: 0,
            r11: 0,
            r12: 0,
            r13: 0,
            r14: 0,
            r15: 0,
            rip: 0,
            rflags: 0,
            cs: 0,
            ss: 0,
        }
    }

    /// Create a kernel-mode context (Ring 0).
    pub fn new_kernel(entry: u64, stack_top: u64) -> Self {
        Self {
            rip: entry,
            rsp: stack_top,
            rflags: 0x202, // IF=1 (interrupts enabled), reserved bit 1
            cs: KERNEL_CS as u64,
            ss: KERNEL_DS as u64,
            ..Self::zero()
        }
    }

    /// Create a user-mode context (Ring 3).
    pub fn new_user(entry: u64, stack_top: u64) -> Self {
        Self {
            rip: entry,
            rsp: stack_top,
            rflags: 0x202, // IF=1
            cs: USER_CS as u64,
            ss: USER_DS as u64,
            ..Self::zero()
        }
    }
}

/// Thread Control Block — holds all per-thread state.
pub struct Tcb {
    /// Saved CPU register state.
    pub context: CpuContext,

    /// Root CNode capability — the thread's capability space.
    pub cspace_root: Option<Capability>,

    /// Root page table physical address — the thread's virtual address space.
    pub vspace_root: PhysAddr,

    /// Thread state.
    pub state: ThreadState,

    /// Thread is being deleted and must not be re-enqueued in any IPC queue.
    pub dying: bool,

    /// AUD-055 (PLAN-PHASE8 8.3): Some(cpu) while the thread's register save
    /// is still deferred to that cpu's `switch_to` — its state has already
    /// been published (Ready/blocked) and it may sit in a ready or migration
    /// mailbox queue, but the context in the slot is NOT yet the saved one.
    /// Deletion must fail closed for such a thread; the flag carries the
    /// owning cpu id so a stale clear from a different cpu (migration race)
    /// can never reopen the window.
    pub switch_out_pending: Option<u8>,

    /// C1 (PLAN-PHASE7 7.4): absolute IPC-block deadline in the owning
    /// core's local-tick domain (microseconds). Non-zero while the thread
    /// is blocked on SEND/RECV/REPLY_RECV with a caller-supplied timeout;
    /// the timer queue carries the wake.
    pub ipc_deadline: u64,

    /// C1: set by the timeout wake; the resumed syscall handler reads and
    /// clears it to return the typed timeout error (no ambiguous success).
    pub ipc_timed_out: bool,

    /// IPC-LR (late reply): this thread's current `BlockedOnSend` wait was
    /// queued by the `SYS_CALL` slowpath. Stamped in the same `CAP_SPACE`
    /// hold as the `ep.send` push, drained by `begin_ipc_wait` — the
    /// explicit wait-kind proof `reply_wait::queued_call_pairable` uses to
    /// pair a caller a server pops while it is still mid-park (running).
    pub ipc_call_queued: bool,

    /// IPC-RR (recv race): this thread's current `BlockedOnSend` wait was
    /// queued by the plain `SYS_SEND` slowpath. Stamped in the same
    /// `CAP_SPACE` hold as the `ep.send` push (twin of `ipc_call_queued`),
    /// drained by `begin_ipc_wait`. It is the proof that a popped, still
    /// RUNNING send waiter is a real send wait (not the fault arm's
    /// mid-park report): its delivery may commit
    /// (`reply_wait::send_delivery_commits`) and its release wake is
    /// honoured (`reply_wait::queued_wait_wakeable`) instead of being
    /// refused by the `active_on_cpu` confirm.
    pub ipc_send_queued: bool,

    /// IPC-LR / IPC-RR: a delivery committed into this thread's CURRENT
    /// wait — a server's reply into its reply wait (frame written), a
    /// message stored into its receive wait (`set_pending_ipc` or the
    /// REPLY_RECV frame write), or a popped plain-SEND wait claimed by its
    /// receiver. The same hold disarms `ipc_deadline`, so the delivery won
    /// the delivery-vs-timeout race. A later `arm_ipc_timeout` for the same
    /// wait (the mid-park window) consumes the mark instead of stamping a
    /// deadline; `take_ipc_timeout`, `begin_ipc_wait` and syscall entry
    /// drain it.
    pub ipc_wait_committed: bool,

    /// Thread priority (0 = lowest, 255 = highest).
    pub priority: u8,

    /// Fault handler endpoint.
    pub fault_handler: Option<Capability>,

    /// Unique thread ID.
    pub tid: u64,

    /// Thread name (for debugging).
    pub name: [u8; 32],

    /// Name length.
    pub name_len: usize,

    /// Top of the thread's kernel stack (for TSS RSP0 and syscalls).
    pub kernel_stack_top: u64,

    /// Pending IPC message to be consumed by a resumed `SYS_RECV`.
    pub pending_ipc: Option<PendingIpc>,

    /// Error completing a queued `SYS_SEND`, consumed when its blocking syscall resumes.
    pub pending_send_error: Option<u64>,

    /// Generic user-thread argument slot (bootstrap role/config handoff).
    pub user_arg0: u64,

    /// Packed startup-argument descriptor supplied at `SYS_TCB_CREATE`
    /// (rdx): `(len << USER_ARGV_LEN_SHIFT) | page_va`. Consumed by
    /// `configure_user_thread` — which seeds the child entry ABI's
    /// `RDI`/`RSI` from it — so a re-configured thread re-receives its
    /// spawn-time argv. `0` = no args (zeroed registers, the pre-L03-argv
    /// behaviour). Register seed only: the kernel never dereferences it.
    pub user_argv: u64,

    /// Saved bits from a notification wakeup.
    pub notification_bits: u64,

    /// Last captured user fault snapshot (set while in `Faulted` state).
    pub fault_snapshot: Option<FaultSnapshot>,

    /// Physical address of a kernel-provisioned user stack frame.
    /// Set when `tcb_configure` auto-provisions a stack (user_stack_top == 0).
    /// The kernel will unmap and free this frame on thread deletion.
    pub provisioned_user_stack: Option<PhysAddr>,

    /// Virtual address where the provisioned user stack was mapped.
    pub provisioned_user_stack_va: u64,

    /// Allowed I/O port ranges for direct port access.
    pub allowed_io_ranges: [(u16, u16); 4],

    /// Pointer/address of the saved SyscallFrame on the thread's kernel stack while blocked.
    pub syscall_frame: u64,

    /// Server-side reply pin: the index of a client thread blocked on
    /// SYS_CALL whose reply THIS thread owes. Installed on the receiver
    /// when the call is delivered; consumed by this thread's next
    /// SYS_REPLY_RECV (`reply_thread.take()`). A live obligation — it
    /// legitimately survives the wait that created it (and deadline
    /// wakes/re-parks) until a REPLY_RECV consumes or drops it.
    ///
    /// Lane-07 (reply-pin split): this role is kept DISTINCT from
    /// `reply_server`. A single multiplexed field let a server's nested
    /// `SYS_CALL` overwrite the owed pin with its own client-side wait —
    /// the parked caller's reply was silently lost, and the post-call
    /// `Some(server)` residue was then misread by the next REPLY_RECV as
    /// an owed client ("reply target N not waiting for server").
    pub reply_thread: Option<usize>,

    /// Client-side reply-wait pin: the index of the server thread whose
    /// reply THIS thread waits on while `BlockedOnReceive`. Written only
    /// by `reply_wait::begin` (SYS_CALL fast/slow paths and the
    /// queued-caller conversion sites); authenticated by the server's
    /// `SYS_REPLY_RECV` through `reply_wait::belongs_to`. Wait-instance
    /// state — drained by `begin_ipc_wait`, the IPC-timeout drain, the
    /// dead-peer sweep, and the endpoint dead-queues.
    pub reply_server: Option<usize>,

    /// C2 priority inheritance (PLAN-PHASE11 11.1, feature `pi-inheritance`).
    /// Effective priority: `max(priority, donated)` — the base `priority`
    /// field is NEVER mutated by PI (D1). Consulted only by ready-queue
    /// placement; never exposed through the ABI.
    #[cfg(feature = "pi-inheritance")]
    pub effective_priority: u8,
    /// C2/D2: the single donation record held on this thread as a
    /// RECIPIENT — `(donor_idx, donor_effective)`. At most one active
    /// donor; strictly-higher offers displace, equals keep the incumbent.
    #[cfg(feature = "pi-inheritance")]
    pub donated_by: Option<(usize, u8)>,
    /// C2/D3: this thread's recorded donation edge as a DONOR — the thread
    /// index its donation currently targets (reply server or endpoint
    /// counterpart), or `None` while not waiting on a donatable peer.
    #[cfg(feature = "pi-inheritance")]
    pub pi_donated_to: Option<usize>,
    /// C2/D4: the ready-queue level this thread was last inserted at. PI can
    /// raise `effective_priority` while a thread sits queued (bounded
    /// staleness — queue locks are not taken inside donation critical
    /// sections), so removal must consult the recorded index, not the
    /// current effective priority.
    #[cfg(feature = "pi-inheritance")]
    pub ready_pri: u8,

    /// Intrusive queue pointers.
    pub prev_ready: Option<usize>,
    pub next_ready: Option<usize>,
    pub prev_blocked: Option<usize>,
    pub next_blocked: Option<usize>,

    /// IPC payload registers & badge for blocked threads.
    pub ipc_message: MessageRegisters,
    pub ipc_badge: u64,
    /// Indicates that the thread's TLB needs to be invalidated before running.
    pub tlb_stale: core::sync::atomic::AtomicBool,
    /// The core ID this thread is assigned to.
    pub assigned_cpu: u8,
    /// Indicates that the thread is currently migrating between CPU cores.
    pub is_migrating: bool,
    /// Identity of the pending inter-CPU migration message, or zero when idle.
    pub migration_sequence: u64,
    /// Scheduler epoch by which an admitted remote handoff must be accepted.
    /// Zero means no in-flight migration is awaiting delivery.
    pub migration_deadline: u64,
    /// Destination bound to the pending identity until delivery or rollback.
    pub migration_destination: Option<u8>,
    /// Monotonic per-TCB generation used to make a late mailbox message stale
    /// after a rollback or a later migration request.
    pub migration_generation: u64,
    /// Monotonic per-slot generation used to detect thread-slot reuse between
    /// IPC queue pop and later frame/cap access.
    pub generation: u64,
    /// A self-requested destination consumed only at the next scheduler
    /// handoff.  It never changes ownership while this context is running.
    pub pending_migration_target: Option<u8>,
    /// The CPU core this thread is currently actively running on (Some), or None if it is idle/blocked.
    pub active_on_cpu: Option<u8>,
    /// §9.4 runner marker: 0 = not inside a vCPU run; non-zero = inside a
    /// run (sentinel or the vCPU object id).  Written only by the runner
    /// itself using Release/Acquire or the runner's own THREADS lock.
    pub active_vcpu: core::sync::atomic::AtomicU64,

    /// LANE-09 r10 scheduler visibility: times this thread became the
    /// running `current` on a core — stamped at `do_switch_inner` and at
    /// both IPC fastpaths (`arch/x86_64/syscall.rs`). Same-thread
    /// re-picks are not counted. Mirrored to `TelemetryData.sched_rows`.
    pub sched_dispatches: u64,
    /// LANE-09 r10: global PIT tick (`timer::ticks()` — the ~100 Hz
    /// domain `uptime_ticks` republishes) of the last dispatch.
    pub sched_last_run_tick: u64,
    /// LANE-09 r10: PIT tick when this thread was last linked into a
    /// ready queue; 0 while not queue-resident. Maintained ONLY at the
    /// two queue funnels (`push_ready_back_inner` stamps,
    /// `remove_from_ready_queues_inner` clears), which makes
    /// `ready_since != 0` the queue-resident invariant the `top`
    /// STARVED predicate keys on — no state mirror needed for the flag.
    pub sched_ready_since: u64,
    /// LANE-09 r10: accumulated ticks spent linked in ready queues,
    /// charged at each unlink (`now - ready_since`). A re-placement
    /// ends the stint — the accumulator keeps the total.
    pub sched_wait_ticks: u64,

    /// FPU/SIMD saved state.
    pub fpu_state: FpuState,
    /// Indicates if the FPU state has been initialized for this thread.
    /// `false` makes the next `#NM` load the init image (fresh TCB, or a
    /// TCB re-configured for a new image by `configure_user_thread`).
    pub fpu_init: bool,
    /// Allowed CPU cores for this thread (bitmask). 1 = Core 0, 2 = Core 1, 4 = Core 2, 8 = Core 3.
    pub affinity_mask: u64,
    /// Preferred cache color for isolating L3 cache usage (Page Tables and User Pages).
    pub cache_color: Option<usize>,
}

/// Next thread ID counter.
static NEXT_TID: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(1);

/// Per-TCB generation counter for rendezvous revalidation.
/// Zero is reserved for placeholders; real TCBs start at 1.
static NEXT_GENERATION: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(1);

impl Tcb {
    /// Placeholder TID sentinel. Real thread IDs are allocated from `NEXT_TID`
    /// which starts at 1, so 0 can never collide with a real TCB. A reserved
    /// slot with this TID is invisible to `thread_idx_by_tid` and to any scan
    /// that only searches for a matching positive TID.
    pub const PLACEHOLDER_TID: u64 = 0;

    /// Create a placeholder TCB that does not touch the PMM.
    ///
    /// Used by `alloc_slot` to atomically claim a thread slot without
    /// initializing heavy per-thread state or accessing uninitialized
    /// subsystems. The real creator will overwrite the placeholder.
    /// The placeholder TID is fixed to `PLACEHOLDER_TID` (0) so that it is
    /// never addressable as a real thread by TID.
    pub fn reserved_placeholder() -> Self {
        let mut tcb = Self::new_internal("reserved", Some(None));
        tcb.tid = Self::PLACEHOLDER_TID;
        tcb
    }

    /// Create a new inactive TCB.
    ///
    /// The new TCB receives a fresh, monotonically increasing `generation`.
    pub fn new(name: &str) -> Self {
        let mut tcb = Self::new_internal(name, None);
        tcb.generation = NEXT_GENERATION.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        tcb
    }

    /// Create a new inactive TCB with an explicit cache color override.
    ///
    /// `cache_color` controls the `cache_color` field directly:
    /// - `None`          → compute the color from `PMM` (normal creation).
    /// - `Some(None)`    → leave the field `None` (placeholder, no PMM touch).
    /// - `Some(Some(c))` → use the provided color.
    fn new_internal(name: &str, cache_color: Option<Option<usize>>) -> Self {
        let tid = NEXT_TID.fetch_add(1, core::sync::atomic::Ordering::Relaxed);

        let mut name_buf = [0u8; 32];
        let name_bytes = name.as_bytes();
        let len = name_bytes.len().min(31);
        name_buf[..len].copy_from_slice(&name_bytes[..len]);

        Self {
            context: CpuContext::zero(),
            cspace_root: None,
            vspace_root: PhysAddr::ZERO,
            state: ThreadState::Inactive,
            dying: false,
            switch_out_pending: None,
            ipc_deadline: 0,
            ipc_timed_out: false,
            ipc_call_queued: false,
            ipc_send_queued: false,
            ipc_wait_committed: false,
            priority: 128, // Default: middle priority
            fault_handler: None,
            tid,
            name: name_buf,
            name_len: len,
            kernel_stack_top: 0,
            pending_ipc: None,
            pending_send_error: None,
            user_arg0: 0,
            user_argv: 0,
            notification_bits: 0,
            fault_snapshot: None,
            provisioned_user_stack: None,
            provisioned_user_stack_va: 0,
            allowed_io_ranges: [(0, 0); 4],
            syscall_frame: 0,
            reply_thread: None,
            reply_server: None,
            #[cfg(feature = "pi-inheritance")]
            effective_priority: 128,
            #[cfg(feature = "pi-inheritance")]
            donated_by: None,
            #[cfg(feature = "pi-inheritance")]
            pi_donated_to: None,
            #[cfg(feature = "pi-inheritance")]
            ready_pri: 0,
            prev_ready: None,
            next_ready: None,
            prev_blocked: None,
            next_blocked: None,
            ipc_message: MessageRegisters::empty(),
            ipc_badge: 0,
            tlb_stale: core::sync::atomic::AtomicBool::new(false),
            assigned_cpu: 0,
            is_migrating: false,
            migration_sequence: 0,
            migration_deadline: 0,
            migration_destination: None,
            migration_generation: 0,
            generation: 0,
            pending_migration_target: None,
            active_on_cpu: None,
            active_vcpu: core::sync::atomic::AtomicU64::new(0),
            sched_dispatches: 0,
            sched_last_run_tick: 0,
            sched_ready_since: 0,
            sched_wait_ticks: 0,
            fpu_state: FpuState::new(),
            fpu_init: false,
            affinity_mask: u64::MAX, // Allow running on any CPU by default
            cache_color: cache_color.unwrap_or_else(|| {
                Some((tid % (crate::mm::pmm::PMM.lock().get_num_colors() as u64).max(1)) as usize)
            }),
        }
    }

    /// Get the thread name as a string.
    pub fn name(&self) -> &str {
        core::str::from_utf8(&self.name[..self.name_len]).unwrap_or("???")
    }

    /// Configure this TCB for kernel-mode execution.
    pub fn configure_kernel(&mut self, entry: u64, stack_top: u64, vspace: PhysAddr) {
        self.context = CpuContext::new_kernel(entry, stack_top);
        self.vspace_root = vspace;
        self.state = ThreadState::Ready;
    }

    /// Configure this TCB for user-mode execution.
    pub fn configure_user(&mut self, entry: u64, stack_top: u64, vspace: PhysAddr) {
        self.context = CpuContext::new_user(entry, stack_top);
        self.vspace_root = vspace;
        self.state = ThreadState::Ready;
    }

    /// Set the thread's CSpace root capability.
    pub fn set_cspace(&mut self, cap: Capability) {
        self.cspace_root = Some(cap);
    }

    /// Store an IPC payload for deferred receive completion.
    ///
    /// IPC-RR: the store IS the commit point of the receive wait. Every
    /// caller gates it on `!ipc_timed_out` under this same `THREADS` hold,
    /// and the store disarms `ipc_deadline` in that hold — the expiry scan
    /// marks only a non-zero armed deadline under the same lock — so a
    /// timer can no longer judge a wait that already holds its message
    /// dead (the resume would take the timeout early-return and
    /// `take_ipc_timeout` would drain the message while the sender
    /// believed it delivered). `ipc_wait_committed` stops a not-yet-run
    /// `arm_ipc_timeout` (receiver still mid-park) from re-arming it.
    pub fn set_pending_ipc(&mut self, pending: PendingIpc) {
        self.pending_ipc = Some(pending);
        if self.ipc_deadline != 0 {
            // IPCRR-PROBE (temporary): a store into a wait with a live
            // armed deadline — the race surface the disarm closes.
            crate::serial_println!("[IPCRR] store disarmed live recv deadline tid={}", self.tid);
        }
        self.ipc_deadline = 0;
        self.ipc_wait_committed = true;
    }

    /// Take and clear a pending IPC payload.
    pub fn take_pending_ipc(&mut self) -> Option<PendingIpc> {
        self.pending_ipc.take()
    }

    /// SEC-15 (lane15, syscall-surface hardening): park-entry hygiene for
    /// an IPC wait — call under the thread's own `THREADS` lock BEFORE the
    /// block-state write and the wait-queue push.
    ///
    /// The caller is the running thread parking itself, so every
    /// wait-instance field it still carries is RESIDUE from a wait that
    /// already ended:
    ///
    /// - `prev_blocked`/`next_blocked`: a running thread cannot be
    ///   live-linked on any IPC wait queue (links are only ever installed
    ///   on a parked thread and are cleared by pop/unlink before it
    ///   resumes). Links still set here are dead — e.g. orphaned when a
    ///   queue truncated on a dead head, or left behind by a missed
    ///   unlink. Left in place, every `push_*` eligibility gate refuses
    ///   the fresh park (`*_blocked.is_some()` => silent no-op) and the
    ///   thread parks INVISIBLE: `BlockedOnReceive` with no queue link and
    ///   no wake edge. Clearing dead links is safe even in the extreme
    ///   corner where a phantom neighbour still points at this node: a
    ///   later pop that reaches it through the neighbour's forward link
    ///   reads it stale and repairs the chain via the stale-drop arm.
    /// - `pending_ipc` / `pending_send_error` / `notification_bits`:
    ///   wait-outcome slots of a wait that is over (an unconsumed receipt
    ///   here is always abandoned — a live committed delivery wakes the
    ///   owner and is consumed on its resume path, never re-parked).
    ///   Carrying `pending_ipc` into a fresh recv wait makes the queued
    ///   waiter read STALE at every sender pop (`pending_ipc.is_some()`
    ///   fails the delivery gate) — the storage-d2 wedge class.
    /// - `ipc_deadline` / `ipc_timed_out`: the previous wait's timing
    ///   state. A stale deadline left armed on a UNTIMED re-park lets an
    ///   old timer-heap entry manufacture a timeout for a wait that never
    ///   asked for one; a stale `ipc_timed_out` makes the liveness gate
    ///   refuse the queue push.
    ///
    /// `reply_thread` is deliberately NOT drained: on a receiver it is
    /// the "you owe this client a reply" pin, which legitimately survives
    /// the wait that created it until a later `SYS_REPLY_RECV` consumes
    /// it — a server re-parking for the next request still owes the last
    /// caller its reply.
    ///
    /// `reply_server` (the client-side "I wait on THIS server's reply"
    /// pin) IS drained: it is strictly wait-instance state — a live
    /// caller-side pin exists only while this thread is `BlockedOnReceive`
    /// inside the reply wait that armed it, so on a running thread the
    /// field is always residue. Draining it here is what keeps a
    /// completed call's stale `Some(server)` from satisfying a later
    /// `belongs_to` probe against an unrelated parked wait.
    pub fn begin_ipc_wait(&mut self) {
        self.prev_blocked = None;
        self.next_blocked = None;
        self.pending_ipc = None;
        self.pending_send_error = None;
        self.reply_server = None;
        self.notification_bits = 0;
        self.ipc_deadline = 0;
        self.ipc_timed_out = false;
        self.ipc_call_queued = false;
        self.ipc_send_queued = false;
        self.ipc_wait_committed = false;
    }

    /// Set the user bootstrap argument 0.
    pub fn set_user_arg0(&mut self, value: u64) {
        self.user_arg0 = value;
    }

    /// Set the packed startup-argument descriptor (`SYS_TCB_CREATE` rdx).
    pub fn set_user_argv(&mut self, value: u64) {
        self.user_argv = value;
    }

    /// Set the fault handler endpoint capability.
    pub fn set_fault_handler(&mut self, cap: Capability) {
        self.fault_handler = Some(cap);
    }
}

impl core::fmt::Debug for Tcb {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "TCB(tid={}, name=\"{}\", state={}, pri={})",
            self.tid,
            self.name(),
            self.state,
            self.priority
        )
    }
}
