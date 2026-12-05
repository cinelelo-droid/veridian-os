//! # Thread Control Block (TCB)
//!
//! The TCB holds all per-thread state: saved CPU registers, capability space
//! root, virtual address space root, scheduling parameters, and fault handling.

pub use super::lifetime::{SwitchOut, TcbIdentity};
use crate::arch::x86_64::gdt::{KERNEL_CS, KERNEL_DS, USER_CS, USER_DS};
use crate::cap::capability::{Capability, ObjectHandle};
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
    /// Kernel-internal block: a scheduled service thread parked until a
    /// producer signals deferred work (G-19-1's reclaim drainer). Never
    /// published through an IPC door — only `unblock_thread` wakes it.
    BlockedOnReclaim = 9,
    /// The outgoing context is not reusable until its switch save completes.
    SwitchingOut = 10,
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
            Self::BlockedOnReclaim => write!(f, "BlockedOnReclaim"),
            Self::SwitchingOut => write!(f, "SwitchingOut"),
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

/// IPC payload pending delivery to a blocked receiver thread.
#[derive(Debug, Clone)]
pub struct PendingIpc {
    pub sender_idx: usize,
    /// 28.8 (28-rev F-1): the producer's reply-capability class, recorded
    /// at deposit where the sender's intent is known. Consume sites
    /// re-pair the reply binding iff this is set — the producer's *live*
    /// syscall frame is never consulted (it can re-block inside a
    /// foreign SYS_CALL between deposit and consume).
    pub is_call: bool,
    /// 28.8 (28-rev F-4): the producer's identity and slot generation,
    /// captured at deposit. The delivered `out[0]`/rsi tid is the
    /// deposit-time identity — a died-and-reused sender slot cannot
    /// substitute its new occupant's tid, and the re-pair gate refuses
    /// a sender whose generation moved on.
    pub sender_tid: u64,
    pub sender_gen: u64,
    pub message: MessageRegisters,
    /// Receiver CSpace slots committed before this pending delivery was made
    /// visible. An empty receipt means the message transferred no caps.
    pub cap_slots: [u64; 3],
    pub cap_count: usize,
}

/// a-sch-corr (F-SCH-1-2): the exact wait-queue object a thread's
/// `prev_blocked`/`next_blocked` links belong to. Written at push,
/// cleared at unlink/pop/consume. Registry ids collide across tables,
/// so the record carries the table tag alongside the object handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockedOn {
    Endpoint(ObjectHandle),
    Notification(ObjectHandle),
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
    ///
    /// `initial_rdi` is the entry-register convention value delivered to
    /// Ring 3 (R0.8 §3: DDENV vaddr for driver-domain spawns, 0 for the
    /// regular convention).
    pub fn new_user(entry: u64, stack_top: u64, initial_rdi: u64) -> Self {
        Self {
            rip: entry,
            rsp: stack_top,
            rdi: initial_rdi,
            rflags: 0x202, // IF=1
            cs: USER_CS as u64,
            ss: USER_DS as u64,
            ..Self::zero()
        }
    }
}

/// Capacity of a TCB's `allowed_io_ranges` table (IoPort grants).
pub const MAX_IO_RANGES: usize = 4;

/// Thread Control Block — holds all per-thread state.
pub struct Tcb {
    /// Saved CPU register state.
    pub context: CpuContext,

    /// Root CNode capability — the thread's capability space.
    pub cspace_root: Option<Capability>,

    /// Root page table physical address — the thread's virtual address space.
    pub vspace_root: PhysAddr,

    /// F-MEM-REV-1-1: the vspace incarnation `vspace_root` was bound
    /// against. Salts every stored-root consult this binding feeds
    /// (decode grants, last-binder destroy, pending-exit records) so a
    /// recycled phys can never alias the incarnation this thread ran
    /// under. 0 = unbound or phys-only binding.
    pub vspace_generation: u64,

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

    /// F-20-6: set when the thread is woken because the endpoint or
    /// notification it was queued on was destroyed. The resumed handler
    /// consumes it to return SYS_ERR_OBJECT_DESTROYED — never a
    /// permanent lost wakeup, never an ambiguous success.
    pub ipc_object_destroyed: bool,

    /// Sequence tag of the most recently armed IPC wait, copied from the
    /// owning core's `next_wait_seq` by `arm_ipc_timeout`. Paired with
    /// `ipc_deadline` it uniquely names the wait: `local_ticks` only
    /// advances on timer ticks, so two calls armed between ticks share
    /// a deadline value — a `TimerEvent` left queued by a completed call
    /// can carry the same deadline as a live wait, and the drain needs
    /// the sequence tag to tell them apart.
    pub ipc_wait_seq: u64,

    /// sch-r1-corr (F-SCH-REV-1-6): per-thread wait-instance counter,
    /// bumped on EVERY IPC wait-queue bind (`prepare_waiter` in
    /// endpoint.rs, `push_wait` in notification.rs) — armed or not.
    /// The deferred IPC-purge tuple carries the value captured at mark
    /// time, so a same-object re-block inside the deferral window is a
    /// different wait instance the stale purge must refuse to cut.
    /// (`ipc_wait_seq` alone cannot discriminate it: only armed waits
    /// stamp that field.)
    pub ipc_block_seq: u64,

    /// a-sch-corr (A-SCH-1-1): armed when a blocked IPC wait is cancelled
    /// by `suspend_thread`. The resumed syscall consumes it and returns
    /// the typed SYS_ERR_IPC_CANCELLED instead of an ambiguous
    /// success-shaped return. Consumed like the other wake flags —
    /// whichever class fires first wins.
    pub ipc_wait_cancelled: bool,

    /// IPC-FASE3: armed when the server this thread was reply-waiting on
    /// (`reply_thread`) died, was suspended, or had its reply channel
    /// torn down before committing a reply. The resumed syscall consumes
    /// it and returns the typed SYS_ERR_IPC_REPLY_LOST — the client can
    /// never sit on a dead reply debt forever. Same mutual-exclusion
    /// discipline as the other wake flags: arming clears `reply_thread`
    /// and disarms the deadline.
    pub ipc_reply_lost: bool,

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

    /// Allowed I/O port ranges for direct port access. `None` marks a
    /// vacant slot — `(0, 0)` is a real port-0-only grant (a-sys-corr,
    /// F-SYS-1-5).
    pub allowed_io_ranges: [Option<(u16, u16)>; MAX_IO_RANGES],

    /// Pointer/address of the saved SyscallFrame on the thread's kernel stack while blocked.
    pub syscall_frame: u64,

    /// Caller-side reply link: the server thread this thread is
    /// reply-waiting on after a SYS_CALL delivery. T4c.3 revalidates
    /// `reply_thread == Some(server)` before a reply commits. Stale once
    /// the reply lands — cleared on timeout, destroy, death, and
    /// stale-receiver requeue.
    pub reply_thread: Option<usize>,
    /// Generation of `reply_thread` at the time the affinity was recorded.
    /// Validated before every reply-frame access or wake.
    pub reply_generation: u64,

    /// Receiver-side reply link: the client thread this thread owes a
    /// reply to, installed when a SYS_CALL delivers into this thread's
    /// receive and consumed by SYS_REPLY_RECV's reply leg. Held
    /// separately from `reply_thread`: a serving thread may itself
    /// block on a nested SYS_CALL — the owed binding must survive the
    /// nested wait so the reply still reaches the original client.
    pub reply_owed: Option<usize>,

    /// corr-w25-ipc-pairing (F-IT-REV-4): the generation stamp of the
    /// client `reply_owed` currently names, captured at install from
    /// the same `tcb.generation` machinery every other IPC pairing
    /// consults. A displaced debt resolves only while the displaced
    /// slot still holds the stamped incarnation — a slot reincarnated
    /// since the debt was taken (e.g. reborn as the new caller on a
    /// pair-first arm) is not the debt's waiter. Written with every
    /// `reply_owed` install; 0 is the never-match placeholder
    /// (`NEXT_GENERATION` starts at 1).
    pub reply_owed_gen: u64,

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
    /// a-sch-corr (F-SCH-1-1): recorded unconditionally now — removal
    /// ALWAYS consults this recorded insert level, so a repriority that
    /// mutates `priority` before removing the node can no longer detach
    /// a stale level head (the old non-PI arm re-read the live priority
    /// and fixed up the NEW level's head while the node still sat in
    /// the OLD level).
    pub ready_pri: u8,

    /// Intrusive queue pointers.
    pub prev_ready: Option<usize>,
    pub next_ready: Option<usize>,
    pub prev_blocked: Option<usize>,
    pub next_blocked: Option<usize>,

    /// a-sch-corr (F-SCH-1-2): the endpoint/notification object whose
    /// wait queue currently holds this thread's blocked links — written
    /// at push, cleared at unlink/pop/consume. Binds the intrusive links
    /// to an object identity: a purge matches on it (never presence or
    /// position), a pop refuses a stale/relocated link, and a deferred
    /// purge re-validated against it cannot cut a fresh wait.
    pub blocked_on: Option<BlockedOn>,

    /// IPC-FASE1: the bound IPC buffer (`SYS_TCB_SET_IPC_BUFFER`). While
    /// set, the thread's send envelope is read from the buffer, its
    /// receives declare a receive window, and its delivery output is
    /// written through the frame's physical address — `R8`/`R12`/`R14`
    /// are ignored for it. Released at unbind or thread teardown.
    pub ipc_buffer: Option<crate::ipc::buffer::IpcBufferBinding>,

    /// IPC-FASE4: the bound notification (`SYS_TCB_BIND_NOTIFICATION`).
    /// While set, a signal on that notification consults this thread
    /// before the notification's own wait queue — a RECV-blocked bound
    /// thread is spliced out of the endpoint queue and wakes with the
    /// signal-class output. Generation-exact: the notification side
    /// holds `(idx, generation)` and refuses a recycled pairing.
    /// Survives suspend/resume (it is TCB state, not wait-instance
    /// state); cleared on unbind, notification destroy, and TCB
    /// teardown — both halves of the pairing, always under the
    /// teardown's own hold.
    pub bound_notification: Option<ObjectHandle>,
    /// IPC-FASE4: armed when the wake that resumes this thread carried
    /// a bound-notification word instead of a message — the resumed
    /// RECV consumes `notification_bits` and reports the signal class
    /// (`out_sender_tid = u64::MAX`, `out_badge = word`). Wait-instance
    /// state: consumed on resume, cleared wherever a wait's delivery
    /// residue is cleared, and never armed while a wait binds.
    pub ipc_notified: bool,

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
    /// The CPU core this thread is currently actively running on (Some), or
    /// None once the switch-out completion has acknowledged that the context
    /// is saved and the stack is no longer in use.
    pub active_on_cpu: Option<u8>,
    /// §9.4 runner marker: 0 = not inside a vCPU run; non-zero = inside a
    /// run (sentinel or the vCPU object id).  Written only by the runner
    /// itself using Release/Acquire or the runner's own THREADS lock.
    pub active_vcpu: core::sync::atomic::AtomicU64,

    /// AUD-055 quiescence fence. Present only while `state == SwitchingOut`:
    /// the outgoing context has not been saved yet and the TCB may not be
    /// enqueued, migrated, deleted or reused.
    pub switch_out: Option<SwitchOut>,
    /// Monotonic per-TCB handoff epoch; a completion record for an older
    /// switch can never publish a newer one.
    pub switch_epoch: u64,
    /// Transient in-kernel users (IPC delivery commit, reply setup). Delete
    /// refuses while non-zero; it never waits while holding a scheduler lock.
    pub users: u32,
    /// A wake arrived after the endpoint published a blocked state but before
    /// block_current installed the SwitchingOut fence.
    pub deferred_wake: bool,

    /// FPU/SIMD saved state.
    pub fpu_state: FpuState,
    /// Indicates if the FPU state has been initialized for this thread.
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
            vspace_generation: 0,
            state: ThreadState::Inactive,
            dying: false,
            switch_out_pending: None,
            ipc_deadline: 0,
            ipc_timed_out: false,
            ipc_object_destroyed: false,
            ipc_wait_seq: 0,
            ipc_block_seq: 0,
            ipc_wait_cancelled: false,
            ipc_reply_lost: false,
            priority: 128, // Default: middle priority
            fault_handler: None,
            tid,
            name: name_buf,
            name_len: len,
            kernel_stack_top: 0,
            pending_ipc: None,
            pending_send_error: None,
            user_arg0: 0,
            notification_bits: 0,
            fault_snapshot: None,
            provisioned_user_stack: None,
            provisioned_user_stack_va: 0,
            allowed_io_ranges: [None; MAX_IO_RANGES],
            syscall_frame: 0,
            reply_thread: None,
            reply_generation: 0,
            reply_owed: None,
            reply_owed_gen: 0,
            #[cfg(feature = "pi-inheritance")]
            effective_priority: 128,
            #[cfg(feature = "pi-inheritance")]
            donated_by: None,
            #[cfg(feature = "pi-inheritance")]
            pi_donated_to: None,
            ready_pri: 0,
            prev_ready: None,
            next_ready: None,
            prev_blocked: None,
            next_blocked: None,
            blocked_on: None,
            ipc_buffer: None,
            bound_notification: None,
            ipc_notified: false,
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
            switch_out: None,
            switch_epoch: 0,
            users: 0,
            deferred_wake: false,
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
        self.vspace_generation = crate::mm::vmm::vspace_generation_of(vspace);
        self.state = ThreadState::Ready;
    }

    /// Configure this TCB for user-mode execution.
    pub fn configure_user(
        &mut self,
        entry: u64,
        stack_top: u64,
        vspace: PhysAddr,
        initial_rdi: u64,
    ) {
        self.context = CpuContext::new_user(entry, stack_top, initial_rdi);
        self.vspace_root = vspace;
        self.vspace_generation = crate::mm::vmm::vspace_generation_of(vspace);
        self.state = ThreadState::Ready;
    }

    /// Set the thread's CSpace root capability.
    ///
    /// A root swap invalidates the derived IoPort ranges: they are minted
    /// only from the current root's grants (`recompute_ioport_ranges` /
    /// the grant writer), so a same-generation root change must not let
    /// the old root's ranges ride along (R-CLASS-REV-1-1).
    pub fn set_cspace(&mut self, cap: Capability) {
        if self.cspace_root.as_ref().map(|old| old.object_handle()) != Some(cap.object_handle()) {
            self.allowed_io_ranges = [None; MAX_IO_RANGES];
        }
        self.cspace_root = Some(cap);
    }

    /// Store an IPC payload for deferred receive completion.
    pub fn set_pending_ipc(&mut self, pending: PendingIpc) {
        self.pending_ipc = Some(pending);
    }

    /// Take and clear a pending IPC payload.
    pub fn take_pending_ipc(&mut self) -> Option<PendingIpc> {
        self.pending_ipc.take()
    }

    /// Set the user bootstrap argument 0.
    pub fn set_user_arg0(&mut self, value: u64) {
        self.user_arg0 = value;
    }

    /// Set the fault handler endpoint capability.
    pub fn set_fault_handler(&mut self, cap: Capability) {
        self.fault_handler = Some(cap);
    }

    #[inline]
    pub fn identity(&self, index: usize) -> TcbIdentity {
        TcbIdentity::new(index, self.generation)
    }

    pub fn is_logically_waiting_in(&self, expected: ThreadState) -> bool {
        super::lifetime::is_logically_waiting_in(
            self.state,
            self.active_on_cpu,
            self.switch_out,
            expected,
        )
    }

    pub fn set_ipc_wait_state(&mut self, next: ThreadState) -> bool {
        super::lifetime::set_ipc_wait_state(&mut self.state, &mut self.switch_out, next)
    }

    /// Set a reply target together with the generation observed at that
    /// instant. Callers must hold this TCB's lock.
    pub fn set_reply_target(&mut self, idx: usize, generation: u64) {
        self.reply_thread = Some(idx);
        self.reply_generation = generation;
    }

    /// Consume the reply target only if it still names `expected`.
    pub fn take_reply_target(&mut self, expected: TcbIdentity) -> Option<usize> {
        if self.reply_thread == Some(expected.index) && self.reply_generation == expected.generation
        {
            self.reply_thread = None;
            self.reply_generation = 0;
            Some(expected.index)
        } else {
            None
        }
    }

    pub fn clear_reply_target(&mut self) {
        self.reply_thread = None;
        self.reply_generation = 0;
    }

    /// Consume any recorded reply target with its captured generation.
    pub fn take_reply_target_any(&mut self) -> Option<TcbIdentity> {
        let index = self.reply_thread.take()?;
        let generation = self.reply_generation;
        self.reply_generation = 0;
        Some(TcbIdentity::new(index, generation))
    }

    #[inline]
    pub fn reply_target_is(&self, expected: TcbIdentity) -> bool {
        self.reply_thread == Some(expected.index) && self.reply_generation == expected.generation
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
