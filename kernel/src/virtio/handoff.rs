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
#[cfg(any(feature = "iommu-program", test))]
use crate::iommu::DmaDomainId as IommuDomainId;
use crate::pci::device::Bdf;
use crate::platform::broker::authority::{
    DmaBufferKind, DmaDomainAuthority, DmaPermissions, IntegrationError,
};
use crate::virtio::transport::{TransportError, VirtioPciDevice};

pub const MAX_VIRTIO_DEVICES: usize = 4;
pub const MAX_DEVICE_RANGES: usize = 16;

/// One recorded DMA window on the bound domain (G3 uses a single window).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    /// Host-visible under `cfg(test)` so the P34.6 park-path unstamp
    /// (`clear_iommu_domain_for_bdf`, m-34-1) is pin-checkable.
    #[cfg(any(feature = "iommu-program", test))]
    pub iommu_domain: Option<IommuDomainId>,
    /// Set when the single permitted capability mint has happened.
    pub handed_off: bool,
    /// True once the driver armed queue 0 (doorbell exercised).
    pub queue_armed: bool,
    pub queue_notify_offset: Option<u64>,
    /// n-35-1 (37.6): the armed queue's index — recorded verbatim at
    /// arm time (`mark_queue_armed_indexed`'s `queue_idx`, the
    /// SETUP_QUEUE rsi), never derived. The deterministic fault-probe
    /// doorbells this index; the queue-0-unconditional probe shape is
    /// closed.
    pub armed_queue_idx: u16,
    /// Hardware-recorded IOMMU fault observed after mapping removal.
    #[cfg(all(feature = "iommu-program", feature = "pci-program"))]
    pub fault_observed: Option<(u32, u64, u64)>,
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
            #[cfg(any(feature = "iommu-program", test))]
            iommu_domain: None,
            handed_off: false,
            queue_armed: false,
            queue_notify_offset: None,
            armed_queue_idx: 0,
            #[cfg(all(feature = "iommu-program", feature = "pci-program"))]
            fault_observed: None,
            window: None,
        }
    }
}

pub static VIRTIO_DEVICES: Mutex<[Option<VirtioDeviceEntry>; MAX_VIRTIO_DEVICES]> =
    Mutex::new([None, None, None, None]);

/// Test reset: the table is a global registry — host tests share it.
#[cfg(test)]
pub fn reset_devices() {
    *VIRTIO_DEVICES.lock() = [None, None, None, None];
}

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
    /// F-DMA-6 (audit-dma): a second, different DMA window was offered
    /// while the device still records a live one — the one-window
    /// contract refuses it (the unmap retires the record first).
    WindowConflict,
    Integration(IntegrationError),
    /// VirtIO transport-level BAR/MMIO operation failed (e.g. address overflow).
    Transport(TransportError),
    /// w25-fix-pci-config (F-PCI-10): a second registration offered for
    /// a BDF the table already records — the BDF names one physical
    /// function, so a duplicate entry would mint two independent
    /// `handed_off` latches on one device (`entry_index_for_bdf`
    /// resolves the first active match while the `_for_bdf` helpers
    /// stamp every match).
    DuplicateBdf,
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
///
/// F-VIRT-1-2/1-8: before the entry goes live, every recorded cap must
/// name the common-cfg BAR index (the grant covers exactly one BAR — a
/// cap pointing elsewhere can never be served) and satisfy
/// `offset + length <= bar_len`. A cap escaping the grant refuses
/// registration typed, so every door can trust the recorded offsets.
fn validate_caps_against_grant(device: &VirtioPciDevice, bar_len: u64) -> Result<(), HandoffError> {
    let Some(common) = device.common_cfg else {
        // A notify/isr/device cap with no common-cfg to anchor the BAR
        // index is unresolvable — refuse rather than record.
        if device.notify_cfg.is_some() || device.isr_cfg.is_some() || device.device_cfg.is_some() {
            return Err(TransportError::MissingCommonCfg.into());
        }
        return Ok(());
    };
    for cap in [
        device.common_cfg,
        device.notify_cfg,
        device.isr_cfg,
        device.device_cfg,
    ]
    .into_iter()
    .flatten()
    {
        if cap.bar != common.bar {
            return Err(TransportError::BarNotMapped(cap.bar).into());
        }
        if u64::from(cap.offset) + u64::from(cap.length) > bar_len {
            return Err(TransportError::MmioOutsideGrant.into());
        }
    }
    Ok(())
}

pub fn register_device(
    device: VirtioPciDevice,
    authority: DmaDomainAuthority<MAX_DEVICE_RANGES>,
    mmio: crate::platform::broker::resource::MMIOGrant,
    bdf: Bdf,
) -> Result<u64, HandoffError> {
    validate_caps_against_grant(&device, mmio.length())?;
    let mut table = VIRTIO_DEVICES.lock();
    // w25-fix-pci-config (F-PCI-10): the BDF names one physical
    // function — a second live entry for it would split the device's
    // `handed_off` lifecycle across two rows that `_for_bdf` helpers
    // both resolve. Refuse the duplicate before the slot scan.
    if table.iter().flatten().any(|e| e.bdf == bdf) {
        return Err(HandoffError::DuplicateBdf);
    }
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
pub fn set_iommu_domain(handle: u64, domain: IommuDomainId) -> Result<(), HandoffError> {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_mut().ok_or(HandoffError::DeviceNotFound)?;
    entry.iommu_domain = Some(domain);
    Ok(())
}

/// Stamp the registered entry for `bdf` with the IOMMU domain the attach
/// path just materialized (24.8d — Phase-25.10 deferral).
/// `iommu::attach_and_program_device` calls this once the hardware leg
/// bound the device to `domain`, so the entry's `iommu_domain` agrees
/// with the claim cap's `DmaDomainObject.iommu_domain` and the
/// SYS_VIRTIO_DMA_{MAP,UNMAP} / SETUP_QUEUE readers see the real DID
/// instead of `None`. A missing entry is a no-op — the G3 boot selftest
/// attaches BEFORE `register_device` and still stamps via the explicit
/// `set_iommu_domain` afterwards. Re-attach re-stamps; detach leaves the
/// stamp (mirroring `DmaDomainObject.iommu_domain`'s never-cleared
/// semantics) so the revoke path can still unmap the domain.
/// Returns `true` when an entry was stamped.
#[cfg(feature = "iommu-program")]
pub fn set_iommu_domain_for_bdf(bdf: Bdf, domain: IommuDomainId) -> bool {
    let mut table = VIRTIO_DEVICES.lock();
    let mut stamped = false;
    for slot in table.iter_mut().flatten() {
        if slot.bdf == bdf && slot.active {
            slot.iommu_domain = Some(domain);
            stamped = true;
        }
    }
    stamped
}

/// Inverse of `set_iommu_domain_for_bdf` for the released-then-failed
/// park path (P34.6 / m-34-1): when `release_held_binding` succeeded but
/// the subsequent `attach_and_program_device` failed, the device is
/// parked in the blocked domain and a stale `iommu_domain` stamp would
/// let `SYS_VIRTIO_DMA_MAP` plant guest IOVAs into a dead capless SLPT
/// ledger. Parked = denied — clear the stamp so `dma_map_and_record`'s
/// `Some`-check refuses. Returns `true` when an entry was cleared.
#[cfg(any(feature = "iommu-program", test))]
pub fn clear_iommu_domain_for_bdf(bdf: Bdf) -> bool {
    let mut table = VIRTIO_DEVICES.lock();
    let mut cleared = false;
    for slot in table.iter_mut().flatten() {
        if slot.bdf == bdf && slot.active {
            cleared |= slot.iommu_domain.take().is_some();
        }
    }
    cleared
}

/// Construct the `VirtioDevice` capability for an authorized ring-3
/// process. REV-10: the cap is RETURNED, not inserted — the caller
/// installs it through `CapabilitySpace::insert_cap_slot`, which stamps
/// a CDT root edge so the installed cap participates in Phase-A revoke
/// (an edge-less insert would be revocable-immune). Mint-once is claimed
/// atomically here — the latch is set under the same table-lock hold
/// that checks it (corr-w25-virtio, F-VIO-2: a concurrent mint can no
/// longer observe `handed_off == false` and mint a duplicate cap).
/// [`mark_handed_off`] re-asserts the latch after the caller's install.
pub fn mint_device_capability(
    device_handle: u64,
    rights: CapRights,
) -> Result<Capability, HandoffError> {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_mut().ok_or(HandoffError::DeviceNotFound)?;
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

    // F-VIO-2: claim the mint-once latch before releasing the lock —
    // check and set share one hold, so the window in which a second
    // mint could observe the latch unset is closed.
    entry.handed_off = true;

    Ok(Capability::new(CapType::VirtioDevice, rights, device_handle))
}

/// Re-assert the mint-once latch — call only after the constructed cap
/// is installed in a CNode through `insert_cap_slot`. The latch itself
/// is claimed at mint time (F-VIO-2); this post-install write keeps the
/// stamped contract for the bind/claim callers verbatim.
pub fn mark_handed_off(device_handle: u64) {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx < MAX_VIRTIO_DEVICES {
        if let Some(e) = table[idx].as_mut() {
            e.handed_off = true;
        }
    }
}

/// Phase 26.1 / P26-R4 (claim↔handoff join, opt-in provenance): the
/// table index of the ACTIVE entry registered for PCI `bdf`, consulted
/// by the claim plan builder. Read-only on the table — `None` when no
/// active entry names the BDF (the claim keeps the tagged-inert handle
/// encoding for such a target).
pub fn entry_index_for_bdf(bdf: Bdf) -> Option<usize> {
    let table = VIRTIO_DEVICES.lock();
    table
        .iter()
        .position(|slot| slot.as_ref().map_or(false, |e| e.active && e.bdf == bdf))
}

/// Phase 26.1 / P26-R5 (DQ-26-2): release the mint-once latch — the
/// claim-teardown sweep calls this when a working `VirtioDevice` handle
/// cap dies (the live cap was the latch's whole reason), so a gen-N+1
/// re-claim mints cleanly. A missing entry is a no-op; an inactive
/// (revoked) entry stays mint-blocked through `active` regardless.
pub fn release_handed_off(device_handle: u64) {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx < MAX_VIRTIO_DEVICES {
        if let Some(e) = table[idx].as_mut() {
            e.handed_off = false;
        }
    }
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
    // F-DMA-6 (audit-dma): the contract is ONE window per device —
    // `get_or_insert` used to admit a second triple silently, so
    // `dma_map_and_record` could install a translation the recorded
    // window never named (the verification read walked the first
    // window while the live mapping served the second). A different
    // window while one is live is refused (`WindowConflict`); the
    // identical triple is the idempotent re-record; an empty slot
    // still admits the record through the first-window-wins insert
    // the G3 lifecycle pins.
    match entry.window {
        Some(existing) if existing == window => Ok(()),
        Some(_) => Err(HandoffError::WindowConflict),
        None => {
            entry.window.get_or_insert(window);
            Ok(())
        }
    }
}

impl VirtioDeviceEntry {
    /// Phase 41-corr (F-40-1-5 — the freeze §10 known-divergence clause):
    /// retire the recorded DMA window a successful `SYS_VIRTIO_DMA_UNMAP`
    /// just invalidated. `record_window`'s `get_or_insert` keeps the first
    /// window and had no removal path — an unmap left the stale
    /// `(iova, hpa, len)` triple readable, so a re-claim's `get_or_insert`
    /// kept serving the dead record and the round-trip verifier walked a
    /// retired HPA. The record clears only when it names the exact
    /// `(iova, len)` range the unmap retired — the same exact-match
    /// lifecycle `IommuManager::unmap_iova` applies to `domain.mappings`;
    /// a disjoint or partially covered record stays — nothing invalidated
    /// it, and clearing a live record would manufacture the inverse bug.
    /// Returns `true` when a record was retired. R0_8 ownership: the
    /// authority that registered the record owns its lifecycle, so
    /// clearing on unmap-success is the lifecycle completing, never an
    /// authority grab.
    pub fn clear_window_on_unmap(&mut self, iova: u64, len: u64) -> bool {
        match self.window {
            Some(w) if w.iova == iova && w.len == len => {
                self.window = None;
                true
            }
            _ => false,
        }
    }
}

/// The queue-0 provenance writer — the arm record predates index
/// recording, so `armed_queue_idx` lands 0 (the arm's historical
/// index). The index-carrying writer is [`mark_queue_armed_indexed`].
pub fn mark_queue_armed(handle: u64, notify_offset: u64) -> Result<(), HandoffError> {
    mark_queue_armed_indexed(handle, notify_offset, 0)
}

/// n-35-1 (37.6): arm the entry's queue AND record its index —
/// `armed_queue_idx` is the doorbell value the deterministic
/// fault-probe writes verbatim (one table-lock hold, like every
/// armed-leg read).
pub fn mark_queue_armed_indexed(
    handle: u64,
    notify_offset: u64,
    queue_idx: u16,
) -> Result<(), HandoffError> {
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
    entry.armed_queue_idx = queue_idx;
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

/// A-D1-11 (host model): every active entry stamped with `domain`'s
/// DID — the device-set the `cfg(test)` arm of
/// `SYS_SHAREDFRAME_DMA_PROGRAM` sweeps, standing in for the
/// production arm's live-assignment enumeration (`iommu::assigned_devices`)
/// the host fixture cannot plant. One table-lock hold, same as
/// `armed_notify_for_bdf`.
#[cfg(test)]
pub fn devices_in_iommu_domain(domain: IommuDomainId) -> [Option<Bdf>; MAX_VIRTIO_DEVICES] {
    let table = VIRTIO_DEVICES.lock();
    let mut out = [None; MAX_VIRTIO_DEVICES];
    let mut count = 0;
    for entry in table.iter().flatten() {
        if entry.active && entry.iommu_domain == Some(domain) && count < MAX_VIRTIO_DEVICES {
            out[count] = Some(entry.bdf);
            count += 1;
        }
    }
    out
}

/// Phase 35.1 / P35-R3 + DQ-35-3(a) + n-35-1 (37.6): the held-drain's
/// read of the armed-queue leg — `Some((bar_phys, notify_off,
/// queue_idx))` only while an ACTIVE entry names `bdf` AND its queue is
/// armed, carrying the doorbell surface AND the armed index the
/// deterministic fault-probe needs (`armed_queue_idx` — the arm-time
/// record, never derived; the FIRST ACTIVE armed entry's index, the
/// table's one armed record per BDF). `None` = the armed-queue leg is
/// absent (no consumer, inactive, or never armed). One table-lock
/// hold — the drain's provability gate reads a single snapshot, never
/// a split pair that could tear mid-handshake.
#[cfg(any(feature = "iommu-program", test))]
pub fn armed_notify_for_bdf(bdf: Bdf) -> Option<(u64, Option<u64>, u16, u64)> {
    let table = VIRTIO_DEVICES.lock();
    for slot in table.iter().flatten() {
        if slot.bdf == bdf && slot.active && slot.queue_armed {
            return Some((
                slot.bar_phys,
                slot.queue_notify_offset,
                slot.armed_queue_idx,
                slot.bar_len,
            ));
        }
    }
    None
}

/// Phase 35.1 / P35-R3 + DQ-35-3(a) + m-35-2: the held-drain's disarm
/// leg — the second `queue_armed` writer (`mark_queue_armed` is the
/// first). EVERY ACTIVE entry naming `bdf` has `queue_armed` cleared
/// AND `iommu_domain` cut — the pair the `dma_map_and_record`
/// Some-check and the release liveness gate both read — in one
/// table-lock hold. The stamp cut is decoupled from `queue_armed`: an
/// unarmed-but-stamped entry may not keep a map channel into a retired
/// domain (the m-34-1 park-path un-stamp's rationale). `true` = an
/// entry was disarmed or a stamp was cut; `false` = nothing active
/// names `bdf` (the disarm leg is absent — a live binding with no
/// active consumer has nothing to disarm). The entry stays active and
/// the notify-offset record stays: drain is not revoke — a later
/// claim's attach re-stamps the domain and re-arms the queue.
#[cfg(any(feature = "iommu-program", test))]
pub fn disarm_queue_for_bdf(bdf: Bdf) -> bool {
    let mut table = VIRTIO_DEVICES.lock();
    let mut disarmed = false;
    for slot in table.iter_mut().flatten() {
        if slot.bdf == bdf && slot.active {
            disarmed |= slot.queue_armed;
            slot.queue_armed = false;
            disarmed |= slot.iommu_domain.take().is_some();
        }
    }
    disarmed
}

/// Perform lawful-order broker-mediated revocation.
///
/// Order (fail-closed):
///   1. unmap EVERY recorded mapping on the bound IOMMU domain (+IOTLB flush);
///      leaves are proven not-present by the shared helper.
///   2. deterministic fault probe: doorbell the armed queue against the now
///      unmapped IOVA and poll FSTS/FRCD until a fault is recorded; missing
///      hardware evidence => Err (no silent substitution).
///   3. reset + mark inactive LAST — capability is observable-as-revoked only
///      after steps 1–2 completed.
#[allow(unused_variables)]
pub fn revoke_device(device_handle: u64) -> Result<(), HandoffError> {
    #[cfg(feature = "iommu-program")]
    let _had_domain = {
        let domain = with_entry(device_handle, |e| e.iommu_domain).flatten();
        match domain {
            Some(dom) => match crate::iommu::revoke_domain_mappings(dom) {
                Ok(n) => {
                    crate::serial_println!("[PHASE4] revoke unmap+flush complete ranges={}", n);
                    true
                }
                Err(err) => {
                    crate::serial_println!("[PHASE4] revoke unmap FAIL reason={:?}", err);
                    return Err(HandoffError::OrderingViolation);
                }
            },
            None => false,
        }
    };

    // Deterministic fault probe (only when both gated surfaces exist and the
    // queue was actually armed by the driver).
    #[cfg(all(feature = "iommu-program", feature = "pci-program"))]
    let (armed, fault_ok) = {
        let info = with_entry(device_handle, |e| {
            (
                e.queue_armed,
                e.bar_phys,
                e.queue_notify_offset,
                e.armed_queue_idx,
                e.device.common_cfg.map(|c| c.offset),
                e.bdf,
                e.bar_len,
            )
        });
        match info {
            Some((true, bar_phys, Some(notify_off), queue_idx, _common, bdf, bar_len)) => {
                crate::virtio::transport::mmio::notify_queue(bar_phys, notify_off, queue_idx, bar_len)?;
                let mut observed = false;
                // m-35-1: a nonzero fault record admits only when its
                // FRCD requester-id names THIS device — a foreign or
                // stale record keeps polling within the same budget.
                let requester =
                    crate::iommu::intel_encoding::vtd_source_id(bdf.bus, bdf.device, bdf.function);
                for _ in 0..4_000_000u32 {
                    if let Some(snapshot) =
                        crate::iommu::nonzero_fault_snapshot(Some(requester))
                    {
                        crate::serial_println!(
                            "[PHASE4] iommu fault verified reason=dma-to-unmapped-iova fsts={:#010x} frcd={:#x}:{:#x}",
                            snapshot.0,
                            snapshot.1,
                            snapshot.2
                        );
                        observed = true;
                        break;
                    }
                    core::hint::spin_loop();
                }
                // 25.11 emulated-lane evidence: consume the record the
                // doorbell made hardware log, through the production
                // drain path (FRCD read → context quarantine → scoped
                // invalidate → F release → FSTS ack).
                let stats = crate::iommu::drain_faults();
                crate::serial_println!(
                    "[IOMMU] drain pass post-revoke records={} delivered={} unresolved={} marked={} deferred={} overflows={}",
                    stats.records,
                    stats.delivered,
                    stats.unresolved,
                    stats.marked,
                    stats.deferred,
                    stats.overflows,
                );
                (true, observed)
            }
            _ => (false, true),
        }
    };
    #[cfg(not(all(feature = "iommu-program", feature = "pci-program")))]
    let (armed, fault_ok) = (false, true);

    if armed && !fault_ok {
        crate::serial_println!(
            "[PHASE4] clean shutdown / revocation FAIL reason=no-iommu-fault-after-unmap"
        );
        // Fail-closed memory hygiene still applies even on red.
        teardown_device(device_handle)?;
        return Err(HandoffError::OrderingViolation);
    }

    teardown_device(device_handle)?;
    crate::serial_println!("[PHASE4] clean shutdown / revocation PASS");
    Ok(())
}

fn teardown_device(device_handle: u64) -> Result<(), HandoffError> {
    // A-VIRT-1-4: the reset write's result is captured first — teardown
    // then ALWAYS retires the entry's live surface (active + the armed
    // record) so a refused reset cannot leave the cap live and the
    // queue armed on a de-mapped device.
    #[cfg(feature = "pci-program")]
    let reset_result = {
        let info = with_entry(device_handle, |e| {
            (
                e.device.common_cfg.map(|c| c.offset),
                e.bar_phys,
                e.bar_len,
            )
        });
        match info {
            Some((Some(common_off), bar_phys, bar_len)) => {
                crate::virtio::transport::mmio::reset_device(bar_phys, common_off, bar_len)
            }
            _ => Ok(()),
        }
    };
    #[cfg(not(feature = "pci-program"))]
    let reset_result: Result<(), TransportError> = Ok(());

    let mut table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_mut().ok_or(HandoffError::DeviceNotFound)?;
    entry.active = false;
    entry.queue_armed = false;
    entry.queue_notify_offset = None;
    entry.armed_queue_idx = 0;
    // corr-w25-virtio (F-VIO-6): the dormant stamps must not survive
    // the lifecycle -- clear them before the slot is freed (the
    // cfg-gated `iommu_domain`/`fault_observed` fields retire with the
    // dropped entry below).
    entry.window = None;
    entry.handed_off = false;
    // corr-w25-virtio (F-VIO-1): a revoked device returns its slot to
    // the free pool -- the tombstone no longer poisons `DuplicateBdf`
    // nor counts against `TableFull`, so a revoked BDF can be
    // re-registered.
    table[idx] = None;
    reset_result?;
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
