//! # Kernel ↔ ring-3 exec mailbox page (lane-05 round-2)
//!
//! One shared physical page the `gcp-serial` COM2 bridge uses to hand
//! `EXEC_COMMAND` work to the agent thread inside init: the kernel
//! cannot IPC-spawn a component, so it pushes a whitelisted spawn
//! request here and the agent pushes the completion back. The page is
//! allocated at boot exactly like the telemetry page
//! (`syscall/telemetry.rs`) and `mm::vmm::create_new_vspace` maps it
//! user-RW at `GCP_EXEC_USER_VA` into every new VSpace when this
//! module reports a non-zero physical frame — in builds without
//! `gcp-exec` the static stays `0`, nothing is mapped, and the
//! agent's map-probe parks it.
//!
//! The kernel side is the single producer of `requests` and the single
//! consumer of `results`. Access goes through the direct map
//! (`phys + DIRECT_MAP_OFFSET`); the pump may run with IRQs pending so
//! every helper is re-entrant under the caller's `IrqMutex`.

#![allow(dead_code)]

/// Physical frame for the VMM mapping arm — `0` means "do not map".
/// Always defined so `create_new_vspace` compiles in every feature
/// combination; the real static lives in `imp` when `gcp-exec` is on.
#[cfg(not(feature = "gcp-exec"))]
pub const fn phys_frame() -> u64 {
    0
}

#[cfg(feature = "gcp-exec")]
mod imp {
    use core::sync::atomic::{AtomicU64, Ordering};
    use veridian_shared::gcp_exec::{
        GcpExecMailbox, GcpExecRequest, GcpExecResult, GcpPushRequest, GcpPushResult,
        GCP_EXEC_MAGIC, GCP_EXEC_REQ_SLOTS, GCP_EXEC_RES_SLOTS, GCP_PUSH_REQ_SLOTS,
        GCP_PUSH_RES_SLOTS,
    };

    /// Physical frame backing the shared mailbox page; `0` until `init`
    /// runs (which only happens under `feature = "gcp-serial"`).
    static GCP_EXEC_PHYS_FRAME: AtomicU64 = AtomicU64::new(0);

    /// Physical frame for the VMM mapping arm — `0` means "do not map".
    pub fn phys_frame() -> u64 {
        GCP_EXEC_PHYS_FRAME.load(Ordering::Acquire)
    }

    /// Kernel-virtual mailbox pointer (direct map), or `None` when the
    /// page was never allocated.
    fn mailbox() -> Option<*mut GcpExecMailbox> {
        let phys = phys_frame();
        if phys == 0 {
            return None;
        }
        Some((phys + crate::mm::address::DIRECT_MAP_OFFSET) as *mut GcpExecMailbox)
    }

    /// Allocates the backing frame and publishes `GCP_EXEC_MAGIC`.
    /// Called once from `main` right after `init_telemetry_page`, while
    /// PMM and the direct map are up and before any user VSpace exists —
    /// the VMM arm then maps the page into every VSpace created
    /// afterwards.
    #[cfg(feature = "gcp-serial")]
    pub fn init() {
        let Some(frame) = crate::mm::pmm::PMM.lock().allocate(0) else {
            crate::serial_println!("[GCP-MBOX] FAIL: PMM out of frames — exec mailbox absent");
            return;
        };
        let ptr = (frame.as_u64() + crate::mm::address::DIRECT_MAP_OFFSET) as *mut GcpExecMailbox;
        unsafe {
            // Zero the whole page first so no stale index/byte can be
            // read as a live request or result before the rings arm.
            core::ptr::write_bytes(ptr as *mut u8, 0, 4096);
            (*ptr).req_write.store(0, Ordering::Relaxed);
            (*ptr).req_read.store(0, Ordering::Relaxed);
            (*ptr).res_write.store(0, Ordering::Relaxed);
            (*ptr).res_read.store(0, Ordering::Relaxed);
            (*ptr).agent_ready.store(0, Ordering::Relaxed);
            (*ptr).push_req_write.store(0, Ordering::Relaxed);
            (*ptr).push_req_read.store(0, Ordering::Relaxed);
            (*ptr).push_res_write.store(0, Ordering::Relaxed);
            (*ptr).push_res_read.store(0, Ordering::Relaxed);
            // Publish the frame THEN the magic: the magic store is the
            // release edge that makes the zeroed rings observable.
            GCP_EXEC_PHYS_FRAME.store(frame.as_u64(), Ordering::Release);
            (*ptr).magic.store(GCP_EXEC_MAGIC, Ordering::Release);
        }
        crate::serial_println!(
            "[GCP-MBOX] exec mailbox page at phys {:#x} (user va {:#x})",
            frame.as_u64(),
            veridian_shared::gcp_exec::GCP_EXEC_USER_VA
        );
    }

    /// Pushes one spawn request to the agent. Returns `false` when the
    /// mailbox is absent or the ring is full — callers then answer the
    /// peer with a typed refusal instead of queueing nothing.
    pub fn push_request(request: &GcpExecRequest) -> bool {
        let Some(mbox) = mailbox() else { return false };
        unsafe {
            let write = (*mbox).req_write.load(Ordering::Relaxed);
            let read = (*mbox).req_read.load(Ordering::Acquire);
            if write.wrapping_sub(read) as usize >= GCP_EXEC_REQ_SLOTS {
                return false; // full — the agent is wedged; fail closed
            }
            let slot = (write as usize) % GCP_EXEC_REQ_SLOTS;
            core::ptr::write_volatile(&raw mut (*mbox).requests[slot], *request);
            (*mbox)
                .req_write
                .store(write.wrapping_add(1), Ordering::Release);
            true
        }
    }

    /// Whether the agent has entered its service loop — picks which
    /// in-flight bound the bridge applies.
    pub fn agent_ready() -> bool {
        let Some(mbox) = mailbox() else { return false };
        unsafe { (*mbox).agent_ready.load(Ordering::Acquire) != 0 }
    }

    /// Pops the next agent completion. Untrusted: callers validate
    /// fields (status/errno/exit_code interlocks) before encoding a
    /// wire result.
    pub fn pop_result() -> Option<GcpExecResult> {
        let mbox = mailbox()?;
        unsafe {
            let read = (*mbox).res_read.load(Ordering::Relaxed);
            let write = (*mbox).res_write.load(Ordering::Acquire);
            if read == write {
                return None;
            }
            let slot = (read as usize) % GCP_EXEC_RES_SLOTS;
            let result = core::ptr::read_volatile(&raw const (*mbox).results[slot]);
            (*mbox)
                .res_read
                .store(read.wrapping_add(1), Ordering::Release);
            Some(result)
        }
    }

    /// Lane-05 round-4: pushes one `FILE_PUSH` chunk request to the
    /// agent. Returns `false` when the mailbox is absent or the single
    /// request slot is occupied — the caller then answers the peer
    /// with a typed `DENIED` result instead of queueing nothing.
    pub fn push_push_request(request: &GcpPushRequest) -> bool {
        let Some(mbox) = mailbox() else { return false };
        unsafe {
            let write = (*mbox).push_req_write.load(Ordering::Relaxed);
            let read = (*mbox).push_req_read.load(Ordering::Acquire);
            if write.wrapping_sub(read) as usize >= GCP_PUSH_REQ_SLOTS {
                return false; // occupied — fail closed
            }
            let slot = (write as usize) % GCP_PUSH_REQ_SLOTS;
            core::ptr::write_volatile(&raw mut (*mbox).push_requests[slot], *request);
            (*mbox)
                .push_req_write
                .store(write.wrapping_add(1), Ordering::Release);
            true
        }
    }

    /// Pops the next agent `FILE_PUSH` completion. Untrusted: callers
    /// validate status/errno interlocks before encoding a wire result.
    pub fn pop_push_result() -> Option<GcpPushResult> {
        let mbox = mailbox()?;
        unsafe {
            let read = (*mbox).push_res_read.load(Ordering::Relaxed);
            let write = (*mbox).push_res_write.load(Ordering::Acquire);
            if read == write {
                return None;
            }
            let slot = (read as usize) % GCP_PUSH_RES_SLOTS;
            let result = core::ptr::read_volatile(&raw const (*mbox).push_results[slot]);
            (*mbox)
                .push_res_read
                .store(read.wrapping_add(1), Ordering::Release);
            Some(result)
        }
    }
}

#[cfg(feature = "gcp-exec")]
pub use imp::*;
