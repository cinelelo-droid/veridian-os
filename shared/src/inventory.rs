//! # Init-facing platform-inventory publication (R0.8 §3.2)
//!
//! Wire-level contract between the kernel (the publisher) and `init`
//! (the consumer). The kernel serializes the **claimable subset** of the
//! frozen platform inventory into one page and maps it read-only into the
//! SystemManager VSpace at [`INVENTORY_MAP_VADDR`] during
//! `spawn_user_process` — declarative publication, no query syscall
//! (INV-DD-14).
//!
//! The published set is exactly the records a `SYS_DEVICE_CLAIM` target
//! can name: namespace-1 platform devices, segment-0 PCI devices, and
//! every authority record (namespace 2). Firmware-derived namespace-0
//! platform records (MADT/IOAPIC bookkeeping) are not claimable and are
//! not published.
//!
//! `irq_lines` carries only `LegacyIsaLine` sources — the claim installs
//! `Interrupt` caps for those alone; `non_isa_irq_count` reports the
//! rest so a record with MSI-only sources is distinguishable from a
//! record with no IRQ at all.
//!
//! Layout is contract-frozen like `slot_layout.rs`/`ddenv.rs`:
//! versioned, `repr(C)` fixed arrays, serde-free.
//!
//! Version 2 (24.8d, review F-5): truncation is now published instead
//! of silent. `dropped_devices`/`dropped_authorities` count claimable
//! records that did not fit the fixed arrays, and `InvDevice::overflow`
//! flags a record whose declared MMIO/ISA-IRQ set exceeds its published
//! window. `resolve()` fails closed on any of it: a truncated page must
//! never under-publish the claimable set — the published set must equal
//! the set the kernel's claim path will install.
//! Freeze status: frozen at v2 — R0.12 (Phase 40.2, `docs/ring0/ABI-FREEZE-1.0.md` §7).

#![allow(dead_code)]

/// Magic tag at the head of the page — `"INVT"` little-endian.
pub const INVENTORY_MAGIC: u32 = u32::from_le_bytes(*b"INVT");
/// Layout version. Any field-level change is a new version.
/// 2: `dropped_*` header counters + `InvDevice::overflow` (24.8d, F-5).
pub const INVENTORY_VERSION: u32 = 2;

/// SystemManager-VSpace address the kernel maps the page at — below the
/// telemetry page (`0x7FFF_FF00_0000`), above the DDENV band.
pub const INVENTORY_MAP_VADDR: u64 = 0x0000_7FFF_FE00_0000;

/// Maximum device records the page carries (the claimable subset is far
/// smaller today; the bound is a page-fit decision, not a model limit).
pub const INVENTORY_MAX_DEVICES: usize = 16;
/// Maximum authority records — the inventory's own bound.
pub const INVENTORY_MAX_AUTHORITIES: usize = 8;
/// Maximum MMIO windows per published record.
pub const INVENTORY_MAX_MMIO: usize = 4;
/// Maximum ISA IRQ lines per published record.
pub const INVENTORY_MAX_IRQ: usize = 2;

/// One declared MMIO window (phys, len), exact from the record.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvMmio {
    /// Physical base of the window.
    pub phys: u64,
    /// Window length in bytes.
    pub len: u64,
}

/// One claimable device record (namespace 0 or 1).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvDevice {
    /// Record identifier: the platform record id for namespace 1; the
    /// claim-encoding BDF (`bus<<16|dev<<11|fn<<8`, segment 0) for
    /// namespace 0.
    pub device_id: u64,
    /// Claim namespace — `DEVICE_NS_PCI_BDF` (0) or
    /// `DEVICE_NS_PLATFORM` (1).
    pub namespace: u8,
    /// `DDENV_CLASS_*` device class (same encoding as `ddenv.rs`).
    pub class: u8,
    /// `DeviceType::Generic` tag when `class == DDENV_CLASS_GENERIC`;
    /// 0 otherwise.
    pub class_tag: u16,
    /// Number of valid `mmio` entries.
    pub mmio_count: u8,
    /// Number of valid `irq_lines` entries — declared ISA sources only
    /// (the set the claim installs Interrupt caps for).
    pub irq_count: u8,
    /// Declared non-ISA sources (MSI/MSI-X) — published for honesty;
    /// they install no cap (§5 deferral).
    pub non_isa_irq_count: u8,
    /// 1 when the record's DMA scope is EFFECTIVE — declared AND, for
    /// PCI records, covered by a registered IOMMU unit's scope — the
    /// claim then installs a DEVICE_DMA authority in the window.
    /// (A-M38-2 row 13, consumed at `impl/w10-ddenv-effective-scope`:
    /// the fill joins coverage before publishing, not the declared bit.)
    pub has_dma_scope: u8,
    /// Declared MMIO windows in record order.
    pub mmio: [InvMmio; INVENTORY_MAX_MMIO],
    /// Declared ISA lines in record order.
    pub irq_lines: [u16; INVENTORY_MAX_IRQ],
    /// `INV_DEV_*` overflow bits — nonzero means this record's declared
    /// resources exceed what its arrays publish, and `resolve()` refuses
    /// it (fail closed).
    pub overflow: u32,
}

/// `InvDevice::overflow` bit: declared MMIO windows exceeded
/// [`INVENTORY_MAX_MMIO`]. Structurally unreachable while
/// `MAX_MMIO_WINDOWS <= INVENTORY_MAX_MMIO` (asserted at the fill site).
pub const INV_DEV_MMIO_TRUNCATED: u32 = 1 << 0;
/// `InvDevice::overflow` bit: declared ISA IRQ lines exceeded
/// [`INVENTORY_MAX_IRQ`]. Structurally unreachable while
/// `MAX_IRQ_SOURCES <= INVENTORY_MAX_IRQ` (asserted at the fill site).
pub const INV_DEV_IRQ_TRUNCATED: u32 = 1 << 1;

/// One claimable authority record (namespace 2).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvAuthority {
    /// The record identifier a namespace-2 claim target names.
    pub record_id: u64,
    /// `AUTHORITY_GRANT_*` grant class the issued cap carries.
    pub grant_class: u8,
    pub _reserved: [u8; 7],
}

/// The published page at [`INVENTORY_MAP_VADDR`].
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryPage {
    /// [`INVENTORY_MAGIC`].
    pub magic: u32,
    /// [`INVENTORY_VERSION`].
    pub version: u32,
    /// Number of valid `devices` entries.
    pub device_count: u32,
    /// Number of valid `authorities` entries.
    pub authority_count: u32,
    /// Claimable device records that did not fit `devices` (v2, F-5):
    /// nonzero means the published set is incomplete — `resolve()`
    /// refuses every device claim against such a page.
    pub dropped_devices: u32,
    /// Claimable authority records that did not fit `authorities` —
    /// same fail-closed rule for namespace-2 claims.
    pub dropped_authorities: u32,
    /// Claimable device records.
    pub devices: [InvDevice; INVENTORY_MAX_DEVICES],
    /// Claimable authority records.
    pub authorities: [InvAuthority; INVENTORY_MAX_AUTHORITIES],
}

impl InvDevice {
    /// Empty slot (never exposed: entries below `device_count` only).
    pub const EMPTY: Self = Self {
        device_id: 0,
        namespace: 0,
        class: 0,
        class_tag: 0,
        mmio_count: 0,
        irq_count: 0,
        non_isa_irq_count: 0,
        has_dma_scope: 0,
        mmio: [InvMmio { phys: 0, len: 0 }; INVENTORY_MAX_MMIO],
        irq_lines: [0; INVENTORY_MAX_IRQ],
        overflow: 0,
    };
}

impl InvAuthority {
    /// Empty slot.
    pub const EMPTY: Self = Self {
        record_id: 0,
        grant_class: 0,
        _reserved: [0; 7],
    };
}

impl InventoryPage {
    /// A zeroed page with the header stamped.
    pub const fn new() -> Self {
        Self {
            magic: INVENTORY_MAGIC,
            version: INVENTORY_VERSION,
            device_count: 0,
            authority_count: 0,
            dropped_devices: 0,
            dropped_authorities: 0,
            devices: [InvDevice::EMPTY; INVENTORY_MAX_DEVICES],
            authorities: [InvAuthority::EMPTY; INVENTORY_MAX_AUTHORITIES],
        }
    }
}

impl Default for InventoryPage {
    fn default() -> Self {
        Self::new()
    }
}

/// §3.2 resolution result for one declarative device request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolvedClaim {
    /// Device record index into [`InventoryPage::devices`], plus the
    /// window length the claim installs (§2.2 order: MMIO 0..n, IRQ
    /// singletons, DMA authority, handle).
    Device {
        /// Index into `devices`.
        index: usize,
        /// Slots the claim window occupies.
        window_len: u16,
    },
    /// Authority record index into [`InventoryPage::authorities`] —
    /// the claim window is always exactly one slot (the grant cap).
    Authority {
        /// Index into `authorities`.
        index: usize,
    },
}

impl InventoryPage {
    /// The §3.2 init-facing join: resolve `(namespace, record_id)` —
    /// the instance selector — plus the expected `(class, class_tag)`
    /// against the published records. Returns `None` when no record
    /// matches or the record's class/tag disagrees: the caller fails
    /// closed (a declared request is never resolved to a different or
    /// unverified record).
    ///
    /// `class_tag` is the `DeviceType::Generic` tag for device
    /// requests and the `AUTHORITY_GRANT_*` class for
    /// namespace-2 requests.
    pub fn resolve(
        &self,
        namespace: u8,
        record_id: u64,
        class: u8,
        class_tag: u16,
    ) -> Option<ResolvedClaim> {
        if namespace == crate::syscall_abi::DEVICE_NS_AUTHORITY as u8 {
            // v2 (F-5): a truncated authority set corroborates nothing —
            // fail the claim closed rather than silently resolve a
            // subset of the claimable records.
            if self.dropped_authorities != 0 {
                return None;
            }
            let count = (self.authority_count as usize).min(INVENTORY_MAX_AUTHORITIES);
            let index = self.authorities[..count]
                .iter()
                .position(|a| a.record_id == record_id)?;
            let rec = &self.authorities[index];
            if class != crate::ddenv::DDENV_CLASS_AUTHORITY
                || class_tag != rec.grant_class as u16
            {
                return None;
            }
            Some(ResolvedClaim::Authority { index })
        } else {
            if self.dropped_devices != 0 {
                return None;
            }
            let count = (self.device_count as usize).min(INVENTORY_MAX_DEVICES);
            let index = self.devices[..count]
                .iter()
                .position(|d| d.namespace == namespace && d.device_id == record_id)?;
            let rec = &self.devices[index];
            if rec.overflow != 0 {
                return None;
            }
            if class != rec.class || class_tag != rec.class_tag {
                return None;
            }
            // A-M38-2: the record must satisfy the claim mint's own
            // structural preconditions — declared counts inside the
            // published bounds and every window mintable inside the
            // chunk budget — so corroboration never publishes a slot
            // run for a claim the mint would refuse partway through.
            if !crate::ddenv::mint_precondition(&rec.mmio, rec.mmio_count, rec.irq_count) {
                return None;
            }
            Some(ResolvedClaim::Device {
                index,
                window_len: crate::ddenv::device_window_len(
                    &rec.mmio[..(rec.mmio_count as usize).min(INVENTORY_MAX_MMIO)],
                    rec.irq_count,
                    rec.has_dma_scope != 0,
                ),
            })
        }
    }
}

// Frozen-layout pins.
const _: () = assert!(core::mem::size_of::<InvMmio>() == 16);
const _: () = assert!(core::mem::size_of::<InvDevice>() == 88);
const _: () = assert!(core::mem::size_of::<InvAuthority>() == 16);
const _: () = assert!(core::mem::size_of::<InventoryPage>() == 24 + 16 * 88 + 8 * 16);
const _: () = assert!(core::mem::size_of::<InventoryPage>() <= 4096);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ddenv::*;
    use crate::syscall_abi::{AUTHORITY_GRANT_VM_HOSTING, DEVICE_NS_AUTHORITY};

    fn sample_page() -> InventoryPage {
        let mut page = InventoryPage::new();
        // The authored TCG test device: ns=1 id=0, Generic(0x10),
        // one MMIO window, one ISA line, no DMA scope.
        page.devices[0] = InvDevice {
            device_id: 0,
            namespace: 1,
            class: DDENV_CLASS_GENERIC,
            class_tag: 0x10,
            mmio_count: 1,
            irq_count: 1,
            non_isa_irq_count: 0,
            has_dma_scope: 0,
            mmio: [
                InvMmio {
                    phys: 0xFE80_0000,
                    len: 0x1000,
                },
                InvMmio { phys: 0, len: 0 },
                InvMmio { phys: 0, len: 0 },
                InvMmio { phys: 0, len: 0 },
            ],
            irq_lines: [11, 0],
            overflow: 0,
        };
        page.device_count = 1;
        page.authorities[0] = InvAuthority {
            record_id: 0,
            grant_class: AUTHORITY_GRANT_VM_HOSTING as u8,
            _reserved: [0; 7],
        };
        page.authority_count = 1;
        page
    }

    #[test]
    fn page_fits_and_is_aligned() {
        assert_eq!(core::mem::size_of::<InventoryPage>(), 1560);
        assert_eq!(INVENTORY_MAP_VADDR & 0xFFF, 0);
    }

    #[test]
    fn resolve_device_record() {
        let page = sample_page();
        let res = page.resolve(1, 0, DDENV_CLASS_GENERIC, 0x10).unwrap();
        assert_eq!(
            res,
            ResolvedClaim::Device {
                index: 0,
                window_len: 3
            }
        );
    }

    #[test]
    fn resolve_authority_record() {
        let page = sample_page();
        let res = page
            .resolve(
                DEVICE_NS_AUTHORITY as u8,
                0,
                DDENV_CLASS_AUTHORITY,
                AUTHORITY_GRANT_VM_HOSTING as u16,
            )
            .unwrap();
        assert_eq!(res, ResolvedClaim::Authority { index: 0 });
    }

    #[test]
    fn resolve_fails_closed() {
        let page = sample_page();
        // Absent record.
        assert!(page.resolve(1, 9, DDENV_CLASS_GENERIC, 0x10).is_none());
        // Class mismatch — a request must never resolve to a record of
        // a different class.
        assert!(page.resolve(1, 0, DDENV_CLASS_DISPLAY, 0).is_none());
        // Tag mismatch.
        assert!(page.resolve(1, 0, DDENV_CLASS_GENERIC, 0x20).is_none());
        // Wrong grant class on an authority request.
        assert!(
            page.resolve(DEVICE_NS_AUTHORITY as u8, 0, DDENV_CLASS_AUTHORITY, 2)
                .is_none()
        );
        // An authority request against a device namespace never
        // resolves.
        assert!(page.resolve(1, 0, DDENV_CLASS_AUTHORITY, 0).is_none());
    }
}
