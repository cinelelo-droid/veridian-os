//! # MSI-X policy for the virtio-blk PCI function (lane-08 IRQ stage-1)
//!
//! Pure, host-testable half of the MSI-X work: capability decode, the
//! table-entry byte encoding, and the grant-containment check that
//! decides whether the kernel is *allowed* to program the table through
//! the single-BAR `VirtioDevice` grant. The MMIO/ECAM sequence that
//! actually flips the bits lives in
//! [`crate::virtio::boot_selftest::program_msix_queue0`] under
//! `pci-program`; this module is compiled on every build so the r01a
//! host suite executes the same decode and bounds logic.
//!
//! ## Why MSI-X and not INTx
//!
//! Legacy PCI INTx on q35 lands on GSIs 16-23 (vectors 48-55) — outside
//! the IDT's hardware-dispatch arm (32..=47) — and needs level/low
//! IOAPIC polarity plus ACPI `_PRT` routing discovery. None of that
//! exists. MSI-X bypasses the IOAPIC entirely: the device writes the
//! programmed message straight to the LAPIC at `0xFEE0_0000`, so the
//! existing vector-43 stub (`32 + VIRTIO_BLK_IRQ_TOKEN`) routes it into
//! `trigger_hardware_interrupt` with no IOAPIC programming, no polarity
//! contract, and no routing table.
//!
//! ## The bookkeeping token
//!
//! `SYS_INTERRUPT_BIND` was written for IOAPIC lines: it range-checks
//! the IRQ against the redirection table and configures a masked RTE.
//! An MSI-X delivery has no RTE, so the kernel keeps a claimed-token
//! registry (`syscall::abi::MSIX_IRQ_TOKENS`): once the table entry is
//! programmed for [`VIRTIO_BLK_VECTOR`], the token is claimed and the
//! bind/dispatch/ack paths treat it as a message-signalled delivery —
//! bound into `BOUND_INTERRUPTS` for the notification lookup but never
//! touched on the IOAPIC.
//!
//! ## Placement contract
//!
//! The MSI-X table must live inside a broker-granted BAR window. The
//! parser records the raw BIR; [`table_entry_in_grant`] refuses to
//! derive an MMIO address unless the BIR names a granted BAR AND the
//! entry's 16 bytes fit inside that grant. Stage-1 granted only the
//! register BAR (BAR4), so QEMU's BAR1-resident table was refused with
//! `TableBarNotGranted`; the broker now issues a bounded second grant
//! (`platform::broker::resource::MAX_MMIO_GRANTS_PER_DEVICE`), and the
//! boot path grants whichever BAR `table_bir` names
//! ([`table_grant_len`] sizes the request to the probed BAR). A table
//! in a BAR the grant model still can't cover stays refused — polling
//! fallback unchanged.

use veridian_shared::slot_layout::VIRTIO_BLK_IRQ_TOKEN;

/// PCI capability ID for MSI-X (PCI §6.8.2).
pub const PCI_CAP_ID_MSIX: u8 = 0x11;

/// Byte length of the MSI-X capability body we read: +0 id, +1 next,
/// +2 Message Control, +4 Table BIR/Offset, +8 PBA BIR/Offset.
pub const MSIX_CAP_LEN: usize = 12;

/// IDT vector the virtio-blk MSI-X table entry targets: 43, which MUST
/// equal `arch::x86_64::pic::IRQ_BASE (32) + VIRTIO_BLK_IRQ_TOKEN (11)`
/// — the token is the irq value `interrupt_dispatch` recovers from the
/// vector, and 43 sits inside the hardware-dispatch arm `32..=47`, so
/// the delivery lands on the same `trigger_hardware_interrupt` path as
/// an IOAPIC line without any IOAPIC involvement. Kept as a bare
/// literal (not a cross-module const expression) so this pure module
/// stays host-compilable — `pic`/`idt` are not mounted in the r01a
/// facade. `boot_selftest` asserts the equality at program time.
pub const VIRTIO_BLK_VECTOR: u8 = 43;

/// IDT vector the virtio-net MSI-X table entry 0 targets: 44, which MUST
/// equal `IRQ_BASE (32) + VIRTIO_NET_IRQ_TOKEN (12)` — the same
/// dispatch-arm contract as the blk vector. The net arm shares one table
/// entry across config-change + rx + tx (blk's shared-entry model): every
/// delivery recovers token 12 and lands in `trigger_hardware_interrupt`,
/// where the unbound-but-claimed token is recorded by the dispatch
/// counter instead of signalling a notification (no ring-3 consumer
/// exists — `net_boot` is one-shot kernel code). `net_boot` asserts the
/// vector==token equality at program time, same as blk.
pub const VIRTIO_NET_VECTOR: u8 = 44;

/// Local APIC MSI target base (fixed mode, physical destination mode).
/// The destination APIC id rides in bits 19:12 of the low address word.
pub const LAPIC_MSI_ADDR_BASE: u32 = 0xFEE0_0000;

/// Parsed MSI-X capability (PCI §6.8.2.3 layout).
///
/// Recorded verbatim from config space; `table_bir`/`pba_bir` are the
/// raw BAR-indicator values and are only validated when programming is
/// attempted — a device whose table lives in a BAR we never granted
/// keeps a populated `msix` field and a refused program call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MsixCap {
    /// Config-space offset of the capability ID byte.
    pub cap_offset: u8,
    /// Message Control register (cap +2): bits 10:0 = table_size-1,
    /// bit 14 = Function Mask, bit 15 = MSI-X Enable.
    pub message_control: u16,
    /// Table BAR indicator (low 3 bits of cap +4).
    pub table_bir: u8,
    /// Byte offset of the table inside its BAR (cap +4, low bits
    /// masked off — offset is 8-byte aligned).
    pub table_offset: u32,
    /// Pending-bit-array BAR indicator (cap +8 low 3 bits). Recorded
    /// for completeness; never dereferenced — the driver does not
    /// mask vectors, so pending-bit replay is unreachable.
    pub pba_bir: u8,
    /// PBA offset inside its BAR (cap +8, low bits masked off).
    pub pba_offset: u32,
}

impl MsixCap {
    /// Number of table entries the device implements
    /// (`message_control[10:0] + 1`).
    pub const fn table_entries(&self) -> u16 {
        (self.message_control & 0x07FF) + 1
    }
}

/// Why MSI-X programming was refused — every arm leaves the device
/// fully usable on the polling path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsixError {
    /// The PCI function has no MSI-X capability.
    NoCapability,
    /// Requested table entry index ≥ the implemented table size.
    EntryOutOfRange,
    /// The table's BAR indicator does not name the granted BAR — the
    /// driver has no paging rights over the table.
    TableBarNotGranted,
    /// The entry's 16 bytes do not fit inside the grant window.
    TableOutsideGrant,
    /// The MSI-X window could not be placed at a usable MMIO address
    /// (alignment/canonical failure at map time).
    WindowUnmappable,
    /// The ECAM/config write needed to enable MSI-X could not be
    /// performed (no ECAM segment for the BDF).
    ConfigWriteFailed,
}

/// Bytes of the table BAR that must lie inside its broker grant:
/// `table_offset + table_entries * 16`. The PBA is deliberately
/// excluded — no code path masks a vector, so the PBA is never
/// dereferenced and need not be inside the window.
pub const fn table_bytes_needed(cap: &MsixCap) -> u64 {
    cap.table_offset as u64 + cap.table_entries() as u64 * 16
}

/// Grant length to request for the MSI-X table BAR: the page-rounded
/// span covering the whole table, never more than the probed BAR decode
/// size. Returns `None` when the table cannot fit the BAR (refused —
/// the caller logs a SKIP and stays on polling) or when `bar_size` is
/// not a page-multiple `deliver_mmio` could accept.
///
/// Granting the table's full span rather than a bare 16-byte entry
/// keeps the grant honest: the issued window describes every entry the
/// device may later route (config-change sharing, future per-queue
/// vectors), not only the entry this round happens to program.
pub const fn table_grant_len(cap: &MsixCap, bar_size: u64) -> Option<u64> {
    if bar_size == 0 || bar_size % 4096 != 0 {
        return None;
    }
    let need = table_bytes_needed(cap);
    if need == 0 || need > bar_size {
        return None;
    }
    // `need <= bar_size` and bar_size is a page multiple, so the
    // round-up cannot overflow and stays within the BAR.
    let rounded = need.div_ceil(4096) * 4096;
    Some(rounded)
}

/// Prove that table entry `entry_idx` is reachable through the grant
/// over the table's BAR, returning its absolute offset inside the
/// granted BAR window (to be added to the granted BAR's physical base
/// at map time). `grant_bar` is the BAR INDEX the grant covers — the
/// broker never grants a BAR by name, so the caller passes the BIR of
/// the BAR it actually resolved and granted.
///
/// The PBA is deliberately not checked: no code path masks a vector,
/// so pending-bit state can never accumulate.
pub fn table_entry_in_grant(
    cap: &MsixCap,
    grant_bar: u8,
    grant_len: u64,
    entry_idx: u16,
) -> Result<u64, MsixError> {
    if entry_idx >= cap.table_entries() {
        return Err(MsixError::EntryOutOfRange);
    }
    if cap.table_bir != grant_bar {
        return Err(MsixError::TableBarNotGranted);
    }
    let off = cap.table_offset as u64 + (entry_idx as u64) * 16;
    if off.checked_add(16).is_none() || off + 16 > grant_len {
        return Err(MsixError::TableOutsideGrant);
    }
    Ok(off)
}

/// Encode the four dwords of an MSI-X table entry for a fixed-mode
/// delivery to `dest_apic_id` on `vector`:
///
/// * `msg_addr_lo` = `0xFEE0_0000 | (dest << 12)` — physical LAPIC
///   target, fixed delivery mode (both fields 0 by reset value).
/// * `msg_addr_hi` = 0.
/// * `msg_data`    = vector (delivery mode fixed, trigger edge —
///   architecturally ignored for MSI writes).
/// * `vector_ctl`  = 0 — entry UNMASKED. The driver never masks the
///   vector: a masked MSI-X edge would pend in the PBA with no code
///   path to replay it.
pub const fn encode_entry(dest_apic_id: u8, vector: u8) -> [u32; 4] {
    [
        LAPIC_MSI_ADDR_BASE | ((dest_apic_id as u32) << 12),
        0,
        vector as u32,
        0,
    ]
}

/// Message-control bits we own when enabling MSI-X: set bit 15
/// (enable), clear bit 14 (function mask), preserve the table-size
/// field and all other bits (per-device reserved semantics — read
/// modify write).
pub const fn enable_message_control(raw: u16) -> u16 {
    (raw | (1 << 15)) & !(1 << 14)
}

/// The `queue_msix_vector` word a queue setup must write. `Some(i)` =
/// route this queue's interrupts through table entry `i`; `None` =
/// `0xFFFF` (virtio's "no vector" sentinel — polling semantics, the
/// device must not interrupt for queue events).
pub const fn queue_msix_word(msix_entry: Option<u8>) -> u16 {
    match msix_entry {
        Some(i) => i as u16,
        None => 0xFFFF,
    }
}
