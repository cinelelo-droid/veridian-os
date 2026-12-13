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

// User CSpace layout expectations
pub const CHILD_CSPACE_SELF_SLOT: u64 = 0;
pub const CHILD_CSPACE_REGISTRY_SLOT: u64 = 1;
pub const CHILD_CSPACE_SCRATCH_FRAME_SLOT: u64 = 2;
pub const CHILD_CSPACE_SELF_ENDPOINT_SLOT: u64 = 3;
/// Send-only (WRITE|GRANT) mint of the self endpoint, provisioned by the
/// loader for registration with the naming server (wave47 lane7 badge/
/// identity sweep). Lookup clients inherit exactly this cap: they can
/// send to the service and re-delegate the send right, but cannot
/// receive on the service endpoint, steal its requests, or impersonate
/// it. The full RW self endpoint (slot 3, no GRANT) never leaves the
/// owning agent.
pub const CHILD_CSPACE_SELF_ENDPOINT_SEND_SLOT: u64 = 4;
/// Slot where the broker-minted VirtioDevice capability lands in the
/// ring-3 virtio-blk driver's CSpace (G3 contract).
pub const CHILD_CSPACE_VIRTIO_DEVICE_SLOT: u64 = 320;
pub const CHILD_CSPACE_LLM_WORKER_TCB_BASE_SLOT: u64 = 256;
pub const CHILD_CSPACE_LLM_WORKER_START_NOTIF_BASE_SLOT: u64 = 272;
pub const CHILD_CSPACE_LLM_WORKER_DONE_NOTIF_SLOT: u64 = 288;
/// Dedicated cspace root for each LLM worker, minted READ-only into the
/// parent agent so it can pass the root to `tcb_configure` without the
/// worker inheriting the agent's full cspace (wave47 lane7). Worker-local
/// authority is exactly start-notification READ + done-notification WRITE.
pub const CHILD_CSPACE_LLM_WORKER_CSPACE_ROOT_BASE_SLOT: u64 = 304;
pub const LLM_WORKER_START_NOTIF_LOCAL_SLOT: u64 = 1;
pub const LLM_WORKER_DONE_NOTIF_LOCAL_SLOT: u64 = 2;
pub const LLM_WORKER_COUNT: usize = 3;

/// Core object types.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum CapType {
    Null = 0,
    Untyped = 1,
    CNode = 2,
    Tcb = 3,
    Endpoint = 4,
    Notification = 5,
    Frame = 6,
    Pml4 = 7,
    Pdpt = 8,
    Pd = 9,
    Pt = 10,
    IoMem = 11,
    SharedFrame = 12,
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

    pub fn one_word(word0: u64, label: u64) -> Self {
        let mut msg = Self::empty();
        msg.words[0] = word0;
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
    AGENT_HEAP_BASE, AGENT_MEM_UNTYPED_SLOTS, LLM_HEAP_SIZE, LLM_WORKER_STACK_BASE,
    LLM_WORKER_STACK_SIZE, LLM_WORKER_STACK_STRIDE, VISION_HEAP_SIZE,
};
