//! Fuzz library for Phase 4: VirtIO queue parsing and PCI transport capability parsing.

// std only for the mounted kernel files' own #[cfg(test)] modules; the
// library stays no_std for any libFuzzer consumer.
#![cfg_attr(not(test), no_std)]

#[macro_export]
macro_rules! serial_println {
    ($($arg:tt)*) => {{}};
}

pub mod arch {
    pub mod x86_64 {
        pub mod interrupts {
            pub fn without_interrupts<F, R>(f: F) -> R
            where
                F: FnOnce() -> R,
            {
                f()
            }
        }
    }
}

#[path = "../../../src/pci/device.rs"]
pub mod pci_device;
pub mod pci {
    pub use crate::pci_device as device;
}

#[path = "../../../src/platform/broker/authority.rs"]
pub mod authority;
/// Production platform slices the mounted virtio/broker code names
/// (`device_tree::DeviceId`, `interrupt::Route`, `broker::resource::MMIOGrant`).
/// All core-only; mounted verbatim. Directory-level #[path] so nested files
/// resolve on POSIX (see docs/hark-host-test-baseline.md).
#[path = "../../../src/platform"]
pub mod platform {
    pub mod attributes;
    pub mod device_tree;
    pub mod error;
    pub mod interrupt;
    pub mod topology;
    pub mod broker {
        pub use crate::authority;
        #[path = "resource.rs"]
        pub mod resource;
    }
}

#[path = "../../../src/cap/capability.rs"]
pub mod capability;
#[path = "../../../src/cap/cnode.rs"]
pub mod cnode;
pub mod cap {
    pub use crate::capability;
    pub use crate::cnode;

    /// Host stand-in for the one `cap::space` item the mounted sources name
    /// (`virtio/handoff.rs::sweep_dead_virtio_devices`). The real
    /// `cap/space.rs` needs the whole capability subsystem; the owner-death
    /// sweep is exercised against it by r01a-host (`sec13_virtio_owner`).
    /// Neither this crate's tests nor its fuzz targets reach the sweep, so
    /// any call fails loudly instead of returning a made-up verdict.
    pub mod space {
        pub fn cspace_root_live(_owner: crate::capability::ObjectHandle) -> bool {
            panic!("phase4-fuzz: cap::space is not mounted (covered by r01a-host sec13_virtio_owner)")
        }
    }
}

/// Host stand-in for the kernel's `irqmutex::IrqMutex` (lane-04 irqsave
/// sweep, fc3b4b391). On the kernel it is a `spin::Mutex` that also masks
/// IRQs; on the host there is no IRQ edge, so it is the plain spin mutex.
/// Same approach as kernel/tests/r01a-host's `irqmutex` facade.
pub mod irqmutex {
    pub struct IrqMutex<T>(spin::Mutex<T>);

    impl<T> IrqMutex<T> {
        pub const fn new(value: T) -> Self {
            Self(spin::Mutex::new(value))
        }
        pub fn lock(&self) -> spin::MutexGuard<'_, T> {
            self.0.lock()
        }
        pub fn try_lock(&self) -> Option<spin::MutexGuard<'_, T>> {
            self.0.try_lock()
        }
        pub fn is_locked(&self) -> bool {
            self.0.is_locked()
        }
    }
}

/// Production entropy pool (`virtio/rng.rs` sizes its buffer from it);
/// entropy.rs is port-free, only needs `irqmutex`.
#[path = "../../../src/entropy.rs"]
pub mod entropy;

/// `virtio/transport.rs::checked_mmio_addr` needs the direct-map base.
/// kernel/src/mm/address.rs cannot be mounted alone (x86 paging types), so
/// the constant is restated and pinned by `mm_shim_matches_kernel`.
pub mod mm {
    pub mod address {
        pub const DIRECT_MAP_OFFSET: u64 = 0xFFFF_8000_0000_0000;
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn mm_shim_matches_kernel() {
            let src = include_str!("../../../src/mm/address.rs");
            assert!(src.contains("pub const DIRECT_MAP_OFFSET: u64 = 0xFFFF_8000_0000_0000;"));
            assert_eq!(super::address::DIRECT_MAP_OFFSET, 0xFFFF_8000_0000_0000);
        }
    }
}

#[path = "../../../src/virtio/mod.rs"]
pub mod virtio;
