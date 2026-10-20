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
//!    record retires on every unmap that overlaps it (`retire_window`),
//!    on revocation (`teardown_device`), and on a driver-initiated device
//!    reset (`device_reset` — which also clears the armed-queue records;
//!    both describe configured hardware state the reset destroyed). On
//!    the `iommu-program` arm the hardware unmap + global IOTLB
//!    invalidate must complete first; on the software-only arm the
//!    record itself is the authoritative translation state, so its
//!    removal is the invalidation — no stale translation can remain
//!    observable through it.

use crate::irqmutex::IrqMutex as Mutex;

use crate::cap::capability::{
    CapRights, CapType, Capability, ObjectHandle, OWNER_ROOT_NONE,
};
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
    /// Lane-08 IRQ stage-1: the MSI-X table-entry index queue interrupts
    /// route through, recorded iff `boot_selftest` actually programmed
    /// the device's MSI-X capability. `SYS_VIRTIO_SETUP_QUEUE` writes it
    /// into `queue_msix_vector` before `queue_enable`; `None` maps to the
    /// `0xFFFF` no-vector sentinel, so a device never granted an MSI-X
    /// program keeps pure polling semantics with zero behavior change.
    /// Provision-time state (like `device`/`bar_phys`): it survives
    /// `device_reset`, whose next `setup_queue` re-programs the vector.
    pub msix_queue_vector: Option<u8>,
    /// Hardware-recorded IOMMU fault observed after mapping removal.
    #[cfg(all(feature = "iommu-program", feature = "pci-program"))]
    pub fault_observed: Option<(u32, u64, u64)>,
    /// The one recorded full-window DMA mapping used by round-trip verification.
    pub window: Option<DmaWindow>,
    /// L13-4: CSpace-root handle of the process this device's capability
    /// was bound into (`bind_virtio_to_cnode_slot` → `mark_handed_off`),
    /// set atomically with the mint-once latch. `OWNER_ROOT_NONE` =
    /// kernel-owned / never-bound — the same unattributed class
    /// `CREATED_VSPACES` uses for kernel records;
    /// `sweep_dead_virtio_devices` never touches it.
    ///
    /// L13-6: the tag is the generation-exact `(id, generation)` handle —
    /// the bare-id stamp it replaced let a recycled root id read live to
    /// `cspace_root_live` and defer the sweep to the newer occupant's
    /// teardown. With the handle the liveness verdict is terminal at the
    /// stamped owner's death: no deferred drift, and the identity gate
    /// can never tombstone a different generation's entry. The owner tag
    /// exists precisely so a dead binding cannot keep live hardware DMA
    /// translations onto freed/reused frames (the L13-3 stale-usable
    /// finding).
    pub owner_cspace_root: ObjectHandle,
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
            msix_queue_vector: None,
            #[cfg(all(feature = "iommu-program", feature = "pci-program"))]
            fault_observed: None,
            window: None,
            owner_cspace_root: OWNER_ROOT_NONE,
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
    /// `SYS_VIRTIO_DMA_UNMAP` named an `(iova, len)` that does not exactly
    /// match the recorded DMA window — nothing was unmapped (Lane-08).
    WindowNotMapped,
    /// Lane-19: [`register_device_at`] named a slot that is already
    /// occupied or outside the table. Fixed-slot registration is used only
    /// by the net handoff (slot 1); a re-run must not overwrite a live
    /// device record.
    SlotOccupied,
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

/// Lane-19: register at an explicit table index.
///
/// The net handoff needs a handle the ring-3 loader can name before the
/// device has been probed — `register_device` fills the first free slot,
/// which would move netd's handle to 0 if the blk device were ever absent.
/// Slot 1 is the contract (`shared::netd_contract::NETD_HANDOFF_SLOT`);
/// an occupied or out-of-range slot is refused, never overwritten.
pub fn register_device_at(
    handle: u64,
    device: VirtioPciDevice,
    authority: DmaDomainAuthority<MAX_DEVICE_RANGES>,
    mmio: crate::platform::broker::resource::MMIOGrant,
    bdf: Bdf,
) -> Result<u64, HandoffError> {
    device.mmio_bar()?;
    let idx = usize::try_from(handle).map_err(|_| HandoffError::SlotOccupied)?;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::SlotOccupied);
    }
    let mut table = VIRTIO_DEVICES.lock();
    if table[idx].is_some() {
        return Err(HandoffError::SlotOccupied);
    }
    table[idx] = Some(VirtioDeviceEntry::new(device, authority, mmio, bdf));
    Ok(handle)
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

/// Lane-08 IRQ stage-1: record the MSI-X table-entry index the boot path
/// programmed for queue interrupts. Called only after the table write +
/// MSI-X enable have both landed (`boot_selftest::program_msix_queue0`);
/// the record is what `SYS_VIRTIO_SETUP_QUEUE` turns into the
/// `queue_msix_vector` word. Fail-closed on an inactive/absent device —
/// the caller treats `Err` as "MSI-X unusable, stay on polling".
pub fn set_msix_queue_vector(handle: u64, entry_idx: u8) -> Result<(), HandoffError> {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_mut().ok_or(HandoffError::DeviceNotFound)?;
    if !entry.active {
        return Err(HandoffError::DeviceInactive);
    }
    entry.msix_queue_vector = Some(entry_idx);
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
///
/// L13-4: the latch and the owner tag are claimed in the same write —
/// a `handed_off` entry always names the CSpace root that holds the
/// delivered cap (`bind_virtio_to_cnode_slot` resolves its
/// `root_cnode_id` into the generation-exact handle under its
/// `CAP_SPACE` hold). The pair runs inside that hold
/// (`CAP_SPACE` → `VIRTIO_DEVICES` — the only legal direction), so the
/// tag can never describe a bind that lost the mint race.
pub fn mark_handed_off(device_handle: u64, owner_cspace_root: ObjectHandle) {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx < MAX_VIRTIO_DEVICES {
        if let Some(e) = table[idx].as_mut() {
            e.handed_off = true;
            e.owner_cspace_root = owner_cspace_root;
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
    // Window-shape validation: the record must describe a non-empty,
    // non-wrapping range on BOTH ends of the translation. A `len == 0`
    // or end-overflowing window can never be retired by
    // `retire_window`'s overlap math (a zero-length window fails the
    // `iova < window_end` half of the overlap test, an overflowing end
    // makes `window_end` itself `None`), so the exact-match unmap arm
    // would report success forever while the record stayed wedged in
    // the single-live-window slot — blocking every later map.
    if window.len == 0 {
        return Err(HandoffError::Integration(IntegrationError::EmptyDescriptor));
    }
    if window.iova.checked_add(window.len).is_none()
        || window.hpa.checked_add(window.len).is_none()
    {
        return Err(HandoffError::Integration(IntegrationError::RangeOverflow));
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

/// `SYS_VIRTIO_DMA_UNMAP` entry gate (Lane-08 audit closeout): the unmap
/// verb is exact-match — `(iova, len)` must name the recorded DMA window
/// (the single-window contract used by the G3/D1 flow). Returning
/// `Err(WindowNotMapped)` means the call would unmap nothing, so the
/// dispatch arm reports a typed failure rather than a silent `0`.
/// On `Ok` the caller retires `entry.window` (via [`retire_window`])
/// only after the backend unmap + IOTLB flush commit, so a repeated
/// unmap of the same range correctly reports nothing-mapped.
pub fn unmap_window_exact(
    entry: &VirtioDeviceEntry,
    iova: u64,
    len: u64,
) -> Result<DmaWindow, HandoffError> {
    match entry.window {
        Some(w) if w.iova == iova && w.len == len => Ok(w),
        _ => Err(HandoffError::WindowNotMapped),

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
    // An empty unmap range overlaps nothing: [iova, iova) is the empty
    // set, but the half-open overlap test below would otherwise treat a
    // zero-length point strictly inside the window as "overlapping" and
    // let a no-op verb destroy a live translation record.
    if len == 0 {
        return false;
    }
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

/// Driver-initiated device reset bookkeeping (`SYS_VIRTIO_SET_STATUS`
/// status = 0).
///
/// A full virtio device reset destroys every piece of device-side state
/// the kernel recorded for the session: the hardware queue programming
/// (armed records) and the DMA window the driver mapped for its rings.
/// If the records outlived the reset, re-initialization would wedge —
/// `validate_queue_setup` would report `AlreadyConfigured` for queues the
/// device no longer has, `record_window` would report `OrderingViolation`
/// for a window the session that created it ended, and `SYS_VIRTIO_NOTIFY`
/// could target a doorbell offset whose queue is gone.
///
/// What survives: the device stays `active` (a reset is a
/// re-configuration boundary, not a revocation), the mint-once
/// `handed_off` latch stays (the outstanding capability is still the same
/// registration — reset does not revoke it), and the broker authority /
/// bound IOMMU domain are untouched (the attachment persists).
///
/// Lawful order (G-19-2, mirrored from the DMA_UNMAP arm): on the
/// `iommu-program` arm the recorded window's IOMMU unmap + IOTLB flush
/// must commit BEFORE the record drops — a failed backend unmap keeps
/// the record as the only evidence of a still-live translation and the
/// call reports `OrderingViolation` (the queue records are still
/// cleared: they describe hardware state the reset already erased,
/// independent of the unmap outcome). On the software-record arm the
/// record IS the authoritative translation, so its removal is the
/// invalidation.
pub fn device_reset(device_handle: u64) -> Result<(), HandoffError> {
    let mut table = VIRTIO_DEVICES.lock();
    let idx = device_handle as usize;
    if idx >= MAX_VIRTIO_DEVICES {
        return Err(HandoffError::DeviceNotFound);
    }
    let entry = table[idx].as_mut().ok_or(HandoffError::DeviceNotFound)?;
    if !entry.active {
        return Err(HandoffError::DeviceInactive);
    }
    // Armed-queue records describe device-programmed state the reset
    // destroyed: cleared unconditionally, before the window work, so a
    // failed unmap below cannot leave them claiming live hardware queues.
    entry.queues = [None; MAX_TRACKED_QUEUES];
    #[cfg(feature = "iommu-program")]
    {
        if let Some(window) = entry.window {
            if let Some(domain) = entry.iommu_domain {
                crate::iommu::unmap_domain_iova(
                    domain,
                    crate::iommu::Iova(window.iova),
                    window.len,
                )
                .map_err(|_| HandoffError::OrderingViolation)?;
                crate::iommu::flush_domain_iotlb()
                    .map_err(|_| HandoffError::OrderingViolation)?;
            }
        }
    }
    entry.window = None;
    Ok(())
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
            crate::serial_println!("[VIRTIO] device quiesce drain failed: {:?}", err);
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
    // Lane-07 lifecycle gate (F-11 analogue at table scope): revocation
    // is a live-entry transition. Every other mutator in this module
    // (`authorize_range`, `record_window`, `mark_queue_armed`,
    // `mint_device_capability`) refuses `!active` — this one must too:
    // a re-invocation on a tombstoned device would otherwise re-run the
    // unmap+probe+reset ceremony and print a second "revocation PASS"
    // for hardware work that did not happen. `!active` is reachable only
    // via `teardown_device` below, so refusal can never strand a
    // half-quiesced device — the ceremony already ran.
    match with_entry(device_handle, |e| e.active) {
        Some(true) => {}
        Some(false) => return Err(HandoffError::DeviceInactive),
        None => return Err(HandoffError::DeviceNotFound),
    }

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
    // would read a translation the device can no longer perform. The
    // armed-queue records die with it for the same reason: they describe
    // hardware queue programming the reset/revocation erased, so the
    // tombstone must not claim configured queues the device no longer
    // has (and no future slot reuse may inherit them).
    entry.window = None;
    entry.queues = [None; MAX_TRACKED_QUEUES];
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

// ─── L13-4: owner-death reclamation (sec-remediation r4) ─────────────
//
// Closes the L13-3 stale-usable finding: a `VirtioDeviceEntry` whose
// owning CSpace died kept `active`/`handed_off` plus, under
// `iommu-program`, live second-level translations onto the dead owner's
// freed/reused frames (identity IOVA == owner VA) — a DMA-level UAF no
// cap system revoked, because VirtioDevice caps are non-registry bearer
// tokens (`registry_table() → None`).
//
// Reentrancy latch — mirrors `VSPACE_ORPHAN_SWEEP_ACTIVE`: teardown runs
// MMIO + IOMMU calls outside the table hold, and a nested drain must not
// re-enter mid-teardown.
static VIRTIO_SWEEP_ACTIVE: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);

/// True when the entry carries driver-programmed state: a recorded DMA
/// window (recorded ⇒ hardware mappings exist on the bound domain —
/// `record_window` is the only funnel and rollback-on-refusal keeps the
/// two in lockstep), an armed queue, or a recorded translation fault.
/// `iommu_domain` alone does NOT count: it is bound at provision time
/// (`attach_and_program_device`), is device-lifetime, and a domain with
/// no recorded window provably holds no mappings.
fn entry_driven(entry: &VirtioDeviceEntry) -> bool {
    if entry.window.is_some() || entry.queues.iter().any(Option::is_some) {
        return true;
    }
    #[cfg(all(feature = "iommu-program", feature = "pci-program"))]
    if entry.fault_observed.is_some() {
        return true;
    }
    false
}

/// L13-4: reclaim every `VIRTIO_DEVICES` entry whose recorded owner
/// CSpace root is dead. Called from the reclaim drain points
/// (`drain_pending_reclaim`, `destroy_cspace{,_handle}` tails) with no
/// locks held; returns entries swept this pass.
///
/// Lawful teardown per entry state — the apex/F-11 broker state machine
/// applied at handoff scope, never bypassed:
///
///   * `active` + driver-programmed state (`entry_driven`): the device
///     was driven for the dead owner — `revoke_device` performs the
///     Bound/Active→Revoked ceremony (domain unmap+flush BEFORE
///     observability, armed-queue fault probe, MMIO reset), then the
///     entry is tombstoned: `owner`/`handed_off` cleared, `window`,
///     `queues`, `iommu_domain`, `fault_observed` dropped. Re-issue is
///     refused at the `active` gate — the truthful verdict for a reset
///     device (re-provisioning is the broker's `Revoked→Provisioned`
///     transition, which has no syscall surface today). The slot is NOT
///     freed: a recycled index would let stale bearer caps (no
///     generation) alias a re-registered device.
///   * `active` + nothing programmed (`!entry_driven`): the cap was
///     delivered but the owner never mapped or armed anything — the
///     `release_provisioned` analogue (Provisioned→Unprovisioned: lawful
///     exit for a session that was never driven, no hardware ceremony).
///     Attribution and the mint-once latch are cleared; the device stays
///     `active` and keeps its provision-time `iommu_domain` (audit:
///     `SMOKE_MANAGER` domain bindings are device/boot-lifetime, never
///     owner-keyed — no recorded window ⇒ provably no mappings). A LIVE
///     owner can then `SYS_VIRTIO_BIND` the device — the dead owner's
///     latch can never bar re-issue.
///   * `!active`: the device already exited lawfully (owner self-revoked
///     before dying). No second hardware ceremony on a quiesced device —
///     bookkeeping clear only.
///
/// Mint-once policy (task item 3): the latch is owner-scoped and is
/// *cleared on sweep*. Between owner death and the next drain point a
/// bind still refuses `AlreadyHandedOff` — bounded by the drain cadence
/// (`drain_pending_reclaim` runs at every `SYS_CNODE_REVOKE` /
/// `SYS_PROCESS_EXIT` head) and fail-closed, since minting before
/// teardown could hand a live caller a device whose stale translations
/// still point at the dead owner's frames.
///
/// Lock discipline — `CAP_SPACE` → `VIRTIO_DEVICES` is the only legal
/// direction (`bind_virtio_to_cnode_slot` takes the table inside the
/// space hold): candidates are snapshotted under the table lock alone,
/// `cspace_root_live` probes CAP_SPACE with nothing held, and the
/// teardown helpers re-take the table per step. Same shape as
/// `sweep_dead_owner_vspaces`.
pub fn sweep_dead_virtio_devices() -> usize {
    if VIRTIO_SWEEP_ACTIVE.swap(true, core::sync::atomic::Ordering::AcqRel) {
        return 0;
    }
    let mut candidates = [(0u64, OWNER_ROOT_NONE); MAX_VIRTIO_DEVICES];
    let mut count = 0usize;
    {
        let table = VIRTIO_DEVICES.lock();
        for (idx, slot) in table.iter().enumerate() {
            let Some(entry) = slot else { continue };
            if entry.owner_cspace_root == OWNER_ROOT_NONE {
                continue;
            }
            candidates[count] = (idx as u64, entry.owner_cspace_root);
            count += 1;
        }
    }
    let mut swept = 0usize;
    for &(handle, owner) in candidates[..count].iter() {
        // Generation-exact verdict (L13-6): a recycled slot id cannot
        // keep the stamped generation alive — the dead owner's entry is
        // reclaimed now, never deferred to the re-occupant's teardown
        // and never a claim on the wrong owner (teardown below is
        // identity-gated on the same handle).
        if crate::cap::space::cspace_root_live(owner) {
            continue;
        }
        if sweep_dead_owner_entry(handle, owner) {
            swept += 1;
        }
    }
    VIRTIO_SWEEP_ACTIVE.store(false, core::sync::atomic::Ordering::Release);
    swept
}

/// Per-candidate teardown. `owner` is the snapshotted dead root handle:
/// every mutation is identity-gated on `entry.owner_cspace_root == owner`
/// — a full `(id, generation)` compare — so a slot re-attributed between
/// snapshot and teardown, or one stamped for a different generation of
/// the same root id, is never touched.
fn sweep_dead_owner_entry(handle: u64, owner: ObjectHandle) -> bool {
    enum Action {
        Skip,
        TombstoneOnly,
        Revoke,
        Release,
    }
    let idx = handle as usize;
    let action = {
        let table = VIRTIO_DEVICES.lock();
        match table.get(idx).and_then(Option::as_ref) {
            Some(entry) if entry.owner_cspace_root == owner => {
                if !entry.active {
                    Action::TombstoneOnly
                } else if entry_driven(entry) {
                    Action::Revoke
                } else {
                    Action::Release
                }
            }
            // Slot retired or re-attributed — nothing lawful to do.
            _ => Action::Skip,
        }
    };
    match action {
        Action::Skip => false,
        Action::TombstoneOnly => {
            tombstone_dead_entry(handle, owner);
            true
        }
        Action::Revoke => {
            // Teardown is fail-closed: even an OrderingViolation return
            // (missing fault evidence) still ran unmap+flush and reset —
            // the bookkeeping clear is lawful either way.
            let _ = revoke_device(handle);
            tombstone_dead_entry(handle, owner);
            crate::serial_println!(
                "[L13] virtio owner-death sweep: handle={} owner={:#x}.gen{} transition=revoke",
                handle,
                owner.id,
                owner.generation
            );
            true
        }
        Action::Release => {
            release_dead_entry(handle, owner);
            crate::serial_println!(
                "[L13] virtio owner-death sweep: handle={} owner={:#x}.gen{} transition=release",
                handle,
                owner.id,
                owner.generation
            );
            true
        }
    }
}

/// Post-revocation tombstone — identity-gated bookkeeping clear. The
/// mint-once latch dies with the revoked device; `active` is forced
/// false as the tombstone invariant (the revoke already left it false;
/// the `!active` arm confirms it).
fn tombstone_dead_entry(handle: u64, owner: ObjectHandle) {
    let mut table = VIRTIO_DEVICES.lock();
    let Some(entry) = table
        .get_mut(handle as usize)
        .and_then(Option::as_mut)
    else {
        return;
    };
    if entry.owner_cspace_root != owner {
        return;
    }
    entry.active = false;
    entry.handed_off = false;
    entry.owner_cspace_root = OWNER_ROOT_NONE;
    entry.window = None;
    entry.queues = [None; MAX_TRACKED_QUEUES];
    #[cfg(feature = "iommu-program")]
    {
        entry.iommu_domain = None;
    }
    #[cfg(all(feature = "iommu-program", feature = "pci-program"))]
    {
        entry.fault_observed = None;
    }
}

/// Release arm (Provisioned→Unprovisioned analogue): attribution and the
/// mint-once latch die with the dead owner; the device stays registered
/// and `active` — never driven, so no hardware ceremony applies and a
/// live owner may re-bind it. `window`/`queues` are provably empty
/// (`!entry_driven` selected this arm); cleared anyway — cheap and the
/// invariant is written down, not assumed.
fn release_dead_entry(handle: u64, owner: ObjectHandle) {
    let mut table = VIRTIO_DEVICES.lock();
    let Some(entry) = table
        .get_mut(handle as usize)
        .and_then(Option::as_mut)
    else {
        return;
    };
    if entry.owner_cspace_root != owner {
        return;
    }
    entry.handed_off = false;
    entry.owner_cspace_root = OWNER_ROOT_NONE;
    entry.window = None;
    entry.queues = [None; MAX_TRACKED_QUEUES];
}
