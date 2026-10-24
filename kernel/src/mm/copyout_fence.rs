//! Hark F-2: foreign direct-map copy-out fence.
//!
//! `usercopy::copy_to_user_in_vspace` delivers IPC output into a *blocked*
//! receiver's VSpace by translating the receiver VA and then writing the
//! bytes through the kernel direct map (`phys + DIRECT_MAP_OFFSET`). The
//! VSpace walk pin (`vmm::pin_vspace_walk`) only keeps the page *tables*
//! alive (it is read by `claim_vspace_destroy` alone); it does not stop a
//! sibling thread of the receiver, running on another CPU, from clearing
//! the leaf (`SYS_FRAME_UNMAP`, `SYS_TCB_DELETE` → provisioned-stack
//! release, frame-cap revoke → `unmap_frame_translations`, ...) and
//! handing the frame straight back to the PMM between the translate and
//! the write. The write would then land in memory that belongs to
//! somebody else (a page table, a CNode, another process).
//!
//! The fence is a per-CPU seqcount. A copier opens a window *before* it
//! translates and closes it *after* the write; every leaf clear
//! (`PageTableManager::unmap_page`) waits, after the PTE store and before
//! returning the frame to its caller, for every window that was open on
//! the same VSpace root when it looked. Dekker-style argument (all fence
//! operations are SeqCst):
//!
//! ```text
//!   copier                          unmapper
//!   seq[cpu] += 1 (odd)  ─┐         PTE = 0
//!   fence(SeqCst)         │         fence(SeqCst)
//!   read PTE (translate)  │         read seq[cpu]
//!   write via direct map  │           odd && root matches → spin until it moves
//!   seq[cpu] += 1 (even) ─┘
//! ```
//!
//! Either the copier's fence precedes the unmapper's — then the unmapper
//! reads the odd sequence and waits until the write is done — or it
//! follows it, and then the copier's translate observes the cleared PTE
//! and fails closed (`UserCopyError::Unmapped`). No frame can be freed
//! while a translate that saw it is still writing.
//!
//! Lock discipline: the copier holds NO lock while its window is open
//! that the unmapper could need, and the window body is a bounded page
//! walk + memcpy with interrupts disabled — so the unmapper's spin is
//! bounded and cannot deadlock. In particular the fence is deliberately
//! not `PAGE_TABLE_EDIT_LOCK`: `unmap_page` holds that lock across the TLB
//! shootdown, whose completion runs `mark_inactive_threads_stale` (takes
//! every `THREADS[i]`), so the order PAGE_TABLE_EDIT_LOCK → THREADS is
//! established, while the IPC fast paths call the copier with the
//! receiver's `THREADS` lock held. Taking PAGE_TABLE_EDIT_LOCK in the
//! copier would close an AB-BA cycle.
//!
//! The module is dependency-free (core atomics only) so the host suite
//! (`kernel/tests/r01a-host`) mounts it verbatim and races it with real
//! threads.

use core::sync::atomic::{AtomicU64, Ordering, fence};

/// Number of per-CPU windows. Mirrors `mm::tlb::MAX_ONLINE_TLB_CPUS`
/// (tracked CPUs); a copier on an untracked CPU index is refused (fails
/// closed) rather than allowed to copy without a fence.
pub const COPYOUT_FENCE_SLOTS: usize = 4;

/// Per-CPU copy-out window table.
pub struct CopyoutFence {
    /// Odd while the CPU's window is open.
    seq: [AtomicU64; COPYOUT_FENCE_SLOTS],
    /// VSpace root (PML4 phys) the open window translates in.
    root: [AtomicU64; COPYOUT_FENCE_SLOTS],
}

impl CopyoutFence {
    pub const fn new() -> Self {
        Self {
            seq: [const { AtomicU64::new(0) }; COPYOUT_FENCE_SLOTS],
            root: [const { AtomicU64::new(0) }; COPYOUT_FENCE_SLOTS],
        }
    }

    /// Open `cpu`'s window on `root`. MUST be called with interrupts
    /// disabled on `cpu` (one window per CPU at a time, never nested) and
    /// BEFORE the translate. Returns false — caller must not copy — when
    /// `cpu` is not a tracked slot or the slot is already open.
    pub fn open(&self, cpu: usize, root: u64) -> bool {
        if cpu >= COPYOUT_FENCE_SLOTS {
            return false;
        }
        if self.seq[cpu].load(Ordering::SeqCst) & 1 != 0 {
            return false;
        }
        self.root[cpu].store(root, Ordering::SeqCst);
        self.seq[cpu].fetch_add(1, Ordering::SeqCst);
        // Order the odd sequence before every page-table read that follows.
        fence(Ordering::SeqCst);
        true
    }

    /// Close `cpu`'s window AFTER the last direct-map write.
    pub fn close(&self, cpu: usize) {
        if cpu >= COPYOUT_FENCE_SLOTS {
            return;
        }
        fence(Ordering::SeqCst);
        self.seq[cpu].fetch_add(1, Ordering::SeqCst);
    }

    /// Unmapper side: call AFTER the leaf PTE store and BEFORE the frame
    /// may be reused. Waits for every window that is open on `root` at the
    /// time of the scan; windows opened later observe the cleared PTE.
    /// `self_cpu` is skipped (a CPU cannot be inside its own window here —
    /// windows run with interrupts off and never call unmap — but a stale
    /// odd slot on our own CPU must not self-deadlock).
    ///
    /// Returns the number of windows waited on (diagnostics / tests).
    pub fn wait_for_root(&self, root: u64, self_cpu: Option<usize>) -> usize {
        fence(Ordering::SeqCst);
        let mut waited = 0usize;
        for cpu in 0..COPYOUT_FENCE_SLOTS {
            if Some(cpu) == self_cpu {
                continue;
            }
            let seq = self.seq[cpu].load(Ordering::SeqCst);
            if seq & 1 == 0 {
                continue;
            }
            if self.root[cpu].load(Ordering::SeqCst) != root {
                // Either a window on another VSpace, or window `seq`
                // already closed and a later one re-stamped the root
                // (the store follows the close in SeqCst order).
                continue;
            }
            waited += 1;
            while self.seq[cpu].load(Ordering::SeqCst) == seq {
                core::hint::spin_loop();
            }
        }
        waited
    }
}

impl Default for CopyoutFence {
    fn default() -> Self {
        Self::new()
    }
}
