//! # Kernel Object Types
//!
//! Defines all kernel-managed object types. Every object is accessed
//! exclusively through capabilities — there are no global handles.

use crate::cap::capability::CapType;
use crate::mm::address::PhysAddr;

/// Common header shared by all kernel objects.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct ObjectHeader {
    /// Type tag.
    pub object_type: CapType,
    /// Size of this object in bytes (log2).
    pub size_bits: u8,
    /// Unique object ID (for debugging and identification).
    pub id: u64,
}

/// Endpoint state for synchronous IPC.
#[allow(dead_code)]
#[derive(Debug)]
pub struct Endpoint {
    pub header: ObjectHeader,
    /// Queue of thread IDs waiting to send.
    pub send_queue: [u64; 16],
    /// Queue of thread IDs waiting to receive.
    pub recv_queue: [u64; 16],
}

#[allow(dead_code)]
impl Endpoint {
    pub fn new(id: u64) -> Self {
        Self {
            header: ObjectHeader {
                object_type: CapType::Endpoint,
                size_bits: 6, // 64 bytes base
                id,
            },
            send_queue: [0; 16],
            recv_queue: [0; 16],
        }
    }
}

/// Notification object for asynchronous signaling.
#[allow(dead_code)]
#[derive(Debug)]
pub struct Notification {
    pub header: ObjectHeader,
    /// Notification word — bitwise OR of all pending signals.
    pub word: u64,
    /// Queue of thread IDs waiting for notification.
    pub wait_queue: [u64; 16],
}

#[allow(dead_code)]
impl Notification {
    pub fn new(id: u64) -> Self {
        Self {
            header: ObjectHeader {
                object_type: CapType::Notification,
                size_bits: 6,
                id,
            },
            word: 0,
            wait_queue: [0; 16],
        }
    }

    /// Signal (set bits in the notification word).
    pub fn signal(&mut self, bits: u64) {
        self.word |= bits;
    }

    /// Poll (read and clear the notification word).
    pub fn poll(&mut self) -> u64 {
        let val = self.word;
        self.word = 0;
        val
    }
}

/// VSpace — a virtual address space (wrapper around page table root).
#[allow(dead_code)]
#[derive(Debug)]
pub struct VSpace {
    pub header: ObjectHeader,
    /// Physical address of the PML4 page table root.
    pub pml4_phys: PhysAddr,
}

#[allow(dead_code)]
impl VSpace {
    pub fn new(id: u64, pml4_phys: PhysAddr) -> Self {
        Self {
            header: ObjectHeader {
                object_type: CapType::VSpace,
                size_bits: 12, // One page for PML4
                id,
            },
            pml4_phys,
        }
    }
}

/// Frame — a physical memory frame mapped into a VSpace.
#[allow(dead_code)]
#[derive(Debug)]
pub struct FrameObject {
    pub header: ObjectHeader,
    /// Physical address of the frame.
    pub phys_addr: PhysAddr,
    /// Size of the frame (4 KiB or 2 MiB).
    pub frame_size: u64,
    /// Whether this frame is currently mapped.
    pub mapped: bool,
}

#[allow(dead_code)]
impl FrameObject {
    pub fn new(id: u64, phys_addr: PhysAddr, size_bits: u8) -> Option<Self> {
        if size_bits >= 64 {
            return None;
        }
        Some(Self {
            header: ObjectHeader {
                object_type: CapType::Frame,
                size_bits,
                id,
            },
            phys_addr,
            frame_size: 1u64 << size_bits,
            mapped: false,
        })
    }
}

/// Next object ID counter.
#[allow(dead_code)]
static NEXT_OBJECT_ID: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(1);

/// Generate a unique object ID.
#[allow(dead_code)]
pub fn next_object_id() -> u64 {
    NEXT_OBJECT_ID.fetch_add(1, core::sync::atomic::Ordering::Relaxed)
}
