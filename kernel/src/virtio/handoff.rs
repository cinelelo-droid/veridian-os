//! # Broker -> CSpace VirtIO Capability Handoff (Phase 4 S3, corrective)
//!
//! Provides the bridge between the kernel's platform DeviceBroker and a
//! user-space process's CSpace.
//!
//! Security invariants (host tests + G3 runtime):
//! 1. A `VirtioDevice` capability can ONLY be minted from a registered Broker
//!    attachment holding a valid `DmaDomainAuthority`, exactly once per device.
//! 2. Minting without Broker authorization is REJECTED fail-closed.
//! 3. Revocation enforces lawful order: the broker-mediated revoke performs the
//!    IOMMU unmap + flush (and proves former leaves not-present) BEFORE the
//!    device becomes observable as revoked (`active=false`). While the device
//!    is still routed but already unmapped, a deterministic fault-probe
//!    doorbells the armed queue; hardware MUST record the translation fault
//!    (FSTS/FRCD) — absence fails the sequence instead of being papered over.

use spin::Mutex;

use crate::cap::capability::{CapRights, CapType, Capability};
use crate::cap::cnode::CNode;
#[cfg(feature = "iommu-program")]
use crate::iommu::DmaDomainHandle as IommuDomainHandle;
use crate::pci::device::Bdf;
use crate::platform::broker::authority::{
    DmaBufferKind, DmaDomainAuthority, DmaPermissions, IntegrationError,
};
use crate::virtio::transport::{TransportError, VirtioPciDevice};

pub const MAX_VIRTIO_DEVICES: usize = 4;
pub const MAX_DEVICE_RANGES: usize = 16;

/// One recorded DMA window on the bound domain (G3 uses a single window).
#[derive(Debug, Clone, Copy)]
pub struct DmaWindow {
    pub iova: u64,
    pub hpa: u64,
    pub len: u64,
}

/// Entry in the kernel's registered VirtIO device table.
#[derive(Debug, Clone)]
pub struct VirtioDeviceEntry {
    pub device: VirtioPciDevice,
    pub authority: DmaDomainAuthority<MAX_DEVICE_RANGES>,
    pub bar_phys: u64,
    /// Granted MMIO extent (S6): the broker-issued grant length backing
    /// `bar_phys`.
    pub bar_len: u64,
    pub active: bool,
    /// PCI location of the device (for real IOMMU routing).
    pub bdf: Bdf,
    /// Authorized GuestCandidate IOMMU domain backing this device.
    #[cfg(feature = "iommu-program")]
    pub iommu_domain: Option<IommuDomainHandle>,
    /// Set when the single permitted capability mint has happened.
    pub handed_off: bool,
    /// True once the driver armed queue 0 (doorbell exercised).
    pub queue_armed: bool,
    pub queue_notify_offset: Option<u64>,
    /// Hardware-recorded IOMMU fault observed after mapping removal.
    #[cfg(all(feature = "iommu-program", feature = "pci-program"))]
    pub fault_observed: Option<(u32, u64, u64)>,
    /// Revocation linearization flag: once set, every submit/map/mint path
    /// observes the entry as inactive.
    pub revoking: bool,
    /// Teardown failed after revocation began; resources are retained.
    pub quarantined: bool,
    /// A completed revocation is idempotent.
    pub revocation_complete: bool,
    /// The one recorded full-window DMA mapping used by round-trip verification.
    pub window: Option<DmaWindow>,
}

impl VirtioDeviceEntry {
    fn new(
        device: VirtioPciDevice,
        authority: DmaDomainAuthority<MAX_DEVICE_RANGES>,
        mmio: crate::platform::broker::resource::MMIOGrant,
        bdf: Bdf,
    ) -> Self {
        Self {
            device,
            authority,
            bar_phys: mmio.base(),
            bar_len: mmio.length(),
            active: true,
            bdf,
            #[cfg(feature = "iommu-program")]
            iommu_domain: None,
            handed_off: false,
            queue_armed: false,
            queue_notify_offset: None,
            #[cfg(all(feature = "iommu-program", feature = "pci-program"))]
            fault_observed: None,
            revoking: false,
            quarantined: false,
            revocation_complete: false,
            window: None,
        }
    }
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
    OrderingViolation,
    AlreadyHandedOff,
    /// Revocation began but DMA could not be proven stopped and/or the IOMMU
    /// invalidation did not complete. Resources remain retained.
    Quarantined,
    Integration(IntegrationError),
    /// VirtIO transport-level BAR/MMIO operation failed (e.g. address overflow).
    Transport(TransportError),
}

impl From<IntegrationError> for HandoffError {
    fn from(err: IntegrationError) -> Self {
        Self::Integration(err)
    }
}

impl From<TransportError> for HandoffError {
    fn from(err: TransportError) -> Self {
        Self::Transport(err)
    }
}

/// Register a VirtIO PCI device bound to a Broker-issued DMA authority and
/// PCI location. Provisioning only — nothing is handed off or revoked here.
/// S6 (INV-SYM): the MMIO region arrives as a broker-issued
/// [`MMIOGrant`](crate::platform::broker::resource::MMIOGrant) — never as a
/// raw physical address; holding the grant is proof the region passed
/// broker validation (lifecycle, range shape, global non-overlap).
pub fn register_device(
    device: VirtioPciDevice,
    authority: DmaDomainAuthority<MAX_DEVICE_RANGES>,
    mmio: crate::platform::broker::resource::MMIOGrant,
    bdf: Bdf,
) -> Result<u64, HandoffError> {
    let location = authority
        .device_location()
        .ok_or(HandoffError::Unauthorized)?;
    if location.segment != bdf.segment
        || location.bus != bdf.bus
        || location.device != bdf.device
        || location.function != bdf.function
    {
        return Err(HandoffError::Unauthorized);
    }
    let mut table = VIRTIO_DEVICES.lock();
    for (idx, slot) in table.iter_mut().enumerate() {
        if slot.is_none() {
            *slot = Some(VirtioDeviceEntry::new(device, authority, mmio, bdf));
            return Ok(idx as u64);
        }
    }
    Err(HandoffError::TableFull)
}

/// Record an additional authorized range on the entry's authority (G3 passes
/// the fixed driver DMA window here before any ring-3 map can succeed).
pub fn authorize_range(handle: u64, base: u64, len: u64) -> Result<(), HandoffError> {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_mut().ok_or(HandoffError::DeviceNotFound)?;
    if !entry.active {
        return Err(HandoffError::DeviceInactive);
    }
    entry
        .authority
        .add_range(
            base,
            len,
            DmaPermissions {
                read: true,
                write: true,
            },
            DmaBufferKind::Pinned,
        )
        .map_err(HandoffError::from)?;
    Ok(())
}

/// Bind the entry to its authorized IOMMU domain (context programming happens
/// in the boot path; this records the association for verify/revoke paths).
#[cfg(feature = "iommu-program")]
pub fn set_iommu_domain(handle: u64, domain: IommuDomainHandle) -> Result<(), HandoffError> {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_mut().ok_or(HandoffError::DeviceNotFound)?;
    if !entry.active {
        return Err(HandoffError::DeviceInactive);
    }
    // The IOMMU domain must have been attached to exactly this BDF. This
    // prevents a provisioning path from re-pointing a device grant at a
    // domain provisioned for another device.
    match crate::iommu::domain_attached_bdf(domain) {
        Ok(Some(attached)) if attached == entry.bdf => {}
        Ok(_) => return Err(HandoffError::OrderingViolation),
        Err(_) => return Err(HandoffError::OrderingViolation),
    }
    entry.iommu_domain = Some(domain);
    Ok(())
}

/// Mint a `VirtioDevice` capability into a CNode slot for an authorized ring-3
/// process. Mint-once: subsequent attempts are rejected (single handoff).
pub fn mint_device_capability(
    cnode: &mut CNode,
    slot: usize,
    device_handle: u64,
    rights: CapRights,
) -> Result<(), HandoffError> {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_ref().ok_or(HandoffError::DeviceNotFound)?;
    if !entry.active {
        return Err(HandoffError::DeviceInactive);
    }
    if entry.handed_off {
        return Err(HandoffError::AlreadyHandedOff);
    }

    // Must have at least READ or WRITE rights to be useful
    if rights.is_empty() {
        return Err(HandoffError::InvalidRights);
    }

    let cap = Capability::new(CapType::VirtioDevice, rights, device_handle);
    cnode.insert(slot, cap);

    if let Some(e) = table[idx].as_mut() {
        e.handed_off = true;
    }
    Ok(())
}

/// Record the driver's mapped DMA window (kernel-side round-trip verification
/// reads back through these recorded HPAs). Only while active.
pub fn record_window(handle: u64, window: DmaWindow) -> Result<(), HandoffError> {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_mut().ok_or(HandoffError::DeviceNotFound)?;
    if !entry.active {
        return Err(HandoffError::DeviceInactive);
    }
    entry.window.get_or_insert(window);
    Ok(())
}

pub fn mark_queue_armed(handle: u64, notify_offset: u64) -> Result<(), HandoffError> {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_mut().ok_or(HandoffError::DeviceNotFound)?;
    if !entry.active {
        return Err(HandoffError::DeviceInactive);
    }
    entry.queue_armed = true;
    entry.queue_notify_offset = Some(notify_offset);
    Ok(())
}

/// Read-only closure access over an entry (shared lock scope bounded).
pub fn with_entry<R>(handle: u64, f: impl FnOnce(&VirtioDeviceEntry) -> R) -> Option<R> {
    let table = VIRTIO_DEVICES.lock();
    let idx = handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return None;
    }
    table[idx].as_ref().map(f)
}

/// Cross the revocation linearization point. After this returns `Ok`, every
/// syscall path observes the device as inactive, so no new submit or map can
/// enter the old authority. Idempotent only after a completed revocation.
pub fn begin_revocation(device_handle: u64) -> Result<(), HandoffError> {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_mut().ok_or(HandoffError::DeviceNotFound)?;
    if entry.revocation_complete {
        return Ok(());
    }
    if entry.quarantined {
        return Err(HandoffError::Quarantined);
    }
    if entry.revoking {
        return Err(HandoffError::OrderingViolation);
    }
    if !entry.active {
        return Err(HandoffError::DeviceInactive);
    }
    entry.revoking = true;
    entry.active = false;
    Ok(())
}

#[cfg(feature = "pci-program")]
fn quiesce_device(device_handle: u64) -> Result<(), HandoffError> {
    let mmio = with_entry(device_handle, |entry| {
        (
            entry.device.common_cfg.map(|common| common.offset),
            entry.bar_phys,
            entry.queue_armed,
        )
    });
    match mmio {
        Some((Some(common_off), bar_phys, _armed)) => {
            crate::virtio::transport::mmio::reset_device(bar_phys, common_off)?;
            Ok(())
        }
        // An armed queue with no reset capability cannot be proven quiesced.
        Some((None, _, true)) => Err(HandoffError::Quarantined),
        _ => Ok(()),
    }
}

#[cfg(not(feature = "pci-program"))]
fn quiesce_device(device_handle: u64) -> Result<(), HandoffError> {
    // Without MMIO there is no way to stop an armed queue. A device that was
    // never armed cannot submit, so only that case is safe to continue.
    match with_entry(device_handle, |entry| entry.queue_armed) {
        Some(false) => Ok(()),
        _ => Err(HandoffError::Quarantined),
    }
}

fn mark_quarantined(device_handle: u64) {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx < MAX_VIRTIO_DEVICES {
        if let Some(entry) = table[idx].as_mut() {
            entry.active = false;
            entry.revoking = true;
            entry.quarantined = true;
        }
    }
}

fn finish_revocation(device_handle: u64) -> Result<(), HandoffError> {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_mut().ok_or(HandoffError::DeviceNotFound)?;
    entry.active = false;
    entry.revoking = false;
    entry.revocation_complete = true;
    Ok(())
}

/// Perform lawful-order broker-mediated revocation.
///
/// Order (fail-closed):
///   1. cross the revocation linearization point (new submits/maps rejected);
///   2. stop/quiesce the device through the existing reset mechanism;
///   3. remove every mapping and confirm invalidation on every required unit;
///   4. release the IOMMU domain and mark the capability inactive.
///
/// If step 2 or 3 cannot be proven, the entry and all IOMMU resources remain
/// retained and the function returns `Quarantined`; no page/table is freed.
#[allow(unused_variables)]
pub fn revoke_device(device_handle: u64) -> Result<(), HandoffError> {
    let already = with_entry(device_handle, |entry| entry.revocation_complete)
        .ok_or(HandoffError::DeviceNotFound)?;
    if already {
        return Ok(());
    }
    begin_revocation(device_handle)?;

    if let Err(err) = quiesce_device(device_handle) {
        mark_quarantined(device_handle);
        crate::serial_println!("[PHASE4] revocation QUARANTINED reason=quiesce {:?}", err);
        return Err(err);
    }

    #[cfg(feature = "iommu-program")]
    {
        let domain = with_entry(device_handle, |entry| entry.iommu_domain).flatten();
        if let Some(dom) = domain {
            match crate::iommu::revoke_domain(dom) {
                Ok(n) => {
                    crate::serial_println!("[PHASE4] revoke unmap+flush complete ranges={}", n);
                }
                Err(err) => {
                    mark_quarantined(device_handle);
                    crate::serial_println!(
                        "[PHASE4] revocation QUARANTINED reason=iommu {:?}",
                        err
                    );
                    return Err(HandoffError::Quarantined);
                }
            }
        }
    }

    finish_revocation(device_handle)?;
    crate::serial_println!("[PHASE4] clean shutdown / revocation PASS");
    Ok(())
}

pub fn is_device_quarantined(device_handle: u64) -> bool {
    with_entry(device_handle, |entry| entry.quarantined).unwrap_or(false)
}

#[cfg(not(target_os = "none"))]
pub fn reset_for_test() {
    *VIRTIO_DEVICES.lock() = [None, None, None, None];
}

/// Check if a given device handle is active and valid.
pub fn is_device_active(device_handle: u64) -> bool {
    let table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx < MAX_VIRTIO_DEVICES {
        if let Some(ref entry) = table[idx] {
            return entry.active && !entry.revoking && !entry.quarantined;
        }
    }
    false
}
