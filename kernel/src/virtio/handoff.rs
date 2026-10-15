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
//! 4. G-19-2: at most ONE live DMA window is recorded per device, and the
//!    record retires on every unmap that overlaps it (`retire_window`) and
//!    on revocation (`teardown_device`). On the `iommu-program` arm the
//!    hardware unmap + global IOTLB invalidate must complete first; on the
//!    software-only arm the record itself is the authoritative translation
//!    state, so its removal is the invalidation — no stale translation can
//!    remain observable through it.

use spin::Mutex;

use crate::cap::capability::{CapRights, CapType, Capability};
use crate::cap::cnode::CNode;
#[cfg(feature = "iommu-program")]
use crate::iommu::DmaDomainId as IommuDomainId;
use crate::pci::device::Bdf;
use crate::platform::broker::authority::{
    DmaBufferKind, DmaDomainAuthority, DmaPermissions, IntegrationError,
};
use crate::virtio::queue_gate::{ArmedQueue, MAX_TRACKED_QUEUES};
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
    #[cfg(feature = "iommu-program")]
    pub iommu_domain: Option<IommuDomainId>,
    /// Set when the single permitted capability mint has happened.
    pub handed_off: bool,
    /// Per-queue armed bookkeeping: `Some(ArmedQueue)` at index `q` only
    /// after `SYS_VIRTIO_SETUP_QUEUE` passed the full gate for `q`
    /// (index bounds, power-of-two size vs device max, ring GPAs inside a
    /// DMA-authorized window, required alignments). `SYS_VIRTIO_NOTIFY`
    /// may only name an armed index — an unarmed/out-of-range index is
    /// rejected instead of silently hitting queue 0's doorbell.
    pub queues: [Option<ArmedQueue>; MAX_TRACKED_QUEUES],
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
            #[cfg(feature = "iommu-program")]
            iommu_domain: None,
            handed_off: false,
            queues: [None; MAX_TRACKED_QUEUES],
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
    /// Queue index at or beyond the tracked table capacity
    /// ([`MAX_TRACKED_QUEUES`]); the setup gate rejects these first, so
    /// this guards direct callers of `mark_queue_armed`.
    QueueIndexOutOfRange { index: u16 },
    /// The queue slot is already armed (double-setup guard at record time).
    QueueAlreadyArmed { index: u16 },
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
///
/// The grant covers exactly one BAR — the one `common_cfg` resolved to —
/// so every capability the syscall layer dereferences must address that
/// same BAR. A device whose caps name divergent (or invalid) BARs is
/// rejected fail-closed rather than handed off with silently mis-targeted
/// MMIO ([`VirtioPciDevice::mmio_bar`]).
pub fn register_device(
    device: VirtioPciDevice,
    authority: DmaDomainAuthority<MAX_DEVICE_RANGES>,
    mmio: crate::platform::broker::resource::MMIOGrant,
    bdf: Bdf,
) -> Result<u64, HandoffError> {
    device.mmio_bar()?;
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

/// Construct the `VirtioDevice` capability for an authorized ring-3
/// process. REV-10: the cap is RETURNED, not inserted — the caller
/// installs it through `CapabilitySpace::insert_cap_slot`, which stamps
/// a CDT root edge so the installed cap participates in Phase-A revoke
/// (an edge-less insert would be revocable-immune). Mint-once is claimed
/// only after a successful install via [`mark_handed_off`].
pub fn mint_device_capability(
    device_handle: u64,
    rights: CapRights,
) -> Result<Capability, HandoffError> {
    let table = VIRTIO_DEVICES.lock();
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

    Ok(Capability::new(CapType::VirtioDevice, rights, device_handle))
}

/// Claim the mint-once latch — call only after the constructed cap is
/// installed in a CNode through `insert_cap_slot`.
pub fn mark_handed_off(device_handle: u64) {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx < MAX_VIRTIO_DEVICES {
        if let Some(e) = table[idx].as_mut() {
            e.handed_off = true;
        }
    }
}

/// Record the driver's mapped DMA window (kernel-side round-trip verification
/// reads back through these recorded HPAs). Only while active.
///
/// Per-device IOVA-window limit: at most ONE live recorded window per
/// device. `get_or_insert` used to keep the stale first record while the
/// second mapping went live unrecorded — kernel-observable state the
/// record could not describe. Refusing here is the enforcement point the
/// syscall relies on (it rolls the hardware mapping back on refusal).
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
    if entry.window.is_some() {
        return Err(HandoffError::OrderingViolation);
    }
    entry.window = Some(window);
    Ok(())
}

/// G-19-2b (unmap coverage gate): while a window record is live, the only
/// lawful unmap is one that covers the ENTIRE window. A partial-overlap
/// unmap clears only the requested subrange of the second-level tables,
/// yet the single-slot record can only describe the window as a whole —
/// retiring it on a subrange unmap would leave uncleared translations
/// that no record describes (the round-trip/verify paths and the single
/// -window bound would then both lie). Refusing keeps the invariant
/// `record retired <=> every translation the record described is gone`.
///
/// When no window is recorded the gate passes: the unmap is an idempotent
/// no-op on the record side (and on the hardware arm still clears any
/// stray PTEs in the named range before flushing).
pub fn unmap_covers_window(window: Option<DmaWindow>, iova: u64, len: u64) -> bool {
    let Some(w) = window else {
        return true;
    };
    match (iova.checked_add(len), w.iova.checked_add(w.len)) {
        (Some(uend), Some(wend)) => iova <= w.iova && uend >= wend,
        _ => false,
    }
}

/// G-19-2 (emulated-record arm): retire the recorded window when the
/// driver unmaps it. The emulated/software IOMMU has no separate TLB —
/// the recorded window IS the authoritative translation record — so
/// record removal is the invalidation and it must happen on every
/// successful unmap, not just full-device revocation.
///
/// Intersect-based: the record describes a single contiguous window, so
/// any unmap overlapping it invalidates the record as a whole rather
/// than leaving a half-true entry behind. Callers must have already
/// passed the [`unmap_covers_window`] gate, so an intersect here can only
/// be a full-cover unmap. Returns `true` when a record was retired.
pub fn retire_window(handle: u64, iova: u64, len: u64) -> bool {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return false;
    }
    let Some(entry) = table[idx].as_mut() else {
        return false;
    };
    let Some(window) = entry.window else {
        return false;
    };
    let unmap_end = iova.checked_add(len);
    let window_end = window.iova.checked_add(window.len);
    let overlaps = match (unmap_end, window_end) {
        (Some(uend), Some(wend)) => iova < wend && window.iova < uend,
        _ => false,
    };
    if overlaps {
        entry.window = None;
    }
    overlaps
}

/// Record queue `index` as armed with its doorbell offset. Called by the
/// SETUP_QUEUE epilogue only after the gate AND the once-per-boot
/// translation proof succeeded; re-arms are rejected so a recorded slot
/// always reflects the first proven programming.
pub fn mark_queue_armed(
    handle: u64,
    index: u16,
    size: u16,
    notify_offset: u64,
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
    let slot = entry
        .queues
        .get_mut(usize::from(index))
        .ok_or(HandoffError::QueueIndexOutOfRange { index })?;
    if slot.is_some() {
        return Err(HandoffError::QueueAlreadyArmed { index });
    }
    *slot = Some(ArmedQueue {
        notify_offset,
        size,
    });
    Ok(())
}

/// Rollback helper: clear the recorded armed state for queue `index`.
/// Idempotent — clearing an unarmed slot is a no-op so cleanup paths may
/// call it unconditionally after a failed setup.
pub fn disarm_queue(handle: u64, index: u16) -> Result<(), HandoffError> {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_mut().ok_or(HandoffError::DeviceNotFound)?;
    if let Some(slot) = entry.queues.get_mut(usize::from(index)) {
        *slot = None;
    }
    Ok(())
}

/// Verb 69 (`SYS_DMA_DEVICE_QUIESCE`, §5 of the detach contract):
/// device-side quiesce proof before teardown — the only surface that
/// can bound posted transactions the IOMMU flush cannot recall.
///
/// Fail-closed order — NOTHING mutates before the last step:
///   1. device-model stop: virtio transport reset (`device_status = 0`)
///      under `pci-program`. The host model has no BAR surface; the
///      recorded entry IS the device state, so an already-revoked
///      (`active = false`) device refuses `DeviceInactive` and a live
///      one is stopped by the table transition below — the same arm
///      the software profile runs.
///   2. armed-queue drain: under `pci-program` every armed index gets
///      `clear_queue` (queue_enable = 0 + ring GPAs zeroed) BEFORE its
///      record dies — the drain observation the contract requires.
///   3. IOMMU event drain: `crate::iommu::drain_device_fault_events`
///      on the entry's BDF under `iommu-program`. Without a
///      programmable IOMMU no event surface exists — the drain is
///      vacuous truth, not a skipped step.
///   4. bookkeeping LAST: every armed slot clears. The window record
///      and `active` latch are NOT quiesce's to retire (unmap/revoke
///      own them); the domain's attachment record is never touched
///      here — detach retires it.
///
/// Any failure above leaves the armed table, window record, and entry
/// state exactly as found — the caller's attachment evidence stays
/// authoritative. Caller is `cfg(test)`-gated until a production
/// attach path lands (A-18-c); the hardware arms are the same code a
/// production caller would run.
#[allow(dead_code)] // production caller arrives with the production attach path
pub fn quiesce_device(handle: u64) -> Result<usize, HandoffError> {
    let (bar_phys, common_off, bdf, armed) = {
        let table = VIRTIO_DEVICES.lock();
        let idx = handle as usize;
        if idx >= MAX_VIRTIO_DEVICES {
            return Err(HandoffError::DeviceNotFound);
        }
        let entry = table[idx].as_ref().ok_or(HandoffError::DeviceNotFound)?;
        if !entry.active {
            return Err(HandoffError::DeviceInactive);
        }
        (
            entry.bar_phys,
            entry.device.common_cfg.map(|c| c.offset),
            entry.bdf,
            entry.queues,
        )
    };

    // Steps 1+2: transport-level stop, then per-queue drain. Skipped
    // exactly on the host model — `transport::mmio` does not exist
    // without a mapped BAR (pci-program is kernel-side only for the
    // volatile access surface).
    #[cfg(all(feature = "pci-program", not(test)))]
    {
        if let Some(common_off) = common_off {
            crate::virtio::transport::mmio::reset_device(bar_phys, common_off)?;
            for (index, queue) in armed.iter().enumerate() {
                if queue.is_some() {
                    crate::virtio::transport::mmio::clear_queue(
                        bar_phys,
                        common_off,
                        index as u16,
                    )?;
                }
            }
        }
    }
    let _ = (bar_phys, common_off, armed);

    // Step 3: IOMMU event drain — a covering unit's pending fault
    // records for this device must be consumed before bookkeeping
    // clears, so post-quiesce evidence can never be misattributed to a
    // still-live stream. `map_err` keeps the failure typed without
    // leaking backend detail through the handoff surface.
    #[cfg(feature = "iommu-program")]
    {
        crate::iommu::drain_device_fault_events(bdf).map_err(|err| {
            crate::serial_println!(
                "[VIRTIO] device quiesce drain failed: {:?}",
                err
            );
            HandoffError::OrderingViolation
        })?;
    }
    let _ = bdf;

    // Step 4: bookkeeping LAST — every armed slot clears only after
    // the stop + drain proofs above.
    let idx = handle as usize;
    let mut table = VIRTIO_DEVICES.lock();
    let entry = table[idx].as_mut().ok_or(HandoffError::DeviceNotFound)?;
    let mut cleared = 0usize;
    for slot in entry.queues.iter_mut() {
        if slot.is_some() {
            *slot = None;
            cleared += 1;
        }
    }
    if cleared != 0 {
        crate::serial_println!(
            "[VIRTIO] device quiesce: {} armed queue(s) drained",
            cleared
        );
    }
    Ok(cleared)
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
                e.queues.first().copied().flatten(),
                e.bar_phys,
                e.device.common_cfg.map(|c| c.offset),
            )
        });
        match info {
            Some((Some(armed_q), bar_phys, _common)) => {
                crate::virtio::transport::mmio::notify_queue(
                    bar_phys,
                    armed_q.notify_offset,
                    0,
                )?;
                let mut observed = false;
                for _ in 0..4_000_000u32 {
                    if let Some(snapshot) = crate::iommu::nonzero_fault_snapshot() {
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
    #[cfg(feature = "pci-program")]
    {
        let info = with_entry(device_handle, |e| {
            (e.device.common_cfg.map(|c| c.offset), e.bar_phys)
        });
        if let Some((Some(common_off), bar_phys)) = info {
            crate::virtio::transport::mmio::reset_device(bar_phys, common_off)?;
        }
    }

    let mut table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_mut().ok_or(HandoffError::DeviceNotFound)?;
    // G-19-2: the recorded window dies with the device — the record must
    // never outlive the revocation it described, or a later observer
    // would read a translation the device can no longer perform.
    entry.window = None;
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
