//! IPC and Capability Types for VeridianOS Userland

/// Access rights that can be held on a capability.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
pub struct CapRights(pub u32);

impl CapRights {
    pub const NONE: Self = Self(0);
    pub const READ: Self = Self(1 << 0);
    pub const WRITE: Self = Self(1 << 1);
    pub const EXECUTE: Self = Self(1 << 2);
    pub const ALL: Self = Self(0x1F);
    pub const GRANT: Self = Self(1 << 3);
    pub const REVOKE: Self = Self(1 << 4);
    pub const RW: Self = Self(Self::READ.0 | Self::WRITE.0);
}

// User CSpace layout expectations — single source of truth in
// veridian-shared::slot_layout (F1, PLAN-PHASE8 8.5). Re-exported here so
// every existing `libveridian::types::CHILD_CSPACE_*` import keeps working.
pub use veridian_shared::slot_layout::{
    CHILD_CSPACE_BLK_PROVIDER_SLOT, CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT,
    CHILD_CSPACE_LLM_WORKER_DONE_SIGNAL_BASE_SLOT, CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT,
    CHILD_CSPACE_LLM_WORKER_TCB_BASE_SLOT, CHILD_CSPACE_MBX_FRAME_SLOT,
    CHILD_CSPACE_MBX_REQ_ACK_NOTIF_SLOT, CHILD_CSPACE_MBX_REQ_NOTIF_SLOT,
    CHILD_CSPACE_MBX_RSP_NOTIF_SLOT, CHILD_CSPACE_READY_NOTIF_SLOT, CHILD_CSPACE_REGISTRY_SLOT,
    CHILD_CSPACE_SCRATCH_FRAME_SLOT, CHILD_CSPACE_SELF_ENDPOINT_SLOT, CHILD_CSPACE_SELF_SLOT,
    CHILD_CSPACE_VIRTIO_CLIENT_ENDPOINT_SLOT, CHILD_CSPACE_VIRTIO_DEVICE_SLOT,
    CHILD_CSPACE_VIRTIO_PROVIDER_TCB_SLOT, VFS_MBX_CHILD_VADDR,
};
pub const LLM_WORKER_COUNT: usize = 3;

/// F-LO-1-8: the registry's liveness-probe slot — a scratch TCB init
/// mints into the registry agent's cspace (WRITE|REVOKE) so its
/// dead-holder sweep can `SYS_TCB_BIND_THREAD` each row's owner tid:
/// the bind fails iff the tid has no live thread. Not in
/// `slot_layout` — that layout is the shared frozen wire; this slot is
/// a libveridian-local contract between init's spawn_agent and the
/// registry agent. Slot 11 is the first slot past the named
/// CHILD_CSPACE band (0-10) that no spawn_agent profile mints.
pub const REGISTRY_PROBE_TCB_SLOT: u64 = 11;

/// Llm domain's staged-weights descriptor page (F-LLM-1-1/5): the
/// loader maps one page here unconditionally for `AgentKind::Llm`,
/// carrying `{u64 magic, u64 staged_len}` — a zero `staged_len` (or a
/// foreign magic) means no safetensors payload was staged, so the
/// domain refuses the parse instead of faulting on a probe of a
/// contractually-optional mapping. Sits one page below the
/// `0x6000…` weight-payload band, always mapped even when the
/// initramfs carried no `dummy.safetensors`.
pub const LLM_WEIGHTS_INFO_VADDR: u64 = 0x5FFF_FFFF_F000;
/// The descriptor's `magic` word — "WGTINFO1" little-endian.
pub const LLM_WEIGHTS_INFO_MAGIC: u64 = u64::from_le_bytes(*b"WGTINFO1");

/// Core object types — discriminants mirror kernel `CapType`
/// (kernel/src/cap/capability.rs) / `CAP_TYPE_*` in
/// `shared/src/syscall_abi.rs`. Phase 22.2 realignment: the previous
/// enum had CNode/Tcb swapped and phantom Pml4/Pdpt/Pd/Pt variants that
/// collided with the real IoPort/Interrupt/Policy discriminants.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum CapType {
    Null = 0,
    Untyped = 1,
    Tcb = 2,
    CNode = 3,
    Endpoint = 4,
    Notification = 5,
    VSpace = 6,
    Frame = 7,
    IoPort = 8,
    Interrupt = 9,
    Policy = 10,
    IoMem = 11,
    SharedFrame = 12,
    VirtioDevice = 13,
    Vm = 14,
    Vcpu = 15,
    GuestMemory = 16,
    DmaDomain = 17,
    /// R0.8 (Phase 24.2): kernel-issued grant of a non-device class —
    /// `object_ref` packs the `AUTHORITY_GRANT_*` class. Non-retypeable,
    /// non-delegable; issued only by `SYS_DEVICE_CLAIM`.
    Authority = 18,
}

/// Userland representation of a Capability.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Capability {
    pub cap_type: CapType,
    pub object_ref: u64,
    pub rights: CapRights,
    pub badge: u64,
}

/// IPC message metadata.
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct MessageInfo {
    pub label: u64,
    pub length: usize,
    pub extra_caps: usize,
}

impl MessageInfo {
    pub const fn empty() -> Self {
        Self {
            label: 0,
            length: 0,
            extra_caps: 0,
        }
    }
}

pub const MAX_EXTRA_CAPS: usize = 3;

/// IPC message data (matching kernel layout).
#[derive(Debug, Clone)]
#[repr(C)]
pub struct MessageRegisters {
    pub info: MessageInfo,
    pub words: [u64; 8],
    pub badge: u64,
    /// Caps the sender delegates alongside the words. Only
    /// `cap.object_ref` marshals over the wire: the kernel resolves
    /// the cptr in the sender's CSpace and mints the delivered copy
    /// itself (narrowed for reply legs). `cap_type`, `rights`, and
    /// `badge` are construction-side metadata that never reach the
    /// peer — declaring rights here asserts nothing; the delivered
    /// cap carries the resident slot's authority as the kernel
    /// narrows it (a-ulib-corr, F-ULIB-1-8).
    pub cap_transfer: [Option<Capability>; MAX_EXTRA_CAPS],
}

impl MessageRegisters {
    pub const fn empty() -> Self {
        Self {
            info: MessageInfo::empty(),
            words: [0; 8],
            badge: 0,
            cap_transfer: [None, None, None],
        }
    }

    pub const fn new() -> Self {
        Self::empty()
    }

    /// Build a one-word message. Argument order matches the kernel
    /// `MessageRegisters::one_word(label, word)` in
    /// `kernel/src/ipc/message.rs` (a-ulib-corr, F-ULIB-1-8).
    pub fn one_word(label: u64, word: u64) -> Self {
        let mut msg = Self::empty();
        msg.words[0] = word;
        msg.info.label = label;
        msg.info.length = 1;
        msg
    }
}

/// Buffer used to receive IPC output.
#[derive(Debug, Clone)]
#[repr(C)]
pub struct RecvOutput {
    pub sender_tid: u64,
    pub label: u64,
    pub length: u64,
    pub badge: u64,
    pub words: [u64; 8],
    pub extra_caps_count: u64,
    pub cap_slots: [u64; MAX_EXTRA_CAPS],
}

impl RecvOutput {
    pub const fn new() -> Self {
        Self {
            sender_tid: 0,
            label: 0,
            length: 0,
            badge: 0,
            words: [0; 8],
            extra_caps_count: 0,
            cap_slots: [0; MAX_EXTRA_CAPS],
        }
    }
}

pub use veridian_shared::syscall_abi::{
    AGENT_HEAP_BASE, AGENT_MEM_POOL_BYTES, AGENT_MEM_SLOT_BYTES, AGENT_MEM_UNTYPED_SLOTS,
    ASSISTANT_WEIGHT_BASE, ASSISTANT_WEIGHT_BYTES, LLM_HEAP_SIZE, LLM_WORKER_STACK_BASE,
    LLM_WORKER_STACK_SIZE, LLM_WORKER_STACK_STRIDE, VISION_HEAP_SIZE,
};
