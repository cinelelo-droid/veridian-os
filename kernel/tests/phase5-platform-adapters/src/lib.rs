//! Phase 5 C1 campaign host-test harness.
#![allow(dead_code)]
#![allow(unused_imports)]
#![allow(clippy::all)]

pub mod platform;

// ---------------------------------------------------------------------------
// Host shims for crate-root modules the mounted broker now reaches.
// `kernel/src/platform/broker/broker.rs` (issue_dma_attachment, phase19
// 19.17 / 2591d498a) takes `&crate::dma_domain::DmaDomainObject`. The REAL
// `kernel/src/dma_domain.rs` is mounted (no copied logic); its own crate::
// deps are `cap::capability::ObjectHandle` (real file mounted, core-only)
// and two `crate::syscall` error constants (shimmed below; the values are
// pinned against kernel/src/syscall/abi.rs by `syscall_shim_matches_abi`).
// ---------------------------------------------------------------------------

#[path = "../../../src/dma_domain.rs"]
pub mod dma_domain;

#[path = "../../../src/cap"]
pub mod cap {
    pub mod capability;
}

/// Harness-local stand-in for the two `crate::syscall` constants
/// `dma_domain.rs` uses. `kernel/src/syscall/abi.rs` itself cannot be mounted
/// on the host (IrqMutex, mm, ioapic, cap::space).
pub mod syscall {
    pub const SYS_ERR_DMA_UNSUPPORTED: u64 = u64::MAX - 6;
    pub const SYS_ERR_DMA_DENIED: u64 = u64::MAX - 7;

    #[cfg(test)]
    mod tests {
        /// Drift guard: the shim must equal the production ABI values.
        #[test]
        fn syscall_shim_matches_abi() {
            let abi = include_str!("../../../src/syscall/abi.rs");
            assert!(abi.contains("pub const SYS_ERR_DMA_UNSUPPORTED: u64 = u64::MAX - 6;"));
            assert!(abi.contains("pub const SYS_ERR_DMA_DENIED: u64 = u64::MAX - 7;"));
            assert_eq!(super::SYS_ERR_DMA_UNSUPPORTED, u64::MAX - 6);
            assert_eq!(super::SYS_ERR_DMA_DENIED, u64::MAX - 7);
        }
    }
}

// Common test helpers (re-rooted, included by #[path] via physical module)
pub mod common;

#[cfg(test)]
mod sandbox_tests;
