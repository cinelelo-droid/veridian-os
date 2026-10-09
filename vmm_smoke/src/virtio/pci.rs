//! virtio-pci device model core (P31-R2 / P31-R3).
//!
//! Placement rulings, verbatim:
//!
//! - **All virtio configuration structures live in an I/O-port BAR** —
//!   common-cfg / ISR / device-cfg decode at `BAR0` (256 B) so guest
//!   accesses arrive as fully-decoded `Io` exits (`port|size<<16|write<<24`
//!   in R8, value in R9). The only guest MMIO is the notification
//!   doorbell: `BAR1` is a *memory* BAR whose pages are never
//!   `GMEM_MAP`ped — a guest write there is an `Npf` exit whose GPA
//!   identifies the queue (`notify_off_multiplier` = one page per queue).
//!   Any other `Npf` stays fatal.
//! - **MSI-X only** — one table entry per queue plus one for config; the
//!   table/PBA live in `BAR3`, a RAM-backed BAR page (guest writes land
//!   in memory, no exit). The model re-reads the table lazily at
//!   injection time and on the `PCI_COMMAND` / MSI-X-enable write path
//!   (the re-read is the read itself — nothing is cached); masking is
//!   honoured by dropping to the PBA bit, never by an interrupt.
//! - **Negotiation per spec §3.1.1** — `FEATURES_OK` is refused (the bit
//!   simply does not set) when the driver's mask holds bits not offered
//!   or misses `VIRTIO_F_VERSION_1`; ordering violations and writes past
//!   the negotiation lock drive `DEVICE_NEEDS_RESET` (status bit 6).
//!   Offered: `VIRTIO_F_VERSION_1 | VIRTIO_F_INDIRECT_DESC |
//!   VIRTIO_F_EVENT_IDX` plus per-device bits; `VIRTIO_F_RING_PACKED` is
//!   never offered (PQ-00 / P31-R4).
//!
//! The I/O BAR layout: `common-cfg` at 0x00 (56 B), ISR at 0x38,
//! device-cfg at 0x40 (`device_cfg.len()` bytes). The BAR0 image is 256 B
//! — the DQ-31-1 capacity bound (`MAX_IO_INTERCEPTS` × ≤4 B entries)
//! counts against this span at K-run time, not here.

#![forbid(unsafe_code)]
#![allow(clippy::too_many_arguments)]

// `super::` paths — this module is mounted under `vmm_smoke::virtio`
// and under `crate::vmm_virtio` in the host pin suite.
use super::guestmem::{GuestMem, MemError};
use super::queue::{AvailChain, QueueFeatures, QueueLayout, SplitQueue, ValidatedDesc, VirtqError};
use core::cell::Cell;

/// virtio PCI vendor id.
pub const PCI_VENDOR_VIRTIO: u16 = 0x1AF4;

/// PCI config-space offsets this model decodes.
pub const CFG_VENDOR: usize = 0x00;
/// Device id (non-transitional: `0x1040 + virtio device type`).
pub const CFG_DEVICE_ID: usize = 0x02;
/// `PCI_COMMAND`.
pub const CFG_COMMAND: usize = 0x04;
/// `PCI_STATUS` (bit 4 = capabilities list present).
pub const CFG_STATUS: usize = 0x06;
/// Revision id (1 for non-transitional).
pub const CFG_REVISION: usize = 0x08;
/// Class code bytes (`prog_if`, `subclass`, `class` at 0x09..0x0C).
pub const CFG_CLASS: usize = 0x09;
/// Header type.
pub const CFG_HEADER_TYPE: usize = 0x0E;
/// BARs at 0x10..0x28.
pub const CFG_BAR0: usize = 0x10;
/// Subsystem vendor.
pub const CFG_SUBSYS_VENDOR: usize = 0x2C;
/// Subsystem device id.
pub const CFG_SUBSYS_ID: usize = 0x2E;
/// Capabilities pointer.
pub const CFG_CAP_PTR: usize = 0x34;
/// Interrupt line (unused — MSI-X only).
pub const CFG_IRQ_LINE: usize = 0x3C;
/// Interrupt pin (0 = no INTx).
pub const CFG_IRQ_PIN: usize = 0x3D;

/// PCI_COMMAND bit 0 — I/O-space decode enable.
pub const PCI_COMMAND_IO: u16 = 1;
/// PCI_COMMAND bit 1 — memory-space decode enable.
pub const PCI_COMMAND_MEM: u16 = 2;
/// PCI_COMMAND bit 2 — bus-master enable.
pub const PCI_COMMAND_BUS_MASTER: u16 = 4;
/// PCI_COMMAND bit 10 — INTx disable (always effectively set: no INTx).
pub const PCI_COMMAND_INTX_DISABLE: u16 = 1 << 10;
/// Writable PCI_COMMAND bits.
pub const PCI_COMMAND_WRITABLE: u16 = 0x0007 | PCI_COMMAND_INTX_DISABLE;

/// PCI_STATUS bit 4 — capability list present.
pub const PCI_STATUS_CAP_LIST: u16 = 1 << 4;

/// Vendor-specific PCI capability id (the `virtio_pci_cap` family).
pub const PCI_CAP_VNDR: u8 = 0x09;
/// MSI-X capability id.
pub const PCI_CAP_MSIX: u8 = 0x11;

/// `virtio_pci_cap.cfg_type`: device-common configuration.
pub const VIRTIO_PCI_CAP_COMMON_CFG: u8 = 1;
/// `cfg_type`: notification region.
pub const VIRTIO_PCI_CAP_NOTIFY_CFG: u8 = 2;
/// `cfg_type`: ISR status.
pub const VIRTIO_PCI_CAP_ISR_CFG: u8 = 3;
/// `cfg_type`: device-specific configuration.
pub const VIRTIO_PCI_CAP_DEVICE_CFG: u8 = 4;
/// `cfg_type`: PCI alternate access (never emitted by this model).
pub const VIRTIO_PCI_CAP_PCI_CFG: u8 = 5;

/// Config-space image size emulated (one function, type-0 header).
pub const CFG_SPACE_BYTES: usize = 256;
/// Capability-list head offset.
pub const CAP_MSIX_OFF: usize = 0x40;
/// `virtio_pci_cap` for the common configuration.
pub const CAP_COMMON_OFF: usize = 0x50;
/// `virtio_pci_notify_cap` (the 20-byte flavour).
pub const CAP_NOTIFY_OFF: usize = 0x60;
/// `virtio_pci_cap` for the ISR register.
pub const CAP_ISR_OFF: usize = 0x74;
/// `virtio_pci_cap` for the device-specific configuration.
pub const CAP_DEVICE_OFF: usize = 0x84;

/// The I/O BAR index carrying common-cfg / ISR / device-cfg (P31-R2).
pub const IO_BAR: usize = 0;
/// I/O BAR size (256 B decode window).
pub const IO_BAR_BYTES: u32 = 256;
/// The memory BAR index carrying the notification region — never mapped.
pub const NOTIFY_BAR: usize = 1;
/// The RAM-backed BAR index carrying the MSI-X table + PBA.
pub const MSIX_BAR: usize = 3;
/// MSI-X BAR size (one page: table at 0, PBA at `MSIX_PBA_OFF`).
pub const MSIX_BAR_BYTES: u32 = 0x1000;
/// PBA offset inside the MSI-X BAR (8-aligned, after the table).
pub const MSIX_PBA_OFF: u32 = 0x800;

/// Common-cfg offset inside the I/O BAR.
pub const COMMON_OFF: u32 = 0x00;
/// Common-cfg byte length (spec §4.1.4.3 `virtio_pci_common_cfg`).
pub const COMMON_LEN: u32 = 56;
/// ISR offset inside the I/O BAR.
pub const ISR_OFF: u32 = 0x38;
/// ISR byte length.
pub const ISR_LEN: u32 = 1;
/// Device-cfg offset inside the I/O BAR.
pub const DEVCFG_OFF: u32 = 0x40;

/// `notify_off_multiplier` — one page per queue (P31-R2).
pub const NOTIFY_MULTIPLIER: u32 = 0x1000;
/// Bytes of one queue's notify element actually decoded (a u32 write).
pub const NOTIFY_ELEM_BYTES: u64 = 4;

/// `virtio_pci_common_cfg` field offsets (spec §4.1.4.3.1).
pub const REG_DEVICE_FEATURE_SELECT: usize = 0x00;
/// Device feature window (ro to driver).
pub const REG_DEVICE_FEATURE: usize = 0x04;
/// Driver feature window select.
pub const REG_DRIVER_FEATURE_SELECT: usize = 0x08;
/// Driver feature window.
pub const REG_DRIVER_FEATURE: usize = 0x0C;
/// Config-change MSI-X vector.
pub const REG_MSIX_CONFIG: usize = 0x10;
/// Queue count (ro).
pub const REG_NUM_QUEUES: usize = 0x12;
/// Device status byte.
pub const REG_DEVICE_STATUS: usize = 0x14;
/// Config generation (ro).
pub const REG_CONFIG_GENERATION: usize = 0x15;
/// Queue select.
pub const REG_QUEUE_SELECT: usize = 0x16;
/// Selected queue size.
pub const REG_QUEUE_SIZE: usize = 0x18;
/// Selected queue MSI-X vector.
pub const REG_QUEUE_MSIX_VECTOR: usize = 0x1A;
/// Selected queue enable.
pub const REG_QUEUE_ENABLE: usize = 0x1C;
/// Selected queue notify offset (ro — `queue_notify_off`).
pub const REG_QUEUE_NOTIFY_OFF: usize = 0x1E;
/// Selected queue descriptor-table GPA.
pub const REG_QUEUE_DESC: usize = 0x20;
/// Selected queue available-ring GPA.
pub const REG_QUEUE_AVAIL: usize = 0x28;
/// Selected queue used-ring GPA.
pub const REG_QUEUE_USED: usize = 0x30;

/// `device_status` bit assignments (spec §2.1).
pub const STATUS_ACKNOWLEDGE: u8 = 1;
/// Driver knows how to drive the device.
pub const STATUS_DRIVER: u8 = 2;
/// Driver is set up and ready.
pub const STATUS_DRIVER_OK: u8 = 4;
/// Feature negotiation finished.
pub const STATUS_FEATURES_OK: u8 = 8;
/// Device-owned: unrecoverable, needs reset before reuse.
pub const STATUS_NEEDS_RESET: u8 = 0x40;
/// Device-owned: fatal.
pub const STATUS_FAILED: u8 = 0x80;
/// Bits the driver is allowed to write.
pub const STATUS_DRIVER_WRITABLE: u8 =
    STATUS_ACKNOWLEDGE | STATUS_DRIVER | STATUS_DRIVER_OK | STATUS_FEATURES_OK;
/// Bits only the device sets.
pub const STATUS_DEVICE_OWNED: u8 = STATUS_NEEDS_RESET | STATUS_FAILED;

/// ISR bit: a queue used-buffer interrupt is pending.
pub const ISR_QUEUE: u8 = 1;
/// ISR bit: device-configuration changed.
pub const ISR_CONFIG: u8 = 2;

/// `VIRTIO_F_INDIRECT_DESC` (bit 28).
pub const VIRTIO_F_INDIRECT_DESC: u64 = 1 << 28;
/// `VIRTIO_F_EVENT_IDX` (bit 29).
pub const VIRTIO_F_EVENT_IDX: u64 = 1 << 29;
/// `VIRTIO_F_VERSION_1` (bit 32) — always offered, required to be acked.
pub const VIRTIO_F_VERSION_1: u64 = 1 << 32;
/// `VIRTIO_F_ACCESS_PLATFORM` (bit 33) — never offered (no IOMMU-in-guest).
pub const VIRTIO_F_ACCESS_PLATFORM: u64 = 1 << 33;
/// `VIRTIO_F_RING_PACKED` (bit 34) — never offered (PQ-00).
pub const VIRTIO_F_RING_PACKED: u64 = 1 << 34;
/// `VIRTIO_F_IN_ORDER` (bit 35) — never offered.
pub const VIRTIO_F_IN_ORDER: u64 = 1 << 35;
/// `VIRTIO_F_NOTIFICATION_DATA` (bit 38) — never offered.
pub const VIRTIO_F_NOTIFICATION_DATA: u64 = 1 << 38;

/// Bits every device on this transport offers.
pub const TRANSPORT_FEATURES: u64 =
    VIRTIO_F_VERSION_1 | VIRTIO_F_INDIRECT_DESC | VIRTIO_F_EVENT_IDX;

/// MSI-X vector meaning "not assigned".
pub const MSIX_VECTOR_NONE: u16 = 0xFFFF;

/// A programmed decode, reserved even before COMMAND enables it.
/// Zero means unassigned; the carrier rejects cross-function overlaps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BarRegion {
    pub device: u8,
    pub bar: u8,
    pub base: u64,
    pub len: u64,
    pub memory: bool,
}

impl BarRegion {
    pub fn conflicts(self, other: Self) -> bool {
        self.base != 0
            && other.base != 0
            && self.memory == other.memory
            && (self.device, self.bar) != (other.device, other.bar)
            && self.base < other.base.saturating_add(other.len)
            && other.base < self.base.saturating_add(self.len)
    }
}

/// Named transport-level errors. Queue-surface violations arrive as
/// [`VirtioPciError::Queue`] carrying the [`VirtqError`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VirtioPciError {
    /// `Io` exit routed here while `PCI_COMMAND.IO` is clear or the I/O
    /// BAR is unassigned — decode would not have happened in hardware.
    IoDecodeDisabled,
    /// `Npf` routed here while `PCI_COMMAND.MEM` is clear or the notify
    /// BAR is unassigned.
    MemDecodeDisabled,
    /// `Io` port is not inside the I/O BAR window.
    IoPortOutOfRange { port: u16 },
    /// Access size outside {1,2,4} (the row-58 intercept bound).
    BadAccessSize { size: u8 },
    /// PCI config access outside the 256-byte image.
    CfgOffsetOutOfRange { offset: u16 },
    /// `queue_select` ≥ `num_queues`.
    QueueSelectOutOfRange { sel: u16 },
    /// `queue_size` write of 0 or > the queue's max.
    QueueSizeInvalid { size: u16, max: u16 },
    /// `queue_desc`/`avail`/`used`/`size`/`enable` written while
    /// `queue_enable` is live (spec: driver MUST NOT).
    QueueWriteWhileEnabled { qsel: u16 },
    /// `queue_enable` written with a value other than 1.
    QueueEnableBadValue { value: u16 },
    /// `queue_enable` before `FEATURES_OK` was accepted (spec: MUST NOT).
    QueueEnableTooEarly,
    /// Queue-enable layout failed the [`QueueLayout`] validation set.
    QueueLayout { source: VirtqError },
    /// Driver tried to clear a status bit without a reset write.
    StatusBitClear { cleared: u8 },
    /// Status progression skipped a step (`FEATURES_OK` before `DRIVER`,
    /// `DRIVER_OK` before `FEATURES_OK`).
    StatusOrdering { from: u8, to: u8 },
    /// `FEATURES_OK` withheld: driver mask has bits not offered, or lacks
    /// `VIRTIO_F_VERSION_1`. Spec rejection — no `NEEDS_RESET`.
    FeaturesRejected,
    /// `driver_feature` written after `FEATURES_OK` was accepted.
    FeaturesLocked,
    /// Non-reset write while `NEEDS_RESET`/`FAILED` is set.
    DeviceNeedsReset,
    /// Doorbell GPA outside the notify BAR window, or past the queue's
    /// notify element within its page.
    NotifyGpaOutOfRange { gpa: u64 },
    /// Doorbell on a queue with no live engine (`queue_enable` never ran).
    NotifyUnconfiguredQueue { qid: u16 },
    /// MSI-X table/PBA read or write failed inside guest RAM.
    MsixMem { source: MemError },
    /// Direct table consults must stay inside the declared table.
    MsixVectorOutOfRange { vector: u16 },
    /// A queue-surface violation (`VirtqError` from the engine).
    Queue(VirtqError),
}

impl core::fmt::Display for VirtioPciError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        use VirtioPciError::*;
        let s = match self {
            IoDecodeDisabled => "io decode disabled",
            MemDecodeDisabled => "memory decode disabled",
            IoPortOutOfRange { .. } => "io port out of BAR window",
            BadAccessSize { .. } => "bad io access size",
            CfgOffsetOutOfRange { .. } => "config offset out of range",
            QueueSelectOutOfRange { .. } => "queue_select out of range",
            QueueSizeInvalid { .. } => "queue_size invalid",
            QueueWriteWhileEnabled { .. } => "queue field written while enabled",
            QueueEnableBadValue { .. } => "queue_enable bad value",
            QueueEnableTooEarly => "queue_enable before FEATURES_OK",
            QueueLayout { .. } => "queue layout invalid",
            StatusBitClear { .. } => "status bit clear without reset",
            StatusOrdering { .. } => "status ordering violation",
            FeaturesRejected => "FEATURES_OK rejected",
            FeaturesLocked => "feature write after FEATURES_OK",
            DeviceNeedsReset => "device needs reset",
            NotifyGpaOutOfRange { .. } => "doorbell gpa out of range",
            NotifyUnconfiguredQueue { .. } => "doorbell on unconfigured queue",
            MsixMem { .. } => "msi-x table access failed",
            MsixVectorOutOfRange { .. } => "msi-x vector outside table",
            Queue(_) => "queue error",
        };
        f.write_str(s)
    }
}

/// MSI-X injection decision the model hands back to the VMM (which owns
/// the `SYS_VM_INJECT_INTERRUPT` call).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InjectDecision {
    /// Deliver the MSI-X message `{addr, data}` to the guest.
    Inject { addr: u64, data: u32 },
    /// Vector or function masked — the PBA bit was set instead.
    Masked,
    /// `0xFFFF` or beyond the MSI-X table — no delivery possible.
    Unmapped,
    /// MSI-X enable or `PCI_COMMAND.MEM`/`PCI_COMMAND.BUS_MASTER` is clear.
    Disabled,
}

/// Result of a doorbell dispatch: the queue hit and (if a chain popped)
/// its head + validated-descriptor count in the caller's scratch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DoorbellOutcome {
    /// Queue index the GPA decoded to.
    pub qid: u16,
    /// `Some(chain)` when a descriptor chain was acquired.
    pub chain: Option<AvailChain>,
}

/// Per-queue register + runtime state.
#[derive(Debug)]
pub struct QueueSlot {
    size: u16,
    max_size: u16,
    msix_vector: u16,
    desc: u64,
    avail: u64,
    used: u64,
    engine: Option<SplitQueue>,
}

impl QueueSlot {
    const fn new(max_size: u16) -> Self {
        Self {
            size: max_size,
            max_size,
            msix_vector: MSIX_VECTOR_NONE,
            desc: 0,
            avail: 0,
            used: 0,
            engine: None,
        }
    }

    /// The queue's programmed MSI-X vector -- `MSIX_VECTOR_NONE`
    /// until the driver assigns one (W14: the leg's vector-
    /// assignment census reads it).
    pub fn msix_vector(&self) -> u16 {
        self.msix_vector
    }
}

/// The virtio-pci device-model core. `NQ` is the queue count; device
/// models (31.3+) own the device-cfg bytes and consume doorbell hits.
///
/// The notify BAR is deliberately never mapped into guest RAM — its GPA
/// window is the doorbell decode space (P31-R2). `ram_len` is the guest
/// RAM extent the queue-enable validation checks layouts against.
#[derive(Debug)]
pub struct VirtioPciDevice<'a, const NQ: usize> {
    cfg: [u8; CFG_SPACE_BYTES],
    bar_probe: [bool; 6],
    bar_size: [u32; 6],
    bar_is_64: [bool; 6],
    io_bar: usize,
    notify_bar: usize,
    msix_bar: usize,
    status: u8,
    config_generation: u8,
    device_feature_select: u32,
    driver_feature_select: u32,
    driver_features: u64,
    /// A nonzero driver_feature write at select ≥ 2 — participates in the
    /// FEATURES_OK subset check without widening the mask.
    driver_features_beyond: bool,
    features_ok_accepted: bool,
    msix_config_vector: u16,
    queue_select: u16,
    queues: [QueueSlot; NQ],
    offered: u64,
    isr: u8,
    device_cfg: &'a [u8],
    ram_len: u64,
    /// W14 census: MSI-X table-entry reads the model performed
    /// (one per `msix_decide` consult -- the honest read side of
    /// the RAM-backed table) and PBA bits latched on masked
    /// decisions. `Cell` because the table read runs under `&self`.
    msix_tbl_rd: Cell<u64>,
    msix_pba_set: Cell<u64>,
}

impl<'a, const NQ: usize> VirtioPciDevice<'a, NQ> {
    /// Build the device image: PCI header + capability list (MSI-X then
    /// the four `virtio_pci_cap` entries), BARs decoded but unassigned.
    ///
    /// `pci_device_id` is `0x1040 + virtio type` for non-transitional;
    /// `class_code` is the 24-bit `{class,subclass,prog_if}` value;
    /// `device_features` are the per-device bits OR'd onto
    /// [`TRANSPORT_FEATURES`]; `queue_max_size` is each queue's maximum
    /// (power of two, ≤ `queue::MAX_QSIZE`).
    #[must_use]
    pub fn new(
        pci_device_id: u16,
        class_code: u32,
        device_cfg: &'a [u8],
        device_features: u64,
        queue_max_size: u16,
        ram_len: u64,
    ) -> Self {
        // Table before PBA; device config inside the 256-byte IO BAR.
        assert!(NQ > 0 && NQ < 128 && device_cfg.len() <= 192);
        let mut cfg = [0u8; CFG_SPACE_BYTES];
        cfg[CFG_VENDOR..CFG_VENDOR + 2].copy_from_slice(&PCI_VENDOR_VIRTIO.to_le_bytes());
        cfg[CFG_DEVICE_ID..CFG_DEVICE_ID + 2].copy_from_slice(&pci_device_id.to_le_bytes());
        cfg[CFG_COMMAND..CFG_COMMAND + 2].copy_from_slice(&0u16.to_le_bytes());
        cfg[CFG_STATUS..CFG_STATUS + 2].copy_from_slice(&PCI_STATUS_CAP_LIST.to_le_bytes());
        cfg[CFG_REVISION] = 1;
        cfg[CFG_CLASS] = (class_code & 0xFF) as u8;
        cfg[CFG_CLASS + 1] = ((class_code >> 8) & 0xFF) as u8;
        cfg[CFG_CLASS + 2] = ((class_code >> 16) & 0xFF) as u8;
        cfg[CFG_HEADER_TYPE] = 0;
        cfg[CFG_SUBSYS_VENDOR..CFG_SUBSYS_VENDOR + 2]
            .copy_from_slice(&PCI_VENDOR_VIRTIO.to_le_bytes());
        // Non-transitional: subsystem device id = 0x0040 + virtio type
        // (pci_device_id - 0x1000).
        let subsys = pci_device_id.wrapping_sub(0x1000);
        cfg[CFG_SUBSYS_ID..CFG_SUBSYS_ID + 2].copy_from_slice(&subsys.to_le_bytes());
        cfg[CFG_CAP_PTR] = CAP_MSIX_OFF as u8;
        cfg[CFG_IRQ_LINE] = 0xFF;
        cfg[CFG_IRQ_PIN] = 0;

        let nvec = NQ + 1; // one per queue + one for config
        let notify_len = (NQ as u64 * NOTIFY_MULTIPLIER as u64).next_power_of_two() as u32;
        let mut bar_size = [0u32; 6];
        let mut bar_is_64 = [false; 6];
        bar_size[IO_BAR] = IO_BAR_BYTES;
        bar_size[NOTIFY_BAR] = notify_len;
        bar_is_64[NOTIFY_BAR] = true;
        bar_size[MSIX_BAR] = MSIX_BAR_BYTES;
        // BAR type fields: BAR0 I/O (bit0=1); BAR1 64-bit mem (bits2:1=10);
        // BAR3 32-bit mem. Values combine base and type on read.
        cfg[CFG_BAR0 + 4 * IO_BAR] = 0x01;
        cfg[CFG_BAR0 + 4 * NOTIFY_BAR] = 0x04;
        cfg[CFG_BAR0 + 4 * MSIX_BAR] = 0x00;

        // MSI-X capability @ CAP_MSIX_OFF: {id, next, msg_ctrl, table, pba}.
        cfg[CAP_MSIX_OFF] = PCI_CAP_MSIX;
        cfg[CAP_MSIX_OFF + 1] = CAP_COMMON_OFF as u8;
        cfg[CAP_MSIX_OFF + 2..CAP_MSIX_OFF + 4]
            .copy_from_slice(&((nvec as u16 - 1) & 0x07FF).to_le_bytes());
        let table_field = MSIX_BAR as u32; // BIR, offset 0
        let pba_field = (MSIX_PBA_OFF & !0x7) | MSIX_BAR as u32;
        cfg[CAP_MSIX_OFF + 4..CAP_MSIX_OFF + 8].copy_from_slice(&table_field.to_le_bytes());
        cfg[CAP_MSIX_OFF + 8..CAP_MSIX_OFF + 12].copy_from_slice(&pba_field.to_le_bytes());

        // virtio_pci_cap chain — {vndr, next, cap_len, cfg_type, bar, pad,
        // offset, length}; the notify cap is 20 B (multiplier tail).
        // The notify cap's `length` is the whole doorbell region's byte
        // span (one element * multiplier * queue count), not one
        // element: linux maps it wholly at probe when it fits a page
        // and otherwise validates `queue_notify_off * multiplier +
        // elem_len <= length` per queue inside
        // `vp_modern_map_vq_notify` -- a 4-byte length let queue 0
        // pass (2 <= 4) but wedged every queue > 0
        // (`0x1000 * q + 2 > 4` -> -ENOMEM -> probe FAILED after the
        // first queue's full setup), which is exactly the w19 census
        // signature (q0 programmed, q1 verified, `qen=0`, status
        // 0x8b).
        let common_cap = cap_bytes(
            CAP_NOTIFY_OFF as u8,
            VIRTIO_PCI_CAP_COMMON_CFG,
            IO_BAR as u8,
            COMMON_OFF,
            COMMON_LEN,
        );
        cfg[CAP_COMMON_OFF..CAP_COMMON_OFF + 16].copy_from_slice(&common_cap);
        let mut notify_cap = cap_bytes(
            CAP_ISR_OFF as u8,
            VIRTIO_PCI_CAP_NOTIFY_CFG,
            NOTIFY_BAR as u8,
            0,
            notify_len,
        );
        notify_cap[2] = 20;
        cfg[CAP_NOTIFY_OFF..CAP_NOTIFY_OFF + 16].copy_from_slice(&notify_cap);
        cfg[CAP_NOTIFY_OFF + 16..CAP_NOTIFY_OFF + 20]
            .copy_from_slice(&NOTIFY_MULTIPLIER.to_le_bytes());
        let isr_cap = cap_bytes(
            CAP_DEVICE_OFF as u8,
            VIRTIO_PCI_CAP_ISR_CFG,
            IO_BAR as u8,
            ISR_OFF,
            ISR_LEN,
        );
        cfg[CAP_ISR_OFF..CAP_ISR_OFF + 16].copy_from_slice(&isr_cap);
        if !device_cfg.is_empty() {
            // A zero-length device-cfg region is emitted as NO cap at
            // all (the chain ends at isr) -- the virtio-pci spec
            // allows the cap's absence, and a length-0 descriptor is
            // invalid: virtio-rng has no device-specific config, so
            // `device_cfg` arrives empty here and a literal emit left
            // the guest rejecting `bad capability len 0` at probe.
            let dev_cap = cap_bytes(
                0,
                VIRTIO_PCI_CAP_DEVICE_CFG,
                IO_BAR as u8,
                DEVCFG_OFF,
                device_cfg.len() as u32,
            );
            cfg[CAP_DEVICE_OFF..CAP_DEVICE_OFF + 16].copy_from_slice(&dev_cap);
        } else {
            cfg[CAP_ISR_OFF + 1] = 0;
        }

        Self {
            cfg,
            bar_probe: [false; 6],
            bar_size,
            bar_is_64,
            io_bar: IO_BAR,
            notify_bar: NOTIFY_BAR,
            msix_bar: MSIX_BAR,
            status: 0,
            config_generation: 0,
            device_feature_select: 0,
            driver_feature_select: 0,
            driver_features: 0,
            driver_features_beyond: false,
            features_ok_accepted: false,
            msix_config_vector: MSIX_VECTOR_NONE,
            queue_select: 0,
            queues: core::array::from_fn(|_| QueueSlot::new(queue_max_size)),
            offered: TRANSPORT_FEATURES | device_features,
            isr: 0,
            device_cfg,
            ram_len,
            msix_tbl_rd: Cell::new(0),
            msix_pba_set: Cell::new(0),
        }
    }

    // ── config-space image ──────────────────────────────────────────

    /// The BAR index owning config dword `bar` — `bar` itself, or the
    /// preceding index when `bar` is the high dword of a 64-bit BAR.
    fn bar_owner(&self, bar: usize) -> Option<usize> {
        if self.bar_size[bar] != 0 {
            Some(bar)
        } else if bar > 0 && self.bar_is_64[bar - 1] && self.bar_size[bar - 1] != 0 {
            Some(bar - 1)
        } else {
            None
        }
    }

    /// Probe-read value for BAR `bar` given it is in probe mode — the
    /// ~(size-1) mask plus type bits (low dword) or the high half.
    fn bar_probe_value(&self, bar: usize, owner: usize) -> u32 {
        let size = u64::from(self.bar_size[owner]);
        let mask = !(size - 1);
        if self.bar_is_64[owner] && bar == owner + 1 {
            (mask >> 32) as u32
        } else {
            let type_bits = if owner == self.io_bar {
                0x01
            } else if self.bar_is_64[owner] {
                0x04
            } else {
                0x00
            };
            (mask as u32) | type_bits
        }
    }

    /// Read `size ∈ {1,2,4}` bytes at `offset` of the config image.
    /// BAR registers honor size-probe state; everything else is the image.
    pub fn cfg_read(&self, offset: u16, size: u8) -> Result<u32, VirtioPciError> {
        if size != 1 && size != 2 && size != 4 {
            return Err(VirtioPciError::BadAccessSize { size });
        }
        let off = usize::from(offset);
        let end = off
            .checked_add(usize::from(size))
            .ok_or(VirtioPciError::CfgOffsetOutOfRange { offset })?;
        if end > CFG_SPACE_BYTES {
            return Err(VirtioPciError::CfgOffsetOutOfRange { offset });
        }
        let mut buf = [0u8; 4];
        buf[..usize::from(size)].copy_from_slice(&self.cfg[off..end]);
        // BAR probe mode swaps image bytes for the size mask.
        for (i, b) in buf[..usize::from(size)].iter_mut().enumerate() {
            let at = off + i;
            if !(CFG_BAR0..CFG_BAR0 + 24).contains(&at) {
                continue;
            }
            let bar = (at - CFG_BAR0) / 4;
            if let Some(owner) = self.bar_owner(bar) {
                if self.bar_probe[bar] {
                    *b = self.bar_probe_value(bar, owner).to_le_bytes()[at % 4];
                }
            }
        }
        Ok(u32::from_le_bytes(buf))
    }

    /// Write `size ∈ {1,2,4}` bytes at `offset` of the config image.
    ///
    /// Writable surface: `PCI_COMMAND`, the six BARs (probe/base), and the
    /// MSI-X `msg_ctrl` word (function-mask + enable). Everything else is
    /// read-only and the write is dropped per PCI convention. Returns
    /// whether the BAR0 I/O decode enable state changed (the VMM may
    /// re-program `SYS_VM_SET_IO_INTERCEPT` on a transition).
    pub fn cfg_write(&mut self, offset: u16, size: u8, value: u32) -> Result<bool, VirtioPciError> {
        if size != 1 && size != 2 && size != 4 {
            return Err(VirtioPciError::BadAccessSize { size });
        }
        let off = usize::from(offset);
        let end = off
            .checked_add(usize::from(size))
            .ok_or(VirtioPciError::CfgOffsetOutOfRange { offset })?;
        if end > CFG_SPACE_BYTES {
            return Err(VirtioPciError::CfgOffsetOutOfRange { offset });
        }
        let was_io = self.io_decode_enabled();

        // Each dword owns a latch. Merge against committed bytes, then
        // apply size/type masks; partial writes retire the touched latch.
        for bar in 0..6 {
            if let Some((probe, stored)) = self.bar_update(&self.cfg, bar, off, size, value) {
                self.bar_probe[bar] = probe;
                if !probe {
                    let at = CFG_BAR0 + bar * 4;
                    self.cfg[at..at + 4].copy_from_slice(&stored.to_le_bytes());
                }
            }
        }

        let bytes = value.to_le_bytes();
        for i in 0..usize::from(size) {
            let at = off + i;
            let b = bytes[i];
            match at {
                // PCI_COMMAND lo byte: writable bits 0..2 (IO/MEM/BME).
                CFG_COMMAND => {
                    self.cfg[at] = (self.cfg[at] & !(PCI_COMMAND_WRITABLE as u8))
                        | (b & (PCI_COMMAND_WRITABLE as u8));
                }
                // PCI_COMMAND hi byte: bit 10 (INTx disable) = byte bit 2.
                x if x == CFG_COMMAND + 1 => {
                    let mask = (PCI_COMMAND_WRITABLE >> 8) as u8;
                    self.cfg[at] = (self.cfg[at] & !mask) | (b & mask);
                }
                // MSI-X msg_ctrl: only function-mask (14) + enable (15),
                // both in the high byte.
                x if x == CAP_MSIX_OFF + 3 => {
                    let mask = 0xC0u8;
                    self.cfg[at] = (self.cfg[at] & !mask) | (b & mask);
                }
                _ => {}
            }
        }
        Ok(self.io_decode_enabled() != was_io)
    }

    // ── BAR decode state ────────────────────────────────────────────

    fn bar_update(
        &self,
        cfg: &[u8; CFG_SPACE_BYTES],
        bar: usize,
        off: usize,
        size: u8,
        value: u32,
    ) -> Option<(bool, u32)> {
        let owner = self.bar_owner(bar)?;
        let at = CFG_BAR0 + bar * 4;
        let end = off + usize::from(size);
        if off >= at + 4 || end <= at {
            return None;
        }
        let low = bar == owner;
        let address = if !low {
            u32::MAX
        } else if owner == IO_BAR {
            !3
        } else {
            !15
        };
        // Probe ALL address bits. 0xffff_f000 is a legal page base.
        if off == at && size == 4 && value & address == address {
            return Some((true, 0));
        }
        let mut bytes: [u8; 4] = cfg[at..at + 4].try_into().unwrap();
        for i in 0..usize::from(size) {
            if (at..at + 4).contains(&(off + i)) {
                bytes[off + i - at] = value.to_le_bytes()[i];
            }
        }
        let mask64 = !(u64::from(self.bar_size[owner]) - 1);
        // This carrier claims a 16-bit x86 IO-port decode.
        let field = if !low {
            (mask64 >> 32) as u32
        } else if owner == IO_BAR {
            mask64 as u32 & 0x0000_fffc
        } else {
            mask64 as u32 & !15
        };
        let flags = if !low {
            0
        } else if owner == IO_BAR {
            1
        } else if self.bar_is_64[owner] {
            4
        } else {
            0
        };
        Some((false, (u32::from_le_bytes(bytes) & field) | flags))
    }

    /// Guest decodes: BAR3's internal pin is replaced by the guest shadow.
    /// BAR1 consumes BAR2, which never claims its own region.
    pub fn cfg_regions(&self, device: u8, msix_guest: u32) -> [BarRegion; 3] {
        self.cfg_regions_after(device, msix_guest, 0, 0, 0)
    }

    /// Preflight the same register transition without changing the device.
    pub fn cfg_regions_after(
        &self,
        device: u8,
        msix_guest: u32,
        offset: u16,
        size: u8,
        value: u32,
    ) -> [BarRegion; 3] {
        let mut cfg = self.cfg;
        cfg[CFG_BAR0 + 4 * MSIX_BAR..CFG_BAR0 + 4 * MSIX_BAR + 4]
            .copy_from_slice(&(msix_guest & !0xfff).to_le_bytes());
        if matches!(size, 1 | 2 | 4) {
            for bar in 0..6 {
                if let Some((false, stored)) =
                    self.bar_update(&cfg, bar, usize::from(offset), size, value)
                {
                    let at = CFG_BAR0 + 4 * bar;
                    cfg[at..at + 4].copy_from_slice(&stored.to_le_bytes());
                }
            }
        }
        [IO_BAR, NOTIFY_BAR, MSIX_BAR].map(|bar| {
            let at = CFG_BAR0 + bar * 4;
            let lo = u32::from_le_bytes(cfg[at..at + 4].try_into().unwrap());
            let hi = if self.bar_is_64[bar] {
                u32::from_le_bytes(cfg[at + 4..at + 8].try_into().unwrap())
            } else {
                0
            };
            BarRegion {
                device,
                bar: bar as u8,
                base: (u64::from(hi) << 32) | u64::from(lo & !(self.bar_size[bar] - 1)),
                len: u64::from(self.bar_size[bar]),
                memory: bar != IO_BAR,
            }
        })
    }

    /// Decoded base of `bar` (0 when unassigned); 64-bit BARs read the
    /// pair.
    #[must_use]
    pub fn bar_base(&self, bar: usize) -> u64 {
        if bar >= 6 || self.bar_size[bar] == 0 {
            return 0;
        }
        let off = CFG_BAR0 + 4 * bar;
        let lo = u32::from_le_bytes(self.cfg[off..off + 4].try_into().unwrap_or([0; 4]));
        if self.bar_is_64[bar] && bar + 1 < 6 {
            let hi = u32::from_le_bytes(self.cfg[off + 4..off + 8].try_into().unwrap_or([0; 4]));
            (u64::from(hi) << 32) | u64::from(lo & !(self.bar_size[bar] - 1))
        } else {
            u64::from(lo & !(self.bar_size[bar] - 1))
        }
    }

    /// `PCI_COMMAND.IO` set and the I/O BAR assigned.
    #[must_use]
    pub fn io_decode_enabled(&self) -> bool {
        self.command() & PCI_COMMAND_IO != 0 && self.bar_base(self.io_bar) != 0
    }

    /// `PCI_COMMAND.MEM` set.
    #[must_use]
    pub fn mem_decode_enabled(&self) -> bool {
        self.command() & PCI_COMMAND_MEM != 0
    }

    /// `PCI_COMMAND` raw value.
    #[must_use]
    pub fn command(&self) -> u16 {
        u16::from_le_bytes([self.cfg[CFG_COMMAND], self.cfg[CFG_COMMAND + 1]])
    }

    /// MSI-X enable bit (cap `msg_ctrl` bit 15).
    #[must_use]
    pub fn msix_enabled(&self) -> bool {
        let ctrl = u16::from_le_bytes([self.cfg[CAP_MSIX_OFF + 2], self.cfg[CAP_MSIX_OFF + 3]]);
        ctrl & 0x8000 != 0
    }

    /// MSI-X function mask (cap `msg_ctrl` bit 14).
    #[must_use]
    pub fn msix_function_masked(&self) -> bool {
        let ctrl = u16::from_le_bytes([self.cfg[CAP_MSIX_OFF + 2], self.cfg[CAP_MSIX_OFF + 3]]);
        ctrl & 0x4000 != 0
    }

    /// The I/O BAR's decoded base port.
    #[must_use]
    pub fn io_bar_base(&self) -> u16 {
        self.bar_base(self.io_bar) as u16
    }

    /// The notify BAR's decoded base GPA.
    #[must_use]
    pub fn notify_bar_base(&self) -> u64 {
        self.bar_base(self.notify_bar)
    }

    /// The MSI-X BAR's decoded base GPA.
    #[must_use]
    pub fn msix_bar_base(&self) -> u64 {
        self.bar_base(self.msix_bar)
    }

    /// MSI-X table GPA (`msix_bar` base + 0).
    #[must_use]
    pub fn msix_table_gpa(&self) -> u64 {
        self.msix_bar_base()
    }

    /// MSI-X PBA GPA (`msix_bar` base + [`MSIX_PBA_OFF`]).
    #[must_use]
    pub fn msix_pba_gpa(&self) -> u64 {
        self.msix_bar_base() + u64::from(MSIX_PBA_OFF)
    }

    // ── negotiation + status (authoritative fields) ─────────────────

    /// Raw `device_status` byte.
    #[must_use]
    pub fn device_status(&self) -> u8 {
        self.status
    }

    /// `DEVICE_NEEDS_RESET` (status bit 6) set?
    #[must_use]
    pub fn needs_reset(&self) -> bool {
        self.status & STATUS_NEEDS_RESET != 0
    }

    /// Feature bits offered to the driver.
    #[must_use]
    pub fn features_offered(&self) -> u64 {
        self.offered
    }

    /// The accepted driver mask (meaningful once `FEATURES_OK` holds).
    #[must_use]
    pub fn features_accepted(&self) -> u64 {
        if self.features_ok_accepted {
            self.driver_features & self.offered
        } else {
            0
        }
    }

    /// `FEATURES_OK` was accepted?
    #[must_use]
    pub fn features_ok(&self) -> bool {
        self.features_ok_accepted
    }

    /// Drive the device to `DEVICE_NEEDS_RESET` (status bit 6) — the
    /// ruling for every guest-originated violation.
    pub fn set_needs_reset(&mut self) {
        self.status |= STATUS_NEEDS_RESET;
    }

    /// Device-owned fatal bit.
    pub fn set_failed(&mut self) {
        self.status |= STATUS_FAILED;
    }

    /// ISR byte (read side clears on I/O access — see `io_read`).
    #[must_use]
    pub fn isr(&self) -> u8 {
        self.isr
    }

    /// Config-generation counter (device bumps on cfg change).
    #[must_use]
    pub fn config_generation(&self) -> u8 {
        self.config_generation
    }

    /// Record a device-initiated device-cfg change: bump generation.
    pub fn bump_config_generation(&mut self) {
        self.config_generation = self.config_generation.wrapping_add(1);
    }

    /// Queue slot accessor (post-enable it carries the live engine).
    #[must_use]
    pub fn queue(&self, qid: u16) -> Option<&QueueSlot> {
        self.queues.get(usize::from(qid))
    }

    /// Live engine for `qid`, if `queue_enable` has committed.
    #[must_use]
    pub fn queue_engine(&self, qid: u16) -> Option<&SplitQueue> {
        self.queues.get(usize::from(qid))?.engine.as_ref()
    }

    /// Mutable engine access — the device model drives pops/completions.
    pub fn queue_engine_mut(&mut self, qid: u16) -> Option<&mut SplitQueue> {
        self.queues.get_mut(usize::from(qid))?.engine.as_mut()
    }

    /// `queue_notify_off` value for `qid` — the queue index (the
    /// multiplier carries the page stride).
    #[must_use]
    pub fn queue_notify_off(&self, qid: u16) -> u16 {
        qid
    }

    /// Doorbell GPA for `qid` (`notify_base + qid * multiplier`).
    #[must_use]
    pub fn queue_notify_gpa(&self, qid: u16) -> u64 {
        self.notify_bar_base() + u64::from(qid) * u64::from(NOTIFY_MULTIPLIER)
    }

    // ── I/O BAR decode (common-cfg / ISR / device-cfg) ──────────────

    /// Render the authoritative common-cfg fields into the 56-byte image.
    fn render_common(&self) -> [u8; COMMON_LEN as usize] {
        let mut img = [0u8; COMMON_LEN as usize];
        img[REG_DEVICE_FEATURE_SELECT..REG_DEVICE_FEATURE_SELECT + 4]
            .copy_from_slice(&self.device_feature_select.to_le_bytes());
        let feat = match self.device_feature_select {
            0 => (self.offered & 0xFFFF_FFFF) as u32,
            1 => (self.offered >> 32) as u32,
            _ => 0,
        };
        img[REG_DEVICE_FEATURE..REG_DEVICE_FEATURE + 4].copy_from_slice(&feat.to_le_bytes());
        img[REG_DRIVER_FEATURE_SELECT..REG_DRIVER_FEATURE_SELECT + 4]
            .copy_from_slice(&self.driver_feature_select.to_le_bytes());
        let drv = match self.driver_feature_select {
            0 => (self.driver_features & 0xFFFF_FFFF) as u32,
            1 => (self.driver_features >> 32) as u32,
            _ => 0,
        };
        img[REG_DRIVER_FEATURE..REG_DRIVER_FEATURE + 4].copy_from_slice(&drv.to_le_bytes());
        img[REG_MSIX_CONFIG..REG_MSIX_CONFIG + 2]
            .copy_from_slice(&self.msix_config_vector.to_le_bytes());
        img[REG_NUM_QUEUES..REG_NUM_QUEUES + 2].copy_from_slice(&(NQ as u16).to_le_bytes());
        img[REG_DEVICE_STATUS] = self.status;
        img[REG_CONFIG_GENERATION] = self.config_generation;
        img[REG_QUEUE_SELECT..REG_QUEUE_SELECT + 2]
            .copy_from_slice(&self.queue_select.to_le_bytes());
        // `queue_select` is committed only after the range check, so this
        // is always Some for NQ ≥ 1; NQ == 0 renders zero queue fields.
        if let Some(q) = self.queues.get(usize::from(self.queue_select)) {
            img[REG_QUEUE_SIZE..REG_QUEUE_SIZE + 2].copy_from_slice(&q.size.to_le_bytes());
            img[REG_QUEUE_MSIX_VECTOR..REG_QUEUE_MSIX_VECTOR + 2]
                .copy_from_slice(&q.msix_vector.to_le_bytes());
            img[REG_QUEUE_ENABLE..REG_QUEUE_ENABLE + 2]
                .copy_from_slice(&(q.engine.is_some() as u16).to_le_bytes());
            img[REG_QUEUE_NOTIFY_OFF..REG_QUEUE_NOTIFY_OFF + 2]
                .copy_from_slice(&self.queue_notify_off(self.queue_select).to_le_bytes());
            img[REG_QUEUE_DESC..REG_QUEUE_DESC + 8].copy_from_slice(&q.desc.to_le_bytes());
            img[REG_QUEUE_AVAIL..REG_QUEUE_AVAIL + 8].copy_from_slice(&q.avail.to_le_bytes());
            img[REG_QUEUE_USED..REG_QUEUE_USED + 8].copy_from_slice(&q.used.to_le_bytes());
        }
        img
    }

    /// Read `size ∈ {1,2,4}` bytes at `port` of the I/O BAR.
    ///
    /// Byte-exact assembly: the rendered common-cfg image below `ISR_OFF`,
    /// the ISR byte (clear-on-read per spec §4.1.4.5 — `&mut self`),
    /// the hole as zeros, and the device-cfg region from `DEVCFG_OFF`.
    pub fn io_read(&mut self, port: u16, size: u8) -> Result<u32, VirtioPciError> {
        let off = self.io_offset(port, size)?;
        let img = self.render_common();
        let mut buf = [0u8; 4];
        let mut isr_touched = false;
        for (i, b) in buf[..usize::from(size)].iter_mut().enumerate() {
            let o = off + i as u32;
            *b = if o < COMMON_LEN {
                img[o as usize]
            } else if o >= ISR_OFF && o < ISR_OFF + ISR_LEN {
                isr_touched = true;
                self.isr
            } else if o >= DEVCFG_OFF {
                let d = (o - DEVCFG_OFF) as usize;
                self.device_cfg.get(d).copied().unwrap_or(0)
            } else {
                0 // hole [0x39, 0x40)
            };
        }
        if isr_touched {
            self.isr = 0;
        }
        Ok(u32::from_le_bytes(buf))
    }

    /// Write `size ∈ {1,2,4}` bytes at `port` of the I/O BAR.
    ///
    /// Byte-exact: the write is overlaid on the rendered image and every
    /// touched semantic field is committed through its rules; a violation
    /// leaves state uncommitted except the `NEEDS_RESET` bit.
    pub fn io_write(&mut self, port: u16, size: u8, value: u32) -> Result<(), VirtioPciError> {
        let off = self.io_offset(port, size)?;
        if self.status & STATUS_DEVICE_OWNED != 0 {
            // The only recovery path is a status-0 reset write.
            if !(off as usize == REG_DEVICE_STATUS && value == 0) {
                return Err(VirtioPciError::DeviceNeedsReset);
            }
        }
        if off >= ISR_OFF && off < ISR_OFF + ISR_LEN {
            // ISR is read-only to the driver — write dropped (spec).
            return Ok(());
        }
        if off >= DEVCFG_OFF {
            // Device cfg is read-only this phase — defined no-op.
            return Ok(());
        }
        if off + u32::from(size) > COMMON_LEN {
            // Hole write — dropped.
            return Ok(());
        }
        let mut img = self.render_common();
        let start = off as usize;
        let n = usize::from(size);
        img[start..start + n].copy_from_slice(&value.to_le_bytes()[..n]);
        self.commit_common(&img, start, start + n)
    }

    fn io_offset(&self, port: u16, size: u8) -> Result<u32, VirtioPciError> {
        if size != 1 && size != 2 && size != 4 {
            return Err(VirtioPciError::BadAccessSize { size });
        }
        if !self.io_decode_enabled() {
            return Err(VirtioPciError::IoDecodeDisabled);
        }
        let base = self.io_bar_base();
        let off = u64::from(port).checked_sub(u64::from(base));
        match off {
            Some(o) if o < u64::from(IO_BAR_BYTES) => Ok(o as u32),
            _ => Err(VirtioPciError::IoPortOutOfRange { port }),
        }
    }

    /// Commit a rendered common-cfg image — a field's rules run only
    /// when the write actually covers its bytes (`wlo..whi`), so a
    /// select-only write can never masquerade as a queue/feature write
    /// and an untouched status byte can never masquerade as a reset.
    /// Check order is fixed (selects → queue fields → feature window →
    /// status) so equal inputs give equal errors. A violation leaves
    /// semantic fields uncommitted and sets `NEEDS_RESET`.
    fn commit_common(
        &mut self,
        img: &[u8; COMMON_LEN as usize],
        wlo: usize,
        whi: usize,
    ) -> Result<(), VirtioPciError> {
        let touched = |off: usize, len: usize| wlo < off + len && off < whi;
        let new_status = img[REG_DEVICE_STATUS];
        let feat_sel = u32::from_le_bytes(
            img[REG_DEVICE_FEATURE_SELECT..REG_DEVICE_FEATURE_SELECT + 4]
                .try_into()
                .unwrap_or([0; 4]),
        );
        let drv_sel = u32::from_le_bytes(
            img[REG_DRIVER_FEATURE_SELECT..REG_DRIVER_FEATURE_SELECT + 4]
                .try_into()
                .unwrap_or([0; 4]),
        );
        let drv_win = u32::from_le_bytes(
            img[REG_DRIVER_FEATURE..REG_DRIVER_FEATURE + 4]
                .try_into()
                .unwrap_or([0; 4]),
        );
        let msix_cfg = u16::from_le_bytes([img[REG_MSIX_CONFIG], img[REG_MSIX_CONFIG + 1]]);
        let qsel = u16::from_le_bytes([img[REG_QUEUE_SELECT], img[REG_QUEUE_SELECT + 1]]);
        let qsize = u16::from_le_bytes([img[REG_QUEUE_SIZE], img[REG_QUEUE_SIZE + 1]]);
        let qvec = u16::from_le_bytes([img[REG_QUEUE_MSIX_VECTOR], img[REG_QUEUE_MSIX_VECTOR + 1]]);
        let qenable = u16::from_le_bytes([img[REG_QUEUE_ENABLE], img[REG_QUEUE_ENABLE + 1]]);
        let qdesc = u64::from_le_bytes(
            img[REG_QUEUE_DESC..REG_QUEUE_DESC + 8]
                .try_into()
                .unwrap_or([0; 8]),
        );
        let qavail = u64::from_le_bytes(
            img[REG_QUEUE_AVAIL..REG_QUEUE_AVAIL + 8]
                .try_into()
                .unwrap_or([0; 8]),
        );
        let qused = u64::from_le_bytes(
            img[REG_QUEUE_USED..REG_QUEUE_USED + 8]
                .try_into()
                .unwrap_or([0; 8]),
        );

        // Select/vector commits — free-standing, field-byte-exact.
        if touched(REG_DEVICE_FEATURE_SELECT, 4) {
            self.device_feature_select = feat_sel;
        }
        if touched(REG_QUEUE_SELECT, 2) {
            if qsel >= NQ as u16 {
                return Err(self.fail(VirtioPciError::QueueSelectOutOfRange { sel: qsel }));
            }
            self.queue_select = qsel;
        }
        if touched(REG_DRIVER_FEATURE_SELECT, 4) {
            self.driver_feature_select = drv_sel;
        }
        if touched(REG_MSIX_CONFIG, 2) {
            self.msix_config_vector = msix_cfg;
        }

        // Queue-register commit — the target is the post-write select.
        // Failures are collected inside the borrow and raised after it
        // ends; identical-value writes are observably no-ops.
        let mut failure: Option<VirtioPciError> = None;
        let mut do_enable = false;
        {
            let q = &mut self.queues[usize::from(self.queue_select)];
            let enabled = q.engine.is_some();
            let mut live_write = false;
            if enabled
                && (touched(REG_QUEUE_SIZE, 2) && qsize != q.size
                    || touched(REG_QUEUE_DESC, 8) && qdesc != q.desc
                    || touched(REG_QUEUE_AVAIL, 8) && qavail != q.avail
                    || touched(REG_QUEUE_USED, 8) && qused != q.used
                    || touched(REG_QUEUE_MSIX_VECTOR, 2) && qvec != q.msix_vector
                    || touched(REG_QUEUE_ENABLE, 2) && qenable != 1)
            {
                // Live queue: desc/avail/used/size/vector/enable writes
                // are a spec violation (driver MUST NOT touch them).
                live_write = true;
                failure = Some(VirtioPciError::QueueWriteWhileEnabled {
                    qsel: self.queue_select,
                });
            }
            if !live_write {
                if touched(REG_QUEUE_SIZE, 2) && qsize != q.size {
                    if qsize == 0 || qsize > q.max_size {
                        failure = Some(VirtioPciError::QueueSizeInvalid {
                            size: qsize,
                            max: q.max_size,
                        });
                    } else {
                        q.size = qsize;
                    }
                }
                if failure.is_none() {
                    if touched(REG_QUEUE_DESC, 8) {
                        q.desc = qdesc;
                    }
                    if touched(REG_QUEUE_AVAIL, 8) {
                        q.avail = qavail;
                    }
                    if touched(REG_QUEUE_USED, 8) {
                        q.used = qused;
                    }
                    if touched(REG_QUEUE_MSIX_VECTOR, 2) {
                        q.msix_vector = qvec;
                    }
                    if touched(REG_QUEUE_ENABLE, 2) && qenable != enabled as u16 {
                        match qenable {
                            1 => do_enable = true,
                            v => failure = Some(VirtioPciError::QueueEnableBadValue { value: v }),
                        }
                    }
                }
            }
        }
        if let Some(e) = failure {
            return Err(self.fail(e));
        }
        if do_enable {
            if !self.features_ok_accepted {
                return Err(self.fail(VirtioPciError::QueueEnableTooEarly));
            }
            let features = QueueFeatures {
                indirect: self.driver_features & VIRTIO_F_INDIRECT_DESC != 0,
                event_idx: self.driver_features & VIRTIO_F_EVENT_IDX != 0,
            };
            match QueueLayout::compute(qsize, qdesc, qavail, qused, self.ram_len) {
                Ok(l) => {
                    self.queues[usize::from(self.queue_select)].engine =
                        Some(SplitQueue::new(l, features))
                }
                Err(source) => return Err(self.fail(VirtioPciError::QueueLayout { source })),
            }
        }

        // driver_feature window write — only when the write covered the
        // window bytes; gated on DRIVER and the FEATURES_OK lock.
        if touched(REG_DRIVER_FEATURE, 4) && drv_win != self.render_driver_window(drv_sel) {
            if self.features_ok_accepted {
                return Err(self.fail(VirtioPciError::FeaturesLocked));
            }
            if self.status & STATUS_DRIVER == 0 {
                return Err(self.fail(VirtioPciError::StatusOrdering {
                    from: self.status,
                    to: new_status,
                }));
            }
            match drv_sel {
                0 => {
                    self.driver_features =
                        (self.driver_features & !0xFFFF_FFFF) | u64::from(drv_win);
                }
                1 => {
                    self.driver_features =
                        (self.driver_features & 0xFFFF_FFFF) | (u64::from(drv_win) << 32);
                }
                _ => {
                    if drv_win != 0 {
                        self.driver_features_beyond = true;
                    }
                }
            }
        }

        // device_status transition — only when the write covered it;
        // a rendered-but-unwritten status byte is not a write (in
        // particular it cannot trigger the status-0 reset).
        if touched(REG_DEVICE_STATUS, 1) {
            self.commit_status(new_status)?;
        }
        Ok(())
    }

    fn render_driver_window(&self, sel: u32) -> u32 {
        match sel {
            0 => (self.driver_features & 0xFFFF_FFFF) as u32,
            1 => (self.driver_features >> 32) as u32,
            _ => 0,
        }
    }

    /// The status-write state machine (spec §3.1.1). `v` is the
    /// post-overlay byte: `0` is the reset write; device-owned bits are
    /// masked out; new progression bits require their predecessors in the
    /// OLD status.
    fn commit_status(&mut self, v: u8) -> Result<(), VirtioPciError> {
        if v == 0 {
            self.reset();
            return Ok(());
        }
        if self.status & STATUS_DEVICE_OWNED != 0 {
            return Err(VirtioPciError::DeviceNeedsReset);
        }
        let cur = self.status & STATUS_DRIVER_WRITABLE;
        let want = v & STATUS_DRIVER_WRITABLE;
        let cleared = cur & !want;
        if cleared != 0 {
            return Err(self.fail(VirtioPciError::StatusBitClear { cleared }));
        }
        let new_bits = want & !cur;
        if new_bits & STATUS_FEATURES_OK != 0 {
            // Requires DRIVER already present in the OLD status — a
            // DRIVER+FEATURES_OK single write is an ordering violation.
            if cur & STATUS_DRIVER == 0 {
                return Err(self.fail(VirtioPciError::StatusOrdering {
                    from: cur,
                    to: want,
                }));
            }
            // Spec rejection: subset check + VERSION_1 required.
            let bad = (self.driver_features & !self.offered) != 0
                || self.driver_features_beyond
                || self.driver_features & VIRTIO_F_VERSION_1 == 0;
            if bad {
                // FEATURES_OK withheld — other bits in the write commit.
                self.status =
                    (cur | (want & !STATUS_FEATURES_OK)) | (self.status & STATUS_DEVICE_OWNED);
                return Err(VirtioPciError::FeaturesRejected);
            }
            self.features_ok_accepted = true;
        }
        // DRIVER_OK requires FEATURES_OK already accepted in OLD status.
        if new_bits & STATUS_DRIVER_OK != 0 && cur & STATUS_FEATURES_OK == 0 {
            return Err(self.fail(VirtioPciError::StatusOrdering {
                from: cur,
                to: want,
            }));
        }
        self.status = (cur | want) | (self.status & STATUS_DEVICE_OWNED);
        Ok(())
    }

    fn reset(&mut self) {
        self.status = 0;
        self.driver_features = 0;
        self.driver_features_beyond = false;
        self.features_ok_accepted = false;
        self.driver_feature_select = 0;
        self.device_feature_select = 0;
        self.msix_config_vector = MSIX_VECTOR_NONE;
        self.queue_select = 0;
        self.isr = 0;
        for q in self.queues.iter_mut() {
            let max = q.max_size;
            *q = QueueSlot::new(max);
        }
    }

    /// Fail with `NEEDS_RESET` set; the caller returns the error.
    fn fail(&mut self, e: VirtioPciError) -> VirtioPciError {
        self.set_needs_reset();
        e
    }

    // ── doorbell dispatch (the only guest MMIO) ─────────────────────

    /// Decode a notify-region `Npf` GPA to a queue index.
    ///
    /// The notify BAR is never `GMEM_MAP`ped: every access arrives here.
    /// `gpa` must be inside the `[base, base + NQ*multiplier)` window and
    /// within the queue's [`NOTIFY_ELEM_BYTES`] element.
    pub fn notify_decode(&self, gpa: u64) -> Result<u16, VirtioPciError> {
        if !self.mem_decode_enabled() {
            return Err(VirtioPciError::MemDecodeDisabled);
        }
        let base = self.notify_bar_base();
        if base == 0 {
            return Err(VirtioPciError::MemDecodeDisabled);
        }
        let rel = gpa
            .checked_sub(base)
            .ok_or(VirtioPciError::NotifyGpaOutOfRange { gpa })?;
        let qid = rel / u64::from(NOTIFY_MULTIPLIER);
        let in_page = rel % u64::from(NOTIFY_MULTIPLIER);
        if qid >= NQ as u64 || in_page >= NOTIFY_ELEM_BYTES {
            return Err(VirtioPciError::NotifyGpaOutOfRange { gpa });
        }
        Ok(qid as u16)
    }

    /// Doorbell → acquire: decode the queue, then pop one validated
    /// chain. Any queue violation sets `NEEDS_RESET` and returns
    /// [`VirtioPciError::Queue`].
    pub fn service_doorbell(
        &mut self,
        mem: &GuestMem,
        gpa: u64,
        scratch: &mut [Option<ValidatedDesc>],
    ) -> Result<DoorbellOutcome, VirtioPciError> {
        if self.needs_reset() {
            return Err(VirtioPciError::DeviceNeedsReset);
        }
        let qid = self.notify_decode(gpa)?;
        if self.queue_engine(qid).is_none() {
            return Err(self.fail(VirtioPciError::NotifyUnconfiguredQueue { qid }));
        }
        let outcome = self
            .queue_engine_mut(qid)
            .map(|e| e.pop_avail(mem, scratch));
        match outcome {
            Some(Ok(chain)) => Ok(DoorbellOutcome { qid, chain }),
            Some(Err(e)) => {
                self.set_needs_reset();
                Err(VirtioPciError::Queue(e))
            }
            // is_none() was checked above — fail closed, never panic.
            None => Err(VirtioPciError::NotifyUnconfiguredQueue { qid }),
        }
    }

    // ── MSI-X (P31-R3 — lazy, RAM-backed, mask-aware) ───────────────

    /// Read MSI-X table entry `vector` from guest RAM —
    /// `{addr, data, ctrl}`. W14: counted -- this is the device's
    /// own read of the table, the rd side of the leg's census.
    pub fn msix_table_entry(
        &self,
        mem: &GuestMem,
        vector: u16,
    ) -> Result<(u64, u32, u32), VirtioPciError> {
        if usize::from(vector) >= NQ + 1 {
            return Err(VirtioPciError::MsixVectorOutOfRange { vector });
        }
        self.msix_tbl_rd.set(self.msix_tbl_rd.get() + 1);
        let gpa = self.msix_table_gpa() + u64::from(vector) * 16;
        let lo = mem
            .read_obj_unaligned::<u32>(gpa)
            .map_err(|source| VirtioPciError::MsixMem { source })?;
        let hi = mem
            .read_obj_unaligned::<u32>(gpa + 4)
            .map_err(|source| VirtioPciError::MsixMem { source })?;
        let data = mem
            .read_obj_unaligned::<u32>(gpa + 8)
            .map_err(|source| VirtioPciError::MsixMem { source })?;
        let ctrl = mem
            .read_obj_unaligned::<u32>(gpa + 12)
            .map_err(|source| VirtioPciError::MsixMem { source })?;
        Ok(((u64::from(hi) << 32) | u64::from(lo), data, ctrl))
    }

    /// Set a PBA bit in guest RAM (masked-injection record).
    /// W14: counted -- the masked-injection ledger.
    fn set_pba_bit(&self, mem: &mut GuestMem, vector: u16) -> Result<(), VirtioPciError> {
        self.msix_pba_set.set(self.msix_pba_set.get() + 1);
        let gpa = self.msix_pba_gpa() + u64::from(vector) / 8;
        let cur = mem
            .read_obj_unaligned::<u8>(gpa)
            .map_err(|source| VirtioPciError::MsixMem { source })?;
        mem.write_obj_unaligned::<u8>(gpa, cur | (1u8 << (vector % 8)))
            .map_err(|source| VirtioPciError::MsixMem { source })
    }

    /// Resolve `vector` to an injection decision: enable/mask state from
    /// the cfg image (re-read on every doorbell/config-write path — the
    /// read IS the re-read, nothing cached), the entry from the
    /// RAM-backed table.
    pub fn msix_decide(
        &self,
        mem: &mut GuestMem,
        vector: u16,
    ) -> Result<InjectDecision, VirtioPciError> {
        if vector == MSIX_VECTOR_NONE || usize::from(vector) >= NQ + 1 {
            return Ok(InjectDecision::Unmapped);
        }
        // MSI/MSI-X messages are posted DMA writes — real hardware
        // gates delivery on PCI_COMMAND.BUS_MASTER as well as MSI-X
        // enable, MEM decode, and a nonzero table base.
        if !self.msix_enabled()
            || !self.mem_decode_enabled()
            || self.command() & PCI_COMMAND_BUS_MASTER == 0
            || self.msix_bar_base() == 0
        {
            return Ok(InjectDecision::Disabled);
        }
        let (addr, data, ctrl) = self.msix_table_entry(mem, vector)?;
        if ctrl & 1 != 0 || self.msix_function_masked() {
            self.set_pba_bit(mem, vector)?;
            return Ok(InjectDecision::Masked);
        }
        Ok(InjectDecision::Inject { addr, data })
    }

    /// Queue interrupt path: sets `ISR_QUEUE`, consults the queue's
    /// suppression machinery (`EVENT_IDX` / `NO_INTERRUPT`), then the
    /// MSI-X table. `Ok(None)` = suppressed (no ISR, no message).
    pub fn raise_queue_irq(
        &mut self,
        mem: &mut GuestMem,
        qid: u16,
    ) -> Result<Option<InjectDecision>, VirtioPciError> {
        let vector = match self.queues.get(usize::from(qid)) {
            Some(q) => q.msix_vector,
            None => return Err(VirtioPciError::QueueSelectOutOfRange { sel: qid }),
        };
        let fire = match self.queue_engine(qid) {
            Some(e) => match e.needs_irq(mem) {
                Ok(f) => f,
                Err(e) => {
                    let qerr = VirtioPciError::Queue(e);
                    self.set_needs_reset();
                    return Err(qerr);
                }
            },
            None => true, // pre-enable queues still surface their ISR bit
        };
        // A suppressed completion still advances the decision baseline.
        // Otherwise a later used_event write can replay an old crossing.
        if let Some(e) = self.queue_engine_mut(qid) {
            e.note_irq_eval();
        }
        if !fire {
            return Ok(None);
        }
        self.isr |= ISR_QUEUE;
        self.msix_decide(mem, vector).map(Some)
    }

    /// Config-change interrupt path (`ISR_CONFIG` + `msix_config` vector).
    pub fn raise_config_irq(
        &mut self,
        mem: &mut GuestMem,
    ) -> Result<InjectDecision, VirtioPciError> {
        self.isr |= ISR_CONFIG;
        self.msix_decide(mem, self.msix_config_vector)
    }

    /// The config-change MSI-X vector -- `MSIX_VECTOR_NONE` until
    /// the driver assigns one (W14 vector-assignment census).
    pub fn msix_config_vector(&self) -> u16 {
        self.msix_config_vector
    }

    /// W14 model-side census: `(table-entry reads, PBA latches)` --
    /// the rd side of the table and the masked-injection record.
    pub fn msix_census(&self) -> (u64, u64) {
        (self.msix_tbl_rd.get(), self.msix_pba_set.get())
    }
}

/// Emit a 16-byte `virtio_pci_cap` body (cap_vndr..length). `next` is the
/// config offset of the following cap (0 = end of list); `cap_len` is
/// patched to 20 by the caller for the notify cap.
fn cap_bytes(next: u8, cfg_type: u8, bar: u8, offset: u32, length: u32) -> [u8; 16] {
    let mut c = [0u8; 16];
    c[0] = PCI_CAP_VNDR;
    c[1] = next;
    c[2] = 16;
    c[3] = cfg_type;
    c[4] = bar;
    // c[5..8] padding — zero
    c[8..12].copy_from_slice(&offset.to_le_bytes());
    c[12..16].copy_from_slice(&length.to_le_bytes());
    c
}
