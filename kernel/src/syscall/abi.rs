//! Kernel syscall ABI — the component ABI dispatch surface.
//!
//! **UNSTABLE (ARCH-DECISION-2 §5):** this ABI is explicitly unstable; no
//! stability promise before Phase 8/9. It is designed for three consumers
//! (VMM, native drivers, native apps). INV-POSIX (§4): POSIX verbs live
//! only in user-space libraries — enforced by the `abi_gates` host tests.
//! Components are spawned by `consume()` at boot, never by a syscall
//! (there is no SYS_SPAWN). The user-space contract twin is
//! `shared/src/syscall_abi.rs` — the drift gate keeps both in sync.

use spin::Mutex;

use crate::syscall::irq_registry::{
    BoundInterrupt, IRQ_REGISTRY_SLOTS, release_for_thread as release_registry_for_thread,
};

/// System Call Numbers
pub const SYS_YIELD: u64 = 0;
pub const SYS_SEND: u64 = 1;
pub const SYS_RECV: u64 = 2;
pub const SYS_RETYPE: u64 = 3;
pub const SYS_PRINT: u64 = 4; // Temporary for testing
pub const SYS_THREAD_ID: u64 = 5;
pub const SYS_THREAD_ARG0: u64 = 6;
pub const SYS_CNODE_COPY: u64 = 7;
pub const SYS_FRAME_MAP: u64 = 8;
pub const SYS_FRAME_UNMAP: u64 = 9;
pub const SYS_FRAME_PROTECT: u64 = 10;
pub const SYS_CSPACE_ROOT_RADIX: u64 = 11;
pub const SYS_TCB_BIND_CURRENT: u64 = 12;
pub const SYS_TCB_SET_PRIORITY: u64 = 13;
pub const SYS_TCB_BIND_THREAD: u64 = 14;
pub const SYS_TCB_SUSPEND: u64 = 15;
pub const SYS_TCB_RESUME: u64 = 16;
/// RDI = tcb_cptr, RSI = entry, RDX = stack, R10 = vspace, R8 = cspace.
/// Lane 3 proc11 carriage extension: R9 = user arg-block ptr,
/// R12 = arg-block len. `(0, 0)` = no args (exact pre-extension
/// behavior); a non-zero pair is length-gated (1..=256) before
/// copy-in from the caller's address space, admitted by the full
/// spawn door-form, and stored in the target TCB at commit for
/// START delivery. Twin register map: `shared/src/syscall_abi.rs`.
pub const SYS_TCB_CONFIGURE: u64 = 17;
pub const SYS_TCB_START: u64 = 18;
pub const SYS_TCB_CREATE: u64 = 19;
pub const SYS_TCB_DELETE: u64 = 20;
pub const SYS_CNODE_MINT: u64 = 21;
pub const SYS_CNODE_MOVE: u64 = 22;
pub const SYS_CNODE_REVOKE: u64 = 23;
pub const SYS_SIGNAL: u64 = 24;
pub const SYS_WAIT: u64 = 25;
pub const SYS_TCB_SET_FAULT_HANDLER: u64 = 26;
pub const SYS_TCB_FAULT_REPLY: u64 = 27;
pub const SYS_TCB_FAULT_GET_SNAPSHOT: u64 = 28;
pub const SYS_VSPACE_CREATE: u64 = 29;
pub const SYS_VSPACE_MAP_FRAME: u64 = 30;
pub const SYS_IOPORT_ENABLE: u64 = 31;
pub const SYS_INTERRUPT_BIND: u64 = 32;
pub const SYS_CALL: u64 = 33;
pub const SYS_REPLY_RECV: u64 = 34;
pub const SYS_POLICY_INJECT: u64 = 35;
pub const SYS_IRQ_ACK: u64 = 36;
pub const SYS_TCB_MIGRATE: u64 = 37;
pub const SYS_SET_AFFINITY: u64 = 38;
pub const SYS_VSPACE_MAP_ANON: u64 = 39;
pub const SYS_VIRTIO_SETUP_QUEUE: u64 = 40;
pub const SYS_VIRTIO_NOTIFY: u64 = 41;
pub const SYS_VIRTIO_READ_ISR: u64 = 42;
pub const SYS_VIRTIO_GET_STATUS: u64 = 43;
pub const SYS_VIRTIO_SET_STATUS: u64 = 44;
pub const SYS_VIRTIO_DMA_MAP: u64 = 45;
pub const SYS_VIRTIO_DMA_UNMAP: u64 = 46;
pub const SYS_VIRTIO_BIND: u64 = 47;
pub const SYS_VIRTIO_ROUNDTRIP_RESULT: u64 = 48;
/// A3 (PLAN-PHASE7 7.3): self process exit. Never returns to ring 3 on
/// success — the caller is switched out permanently and the teardown
/// (CSpace here, VSpace + TCB via the post-switch reaper) completes in
/// another context. No POSIX semantics: this is capability-model exit.
pub const SYS_PROCESS_EXIT: u64 = 49;
/// D-door (Lane 3, Wave 3): wait for a deceased thread's exit notice.
/// RDI = TCB CPtr naming the deceased (READ right required; the binding is
/// read stale-tolerant so a reaped incarnation's staged death stays
/// claimable). Parks the caller on the notice via the reply-target
/// machinery; returns the status word in RAX, or u64::MAX when unresolvable
/// (bad cap, unknown target, no rendezvous yet, already claimed).
pub const SYS_EXIT_WAIT: u64 = 50;

// ── C1/C3 (PLAN-PHASE7 7.4): typed IPC errors ──────────────────────────
//
// Distinct from u64::MAX (generic error) so callers can distinguish the
// failure class. R15 carries the caller-supplied IPC timeout in
// MICROSECONDS on the blocking IPC syscalls (SEND / RECV / CALL /
// REPLY_RECV); 0 (the pre-C1 default) blocks forever. The deadline lives
// in the owning core's local-tick domain (microseconds).
pub const SYS_ERR_IPC_TIMEOUT: u64 = u64::MAX - 1;
/// C3 copyout-after-commit contract: the receiver's output buffer rejected
/// the copy AFTER the message (and any deposited caps) committed. The
/// message is lost; deposited caps REMAIN in the receiver's CSpace (the
/// transfer already committed — rollback is not attempted); the receiver
/// gets this typed error instead of a silent drop.
pub const SYS_ERR_IPC_COPYOUT: u64 = u64::MAX - 2;

pub(crate) const FRAME_MAP_WRITE: u64 = 1 << 0;
pub(crate) const FRAME_MAP_EXEC: u64 = 1 << 1;
pub(crate) const FRAME_MAP_WC: u64 = 1 << 2;
pub(crate) const FRAME_MAP_KNOWN_BITS: u64 = FRAME_MAP_WRITE | FRAME_MAP_EXEC | FRAME_MAP_WC;
pub(crate) const FAULT_REPLY_RESTART_AT: u64 = 2;
pub(crate) const FAULT_REPLY_PATCH_CONTEXT: u64 = 3;
pub(crate) const FAULT_PATCH_RIP: u64 = 1 << 0;
pub(crate) const FAULT_PATCH_RSP: u64 = 1 << 1;
pub(crate) const FAULT_PATCH_RFLAGS: u64 = 1 << 2;
pub(crate) const FAULT_PATCH_RAX: u64 = 1 << 3;
pub(crate) const FAULT_PATCH_KNOWN_BITS: u64 =
    FAULT_PATCH_RIP | FAULT_PATCH_RSP | FAULT_PATCH_RFLAGS | FAULT_PATCH_RAX;
pub(crate) const USER_RFLAGS_ALLOWED_BITS: u64 = (1 << 0)  // CF
    | (1 << 2) // PF
    | (1 << 4) // AF
    | (1 << 6) // ZF
    | (1 << 7) // SF
    | (1 << 8) // TF
    | (1 << 9) // IF
    | (1 << 10) // DF
    | (1 << 11) // OF
    | (1 << 16) // RF
    | (1 << 18) // AC
    | (1 << 21); // ID
pub(crate) const USER_RFLAGS_REQUIRED_BITS: u64 = (1 << 1) | (1 << 9); // bit1=1 and IF=1
pub(crate) const USER_CANONICAL_TOP: u64 = 0x0000_7FFF_FFFF_FFFF;
pub(crate) const FRAME_OBJECT_SIZE_BITS_4K: u8 = 12;

pub static BOUND_INTERRUPTS: Mutex<[Option<BoundInterrupt>; IRQ_REGISTRY_SLOTS]> =
    Mutex::new([None; IRQ_REGISTRY_SLOTS]);

/// Lane 7 Wave-6: release every IRQ binding owned by a dead thread.
///
/// Teardown-only entry point into the IRQ registry: the sole production
/// caller is the thread-death funnel (`delete_thread_identified_inner`),
/// which invokes it after the TCB slot is erased. There is no unbind
/// syscall and no rebind path. Returns the number of slots freed.
///
/// Lane 7 Wave-9: this thread-context lock takes the same IRQ-mask
/// discipline as the SYS_INTERRUPT_BIND arm; the registry is also locked
/// in IRQ context by `trigger_hardware_interrupt`, so holding it with
/// interrupts enabled can wedge uniprocessor if a timer IRQ lands inside.
pub fn release_interrupts_for_thread(thread_idx: usize, generation: u64) -> usize {
    crate::arch::x86_64::interrupts::without_interrupts(|| {
        release_registry_for_thread(&mut BOUND_INTERRUPTS.lock(), thread_idx, generation)
    })
}

/// Dispatches a system call.
///
/// Called from the assembly trampoline in `arch::x86_64::syscall`.
/// The syscall number is passed in RAX.
#[derive(Debug)]
#[repr(C)]
pub struct SyscallFrame {
    pub rax: u64,
    pub rdx: u64,
    pub rsi: u64,
    pub rdi: u64,
    pub rbx: u64,
    pub rbp: u64,
    pub r8: u64,
    pub r9: u64,
    pub r10: u64,
    pub r12: u64,
    pub r13: u64,
    pub r14: u64,
    pub r15: u64,
    pub user_rsp: u64,
    pub user_rflags: u64,
    pub user_rip: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct RecvOutput {
    pub(crate) sender_tid: u64,
    pub(crate) label: u64,
    pub(crate) length: u64,
    pub(crate) badge: u64,
    pub(crate) words: [u64; 8],
    /// Number of capabilities transferred with this message (0..3).
    pub(crate) extra_caps_count: u64,
    /// CPtr slots where transferred caps were deposited in receiver's CSpace.
    pub(crate) cap_slots: [u64; 3],
}
