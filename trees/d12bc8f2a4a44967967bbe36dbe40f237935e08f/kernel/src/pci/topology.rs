use heapless::Vec;

use super::device::{Bdf, PciClass, PciDevice};

pub const MAX_PCI_DEVICES: usize = 256;
pub const MAX_GPU_CANDIDATES: usize = 32;

const AMD_VENDOR_ID: u16 = 0x1002;
const DISPLAY_CLASS: u8 = 0x03;

const NAVI33_DEVICE_IDS: &[u16] = &[
    0x7480, 0x7481, 0x7483, 0x7487, 0x7489, 0x7490, 0x7491, 0x7493,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuConfidence {
    ExactNavi33,
    AmdDisplayController,
    AssociatedFunction,
    UnknownAmdDevice,
}

#[derive(Debug, Clone, Copy)]
pub struct GpuCandidate {
    pub bdf: Bdf,
    pub vendor_id: u16,
    pub device_id: u16,
    pub class: PciClass,
    pub confidence: GpuConfidence,
}

#[derive(Debug)]
pub struct PciTopology {
    pub devices: Vec<PciDevice, MAX_PCI_DEVICES>,
    pub gpu_candidates: Vec<GpuCandidate, MAX_GPU_CANDIDATES>,
    truncated_devices: bool,
    truncated_gpu_candidates: bool,
}

impl PciTopology {
    pub fn new() -> Self {
        Self {
            devices: Vec::new(),
            gpu_candidates: Vec::new(),
            truncated_devices: false,
            truncated_gpu_candidates: false,
        }
    }

    pub fn push_device(&mut self, device: PciDevice) {
        if self.devices.push(device).is_err() && !self.truncated_devices {
            self.truncated_devices = true;
            crate::serial_println!("[PCI] topology device storage full; devices truncated");
        }
    }

    pub fn discover_gpu_candidates(&mut self) {
        let mut display_candidate_found = false;
        for device in self.devices.clone().iter() {
            if device.vendor_id != AMD_VENDOR_ID {
                continue;
            }

            let confidence = if is_navi33(device.device_id) && device.class.class_code == DISPLAY_CLASS
            {
                display_candidate_found = true;
                GpuConfidence::ExactNavi33
            } else if device.class.class_code == DISPLAY_CLASS {
                display_candidate_found = true;
                GpuConfidence::AmdDisplayController
            } else {
                GpuConfidence::UnknownAmdDevice
            };

            self.push_gpu_candidate(GpuCandidate {
                bdf: device.bdf,
                vendor_id: device.vendor_id,
                device_id: device.device_id,
                class: device.class,
                confidence,
            });
        }

        let display_slots = self.gpu_candidates.clone();
        for candidate in display_slots.iter() {
            if !matches!(
                candidate.confidence,
                GpuConfidence::ExactNavi33 | GpuConfidence::AmdDisplayController
            ) {
                continue;
            }
            for device in self.devices.clone().iter() {
                if device.bdf.segment == candidate.bdf.segment
                    && device.bdf.bus == candidate.bdf.bus
                    && device.bdf.device == candidate.bdf.device
                    && device.bdf.function != candidate.bdf.function
                    && !self.has_candidate(device.bdf)
                {
                    self.push_gpu_candidate(GpuCandidate {
                        bdf: device.bdf,
                        vendor_id: device.vendor_id,
                        device_id: device.device_id,
                        class: device.class,
                        confidence: GpuConfidence::AssociatedFunction,
                    });
                }
            }
        }

        if !display_candidate_found {
            crate::serial_println!("[GPU] no AMD display candidate found");
        }
    }

    fn push_gpu_candidate(&mut self, candidate: GpuCandidate) {
        if self.has_candidate(candidate.bdf) {
            return;
        }
        if self.gpu_candidates.push(candidate).is_err() {
            if !self.truncated_gpu_candidates {
                self.truncated_gpu_candidates = true;
                crate::serial_println!("[GPU] candidate storage full; candidates truncated");
            }
            return;
        }

        match candidate.confidence {
            GpuConfidence::ExactNavi33 | GpuConfidence::AmdDisplayController => {
                crate::serial_println!(
                    "[GPU] AMD display candidate bdf={} vendor={:04x} device={:04x} class={:02x} confidence={:?}",
                    candidate.bdf,
                    candidate.vendor_id,
                    candidate.device_id,
                    candidate.class.class_code,
                    candidate.confidence
                );
            }
            GpuConfidence::AssociatedFunction => {
                crate::serial_println!(
                    "[GPU] associated function bdf={} vendor={:04x} device={:04x} class={:02x} subclass={:02x}",
                    candidate.bdf,
                    candidate.vendor_id,
                    candidate.device_id,
                    candidate.class.class_code,
                    candidate.class.subclass
                );
            }
            GpuConfidence::UnknownAmdDevice => {}
        }
    }

    fn has_candidate(&self, bdf: Bdf) -> bool {
        self.gpu_candidates.iter().any(|candidate| candidate.bdf == bdf)
    }
}

fn is_navi33(device_id: u16) -> bool {
    NAVI33_DEVICE_IDS.contains(&device_id)
}
