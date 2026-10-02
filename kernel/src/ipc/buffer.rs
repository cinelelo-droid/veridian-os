//! IPC-FASE1 — per-TCB IPC buffer (`IpcBufferAbi`, `SYS_TCB_SET_IPC_BUFFER`).
//!
//! The kernel reads and writes the buffer ONLY through the bound frame's
//! physical address via the direct map — the recorded user vaddr is
//! never dereferenced — which makes the delivery-output write infallible
//! by construction: the binding itself pins the frame for the binding's
//! lifetime (`any_ipc_buffer_binding` scans THREADS on the reclaim
//! path), so the direct-map page is always present and writable.

use crate::mm::address::PhysAddr;
use veridian_shared::syscall_abi::{IpcBufferAbi, IPC_MAX_EXTRA_CAPS};

/// A TCB's bound IPC buffer: the frame object identity (the reclaim
/// scan's pin key), its physical base (the only access path), and the
/// recorded — never dereferenced — user vaddr.
#[derive(Debug, Clone, Copy)]
pub struct IpcBufferBinding {
    /// `FrameObject` id (object_ref) the buffer was bound from — stable
    /// for the binding's lifetime because the pin below forbids the
    /// object's free/recycle.
    pub frame_ref: u64,
    /// Physical base of the bound frame — the kernel's only access path.
    pub phys: PhysAddr,
    /// User virtual address the target maps the buffer at — a recorded
    /// hint for userland only; the kernel never reads or writes it.
    pub user_vaddr: u64,
}

/// The declared receive window decoded from a receiver's buffer — the
/// only buffer fields the kernel consults to place transferred caps.
#[derive(Debug, Clone, Copy, Default)]
pub struct IpcRecvWindow {
    /// CPtr (resolved in the receiver's root CSpace) of the destination
    /// CNode — the `SYS_CNODE_COPY` destination discipline.
    pub dest_cnode_cptr: u64,
    /// First slot index inside the destination CNode.
    pub first_slot: u64,
    /// Declared capacity in slots (`<= IPC_MAX_EXTRA_CAPS`); 0 = no
    /// window declared — every cap-carrying sender is refused.
    pub slot_count: u64,
}

/// IPC-FASE1 host-harness seam: the direct-map translation cannot
/// round-trip on the host — a test buffer's heap pointer can never
/// equal `phys + DIRECT_MAP_OFFSET` (the real offset is non-canonical
/// there). Under `cfg(test)` — compiled only by the mounted host suite,
/// absent from every kernel build — a lock-free phys→pointer registry
/// stands in for the direct map so the read/write helpers run the SAME
/// production body (volatile field access through `buffer_ptr`), and no
/// mutex key pollutes the lock-order monitor.
#[cfg(test)]
static TEST_IPC_BUFFER_PHYS: [core::sync::atomic::AtomicU64; 16] =
    [const { core::sync::atomic::AtomicU64::new(u64::MAX) }; 16];
#[cfg(test)]
static TEST_IPC_BUFFER_PTR: [core::sync::atomic::AtomicUsize; 16] =
    [const { core::sync::atomic::AtomicUsize::new(0) }; 16];

/// Register a test buffer's real host address under a synthetic phys
/// value the binding will carry.
#[cfg(test)]
pub fn test_register_ipc_buffer(phys: u64, ptr: *const IpcBufferAbi) {
    use core::sync::atomic::Ordering::Relaxed;
    for (i, slot) in TEST_IPC_BUFFER_PHYS.iter().enumerate() {
        if slot.load(Relaxed) == u64::MAX || slot.load(Relaxed) == phys {
            TEST_IPC_BUFFER_PTR[i].store(ptr as usize, Relaxed);
            slot.store(phys, Relaxed);
            return;
        }
    }
}

/// Drop every registered phys→pointer pair between tests.
#[cfg(test)]
pub fn test_clear_ipc_buffers() {
    use core::sync::atomic::Ordering::Relaxed;
    for (i, slot) in TEST_IPC_BUFFER_PHYS.iter().enumerate() {
        slot.store(u64::MAX, Relaxed);
        TEST_IPC_BUFFER_PTR[i].store(0, Relaxed);
    }
}

#[inline]
fn buffer_ptr(phys: PhysAddr) -> *const IpcBufferAbi {
    #[cfg(test)]
    {
        use core::sync::atomic::Ordering::Relaxed;
        for (i, slot) in TEST_IPC_BUFFER_PHYS.iter().enumerate() {
            if slot.load(Relaxed) == phys.as_u64() {
                return TEST_IPC_BUFFER_PTR[i].load(Relaxed) as *const IpcBufferAbi;
            }
        }
    }
    // A bound frame is always inside the direct-map span (the bind door
    // verifies a page-sized live frame object), so `to_virt` cannot
    // escape the canonical range here.
    phys.to_virt().as_u64() as *const IpcBufferAbi
}

/// Read the declared receive window — three fields, one hold's worth of
/// context (the caller runs this inside the same `CAP_SPACE` acquisition
/// the deposit commit takes, per the Fase-1 revalidation rule).
pub fn read_recv_window(phys: PhysAddr) -> IpcRecvWindow {
    let p = buffer_ptr(phys);
    // SAFETY: `p` names the IPC buffer page mapped by `buffer_ptr` above.
    unsafe {
        IpcRecvWindow {
            dest_cnode_cptr: core::ptr::read_volatile(core::ptr::addr_of!(
                (*p).recv_dest_cnode
            )),
            first_slot: core::ptr::read_volatile(core::ptr::addr_of!(
                (*p).recv_first_slot
            )),
            slot_count: core::ptr::read_volatile(core::ptr::addr_of!(
                (*p).recv_slot_count
            )),
        }
    }
}

/// Read the buffered send envelope's cap CPtrs (`R9` remains the count).
pub fn read_send_cptrs(phys: PhysAddr, count: usize) -> [u64; IPC_MAX_EXTRA_CAPS] {
    let p = buffer_ptr(phys);
    let mut out = [0u64; IPC_MAX_EXTRA_CAPS];
    for (i, slot) in out.iter_mut().enumerate() {
        if i < count.min(IPC_MAX_EXTRA_CAPS) {
            // SAFETY: `p` names the IPC buffer page mapped by `buffer_ptr` above.
            *slot = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*p).send_cptrs[i])) };
        }
    }
    out
}

/// Read the buffered send envelope's extra words (`R10` remains the
/// count; `send_words[0]` is message word1).
pub fn read_send_words(phys: PhysAddr, extra_words: usize) -> [u64; 7] {
    let p = buffer_ptr(phys);
    let mut out = [0u64; 7];
    for (i, slot) in out.iter_mut().enumerate() {
        if i < extra_words.min(7) {
            // SAFETY: `p` names the IPC buffer page mapped by `buffer_ptr` above.
            *slot = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*p).send_words[i])) };
        }
    }
    out
}

/// Write the delivery output block — the `RecvOutput` shape carried by
/// phys. Infallible: the bound frame stays pinned, so the direct-map
/// page cannot vanish under the write.
#[allow(clippy::too_many_arguments)]
pub fn write_output(
    phys: PhysAddr,
    sender_tid: u64,
    badge: u64,
    label: u64,
    length: u64,
    words: &[u64; 8],
    extra_caps_count: u64,
    cap_slots: &[u64; IPC_MAX_EXTRA_CAPS],
) {
    let p = buffer_ptr(phys) as *mut IpcBufferAbi;
    // SAFETY: `p` names the IPC buffer page mapped by `buffer_ptr` above.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*p).out_sender_tid), sender_tid);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*p).out_badge), badge);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*p).out_label), label);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*p).out_length), length);
        for (i, w) in words.iter().enumerate() {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*p).out_words[i]), *w);
        }
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*p).out_extra_caps_count),
            extra_caps_count,
        );
        for (i, s) in cap_slots.iter().enumerate() {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*p).out_cap_slots[i]), *s);
        }
    }
}

/// Zero the whole structure at bind — a fresh buffer starts with no
/// declared window and no stale envelope/output bytes.
pub fn zero_buffer(phys: PhysAddr) {
    let p = buffer_ptr(phys) as *mut IpcBufferAbi;
    // SAFETY: `p` names the IPC buffer page mapped by `buffer_ptr` above.
    unsafe {
        core::ptr::write_bytes(p as *mut u8, 0, core::mem::size_of::<IpcBufferAbi>())
    };
}
