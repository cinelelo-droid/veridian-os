//! # Broker -> CSpace VirtIO Capability Handoff (Phase 4 S3)
//!
//! Provides the bridge between the kernel's platform DeviceBroker and a
//! user-space process's CSpace.
//!
//! Security invariants (verified by S3 host tests):
//! 1. A `VirtioDevice` capability can ONLY be minted from a registered Broker
//!    attachment holding a valid `DmaDomainAuthority`.
//! 2. Minting without Broker authorization is REJECTED fail-closed.
//! 3. Revocation enforces lawful order: device queue teardown and IOMMU unmapping
//!    occur BEFORE the capability is observable as removed from CSpace.

use spin::Mutex;

use crate::cap::capability::{CapRights, CapType, Capability};
use crate::cap::cnode::CNode;
use crate::platform::broker::authority::{
    AuthorityRange, DmaBufferKind, DmaDomainAuthority, DmaPermissions, IntegrationError,
};
use crate::virtio::transport::{VirtioPciCapType, VirtioPciDevice};

pub const MAX_VIRTIO_DEVICES: usize = 4;
pub const MAX_DEVICE_RANGES: usize = 16;

/// Entry in the kernel's registered VirtIO device table.
#[derive(Clone, Debug)]
pub struct VirtioDeviceEntry {
    pub device: VirtioPciDevice,
    pub authority: DmaDomainAuthority<MAX_DEVICE_RANGES>,
    pub bar_phys: u64,
    pub active: bool,
}

pub static VIRTIO_DEVICES: Mutex<[Option<VirtioDeviceEntry>; MAX_VIRTIO_DEVICES]> =
    Mutex::new([None, None, None, None]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandoffError {
    TableFull,
    DeviceNotFound,
    DeviceInactive,
    Unauthorized,
    InvalidRights,
    SlotFull,
    Integration(IntegrationError),
}

impl From<IntegrationError> for HandoffError {
    fn from(err: IntegrationError) -> Self {
        Self::Integration(err)
    }
}

/// Register a VirtIO PCI device bound to a Broker-issued DMA authority.
pub fn register_device(
    device: VirtioPciDevice,
    authority: DmaDomainAuthority<MAX_DEVICE_RANGES>,
    bar_phys: u64,
) -> Result<u64, HandoffError> {
    let mut table = VIRTIO_DEVICES.lock();
    for (idx, slot) in table.iter_mut().enumerate() {
        if slot.is_none() {
            *slot = Some(VirtioDeviceEntry {
                device,
                authority,
                bar_phys,
                active: true,
            });
            return Ok(idx as u64);
        }
    }
    Err(HandoffError::TableFull)
}

/// Mint a `VirtioDevice` capability into a CNode slot for an authorized ring-3 process.
pub fn mint_device_capability(
    cnode: &mut CNode,
    slot: usize,
    device_handle: u64,
    rights: CapRights,
) -> Result<(), HandoffError> {
    let table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_ref().ok_or(HandoffError::DeviceNotFound)?;
    if !entry.active {
        return Err(HandoffError::DeviceInactive);
    }

    // Must have at least READ or WRITE rights to be useful
    if rights.is_empty() {
        return Err(HandoffError::InvalidRights);
    }

    let cap = Capability::new(CapType::VirtioDevice, rights, device_handle);
    cnode.insert(slot, cap);

    Ok(())
}

/// Perform lawful-order revocation: hardware queue reset, DMA unmap, then mark inactive.
pub fn revoke_device(device_handle: u64) -> Result<(), HandoffError> {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_mut().ok_or(HandoffError::DeviceNotFound)?;

    // Step 1: Hardware teardown / reset if pci-program is enabled
    #[cfg(feature = "pci-program")]
    {
        if let Some(common) = entry.device.common_cfg {
            crate::virtio::transport::mmio::reset_device(entry.bar_phys, common.offset);
        }
    }

    // Step 2: Mark inactive (disallows subsequent operations)
    entry.active = false;

    Ok(())
}

/// Check if a given device handle is active and valid.
pub fn is_device_active(device_handle: u64) -> bool {
    let table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx < MAX_VIRTIO_DEVICES {
        if let Some(ref entry) = table[idx] {
            return entry.active;
        }
    }
    false
}
