//! Host mirror of `kernel/src/syscall/` — module contents live in this
//! file because `#[path]` mounts must resolve through a directory that
//! exists on disk (Linux resolves `..` per-component through the VFS; an
//! inline `mod syscall` pseudo-dir does not exist and every mount failed).
#[path = "../../../../src/syscall/abi.rs"]
pub mod abi;
pub use abi::*;

/// Lane 15 (`sec-syscall-ipc`): the production syscall-input-validation
/// helpers, mounted by path. `pub(super)` items stay visible to the
/// sibling test module below (both are children of `syscall`).
#[path = "../../../../src/syscall/helpers.rs"]
pub mod helpers;

/// Lane 15: negative / fuzz-style tests over the production validation
/// layer (helpers + mm::usercopy + cap::space).
#[cfg(test)]
#[path = "../sec15_syscall_ipc.rs"]
pub mod sec15_syscall_ipc;

/// Lane 12: dispatch-argument narrowing pins — the R0.5 VM-family arms
/// must `try_from` raw u64 register args, never `as`-truncate them.
#[cfg(test)]
#[path = "../lane12_syscall_dispatch.rs"]
pub mod lane12_syscall_dispatch;

/// Lane 09 r4 (`mem` observability): host stub for the shared telemetry
/// page. No telemetry frame is mapped on host, so `record_pmm_snapshot`
/// cannot write guest-visible memory — instead it captures each publish
/// into a THREAD-LOCAL cell the `lane09_mem_telemetry` suite reads back,
/// verifying the mounted `pmm.rs` publish path end-to-end (real
/// `BuddyAllocator` allocate/free → snapshot contents), not just arity.
/// Thread-local, not a global: libtest runs every `#[test]` on its own
/// spawned thread, so sibling suites driving their own BuddyAllocators
/// can never interleave into this test's captured snapshot.
pub mod telemetry {
    use core::cell::RefCell;

    /// `None` until this thread's first publish — mirrors the kernel's
    /// `TELEMETRY_PHYS_FRAME == 0` no-op window: before the telemetry
    /// frame exists a publish lands nowhere, so the reader reports
    /// "no snapshot" rather than a zero page.
    #[derive(Clone, Debug)]
    pub struct PmmSnapshot {
        pub total: u64,
        pub free: u64,
        pub per_order: [u64; 11],
        /// `largest_free_order()` as published; `u64::MAX` = the ABI's
        /// "pool drained" sentinel.
        pub largest: u64,
        /// Publishes observed on this thread — the "every mutating op
        /// republishes" counter a test compares across alloc/free.
        pub publishes: u64,
    }

    thread_local! {
        static SNAP: RefCell<Option<PmmSnapshot>> = RefCell::new(None);
    }

    /// Mirror of `kernel::syscall::telemetry::record_pmm_snapshot` —
    /// same signature, but the "page" is this thread's capture cell.
    pub fn record_pmm_snapshot(
        total: u64,
        free: u64,
        per_order: &[u64; 11],
        largest: Option<usize>,
    ) {
        SNAP.with(|c| {
            let mut g = c.borrow_mut();
            let publishes = g.as_ref().map(|s| s.publishes).unwrap_or(0) + 1;
            *g = Some(PmmSnapshot {
                total,
                free,
                per_order: *per_order,
                largest: largest.map(|o| o as u64).unwrap_or(u64::MAX),
                publishes,
            });
        });
    }

    /// Read back this thread's last published snapshot (tests only).
    pub fn last_pmm_snapshot() -> Option<PmmSnapshot> {
        SNAP.with(|c| c.borrow().clone())
    }
}
// The kernel re-exports `telemetry::*` at the `syscall` root, and the
// mounted production `pmm.rs` spells the call `crate::syscall::record_
// pmm_snapshot` — mirror that shape so the host mount resolves.
pub use telemetry::record_pmm_snapshot;
