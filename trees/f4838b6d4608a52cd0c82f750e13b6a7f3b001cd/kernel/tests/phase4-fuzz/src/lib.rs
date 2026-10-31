//! Fuzz library for Phase 4: VirtIO queue parsing and PCI transport capability parsing.

#![no_std]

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
pub mod platform {
    pub mod broker {
        pub use crate::authority;
    }
}

#[path = "../../../src/cap/capability.rs"]
pub mod capability;
#[path = "../../../src/cap/cnode.rs"]
pub mod cnode;
pub mod cap {
    pub use crate::capability;
    pub use crate::cnode;
}

#[path = "../../../src/virtio/mod.rs"]
pub mod virtio;
