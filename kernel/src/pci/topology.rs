//! Ring-0 mechanism only: BDF enumeration storage. The machine-specific
//! GPU candidate-discovery policy lives outside the kernel
//! (`tools/navi33_candidates.py` — RING0_SCOPE migration candidates).

use heapless::Vec;

use super::device::PciDevice;

pub const MAX_PCI_DEVICES: usize = 64;

#[derive(Debug)]
pub struct PciTopology {
    pub devices: Vec<PciDevice, MAX_PCI_DEVICES>,
    truncated_devices: bool,
}

impl PciTopology {
    pub const fn new() -> Self {
        Self {
            devices: Vec::new(),
            truncated_devices: false,
        }
    }

    pub fn push_device(&mut self, device: PciDevice) {
        if self.devices.push(device).is_err() && !self.truncated_devices {
            self.truncated_devices = true;
            crate::serial_println!("[PCI] topology device storage full; devices truncated");
        }
    }
}
